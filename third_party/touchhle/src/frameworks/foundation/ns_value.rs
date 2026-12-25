/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The `NSValue` class cluster, including `NSNumber`.

use super::ns_decimal_number::NSDecimal;
use super::ns_string::{from_rust_ordering, from_rust_string};
use super::{
    _nib_archive_decoder, ns_keyed_unarchiver, NSComparisonResult, NSOrderedSame, NSUInteger,
};
use crate::frameworks::core_animation::ca_transform_3d::CATransform3D;
use crate::frameworks::core_foundation::cf_number::{
    kCFNumberFloat32Type, kCFNumberFloat64Type, kCFNumberSInt16Type, kCFNumberSInt32Type,
    kCFNumberSInt64Type, kCFNumberSInt8Type, CFNumberType,
};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_keyed_archiver::get_value_to_encode_for_current_key;
use crate::frameworks::foundation::NSInteger;
use crate::mem::{ConstPtr, ConstVoidPtr, MutVoidPtr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, Class, ClassExports,
    HostObject, NSZonePtr,
};
use crate::Environment;
use std::cmp::Ordering;

#[derive(Debug)]
pub(super) enum NSValueHostObject {
    CGPoint(CGPoint),
    CGSize(CGSize),
    CGRect(CGRect),
    CATransform3D(CATransform3D),
}
impl HostObject for NSValueHostObject {}

macro_rules! impl_AsValue {
    ($method_name:tt, $typ:tt) => {
        pub fn $method_name(&self) -> $typ {
            match self {
                // Cast to u8 is needed for float conversions
                NSNumberHostObject::Bool(x) => *x as u8 as _,
                NSNumberHostObject::UnsignedLongLong(x) => *x as _,
                NSNumberHostObject::UnsignedInt(x) => *x as _,
                NSNumberHostObject::Int(x) => *x as _,
                NSNumberHostObject::LongLong(x) => *x as _,
                NSNumberHostObject::Float(x) => *x as _,
                NSNumberHostObject::Double(x) => *x as _,
                NSNumberHostObject::Short(x) => *x as _,
                NSNumberHostObject::UnsignedShort(x) => *x as _,
                NSNumberHostObject::Char(x) => *x as _,
            }
        }
    };
}

#[derive(Debug)]
pub(super) enum NSNumberHostObject {
    Bool(bool),
    UnsignedLongLong(u64),
    UnsignedInt(u32),
    Int(i32), // Also covers Integer and Long since this is a 32-bit platform.
    LongLong(i64),
    Float(f32),
    Double(f64),
    Short(i16),
    UnsignedShort(u16),
    Char(i8),
}
impl HostObject for NSNumberHostObject {}

#[derive(Default)]
pub struct State {
    booleans: [Option<id>; 2],
    encodings: std::collections::HashMap<&'static [u8], ConstPtr<u8>>,
}

/// Link-time CFBoolean constants must not dispatch guest +initialize methods.
pub(crate) fn boolean_constant(env: &mut Environment, value: bool) -> id {
    if let Some(object) = env.framework_state.foundation.ns_value.booleans[value as usize] {
        return object;
    }
    let class = env
        .objc
        .get_known_class("_touchHLE_CFBoolean", &mut env.mem);
    let object = env.objc.alloc_static_object(
        class,
        Box::new(NSNumberHostObject::Bool(value)),
        &mut env.mem,
    );
    env.framework_state.foundation.ns_value.booleans[value as usize] = Some(object);
    object
}

/// CFBoolean is bridged to NSNumber, but has a distinct Core Foundation type.
/// Inspect the stored variant: numeric zero/one and char values are not booleans.
pub(crate) fn is_boolean(env: &Environment, object: id) -> bool {
    matches!(
        env.objc
            .get_host_object(object)
            .and_then(|host| host.as_any().downcast_ref::<NSNumberHostObject>()),
        Some(NSNumberHostObject::Bool(_))
    )
}

