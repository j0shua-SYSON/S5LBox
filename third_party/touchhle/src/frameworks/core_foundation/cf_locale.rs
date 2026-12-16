/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CFLocale`

use super::cf_allocator::{kCFAllocatorDefault, CFAllocatorRef};
use super::cf_array::CFArrayRef;
use super::cf_string::CFStringRef;
use super::CFTypeRef;
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::foundation::{ns_locale, ns_string};
use crate::objc::{id, msg, msg_class};
use crate::Environment;

type CFLocaleIdentifier = CFStringRef;
/// `NSLocale` is toll-free bridged with `CFLocaleRef`
pub(super) type CFLocaleRef = CFTypeRef;
type CFLocaleKey = CFStringRef;

pub const kCFLocaleCountryCode: &str = "kCFLocaleCountryCodeKey";
pub const kCFLocaleLanguageCode: &str = "kCFLocaleLanguageCodeKey";
pub const kCFLocaleIdentifier: &str = "kCFLocaleIdentifierKey";

pub const CONSTANTS: ConstantExports = &[
    (
        "_kCFLocaleDecimalSeparator",
        HostConstant::NSString("NSLocaleDecimalSeparator"),
    ),
    (
        "_kCFLocaleGroupingSeparator",
        HostConstant::NSString("NSLocaleGroupingSeparator"),
    ),
    (
        "_kCFLocaleCurrencyCode",
        HostConstant::NSString("NSLocaleCurrencyCode"),
    ),
    (
        "_kCFLocaleCurrencySymbol",
        HostConstant::NSString("NSLocaleCurrencySymbol"),
    ),
    (
        "_kCFLocaleCountryCode",
        HostConstant::NSString(kCFLocaleCountryCode),
    ),
    (
        "_kCFLocaleLanguageCode",
        HostConstant::NSString(kCFLocaleLanguageCode),
    ),
    (
        "_kCFLocaleIdentifier",
        HostConstant::NSString(kCFLocaleIdentifier),
    ),
];

fn CFLocaleCopyCurrent(env: &mut Environment) -> CFLocaleRef {
    let locale: id = msg_class![env; NSLocale currentLocale];
    msg![env; locale copy]
}

fn CFLocaleCopyPreferredLanguages(env: &mut Environment) -> CFArrayRef {
    let arr = msg_class![env; NSLocale preferredLanguages];
    msg![env; arr copy]
}

fn CFLocaleCreate(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    locale_identifier: CFLocaleIdentifier,
) -> CFLocaleRef {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    let new: id = msg_class![env; NSLocale alloc];
    msg![env; new initWithLocaleIdentifier:locale_identifier]
}

fn CFLocaleCreateCanonicalLocaleIdentifierFromString(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    locale_identifier: CFStringRef,
) -> CFLocaleIdentifier {
    assert!(allocator == kCFAllocatorDefault || env.mem.read(allocator).is_system_default()); // unimplemented
    if locale_identifier.is_null() {
        return locale_identifier;
    }
    let name = ns_locale::canonical_identifier(&ns_string::to_rust_string(env, locale_identifier));
    ns_string::from_rust_string(env, name)
}

fn CFLocaleGetIdentifier(env: &mut Environment, locale: CFLocaleRef) -> CFLocaleIdentifier {
    msg![env; locale localeIdentifier]
}

fn CFLocaleGetSystem(env: &mut Environment) -> CFLocaleRef {
    msg_class![env; NSLocale systemLocale]
}

fn CFLocaleGetValue(env: &mut Environment, locale: CFLocaleRef, key: CFLocaleKey) -> CFTypeRef {
    msg![env; locale objectForKey:key]
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFLocaleCopyCurrent()),
    export_c_func!(CFLocaleCopyPreferredLanguages()),
    export_c_func!(CFLocaleCreate(_, _)),
    export_c_func!(CFLocaleCreateCanonicalLocaleIdentifierFromString(_, _)),
    export_c_func!(CFLocaleGetSystem()),
    export_c_func!(CFLocaleGetIdentifier(_)),
    export_c_func!(CFLocaleGetValue(_, _)),
];
