/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! SCNetworkReachability

use crate::abi::{CallFromHost, GuestFunction};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use crate::frameworks::core_foundation::cf_run_loop::{CFRunLoopMode, CFRunLoopRef};
use crate::frameworks::core_foundation::CFTypeRef;
use crate::frameworks::foundation::{ns_run_loop, ns_string};
use crate::libc::sys::socket::sockaddr;
use crate::mem::{ConstPtr, MutPtr, MutVoidPtr, Ptr, SafeRead};
use crate::objc::{
    id, msg, msg_class, msg_super, nil, objc_classes, release, retain, ClassExports, HostObject,
};
use crate::Environment;
use std::net::SocketAddrV4;

type SCNetworkReachabilityFlags = u32;
const kSCNetworkReachabilityFlagsReachable: SCNetworkReachabilityFlags = 1 << 1;
const kSCNetworkReachabilityFlagsIsDirect: SCNetworkReachabilityFlags = 1 << 17;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// SCNetworkReachabilityRef is not explicitly stated to be CFType-based type,
// but the result of "Create" or "Copy" functions here is expected to be
// released with CFRelease().
@implementation _touchHLE_SCNetworkReachability: NSObject
- (())_touchHLEReachability:(id)token {
    let token: u32 = msg![env; token unsignedIntValue];
    let state = env.objc.borrow::<SCNetworkReachabilityHostObject>(this);
    if !state.schedules.iter().any(|s| s.token == token) { return; }
    if let Some(callback) = state.callback {
        let flags = reachability_flags(env, this);
        () = callback.callout.call_from_host(env, (this, flags, callback.info));
    }
}
- (())dealloc {
    let old = env.objc.borrow_mut::<SCNetworkReachabilityHostObject>(this).callback.take();
    release_context(env, old);
    () = msg_super![env; this dealloc];
}
@end

};

#[repr(C, packed)]
struct Context {
    version: i32,
    info: MutVoidPtr,
    retain: GuestFunction,
    release: GuestFunction,
    copy_description: GuestFunction,
}
unsafe impl SafeRead for Context {}

#[derive(Clone, Copy)]
struct Callback {
    callout: GuestFunction,
    info: MutVoidPtr,
    release: GuestFunction,
}

struct Subscription {
    run_loop: CFRunLoopRef,
    mode: String,
    token: u32,
}

#[derive(Default)]
struct SCNetworkReachabilityHostObject {
    address: Option<SocketAddrV4>,
    callback: Option<Callback>,
    schedules: Vec<Subscription>,
    next_token: u32,
}
impl HostObject for SCNetworkReachabilityHostObject {}

// See comment for `_touchHLE_SCNetworkReachability` class
type SCNetworkReachabilityRef = CFTypeRef;

fn SCNetworkReachabilityCreateWithName(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    name: ConstPtr<u8>,
) -> SCNetworkReachabilityRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    if env
        .bundle
        .bundle_identifier()
        .starts_with("com.chillingo.cuttherope")
        && env.mem.cstr_at_utf8(name).unwrap() == "chillingo-crystal.appspot.com"
    {
        log!("Applying game-specific hack for Cut the Rope: SCNetworkReachabilityCreateWithName(\"chillingo-crystal.appspot.com\") returns NULL");
        return Ptr::null();
    }
    let isa = env
        .objc
        .get_known_class("_touchHLE_SCNetworkReachability", &mut env.mem);
    let res = env.objc.alloc_object(
        isa,
        Box::<SCNetworkReachabilityHostObject>::default(),
        &mut env.mem,
    );
    res
}

fn SCNetworkReachabilityCreateWithAddress(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    address: ConstPtr<sockaddr>,
) -> SCNetworkReachabilityRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    let isa = env
        .objc
        .get_known_class("_touchHLE_SCNetworkReachability", &mut env.mem);
    if address.is_null() {
        return nil;
    }
    let raw = env.mem.read(address);
    let ipv4 = raw.to_sockaddr_v4();
    // IPv6 reachability queries are valid even when we have no IPv6 route.
    if ipv4.is_none() && !raw.is_ipv6() {
        return nil;
    }
    let res = env.objc.alloc_object(
        isa,
        Box::new(SCNetworkReachabilityHostObject {
            address: ipv4,
            ..Default::default()
        }),
        &mut env.mem,
    );
    log_dbg!(
        "SCNetworkReachabilityCreateWithAddress({:?}, {:?} ({:?})) -> {:?}",
        allocator,
        address,
        ipv4,
        res
    );
    res
}

// Runtime network permission is fixed for the life of a session. Report
// offline explicitly without issuing DNS requests or probing remote hosts.
fn reachability_flags(
    env: &Environment,
    target: SCNetworkReachabilityRef,
) -> SCNetworkReachabilityFlags {
    if env.options.network_access {
        let address = env
            .objc
            .borrow::<SCNetworkReachabilityHostObject>(target)
            .address;
        if address.is_some_and(|addr| addr.ip().is_link_local() || addr.ip().is_loopback()) {
            return kSCNetworkReachabilityFlagsReachable | kSCNetworkReachabilityFlagsIsDirect;
        }
    }
    0
}

