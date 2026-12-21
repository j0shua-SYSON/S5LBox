/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Access the host's IANA time zone database without altering process TZ.
//! No native object or pointer crosses the guest boundary.
use crate::frameworks::core_foundation::time::SECS_FROM_UNIX_TO_APPLE_EPOCHS;
use crate::libc::time::{offset_name, ZoneInfo};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::{null, NonNull};

type Ref = *const c_void;
const UTF8: u32 = 0x08000100;
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFTimeZoneCopySystem() -> Ref;
    fn CFTimeZoneCreateWithName(allocator: Ref, name: Ref, abbreviations: u8) -> Ref;
    fn CFTimeZoneGetName(zone: Ref) -> Ref;
    fn CFTimeZoneGetSecondsFromGMT(zone: Ref, date: f64) -> f64;
    fn CFTimeZoneCopyAbbreviation(zone: Ref, date: f64) -> Ref;
    fn CFTimeZoneIsDaylightSavingTime(zone: Ref, date: f64) -> u8;
    fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
    fn CFStringGetCString(string: Ref, buffer: *mut c_char, length: isize, encoding: u32) -> u8;
    fn CFRelease(object: Ref);
}

fn string(value: Ref) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let mut buffer = [0 as c_char; 256];
    // SAFETY: value is a borrowed CFString from a live zone. Successful
    // conversion writes a terminated string within buffer.
    unsafe {
        if CFStringGetCString(value, buffer.as_mut_ptr(), buffer.len() as isize, UTF8) == 0 {
            return None;
        }
        Some(
            CStr::from_ptr(buffer.as_ptr())
                .to_string_lossy()
                .into_owned(),
        )
    }
}

pub(super) struct NativeZone(NonNull<c_void>);
impl Drop for NativeZone {
    fn drop(&mut self) {
        // SAFETY: Both constructors return a single Create/Copy ownership.
        unsafe { CFRelease(self.0.as_ptr()) }
    }
}

impl NativeZone {
    pub(super) fn system_name() -> Option<String> {
        // SAFETY: Copy holds the time zone until its borrowed name is copied.
        unsafe {
            let zone = Self(NonNull::new(CFTimeZoneCopySystem().cast_mut())?);
            string(CFTimeZoneGetName(zone.0.as_ptr()))
        }
    }
    pub(super) fn named(name: &str) -> Option<Self> {
        let name = CString::new(name).ok()?;
        // SAFETY: The backing bytes live through CFString creation. The zone
        // owns its data before releasing the temporary string.
        unsafe {
            let value = CFStringCreateWithCString(null(), name.as_ptr(), UTF8);
            if value.is_null() {
                return None;
            }
            let result = CFTimeZoneCreateWithName(null(), value, 1);
            CFRelease(value);
            Some(Self(NonNull::new(result.cast_mut())?))
        }
    }
    pub(super) fn at(&self, unix: i64) -> ZoneInfo {
        let date = unix as f64 - SECS_FROM_UNIX_TO_APPLE_EPOCHS as f64;
        // SAFETY: self holds a valid native CFTimeZone. CopyAbbreviation
        // returns a separately owned, potentially null CFString.
        unsafe {
            let zone = self.0.as_ptr();
            let offset = CFTimeZoneGetSecondsFromGMT(zone, date) as i32;
            let daylight = CFTimeZoneIsDaylightSavingTime(zone, date) != 0;
            let abbr = CFTimeZoneCopyAbbreviation(zone, date);
            let name = string(abbr).unwrap_or_else(|| offset_name(offset));
            if !abbr.is_null() {
                CFRelease(abbr);
            }
            ZoneInfo {
                offset,
                daylight,
                name,
            }
        }
    }
}
