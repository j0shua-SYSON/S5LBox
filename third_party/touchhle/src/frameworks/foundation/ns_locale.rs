/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSLocale`.

use super::{ns_array, ns_string};
use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::core_foundation::cf_locale::{
    kCFLocaleCountryCode, kCFLocaleIdentifier, kCFLocaleLanguageCode,
};
use crate::objc::{
    autorelease, id, msg, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::window::{get_preferred_country_codes, get_preferred_language_codes};
use crate::Environment;

const NSLocaleCountryCode: &str = "NSLocaleCountryCode";
const NSLocaleLanguageCode: &str = "NSLocaleLanguageCode";
const NSLocaleIdentifier: &str = "NSLocaleIdentifier";

pub const CONSTANTS: ConstantExports = &[
    (
        "_NSLocaleDecimalSeparator",
        HostConstant::NSString("NSLocaleDecimalSeparator"),
    ),
    (
        "_NSLocaleGroupingSeparator",
        HostConstant::NSString("NSLocaleGroupingSeparator"),
    ),
    (
        "_NSLocaleCurrencyCode",
        HostConstant::NSString("NSLocaleCurrencyCode"),
    ),
    (
        "_NSLocaleCurrencySymbol",
        HostConstant::NSString("NSLocaleCurrencySymbol"),
    ),
    (
        "_NSLocaleCountryCode",
        HostConstant::NSString(NSLocaleCountryCode),
    ),
    (
        "_NSLocaleLanguageCode",
        HostConstant::NSString(NSLocaleLanguageCode),
    ),
    (
        "_NSLocaleIdentifier",
        HostConstant::NSString(NSLocaleIdentifier),
    ),
];

#[derive(Default)]
pub struct State {
    current_locale: Option<id>,
    system_locale: Option<id>,
    preferred_languages: Option<id>,
}
impl State {
    fn get(env: &mut Environment) -> &mut State {
        &mut env.framework_state.foundation.ns_locale
    }
}

/// Use `msg_class![env; NSLocale preferredLanguages]` rather than calling this
/// directly, because it may be slow and there is no caching.
fn get_preferred_languages(env: &mut Environment) -> Vec<String> {
    let options = env.options.as_ref();
    if let Some(ref preferred_languages) = options.preferred_languages {
        log!("The app requested your preferred languages. {:?} will reported based on your --preferred-languages= option.", preferred_languages);
        return preferred_languages.clone();
    }

    let languages = if options.headless {
        Vec::new()
    } else {
        get_preferred_language_codes(env)
    };
    if languages.is_empty() {
        let lang = "en".to_string();
        log!("The app requested your preferred languages. No information could be retrieved, so {:?} (English) will be reported.", lang);
        vec![lang]
    } else {
        log!("The app requested your preferred languages. {:?} will be reported based on your system language preferences.", languages);
        languages
    }
}

fn get_preferred_countries(env: &mut Environment) -> Vec<String> {
    let countries = if env.options.as_ref().headless {
        Vec::new()
    } else {
        get_preferred_country_codes(env)
    };
    if countries.is_empty() {
        let country = "US".to_string();
        log!("The app requested your current locale. No country information could be retrieved, so {:?} will be reported.", country);
        vec![country]
    } else {
        log!("The app requested your current locale. {:?} will be reported based on your system region settings.", countries);
        countries
    }
}

// Common language, script, region and variant forms accepted by NSLocale.
// Preserve ICU keyword text and avoid interpreting it as part of the region.
pub(crate) fn canonical_identifier(identifier: &str) -> String {
    let (base, keywords) = identifier.split_at(identifier.find('@').unwrap_or(identifier.len()));
    let mut parts = base.split(['-', '_']);
    let mut result = parts.next().unwrap_or_default().to_ascii_lowercase();
    for (i, part) in parts.enumerate() {
        result.push('_');
        if i == 0 && part.len() == 4 && part.bytes().all(|b| b.is_ascii_alphabetic()) {
            result.push_str(&part[..1].to_ascii_uppercase());
            result.push_str(&part[1..].to_ascii_lowercase());
        } else {
            result.push_str(&part.to_ascii_uppercase());
        }
    }
    result.push_str(keywords);
    result
}

fn region(identifier: &str) -> Option<&str> {
    identifier
        .split('@')
        .next()?
        .split('_')
        .skip(1)
        .find(|part| {
            (part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
                || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
        })
}

#[derive(Default)]
struct NSLocaleHostObject {
    identifier: id,
    /// `NSString *`
    country_code: id,
    /// `NSString *`
    language_code: id,
}
impl HostObject for NSLocaleHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSLocale: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<NSLocaleHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

// The documentation isn't clear about what the format of the strings should be,
// but Super Monkey Ball does `isEqualToString:` against "fr", "es", "de", "it"
// and "ja", and its locale detection works properly, so presumably they do not
// usually have region suffixes.
+ (id)preferredLanguages {
    if let Some(existing) = State::get(env).preferred_languages {
        existing
    } else {
        let langs = get_preferred_languages(env);
        let lang_ns_strings = langs.into_iter().map(|lang| ns_string::from_rust_string(env, lang)).collect();
        let new = ns_array::from_vec(env, lang_ns_strings);
        State::get(env).preferred_languages = Some(new);
        new
    }
}

+ (id)currentLocale {
    if let Some(locale) = State::get(env).current_locale {
        locale
    } else {
        let languages = get_preferred_languages(env);
        let mut name = canonical_identifier(languages.first().map(String::as_str).unwrap_or("en"));
        if region(&name).is_none() {
            let countries = get_preferred_countries(env);
            let offset = name.find('@').unwrap_or(name.len());
            name.insert_str(offset, &format!("_{}", countries[0]));
        }
        let identifier = ns_string::from_rust_string(env, name);
        let new_locale: id = msg![env; this alloc];
        let new_locale: id = msg![env; new_locale initWithLocaleIdentifier:identifier];
        release(env, identifier);
        State::get(env).current_locale = Some(new_locale);
        new_locale
    }
}
+ (id)autoupdatingCurrentLocale {
    // TODO: autoupdating part
    msg![env; this currentLocale]
}

+ (id)systemLocale {
    if let Some(locale) = State::get(env).system_locale {
        locale
    } else {
        let host_object = NSLocaleHostObject {
            // Was confirmed on the iOS Simulator
            country_code: nil,
            language_code: nil,
            identifier: ns_string::get_static_str(env, ""),
        };
        let new_locale = env.objc.alloc_object(
            this,
            Box::new(host_object),
            &mut env.mem
        );
        State::get(env).system_locale = Some(new_locale);
        new_locale
    }
}

+ (id)localeWithLocaleIdentifier:(id)string {
    let new: id = msg![env; this alloc];
    let locale: id = msg![env; new initWithLocaleIdentifier:string];
    autorelease(env, locale)
}

+ (id)canonicalLocaleIdentifierFromString:(id)string {
    if string == nil { return nil; }
    let name = canonical_identifier(&ns_string::to_rust_string(env, string));
    let result = ns_string::from_rust_string(env, name);
    autorelease(env, result)
}

- (id)initWithLocaleIdentifier:(id)string { // NSString *
    if string == nil { release(env, this); return nil; }
    let name = canonical_identifier(&ns_string::to_rust_string(env, string));
    let language = name.split(['_', '@']).next().unwrap_or_default();
    let language_code = if language.is_empty() { nil } else {
        ns_string::from_rust_string(env, language.to_owned())
    };
    let country_code = region(&name).map_or(nil, |s| ns_string::from_rust_string(env, s.to_owned()));
    let identifier = ns_string::from_rust_string(env, name);
    let previous = std::mem::replace(env.objc.borrow_mut::<NSLocaleHostObject>(this),
        NSLocaleHostObject { language_code, country_code, identifier });
    release(env, previous.identifier);
    release(env, previous.country_code);
    release(env, previous.language_code);
    this
}

- (())dealloc {
    let &NSLocaleHostObject { country_code, language_code, identifier } = env.objc.borrow::<NSLocaleHostObject>(this);
    release(env, identifier);
    release(env, country_code);
    release(env, language_code);
    env.objc.dealloc_object(this, &mut env.mem)
}

// NSCopying implementation
- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

- (id)localeIdentifier {
    let locale_id_key = ns_string::get_static_str(env, NSLocaleIdentifier);
    msg![env; this objectForKey:locale_id_key]
}

- (id)objectForKey:(id)key {
    let key_str: &str = &ns_string::to_rust_string(env, key).to_string();
    match key_str {
        "NSLocaleDecimalSeparator" | "NSLocaleGroupingSeparator" |
        "NSLocaleCurrencyCode" | "NSLocaleCurrencySymbol" => {
            let identifier = env.objc.borrow::<NSLocaleHostObject>(this).identifier;
            let symbols = super::ns_number_formatter::format::symbols(&ns_string::to_rust_string(env, identifier));
            ns_string::get_static_str(env, match key_str {
                "NSLocaleDecimalSeparator" => symbols.decimal,
                "NSLocaleGroupingSeparator" => symbols.grouping,
                "NSLocaleCurrencyCode" => symbols.code,
                _ => symbols.currency,
            })
        },
        // Note: this is not the cleanest separation between NS and CF parts
        // But it does work on the iOS Simulator
        // TODO: Define NSLocaleCountryCode _as_ kCFLocaleCountryCode
        NSLocaleCountryCode | kCFLocaleCountryCode => {
            let &NSLocaleHostObject { country_code, .. } = env.objc.borrow(this);
            country_code
        },
        // TODO: Define NSLocaleIdentifier _as_ kCFLocaleIdentifier
        NSLocaleIdentifier | kCFLocaleIdentifier => {
            env.objc.borrow::<NSLocaleHostObject>(this).identifier
        },
        NSLocaleLanguageCode | kCFLocaleLanguageCode => {
            let &NSLocaleHostObject { language_code, .. } = env.objc.borrow(this);
            language_code
        },
        _ => nil
    }
}

@end

};
