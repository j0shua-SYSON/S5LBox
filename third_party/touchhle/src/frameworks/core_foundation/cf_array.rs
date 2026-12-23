/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFArray` and `CFMutableArray`.
//!
//! These are toll-free bridged to `NSArray` and `NSMutableArray` in Apple's
//! implementation. Here they are the same types.

use super::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use super::{CFIndex, CFRange};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::foundation::ns_dictionary::CFDictionaryValueCallBacks as CFArrayCallBacks;
use crate::frameworks::foundation::NSUInteger;
use crate::mem::{ConstPtr, ConstVoidPtr, MutPtr};
use crate::objc::{id, msg, msg_class, nil};
use crate::Environment;

#[allow(dead_code)]
pub type CFArrayRef = super::CFTypeRef;
pub type CFMutableArrayRef = super::CFTypeRef;

fn CFArrayCreateMutable(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    capacity: CFIndex,
    callbacks: ConstPtr<CFArrayCallBacks>,
) -> CFMutableArrayRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    if capacity < 0 || (!callbacks.is_null() && env.mem.read(callbacks).version != 0) {
        return nil;
    }
    let array: id = msg_class![env; _touchHLE_NSMutableArray_non_retaining alloc];
    msg![env; array _touchHLEInitWithAllocator:allocator callbacks:callbacks]
}

fn CFArrayCreate(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    values: ConstPtr<ConstVoidPtr>,
    count: CFIndex,
    callbacks: ConstPtr<CFArrayCallBacks>,
) -> CFArrayRef {
    if count < 0 || (count != 0 && values.is_null()) {
        return nil;
    }
    let array = CFArrayCreateMutable(env, allocator, count, callbacks);
    if array == nil {
        return nil;
    }
    for index in 0..count as u32 {
        let item = env.mem.read(values + index);
        CFArrayAppendValue(env, array, item);
    }
    array
}

fn CFArrayCreateCopy(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    array: CFArrayRef,
) -> CFArrayRef {
    if allocator != kCFAllocatorDefault && !env.mem.read(allocator).is_system_default() {
        return nil;
    }
    msg![env; array copy]
}

fn CFArrayCreateMutableCopy(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    capacity: CFIndex,
    array: CFArrayRef,
) -> CFMutableArrayRef {
    if capacity < 0
        || (capacity != 0 && capacity < CFArrayGetCount(env, array))
        || (allocator != kCFAllocatorDefault && !env.mem.read(allocator).is_system_default())
    {
        return nil;
    }
    msg![env; array mutableCopy]
}

fn CFArrayGetValues(
    env: &mut Environment,
    array: CFArrayRef,
    range: CFRange,
    values: MutPtr<ConstVoidPtr>,
) {
    if values.is_null()
        || range.location < 0
        || range.length <= 0
        || range.length > CFArrayGetCount(env, array) - range.location
    {
        return;
    }
    for i in 0..range.length {
        let value = CFArrayGetValueAtIndex(env, array, range.location + i);
        env.mem.write(values + i as u32, value);
    }
}

fn CFArrayGetCount(env: &mut Environment, array: CFArrayRef) -> CFIndex {
    let count: NSUInteger = msg![env; array count];
    count.try_into().unwrap()
}

fn CFArrayGetValueAtIndex(env: &mut Environment, array: CFArrayRef, idx: CFIndex) -> ConstVoidPtr {
    let idx: NSUInteger = idx.try_into().unwrap();
    let value: id = msg![env; array objectAtIndex:idx];
    value.cast().cast_const()
}

fn CFArrayAppendValue(env: &mut Environment, array: CFMutableArrayRef, value: ConstVoidPtr) {
    let value: id = value.cast().cast_mut();
    msg![env; array addObject:value]
}

fn CFArrayRemoveValueAtIndex(env: &mut Environment, array: CFMutableArrayRef, idx: CFIndex) {
    let idx: NSUInteger = idx.try_into().unwrap();
    msg![env; array removeObjectAtIndex:idx]
}

fn CFArrayRemoveAllValues(env: &mut Environment, array: CFMutableArrayRef) {
    () = msg![env; array removeAllObjects];
}

fn CFArrayInsertValueAtIndex(
    env: &mut Environment,
    array: CFMutableArrayRef,
    index: CFIndex,
    value: ConstVoidPtr,
) {
    let object: id = value.cast().cast_mut();
    () = msg![env; array insertObject:object atIndex:(index as NSUInteger)];
}

fn CFArraySetValueAtIndex(
    env: &mut Environment,
    array: CFMutableArrayRef,
    index: CFIndex,
    value: ConstVoidPtr,
) {
    if index == CFArrayGetCount(env, array) {
        CFArrayAppendValue(env, array, value);
        return;
    }
    let object: id = value.cast().cast_mut();
    () = msg![env; array replaceObjectAtIndex:(index as NSUInteger) withObject:object];
}

pub const CONSTANTS: ConstantExports = &[(
    "_kCFTypeArrayCallBacks",
    HostConstant::Custom(super::cf_dictionary::type_value_callbacks),
)];

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFArrayCreate(_, _, _, _)),
    export_c_func!(CFArrayCreateCopy(_, _)),
    export_c_func!(CFArrayCreateMutableCopy(_, _, _)),
    export_c_func!(CFArrayGetValues(_, _, _)),
    export_c_func!(CFArrayInsertValueAtIndex(_, _, _)),
    export_c_func!(CFArraySetValueAtIndex(_, _, _)),
    export_c_func!(CFArrayRemoveAllValues(_)),
    export_c_func!(CFArrayCreateMutable(_, _, _)),
    export_c_func!(CFArrayGetCount(_)),
    export_c_func!(CFArrayGetValueAtIndex(_, _)),
    export_c_func!(CFArrayAppendValue(_, _)),
    export_c_func!(CFArrayRemoveValueAtIndex(_, _)),
];
