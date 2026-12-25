/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSURLRequest and NSMutableURLRequest`.

use super::{ns_string, NSTimeInterval, NSUInteger};
use crate::frameworks::foundation::ns_string::to_rust_string;
use crate::objc::{
    autorelease, id, nil, objc_classes, release, ClassExports, HostObject, NSZonePtr,
};
use crate::{msg, msg_class};

type NSURLRequestCachePolicy = NSUInteger;
const NSURLRequestUseProtocolCachePolicy: NSURLRequestCachePolicy = 0;

struct NSURLRequestHostObject {
    /// `NSURL*`
    url: id,
    cache_policy: NSURLRequestCachePolicy,
    timeout_interval: NSTimeInterval,
    handle_cookies: bool,
    // Request components
    /// `NSString*`
    http_method: id,
    /// `NSData*`
    http_body: id,
    // Header fields
    /// `NSDictionary*`
    http_header_fields: id,
}
impl HostObject for NSURLRequestHostObject {}

fn copy_request(env: &mut crate::Environment, request: id, mutable: bool) -> id {
    let &NSURLRequestHostObject {
        url,
        cache_policy,
        timeout_interval,
        http_method,
        http_body,
        handle_cookies,
        http_header_fields,
    } = env.objc.borrow(request);
    let copy: id = if mutable {
        msg_class![env; NSMutableURLRequest alloc]
    } else {
        msg_class![env; NSURLRequest alloc]
    };
    let copy: id =
        msg![env; copy initWithURL:url cachePolicy:cache_policy timeoutInterval:timeout_interval];
    if copy == nil {
        return nil;
    }
    let fields: id = msg![env; http_header_fields mutableCopy];
    let method: id = msg![env; http_method copy];
    let body: id = msg![env; http_body copy];
    let state = env.objc.borrow_mut::<NSURLRequestHostObject>(copy);
    let previous = std::mem::replace(&mut state.http_header_fields, fields);
    let original = std::mem::replace(&mut state.http_method, method);
    state.http_body = body;
    state.handle_cookies = handle_cookies;
    release(env, previous);
    release(env, original);
    copy
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSURLRequest: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    // TODO: this should be mutable _only_ in the subclass
    // TODO: fill default headers
    let http_header_fields: id = msg_class![env; NSMutableDictionary new];
    let host_object = Box::new(NSURLRequestHostObject {
        url: nil,
        cache_policy: NSURLRequestUseProtocolCachePolicy,
        timeout_interval: 60.0,
        handle_cookies: true,
        http_method: ns_string::get_static_str(env, "GET"),
        http_body: nil,
        http_header_fields,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)requestWithURL:(id)url {
    msg![env; this requestWithURL:url
                      cachePolicy:NSURLRequestUseProtocolCachePolicy
                  timeoutInterval:60.0]
}

+ (id)requestWithURL:(id)url
         cachePolicy:(NSURLRequestCachePolicy)cache_policy
     timeoutInterval:(NSTimeInterval)timeout_interval {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithURL:url
                                cachePolicy:cache_policy
                            timeoutInterval:timeout_interval];
    autorelease(env, new)
}

- (id)initWithURL:(id)url
        cachePolicy:(NSURLRequestCachePolicy)cache_policy
    timeoutInterval:(NSTimeInterval)timeout_interval {
    if url == nil {
        release(env, this);
        return nil;
    }
    // Constructing a request does not perform I/O. Offline failures belong
    // to the loader, so clients can receive an NSError and finish normally.
    let url_copy = msg![env; url copy];
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).url = url_copy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).cache_policy = cache_policy;
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).timeout_interval = timeout_interval;

    this
}

- (id)initWithURL:(id)url {
    msg![env; this initWithURL:url
                   cachePolicy:NSURLRequestUseProtocolCachePolicy
               timeoutInterval:60.0f64]
}

- (id)copyWithZone:(NSZonePtr)_zone {
    copy_request(env, this, false)
}

- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    copy_request(env, this, true)
}

- (id)URL {
    env.objc.borrow::<NSURLRequestHostObject>(this).url
}
- (NSTimeInterval)timeoutInterval {
    env.objc.borrow::<NSURLRequestHostObject>(this).timeout_interval
}
- (NSURLRequestCachePolicy)cachePolicy {
    env.objc.borrow::<NSURLRequestHostObject>(this).cache_policy
}
- (bool)HTTPShouldHandleCookies { env.objc.borrow::<NSURLRequestHostObject>(this).handle_cookies }
- (id)HTTPMethod {
    env.objc.borrow::<NSURLRequestHostObject>(this).http_method
}
- (id)allHTTPHeaderFields {
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    let copy: id = msg![env; fields copy];
    autorelease(env, copy)
}
- (id)valueForHTTPHeaderField:(id)field {
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    let Some(key) = header_key(env, fields, field) else { return nil };
    msg![env; fields objectForKey:key]
}
- (id)HTTPBody {
    env.objc.borrow::<NSURLRequestHostObject>(this).http_body
}

- (())dealloc {
    log_dbg!("[(NSURLRequest*){:?} dealloc]", this);
    let &NSURLRequestHostObject {
        url,
        http_method,
        http_body,
        http_header_fields,
        ..
    } = env.objc.borrow(this);
    release(env, url);
    release(env, http_method);
    release(env, http_body);
    release(env, http_header_fields);
    env.objc.dealloc_object(this, &mut env.mem)
}

@end

@implementation NSMutableURLRequest: NSURLRequest

- (())setCachePolicy:(NSURLRequestCachePolicy)cache_policy {
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).cache_policy = cache_policy;
}

- (())setTimeoutInterval:(NSTimeInterval)timeout_interval {
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).timeout_interval = timeout_interval;
}

- (())setHTTPShouldHandleCookies:(bool)enabled {
    env.objc.borrow_mut::<NSURLRequestHostObject>(this).handle_cookies = enabled;
}
- (())setHTTPMethod:(id)http_method { // NSString *
    let http_method_copy = msg![env; http_method copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_http_method = std::mem::replace(&mut host_obj.http_method, http_method_copy);
    release(env, old_http_method);
    // No need to retain http_method as we made a copy
}

- (())setHTTPBody:(id)http_body { // NSData *
    let http_body_copy = msg![env; http_body copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_http_body = std::mem::replace(&mut host_obj.http_body, http_body_copy);
    release(env, old_http_body);
    // No need to retain http_body as we made a copy
}

- (())setURL:(id)url { // NSURL *
    let url_copy = msg![env; url copy];

    let host_obj = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old_url = std::mem::replace(&mut host_obj.url, url_copy);
    release(env, old_url);
    // No need to retain url_copy as we made a copy
}

- (())setAllHTTPHeaderFields:(id)fields {
    let copy: id = if fields == nil {
        msg_class![env; NSMutableDictionary new]
    } else {
        msg![env; fields mutableCopy]
    };
    let state = env.objc.borrow_mut::<NSURLRequestHostObject>(this);
    let old = std::mem::replace(&mut state.http_header_fields, copy);
    release(env, old);
}

- (())setValue:(id)value // NSString *
    forHTTPHeaderField:(id)field { // NSString *
    let fields = env.objc.borrow::<NSURLRequestHostObject>(this).http_header_fields;
    let key = header_key(env, fields, field).unwrap_or(field);
    if value == nil {
        () = msg![env; fields removeObjectForKey:key];
    } else {
        let copy: id = msg![env; value copy];
        () = msg![env; fields setObject:copy forKey:key];
        release(env, copy);
    }
}

- (())addValue:(id)value // NSString *
    forHTTPHeaderField:(id)field { // NSString *
    if value == nil { return; }
    let existing: id = msg![env; this valueForHTTPHeaderField:field];
    if existing == nil {
        () = msg![env; this setValue:value forHTTPHeaderField:field];
    } else {
        let combined = format!("{},{}",to_rust_string(env,existing),to_rust_string(env,value));
        let combined = ns_string::from_rust_string(env,combined);
        () = msg![env; this setValue:combined forHTTPHeaderField:field];
        release(env,combined);
    }
}

@end

};

// Preserve the spelling used by the first setter, including in allHTTPHeaderFields.
fn header_key(env: &mut crate::Environment, fields: id, field: id) -> Option<id> {
    let keys: id = msg![env; fields allKeys];
    let count: NSUInteger = msg![env; keys count];
    let wanted = to_rust_string(env, field);
    (0..count).find_map(|i| {
        let key: id = msg![env; keys objectAtIndex:i];
        to_rust_string(env, key)
            .eq_ignore_ascii_case(&wanted)
            .then_some(key)
    })
}