fn SCNetworkReachabilityGetFlags(
    env: &mut Environment,
    target: SCNetworkReachabilityRef,
    flags: MutPtr<SCNetworkReachabilityFlags>,
) -> bool {
    if target == nil || flags.is_null() {
        return false;
    }
    let value = reachability_flags(env, target);
    env.mem.write(flags, value);
    true
}

fn release_context(env: &mut Environment, old: Option<Callback>) {
    if let Some(callback) = old {
        if !callback.release.to_ptr().is_null() {
            () = callback.release.call_from_host(env, (callback.info,));
        }
    }
}

fn notify(
    env: &mut Environment,
    target: SCNetworkReachabilityRef,
    run_loop: CFRunLoopRef,
    token: u32,
) {
    let sel = env
        .objc
        .register_host_selector("_touchHLEReachability:".into(), &mut env.mem);
    let number: id = msg_class![env; NSNumber alloc];
    let number: id = msg![env; number initWithUnsignedInt:token];
    ns_run_loop::add_perform_request(env, run_loop, target, sel, number, None, false);
    release(env, number);
}

fn SCNetworkReachabilitySetCallback(
    env: &mut Environment,
    target: SCNetworkReachabilityRef,
    callout: GuestFunction,
    context: ConstPtr<Context>,
) -> bool {
    if target == nil {
        return false;
    }
    let new = if callout.to_ptr().is_null() {
        None
    } else {
        let mut callback = Callback {
            callout,
            info: Ptr::null(),
            release: GuestFunction::null_ptr(),
        };
        if !context.is_null() {
            let context = env.mem.read(context);
            if context.version != 0 {
                return false;
            }
            let retain = context.retain;
            callback.info = if retain.to_ptr().is_null() {
                context.info
            } else {
                retain.call_from_host(env, (context.info,))
            };
            callback.release = context.release;
        }
        Some(callback)
    };
    let state = env
        .objc
        .borrow_mut::<SCNetworkReachabilityHostObject>(target);
    let old = std::mem::replace(&mut state.callback, new);
    let mut deliveries = Vec::new();
    for entry in &mut state.schedules {
        state.next_token = state.next_token.wrapping_add(1);
        entry.token = state.next_token;
        if new.is_some() {
            deliveries.push((entry.run_loop, entry.token));
        }
    }
    for (run_loop, token) in deliveries {
        notify(env, target, run_loop, token);
    }
    release_context(env, old);
    true
}

fn SCNetworkReachabilityScheduleWithRunLoop(
    env: &mut Environment,
    target: SCNetworkReachabilityRef,
    run_loop: CFRunLoopRef,
    mode: CFRunLoopMode,
) -> bool {
    if target == nil || run_loop == nil || mode == nil {
        return false;
    }
    let mode = ns_string::to_rust_string(env, mode).into_owned();
    let state = env
        .objc
        .borrow_mut::<SCNetworkReachabilityHostObject>(target);
    if state
        .schedules
        .iter()
        .any(|s| s.run_loop == run_loop && s.mode == mode)
    {
        return true;
    }
    let token = state.next_token.wrapping_add(1);
    state.next_token = token;
    state.schedules.push(Subscription {
        run_loop,
        mode,
        token,
    });
    let deliver = state.callback.is_some();
    retain(env, target);
    retain(env, run_loop);
    if deliver {
        notify(env, target, run_loop, token);
    }
    true
}

fn SCNetworkReachabilityUnscheduleFromRunLoop(
    env: &mut Environment,
    target: SCNetworkReachabilityRef,
    run_loop: CFRunLoopRef,
    mode: CFRunLoopMode,
) -> bool {
    if target == nil || run_loop == nil || mode == nil {
        return false;
    }
    let mode = ns_string::to_rust_string(env, mode);
    let state = env
        .objc
        .borrow_mut::<SCNetworkReachabilityHostObject>(target);
    let Some(index) = state
        .schedules
        .iter()
        .position(|s| s.run_loop == run_loop && s.mode == mode)
    else {
        return false;
    };
    state.schedules.swap_remove(index);
    release(env, run_loop);
    release(env, target);
    true
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(SCNetworkReachabilityCreateWithName(_, _)),
    export_c_func!(SCNetworkReachabilityCreateWithAddress(_, _)),
    export_c_func!(SCNetworkReachabilityGetFlags(_, _)),
    export_c_func!(SCNetworkReachabilitySetCallback(_, _, _)),
    export_c_func!(SCNetworkReachabilityScheduleWithRunLoop(_, _, _)),
    export_c_func!(SCNetworkReachabilityUnscheduleFromRunLoop(_, _, _)),
];
