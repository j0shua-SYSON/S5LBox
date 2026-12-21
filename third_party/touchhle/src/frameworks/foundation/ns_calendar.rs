/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Gregorian NSCalendar and NSDateComponents for the early Foundation API.
use super::{ns_string, ns_time_zone, NSInteger, NSNotFound, NSUInteger};
use crate::dyld::{ConstantExports, HostConstant};
use crate::libc::time::{
    calendar_date_to_timestamp_wide as civil, timestamp_to_calendar_date_wide as breakdown, tm,
};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;

const GREGORIAN: &str = "gregorian";
pub const CONSTANTS: ConstantExports =
    &[("_NSGregorianCalendar", HostConstant::NSString(GREGORIAN))];

#[derive(Default, Clone)]
struct Calendar {
    zone: id,
    locale: id,
}
impl HostObject for Calendar {}

// Unit bits start at 1 in the iPhone OS SDK. An unspecified component
// differs from zero (e.g. a requested midnight versus an omitted hour).
const ERA: usize = 1;
const YEAR: usize = 2;
const MONTH: usize = 3;
const DAY: usize = 4;
const HOUR: usize = 5;
const MINUTE: usize = 6;
const SECOND: usize = 7;
const WEEK: usize = 8;
const WEEKDAY: usize = 9;
const WEEKDAY_ORDINAL: usize = 10;
const QUARTER: usize = 11;

#[derive(Clone)]
struct Components([i32; 12]);
impl Default for Components {
    fn default() -> Self {
        Self([NSNotFound; 12])
    }
}
impl HostObject for Components {}
impl Components {
    fn get(&self, unit: usize, fallback: i32) -> i32 {
        if self.0[unit] == NSNotFound {
            fallback
        } else {
            self.0[unit]
        }
    }
    fn extract(date: tm, units: u32) -> Self {
        let year = date.tm_year + 1900;
        let start = civil(date) - 86400 * i64::from(date.tm_mday - 1);
        let mut january = breakdown(start);
        january.tm_mon = 0;
        let jan = civil(january);
        let day_of_year = (civil(date) - jan) / 86400;
        let week = (day_of_year as i32 + breakdown(jan).weekday()) / 7 + 1;
        let mut parts = Self([
            NSNotFound,
            (year > 0).into(),
            if year > 0 { year } else { 1 - year },
            date.tm_mon + 1,
            date.tm_mday,
            date.tm_hour,
            date.tm_min,
            date.tm_sec,
            week,
            date.weekday() + 1,
            (date.tm_mday - 1) / 7 + 1,
            date.tm_mon / 3 + 1,
        ]);
        for (index, value) in parts.0.iter_mut().enumerate() {
            if units & (1 << index) == 0 {
                *value = NSNotFound;
            }
        }
        parts
    }
    fn compose(&self) -> Option<i64> {
        let year = self.get(YEAR, 1);
        let year = if self.get(ERA, 1) == 0 {
            1i32.checked_sub(year)?
        } else {
            year
        };
        if !(-9999..=9999).contains(&year) {
            return None;
        }
        let mut t = breakdown(0);
        t.tm_year = year - 1900;
        t.tm_mon = self.get(MONTH, 1).checked_sub(1)?;
        t.tm_mday = self.get(DAY, 1);
        t.tm_hour = self.get(HOUR, 0);
        t.tm_min = self.get(MINUTE, 0);
        t.tm_sec = self.get(SECOND, 0);
        Some(civil(t))
    }

    /// Calendar months clamp to the last day of the destination month.
    /// Days advance civil time, hours and smaller units advance elapsed time.
    fn add_date(&self, mut local: tm) -> Option<i64> {
        let day = local.tm_mday;
        local.tm_year = local.tm_year.checked_add(self.get(YEAR, 0))?;
        local.tm_mon = local
            .tm_mon
            .checked_add(self.get(MONTH, 0))?
            .checked_add(self.get(QUARTER, 0).checked_mul(3)?)?;
        if !(-20000..=20000).contains(&{ local.tm_year })
            || !(-120000..=120000).contains(&{ local.tm_mon })
        {
            return None;
        }
        local.tm_mon += 1;
        local.tm_mday = 0;
        let end = breakdown(civil(local));
        local.tm_mon -= 1;
        local.tm_mday = day.min(end.tm_mday);
        let days = i64::from(self.get(DAY, 0)) + i64::from(self.get(WEEK, 0)) * 7;
        Some(civil(local) + days * 86400)
    }
    fn elapsed(&self) -> i64 {
        i64::from(self.get(HOUR, 0)) * 3600
            + i64::from(self.get(MINUTE, 0)) * 60
            + i64::from(self.get(SECOND, 0))
    }
}

