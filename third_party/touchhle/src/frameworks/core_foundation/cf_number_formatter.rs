/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

//! CFNumberFormatter shares locale, styles, parsing and patterns with NSNumberFormatter.

use super::cf_allocator::CFAllocatorRef;
use super::cf_locale::CFLocaleRef;
use super::cf_number::{
    kCFNumberFloat32Type, storage_type, CFNumberCreate, CFNumberGetValue, CFNumberRef, CFNumberType,
};
use super::cf_string::CFStringRef;
use super::{CFIndex, CFOptionFlags, CFRange, CFTypeRef};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::foundation::{ns_number_formatter as formatter, ns_string, NSUInteger};
use crate::mem::{ConstVoidPtr, MutPtr, MutVoidPtr};
use crate::objc::{id, msg, msg_class, nil, release, retain};
use crate::Environment;

type CFNumberFormatterRef = CFTypeRef;
const kCFNumberFormatterParseIntegersOnly: CFOptionFlags = 1;

fn CFNumberFormatterCreate(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    locale: CFLocaleRef,
    style: CFIndex,
) -> CFNumberFormatterRef {
    let formatter: id = msg_class![env; NSNumberFormatter new];
    if locale != nil {
        () = msg![env; formatter setLocale:locale];
    }
    let style = style as NSUInteger;
    () = msg![env; formatter setNumberStyle:style];
    formatter
}

fn CFNumberFormatterGetLocale(
    env: &mut Environment,
    formatter: CFNumberFormatterRef,
) -> CFLocaleRef {
    msg![env; formatter locale]
}

fn CFNumberFormatterGetStyle(env: &mut Environment, formatter: CFNumberFormatterRef) -> CFIndex {
    let style: NSUInteger = msg![env; formatter numberStyle];
    style as CFIndex
}

fn CFNumberFormatterGetFormat(
    env: &mut Environment,
    formatter: CFNumberFormatterRef,
) -> CFStringRef {
    msg![env; formatter format]
}

fn CFNumberFormatterSetFormat(
    env: &mut Environment,
    formatter: CFNumberFormatterRef,
    pattern: CFStringRef,
) {
    msg![env; formatter setFormat:pattern]
}

fn CFNumberFormatterCreateStringWithNumber(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    formatter: CFNumberFormatterRef,
    number: CFNumberRef,
) -> CFStringRef {
    let result: id = msg![env; formatter stringFromNumber:number];
    retain(env, result)
}

fn CFNumberFormatterCreateStringWithValue(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    formatter: CFNumberFormatterRef,
    type_: CFNumberType,
    ptr: ConstVoidPtr,
) -> CFStringRef {
    if ptr.is_null() {
        return nil;
    }
    let number = CFNumberCreate(env, allocator, type_, ptr);
    if number == nil {
        return nil;
    }
    let result = CFNumberFormatterCreateStringWithNumber(env, allocator, formatter, number);
    release(env, number);
    result
}

fn parse_range(
    env: &mut Environment,
    formatter: CFNumberFormatterRef,
    string: CFStringRef,
    range: MutPtr<CFRange>,
    integers_only: bool,
) -> Option<formatter::Value> {
    if formatter == nil || string == nil {
        return None;
    }
    let input = ns_string::to_rust_string(env, string);
    if range.is_null() {
        return formatter::parse(env, formatter, &input, integers_only).map(|(value, _)| value);
    }
    // CFRange and its returned length refer to UTF-16 code units. A byte or a
    // Unicode scalar offset gives the wrong result after a non-BMP character.
    let mut part = env.mem.read(range);
    let start = usize::try_from(part.location).ok()?;
    let end = start.checked_add(usize::try_from(part.length).ok()?)?;
    let utf16 = input.encode_utf16().collect::<Vec<_>>();
    let text = String::from_utf16(utf16.get(start..end)?).ok()?;
    let parsed = formatter::parse(env, formatter, &text, integers_only);
    part.length = parsed.map_or(0, |(_, used)| {
        text[..used].encode_utf16().count() as CFIndex
    });
    env.mem.write(range, part);
    parsed.map(|(value, _)| value)
}

fn CFNumberFormatterCreateNumberFromString(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    formatter: CFNumberFormatterRef,
    string: CFStringRef,
    range: MutPtr<CFRange>,
    options: CFOptionFlags,
) -> CFNumberRef {
    let only_integers = options & kCFNumberFormatterParseIntegersOnly != 0;
    let Some(value) = parse_range(env, formatter, string, range, only_integers) else {
        return nil;
    };
    let number = formatter::make_number(env, value);
    retain(env, number)
}

fn CFNumberFormatterGetValueFromString(
    env: &mut Environment,
    formatter: CFNumberFormatterRef,
    string: CFStringRef,
    range: MutPtr<CFRange>,
    type_: CFNumberType,
    ptr: MutVoidPtr,
) -> bool {
    let Some(storage) = storage_type(type_) else {
        return false;
    };
    if ptr.is_null() {
        return false;
    }
    let Some(value) = parse_range(
        env,
        formatter,
        string,
        range,
        storage < kCFNumberFloat32Type,
    ) else {
        return false;
    };
    let number = formatter::make_number(env, value);
    // A parsed floating-point value can be rounded when stored in Float32.
    // That is still a successful parse. Reject overflow before writing.
    if storage == kCFNumberFloat32Type && !(value.real() as f32).is_finite() {
        return false;
    }
    if storage < kCFNumberFloat32Type {
        let max = match storage {
            1 => i8::MAX as i128,
            2 => i16::MAX as i128,
            3 => i32::MAX as i128,
            _ => i64::MAX as i128,
        };
        let n = match value {
            formatter::Value::Integer(i) => i,
            formatter::Value::Real(r) if r.fract() == 0.0 => r as i128,
            _ => return false,
        };
        if !(-max - 1..=max).contains(&n) {
            return false;
        }
    }
    CFNumberGetValue(env, number, type_, ptr);
    true
}