pub(crate) fn is_floating_point(env: &Environment, object: id) -> bool {
    matches!(
        env.objc
            .get_host_object(object)
            .and_then(|host| host.as_any().downcast_ref::<NSNumberHostObject>()),
        Some(NSNumberHostObject::Float(_) | NSNumberHostObject::Double(_))
    )
}

impl NSNumberHostObject {
    pub(super) fn decimal(&self) -> NSDecimal {
        if self.is_float() {
            match self {
                Self::Float(n) => NSDecimal::parse(&n.to_string()),
                _ => NSDecimal::parse(&self.as_double().to_string()),
            }
        } else {
            NSDecimal::parse(&self.as_i128().to_string())
        }
    }
    fn as_bool(&self) -> bool {
        match self {
            NSNumberHostObject::Bool(x) => *x,
            NSNumberHostObject::UnsignedLongLong(x) => *x != 0,
            NSNumberHostObject::UnsignedInt(x) => *x != 0,
            NSNumberHostObject::Int(x) => *x != 0,
            NSNumberHostObject::LongLong(x) => *x != 0,
            NSNumberHostObject::Float(x) => *x != 0.0,
            NSNumberHostObject::Double(x) => *x != 0.0,
            NSNumberHostObject::Short(x) => *x != 0,
            NSNumberHostObject::UnsignedShort(x) => *x != 0,
            NSNumberHostObject::Char(x) => *x != 0,
        }
    }
    fn is_float(&self) -> bool {
        matches!(
            self,
            NSNumberHostObject::Float(_) | NSNumberHostObject::Double(_)
        )
    }
    impl_AsValue!(as_int, i32);
    impl_AsValue!(as_long_long, i64);
    impl_AsValue!(as_unsigned_long_long, u64);
    impl_AsValue!(as_unsigned_int, u32);
    impl_AsValue!(as_float, f32);
    impl_AsValue!(as_double, f64);
    impl_AsValue!(as_short, i16);
    impl_AsValue!(as_unsigned_short, u16);
    impl_AsValue!(as_char, i8);
    impl_AsValue!(as_i128, i128);
}

// NSValue owns a copy of its type encoding and data. Reading the guest's
// stack again after the caller returns is invalid.
#[derive(Debug)]
struct BoxedBytes {
    encoding: ConstPtr<u8>,
    data: Vec<u8>,
}
impl HostObject for BoxedBytes {}

fn box_value(env: &mut Environment, data: ConstVoidPtr, ty: ConstPtr<u8>) -> id {
    if data.is_null() || ty.is_null() {
        return nil;
    }
    let encoding = env.mem.cstr_at(ty);
    let Some((size, _)) = super::ns_method_signature::layout(encoding, 0) else {
        return nil;
    };
    if size == 0 {
        return nil;
    }
    // Keep the specialized accessors available for standard geometry.
    let value = match encoding {
        b"{CGPoint=ff}" => Some(NSValueHostObject::CGPoint(env.mem.read(data.cast()))),
        b"{CGSize=ff}" => Some(NSValueHostObject::CGSize(env.mem.read(data.cast()))),
        b"{CGRect={CGPoint=ff}{CGSize=ff}}" => {
            Some(NSValueHostObject::CGRect(env.mem.read(data.cast())))
        }
        b"{CATransform3D=ffffffffffffffff}" => {
            Some(NSValueHostObject::CATransform3D(env.mem.read(data.cast())))
        }
        _ => None,
    };
    if let Some(value) = value {
        let class = env.objc.get_known_class("NSValue", &mut env.mem);
        env.objc.alloc_object(class, Box::new(value), &mut env.mem)
    } else {
        let encoding = encoding.to_owned();
        let data = env.mem.bytes_at(data.cast(), size).to_vec();
        let class = env
            .objc
            .get_known_class("_touchHLE_BoxedBytes", &mut env.mem);
        let encoding = env.mem.alloc_and_write_cstr(&encoding).cast_const();
        env.objc
            .alloc_object(class, Box::new(BoxedBytes { encoding, data }), &mut env.mem)
    }
}

