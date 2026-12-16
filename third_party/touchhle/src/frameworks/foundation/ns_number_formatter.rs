/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

//! NSNumberFormatter and its shared Core Foundation implementation.

pub(super) mod format;
pub(crate) use format::{currency_digits, Value};

use self::format::{Format, DIGIT_LIMIT};
use super::{ns_string, ns_value::NSNumberHostObject, NSUInteger};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;

#[derive(Clone)]
struct NumberFormatter {
    format: Format,
    locale: id,
    pattern: id,
    behavior: NSUInteger,
}
impl HostObject for NumberFormatter {}

fn identifier(env: &mut Environment, locale: id) -> String {
    let name: id = msg![env; locale localeIdentifier];
    ns_string::to_rust_string(env, name).to_string()
}

fn update_pattern(env: &mut Environment, this: id, format: Format) {
    // CFNumberFormatterGetFormat returns a borrowed reference, valid until
    // the formatter changes. Keep it alive beyond the caller's current pool.
    let pattern = ns_string::from_rust_string(env, format.pattern.clone());
    let state = env.objc.borrow_mut::<NumberFormatter>(this);
    state.format = format;
    let old = std::mem::replace(&mut state.pattern, pattern);
    release(env, old);
}

fn string(env: &mut Environment, value: String) -> id {
    let s = ns_string::from_rust_string(env, value);
    autorelease(env, s)
}

fn number_value(env: &mut Environment, number: id) -> Option<Value> {
    if number == nil {
        return None;
    }
    if let Some(num) = env
        .objc
        .get_host_object(number)
        .and_then(|obj| obj.as_any().downcast_ref::<NSNumberHostObject>())
    {
        return Some(match num {
            NSNumberHostObject::Double(d) => Value::Real(*d),
            NSNumberHostObject::Float(f) => Value::Real(f64::from(*f)),
            _ => Value::Integer(num.as_i128()),
        });
    }
    let class: id = msg_class![env; NSNumber class];
    let is_number: bool = msg![env; number isKindOfClass:class];
    is_number.then(|| Value::Real(msg![env; number doubleValue]))
}

pub(crate) fn make_number(env: &mut Environment, value: Value) -> id {
    if let Value::Integer(i) = value {
        if let Ok(n) = i64::try_from(i) {
            return msg_class![env; NSNumber numberWithLongLong:n];
        }
        if let Ok(n) = u64::try_from(i) {
            return msg_class![env; NSNumber numberWithUnsignedLongLong:n];
        }
    }
    let real = value.real();
    msg_class![env; NSNumber numberWithDouble:real]
}

pub(crate) fn parse(
    env: &Environment,
    this: id,
    text: &str,
    integers_only: bool,
) -> Option<(Value, usize)> {
    env.objc
        .borrow::<NumberFormatter>(this)
        .format
        .parse(text, integers_only)
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSFormatter: NSObject

- (id)editingStringForObjectValue:(id)object {
    msg![env; this stringForObjectValue:object]
}

@end

@implementation NSNumberFormatter: NSFormatter

+ (id)allocWithZone:(NSZonePtr)_zone {
    let locale: id = msg_class![env; NSLocale currentLocale];
    let format = Format::new(0, &identifier(env, locale));
    let state = NumberFormatter {
        pattern: ns_string::from_rust_string(env, format.pattern.clone()),
        locale: retain(env, locale),
        format,
        behavior: env.framework_state.foundation.number_formatter_behavior,
    };
    env.objc.alloc_object(this, Box::new(state), &mut env.mem)
}

+ (NSUInteger)defaultFormatterBehavior {
    env.framework_state.foundation.number_formatter_behavior
}

+ (())setDefaultFormatterBehavior:(NSUInteger)value {
    env.framework_state.foundation.number_formatter_behavior = value;
}

+ (id)localizedStringFromNumber:(id)number numberStyle:(NSUInteger)style {
    let formatter: id = msg![env; this new];
    () = msg![env; formatter setNumberStyle:style];
    let result: id = msg![env; formatter stringFromNumber:number];
    release(env, formatter);
    result
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let state = env.objc.borrow::<NumberFormatter>(this).clone();
    retain(env, state.locale);
    retain(env, state.pattern);
    let class: id = msg![env; this class];
    env.objc.alloc_object(class, Box::new(state), &mut env.mem)
}

- (())dealloc {
    let state = env.objc.borrow::<NumberFormatter>(this);
    let (pattern, locale) = (state.pattern, state.locale);
    release(env, pattern);
    release(env, locale);
    env.objc.dealloc_object(this, &mut env.mem);
}

- (NSUInteger)formatterBehavior {
    env.objc.borrow::<NumberFormatter>(this).behavior
}
- (())setFormatterBehavior:(NSUInteger)value {
    env.objc.borrow_mut::<NumberFormatter>(this).behavior = value;
}

- (id)locale { env.objc.borrow::<NumberFormatter>(this).locale }
- (())setLocale:(id)locale {
    let locale = if locale == nil { msg_class![env; NSLocale currentLocale] } else { locale };
    let locale = retain(env, locale);
    let previous = env.objc.borrow::<NumberFormatter>(this).locale;
    let old = identifier(env, previous);
    let new = identifier(env, locale);
    let state = env.objc.borrow_mut::<NumberFormatter>(this);
    state.locale = locale;
    let mut format = state.format.clone();
    format.change_locale(&old, &new);
    update_pattern(env, this, format);
    release(env, previous);
}

- (NSUInteger)numberStyle { env.objc.borrow::<NumberFormatter>(this).format.style }
- (())setNumberStyle:(NSUInteger)style {
    let locale = env.objc.borrow::<NumberFormatter>(this).locale;
    let format = Format::new(style, &identifier(env, locale));
    update_pattern(env, this, format);
}

- (id)format { env.objc.borrow::<NumberFormatter>(this).pattern }
- (())setFormat:(id)pattern {
    if pattern == nil { return; }
    let mut format = env.objc.borrow::<NumberFormatter>(this).format.clone();
    format.set_pattern(&ns_string::to_rust_string(env, pattern));
    update_pattern(env, this, format);
}

- (id)stringFromNumber:(id)number {
    let Some(value) = number_value(env, number) else { return nil; };
    let formatted = env.objc.borrow::<NumberFormatter>(this).format.render(value);
    string(env, formatted)
}
- (id)stringForObjectValue:(id)object { msg![env; this stringFromNumber:object] }

- (id)numberFromString:(id)text {
    if text == nil { return nil; }
    let input = ns_string::to_rust_string(env, text).to_string();
    let Some((value, used)) = parse(env, this, &input, false) else { return nil; };
    if !input[used..].trim().is_empty() { return nil; }
    make_number(env, value)
}


- (id)multiplier {
    let value = env.objc.borrow::<NumberFormatter>(this).format.scale;
    msg_class![env; NSNumber numberWithDouble:value]
}
- (())setMultiplier:(id)value {
    let multiplier: f64 = if value == nil { 1.0 } else { msg![env; value doubleValue] };
    if multiplier.is_finite() {
        env.objc.borrow_mut::<NumberFormatter>(this).format.scale = multiplier;
    }
}

- (id)decimalSeparator {
    let value = env.objc.borrow::<NumberFormatter>(this).format.decimal.clone();
    string(env, value)
}
- (())setDecimalSeparator:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.decimal = value;
}

