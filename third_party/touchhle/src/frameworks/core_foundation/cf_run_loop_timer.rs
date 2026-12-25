/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFRunLoopTimer`.
//!
//! It's toll-free bridged with `NSTimer`.

use crate::abi::CallFromHost;
use crate::abi::GuestFunction;
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use crate::frameworks::core_foundation::cf_run_loop::{CFRunLoopMode, CFRunLoopRef};
use crate::frameworks::core_foundation::time::{CFAbsoluteTime, CFTimeInterval};
use crate::frameworks::core_foundation::CFIndex;
use crate::mem::{MutPtr, MutVoidPtr, SafeRead};
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, Class, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

type CFRunLoopTimerRef = super::CFTypeRef;
type CFOptionFlags = u32;

// void (*void)(CFRunLoopTimerRef timer, void *info)
type CFRunLoopTimerCallBack = GuestFunction;

#[repr(C, packed)]
pub struct CFRunLoopTimerContext {
    version: CFIndex,
    info: MutVoidPtr,
    retain_callback: GuestFunction,
    release_callback: GuestFunction,
    copy_desc_callback: GuestFunction,
}
unsafe impl SafeRead for CFRunLoopTimerContext {}

fn CFRunLoopTimerCreate(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    fire_date: CFAbsoluteTime,
    interval: CFTimeInterval,
    flags: CFOptionFlags,
    order: CFIndex,
    callout: CFRunLoopTimerCallBack,
    context_ptr: MutPtr<CFRunLoopTimerContext>,
) -> CFRunLoopTimerRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    assert_eq!(flags, 0);

    let mut release = GuestFunction::null_ptr();
    let info: MutVoidPtr = if !context_ptr.is_null() {
        let context = env.mem.read(context_ptr);
        let version = context.version;
        assert_eq!(version, 0);

        let retain = context.retain_callback;
        release = context.release_callback;
        if retain.to_ptr().is_null() {
            context.info
        } else {
            retain.call_from_host(env, (context.info,))
        }
    } else {
        MutVoidPtr::null()
    };

    let target: id = msg_class![env; _touchHLE_CFTimerTarget alloc];
    let target: id = msg![env; target initWithCallout:callout info:info];
    env.objc
        .borrow_mut::<CFTimerTargetHostObject>(target)
        .release = release;

    let selector = env.objc.lookup_selector("timerFireMethod:").unwrap();

    let repeats = interval > 0.0;
    let timer: id = msg_class![env; NSTimer timerWithTimeInterval:interval
                                           target:target
                                         selector:selector
                                         userInfo:nil
                                           repeats:repeats];
    crate::objc::release(env, target);
    let delay = fire_date - super::time::CFAbsoluteTimeGetCurrent(env);
    crate::frameworks::foundation::ns_timer::set_initial_schedule(env, timer, delay, order);
    crate::objc::retain(env, timer);
    timer
}

fn CFRunLoopTimerGetOrder(env: &mut Environment, timer: CFRunLoopTimerRef) -> CFIndex {
    crate::frameworks::foundation::ns_timer::order(env, timer)
}

fn CFRunLoopAddTimer(
    env: &mut Environment,
    run_loop: CFRunLoopRef,
    timer: CFRunLoopTimerRef,
    mode: CFRunLoopMode,
) {
    let run_loop_class: Class = msg![env; run_loop class];
    assert_eq!(
        run_loop_class,
        env.objc.get_known_class("NSRunLoop", &mut env.mem)
    );

    () = msg![env; run_loop addTimer:timer forMode:mode];
}

fn CFRunLoopTimerInvalidate(env: &mut Environment, timer: CFRunLoopTimerRef) {
    () = msg![env; timer invalidate];
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFRunLoopTimerCreate(_, _, _, _, _, _, _)),
    export_c_func!(CFRunLoopAddTimer(_, _, _)),
    export_c_func!(CFRunLoopTimerInvalidate(_)),
    export_c_func!(CFRunLoopTimerGetOrder(_)),
];

/// Belongs to _touchHLE_CFTimerTarget
struct CFTimerTargetHostObject {
    callout: GuestFunction,
    release: GuestFunction,
    info: MutVoidPtr,
}
impl HostObject for CFTimerTargetHostObject {}

/// _touchHLE_CFTimerTarget serves as a convenience
/// object for performing a callout from a timer.
pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _touchHLE_CFTimerTarget: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(CFTimerTargetHostObject {
        callout: GuestFunction::null_ptr(),
        release: GuestFunction::null_ptr(),
        info: MutVoidPtr::null()
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithCallout:(GuestFunction)callout info:(MutVoidPtr)info {
    let host_object: &mut CFTimerTargetHostObject = env.objc.borrow_mut(this);
    host_object.callout = callout;
    host_object.info = info;
    this
}

- (())timerFireMethod:(id)timer { // NSTimer *
    let &CFTimerTargetHostObject {
        callout,
        info,
        ..
    } = env.objc.borrow(this);
    () = callout.call_from_host(env, (timer, info));
}

- (())dealloc {
    let &CFTimerTargetHostObject {release, info, ..} = env.objc.borrow(this);
    if !release.to_ptr().is_null() {
        () = release.call_from_host(env, (info,));
    }
    env.objc.dealloc_object(this, &mut env.mem);
}

@end

};
