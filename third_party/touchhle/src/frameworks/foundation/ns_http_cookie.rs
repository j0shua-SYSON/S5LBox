/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! In-memory guest cookies. The offline transport never reads host storage
//! or sends headers over the network. Each app run has its own store.

use super::{
    ns_array,
    ns_string::{get_static_str, to_rust_string},
    NSUInteger,
};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct Cookie {
    properties: id,
    name: id,
    value: id,
    domain: id,
    path: id,
    secure: bool,
}
impl HostObject for Cookie {}

#[derive(Default)]
struct Storage {
    cookies: Vec<id>,
    policy: NSUInteger,
}
impl HostObject for Storage {}

fn domain_matches(host: &str, domain: &str) -> bool {
    let suffix = domain.strip_prefix('.').unwrap_or(domain);
    !suffix.is_empty()
        && (host.eq_ignore_ascii_case(suffix)
            || (domain.starts_with('.')
                && host
                    .to_ascii_lowercase()
                    .ends_with(&domain.to_ascii_lowercase())))
}

fn path_matches(url: &str, path: &str) -> bool {
    url == path
        || url
            .strip_prefix(path)
            .is_some_and(|tail| path.ends_with('/') || tail.starts_with('/'))
}

fn applies(env: &mut Environment, cookie: id, url: id, check_path: bool) -> bool {
    if url == nil || cookie == nil {
        return false;
    }
    let host: id = msg![env; url host];
    let domain: id = msg![env; cookie domain];
    if host == nil
        || domain == nil
        || !domain_matches(&to_rust_string(env, host), &to_rust_string(env, domain))
    {
        return false;
    }
    if !check_path {
        return true;
    }
    if msg![env; cookie isSecure] {
        let scheme: id = msg![env; url scheme];
        if scheme == nil || !to_rust_string(env, scheme).eq_ignore_ascii_case("https") {
            return false;
        }
    }
    let path: id = msg![env; url path];
    let scope: id = msg![env; cookie path];
    if scope == nil {
        return false;
    }
    let path = if path == nil {
        "/".into()
    } else {
        to_rust_string(env, path)
    };
    path_matches(
        if path.is_empty() { "/" } else { &path },
        &to_rust_string(env, scope),
    )
}

fn same_key(env: &mut Environment, a: id, b: id) -> bool {
    let a = env.objc.borrow::<Cookie>(a);
    let left = [a.name, a.domain, a.path];
    let b = env.objc.borrow::<Cookie>(b);
    let right = [b.name, b.domain, b.path];
    left.into_iter()
        .zip(right)
        .all(|(x, y)| msg![env; x isEqualToString:y])
}

