/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! NSTimeZone. Guest default overrides stay local to the current Environment.
use crate::frameworks::foundation::{ns_string, NSInteger};
use crate::libc::time::{offset_name, system_zone_at, ZoneInfo};
use crate::objc::{
    autorelease, id, msg, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::Environment;
use std::time::UNIX_EPOCH;

#[cfg(target_vendor = "apple")]
mod apple;

#[derive(Default)]
pub struct State {
    system_time_zone: id,
    default_time_zone: id,
}

#[derive(Default)]
enum Rules {
    #[default]
    System,
    Fixed(i32),
    #[cfg(target_vendor = "apple")]
    Named(apple::NativeZone),
}

#[derive(Default)]
struct NSTimeZoneHostObject {
    name: id,
    rules: Rules,
}
impl HostObject for NSTimeZoneHostObject {}

fn now() -> i64 {
    crate::host::guest_wall_time()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn system_name() -> String {
    #[cfg(target_vendor = "apple")]
    if let Some(name) = apple::NativeZone::system_name() {
        return name;
    }
    offset_name(system_zone_at(now()).offset)
}

fn parse_offset(name: &str) -> Option<i32> {
    let rest = if matches!(name, "Z" | "Etc/UTC" | "Etc/GMT") {
        ""
    } else {
        name.strip_prefix("GMT")
            .or_else(|| name.strip_prefix("UTC"))?
    };
    if rest.is_empty() {
        return Some(0);
    }
    let sign = match rest.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &rest[1..];
    if !digits.is_ascii() {
        return None;
    }
    let (h, m) = if let Some((h, m)) = digits.split_once(':') {
        if m.len() != 2 {
            return None;
        }
        (h, m)
    } else if (3..=4).contains(&digits.len()) {
        digits.split_at(digits.len() - 2)
    } else {
        (digits, "00")
    };
    if !(1..=2).contains(&h.len()) || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours = h.parse::<i32>().ok()?;
    let minutes = m.parse::<i32>().ok()?;
    let offset = hours * 3600 + minutes * 60;
    (minutes < 60 && offset <= 18 * 3600).then_some(sign * offset)
}

fn rules_for(name: &str) -> Option<Rules> {
    if let Some(offset) = parse_offset(name) {
        return Some(Rules::Fixed(offset));
    }
    #[cfg(target_vendor = "apple")]
    if let Some(zone) = apple::NativeZone::named(name) {
        return Some(Rules::Named(zone));
    }
    None
}

pub(crate) fn info_at(env: &Environment, zone: id, unix: i64) -> ZoneInfo {
    if zone == nil {
        return ZoneInfo {
            offset: 0,
            daylight: false,
            name: "GMT".to_string(),
        };
    }
    let state = env.objc.borrow::<NSTimeZoneHostObject>(zone);
    match &state.rules {
        Rules::System => system_zone_at(unix),
        Rules::Fixed(offset) => ZoneInfo {
            offset: *offset,
            daylight: false,
            name: offset_name(*offset),
        },
        #[cfg(target_vendor = "apple")]
        Rules::Named(zone) => zone.at(unix),
    }
}

fn info_for_date(env: &mut Environment, zone: id, date: id) -> ZoneInfo {
    let seconds = if date == nil {
        now()
    } else {
        let unix: f64 = msg![env; date timeIntervalSince1970];
        unix.floor() as i64
    };
    info_at(env, zone, seconds)
}

fn initialize(env: &mut Environment, this: id, name: id, rules: Rules) -> id {
    let copy: id = msg![env; name copy];
    let zone = env.objc.borrow_mut::<NSTimeZoneHostObject>(this);
    let old = std::mem::replace(&mut zone.name, copy);
    zone.rules = rules;
    release(env, old);
    this
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation NSTimeZone: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<NSTimeZoneHostObject>::default(), &mut env.mem)
}

+ (id)timeZoneWithName:(id)name {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithName:name];
    autorelease(env, new)
}

+ (id)timeZoneWithAbbreviation:(id)name {
    msg![env; this timeZoneWithName:name]
}

+ (id)timeZoneForSecondsFromGMT:(NSInteger)offset {
    if offset.unsigned_abs() > 18*3600 { return nil; }
    let offset = (offset as f64 / 60.0).round() as i32 * 60;
    let name = ns_string::from_rust_string(env, offset_name(offset));
    let zone: id = msg![env; this alloc];
    initialize(env, zone, name, Rules::Fixed(offset));
    release(env,name);
    autorelease(env,zone)
}

+ (id)localTimeZone {
    msg![env; this defaultTimeZone]
}

+ (id)systemTimeZone {
    let old = env.framework_state.foundation.ns_time_zone.system_time_zone;
    if old != nil { return old; }
    let new: id = msg![env; this alloc];
    let name = ns_string::from_rust_string(env, system_name());
    initialize(env,new,name,Rules::System);
    release(env,name);
    env.framework_state.foundation.ns_time_zone.system_time_zone = new;
    new
}

+ (())resetSystemTimeZone {
    let old = std::mem::replace(&mut env.framework_state.foundation.ns_time_zone.system_time_zone, nil);
    autorelease(env,old);
}

+ (id)defaultTimeZone {
    let zone = env.framework_state.foundation.ns_time_zone.default_time_zone;
    if zone == nil { msg![env; this systemTimeZone] } else { zone }
}

+ (())setDefaultTimeZone:(id)zone {
    retain(env, zone);
    let old = std::mem::replace(&mut env.framework_state.foundation.ns_time_zone.default_time_zone, zone);
    release(env, old);
}

- (())dealloc {
    let name = env.objc.borrow::<NSTimeZoneHostObject>(this).name;
    release(env,name);
    env.objc.dealloc_object(this,&mut env.mem);
}

- (id)initWithName:(id)name {
    if name != nil {
        if let Some(rules) = rules_for(&ns_string::to_rust_string(env,name)) {
            return initialize(env,this,name,rules);
        }
    }
    release(env,this);
    nil
}

- (id)name { env.objc.borrow::<NSTimeZoneHostObject>(this).name }
- (id)description {
    let name: id = msg![env; this name];
    let name = ns_string::to_rust_string(env, name);
    let info = info_at(env, this, now());
    let daylight = if info.daylight { " (daylight)" } else { "" };
    let text = format!("{name} ({}) offset {}{daylight}", info.name, info.offset);
    let description = ns_string::from_rust_string(env, text);
    autorelease(env, description)
}
- (id)abbreviation { msg![env; this abbreviationForDate:nil] }
- (id)abbreviationForDate:(id)date {
    let info = info_for_date(env,this,date);
    let name = ns_string::from_rust_string(env,info.name);
    autorelease(env,name)
}
- (NSInteger)secondsFromGMT { info_at(env,this,now()).offset }
- (NSInteger)secondsFromGMTForDate:(id)date { info_for_date(env,this,date).offset }
- (bool)isDaylightSavingTime { info_at(env,this,now()).daylight }
- (bool)isDaylightSavingTimeForDate:(id)date { info_for_date(env,this,date).daylight }
- (id)copyWithZone:(NSZonePtr)_zone { retain(env,this) }
@end
};

#[test]
fn explicit_offsets() {
    assert_eq!(parse_offset("GMT"), Some(0));
    assert_eq!(parse_offset("UTC+05:45"), Some(20700));
    assert_eq!(parse_offset("GMT-0330"), Some(-12600));
    for invalid in [
        "",
        "UTC+5:61",
        "GMT+18:01",
        "GMT++9",
        "GMT+20:0",
        "UTC+0a01",
    ] {
        assert_eq!(parse_offset(invalid), None);
    }
}
