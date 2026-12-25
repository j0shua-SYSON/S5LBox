/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Time things including `CFAbsoluteTime`.

use super::cf_allocator::CFAllocatorRef;
use super::cf_locale::CFLocaleRef;
use super::cf_string::CFStringRef;
use super::CFComparisonResult;
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::CFTypeRef;
use crate::frameworks::foundation::{ns_string, ns_time_zone, NSTimeInterval};
use crate::libc::time::{timestamp_to_calendar_date_wide, tm, ZoneInfo};
use crate::mem::SafeRead;
use crate::objc::{msg, msg_class, nil, retain};
use crate::{impl_GuestRet_for_large_struct, Environment};
use std::ops::Add;
use std::time::{Duration, SystemTime};

/// Seconds between Unix and Apple's epochs
pub const SECS_FROM_UNIX_TO_APPLE_EPOCHS: u64 = 978_307_200;

/// The absolute reference date is 1 Jan 2001 00:00:00 GMT
pub fn apple_epoch() -> SystemTime {
    SystemTime::UNIX_EPOCH.add(Duration::from_secs(SECS_FROM_UNIX_TO_APPLE_EPOCHS))
}

pub type CFTimeInterval = NSTimeInterval;
pub type CFAbsoluteTime = CFTimeInterval;

#[derive(Copy, Clone, Debug, PartialEq)]
#[repr(C, packed)]
pub struct CFGregorianDate {
    pub year: i32,    // SInt32
    pub month: i8,    // SInt8
    pub day: i8,      // SInt8
    pub hours: i8,    // SInt8
    pub minutes: i8,  // SInt8
    pub seconds: f64, // double
}
unsafe impl SafeRead for CFGregorianDate {}
impl_GuestRet_for_large_struct!(CFGregorianDate);

/// Absolute time is measured in seconds relative to the absolute reference date
/// of Jan 1 2001 00:00:00 GMT.
pub(super) fn CFAbsoluteTimeGetCurrent(_env: &mut Environment) -> CFAbsoluteTime {
    crate::host::guest_wall_time()
        .duration_since(apple_epoch())
        .unwrap()
        .as_secs_f64()
}

type CFDateRef = CFTypeRef;
type CFDateFormatterRef = CFTypeRef;

fn CFDateCreate(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    at: CFAbsoluteTime,
) -> CFDateRef {
    let date: CFDateRef = msg_class![env; NSDate alloc];
    msg![env; date initWithTimeIntervalSinceReferenceDate:at]
}

fn CFDateGetAbsoluteTime(env: &mut Environment, date: CFDateRef) -> CFAbsoluteTime {
    msg![env; date timeIntervalSinceReferenceDate]
}

fn CFDateGetTimeIntervalSinceDate(
    env: &mut Environment,
    date: CFDateRef,
    other: CFDateRef,
) -> CFTimeInterval {
    msg![env; date timeIntervalSinceDate:other]
}

fn CFDateCompare(
    env: &mut Environment,
    date: CFDateRef,
    other: CFDateRef,
    _context: u32,
) -> CFComparisonResult {
    msg![env; date compare:other]
}

// Keep date patterns, default time zones and locale handling in one place.
fn CFDateFormatterCreate(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    locale: CFLocaleRef,
    date_style: i32,
    time_style: i32,
) -> CFDateFormatterRef {
    if !(0..=4).contains(&date_style) || !(0..=4).contains(&time_style) {
        return nil;
    }
    let formatter: CFDateFormatterRef = msg_class![env; NSDateFormatter alloc];
    let formatter: CFDateFormatterRef = msg![env; formatter init];
    if locale != nil {
        () = msg![env; formatter setLocale:locale];
    }
    let date_style = date_style as u32;
    let time_style = time_style as u32;
    () = msg![env; formatter setDateStyle:date_style];
    () = msg![env; formatter setTimeStyle:time_style];
    formatter
}

fn CFDateFormatterSetFormat(
    env: &mut Environment,
    formatter: CFDateFormatterRef,
    format: CFStringRef,
) {
    () = msg![env; formatter setDateFormat:format];
}

fn CFDateFormatterGetFormat(env: &mut Environment, formatter: CFDateFormatterRef) -> CFStringRef {
    msg![env; formatter dateFormat]
}

fn CFDateFormatterCreateStringWithDate(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    formatter: CFDateFormatterRef,
    date: CFDateRef,
) -> CFStringRef {
    let string = msg![env; formatter stringFromDate:date];
    retain(env, string)
}

fn CFDateFormatterCreateStringWithAbsoluteTime(
    env: &mut Environment,
    allocator: CFAllocatorRef,
    formatter: CFDateFormatterRef,
    at: CFAbsoluteTime,
) -> CFStringRef {
    let date = msg_class![env; NSDate dateWithTimeIntervalSinceReferenceDate:at];
    CFDateFormatterCreateStringWithDate(env, allocator, formatter, date)
}

type CFTimeZoneRef = CFTypeRef;

fn CFTimeZoneCopySystem(env: &mut Environment) -> CFTimeZoneRef {
    let zone = msg_class![env; NSTimeZone systemTimeZone];
    retain(env, zone)
}