fn static_type(env: &mut Environment, ty: &'static [u8]) -> ConstPtr<u8> {
    *env.framework_state
        .foundation
        .ns_value
        .encodings
        .entry(ty)
        .or_insert_with(|| env.mem.alloc_and_write_cstr(ty).cast_const())
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _touchHLE_CFBoolean: NSNumber
- (id)retain { this }
- (())release {}
- (id)autorelease { this }
- (NSUInteger)retainCount { u32::MAX }
@end

@implementation _touchHLE_BoxedBytes: NSValue
- (ConstPtr<u8>)objCType { env.objc.borrow::<BoxedBytes>(this).encoding }
- (())getValue:(MutVoidPtr)out {
    let bytes = &env.objc.borrow::<BoxedBytes>(this).data;
    env.mem.bytes_at_mut(out.cast(), bytes.len() as u32).copy_from_slice(bytes);
}
- (MutVoidPtr)pointerValue {
    let bytes = &env.objc.borrow::<BoxedBytes>(this).data;
    MutVoidPtr::from_bits(bytes.as_slice().try_into().map(u32::from_le_bytes).unwrap_or(0))
}
- (bool)isEqual:(id)other {
    if this == other { return true; }
    if other == nil { return false; }
    let Some(rhs) = env.objc.get_host_object(other).and_then(|obj| obj.as_any().downcast_ref::<BoxedBytes>()) else {
        return false;
    };
    let lhs=env.objc.borrow::<BoxedBytes>(this);
    lhs.data == rhs.data && env.mem.cstr_at(lhs.encoding) == env.mem.cstr_at(rhs.encoding)
}
- (NSUInteger)hash {
    env.objc.borrow::<BoxedBytes>(this).data.iter()
        .fold(0u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(*byte as u32))
}
- (())dealloc {
    let encoding = env.objc.borrow::<BoxedBytes>(this).encoding;
    env.mem.free(encoding.cast_mut().cast());
    env.objc.dealloc_object(this, &mut env.mem)
}
@end

@implementation NSValue: NSObject

+ (id)value:(ConstVoidPtr)bytes withObjCType:(ConstPtr<u8>)ty {
    let value = box_value(env, bytes, ty);
    autorelease(env, value)
}
+ (id)valueWithBytes:(ConstVoidPtr)bytes objCType:(ConstPtr<u8>)ty {
    let value = box_value(env, bytes, ty);
    autorelease(env, value)
}
+ (id)valueWithPointer:(ConstVoidPtr)ptr {
    // Preserve numeric equality and hashing for existing pointer keys.
    msg_class![env; NSNumber numberWithUnsignedInt:(ptr.to_bits())]
}

+ (id)valueWithCATransform3D:(CATransform3D)value {
    let host_object = Box::new(NSValueHostObject::CATransform3D(value));
    let new = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, new)
}

+ (id)valueWithCGPoint:(CGPoint)value {
    let host_object = Box::new(NSValueHostObject::CGPoint(value));
    let new = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, new)
}

+ (id)valueWithCGSize:(CGSize)value {
    let host_object = Box::new(NSValueHostObject::CGSize(value));
    let new = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, new)
}

+ (id)valueWithCGRect:(CGRect)value {
    let host_object = Box::new(NSValueHostObject::CGRect(value));
    let new = env.objc.alloc_object(this, host_object, &mut env.mem);
    autorelease(env, new)
}

