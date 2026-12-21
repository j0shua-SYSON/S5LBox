/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Audio File Stream Services. Callbacks are synchronous. The parser remains
//! available for property queries while guest code handles each notification.

mod parser;

use super::audio_file::{
    kAudioFileBadPropertySizeError, kAudioFilePropertyDataFormat as DATA_FORMAT,
    kAudioFilePropertyFileFormat as FILE_FORMAT,
    kAudioFilePropertyPacketSizeUpperBound as UPPER_BOUND,
};
use crate::abi::{CallFromHost, GuestFunction};
use crate::audio::{AudioDescription, AudioFormat};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::carbon_core::OSStatus;
use crate::frameworks::core_audio_types::{
    fourcc, kAudioFormatAppleIMA4, AudioStreamBasicDescription, AudioStreamPacketDescription,
};
use crate::mem::{guest_size_of, ConstPtr, MutPtr, MutVoidPtr};
use crate::Environment;
use parser::{Codec, Format, Packets, Parser};
use std::collections::HashMap;

const READY: u32 = fourcc(b"redy");
const OFFSET: u32 = fourcc(b"doff");
const LIST: u32 = fourcc(b"flst");
const COOKIE: u32 = fourcc(b"mgic");
const MAX_SIZE: u32 = fourcc(b"psze");
const BYTES: u32 = fourcc(b"bcnt");
const PACKETS: u32 = fourcc(b"pcnt");
const BIT_RATE: u32 = fourcc(b"brat");
const NO_PROPERTY: OSStatus = fourcc(b"pty?") as _;
const NOT_READY: OSStatus = fourcc(b"unk?") as _;
const BUSY: OSStatus = fourcc(b"nope") as _;
const INVALID: OSStatus = -50;

#[derive(Clone, Copy)]
struct Callbacks {
    context: MutVoidPtr,
    property: GuestFunction,
    packets: GuestFunction,
}
struct Stream {
    callbacks: Callbacks,
    parser: Parser,
    parsing: bool,
}

#[derive(Default)]
pub(super) struct State {
    streams: HashMap<MutVoidPtr, Stream>,
}

fn streams(env: &mut Environment) -> &mut HashMap<MutVoidPtr, Stream> {
    &mut env.framework_state.audio_toolbox.audio_file_stream.streams
}

fn AudioFileStreamOpen(
    env: &mut Environment,
    context: MutVoidPtr,
    property: GuestFunction,
    packets: GuestFunction,
    _hint: u32,
    out: MutPtr<MutVoidPtr>,
) -> OSStatus {
    if out.is_null() {
        return INVALID;
    }
    env.mem.write(out, MutVoidPtr::null());
    if packets.to_ptr().is_null() || property.to_ptr().is_null() {
        return INVALID;
    }
    let handle = env.mem.alloc(1);
    let callbacks = Callbacks {
        context,
        property,
        packets,
    };
    streams(env).insert(
        handle,
        Stream {
            callbacks,
            parser: Parser::default(),
            parsing: false,
        },
    );
    env.mem.write(out, handle);
    0
}

fn AudioFileStreamClose(env: &mut Environment, handle: MutVoidPtr) -> OSStatus {
    let Some(stream) = streams(env).remove(&handle) else {
        return INVALID;
    };
    // Do not let a new stream reuse the handle before its callback returns.
    if !stream.parsing {
        env.mem.free(handle);
    }
    0
}

fn asbd(format: Format) -> AudioStreamBasicDescription {
    let Format {
        sample_rate,
        channels,
        bytes_per_packet,
        frames_per_packet,
        codec,
        ..
    } = format;
    let (format, bits_per_channel) = match codec {
        Codec::Ima4 => {
            return AudioStreamBasicDescription {
                sample_rate,
                format_id: kAudioFormatAppleIMA4,
                format_flags: 0,
                bytes_per_packet,
                frames_per_packet,
                bytes_per_frame: 0,
                channels_per_frame: channels,
                bits_per_channel: 0,
                _reserved: 0,
            }
        }
        Codec::Pcm {
            bits,
            little_endian,
            float,
        } => (
            AudioFormat::LinearPcm {
                is_float: float,
                is_little_endian: little_endian,
            },
            bits,
        ),
        Codec::Mp3 => (AudioFormat::Mp3, 0),
        Codec::Aac(_) => (AudioFormat::Aac, 0),
    };
    AudioStreamBasicDescription::from_audio_description(AudioDescription {
        sample_rate,
        format,
        bytes_per_packet,
        frames_per_packet,
        channels_per_frame: channels,
        bits_per_channel,
    })
}

