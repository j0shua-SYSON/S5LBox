/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Bonjour in an offline session. Complete operations on the guest run loop
//! without advertising a host service or discovering any real peers.
use super::{ns_dictionary, ns_run_loop, ns_string, NSInteger, NSTimeInterval, NSUInteger};
use crate::dyld::{ConstantExports, HostConstant};
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;

const CODE: &str = "NSNetServicesErrorCode";
const DOMAIN: &str = "NSNetServicesErrorDomain";
const SERVICES: i32 = 10;
pub const CONSTANTS: ConstantExports = &[
    ("_NSNetServicesErrorCode", HostConstant::NSString(CODE)),
    ("_NSNetServicesErrorDomain", HostConstant::NSString(DOMAIN)),
    (
        "_kCFStreamErrorDomainNetServices",
        HostConstant::Custom(|env| env.mem.alloc_and_write(SERVICES).cast_void().cast_const()),
    ),
];

#[derive(Clone, Copy, PartialEq)]
enum Operation {
    Search,
    Publish,
    Resolve,
}

#[derive(Default)]
struct Service {
    delegate: id, // assign
    domain: id,
    kind: id,
    name: id,
    port: i32,
    txt: id,
    pending: Option<(Operation, id, id)>,
}
impl HostObject for Service {}

fn start(env: &mut Environment, this: id, op: Operation) {
    if env.objc.borrow::<Service>(this).pending.is_some() {
        return;
    }
    let run_loop: id = msg_class![env; NSRunLoop currentRunLoop];
    let selector = env
        .objc
        .register_host_selector("_touchHLE_serviceReply:".into(), &mut env.mem);
    // A unique argument prevents delivery of an old reply if a callback
    // stopped and restarted the service in the same run loop iteration.
    let token: id = msg_class![env; NSObject new];
    env.objc.borrow_mut::<Service>(this).pending = Some((op, run_loop, token));
    ns_run_loop::add_perform_request(env, run_loop, this, selector, token, Some(0.0), false);
    release(env, token);
    let delegate = env.objc.borrow::<Service>(this).delegate;
    let selector = match op {
        Operation::Search => "netServiceBrowserWillSearch:",
        Operation::Publish => "netServiceWillPublish:",
        Operation::Resolve => "netServiceWillResolve:",
    };
    if delegate != nil
        && env
            .objc
            .object_has_method_named(&env.mem, delegate, selector)
    {
        match op {
            Operation::Search => {
                () = msg![env; delegate netServiceBrowserWillSearch:this];
            }
            Operation::Publish => {
                () = msg![env; delegate netServiceWillPublish:this];
            }
            Operation::Resolve => {
                () = msg![env; delegate netServiceWillResolve:this];
            }
        }
    }
}

fn stop(env: &mut Environment, this: id) {
    let state = env.objc.borrow_mut::<Service>(this);
    let Some((op, run_loop, token)) = state.pending.take() else {
        return;
    };
    let delegate = state.delegate;
    let selector = env
        .objc
        .register_host_selector("_touchHLE_serviceReply:".into(), &mut env.mem);
    retain(env, this);
    ns_run_loop::cancel_perform_requests(env, run_loop, this, selector, token);
    if delegate != nil {
        if op == Operation::Search {
            if env.objc.object_has_method_named(
                &env.mem,
                delegate,
                "netServiceBrowserDidStopSearch:",
            ) {
                () = msg![env; delegate netServiceBrowserDidStopSearch:this];
            }
        } else if env
            .objc
            .object_has_method_named(&env.mem, delegate, "netServiceDidStop:")
        {
            () = msg![env; delegate netServiceDidStop:this];
        }
    }
    release(env, this);
}

fn reply(env: &mut Environment, this: id, token: id) {
    let state = env.objc.borrow_mut::<Service>(this);
    let Some((op, _, expected)) = state.pending else {
        return;
    };
    if token != expected {
        return;
    }
    state.pending = None;
    let delegate = state.delegate;
    let selector = match op {
        Operation::Search => "netServiceBrowser:didNotSearch:",
        Operation::Publish => "netService:didNotPublish:",
        Operation::Resolve => "netService:didNotResolve:",
    };
    if delegate == nil
        || !env
            .objc
            .object_has_method_named(&env.mem, delegate, selector)
    {
        return;
    }
    let code_key = ns_string::get_static_str(env, CODE);
    let domain_key = ns_string::get_static_str(env, DOMAIN);
    let code: id = msg_class![env; NSNumber numberWithInt:(-72000i32)]; // NSNetServicesUnknownError
    let domain: id = msg_class![env; NSNumber numberWithInt:SERVICES];
    let error =
        ns_dictionary::dict_from_keys_and_objects(env, &[(code_key, code), (domain_key, domain)]);
    match op {
        Operation::Search => {
            () = msg![env; delegate netServiceBrowser:this didNotSearch:error];
        }
        Operation::Publish => {
            () = msg![env; delegate netService:this didNotPublish:error];
        }
        Operation::Resolve => {
            () = msg![env; delegate netService:this didNotResolve:error];
        }
    }
    release(env, error);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation NSNetServiceBrowser: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Service>::default(), &mut env.mem)
}
- (id)delegate { env.objc.borrow::<Service>(this).delegate }
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<Service>(this).delegate = delegate; }
- (())searchForServicesOfType:(id)_kind inDomain:(id)_domain { start(env, this, Operation::Search) }
- (())searchForBrowsableDomains { start(env, this, Operation::Search) }
- (())searchForRegistrationDomains { start(env, this, Operation::Search) }
- (())_touchHLE_serviceReply:(id)token { reply(env, this, token) }
- (())stop { stop(env, this) }

@end

@implementation NSNetService: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Service>::default(), &mut env.mem)
}
- (id)initWithDomain:(id)domain type:(id)kind name:(id)name {
    msg![env; this initWithDomain:domain type:kind name:name port:(-1i32)]
}
- (id)initWithDomain:(id)domain type:(id)kind name:(id)name port:(i32)port {
    let domain: id = msg![env; domain copy];
    let kind: id = msg![env; kind copy];
    let name: id = msg![env; name copy];
    let state = env.objc.borrow_mut::<Service>(this);
    state.domain = domain;
    state.kind = kind;
    state.name = name;
    state.port = port;
    this
}
- (id)domain { env.objc.borrow::<Service>(this).domain }
- (id)type { env.objc.borrow::<Service>(this).kind }
- (id)name { env.objc.borrow::<Service>(this).name }
- (NSInteger)port { env.objc.borrow::<Service>(this).port }
- (id)hostName { nil }
- (id)addresses { nil }
- (id)delegate { env.objc.borrow::<Service>(this).delegate }
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<Service>(this).delegate = delegate; }
- (id)TXTRecordData { env.objc.borrow::<Service>(this).txt }
- (bool)setTXTRecordData:(id)data {
    let copy: id = msg![env; data copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Service>(this).txt, copy);
    release(env, old);
    true
}
- (())publish { start(env, this, Operation::Publish) }
- (())publishWithOptions:(NSUInteger)_options { start(env, this, Operation::Publish) }
- (())resolve { start(env, this, Operation::Resolve) }
- (())resolveWithTimeout:(NSTimeInterval)_timeout { start(env, this, Operation::Resolve) }
- (())_touchHLE_serviceReply:(id)token { reply(env, this, token) }
- (())stop { stop(env, this) }
- (())dealloc {
    let state = env.objc.borrow::<Service>(this);
    let objects = [state.domain, state.kind, state.name, state.txt];
    for object in objects { release(env, object); }
    env.objc.dealloc_object(this, &mut env.mem);
}

@end
};