- (id)initWithBytes:(ConstVoidPtr)bytes objCType:(ConstPtr<u8>)ty {
    let result = box_value(env, bytes, ty);
    release(env, this);
    result
}
- (ConstPtr<u8>)objCType {
    let ty: &'static [u8] = match env.objc.borrow::<NSValueHostObject>(this) {
        NSValueHostObject::CGPoint(_) => b"{CGPoint=ff}",
        NSValueHostObject::CGSize(_) => b"{CGSize=ff}",
        NSValueHostObject::CGRect(_) => b"{CGRect={CGPoint=ff}{CGSize=ff}}",
        NSValueHostObject::CATransform3D(_) => b"{CATransform3D=ffffffffffffffff}",
    };
    static_type(env, ty)
}
- (())getValue:(MutVoidPtr)out {
    match env.objc.borrow::<NSValueHostObject>(this) {
        NSValueHostObject::CGPoint(v) => env.mem.write(out.cast(), *v),
        NSValueHostObject::CGSize(v) => env.mem.write(out.cast(), *v),
        NSValueHostObject::CGRect(v) => env.mem.write(out.cast(), *v),
        NSValueHostObject::CATransform3D(v) => env.mem.write(out.cast(), *v),
    }
}
- (bool)isEqualToValue:(id)other { msg![env; this isEqual:other] }

- (CATransform3D)CATransform3DValue {
    match env.objc.borrow::<NSValueHostObject>(this) {
        NSValueHostObject::CATransform3D(value) => *value,
        _ => unimplemented!()
    }
}

- (CGPoint)CGPointValue {
    let host_object = env.objc.borrow::<NSValueHostObject>(this);
    match host_object {
        NSValueHostObject::CGPoint(cg_point) => *cg_point,
        _ => unimplemented!()
    }
}

- (CGSize)CGSizeValue {
    let host_object = env.objc.borrow::<NSValueHostObject>(this);
    match host_object {
        NSValueHostObject::CGSize(cg_size) => *cg_size,
        _ => unimplemented!()
    }
}

- (CGRect)CGRectValue {
    let host_object = env.objc.borrow::<NSValueHostObject>(this);
    match host_object {
        NSValueHostObject::CGRect(cg_rect) => *cg_rect,
        _ => unimplemented!()
    }
}

// NSCopying implementation
- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

- (MutVoidPtr)pointerValue {
    let class: Class = msg![env; this class];
    assert!(class == env.objc.get_known_class("NSNumber", &mut env.mem));
    // According to the docs, `If the value object was not created to hold
    // a pointer-sized data item, the result is undefined.`
    let val = msg![env; this unsignedIntValue];
    MutVoidPtr::from_bits(val)
}

@end

// NSNumber is not an abstract class.
@implementation NSNumber: NSValue

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(NSNumberHostObject::Bool(false));
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)numberWithBool:(bool)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithBool:value];
    autorelease(env, new)
}

+ (id)numberWithFloat:(f32)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithFloat:value];
    autorelease(env, new)
}

+ (id)numberWithDouble:(f64)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithDouble:value];
    autorelease(env, new)
}

+ (id)numberWithUnsignedInt:(u32)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithUnsignedInt:value];
    autorelease(env, new)
}

+ (id)numberWithInt:(i32)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithInt:value];
    autorelease(env, new)
}

+ (id)numberWithLong:(i32)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithLong:value];
    autorelease(env, new)
}

+ (id)numberWithUnsignedLong:(u32)value {
    // iPhone OS uses the 32-bit ILP32 ABI, even on a 64-bit host.
    msg![env; this numberWithUnsignedInt:value]
}

+ (id)numberWithInteger:(NSInteger)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithInteger:value];
    autorelease(env, new)
}

+ (id)numberWithUnsignedInteger:(NSUInteger)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithUnsignedInteger:value];
    autorelease(env, new)
}

+ (id)numberWithLongLong:(i64)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithLongLong:value];
    autorelease(env, new)
}

+ (id)numberWithUnsignedLongLong:(u64)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithUnsignedLongLong:value];
    autorelease(env, new)
}

+ (id)numberWithShort:(i16)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithShort:value];
    autorelease(env, new)
}

+ (id)numberWithUnsignedShort:(u16)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithUnsignedShort:value];
    autorelease(env, new)
}

+ (id)numberWithChar:(i8)value {
    // TODO: for greater efficiency we could return a static-lifetime value

    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithChar:value];
    autorelease(env, new)
}