fn property_size(p: &Parser, key: u32) -> Result<u32, OSStatus> {
    if key == READY {
        return Ok(4);
    }
    let format = p.format.ok_or(NOT_READY)?;
    let desc = guest_size_of::<AudioStreamBasicDescription>();
    match key {
        FILE_FORMAT | MAX_SIZE | UPPER_BOUND | BIT_RATE => Ok(4),
        DATA_FORMAT => Ok(desc),
        LIST => Ok(desc + 4),
        COOKIE if matches!(format.codec, Codec::Aac(_)) => Ok(2),
        OFFSET => Ok(8),
        BYTES | PACKETS if p.data_length.is_some() => Ok(8),
        BYTES | PACKETS => Err(NOT_READY),
        _ => Err(NO_PROPERTY),
    }
}

fn AudioFileStreamGetPropertyInfo(
    env: &mut Environment,
    handle: MutVoidPtr,
    key: u32,
    size: MutPtr<u32>,
    writable: MutPtr<u8>,
) -> OSStatus {
    let Some(stream) = streams(env).get(&handle) else {
        return INVALID;
    };
    let result = property_size(&stream.parser, key);
    if !size.is_null() {
        env.mem.write(size, result.unwrap_or_default());
    }
    if !writable.is_null() {
        env.mem.write(writable, 0);
    }
    result.err().unwrap_or(0)
}

fn AudioFileStreamGetProperty(
    env: &mut Environment,
    handle: MutVoidPtr,
    key: u32,
    size: MutPtr<u32>,
    out: MutVoidPtr,
) -> OSStatus {
    if size.is_null() || out.is_null() {
        return INVALID;
    }
    let Some(stream) = env
        .framework_state
        .audio_toolbox
        .audio_file_stream
        .streams
        .get(&handle)
    else {
        return INVALID;
    };
    let p = &stream.parser;
    let need = match property_size(p, key) {
        Ok(n) => n,
        Err(status) => return status,
    };
    let capacity = env.mem.read(size);
    env.mem.write(size, need);
    if capacity < need {
        return kAudioFileBadPropertySizeError;
    }
    if key == READY {
        env.mem.write(out.cast(), u32::from(p.format.is_some()));
        return 0;
    }
    let format = p.format.unwrap();
    match key {
        FILE_FORMAT => env.mem.write(out.cast(), fourcc(&format.file_type)),
        DATA_FORMAT => env.mem.write(out.cast(), asbd(format)),
        LIST => {
            env.mem.write(out.cast(), asbd(format));
            // AudioFormatListItem includes a channel layout tag after the ASBD.
            let tag = if format.channels == 1 {
                (100u32 << 16) | 1
            } else {
                (101u32 << 16) | 2
            };
            env.mem.write((out.cast::<u8>() + (need - 4)).cast(), tag);
        }
        COOKIE => {
            let Codec::Aac(config) = format.codec else {
                return NO_PROPERTY;
            };
            env.mem.bytes_at_mut(out.cast(), 2).copy_from_slice(&config);
        }
        MAX_SIZE => env.mem.write(out.cast(), p.max_packet),
        UPPER_BOUND => {
            let upper = match format.codec {
                Codec::Mp3 => 2048,
                Codec::Aac(_) => 8191,
                _ => p.max_packet,
            };
            env.mem.write(out.cast(), upper);
        }
        OFFSET => env.mem.write(out.cast(), p.data_offset as i64),
        BYTES => env.mem.write(out.cast(), p.data_length.unwrap()),
        PACKETS => env.mem.write(
            out.cast(),
            p.data_length.unwrap() / u64::from(format.bytes_per_packet),
        ),
        BIT_RATE => {
            let width = if format.bytes_per_packet != 0 {
                format.bytes_per_packet as f64
            } else if p.packets > 0 {
                p.bytes as f64 / p.packets as f64
            } else {
                p.max_packet as f64
            };
            let rate = width * 8.0 * format.sample_rate / f64::from(format.frames_per_packet);
            env.mem.write(out.cast(), rate.round() as u32);
        }
        _ => return NO_PROPERTY,
    }
    0
}

fn AudioFileStreamSeek(
    env: &mut Environment,
    handle: MutVoidPtr,
    packet: i64,
    offset: MutPtr<i64>,
    flags: MutPtr<u32>,
) -> OSStatus {
    if offset.is_null() || flags.is_null() || packet < 0 {
        return INVALID;
    }
    let Some(stream) = streams(env).get(&handle) else {
        return INVALID;
    };
    let p = &stream.parser;
    let Some(format) = p.format else {
        return NOT_READY;
    };
    // Byte offsets here are relative to the start of the audio payload.
    if format.bytes_per_packet == 0 && packet != 0 {
        return fourcc(b"pck?") as _;
    }
    let Some(bytes) = packet.checked_mul(format.bytes_per_packet.into()) else {
        return INVALID;
    };
    if p.data_length.is_some_and(|n| bytes as u64 > n) {
        return fourcc(b"pck?") as _;
    }
    env.mem.write(offset, bytes);
    env.mem.write(flags, 0);
    0
}

