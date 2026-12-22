/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Foundation base-10 numbers and the 32-bit NSDecimal value ABI.

use super::ns_string::{from_rust_string, get_static_str, to_rust_string};
use super::ns_value::NSNumberHostObject;
use super::NSInteger;
use crate::abi::{impl_GuestRet_for_large_struct, GuestArg};
use crate::mem::SafeRead;
use crate::objc::{
    autorelease, id, impl_HostObject_with_superclass, msg, msg_class, nil, objc_classes, retain,
    ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;
use bigdecimal::num_bigint::BigInt;
use bigdecimal::{BigDecimal, RoundingMode, ToPrimitive, Zero};
use std::num::NonZeroU64;
use std::str::FromStr;

/// ARMv6 packs signed exponent, length, sign, compact bit and reserved bits
/// into the first word, followed by up to eight little-endian 16-bit limbs.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct NSDecimal([u32; 5]);
unsafe impl SafeRead for NSDecimal {}
impl_GuestRet_for_large_struct!(NSDecimal);
impl GuestArg for NSDecimal {
    const REG_COUNT: usize = 5;
    fn from_regs(r: &[u32]) -> Self {
        Self(r[..5].try_into().unwrap())
    }
    fn to_regs(self, r: &mut [u32]) {
        r[..5].copy_from_slice(&self.0);
    }
}

const NO_SCALE: i16 = i16::MAX;
const NEGATIVE: u32 = 1 << 12;
const COMPACT: u32 = 1 << 13;
const NAN: NSDecimal = NSDecimal([NEGATIVE, 0, 0, 0, 0]);

impl NSDecimal {
    fn value(self) -> Option<BigDecimal> {
        let header = self.0[0];
        let length = (header >> 8) & 15;
        let negative = header & NEGATIVE != 0;
        if length > 8 || (length == 0 && negative) {
            return None;
        }
        let mut mantissa = 0u128;
        for i in 0..length as usize {
            let limb = (self.0[1 + i / 2] >> (16 * (i % 2))) & 0xffff;
            mantissa |= (limb as u128) << (16 * i);
        }
        let coefficient = BigInt::from(mantissa);
        let scale = -(header as i8 as i64);
        Some(BigDecimal::new(
            if negative { -coefficient } else { coefficient },
            scale,
        ))
    }

    fn from_value(mut value: BigDecimal, mode: RoundingMode) -> Self {
        if value.is_zero() {
            return Self::default();
        }
        // Bound the work before padding or printing a user-supplied exponent.
        let scale = value.fractional_digit_count();
        if !(-512..=2048).contains(&scale) {
            return NAN;
        }
        if value.digits() > 38 {
            value = value.with_precision_round(NonZeroU64::new(38).unwrap(), mode);
        }
        if value.fractional_digit_count() > 128 {
            value = value.with_scale_round(128, mode);
        }
        if value.is_zero() {
            return Self::default();
        }
        value = value.normalized();
        if value.fractional_digit_count() < -127 {
            value = value.with_scale(-127);
        }
        if value.digits() > 38 {
            return NAN;
        }
        let (integer, scale) = value.as_bigint_and_exponent();
        let Some(mantissa) = integer.magnitude().to_u128() else {
            return NAN;
        };
        let length = (128 - mantissa.leading_zeros()).div_ceil(16);
        let mut header = ((-scale) as i8 as u8 as u32) | (length << 8) | COMPACT;
        if integer.sign() == bigdecimal::num_bigint::Sign::Minus {
            header |= NEGATIVE;
        }
        Self([
            header,
            mantissa as u32,
            (mantissa >> 32) as u32,
            (mantissa >> 64) as u32,
            (mantissa >> 96) as u32,
        ])
    }

    fn plain(value: BigDecimal) -> Self {
        Self::from_value(value, RoundingMode::HalfUp)
    }

    pub(super) fn parse(raw: &str) -> Self {
        let raw = raw.trim();
        if raw.is_empty() || raw.len() > 1024 || raw.contains('_') {
            return NAN;
        }
        // Reject oversized exponents before passing the input to a parser.
        if let Some((_, exp)) = raw.split_once(['e', 'E']) {
            if !exp.parse::<i32>().is_ok_and(|n| (-512..=512).contains(&n)) {
                return NAN;
            }
        }
        BigDecimal::from_str(raw).map(Self::plain).unwrap_or(NAN)
    }

    fn text(self) -> String {
        self.value()
            .map(|x| x.to_plain_string())
            .unwrap_or_else(|| "NaN".to_string())
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
}

#[derive(Clone, Copy)]
struct Behavior {
    mode: u32,
    scale: i16,
}
impl Default for Behavior {
    fn default() -> Self {
        Self {
            mode: 0,
            scale: NO_SCALE,
        }
    }
}
impl Behavior {
    fn rounding(self) -> RoundingMode {
        match self.mode {
            1 => RoundingMode::Floor,
            2 => RoundingMode::Ceiling,
            3 => RoundingMode::HalfEven,
            _ => RoundingMode::HalfUp,
        }
    }
    fn apply(self, mut value: BigDecimal) -> NSDecimal {
        let rounding = self.rounding();
        if self.scale != NO_SCALE {
            // No representable decimal requires more than 128 fractional
            // digits or more than 165 integral digits.
            let scale = self.scale.clamp(-165, 128) as i64;
            if value.fractional_digit_count() > scale {
                value = value.with_scale_round(scale, rounding);
            }
        }
        NSDecimal::from_value(value, rounding)
    }
}

fn calculate(a: NSDecimal, b: NSDecimal, op: Operation, behavior: Behavior) -> NSDecimal {
    let (Some(lhs), Some(rhs)) = (a.value(), b.value()) else {
        return NAN;
    };
    let result = match op {
        Operation::Add => lhs + rhs,
        Operation::Subtract => lhs - rhs,
        Operation::Multiply => lhs * rhs,
        Operation::Divide if rhs.is_zero() => return NAN,
        Operation::Divide => lhs / rhs,
    };
    behavior.apply(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arm_decimal_words_and_ranges() {
        assert_eq!(std::mem::size_of::<NSDecimal>(), 20);
        let x = NSDecimal::parse("-123.45");
        assert_eq!(x.0, [0x31fe, 12345, 0, 0, 0]);
        assert_eq!(x.text(), "-123.45");
        assert_eq!(NSDecimal::parse("65537").0[0], 0x2200);
        assert_eq!(
            NSDecimal::parse("12345678901234567890123456789012345678").text(),
            "12345678901234567890123456789012345678"
        );
        assert_eq!(NSDecimal::parse("-0.00").text(), "0");
        assert_eq!(NSDecimal::parse("1e-128").0[0] & 255, 128);
        assert!(NSDecimal::parse("1e164").value().is_some());
        assert!(NSDecimal::parse("1e165").value().is_none());
        for invalid in ["-", "NaN", "1e9999999", "1.2.3", ""] {
            assert!(NSDecimal::parse(invalid).value().is_none());
        }
    }
    #[test]
    fn base_ten_operations_and_rounding() {
        let p = NSDecimal::parse;
        for (op, a, b, expected) in [
            (Operation::Add, "0.1", "0.2", "0.3"),
            (
                Operation::Subtract,
                "10000000000000000001",
                "10000000000000000000",
                "1",
            ),
            (Operation::Multiply, "-3.2", "1.25", "-4"),
            (Operation::Divide, "10", "4", "2.5"),
            (Operation::Divide, "1", "0", "NaN"),
        ] {
            assert_eq!(
                calculate(p(a), p(b), op, Behavior::default()).text(),
                expected
            );
        }
        for (mode, expected) in [(0, "-2.3"), (1, "-2.3"), (2, "-2.2"), (3, "-2.2")] {
            assert_eq!(
                Behavior { mode, scale: 1 }
                    .apply(p("-2.25").value().unwrap())
                    .text(),
                expected
            );
        }
    }
}

impl HostObject for Behavior {}

#[derive(Default)]
pub(super) struct State {
    constants: [Option<id>; 3],
}

struct DecimalObject {
    superclass: NSNumberHostObject,
    decimal: Option<NSDecimal>,
}
impl_HostObject_with_superclass!(DecimalObject);
impl DecimalObject {
    fn new(decimal: NSDecimal) -> Self {
        let approx = decimal.value().and_then(|v| v.to_f64()).unwrap_or(f64::NAN);
        Self {
            superclass: NSNumberHostObject::Double(approx),
            decimal: Some(decimal),
        }
    }
}

fn number(env: &mut Environment, decimal: NSDecimal) -> id {
    let class = env.objc.get_known_class("NSDecimalNumber", &mut env.mem);
    let value = env
        .objc
        .alloc_object(class, Box::new(DecimalObject::new(decimal)), &mut env.mem);
    autorelease(env, value)
}

fn constant(env: &mut Environment, class: id, index: usize) -> id {
    if let Some(v) = env.framework_state.foundation.ns_decimal.constants[index] {
        return v;
    }
    let value = match index {
        0 => NSDecimal::default(),
        1 => NSDecimal::parse("1"),
        _ => NAN,
    };
    let object = env
        .objc
        .alloc_object(class, Box::new(DecimalObject::new(value)), &mut env.mem);
    env.framework_state.foundation.ns_decimal.constants[index] = Some(object);
    object
}

fn behavior(env: &mut Environment, obj: id) -> Behavior {
    if obj == nil {
        return Behavior::default();
    }
    Behavior {
        mode: msg![env; obj roundingMode],
        scale: msg![env; obj scale],
    }
}

fn separator(env: &mut Environment, locale: id) -> String {
    if locale != nil {
        let key = get_static_str(env, "NSLocaleDecimalSeparator");
        let s: id = msg![env; locale objectForKey:key];
        if s != nil {
            let text = to_rust_string(env, s);
            if !text.is_empty() {
                return text.into_owned();
            }
        }
    }
    ".".into()
}

fn parse(env: &mut Environment, string: id, locale: id) -> NSDecimal {
    if string == nil {
        return NAN;
    }
    let text = to_rust_string(env, string);
    if text.len() > 1024 {
        return NAN;
    }
    let sep = separator(env, locale);
    if sep == "." {
        NSDecimal::parse(&text)
    } else {
        NSDecimal::parse(&text.replace(&sep, "."))
    }
}

fn op(env: &mut Environment, a: id, b: id, operation: Operation, handler: id) -> id {
    if b == nil {
        return number(env, NAN);
    }
    let left: NSDecimal = msg![env; a decimalValue];
    let right: NSDecimal = msg![env; b decimalValue];
    let result = calculate(left, right, operation, behavior(env, handler));
    number(env, result)
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation NSDecimalNumberHandler: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Behavior>::default(), &mut env.mem)
}
+ (id)defaultDecimalNumberHandler {
    let handler: id = msg![env; this new];
    autorelease(env, handler)
}
// This runtime does not unwind guest Objective-C exceptions. Invalid
// arithmetic returns NaN and leaves the session usable.
+ (id)decimalNumberHandlerWithRoundingMode:(u32)mode scale:(i16)scale
    raiseOnExactness:(bool)_exact raiseOnOverflow:(bool)_overflow
    raiseOnUnderflow:(bool)_underflow raiseOnDivideByZero:(bool)_zero {
    let handler = env.objc.alloc_object(this, Box::new(Behavior { mode, scale }), &mut env.mem);
    autorelease(env, handler)
}
- (id)initWithRoundingMode:(u32)mode scale:(i16)scale
    raiseOnExactness:(bool)_exact raiseOnOverflow:(bool)_overflow
    raiseOnUnderflow:(bool)_underflow raiseOnDivideByZero:(bool)_zero {
    *env.objc.borrow_mut::<Behavior>(this) = Behavior { mode, scale };
    this
}
- (u32)roundingMode { env.objc.borrow::<Behavior>(this).mode }
- (i16)scale { env.objc.borrow::<Behavior>(this).scale }
@end

@implementation NSDecimalNumber: NSNumber
+ (id)allocWithZone:(NSZonePtr)_zone {
    // NSNumber's inherited numeric initializers set the superclass value.
    let obj = DecimalObject { superclass: NSNumberHostObject::Double(0.), decimal: None };
    env.objc.alloc_object(this, Box::new(obj), &mut env.mem)
}
+ (id)zero { constant(env, this, 0) }
+ (id)one { constant(env, this, 1) }
+ (id)notANumber { constant(env, this, 2) }
+ (id)defaultBehavior { msg_class![env; NSDecimalNumberHandler defaultDecimalNumberHandler] }
+ (id)decimalNumberWithString:(id)string {
    let decimal = parse(env, string, nil);
    number(env, decimal)
}
+ (id)decimalNumberWithString:(id)string locale:(id)locale {
    let decimal = parse(env, string, locale);
    number(env, decimal)
}
+ (id)decimalNumberWithDecimal:(NSDecimal)value {
    number(env, value)
}
- (id)initWithDecimal:(NSDecimal)value {
    *env.objc.borrow_mut::<DecimalObject>(this) = DecimalObject::new(value);
    this
}
- (id)initWithString:(id)string {
    let value = parse(env, string, nil);
    *env.objc.borrow_mut::<DecimalObject>(this) = DecimalObject::new(value);
    this
}
- (id)initWithString:(id)string locale:(id)locale {
    let value = parse(env, string, locale);
    *env.objc.borrow_mut::<DecimalObject>(this) = DecimalObject::new(value);
    this
}
- (NSDecimal)decimalValue {
    let obj = env.objc.borrow::<DecimalObject>(this);
    obj.decimal.unwrap_or_else(|| obj.superclass.decimal())
}
- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this);
    this
}
- (id)descriptionWithLocale:(id)locale {
    let d: NSDecimal = msg![env; this decimalValue];
    let sep = separator(env, locale);
    let value = from_rust_string(env, d.text().replace('.', &sep));
    autorelease(env, value)
}
- (NSInteger)compare:(id)other {
    let a: NSDecimal = msg![env; this decimalValue];
    let b: NSDecimal = msg![env; other decimalValue];
    match a.value().cmp(&b.value()) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}
