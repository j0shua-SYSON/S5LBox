/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Byte conversion for NSString and CFString. Source positions are UTF-16 units.

use super::*;

pub(super) fn encode(
    source: &[u16],
    encoding: NSStringEncoding,
    loss_byte: u8,
    external: bool,
    limit: usize,
) -> (Vec<u8>, usize) {
    // A caller may pass NSUIntegerMax as a capacity. Only reserve for the input.
    let mut bytes = Vec::with_capacity(source.len().min(limit));
    if external && encoding == NSUTF16StringEncoding && !source.is_empty() {
        if limit < 2 {
            return (bytes, 0);
        }
        bytes.extend_from_slice(&[0xff, 0xfe]);
    }
    let mut count = 0;
    for decoded in char::decode_utf16(source.iter().copied()) {
        if bytes.len() == limit {
            break;
        }
        let units = decoded.as_ref().map_or(1, |c| c.len_utf16());
        let mut buf = [0; 4];
        let chunk: Cow<[u8]> = match encoding {
            NSUTF16StringEncoding
            | NSUTF16LittleEndianStringEncoding
            | NSUTF16BigEndianStringEncoding => {
                for (i, unit) in source[count..count + units].iter().enumerate() {
                    let pair = if encoding == NSUTF16BigEndianStringEncoding {
                        unit.to_be_bytes()
                    } else {
                        unit.to_le_bytes()
                    };
                    buf[i * 2..i * 2 + 2].copy_from_slice(&pair);
                }
                Cow::Borrowed(&buf[..units * 2])
            }
            NSUTF8StringEncoding
            | NSASCIIStringEncoding
            | NSISOLatin1StringEncoding
            | NSWindowsCP1252StringEncoding
            | NSMacOSRomanStringEncoding
            | NSShiftJISStringEncoding => {
                let encoded: Option<Cow<[u8]>> = match decoded {
                    Ok(c)
                        if c.is_ascii()
                            || (encoding == NSISOLatin1StringEncoding && c as u32 <= 255) =>
                    {
                        buf[0] = c as u8;
                        Some(Cow::Borrowed(&buf[..1]))
                    }
                    Ok(c) if encoding == NSUTF8StringEncoding => {
                        Some(Cow::Borrowed(c.encode_utf8(&mut buf).as_bytes()))
                    }
                    Ok(c)
                        if matches!(
                            encoding,
                            NSMacOSRomanStringEncoding
                                | NSWindowsCP1252StringEncoding
                                | NSShiftJISStringEncoding
                        ) =>
                    {
                        let codec = match encoding {
                            NSMacOSRomanStringEncoding => encoding_rs::MACINTOSH,
                            NSWindowsCP1252StringEncoding => WINDOWS_1252,
                            _ => SHIFT_JIS,
                        };
                        let (bytes, _, failed) = codec.encode(c.encode_utf8(&mut buf));
                        (!failed).then_some(bytes)
                    }
                    _ => None,
                };
                if let Some(encoded) = encoded {
                    encoded
                } else if loss_byte != 0 {
                    bytes.push(loss_byte);
                    count += units;
                    continue;
                } else {
                    break;
                }
            }
            _ => break,
        };
        if chunk.len() > limit - bytes.len() {
            break;
        }
        bytes.extend_from_slice(&chunk);
        count += units;
    }
    (bytes, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_buffers_preserve_scalar_boundaries() {
        let s: Vec<_> = "a🚀é".encode_utf16().collect();
        for (capacity, prefix, units) in [(0, "", 0), (4, "a", 1), (6, "a🚀", 3), (7, "a🚀é", 4)]
        {
            assert_eq!(
                encode(&s, NSUTF8StringEncoding, 0, false, capacity),
                (prefix.as_bytes().to_vec(), units)
            );
        }
        assert_eq!(
            encode(&s, NSISOLatin1StringEncoding, b'?', false, 3),
            (vec![b'a', b'?', 0xe9], 4)
        );
        assert_eq!(
            encode(&s, NSASCIIStringEncoding, 0, false, 3),
            (vec![b'a'], 1)
        );
    }

    #[test]
    fn endian_and_invalid_input() {
        let s = [0x1234, 0xdc00];
        assert_eq!(
            encode(&s, NSUTF16StringEncoding, 0, true, 5),
            (vec![255, 254, 0x34, 0x12], 1)
        );
        assert_eq!(
            encode(&s, NSUTF16BigEndianStringEncoding, 0, true, 4),
            (vec![0x12, 0x34, 0xdc, 0], 2)
        );
        assert_eq!(
            encode(&s[1..], NSUTF8StringEncoding, 0, false, usize::MAX),
            (vec![], 0)
        );
        assert_eq!(
            encode(&[0x20ac], NSWindowsCP1252StringEncoding, 0, false, 1),
            (vec![0x80], 1)
        );
    }
}