fn announce(env: &mut Environment, handle: MutVoidPtr, callbacks: Callbacks) -> bool {
    let flags = env.mem.alloc_and_write(0u32);
    for key in [
        FILE_FORMAT,
        DATA_FORMAT,
        OFFSET,
        COOKIE,
        BYTES,
        PACKETS,
        READY,
    ] {
        let Some(stream) = streams(env).get(&handle) else {
            break;
        };
        if property_size(&stream.parser, key).is_err() {
            continue;
        }
        env.mem.write(flags, 0);
        let (): () = callbacks
            .property
            .call_from_host(env, (callbacks.context, handle, key, flags));
    }
    env.mem.free(flags.cast());
    streams(env).contains_key(&handle)
}

fn deliver(env: &mut Environment, callbacks: Callbacks, batch: Packets) {
    let length = batch.data.len() as u32;
    let data = env.mem.alloc(length);
    env.mem
        .bytes_at_mut(data.cast(), length)
        .copy_from_slice(&batch.data);
    let desc: MutPtr<AudioStreamPacketDescription> = if batch.sizes.is_empty() {
        MutPtr::null()
    } else {
        env.mem
            .alloc(guest_size_of::<AudioStreamPacketDescription>() * batch.count)
            .cast()
    };
    let mut start_offset = 0;
    for (index, data_byte_size) in batch.sizes.into_iter().enumerate() {
        env.mem.write(
            desc + index as u32,
            AudioStreamPacketDescription {
                start_offset,
                variable_frames_in_packet: 0,
                data_byte_size,
            },
        );
        start_offset += i64::from(data_byte_size);
    }
    let (): () = callbacks
        .packets
        .call_from_host(env, (callbacks.context, length, batch.count, data, desc));
    if !desc.is_null() {
        env.mem.free(desc.cast());
    }
    env.mem.free(data);
}

fn AudioFileStreamParseBytes(
    env: &mut Environment,
    handle: MutVoidPtr,
    length: u32,
    mut data: ConstPtr<u8>,
    flags: u32,
) -> OSStatus {
    if (data.is_null() && length != 0) || flags & !1 != 0 {
        return INVALID;
    }
    let Some(stream) = streams(env).get_mut(&handle) else {
        return INVALID;
    };
    if stream.parsing {
        return BUSY;
    }
    stream.parsing = true;
    if flags & 1 != 0 {
        stream.parser.discontinuity();
    }
    let callbacks = stream.callbacks;
    let mut left = length;
    let mut status = 0;
    while left > 0 {
        let n = left.min(parser::INPUT_CHUNK as u32);
        let Some(input) = env.mem.get_bytes_fallible(data.cast(), n) else {
            status = INVALID;
            break;
        };
        let parser = &mut env
            .framework_state
            .audio_toolbox
            .audio_file_stream
            .streams
            .get_mut(&handle)
            .unwrap()
            .parser;
        let was_ready = parser.format.is_some();
        let batch = match parser.feed(input) {
            Ok(batch) => batch,
            Err(err) => {
                status = fourcc(match err {
                    parser::Error::UnknownContainer => b"typ?",
                    parser::Error::Unsupported => b"fmt?",
                    parser::Error::Invalid => b"dta?",
                }) as _;
                break;
            }
        };
        if !was_ready && parser.format.is_some() && !announce(env, handle, callbacks) {
            break;
        }
        if batch.count != 0 {
            deliver(env, callbacks, batch);
        }
        left -= n;
        if left == 0 || !streams(env).contains_key(&handle) {
            break;
        }
        data = data + n;
    }
    if let Some(stream) = streams(env).get_mut(&handle) {
        stream.parsing = false;
    } else {
        env.mem.free(handle);
    }
    status
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(AudioFileStreamOpen(_, _, _, _, _)),
    export_c_func!(AudioFileStreamClose(_)),
    export_c_func!(AudioFileStreamParseBytes(_, _, _, _)),
    export_c_func!(AudioFileStreamGetPropertyInfo(_, _, _, _)),
    export_c_func!(AudioFileStreamGetProperty(_, _, _, _)),
    export_c_func!(AudioFileStreamSeek(_, _, _, _)),
];