// TODO: types other than booleans and long longs

// NSCoding implementation
- (ConstPtr<u8>)objCType {
    use NSNumberHostObject::*;
    let ty = match env.objc.borrow::<NSNumberHostObject>(this) {
        Bool(_) | Char(_) => b"c", Short(_) => b"s", UnsignedShort(_) => b"S",
        Int(_) => b"i", UnsignedInt(_) => b"I", LongLong(_) => b"q",
        UnsignedLongLong(_) => b"Q", Float(_) => b"f", Double(_) => b"d",
    };
    static_type(env, ty)
}
- (())getValue:(MutVoidPtr)out {
    use NSNumberHostObject::*;
    match env.objc.borrow::<NSNumberHostObject>(this) {
        Bool(v) => env.mem.write(out.cast(), *v as i8),
        Char(v) => env.mem.write(out.cast(), *v),
        Short(v) => env.mem.write(out.cast(), *v),
        UnsignedShort(v) => env.mem.write(out.cast(), *v),
        Int(v) => env.mem.write(out.cast(), *v),
        UnsignedInt(v) => env.mem.write(out.cast(), *v),
        LongLong(v) => env.mem.write(out.cast(), *v),
        UnsignedLongLong(v) => env.mem.write(out.cast(), *v),
        Float(v) => env.mem.write(out.cast(), *v),
        Double(v) => env.mem.write(out.cast(), *v),
    }
}

- (id)initWithCoder:(id)coder {
    let class: Class = msg![env; coder class];
    let keyed_unarch_class: Class = msg_class![env; NSKeyedUnarchiver class];
    let nib_archive_class: Class = msg_class![env; _touchHLE_NIBArchiveDecoder class];
    let new_num = if env.objc.class_is_subclass_of(class, keyed_unarch_class) {
        ns_keyed_unarchiver::decode_current_number(env, coder)
    } else if env.objc.class_is_subclass_of(class, nib_archive_class) {
        _nib_archive_decoder::decode_current_number(env, coder)
    } else {
        unimplemented!();
    };
    release(env, this);
    new_num
}
- (())encodeWithCoder:(id)coder {
    let host_object = env.objc.borrow::<NSNumberHostObject>(this);
    let (key, val) = match host_object {
        NSNumberHostObject::Int(i) => ("NS.intval", plist::Value::Integer((*i).into())),
        NSNumberHostObject::UnsignedInt(i) => ("NS.intval", plist::Value::Integer((*i).into())),
        NSNumberHostObject::LongLong(i) => ("NS.intval", plist::Value::Integer((*i).into())),
        NSNumberHostObject::UnsignedLongLong(i) => ("NS.intval", plist::Value::Integer((*i).into())),
        NSNumberHostObject::Short(i) => ("NS.intval", plist::Value::Integer((*i as i64).into())),
        NSNumberHostObject::UnsignedShort(i) => ("NS.intval", plist::Value::Integer((*i as u64).into())),
        NSNumberHostObject::Char(i) => ("NS.intval", plist::Value::Integer((*i as i64).into())),
        NSNumberHostObject::Float(f) => ("NS.dblval", plist::Value::Real(*f as f64)),
        NSNumberHostObject::Double(d) => ("NS.dblval", plist::Value::Real(*d)),
        NSNumberHostObject::Bool(b) => ("NS.boolval", plist::Value::Boolean(*b)),
    };

    let scope = get_value_to_encode_for_current_key(env, coder);
    scope.insert(key.to_string(), val);
}

- (id)initWithBool:(bool)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Bool(value);
    this
}

- (id)initWithFloat:(f32)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Float(value);
    this
}

- (id)initWithDouble:(f64)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Double(value);
    this
}

- (id)initWithLongLong:(i64)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::LongLong(value);
    this
}

- (id)initWithUnsignedInt:(u32)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::UnsignedInt(value);
    this
}

- (id)initWithInt:(i32)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Int(value);
    this
}