/// Interpret a calendar's local fields as an instant without altering the
/// device's time zone. Prefer the earlier occurrence during repeated hours
/// and shift skipped times forward by the size of the gap.
pub(super) fn resolve(env: &Environment, zone: id, wall: i64) -> Option<i64> {
    if !(-700_000_000_000..=700_000_000_000).contains(&wall) {
        return None;
    }
    let offset = |utc| i64::from(ns_time_zone::info_at(env, zone, utc).offset);
    let a = wall - offset(wall - 86400);
    let b = wall - offset(wall + 86400);
    Some(if a == b {
        a
    } else if a + offset(a) == wall && b + offset(b) == wall {
        a.min(b)
    } else if a + offset(a) == wall {
        a
    } else if b + offset(b) == wall {
        b
    } else {
        a.max(b)
    })
}

fn zone_of(env: &mut Environment, calendar: id) -> id {
    let zone = env.objc.borrow::<Calendar>(calendar).zone;
    if zone == nil {
        msg_class![env; NSTimeZone defaultTimeZone]
    } else {
        zone
    }
}
fn local_date(env: &mut Environment, calendar: id, date: id) -> Option<(tm, f64, id)> {
    if date == nil {
        return None;
    }
    let at: f64 = msg![env; date timeIntervalSince1970];
    if !(-700_000_000_000.0..=700_000_000_000.0).contains(&at) {
        return None;
    }
    let zone = zone_of(env, calendar);
    let seconds = at.floor() as i64;
    let offset = ns_time_zone::info_at(env, zone, seconds).offset;
    Some((
        breakdown(seconds + i64::from(offset)),
        at - at.floor(),
        zone,
    ))
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation NSCalendar: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this,Box::<Calendar>::default(),&mut env.mem)
}
+ (id)currentCalendar {
    let result:id=msg![env; this new];
    let zone:id=msg_class![env; NSTimeZone defaultTimeZone];
    ()=msg![env; result setTimeZone:zone];
    autorelease(env,result)
}
+ (id)autoupdatingCurrentCalendar {
    let result:id=msg![env; this new];
    autorelease(env,result)
}
- (id)initWithCalendarIdentifier:(id)name {
    if name==nil || ns_string::to_rust_string(env,name)!=GREGORIAN {
        release(env,this);
        return nil;
    }
    this
}
- (id)calendarIdentifier { ns_string::get_static_str(env,GREGORIAN) }
- (id)timeZone { zone_of(env,this) }
- (())setTimeZone:(id)zone {
    retain(env,zone);
    let old=std::mem::replace(&mut env.objc.borrow_mut::<Calendar>(this).zone,zone);
    release(env,old);
}
- (id)locale {
    let locale=env.objc.borrow::<Calendar>(this).locale;
    if locale==nil {msg_class![env; NSLocale currentLocale]} else {locale}
}
- (())setLocale:(id)locale {
    retain(env,locale);
    let old=std::mem::replace(&mut env.objc.borrow_mut::<Calendar>(this).locale,locale);
    release(env,old);
}
- (id)components:(NSUInteger)units fromDate:(id)date {
    let Some((time,_,_))=local_date(env,this,date) else {return nil;};
    let result:id=msg_class![env; NSDateComponents new];
    *env.objc.borrow_mut::<Components>(result)=Components::extract(time,units);
    autorelease(env,result)
}
- (id)dateFromComponents:(id)parts {
    if parts==nil {return nil;}
    let Some(wall)=env.objc.borrow::<Components>(parts).compose() else {return nil;};
    let zone=zone_of(env,this);
    let Some(seconds)=resolve(env,zone,wall) else {return nil;};
    let unix=seconds as f64;
    msg_class![env; NSDate dateWithTimeIntervalSince1970:unix]
}
- (id)dateByAddingComponents:(id)parts toDate:(id)date options:(NSUInteger)options {
    if parts==nil || options!=0 {return nil;}
    let Some((time,fraction,zone))=local_date(env,this,date) else {return nil;};
    let parts=env.objc.borrow::<Components>(parts);
    let Some(wall)=parts.add_date(time) else {return nil;};
    let elapsed=parts.elapsed();
    let Some(seconds)=resolve(env,zone,wall) else {return nil;};
    let unix=(seconds+elapsed) as f64+fraction;
    msg_class![env; NSDate dateWithTimeIntervalSince1970:unix]
}
- (id)copyWithZone:(NSZonePtr)_zone {
    let state=env.objc.borrow::<Calendar>(this).clone();
    retain(env,state.zone);
    retain(env,state.locale);
    let class:id=msg![env; this class];
    env.objc.alloc_object(class,Box::new(state),&mut env.mem)
}
- (())dealloc {
    let state=env.objc.borrow::<Calendar>(this).clone();
    release(env,state.zone);
    release(env,state.locale);
    env.objc.dealloc_object(this,&mut env.mem);
}
@end