- (id)groupingSeparator {
    let value = env.objc.borrow::<NumberFormatter>(this).format.grouping.clone();
    string(env, value)
}
- (())setGroupingSeparator:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.grouping = value;
}

- (id)currencySymbol {
    let value = env.objc.borrow::<NumberFormatter>(this).format.currency.clone();
    string(env, value)
}
- (())setCurrencySymbol:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.currency = value;
}

- (id)currencyCode {
    let value = env.objc.borrow::<NumberFormatter>(this).format.code.clone();
    string(env, value)
}
- (())setCurrencyCode:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.code = value;
}

- (id)positivePrefix {
    let value = env.objc.borrow::<NumberFormatter>(this).format.positive.0.clone();
    string(env, value)
}
- (())setPositivePrefix:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.positive.0 = value;
}

- (id)positiveSuffix {
    let value = env.objc.borrow::<NumberFormatter>(this).format.positive.1.clone();
    string(env, value)
}
- (())setPositiveSuffix:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.positive.1 = value;
}

- (id)negativePrefix {
    let value = env.objc.borrow::<NumberFormatter>(this).format.negative.0.clone();
    string(env, value)
}
- (())setNegativePrefix:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.negative.0 = value;
}

- (id)negativeSuffix {
    let value = env.objc.borrow::<NumberFormatter>(this).format.negative.1.clone();
    string(env, value)
}
- (())setNegativeSuffix:(id)value {
    if value == nil { return; }
    let value = ns_string::to_rust_string(env, value).to_string();
    if value.len() > 4096 { return; }
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.negative.1 = value;
}

- (bool)alwaysShowsDecimalSeparator {
    env.objc.borrow::<NumberFormatter>(this).format.always_decimal
}
- (())setAlwaysShowsDecimalSeparator:(bool)value {
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.always_decimal = value;
}

- (bool)allowsFloats {
    env.objc.borrow::<NumberFormatter>(this).format.allows_floats
}
- (())setAllowsFloats:(bool)value {
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.allows_floats = value;
}

- (bool)usesGroupingSeparator {
    env.objc.borrow::<NumberFormatter>(this).format.use_groups
}
- (())setUsesGroupingSeparator:(bool)value {
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.use_groups = value;
}

- (NSUInteger)groupingSize {
    env.objc.borrow::<NumberFormatter>(this).format.group_size as NSUInteger
}
- (())setGroupingSize:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.group_size = value;
}

- (NSUInteger)secondaryGroupingSize {
    env.objc.borrow::<NumberFormatter>(this).format.secondary as NSUInteger
}
- (())setSecondaryGroupingSize:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.secondary = value;
}

- (NSUInteger)minimumIntegerDigits {
    env.objc.borrow::<NumberFormatter>(this).format.min_integer as NSUInteger
}
- (())setMinimumIntegerDigits:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.min_integer = value;
    f.max_integer = f.max_integer.max(value);
}

- (NSUInteger)maximumIntegerDigits {
    env.objc.borrow::<NumberFormatter>(this).format.max_integer as NSUInteger
}
- (())setMaximumIntegerDigits:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.max_integer = value;
    f.min_integer = f.min_integer.min(value);
}

- (NSUInteger)minimumFractionDigits {
    env.objc.borrow::<NumberFormatter>(this).format.min_fraction as NSUInteger
}
- (())setMinimumFractionDigits:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.min_fraction = value;
    f.max_fraction = f.max_fraction.max(value);
}

- (NSUInteger)maximumFractionDigits {
    env.objc.borrow::<NumberFormatter>(this).format.max_fraction as NSUInteger
}
- (())setMaximumFractionDigits:(NSUInteger)value {
    let value = (value as usize).min(DIGIT_LIMIT);
    let f = &mut env.objc.borrow_mut::<NumberFormatter>(this).format;
    f.max_fraction = value;
    f.min_fraction = f.min_fraction.min(value);
}

@end

};
