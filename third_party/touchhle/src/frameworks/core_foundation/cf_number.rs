/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFNumber`.
//!
//! This is toll-free bridged to `NSNumber` in Apple's implementation.
//! Here it is the same type.

use super::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use super::{CFComparisonResult, CFIndex, CFTypeRef};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::foundation::ns_value::is_conversion_lossless;
use crate::mem::{ConstVoidPtr, MutVoidPtr};
use crate::objc::{msg, msg_class};
use crate::Environment;

pub type CFNumberType = CFIndex;
pub const kCFNumberSInt8Type: CFNumberType = 1;
pub const kCFNumberSInt16Type: CFNumberType = 2;
pub const kCFNumberSInt32Type: CFNumberType = 3;
pub const kCFNumberSInt64Type: CFNumberType = 4;
pub const kCFNumberFloat32Type: CFNumberType = 5;
pub const kCFNumberFloat64Type: CFNumberType = 6;
pub const kCFNumberCharType: CFNumberType = 7;
pub const kCFNumberShortType: CFNumberType = 8;
pub const kCFNumberIntType: CFNumberType = 9;
pub const kCFNumberLongType: CFNumberType = 10;
pub const kCFNumberLongLongType: CFNumberType = 11;
pub const kCFNumberFloatType: CFNumberType = 12;
pub const kCFNumberDoubleType: CFNumberType = 13;

pub const kCFNumberCFIndexType: CFNumberType = 14;
pub const kCFNumberNSIntegerType: CFNumberType = 15;
pub const kCFNumberCGFloatType: CFNumberType = 16;

// Number sizes are those of the 32-bit guest even on a 64-bit host.
pub(super) fn storage_type(type_: CFNumberType) -> Option<CFNumberType> {
    Some(match type_ {
        kCFNumberSInt8Type | kCFNumberCharType => kCFNumberSInt8Type,
        kCFNumberSInt16Type | kCFNumberShortType => kCFNumberSInt16Type,
        kCFNumberSInt32Type
        | kCFNumberIntType
        | kCFNumberLongType
        | kCFNumberCFIndexType
        | kCFNumberNSIntegerType => kCFNumberSInt32Type,
        kCFNumberSInt64Type | kCFNumberLongLongType => kCFNumberSInt64Type,
        kCFNumberFloat32Type | kCFNumberFloatType | kCFNumberCGFloatType => kCFNumberFloat32Type,
        kCFNumberFloat64Type | kCFNumberDoubleType => kCFNumberFloat64Type,
        _ => return None,
    })
}

pub(super) type CFNumberRef = CFTypeRef;
// Note: on iOS SDK side this type is defined as a pointer to an opaque struct
type CFBooleanRef = CFNumberRef;

pub(super) fn CFNumberCreate(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    type_: CFNumberType,
    value_ptr: ConstVoidPtr,
) -> CFNumberRef {
    // TODO: unique some common numbers to improve performance
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    log_dbg!("CFNumberCreate type {}", type_);
    let Some(type_) = storage_type(type_) else {
        return crate::objc::nil;
    };
    let num = msg_class![env; NSNumber alloc];
    match type_ {
        kCFNumberSInt32Type => {
            let val: i32 = env.mem.read(value_ptr.cast());
            msg![env; num initWithInt:val]
        }
        kCFNumberSInt8Type => {
            let val: i8 = env.mem.read(value_ptr.cast());
            msg![env; num initWithChar:val]
        }
        kCFNumberSInt16Type => {
            let val: i16 = env.mem.read(value_ptr.cast());
            msg![env; num initWithShort:val]
        }
        kCFNumberFloat32Type => {
            let val: f32 = env.mem.read(value_ptr.cast());
            msg![env; num initWithFloat:val]
        }
        kCFNumberFloat64Type => {
            let val: f64 = env.mem.read(value_ptr.cast());
            msg![env; num initWithDouble:val]
        }
        kCFNumberSInt64Type => {
            let val: i64 = env.mem.read(value_ptr.cast());
            msg![env; num initWithLongLong:val]
        }
        _ => unimplemented!("type {}", type_),
    }
}

pub(super) fn CFNumberGetValue(
    env: &mut Environment,
    num: CFNumberRef,
    type_: CFNumberType,
    value_ptr: MutVoidPtr,
) -> bool {
    let Some(type_) = storage_type(type_) else {
        return false;
    };
    match type_ {
        kCFNumberSInt32Type => {
            let val: i32 = msg![env; num intValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        kCFNumberSInt8Type => {
            let val: i8 = msg![env; num charValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        kCFNumberSInt16Type => {
            let val: i16 = msg![env; num shortValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        kCFNumberFloat32Type => {
            let val: f32 = msg![env; num floatValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        kCFNumberFloat64Type => {
            let val: f64 = msg![env; num doubleValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        kCFNumberSInt64Type => {
            let val: i64 = msg![env; num longLongValue];
            env.mem.write(value_ptr.cast(), val);
            is_conversion_lossless(env, num, type_)
        }
        _ => unreachable!(),
    }
}

fn CFNumberGetType(env: &mut Environment, num: CFNumberRef) -> CFNumberType {
    crate::frameworks::foundation::ns_value::number_storage_type(env, num)
}

fn CFNumberGetByteSize(env: &mut Environment, num: CFNumberRef) -> CFIndex {
    match CFNumberGetType(env, num) {
        kCFNumberSInt8Type => 1,
        kCFNumberSInt16Type => 2,
        kCFNumberSInt32Type | kCFNumberFloat32Type => 4,
        kCFNumberSInt64Type | kCFNumberFloat64Type => 8,
        _ => unreachable!(),
    }
}

fn CFNumberIsFloatType(env: &mut Environment, num: CFNumberRef) -> bool {
    matches!(
        CFNumberGetType(env, num),
        kCFNumberFloat32Type | kCFNumberFloat64Type
    )
}

fn CFNumberCompare(
    env: &mut Environment,
    num1: CFNumberRef,
    num2: CFNumberRef,
    context: MutVoidPtr,
) -> CFComparisonResult {
    assert!(context.is_null()); // always NULL according to the docs
    msg![env; num1 compare:num2]
}

fn CFBooleanGetValue(env: &mut Environment, boolean: CFBooleanRef) -> bool {
    msg![env; boolean boolValue]
}

pub const CONSTANTS: ConstantExports = &[
    (
        "_kCFBooleanFalse",
        HostConstant::Custom(|env| {
            let num = crate::frameworks::foundation::ns_value::boolean_constant(env, false);
            // Apparently, it's a pointer to pointer
            env.mem.alloc_and_write(num).cast_void().cast_const()
        }),
    ),
    (
        "_kCFBooleanTrue",
        HostConstant::Custom(|env| {
            let num = crate::frameworks::foundation::ns_value::boolean_constant(env, true);
            // Apparently, it's a pointer to pointer
            env.mem.alloc_and_write(num).cast_void().cast_const()
        }),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFNumberCreate(_, _, _)),
    export_c_func!(CFNumberGetType(_)),
    export_c_func!(CFNumberGetByteSize(_)),
    export_c_func!(CFNumberIsFloatType(_)),
    export_c_func!(CFNumberGetValue(_, _, _)),
    export_c_func!(CFNumberCompare(_, _, _)),
    export_c_func!(CFBooleanGetValue(_)),
];
