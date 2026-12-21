/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Incremental audio framing. Metadata is skipped as it arrives. Only an
//! incomplete header or packet is retained between calls.

pub const INPUT_CHUNK: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Invalid,
    Unsupported,
    UnknownContainer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Codec {
    Ima4,
    Pcm {
        bits: u32,
        little_endian: bool,
        float: bool,
    },
    Mp3,
    Aac([u8; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub file_type: [u8; 4],
    pub codec: Codec,
    pub sample_rate: f64,
    pub channels: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
}

impl Format {
    fn caf(desc: &[u8]) -> Result<Self, Error> {
        let sample_rate = f64::from_be_bytes(desc[..8].try_into().unwrap());
        let flags = be32(&desc[12..]);
        let bytes_per_packet = be32(&desc[16..]);
        let frames_per_packet = be32(&desc[20..]);
        let channels = be32(&desc[24..]);
        let bits = be32(&desc[28..]);
        if !(1.0..=768000.0).contains(&sample_rate) || !(1..=2).contains(&channels) {
            return Err(Error::Unsupported);
        }
        let codec = match &desc[8..12] {
            b"ima4" if bytes_per_packet == channels * 34 && frames_per_packet == 64 => Codec::Ima4,
            b"lpcm"
                if (matches!(bits, 8 | 16 | 24) && flags & 1 == 0
                    || bits == 32 && flags & 1 == 1)
                    && frames_per_packet == 1
                    && bytes_per_packet == channels * (bits / 8) =>
            {
                Codec::Pcm {
                    bits,
                    little_endian: flags & 2 != 0,
                    float: flags & 1 != 0,
                }
            }
            _ => return Err(Error::Unsupported),
        };
        Ok(Self {
            file_type: *b"caff",
            codec,
            sample_rate,
            channels,
            bytes_per_packet,
            frames_per_packet,
        })
    }

    fn wave(fmt: &[u8]) -> Result<Self, Error> {
        let kind = u16::from_le_bytes(fmt[..2].try_into().unwrap());
        let channels = u16::from_le_bytes(fmt[2..4].try_into().unwrap()) as u32;
        let sample_rate = u32::from_le_bytes(fmt[4..8].try_into().unwrap()) as f64;
        let bytes_per_packet = u16::from_le_bytes(fmt[12..14].try_into().unwrap()) as u32;
        let bits = u16::from_le_bytes(fmt[14..16].try_into().unwrap()) as u32;
        if !(1.0..=768000.0).contains(&sample_rate)
            || !(1..=2).contains(&channels)
            || !matches!((kind, bits), (1, 8 | 16 | 24) | (3, 32))
            || bytes_per_packet != channels * (bits / 8)
        {
            return Err(Error::Unsupported);
        }
        Ok(Self {
            file_type: *b"WAVE",
            codec: Codec::Pcm {
                bits,
                little_endian: true,
                float: kind == 3,
            },
            sample_rate,
            channels,
            bytes_per_packet,
            frames_per_packet: 1,
        })
    }
}

fn be32(data: &[u8]) -> u32 {
    u32::from_be_bytes(data[..4].try_into().unwrap())
}

struct Frame {
    format: Format,
    header: usize,
    size: usize,
}

// MPEG audio Layer III and AAC-LC in ADTS. The queue's MPEG decoder needs
// intact frame headers. Its AAC decoder instead consumes raw access units.
fn encoded_frame(bytes: &[u8]) -> Result<Frame, Error> {
    let [a, b, c, d, e, f, g]: [u8; 7] = bytes[..7].try_into().unwrap();
    if a != 0xff || b & 0xe0 != 0xe0 {
        return Err(Error::Invalid);
    }
    if b & 0xf6 == 0xf0 {
        let freq = (c >> 2) & 15;
        let rates = [
            96000u32, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000,
            7350,
        ];
        let sample_rate = *rates.get(freq as usize).ok_or(Error::Invalid)? as f64;
        let channels = ((c & 1) << 2) | (d >> 6);
        if c >> 6 != 1 || !(1..=2).contains(&channels) || g & 3 != 0 {
            return Err(Error::Unsupported);
        }
        let header = if b & 1 != 0 { 7 } else { 9 };
        let size = (usize::from(d & 3) << 11) | (usize::from(e) << 3) | usize::from(f >> 5);
        if size <= header {
            return Err(Error::Invalid);
        }
        let config = [0x10 | (freq >> 1), (freq << 7) | (channels << 3)];
        return Ok(Frame {
            header,
            size,
            format: Format {
                file_type: *b"adts",
                codec: Codec::Aac(config),
                sample_rate,
                channels: channels as u32,
                bytes_per_packet: 0,
                frames_per_packet: 1024,
            },
        });
    }
    let version = (b >> 3) & 3;
    let bitrate_index = usize::from(c >> 4);
    let rate_index = usize::from((c >> 2) & 3);
    if version == 1 || (b >> 1) & 3 != 1 || !matches!(bitrate_index, 1..=14) || rate_index == 3 {
        return Err(Error::Invalid);
    }
    let rate = [44100, 48000, 32000][rate_index] >> (3 - version).min(2);
    let (kbps, frames) = if version == 3 {
        (
            [
                32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
            ][bitrate_index - 1],
            1152,
        )
    } else {
        (
            [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][bitrate_index - 1],
            576,
        )
    };
    let size = (frames / 8 * kbps * 1000 / rate) + u32::from((c >> 1) & 1);
    Ok(Frame {
        header: 0,
        size: size as usize,
        format: Format {
            file_type: *b"MPG3",
            codec: Codec::Mp3,
            sample_rate: rate.into(),
            channels: if d >> 6 == 3 { 1 } else { 2 },
            bytes_per_packet: 0,
            frames_per_packet: frames,
        },
    })
}

#[derive(Default, Debug)]
pub struct Packets {
    pub data: Vec<u8>,
    pub count: u32,
    // Constant-size packet streams do not need packet descriptions.
    pub sizes: Vec<u32>,
}

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    Probe,
    Caf,
    Wave,
    Encoded,
    Fixed,
    Done,
}

#[derive(Default)]
pub struct Parser {
    stage: Stage,
    pending: Vec<u8>,
    skip: u64,
    offset: u64,
    description: Option<Format>,
    pub format: Option<Format>,
    pub data_offset: u64,
    pub data_length: Option<u64>,
    pub max_packet: u32,
    pub packets: u64,
    pub bytes: u64,
}

impl Parser {
    fn start_fixed(&mut self, offset: u64, length: Option<u64>) -> Result<(), Error> {
        let format = self.description.ok_or(Error::Invalid)?;
        if length.is_some_and(|n| n % format.bytes_per_packet as u64 != 0) {
            return Err(Error::Invalid);
        }
        self.format = Some(format);
        self.max_packet = format.bytes_per_packet;
        self.data_offset = offset;
        self.data_length = length;
        self.stage = Stage::Fixed;
        Ok(())
    }

    pub fn discontinuity(&mut self) {
        self.skip = 0;
        self.pending.clear();
        if let Some(format) = self.format {
            self.stage = if format.bytes_per_packet == 0 {
                Stage::Encoded
            } else {
                Stage::Fixed
            };
            // A discontinuity may restart from any packet, including the first.
            self.bytes = 0;
            self.packets = 0;
        } else {
            *self = Self::default();
        }
    }

    pub fn feed(&mut self, input: &[u8]) -> Result<Packets, Error> {
        if input.len() > INPUT_CHUNK {
            return Err(Error::Invalid);
        }
        let mut result = Packets::default();
        let mut buffer = std::mem::take(&mut self.pending);
        buffer.extend_from_slice(input);
        let mut data = &buffer[..];
        while !data.is_empty() {
            if self.skip != 0 {
                let n = self.skip.min(data.len() as u64);
                self.skip -= n;
                self.offset += n;
                data = &data[n as usize..];
                continue;
            }
            let consumed = match self.stage {
                Stage::Probe if data.len() < 4 => break,
                Stage::Probe if &data[..4] == b"caff" => {
                    if data.len() < 8 {
                        break;
                    }
                    if data[4..6] != [0, 1] {
                        return Err(Error::Invalid);
                    }
                    self.stage = Stage::Caf;
                    8
                }
                Stage::Probe if &data[..4] == b"RIFF" => {
                    if data.len() < 12 {
                        break;
                    }
                    if &data[8..12] != b"WAVE" {
                        return Err(Error::UnknownContainer);
                    }
                    self.stage = Stage::Wave;
                    12
                }
                Stage::Probe if data.starts_with(b"ID3") => {
                    if data.len() < 10 {
                        break;
                    }
                    if data[6..10].iter().any(|&b| b > 127) {
                        return Err(Error::Invalid);
                    }
                    self.skip = data[6..10]
                        .iter()
                        .fold(0u64, |v, &b| v * 128 + u64::from(b));
                    if data[3] == 4 && data[5] & 0x10 != 0 {
                        self.skip += 10;
                    }
                    10
                }
                Stage::Probe if data[0] == 0xff => {
                    self.stage = Stage::Encoded;
                    continue;
                }
                Stage::Probe => return Err(Error::UnknownContainer),
                Stage::Caf => {
                    if data.len() < 12 {
                        break;
                    }
                    let length = u64::from_be_bytes(data[4..12].try_into().unwrap());
                    if length > i64::MAX as u64 && !(length == u64::MAX && &data[..4] == b"data") {
                        return Err(Error::Invalid);
                    }
                    match &data[..4] {
                        b"desc" => {
                            if length != 32 || self.description.is_some() {
                                return Err(Error::Invalid);
                            }
                            if data.len() < 44 {
                                break;
                            }
                            self.description = Some(Format::caf(&data[12..44])?);
                            44
                        }
                        b"data" => {
                            if length < 4 {
                                return Err(Error::Invalid);
                            }
                            if data.len() < 16 {
                                break;
                            }
                            // The edit count precedes the first packet.
                            self.start_fixed(
                                self.offset + 16,
                                (length != u64::MAX).then_some(length - 4),
                            )?;
                            16
                        }
                        _ => {
                            self.skip = length;
                            12
                        }
                    }
                }
                Stage::Wave => {
                    if data.len() < 8 {
                        break;
                    }
                    let size = u32::from_le_bytes(data[4..8].try_into().unwrap()) as u64;
                    match &data[..4] {
                        b"fmt " => {
                            if size < 16 || self.description.is_some() {
                                return Err(Error::Invalid);
                            }
                            if data.len() < 24 {
                                break;
                            }
                            self.description = Some(Format::wave(&data[8..24])?);
                            self.skip = size - 16 + size % 2;
                            24
                        }
                        b"data" => {
                            self.start_fixed(self.offset + 8, Some(size))?;
                            8
                        }
                        _ => {
                            self.skip = size + size % 2;
                            8
                        }
                    }
                }
                Stage::Fixed => {
                    let width = self.format.unwrap().bytes_per_packet as usize;
                    let left = self
                        .data_length
                        .map(|n| n.saturating_sub(self.bytes))
                        .unwrap_or(u64::MAX);
                    if left == 0 {
                        self.stage = Stage::Done;
                        continue;
                    }
                    let count = left.min(data.len() as u64) as usize / width;
                    if count == 0 {
                        break;
                    }
                    let n = count * width;
                    result.data.extend_from_slice(&data[..n]);
                    result.count += count as u32;
                    self.bytes += n as u64;
                    self.packets += count as u64;
                    n
                }
                Stage::Encoded => {
                    if data.len() < 7 {
                        break;
                    }
                    if data.starts_with(b"TAG") && self.packets != 0 {
                        self.stage = Stage::Done;
                        continue;
                    }
                    let frame = encoded_frame(data)?;
                    if self.format.is_some_and(|old| old != frame.format) {
                        return Err(Error::Unsupported);
                    }
                    if self.format.is_none() {
                        self.format = Some(frame.format);
                        self.data_offset = self.offset;
                    }
                    self.max_packet = self.max_packet.max((frame.size - frame.header) as u32);
                    if data.len() < frame.size {
                        break;
                    }
                    let size = frame.size - frame.header;
                    result
                        .data
                        .extend_from_slice(&data[frame.header..frame.size]);
                    result.sizes.push(size as u32);
                    result.count += 1;
                    self.bytes += size as u64;
                    self.packets += 1;
                    frame.size
                }
                Stage::Done => data.len(),
            };
            self.offset += consumed as u64;
            data = &data[consumed..];
        }
        let remaining = data.len();
        let consumed = buffer.len() - remaining;
        buffer.copy_within(consumed.., 0);
        buffer.truncate(remaining);
        self.pending = buffer;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caf(size: u64) -> Vec<u8> {
        let mut b = b"caff\0\x01\0\0desc".to_vec();
        b.extend(32u64.to_be_bytes());
        b.extend(22050f64.to_be_bytes());
        b.extend(b"ima4");
        for word in [0u32, 34, 64, 1, 0] {
            b.extend(word.to_be_bytes());
        }
        b.extend(b"pakt");
        b.extend(24u64.to_be_bytes());
        b.extend([0; 24]);
        b.extend(b"data");
        b.extend(size.to_be_bytes());
        b.extend([0; 4]);
        b
    }

    #[test]
    fn caf_packet_table_edit_count_and_trailing_chunks() {
        let mut all = caf(72);
        let offset = all.len();
        all.extend(0..68);
        all.extend(b"free\0\0\0\0\0\0\0\0");
        for chunk in 1..=all.len() {
            let mut parser = Parser::default();
            let mut bytes = vec![];
            for next in all.chunks(chunk) {
                let packets = parser.feed(next).unwrap();
                assert_eq!(packets.data.len(), packets.count as usize * 34);
                assert!(packets.sizes.is_empty());
                bytes.extend(packets.data);
            }
            assert_eq!(parser.format.unwrap().codec, Codec::Ima4);
            assert_eq!(parser.data_offset, offset as u64);
            assert_eq!(parser.data_length, Some(68));
            assert_eq!(parser.max_packet, 34);
            assert_eq!(parser.packets, 2);
            assert_eq!(bytes, (0..68).collect::<Vec<u8>>());
        }
    }

    #[test]
    fn discontinuity_discards_partial_packets_and_preserves_format() {
        let mut parser = Parser::default();
        parser.feed(&caf(u64::MAX)).unwrap();
        assert_eq!(parser.feed(&[4; 33]).unwrap().count, 0);
        parser.discontinuity();
        assert_eq!(parser.feed(&[7; 34]).unwrap().data, vec![7; 34]);
        assert_eq!(parser.data_length, None);
        assert!(Parser::default().feed(&caf(3)).is_err());
        assert!(Parser::default().feed(&caf(37)).is_err());
        let mut bad = caf(38);
        bad[36..40].fill(0);
        assert!(Parser::default().feed(&bad).is_err());
    }

    #[test]
    fn skip_large_metadata_without_buffering_it() {
        let mut parser = Parser::default();
        parser
            .feed(b"caff\0\x01\0\0free\0\0\0\x01\0\0\0\0")
            .unwrap();
        for _ in 0..32 {
            parser.feed(&[0; INPUT_CHUNK]).unwrap();
            assert!(parser.pending.is_empty());
        }
    }

    #[test]
    fn wave_handles_odd_padding_and_frame_boundaries() {
        let mut data = b"RIFF\x34\0\0\0WAVEJUNK\x01\0\0\0x\0fmt \x10\0\0\0\x01\0\x01\0".to_vec();
        data.extend(22050u32.to_le_bytes());
        data.extend(44100u32.to_le_bytes());
        data.extend(b"\x02\0\x10\0data\x06\0\0\0abcdef");
        let mut parser = Parser::default();
        let mut bytes = vec![];
        for block in data.chunks(3) {
            bytes.extend(parser.feed(block).unwrap().data);
        }
        assert_eq!(bytes, b"abcdef");
        assert_eq!(parser.packets, 3);
        assert_eq!(parser.format.unwrap().sample_rate, 22050.);
    }

    #[test]
    fn variable_bitrate_mpeg_preserves_headers_and_skips_id3() {
        let mut data = b"ID3\x03\0\0\0\0\0\x03abc".to_vec();
        data.extend([0xff, 0xfb, 0x90, 0]);
        data.extend([0; 413]);
        data.extend([0xff, 0xfb, 0x82, 0]);
        data.extend([0; 362]);
        for chunk in [1, 3, 11, 64, 4096] {
            let mut parser = Parser::default();
            let mut bytes = vec![];
            let mut sizes = vec![];
            for block in data.chunks(chunk) {
                let batch = parser.feed(block).unwrap();
                bytes.extend(batch.data);
                sizes.extend(batch.sizes);
            }
            assert_eq!(bytes, data[13..]);
            assert_eq!(sizes, [417, 366]);
            assert_eq!(parser.data_offset, 13);
            assert_eq!(parser.format.unwrap().sample_rate, 44100.);
        }
    }

    #[test]
    fn adts_exposes_lc_config_and_strips_header_and_crc() {
        let mut p = Parser::default();
        let data = [
            0xff, 0xf1, 0x50, 0x80, 0x01, 0x5f, 0xfc, 1, 2, 3, 0xff, 0xf0, 0x50, 0x80, 0x01, 0x7f,
            0xfc, 0, 0, 4, 5,
        ];
        let batch = p.feed(&data).unwrap();
        assert_eq!(batch.data, [1, 2, 3, 4, 5]);
        assert_eq!(batch.sizes, [3, 2]);
        assert_eq!(p.format.unwrap().codec, Codec::Aac([0x12, 0x10]));
        assert!(p.feed(&[0xff, 0xf1, 0x50, 0x80, 0, 0, 0]).is_err());
    }
}