@implementation NSDateComponents: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this,Box::<Components>::default(),&mut env.mem)
}
- (id)copyWithZone:(NSZonePtr)_zone {
    let state=env.objc.borrow::<Components>(this).clone();
    let class:id=msg![env; this class];
    env.objc.alloc_object(class,Box::new(state),&mut env.mem)
}
- (NSInteger)era { env.objc.borrow::<Components>(this).0[ERA] }
- (())setEra:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[ERA]=value; }
- (NSInteger)year { env.objc.borrow::<Components>(this).0[YEAR] }
- (())setYear:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[YEAR]=value; }
- (NSInteger)month { env.objc.borrow::<Components>(this).0[MONTH] }
- (())setMonth:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[MONTH]=value; }
- (NSInteger)day { env.objc.borrow::<Components>(this).0[DAY] }
- (())setDay:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[DAY]=value; }
- (NSInteger)hour { env.objc.borrow::<Components>(this).0[HOUR] }
- (())setHour:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[HOUR]=value; }
- (NSInteger)minute { env.objc.borrow::<Components>(this).0[MINUTE] }
- (())setMinute:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[MINUTE]=value; }
- (NSInteger)second { env.objc.borrow::<Components>(this).0[SECOND] }
- (())setSecond:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[SECOND]=value; }
- (NSInteger)week { env.objc.borrow::<Components>(this).0[WEEK] }
- (())setWeek:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[WEEK]=value; }
- (NSInteger)weekday { env.objc.borrow::<Components>(this).0[WEEKDAY] }
- (())setWeekday:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[WEEKDAY]=value; }
- (NSInteger)weekdayOrdinal { env.objc.borrow::<Components>(this).0[WEEKDAY_ORDINAL] }
- (())setWeekdayOrdinal:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[WEEKDAY_ORDINAL]=value; }
- (NSInteger)quarter { env.objc.borrow::<Components>(this).0[QUARTER] }
- (())setQuarter:(NSInteger)value { env.objc.borrow_mut::<Components>(this).0[QUARTER]=value; }
@end
};

#[test]
fn gregorian_components_cross_leap_days() {
    let mut parts = Components::default();
    parts.0[YEAR] = 2000;
    parts.0[MONTH] = 1;
    parts.0[DAY] = 31;
    let date = breakdown(parts.compose().unwrap());
    let mut change = Components::default();
    change.0[MONTH] = 1;
    let leap = breakdown(change.add_date(date).unwrap());
    let fields = Components::extract(leap, (1 << DAY) | (1 << WEEKDAY));
    assert_eq!(fields.0[DAY], 29);
    assert_eq!(fields.0[WEEKDAY], 3);
    assert_eq!(fields.0[MONTH], NSNotFound);
    change.0[MONTH] = 0;
    change.0[YEAR] = 1;
    let next = breakdown(change.add_date(leap).unwrap());
    assert_eq!({ next.tm_mday }, 28);
}
