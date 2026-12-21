/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSURL`.

use super::ns_string::{from_rust_string, to_rust_string};
use super::NSUInteger;
use crate::fs::GuestPath;
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::borrow::Cow;

// NSURL keeps the caller's spelling for relativeString. The resolved URL
// and the decoded path are separate objects, both owned by the URL.
#[derive(Default)]
struct NSURLHostObject {
    absolute: id,
    relative: id,
    base: id,
    path: id,
    file: bool,
}
impl HostObject for NSURLHostObject {}

fn split_scheme(value: &str) -> (Option<&str>, &str) {
    if let Some((scheme, rest)) = value.split_once(':') {
        if scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && scheme
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
        {
            return (Some(scheme), rest);
        }
    }
    (None, value)
}

fn split_authority(value: &str) -> (Option<&str>, &str) {
    if let Some(rest) = value.strip_prefix("//") {
        let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        (Some(authority), path)
    } else {
        (None, value)
    }
}

fn path_part(value: &str) -> &str {
    let (_, path) = split_authority(split_scheme(value).1);
    path.split(['?', '#']).next().unwrap()
}

fn unescape(value: &str) -> Option<String> {
    let mut bytes = value.bytes();
    let mut decoded = Vec::with_capacity(value.len());
    while let Some(b) = bytes.next() {
        let b = if b == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            b
        };
        if b == 0 {
            return None;
        }
        decoded.push(b);
    }
    String::from_utf8(decoded).ok()
}

fn escape_path(value: &str) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~!$&'()*+,;=:@".contains(&b) {
            result.push(b.into());
        } else {
            write!(&mut result, "%{b:02X}").unwrap();
        }
    }
    result
}

// Resolve path segments before decoding percent escapes. In particular, an
// escaped '?' or '#' belongs to the name and never starts a URL component.
fn resolve_reference(base: &str, reference: &str) -> String {
    if split_scheme(reference).0.is_some() {
        return reference.to_string();
    }
    let (scheme, rest) = split_scheme(base);
    if reference.starts_with("//") {
        return scheme.map_or_else(|| reference.to_string(), |s| format!("{s}:{reference}"));
    }
    if reference.is_empty() || reference.starts_with('#') {
        return format!("{}{reference}", base.split('#').next().unwrap());
    }
    if reference.starts_with('?') {
        return format!("{}{reference}", base.split(['?', '#']).next().unwrap());
    }
    let (authority, tail) = split_authority(rest);
    let prefix = &base[..base.len() - tail.len()];
    let base_path = path_part(base);
    let (path, suffix) = reference.split_at(reference.find(['?', '#']).unwrap_or(reference.len()));
    let mut joined = String::new();
    if !path.starts_with('/') {
        if let Some(index) = base_path.rfind('/') {
            joined.push_str(&base_path[..=index]);
        } else if authority.is_some() {
            joined.push('/');
        }
    }
    joined.push_str(path);
    let absolute = joined.starts_with('/');
    let mut parts = Vec::new();
    for part in joined.split('/') {
        match part {
            "." => {}
            ".." if parts.len() > usize::from(absolute) && parts.last() != Some(&"..") => {
                parts.pop();
            }
            ".." if absolute => {}
            other => parts.push(other),
        }
    }
    if joined.ends_with("/.") || joined.ends_with("/..") {
        parts.push("");
    }
    format!("{prefix}{}{suffix}", parts.join("/"))
}

fn url_string(env: &mut Environment, url: id) -> Cow<'static, str> {
    let absolute = env.objc.borrow::<NSURLHostObject>(url).absolute;
    to_rust_string(env, absolute)
}

fn component(env: &mut Environment, value: Option<&str>) -> id {
    let Some(value) = value else { return nil };
    let value = from_rust_string(env, value.to_owned());
    autorelease(env, value)
}

fn make_url(env: &mut Environment, this: id, value: String, base: id) -> id {
    let relative = base != nil && split_scheme(&value).0.is_none();
    let absolute = if relative {
        resolve_reference(&url_string(env, base), &value)
    } else {
        value.clone()
    };
    let (scheme, rest) = split_scheme(&absolute);
    let file = scheme.is_some_and(|s| s.eq_ignore_ascii_case("file"));
    let (authority, _) = split_authority(rest);
    if file
        && (authority.is_some_and(|a| !a.is_empty() && !a.eq_ignore_ascii_case("localhost"))
            || !path_part(&absolute).starts_with('/'))
    {
        release(env, this);
        return nil;
    }
    let Some(path) = unescape(path_part(&absolute)) else {
        release(env, this);
        return nil;
    };
    let absolute = from_rust_string(env, absolute);
    let path = from_rust_string(env, path);
    let (relative, base) = if relative {
        (from_rust_string(env, value), retain(env, base))
    } else {
        (nil, nil)
    };
    *env.objc.borrow_mut(this) = NSURLHostObject {
        absolute,
        path,
        relative,
        base,
        file,
    };
    this
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSURL: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<NSURLHostObject>::default(), &mut env.mem)
}

+ (id)URLWithString:(id)url {
    msg![env; this URLWithString:url relativeToURL:nil]
}

+ (id)URLWithString:(id)url relativeToURL:(id)base {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithString:url relativeToURL:base];
    autorelease(env, new)
}
+ (id)fileURLWithPath:(id)path { // NSString*
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initFileURLWithPath:path];
    autorelease(env, new)
}

+ (id)fileURLWithPath:(id)path // NSString*
          isDirectory:(bool)is_dir {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initFileURLWithPath:path isDirectory:is_dir];
    autorelease(env, new)
}

- (())dealloc {
    let state = std::mem::take(env.objc.borrow_mut::<NSURLHostObject>(this));
    for item in [state.path, state.absolute, state.relative, state.base] {
        release(env, item);
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

- (id)initFileURLWithPath:(id)path {
    let directory = path != nil && to_rust_string(env, path).ends_with('/');
    msg![env; this initFileURLWithPath:path isDirectory:directory]
}

- (id)initFileURLWithPath:(id)path isDirectory:(bool)is_dir {
    if path == nil {
        release(env, this);
        return nil;
    }
    let path: id = msg![env; path stringByExpandingTildeInPath];
    let path = to_rust_string(env, path);
    if path.is_empty() || path.as_bytes().contains(&0) {
        release(env, this);
        return nil;
    }
    let mut absolute = if path.starts_with('/') {
        path.into_owned()
    } else {
        format!("{}/{}", env.fs.working_directory().as_str().trim_end_matches('/'), path)
    };
    if is_dir && !absolute.ends_with('/') { absolute.push('/'); }
    make_url(env, this, format!("file://localhost{}", escape_path(&absolute)), nil)
}

- (id)initWithString:(id)url {
    msg![env; this initWithString:url relativeToURL:nil]
}

- (id)initWithString:(id)url relativeToURL:(id)base {
    if url == nil {
        release(env, this);
        return nil;
    }
    let value = to_rust_string(env, url).into_owned();
    make_url(env, this, value, base)
}

- (bool)isFileURL {
    env.objc.borrow::<NSURLHostObject>(this).file
}

- (id)description {
    msg![env; this absoluteString]
}

- (id)path {
    env.objc.borrow::<NSURLHostObject>(this).path
}

- (id)lastPathComponent {
    let path: id = msg![env; this path];
    msg![env; path lastPathComponent]
}

- (id)pathExtension {
    let path: id = msg![env; this path];
    msg![env; path pathExtension]
}

- (id)absoluteString {
    env.objc.borrow::<NSURLHostObject>(this).absolute
}

- (id)relativeString {
    let state = env.objc.borrow::<NSURLHostObject>(this);
    if state.relative != nil { state.relative } else { state.absolute }
}

- (id)baseURL {
    env.objc.borrow::<NSURLHostObject>(this).base
}

- (id)absoluteURL {
    let state = env.objc.borrow::<NSURLHostObject>(this);
    if state.base == nil { return this; }
    let absolute = state.absolute;
    msg_class![env; NSURL URLWithString:absolute]
}

- (id)scheme {
    let url = url_string(env, this);
    component(env, split_scheme(&url).0)
}

- (id)host {
    let url = url_string(env, this);
    let host = split_authority(split_scheme(&url).1).0
        .map(|authority| authority.rsplit('@').next().unwrap())
        .and_then(|value| {
            if let Some(address) = value.strip_prefix('[') {
                address.split_once(']').map(|pair| pair.0)
            } else {
                value.split(':').next()
            }
        });
    component(env, host.filter(|name| !name.is_empty()))
}

- (id)port {
    let url = url_string(env, this);
    let port = split_authority(split_scheme(&url).1).0
        .map(|authority| authority.rsplit('@').next().unwrap())
        .and_then(|value| value.rsplit_once(':'))
        .and_then(|(_, number)| number.parse::<u16>().ok());
    match port {
        Some(port) => msg_class![env; NSNumber numberWithInt:(i32::from(port))],
        None => nil,
    }
}

- (id)query {
    let url = url_string(env, this);
    component(env, url.split('#').next().unwrap().split_once('?').map(|pair| pair.1))
}

- (id)fragment {
    let url = url_string(env, this);
    component(env, url.split_once('#').map(|pair| pair.1))
}

- (bool)getFileSystemRepresentation:(MutPtr<u8>)buffer maxLength:(NSUInteger)buffer_size {
    let state = env.objc.borrow::<NSURLHostObject>(this);
    if !state.file || buffer.is_null() || buffer_size == 0 {
        return false;
    }
    let path = state.path;
    msg![env; path getFileSystemRepresentation:buffer maxLength:buffer_size]
}

- (id)URLByAppendingPathComponent:(id)name {
    msg![env; this URLByAppendingPathComponent:name isDirectory:false]
}

- (id)URLByAppendingPathComponent:(id)name isDirectory:(bool)is_directory {
    if name == nil { return nil; }
    let url = url_string(env, this);
    let (before, suffix) = url.split_at(url.find(['?', '#']).unwrap_or(url.len()));
    let name = to_rust_string(env, name);
    let mut path = before.to_string();
    if !path.ends_with('/') { path.push('/'); }
    path.push_str(&escape_path(name.trim_start_matches('/')));
    if is_directory && !path.ends_with('/') { path.push('/'); }
    path.push_str(suffix);
    let value = component(env, Some(&path));
    msg_class![env; NSURL URLWithString:value]
}

- (id)URLByDeletingLastPathComponent {
    let url = url_string(env, this);
    let path = path_part(&url);
    if path.is_empty() || path == "/" { return this; }
    let stripped = path.trim_end_matches('/');
    let cut = stripped.rfind('/').map_or(0, |n| n + 1);
    let suffix = &url[url.find(['?', '#']).unwrap_or(url.len())..];
    let prefix = &url[..url.len() - suffix.len() - path.len()];
    let value = component(env, Some(&format!("{prefix}{}{suffix}", &path[..cut])));
    msg_class![env; NSURL URLWithString:value]
}

@end

// A caching layer a top of NSURL, it's OK to stub
// as we don't have yet a networking support
@implementation NSURLCache: NSObject
+ (id)sharedURLCache {
    // TODO
    nil
}
@end

};

/// Shortcut for host code, provides a view of a URL as a path.
/// TODO: Try to avoid allocating a new GuestPathBuf in more cases.
pub fn to_rust_path(env: &mut Environment, url: id) -> Option<Cow<'static, GuestPath>> {
    if url == nil || !msg![env; url isFileURL] {
        return None;
    }
    let path_string: id = msg![env; url path];

    Some(match to_rust_string(env, path_string) {
        Cow::Borrowed(path) => Cow::Borrowed(path.as_ref()),
        Cow::Owned(path_buf) => Cow::Owned(path_buf.into()),
    })
}

/// Some audio clients call URLWithString: with the absolute path from
/// NSBundle. Accept that guest path without changing isFileURL semantics.
pub(crate) fn audio_path(env: &mut Environment, url: id) -> Option<Cow<'static, GuestPath>> {
    if let Some(path) = to_rust_path(env, url) {
        return Some(path);
    }
    if url == nil {
        return None;
    }
    let string: id = msg![env; url absoluteString];
    if string == nil {
        return None;
    }
    let raw = to_rust_string(env, string);
    let path = absolute_media_path(&raw)?;
    Some(Cow::Owned(path.into()))
}

fn absolute_media_path(raw: &str) -> Option<String> {
    if !raw.starts_with('/') || raw.starts_with("//") {
        return None;
    }
    let path = unescape(path_part(raw))?;
    (!path.starts_with("//")).then_some(path)
}

#[test]
fn audio_urls_only_accept_local_absolute_paths() {
    assert_eq!(absolute_media_path("/App/A%20B.caf").as_deref(), Some("/App/A B.caf"));
    for path in ["relative", "//remote/audio", "/%2fremote", "https://example.invalid/audio", "/bad%00"] {
        assert!(absolute_media_path(path).is_none());
    }
}