- (id)decimalNumberByRoundingAccordingToBehavior:(id)handler {
    let d: NSDecimal = msg![env; this decimalValue];
    let style = behavior(env, handler);
    number(env, d.value().map(|v| style.apply(v)).unwrap_or(NAN))
}
- (id)decimalNumberByAdding:(id)other {
    op(env, this, other, Operation::Add, nil)
}
- (id)decimalNumberByAdding:(id)other withBehavior:(id)handler {
    op(env, this, other, Operation::Add, handler)
}
- (id)decimalNumberBySubtracting:(id)other {
    op(env, this, other, Operation::Subtract, nil)
}
- (id)decimalNumberBySubtracting:(id)other withBehavior:(id)handler {
    op(env, this, other, Operation::Subtract, handler)
}
- (id)decimalNumberByMultiplyingBy:(id)other {
    op(env, this, other, Operation::Multiply, nil)
}
- (id)decimalNumberByMultiplyingBy:(id)other withBehavior:(id)handler {
    op(env, this, other, Operation::Multiply, handler)
}
- (id)decimalNumberByDividingBy:(id)other {
    op(env, this, other, Operation::Divide, nil)
}
- (id)decimalNumberByDividingBy:(id)other withBehavior:(id)handler {
    op(env, this, other, Operation::Divide, handler)
}
@end
};
