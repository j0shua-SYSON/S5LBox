/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Synchronous file and data input and offline socket streams.
use super::cf_allocator::CFAllocatorRef;
use super::cf_url::CFURLRef;
use super::{CFIndex, CFTypeRef};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::foundation::{
    ns_input_stream as input, ns_property_list_serialization as plist,
};
use crate::mem::{ConstPtr, MutPtr};
use crate::objc::{id, msg, msg_class, nil};
use crate::Environment;

type CFReadStreamRef = CFTypeRef;
fn CFReadStreamCreateWithFile(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    url: CFURLRef,
) -> CFReadStreamRef {
    let stream: id = msg_class![env; NSInputStream alloc];
    msg![env; stream initWithURL:url]
}
fn CFReadStreamOpen(env: &mut Environment, stream: CFReadStreamRef) -> bool {
    input::open(env, stream)
}
fn CFReadStreamClose(env: &mut Environment, stream: CFReadStreamRef) {
    input::close(env, stream);
}
fn CFReadStreamHasBytesAvailable(env: &mut Environment, stream: CFReadStreamRef) -> bool {
    input::available(env, stream)
}
fn CFReadStreamGetStatus(env: &mut Environment, stream: CFReadStreamRef) -> u32 {
    input::status(env, stream)
}
fn CFReadStreamRead(
    env: &mut Environment,
    stream: CFReadStreamRef,
    buffer: MutPtr<u8>,
    length: CFIndex,
) -> CFIndex {
    input::read(env, stream, buffer, length)
}
type CFWriteStreamRef = CFTypeRef;
fn CFWriteStreamOpen(env: &mut Environment, stream: CFWriteStreamRef) -> bool {
    input::open(env, stream)
}
fn CFWriteStreamClose(env: &mut Environment, stream: CFWriteStreamRef) {
    input::close(env, stream);
}
fn CFWriteStreamGetStatus(env: &mut Environment, stream: CFWriteStreamRef) -> u32 {
    input::status(env, stream)
}
fn CFWriteStreamCanAcceptBytes(env: &mut Environment, stream: CFWriteStreamRef) -> bool {
    msg![env; stream hasSpaceAvailable]
}
fn CFWriteStreamWrite(
    env: &mut Environment,
    stream: CFWriteStreamRef,
    bytes: ConstPtr<u8>,
    length: CFIndex,
) -> CFIndex {
    if stream == nil || length < 0 || (length != 0 && bytes.is_null()) {
        return -1;
    }
    msg![env; stream write:bytes maxLength:(length as u32)]
}

fn CFPropertyListCreateFromStream(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    stream: CFReadStreamRef,
    length: CFIndex,
    options: u32,
    format: MutPtr<u32>,
    error: MutPtr<id>,
) -> CFTypeRef {
    if !error.is_null() {
        env.mem.write(error, nil);
    }
    match input::read_plist(env, stream, length) {
        Ok(bytes) => plist::from_stream_bytes(env, &bytes, options, format, error),
        Err(reason) => plist::fail(env, error, reason),
    }
}
pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFReadStreamCreateWithFile(_, _)),
    export_c_func!(CFReadStreamOpen(_)),
    export_c_func!(CFReadStreamRead(_, _, _)),
    export_c_func!(CFReadStreamClose(_)),
    export_c_func!(CFReadStreamGetStatus(_)),
    export_c_func!(CFReadStreamHasBytesAvailable(_)),
    export_c_func!(CFWriteStreamOpen(_)),
    export_c_func!(CFWriteStreamClose(_)),
    export_c_func!(CFWriteStreamGetStatus(_)),
    export_c_func!(CFWriteStreamCanAcceptBytes(_)),
    export_c_func!(CFWriteStreamWrite(_, _, _)),
    export_c_func!(CFPropertyListCreateFromStream(_, _, _, _, _, _)),
];