- (id)initWithLong:(i32)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Int(value);
    this
}

- (id)initWithUnsignedLong:(u32)value {
    msg![env; this initWithUnsignedInt:value]
}

- (id)initWithInteger:(NSInteger)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Int(value);
    this
}

- (id)initWithUnsignedInteger:(NSUInteger)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::UnsignedInt(value);
    this
}

- (id)initWithUnsignedLongLong:(u64)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::UnsignedLongLong(value);
    this
}

- (id)initWithShort:(i16)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Short(value);
    this
}

- (id)initWithUnsignedShort:(u16)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::UnsignedShort(value);
    this
}

- (id)initWithChar:(i8)value {
    *env.objc.borrow_mut(this) = NSNumberHostObject::Char(value);
    this
}

- (NSDecimal)decimalValue {
    env.objc.borrow::<NSNumberHostObject>(this).decimal()
}

- (bool)boolValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_bool()
}

- (NSInteger)integerValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_int()
}

- (i32)intValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_int()
}

- (i32)longValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_int()
}

- (f32)floatValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_float()
}

- (f64)doubleValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_double()
}

- (i64)longLongValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_long_long()
}

- (u64)unsignedLongLongValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_long_long()
}

- (u32)unsignedIntValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_int()
}

- (u32)unsignedLongValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_int()
}

- (NSUInteger)unsignedIntegerValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_int()
}

- (i16)shortValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_short()
}

- (u16)unsignedShortValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_short()
}

- (i8)charValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_char()
}

- (u8)unsignedCharValue {
    env.objc.borrow::<NSNumberHostObject>(this).as_unsigned_int() as u8
}

- (id)description {
    msg![env; this stringValue]
}