fn CFNumberFormatterGetDecimalInfoForCurrencyCode(
    env: &mut Environment,
    code: CFStringRef,
    digits: MutPtr<i32>,
    increment: MutPtr<f64>,
) -> bool {
    if code == nil {
        return false;
    }
    let code = ns_string::to_rust_string(env, code);
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    if !digits.is_null() {
        env.mem.write(
            digits,
            formatter::currency_digits(&code.to_ascii_uppercase()) as i32,
        );
    }
    if !increment.is_null() {
        env.mem.write(increment, 0.0);
    }
    true
}

// Keep each public key, getter and setter together. The scalar properties
// must cross the Objective-C boundary with their native ABI and are boxed
// only on the CF side.
macro_rules! read_property {
    ($env:ident, $fmt:ident, $get:ident, bool) => {{
        let value: bool = msg![$env; $fmt $get];
        msg_class![$env; NSNumber numberWithBool:value]
    }};
    ($env:ident, $fmt:ident, $get:ident, NSUInteger) => {{
        let value: NSUInteger = msg![$env; $fmt $get];
        msg_class![$env; NSNumber numberWithUnsignedInt:value]
    }};
    ($env:ident, $fmt:ident, $get:ident, id) => { msg![$env; $fmt $get] };
}
macro_rules! unbox {
    ($env:ident, $value:ident, bool) => { msg![$env; $value boolValue] };
    ($env:ident, $value:ident, NSUInteger) => { msg![$env; $value unsignedIntValue] };
    ($env:ident, $value:ident, id) => { $value };
}

macro_rules! properties {
    ($(($name:literal, $get:ident, $set:ident, $type:ident)),* $(,)?) => {
        pub const CONSTANTS: ConstantExports = &[
            ("_kCFNumberFormatterDefaultFormat", HostConstant::NSString("DefaultFormat")),
            $((concat!("_kCFNumberFormatter", $name), HostConstant::NSString($name)),)*
        ];

        fn CFNumberFormatterCopyProperty(env: &mut Environment, fmt: CFNumberFormatterRef,
            key: CFStringRef) -> CFTypeRef {
            if key == nil { return nil; }
            let value: id = match ns_string::to_rust_string(env, key).as_ref() {
                "DefaultFormat" => msg![env; fmt format],
                $($name => read_property!(env, fmt, $get, $type),)*
                _ => return nil,
            };
            retain(env, value)
        }
        fn CFNumberFormatterSetProperty(env: &mut Environment, fmt: CFNumberFormatterRef,
            key: CFStringRef, value: CFTypeRef) {
            if key == nil { return; }
            match ns_string::to_rust_string(env, key).as_ref() {
                $($name => {
                    let arg: $type = unbox!(env, value, $type);
                    () = msg![env; fmt $set:arg];
                },)*
                _ => (),
            }
        }
    };
}

properties! {
    ("DecimalSeparator", decimalSeparator, setDecimalSeparator, id),
    ("GroupingSeparator", groupingSeparator, setGroupingSeparator, id),
    ("CurrencySymbol", currencySymbol, setCurrencySymbol, id),
    ("CurrencyCode", currencyCode, setCurrencyCode, id),
    ("PositivePrefix", positivePrefix, setPositivePrefix, id),
    ("PositiveSuffix", positiveSuffix, setPositiveSuffix, id),
    ("NegativePrefix", negativePrefix, setNegativePrefix, id),
    ("NegativeSuffix", negativeSuffix, setNegativeSuffix, id),
    ("AlwaysShowDecimalSeparator", alwaysShowsDecimalSeparator, setAlwaysShowsDecimalSeparator, bool),
    ("UseGroupingSeparator", usesGroupingSeparator, setUsesGroupingSeparator, bool),
    ("GroupingSize", groupingSize, setGroupingSize, NSUInteger),
    ("SecondaryGroupingSize", secondaryGroupingSize, setSecondaryGroupingSize, NSUInteger),
    ("MinIntegerDigits", minimumIntegerDigits, setMinimumIntegerDigits, NSUInteger),
    ("MaxIntegerDigits", maximumIntegerDigits, setMaximumIntegerDigits, NSUInteger),
    ("MinFractionDigits", minimumFractionDigits, setMinimumFractionDigits, NSUInteger),
    ("MaxFractionDigits", maximumFractionDigits, setMaximumFractionDigits, NSUInteger),
    ("Multiplier", multiplier, setMultiplier, id),
    ("CurrencyDecimalSeparator", decimalSeparator, setDecimalSeparator, id),
    ("CurrencyGroupingSeparator", groupingSeparator, setGroupingSeparator, id),
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFNumberFormatterCreate(_, _, _)),
    export_c_func!(CFNumberFormatterGetStyle(_)),
    export_c_func!(CFNumberFormatterGetLocale(_)),
    export_c_func!(CFNumberFormatterGetFormat(_)),
    export_c_func!(CFNumberFormatterSetFormat(_, _)),
    export_c_func!(CFNumberFormatterSetProperty(_, _, _)),
    export_c_func!(CFNumberFormatterCopyProperty(_, _)),
    export_c_func!(CFNumberFormatterCreateStringWithNumber(_, _, _)),
    export_c_func!(CFNumberFormatterCreateStringWithValue(_, _, _, _)),
    export_c_func!(CFNumberFormatterCreateNumberFromString(_, _, _, _, _)),
    export_c_func!(CFNumberFormatterGetValueFromString(_, _, _, _, _)),
    export_c_func!(CFNumberFormatterGetDecimalInfoForCurrencyCode(_, _, _)),
];
