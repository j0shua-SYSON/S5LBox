/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Legacy NSString and CFURL percent escapes. These operate on strings, not
//! file paths: callers control delimiters and '+' is never a space.
use super::*;

fn encoded(c: char, codec: NSStringEncoding) -> Option<Vec<u8>> {
    let mut buf = [0; 2];
    let units = c.encode_utf16(&mut buf);
    let (bytes, count) = encoding::encode(units, codec, 0, false, 8);
    (count == units.len()).then_some(bytes)
}

fn escape(input: &str, leave: &str, force: &str, codec: NSStringEncoding) -> Option<String> {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut output = String::with_capacity(input.len());
    for c in input.chars() {
        let legal = c.is_ascii_alphanumeric() || "-_.!~*'();/?:@&=+$,".contains(c);
        if (legal && !force.contains(c)) || (!legal && c.len_utf16() == 1 && leave.contains(c)) {
            output.push(c);
            continue;
        }
        for byte in encoded(c, codec)? {
            output.push('%');
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 15) as usize] as char);
        }
    }
    Some(output)
}

fn unescape(input: &str, leave: &str, codec: NSStringEncoding) -> Option<String> {
    let mut output = String::with_capacity(input.len());
    let mut tail = input;
    let mut bytes = Vec::new();
    while let Some(index) = tail.find('%') {
        output.push_str(&tail[..index]);
        let run = &tail[index..];
        tail = run;
        bytes.clear();
        while tail.starts_with('%') {
            let hex = tail.as_bytes().get(1..3)?;
            let hi = char::from(hex[0]).to_digit(16)?;
            let lo = char::from(hex[1]).to_digit(16)?;
            bytes.push((hi * 16 + lo) as u8);
            tail = &tail[3..];
        }
        let decoded = StringHostObject::decode(&bytes, codec)?.to_utf8().ok()?;
        if leave.is_empty() {
            output.push_str(&decoded);
            continue;
        }
        // Preserve the original hex spelling, even alongside multi-byte escapes.
        let mut offset = 0;
        for c in decoded.chars() {
            let n = if codec == NSUTF8StringEncoding {
                c.len_utf8()
            } else {
                encoded(c, codec)?.len()
            };
            let end = offset + n * 3;
            if leave.contains(c) {
                output.push_str(run.get(offset..end)?);
            } else {
                output.push(c);
            }
            offset = end;
        }
    }
    output.push_str(tail);
    Some(output)
}

fn text(env: &Environment, value: id) -> Option<Cow<'static, str>> {
    if value == nil {
        Some(Cow::Borrowed(""))
    } else {
        env.objc.borrow::<StringHostObject>(value).to_utf8().ok()
    }
}

pub(crate) fn add(
    env: &mut Environment,
    original: id,
    leave: id,
    force: id,
    codec: NSStringEncoding,
) -> id {
    if original == nil {
        return nil;
    }
    let result = (|| {
        escape(
            &text(env, original)?,
            &text(env, leave)?,
            &text(env, force)?,
            codec,
        )
    })();
    result.map_or(nil, |s| from_rust_string(env, s))
}

pub(crate) fn replace(
    env: &mut Environment,
    original: id,
    leave: id,
    codec: NSStringEncoding,
) -> id {
    if original == nil {
        return nil;
    }
    let result = (|| unescape(&text(env, original)?, &text(env, leave)?, codec))();
    result.map_or(nil, |s| from_rust_string(env, s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn query_and_component_sets() {
        assert_eq!(
            escape("a b/?#%+[é]", "#", "/+", NSUTF8StringEncoding).as_deref(),
            Some("a%20b%2F?#%25%2B%5B%C3%A9%5D")
        );
        assert_eq!(
            escape("a=17&b=c+d", "", "", NSUTF8StringEncoding).as_deref(),
            Some("a=17&b=c+d")
        );
        assert_eq!(
            escape("é", "", "", NSISOLatin1StringEncoding).as_deref(),
            Some("%E9")
        );
        assert!(escape("é", "", "", NSASCIIStringEncoding).is_none());
    }
    #[test]
    fn escape_runs_with_multibyte_characters() {
        let input = "%c3%a9%2f%F0%9F%9A%80+1";
        assert_eq!(
            unescape(input, "/", NSUTF8StringEncoding).as_deref(),
            Some("é%2f🚀+1")
        );
        assert_eq!(
            unescape("%E9%2B", "+", NSISOLatin1StringEncoding).as_deref(),
            Some("é%2B")
        );
        for invalid in ["%", "%2", "%XY", "%fe", "%e2%82", "%é"] {
            assert!(unescape(invalid, "", NSUTF8StringEncoding).is_none());
        }
    }
}
