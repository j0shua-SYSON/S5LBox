/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Offline NSURLConnection completion on the guest run loop.

use super::{ns_dictionary, ns_error::NSURLErrorDomain, ns_run_loop, ns_string, NSInteger};
use crate::environment::Environment;
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};

const NSURLErrorNotConnectedToInternet: NSInteger = -1009;

#[derive(Default)]
struct Connection {
    request: id,
    delegate: id,
    run_loop: id,
    started: bool,
    finished: bool,
}
impl HostObject for Connection {}

fn offline_error(env: &mut Environment) -> id {
    let domain = ns_string::get_static_str(env, NSURLErrorDomain);
    let key = ns_string::get_static_str(env, "NSLocalizedDescription");
    let message = ns_string::get_static_str(env, "The Internet connection appears to be offline.");
    let info = ns_dictionary::dict_from_keys_and_objects(env, &[(key, message)]);
    let error: id = msg_class![env; NSError errorWithDomain:domain code:NSURLErrorNotConnectedToInternet userInfo:info];
    release(env, info);
    error
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSURLConnection: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Connection>::default(), &mut env.mem)
}

+ (id)sendSynchronousRequest:(id)_request
           returningResponse:(MutPtr<id>)response
                       error:(MutPtr<id>)out_error {
    if !response.is_null() {
        env.mem.write(response, nil);
    }
    if !out_error.is_null() {
        let error = offline_error(env);
        env.mem.write(out_error, error);
    }
    nil
}

+ (id)connectionWithRequest:(id)request delegate:(id)delegate {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithRequest:request delegate:delegate];
    autorelease(env, new)
}

- (id)initWithRequest:(id)request delegate:(id)delegate {
    msg![env; this initWithRequest:request delegate:delegate startImmediately:true]
}

- (id)initWithRequest:(id)request delegate:(id)delegate startImmediately:(bool)start_immediately {
    let saved: id = msg![env; request copy];
    if saved == nil {
        release(env, this);
        return nil;
    }
    retain(env, delegate);
    let state = env.objc.borrow_mut::<Connection>(this);
    state.request = saved;
    state.delegate = delegate;
    if start_immediately {
        () = msg![env; this start];
    }
    this
}

- (id)originalRequest {
    env.objc.borrow::<Connection>(this).request
}

- (id)currentRequest {
    env.objc.borrow::<Connection>(this).request
}

- (())scheduleInRunLoop:(id)run_loop forMode:(id)_mode {
    let state = env.objc.borrow_mut::<Connection>(this);
    if !state.started && !state.finished {
        state.run_loop = run_loop;
    }
}

- (())unscheduleFromRunLoop:(id)run_loop forMode:(id)_mode {
    let state = env.objc.borrow_mut::<Connection>(this);
    if !state.started && state.run_loop == run_loop {
        state.run_loop = nil;
    }
}

- (())start {
    let state = env.objc.borrow_mut::<Connection>(this);
    if state.started || state.finished {
        return;
    }
    state.started = true;
    let run_loop = if state.run_loop != nil {
        state.run_loop
    } else {
        msg_class![env; NSRunLoop currentRunLoop]
    };
    env.objc.borrow_mut::<Connection>(this).run_loop = run_loop;
    let selector = env.objc.register_host_selector("_touchHLE_connectionFailed".into(), &mut env.mem);
    ns_run_loop::add_perform_request(env, run_loop, this, selector, nil, Some(0.0), false);
}

- (())_touchHLE_connectionFailed {
    let state = env.objc.borrow_mut::<Connection>(this);
    if state.finished {
        return;
    }
    // Clear the reference before calling out. The callback may cancel this
    // connection, release it, or create another one.
    state.finished = true;
    let delegate = std::mem::replace(&mut state.delegate, nil);
    if delegate != nil && env.objc.object_has_method_named(&env.mem, delegate, "connection:didFailWithError:") {
        let error = offline_error(env);
        () = msg![env; delegate connection:this didFailWithError:error];
    }
    release(env, delegate);
}

- (())cancel {
    let state = env.objc.borrow_mut::<Connection>(this);
    if state.finished {
        return;
    }
    state.finished = true;
    let delegate = std::mem::replace(&mut state.delegate, nil);
    if state.started {
        let run_loop = state.run_loop;
        let selector = env.objc.register_host_selector("_touchHLE_connectionFailed".into(), &mut env.mem);
        ns_run_loop::cancel_perform_requests(env, run_loop, this, selector, nil);
    }
    release(env, delegate);
}

- (())dealloc {
    let &Connection { request, delegate, .. } = env.objc.borrow(this);
    release(env, request);
    release(env, delegate);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};