fn filtered(env: &mut Environment, storage: id, url: Option<id>) -> id {
    let all = env.objc.borrow::<Storage>(storage).cookies.clone();
    let mut out = Vec::new();
    for cookie in all {
        if url.is_none_or(|url| applies(env, cookie, url, true)) {
            retain(env, cookie);
            out.push(cookie);
        }
    }
    let result = ns_array::from_vec(env, out);
    autorelease(env, result)
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation NSHTTPCookie: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Cookie>::default(), &mut env.mem)
}
+ (id)cookieWithProperties:(id)properties {
    let object: id = msg![env; this alloc];
    let object: id = msg![env; object initWithProperties:properties];
    autorelease(env, object)
}
+ (id)requestHeaderFieldsWithCookies:(id)items {
    let count: u32 = msg![env; items count];
    let mut fields = Vec::new();
    for i in 0..count {
        let cookie: id = msg![env; items objectAtIndex:i];
        let name: id = msg![env; cookie name];
        let value: id = msg![env; cookie value];
        if name != nil && value != nil {
            fields.push(format!("{}={}", to_rust_string(env,name), to_rust_string(env,value)));
        }
    }
    if fields.is_empty() { return msg_class![env; NSDictionary dictionary]; }
    let text = super::ns_string::from_rust_string(env, fields.join("; "));
    let result: id = msg_class![env; NSDictionary dictionaryWithObject:text forKey:(get_static_str(env,"Cookie"))];
    release(env,text);
    result
}
- (id)initWithProperties:(id)properties {
    let name: id = msg![env; properties objectForKey:(get_static_str(env,"Name"))];
    let value: id = msg![env; properties objectForKey:(get_static_str(env,"Value"))];
    let domain: id = msg![env; properties objectForKey:(get_static_str(env,"Domain"))];
    let path: id = msg![env; properties objectForKey:(get_static_str(env,"Path"))];
    let secure: id = msg![env; properties objectForKey:(get_static_str(env,"Secure"))];
    if [name,value,domain,path].contains(&nil) {
        release(env,this);
        return nil;
    }
    let secure: bool = secure != nil && msg![env; secure boolValue];
    let properties: id = msg![env; properties copy];
    for item in [name,value,domain,path] { retain(env,item); }
    *env.objc.borrow_mut::<Cookie>(this) = Cookie { properties,name,value,domain,path,secure };
    this
}
- (id)properties { env.objc.borrow::<Cookie>(this).properties }
- (id)name { env.objc.borrow::<Cookie>(this).name }
- (id)value { env.objc.borrow::<Cookie>(this).value }
- (id)domain { env.objc.borrow::<Cookie>(this).domain }
- (id)path { env.objc.borrow::<Cookie>(this).path }
- (bool)isSecure { env.objc.borrow::<Cookie>(this).secure }
- (bool)isSessionOnly { true }
- (id)copyWithZone:(NSZonePtr)_zone { retain(env,this) }
- (())dealloc {
    let c = env.objc.borrow::<Cookie>(this);
    for obj in [c.properties,c.name,c.value,c.domain,c.path] { release(env,obj); }
    env.objc.dealloc_object(this,&mut env.mem)
}
@end

@implementation NSHTTPCookieStorage: NSObject
+ (id)sharedHTTPCookieStorage {
    if let Some(store) = env.framework_state.foundation.cookie_storage { return store; }
    let store: id = msg![env; this new];
    env.framework_state.foundation.cookie_storage = Some(store);
    store
}
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Storage>::default(), &mut env.mem)
}
- (NSUInteger)cookieAcceptPolicy { env.objc.borrow::<Storage>(this).policy }
- (())setCookieAcceptPolicy:(NSUInteger)policy { env.objc.borrow_mut::<Storage>(this).policy = policy; }
- (id)cookies { filtered(env, this, None) }
- (id)cookiesForURL:(id)url { filtered(env, this, Some(url)) }
- (())deleteCookie:(id)cookie {
    if cookie == nil { return; }
    let cookies = env.objc.borrow::<Storage>(this).cookies.clone();
    if let Some(i) = cookies.iter().position(|&v| v == cookie || same_key(env,v,cookie)) {
        let old = env.objc.borrow_mut::<Storage>(this).cookies.remove(i);
        release(env,old);
    }
}
- (())setCookie:(id)cookie {
    if cookie == nil || env.objc.borrow::<Storage>(this).policy == 1 { return; }
    retain(env,cookie);
    () = msg![env; this deleteCookie:cookie];
    env.objc.borrow_mut::<Storage>(this).cookies.push(cookie);
}
- (())setCookies:(id)cookies forURL:(id)url mainDocumentURL:(id)main {
    let count: u32 = msg![env; cookies count];
    let policy = env.objc.borrow::<Storage>(this).policy;
    for index in 0..count {
        let cookie: id = msg![env; cookies objectAtIndex:index];
        if applies(env,cookie,url,false) && (policy != 2 || applies(env,cookie,main,false)) {
            () = msg![env; this setCookie:cookie];
        }
    }
}
- (())dealloc {
    let items=std::mem::take(&mut env.objc.borrow_mut::<Storage>(this).cookies);
    for item in items { release(env,item); }
    env.objc.dealloc_object(this,&mut env.mem)
}
@end
};

#[test]
fn local_cookie_scope() {
    assert!(domain_matches("a.example.invalid", ".example.invalid"));
    assert!(domain_matches("EXAMPLE.invalid", ".example.invalid"));
    assert!(!domain_matches("a.example.invalid", "example.invalid"));
    assert!(!domain_matches("notexample.invalid", ".example.invalid"));
    assert!(path_matches("/news/today", "/news"));
    assert!(!path_matches("/newsletter", "/news"));
}
