/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The Gregorian date patterns used by early iPhone utility apps.
//! Parse the civil fields first. A missing zone means the formatter's zone.
use super::{DAYS, MONTHS};
use crate::libc::time::{
    calendar_date_to_timestamp_wide as civil, timestamp_to_calendar_date_wide as breakdown,
};

fn digits(s: &mut &str, min: usize, max: usize) -> Option<i32> {
    let n = s
        .bytes()
        .take(max)
        .take_while(|b| b.is_ascii_digit())
        .count();
    if n < min {
        return None;
    }
    let v = s[..n].parse().ok()?;
    *s = &s[n..];
    Some(v)
}
fn consume(s: &mut &str, word: &str) -> bool {
    if s.get(..word.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(word))
    {
        *s = &s[word.len()..];
        true
    } else {
        false
    }
}

fn numeric_offset(s: &mut &str) -> Option<i32> {
    let named = consume(s, "GMT") || consume(s, "UTC");
    let sign = if consume(s, "+") {
        1
    } else if consume(s, "-") {
        -1
    } else if named || consume(s, "Z") {
        return Some(0);
    } else {
        return None;
    };
    let hours = digits(s, 2, 2)?;
    consume(s, ":");
    let minutes = digits(s, 2, 2)?;
    if hours > 18 || minutes >= 60 || (hours == 18 && minutes != 0) {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60))
}

pub(super) fn read_date(pattern: &str, text: &str) -> Option<(i64, f64, Option<i32>)> {
    if pattern.is_empty() {
        return None;
    }
    let mut input = text.trim();
    let mut t = breakdown(0);
    let mut chars = pattern.chars().peekable();
    let mut quoted = false;
    let mut pm = None;
    let mut twelve = false;
    let mut offset = None;
    let mut fraction = 0.0;
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.next_if_eq(&'\'').is_some() {
                input = input.strip_prefix('\'')?;
            } else {
                quoted = !quoted;
            }
            continue;
        }
        if quoted || !c.is_ascii_alphabetic() {
            input = input.strip_prefix(c)?;
            continue;
        }
        let mut count = 1;
        while chars.next_if_eq(&c).is_some() {
            count += 1;
        }
        let width = |s: &mut &str| digits(s, if count == 1 { 1 } else { 2 }, 2);
        match c {
            'y' | 'Y' => {
                let y = digits(&mut input, count.min(4), if count == 2 { 2 } else { 4 })?;
                let year = if count == 2 {
                    if y < 50 {
                        2000 + y
                    } else {
                        1900 + y
                    }
                } else {
                    y
                };
                if year == 0 {
                    return None;
                }
                t.tm_year = year - 1900;
            }
            'M' | 'L' if count < 3 => t.tm_mon = width(&mut input)? - 1,
            'M' | 'L' => {
                t.tm_mon = MONTHS
                    .iter()
                    .position(|m| consume(&mut input, if count == 3 { &m[..3] } else { m }))?
                    as i32;
            }
            'E' => {
                DAYS.iter()
                    .position(|d| consume(&mut input, if count <= 3 { &d[..3] } else { d }))?;
            }
            'd' => t.tm_mday = width(&mut input)?,
            'H' | 'h' => {
                t.tm_hour = width(&mut input)?;
                twelve = c == 'h';
            }
            'm' => t.tm_min = width(&mut input)?,
            's' => t.tm_sec = width(&mut input)?,
            'a' => {
                pm = Some(if consume(&mut input, "AM") {
                    false
                } else if consume(&mut input, "PM") {
                    true
                } else {
                    return None;
                })
            }
            'S' => {
                if count > 9 {
                    return None;
                }
                fraction = f64::from(digits(&mut input, count, count)?) / 10f64.powi(count as i32);
            }
            'Z' | 'z' => offset = Some(numeric_offset(&mut input)?),
            _ => return None,
        }
    }
    if twelve {
        if t.tm_hour < 1 || t.tm_hour > 12 {
            return None;
        }
        t.tm_hour = t.tm_hour % 12 + if pm == Some(true) { 12 } else { 0 };
    }
    if quoted
        || !input.is_empty()
        || t.tm_mon < 0
        || t.tm_mon > 11
        || t.tm_mday < 1
        || t.tm_mday > 31
        || t.tm_hour >= 24
        || t.tm_min >= 60
        || t.tm_sec >= 60
    {
        return None;
    }
    let seconds = civil(t);
    if breakdown(seconds).tm_mday != t.tm_mday {
        return None;
    }
    Some((seconds, fraction, offset))
}

#[test]
fn read_compact_dates_and_explicit_offsets() {
    assert_eq!(
        read_date("yyyyMMddHHmmss", "20000229000000"),
        Some((951782400, 0.0, None))
    );
    assert_eq!(
        read_date(
            "yyyy-MM-dd' 'HH:mm:ss.SSS' 'Z",
            "1970-01-01 00:00:00.125 -0330"
        ),
        Some((0, 0.125, Some(-12600)))
    );
    assert_eq!(
        read_date("M/d/yy, h:mm a", "1/1/70, 12:00 AM"),
        Some((0, 0.0, None))
    );
    assert_eq!(
        read_date("MMMM d, y 'at' h:mm a", "January 1, 1970 at 2:00 PM"),
        Some((50400, 0.0, None))
    );
    for s in [
        "1900/02/29 00:00:00",
        "2000/02/29 24:00:00",
        "2000/13/01 12:00:00",
        "2000/01/01 12:30:99",
        "2000/01/01 12:30:30x",
    ] {
        assert_eq!(read_date("yyyy/MM/dd HH:mm:ss", s), None);
    }
}
