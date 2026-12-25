/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! CFHost names and stream pairs for the offline transport.

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::cf_allocator::CFAllocatorRef;
use crate::frameworks::foundation::ns_input_stream;
use crate::mem::{ConstVoidPtr, MutPtr};
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
};
use crate::Environment;

struct Host {
    names: id,
}
impl HostObject for Host {}

pub const CLASSES: ClassExports = objc_classes! {
(env,this,_cmd);
@implementation _touchHLE_CFHost: NSObject
- (())dealloc {
    let names = env.objc.borrow::<Host>(this).names;
    release(env, names);
    env.objc.dealloc_object(this,&mut env.mem)
}
@end
};

fn CFHostCreateWithName(env: &mut Environment, _allocator: CFAllocatorRef, name: id) -> id {
    if name == nil {
        return nil;
    }
    let name: id = msg![env; name copy];
    let names: id = msg_class![env; NSArray arrayWithObject:name];
    retain(env, names);
    release(env, name);
    let class = env.objc.get_known_class("_touchHLE_CFHost", &mut env.mem);
    env.objc
        .alloc_object(class, Box::new(Host { names }), &mut env.mem)
}

fn CFHostGetNames(env: &mut Environment, host: id, resolved: MutPtr<u8>) -> id {
    if !resolved.is_null() {
        env.mem.write(resolved, u8::from(host != nil));
    }
    if host == nil {
        return nil;
    }
    env.objc.borrow::<Host>(host).names
}

fn CFHostGetAddressing(env: &mut Environment, _host: id, resolved: MutPtr<u8>) -> id {
    // A name is available immediately. There is no DNS result in offline mode.
    if !resolved.is_null() {
        env.mem.write(resolved, 0);
    }
    nil
}

// The transport is offline. Decline asynchronous registration rather than
// retaining a client context for a callback that can never be delivered.
fn CFHostSetClient(
    _env: &mut Environment,
    host: id,
    callback: ConstVoidPtr,
    _context: ConstVoidPtr,
) -> u8 {
    u8::from(host != nil && callback.is_null())
}

fn CFHostScheduleWithRunLoop(_env: &mut Environment, _host: id, _loop: id, _mode: id) {}
fn CFHostUnscheduleFromRunLoop(_env: &mut Environment, _host: id, _loop: id, _mode: id) {}
fn CFHostCancelInfoResolution(_env: &mut Environment, _host: id, _kind: i32) {}

fn CFHostStartInfoResolution(env: &mut Environment, host: id, kind: i32, error: MutPtr<i32>) -> u8 {
    // kCFHostNames is already available for CFHostCreateWithName.
    let available = host != nil && kind == 1;
    if !error.is_null() {
        // CFStreamError is two 32-bit words on this guest. POSIX / ENETDOWN.
        env.mem.write(error, if available { 0 } else { 1 });
        env.mem.write(error + 1, if available { 0 } else { 50 });
    }
    u8::from(available)
}

fn CFStreamCreatePairWithSocketToCFHost(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    host: id,
    port: i32,
    read_stream: MutPtr<id>,
    write_stream: MutPtr<id>,
) {
    for (out, output) in [(read_stream, false), (write_stream, true)] {
        if !out.is_null() {
            let stream = if host != nil && (0..=65535).contains(&port) {
                ns_input_stream::offline_socket(env, output)
            } else {
                nil
            };
            env.mem.write(out, stream);
        }
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFHostCreateWithName(_, _)),
    export_c_func!(CFHostGetNames(_, _)),
    export_c_func!(CFHostGetAddressing(_, _)),
    export_c_func!(CFHostSetClient(_, _, _)),
    export_c_func!(CFHostScheduleWithRunLoop(_, _, _)),
    export_c_func!(CFHostUnscheduleFromRunLoop(_, _, _)),
    export_c_func!(CFHostStartInfoResolution(_, _, _)),
    export_c_func!(CFHostCancelInfoResolution(_, _)),
    export_c_func!(CFStreamCreatePairWithSocketToCFHost(_, _, _, _, _)),
];