- (id)stringValue {
    msg![env; this descriptionWithLocale:nil]
}
- (id)descriptionWithLocale:(id)locale {
    assert_eq!(locale, nil); // TODO
    // TODO: do not alloc format strings each time
    let format = match env.objc.borrow(this) {
        NSNumberHostObject::Bool(_) | NSNumberHostObject::Char(_) | NSNumberHostObject::Int(_) => from_rust_string(env, "%i".to_string()),
        NSNumberHostObject::Double(_) => from_rust_string(env, "%0.16g".to_string()),
        NSNumberHostObject::Float(_) => from_rust_string(env, "%0.7g".to_string()),
        NSNumberHostObject::LongLong(_) => from_rust_string(env, "%lli".to_string()),
        NSNumberHostObject::Short(_) => from_rust_string(env, "%hi".to_string()),
        NSNumberHostObject::UnsignedInt(_) => from_rust_string(env, "%u".to_string()),
        NSNumberHostObject::UnsignedLongLong(_) => from_rust_string(env, "%llu".to_string()),
        NSNumberHostObject::UnsignedShort(_) => from_rust_string(env, "%hu".to_string()),
    };
    let ns_string_class = env.objc.get_known_class("NSString", &mut env.mem);
    let sel = env.objc.lookup_selector("stringWithFormat:").unwrap();
    // TODO: type info for host-to-host message calls with var-args
    let res = match env.objc.borrow(this) {
        NSNumberHostObject::Bool(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value as i32)),
        NSNumberHostObject::Char(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::Double(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::Float(value) => {
            // Need to promote float to double for the expected argument of %g
            crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value as f64))
        },
        NSNumberHostObject::Int(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::LongLong(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::Short(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::UnsignedInt(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::UnsignedLongLong(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
        NSNumberHostObject::UnsignedShort(value) => crate::objc::msg_send_no_type_checking(env, (ns_string_class, sel, format, *value)),
    };
    release(env, format);
    res
}

- (NSUInteger)hash {
    // The only requirement for [obj hash] is that values that compare equal
    // (via [obj isEqual] have the same hash. Hashing the underlying
    // bits works here.
    let value =
    match env.objc.borrow(this) {
        NSNumberHostObject::Bool(value) => *value as u64,
        NSNumberHostObject::UnsignedLongLong(value) => *value,
        NSNumberHostObject::UnsignedInt(value) => *value as u64,
        NSNumberHostObject::Int(value) => *value as u64,
        NSNumberHostObject::LongLong(value) => *value as u64,
        NSNumberHostObject::Float(value) => value.to_bits() as u64,
        NSNumberHostObject::Double(value) => value.to_bits(),
        NSNumberHostObject::Short(value) => *value as u64,
        NSNumberHostObject::UnsignedShort(value) => *value as u64,
        NSNumberHostObject::Char(value) => *value as u64,
    };
    super::hash_helper(&value)
}

- (bool)isEqual:(id)other {
    if this == other {
        return true;
    }
    let class: Class = msg_class![env; NSNumber class];
    if !msg![env; other isKindOfClass:class] {
        return false;
    }
    msg![env; this isEqualToNumber:other]
}

- (bool)isEqualToNumber:(id)other {
    let res: NSComparisonResult = msg![env; this compare:other];
    res == NSOrderedSame
}

- (NSComparisonResult)compare:(id)other { // NSNumber *
    let num = env.objc.borrow::<NSNumberHostObject>(this);
    let other_num = env.objc.borrow::<NSNumberHostObject>(other);
    let ordering = match (num.is_float(), other_num.is_float()) {
        (false, false) => num.as_i128().cmp(&other_num.as_i128()),
        // In case of having a float, we promote to double for comparison
        _ => {
            // NSDecimalNumber exposes an invalid result as NaN.
            let res = num.as_double().partial_cmp(&other_num.as_double()).unwrap_or_else(|| {
                other_num.as_double().is_nan().cmp(&num.as_double().is_nan())
            });
            if res == Ordering::Equal {
                // On ties, we compare as i128 as well
                num.as_i128().cmp(&other_num.as_i128())
            } else {
                res
            }
        },
    };
    from_rust_ordering(ordering)
}

// TODO: accessors etc

@end

};

/// The concrete value stored by NSNumber, independent of the typedef used by
/// the caller. CFNumberGetType returns a canonical type for this storage.
pub(crate) fn number_storage_type(env: &Environment, this: id) -> CFNumberType {
    use NSNumberHostObject::*;
    match env.objc.borrow::<NSNumberHostObject>(this) {
        Bool(_) | Char(_) => kCFNumberSInt8Type,
        Short(_) | UnsignedShort(_) => kCFNumberSInt16Type,
        Int(_) | UnsignedInt(_) => kCFNumberSInt32Type,
        LongLong(_) | UnsignedLongLong(_) => kCFNumberSInt64Type,
        Float(_) => kCFNumberFloat32Type,
        Double(_) => kCFNumberFloat64Type,
    }
}

pub fn is_conversion_lossless(env: &Environment, this: id, type_: CFNumberType) -> bool {
    let num = env.objc.borrow::<NSNumberHostObject>(this);
    // Comparing a rounded integer to a double via NSNumber equality loses
    // precision for integers above 2^53. Check the original storage directly.
    let check_integer = |n: i128| {
        if num.is_float() {
            let f = num.as_double();
            f.is_finite() && f.fract() == 0.0 && f as i128 == n
        } else {
            num.as_i128() == n
        }
    };
    let check_float = |f: f64| {
        if num.is_float() {
            let original = num.as_double();
            f == original || (original.is_nan() && f.is_nan())
        } else {
            f as i128 == num.as_i128()
        }
    };
    match type_ {
        kCFNumberSInt8Type => check_integer(num.as_char() as i128),
        kCFNumberSInt16Type => check_integer(num.as_short() as i128),
        kCFNumberSInt32Type => check_integer(num.as_int() as i128),
        kCFNumberSInt64Type => check_integer(num.as_long_long() as i128),
        kCFNumberFloat32Type => check_float(num.as_float() as f64),
        kCFNumberFloat64Type => check_float(num.as_double()),
        _ => false,
    }
}