fn CFTimeZoneCopyDefault(env: &mut Environment) -> CFTimeZoneRef {
    let zone = msg_class![env; NSTimeZone defaultTimeZone];
    retain(env, zone)
}

fn CFTimeZoneSetDefault(env: &mut Environment, zone: CFTimeZoneRef) {
    () = msg_class![env; NSTimeZone setDefaultTimeZone:zone];
}

fn CFTimeZoneCreateWithTimeIntervalFromGMT(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    interval: CFTimeInterval,
) -> CFTimeZoneRef {
    if !interval.is_finite() || interval.abs() > 64800.0 {
        return nil;
    }
    let offset = interval.round() as i32;
    let zone = msg_class![env; NSTimeZone timeZoneForSecondsFromGMT:offset];
    retain(env, zone)
}

fn CFTimeZoneCreateWithName(
    env: &mut Environment,
    _allocator: CFAllocatorRef,
    name: CFTypeRef,
    abbreviations: bool,
) -> CFTimeZoneRef {
    let zone = if abbreviations {
        msg_class![env; NSTimeZone timeZoneWithAbbreviation:name]
    } else {
        msg_class![env; NSTimeZone timeZoneWithName:name]
    };
    retain(env, zone)
}

fn CFTimeZoneGetName(env: &mut Environment, zone: CFTimeZoneRef) -> CFTypeRef {
    msg![env; zone name]
}

fn zone_info(env: &Environment, zone: CFTimeZoneRef, at: CFAbsoluteTime) -> ZoneInfo {
    ns_time_zone::info_at(
        env,
        zone,
        (at + SECS_FROM_UNIX_TO_APPLE_EPOCHS as f64).floor() as i64,
    )
}

fn CFTimeZoneGetSecondsFromGMT(
    env: &mut Environment,
    zone: CFTimeZoneRef,
    at: CFAbsoluteTime,
) -> CFTimeInterval {
    zone_info(env, zone, at).offset.into()
}

fn CFTimeZoneCopyAbbreviation(
    env: &mut Environment,
    zone: CFTimeZoneRef,
    at: CFAbsoluteTime,
) -> CFTypeRef {
    let info = zone_info(env, zone, at);
    ns_string::from_rust_string(env, info.name)
}

fn CFTimeZoneIsDaylightSavingTime(
    env: &mut Environment,
    zone: CFTimeZoneRef,
    at: CFAbsoluteTime,
) -> bool {
    zone_info(env, zone, at).daylight
}

fn gregorian(env: &Environment, at: CFAbsoluteTime, tz: CFTimeZoneRef) -> tm {
    let offset = zone_info(env, tz, at).offset;
    timestamp_to_calendar_date_wide(
        at.floor() as i64 + SECS_FROM_UNIX_TO_APPLE_EPOCHS as i64 + i64::from(offset),
    )
}

pub fn CFAbsoluteTimeGetGregorianDate(
    env: &mut Environment,
    at: CFAbsoluteTime,
    tz: CFTimeZoneRef,
) -> CFGregorianDate {
    let local = gregorian(env, at, tz);
    CFGregorianDate {
        year: 1900 + local.tm_year,
        month: (local.tm_mon + 1) as i8,
        day: local.tm_mday as i8,
        hours: local.tm_hour as i8,
        minutes: local.tm_min as i8,
        seconds: f64::from(local.tm_sec) + (at - at.floor()),
    }
}

fn CFAbsoluteTimeGetDayOfWeek(env: &mut Environment, at: CFAbsoluteTime, tz: CFTimeZoneRef) -> i32 {
    // Core Foundation numbers Monday as 1 and Sunday as 7.
    (gregorian(env, at, tz).weekday() + 6) % 7 + 1
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CFAbsoluteTimeGetCurrent()),
    export_c_func!(CFDateCreate(_, _)),
    export_c_func!(CFDateGetAbsoluteTime(_)),
    export_c_func!(CFDateGetTimeIntervalSinceDate(_, _)),
    export_c_func!(CFDateCompare(_, _, _)),
    export_c_func!(CFDateFormatterCreate(_, _, _, _)),
    export_c_func!(CFDateFormatterSetFormat(_, _)),
    export_c_func!(CFDateFormatterGetFormat(_)),
    export_c_func!(CFDateFormatterCreateStringWithDate(_, _, _)),
    export_c_func!(CFDateFormatterCreateStringWithAbsoluteTime(_, _, _)),
    export_c_func!(CFTimeZoneCopySystem()),
    export_c_func!(CFTimeZoneCopyDefault()),
    export_c_func!(CFTimeZoneSetDefault(_)),
    export_c_func!(CFTimeZoneCreateWithTimeIntervalFromGMT(_, _)),
    export_c_func!(CFTimeZoneCreateWithName(_, _, _)),
    export_c_func!(CFTimeZoneGetName(_)),
    export_c_func!(CFTimeZoneGetSecondsFromGMT(_, _)),
    export_c_func!(CFTimeZoneCopyAbbreviation(_, _)),
    export_c_func!(CFTimeZoneIsDaylightSavingTime(_, _)),
    export_c_func!(CFAbsoluteTimeGetGregorianDate(_, _)),
    export_c_func!(CFAbsoluteTimeGetDayOfWeek(_, _)),
];
