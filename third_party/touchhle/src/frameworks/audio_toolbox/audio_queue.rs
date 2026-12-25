/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `AudioQueue.h` (Audio Queue Services)
//!
//! The audio playback here is mapped onto OpenAL Soft for convenience.
//! Apple's implementation probably uses Core Audio instead.

use crate::abi::{CallFromHost, GuestFunction};
use crate::audio::openal as al;
use crate::audio::openal::al_types::*;
use crate::audio::openal::{OpenAL, OpenALManager};
use crate::audio::{decode_ima4, read_packet_file, PacketDecoder};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::carbon_core::OSStatus;
use crate::frameworks::core_audio_types::{
    debug_fourcc, fourcc, kAudioFormatAppleIMA4, kAudioFormatFlagIsBigEndian,
    kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger,
    kAudioFormatLinearPCM, kAudioFormatMPEG4AAC, kAudioFormatMPEGLayer3,
    AudioStreamBasicDescription, AudioStreamPacketDescription, AudioTimeStamp,
};
use crate::frameworks::core_foundation::cf_run_loop::{
    kCFRunLoopCommonModes, CFRunLoopGetMain, CFRunLoopMode, CFRunLoopRef,
};
use crate::frameworks::foundation::ns_run_loop;
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::mem::{
    guest_size_of, ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead,
};
use crate::objc::msg;
use crate::Environment;
use std::collections::{HashMap, VecDeque};

#[derive(Default)]
pub struct State {
    audio_queues: HashMap<AudioQueueRef, AudioQueueHostObject>,
}
impl State {
    fn get(framework_state: &mut crate::frameworks::State) -> &mut Self {
        &mut framework_state.audio_toolbox.audio_queue
    }
    fn get_with_context<'s, 'm: 's>(
        framework_state: &'s mut crate::frameworks::State,
        manager: &'m mut OpenALManager,
    ) -> (&'s mut Self, OpenAL<'s>) {
        (
            &mut framework_state.audio_toolbox.audio_queue,
            framework_state
                .audio_toolbox
                .al_context
                .make_al_context_current(manager),
        )
    }
}

struct AudioQueueHostObject {
    format: AudioStreamBasicDescription,
    callback_proc: AudioQueueOutputCallback,
    callback_user_data: MutVoidPtr,
    /// Weak reference
    run_loop: CFRunLoopRef,
    volume: f32,
    buffers: Vec<AudioQueueBufferRef>,
    /// There is also a queue of OpenAL buffers, which must be kept in sync:
    /// the nth item in this queue must also be the nth item in the OpenAL
    /// queue, though the OpenAL queue may be shorter.
    buffer_queue: VecDeque<AudioQueueBufferRef>,
    // Sample time is relative to the queue, independent of host latency.
    next_sample: u64,
    played_samples: u64,
    buffer_frames: VecDeque<u64>,
    packet_ranges: HashMap<AudioQueueBufferRef, Vec<std::ops::Range<usize>>>,
    packet_decoder: Option<PacketDecoder>,
    magic_cookie: Vec<u8>,
    is_running: AudioQueueIsRunning,
    /// After asynchronous disposal, drain existing audio without guest callbacks.
    is_disposing: bool,
    al_source: Option<ALuint>,
    al_unused_buffers: Vec<ALuint>,
    aq_is_running_proc: Option<AudioQueuePropertyListenerProc>,
    aq_is_running_user_data: Option<MutVoidPtr>,
    is_running_handler: bool,
}

/// Track whether the audio queue is meant to be running, in order to handle
/// OpenAL stop events caused by running out of data:
/// - If it's running, the OpenAL source can be restarted.
/// - If it's stopping asynchronously, the audio queue stop can be completed.
#[derive(PartialEq, Eq, Clone, Copy)]
enum AudioQueueIsRunning {
    Running,
    Stopping,
    Stopped,
}

#[repr(C, packed)]
pub struct OpaqueAudioQueue {
    _filler: u8,
}
unsafe impl SafeRead for OpaqueAudioQueue {}

pub type AudioQueueRef = MutPtr<OpaqueAudioQueue>;

#[repr(C, packed)]
pub struct AudioQueueBuffer {
    audio_data_bytes_capacity: u32,
    pub audio_data: MutVoidPtr,
    pub audio_data_byte_size: u32,
    user_data: MutVoidPtr,
    packet_description_capacity: u32,
    pub(crate) packet_descriptions: MutPtr<AudioStreamPacketDescription>,
    pub(crate) packet_description_count: u32,
}
unsafe impl SafeRead for AudioQueueBuffer {}

pub type AudioQueueBufferRef = MutPtr<AudioQueueBuffer>;

/// (*void)(void *in_user_data, AudioQueueRef in_aq, AudioQueueBufferRef in_buf)
pub type AudioQueueOutputCallback = GuestFunction;

type AudioQueueParameterID = u32;
pub const kAudioQueueParam_Volume: AudioQueueParameterID = 1;

type AudioQueueParameterValue = f32;

pub type AudioQueuePropertyID = u32;
const kAudioQueueProperty_MagicCookie: AudioQueuePropertyID = fourcc(b"aqmc");
pub const kAudioQueueProperty_IsRunning: AudioQueuePropertyID = fourcc(b"aqrn");

/// (*void)(void *in_user_data, AudioQueueRef in_aq, AudioQueuePropertyID in_id)
type AudioQueuePropertyListenerProc = GuestFunction;

const kAudioQueueErr_InvalidBuffer: OSStatus = -66687;
const kAudioQueueErr_InvalidPropertySize: OSStatus = -66683;
const kAudioQueueErr_CannotStart: OSStatus = -66681;
const kAudioQueueErr_InvalidDevice: OSStatus = -66680;
const kAudioQueueErr_BufferInQueue: OSStatus = -66679;

pub fn AudioQueueNewOutput(
    env: &mut Environment,
    in_format: ConstPtr<AudioStreamBasicDescription>,
    in_callback_proc: AudioQueueOutputCallback,
    in_user_data: MutVoidPtr,
    in_callback_run_loop: CFRunLoopRef,
    in_callback_run_loop_mode: CFRunLoopMode,
    in_flags: u32,
    out_aq: MutPtr<AudioQueueRef>,
) -> OSStatus {
    // reserved
    assert!(in_flags == 0);
    // NULL is a synonym of kCFRunLoopCommonModes here
    assert!(
        in_callback_run_loop_mode.is_null() || {
            let common_modes = get_static_str(env, kCFRunLoopCommonModes);
            msg![env; in_callback_run_loop_mode isEqual:common_modes]
        }
    );

    let in_callback_run_loop = if in_callback_run_loop.is_null() {
        // FIXME: According to the documentation, "one of the audio queue's
        // internal threads" should be used if you don't specify a run loop.
        // We should have an "internal thread" instead of using the main thread.
        CFRunLoopGetMain(env)
    } else {
        in_callback_run_loop
    };

    let format = env.mem.read(in_format);

    let host_object = AudioQueueHostObject {
        format,
        callback_proc: in_callback_proc,
        callback_user_data: in_user_data,
        run_loop: in_callback_run_loop,
        volume: 1.0,
        buffers: Vec::new(),
        buffer_queue: VecDeque::new(),
        next_sample: 0,
        played_samples: 0,
        buffer_frames: VecDeque::new(),
        packet_ranges: HashMap::new(),
        packet_decoder: match format.format_id {
            kAudioFormatMPEGLayer3 => PacketDecoder::new(None).ok(),
            kAudioFormatMPEG4AAC => {
                PacketDecoder::aac_lc(format.sample_rate, format.channels_per_frame).ok()
            }
            _ => None,
        },
        magic_cookie: Vec::new(),
        is_running: AudioQueueIsRunning::Stopped,
        is_disposing: false,
        al_source: None,
        al_unused_buffers: Vec::new(),
        aq_is_running_proc: None,
        aq_is_running_user_data: None,
        is_running_handler: false,
    };

    let aq_ref = env.mem.alloc_and_write(OpaqueAudioQueue { _filler: 0 });
    State::get(&mut env.framework_state)
        .audio_queues
        .insert(aq_ref, host_object);
    env.mem.write(out_aq, aq_ref);

    ns_run_loop::add_audio_queue(env, in_callback_run_loop, aq_ref);

    log_if_broken_audio_format(&format);

    if !is_supported_audio_format(&format) {
        log_dbg!("Warning: Audio queue {:?} will be ignored because its format is not yet supported: {:#?}", aq_ref, format);
    }

    log_dbg!(
        "AudioQueueNewOutput() for format {:#?}, new audio queue handle: {:?}",
        format,
        aq_ref,
    );

    0 // success
}

pub fn AudioQueueGetParameter(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_param_id: AudioQueueParameterID,
    out_value: MutPtr<AudioQueueParameterValue>,
) -> OSStatus {
    return_if_null!(in_aq);

    assert!(in_param_id == kAudioQueueParam_Volume); // others unimplemented

    let state = State::get(&mut env.framework_state);
    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();

    env.mem.write(out_value, host_object.volume);

    0 // success
}

pub fn AudioQueueSetParameter(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_param_id: AudioQueueParameterID,
    in_value: AudioQueueParameterValue,
) -> OSStatus {
    return_if_null!(in_aq);

    assert!(in_param_id == kAudioQueueParam_Volume); // others unimplemented

    let state = State::get(&mut env.framework_state);
    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();

    host_object.volume = in_value;
    log_dbg!(
        "AudioQueueSetParameter kAudioQueueParam_Volume is set to {}",
        host_object.volume
    );
    if let Some(al_source) = host_object.al_source {
        let context = env
            .framework_state
            .audio_toolbox
            .make_al_context_current(&mut env.openal_manager);

        // If not clamped, OpenAL generates an error.
        // While Apple's docs states that this range is expected,
        // setting outside of range values do not generate errors
        // (tested on both macOS and iOS).
        let in_value = in_value.clamp(0.0, 1.0);

        unsafe {
            context.Sourcef(al_source, al::AL_MAX_GAIN, in_value);
            assert!(context.GetError() == 0);
        }
    }

    0 // success
}

pub(crate) fn AudioQueueAllocateBufferWithPacketDescriptions(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_buffer_byte_size: GuestUSize,
    in_number_packet_desc: GuestUSize,
    out_buffer: MutPtr<AudioQueueBufferRef>,
) -> OSStatus {
    let Some(size) =
        in_number_packet_desc.checked_mul(guest_size_of::<AudioStreamPacketDescription>())
    else {
        return -50;
    };
    let status = AudioQueueAllocateBuffer(env, in_aq, in_buffer_byte_size, out_buffer);
    if status != 0 {
        return status;
    }
    let ptr = env.mem.read(out_buffer);
    let mut buffer = env.mem.read(ptr);
    buffer.packet_description_capacity = in_number_packet_desc;
    buffer.packet_descriptions = if size == 0 {
        Ptr::null()
    } else {
        env.mem.alloc(size).cast()
    };
    env.mem.write(ptr, buffer);
    0
}

pub fn AudioQueueAllocateBuffer(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_buffer_byte_size: GuestUSize,
    out_buffer: MutPtr<AudioQueueBufferRef>,
) -> OSStatus {
    return_if_null!(in_aq);

    let host_object = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
        .unwrap();

    let audio_data = env.mem.alloc(in_buffer_byte_size);
    let buffer_ptr = env.mem.alloc_and_write(AudioQueueBuffer {
        audio_data_bytes_capacity: in_buffer_byte_size,
        audio_data,
        audio_data_byte_size: 0,
        user_data: Ptr::null(),
        packet_description_capacity: 0,
        packet_descriptions: Ptr::null(),
        packet_description_count: 0,
    });
    host_object.buffers.push(buffer_ptr);
    env.mem.write(out_buffer, buffer_ptr);

    0 // success
}

fn AudioQueueEnqueueBufferWithParameters(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_buffer: AudioQueueBufferRef,
    in_num_packet_descs: u32,
    in_packet_descs: MutVoidPtr,
    in_trim_frames_at_start: u32,
    in_trim_frames_at_end: u32,
    in_num_param_values: u32,
    in_param_values: MutVoidPtr,
    in_start_time: ConstPtr<AudioTimeStamp>,
    out_actual_start_time: MutPtr<AudioTimeStamp>,
) -> OSStatus {
    return_if_null!(in_aq);
    // Trimming, per-buffer parameter changes and deferred starts need decoder
    // support. Reject them before committing a buffer or writing output.
    if in_trim_frames_at_start != 0
        || in_trim_frames_at_end != 0
        || in_num_param_values != 0
        || !in_start_time.is_null()
    {
        return -50; // paramErr
    }
    let _ = in_param_values;
    let start = State::get(&mut env.framework_state).audio_queues[&in_aq].next_sample;
    let result =
        AudioQueueEnqueueBuffer(env, in_aq, in_buffer, in_num_packet_descs, in_packet_descs);
    if result == 0 && !out_actual_start_time.is_null() {
        env.mem.write(
            out_actual_start_time,
            AudioTimeStamp {
                flags: 1, // kAudioTimeStampSampleTimeValid
                sample_time: start as f64,
                ..Default::default()
            },
        );
    }
    result
}

pub fn AudioQueueEnqueueBuffer(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_buffer: AudioQueueBufferRef,
    in_num_packet_descs: u32,
    in_packet_descs: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_aq);

    let host_object = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
        .unwrap();

    if !host_object.buffers.contains(&in_buffer) {
        return kAudioQueueErr_InvalidBuffer;
    }
    if host_object.buffer_queue.contains(&in_buffer) {
        return kAudioQueueErr_BufferInQueue;
    }
    let buffer = env.mem.read(in_buffer);
    if buffer.audio_data_byte_size > buffer.audio_data_bytes_capacity {
        return kAudioQueueErr_InvalidBuffer;
    }
    let format = &host_object.format;
    let mut frames = if format.bytes_per_frame != 0 {
        u64::from(buffer.audio_data_byte_size / format.bytes_per_frame)
    } else if format.bytes_per_packet != 0 {
        u64::from(buffer.audio_data_byte_size / format.bytes_per_packet)
            * u64::from(format.frames_per_packet)
    } else {
        0
    };
    if matches!(
        host_object.format.format_id,
        kAudioFormatMPEGLayer3 | kAudioFormatMPEG4AAC
    ) {
        let (count, descriptions) = if !in_packet_descs.is_null() {
            (
                in_num_packet_descs,
                in_packet_descs.cast::<AudioStreamPacketDescription>(),
            )
        } else {
            if buffer.packet_description_count > buffer.packet_description_capacity {
                return kAudioQueueErr_InvalidBuffer;
            }
            (buffer.packet_description_count, buffer.packet_descriptions)
        };
        // AAC access units have no self-synchronizing frame header.
        if host_object.packet_decoder.is_none()
            || (host_object.format.format_id == kAudioFormatMPEG4AAC && count == 0)
        {
            return kAudioQueueErr_InvalidBuffer;
        }
        let mut ranges = Vec::new();
        if count != 0 {
            if descriptions.is_null() || count > buffer.audio_data_byte_size {
                return kAudioQueueErr_InvalidBuffer;
            }
            frames = 0;
            for i in 0..count {
                let desc = env.mem.read(descriptions + i);
                frames += u64::from(if desc.variable_frames_in_packet == 0 {
                    format.frames_per_packet
                } else {
                    desc.variable_frames_in_packet
                });
                let Ok(start) = usize::try_from(desc.start_offset) else {
                    return kAudioQueueErr_InvalidBuffer;
                };
                let Some(end) = start.checked_add(desc.data_byte_size as usize) else {
                    return kAudioQueueErr_InvalidBuffer;
                };
                if end > buffer.audio_data_byte_size as usize || start == end {
                    return kAudioQueueErr_InvalidBuffer;
                }
                ranges.push(start..end);
            }
        }
        // An empty range list denotes a self-contained MP3 frame stream, used
        // by clients that do not supply descriptions for constant bit-rate data.
        host_object.packet_ranges.insert(in_buffer, ranges);
    }

    host_object.buffer_queue.push_back(in_buffer);
    host_object.buffer_frames.push_back(frames);
    host_object.next_sample = host_object.next_sample.saturating_add(frames);
    log_dbg!("New buffer enqueued: {:?}", in_buffer);

    0 // success
}

fn AudioQueueAddPropertyListener(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_id: AudioQueuePropertyID,
    in_proc: AudioQueuePropertyListenerProc,
    in_user_data: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_aq);

    if in_id == kAudioQueueProperty_IsRunning {
        let host_object = State::get(&mut env.framework_state)
            .audio_queues
            .get_mut(&in_aq)
            .unwrap();

        host_object.aq_is_running_proc = Some(in_proc);
        host_object.aq_is_running_user_data = Some(in_user_data);
    } else {
        log!(
            "TODO: AudioQueueAddPropertyListener({:?}, {}, {:?}, {:?})",
            in_aq,
            debug_fourcc(in_id),
            in_proc,
            in_user_data
        );
    }
    0 // success
}
fn AudioQueueRemovePropertyListener(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_id: AudioQueuePropertyID,
    in_proc: AudioQueuePropertyListenerProc,
    in_user_data: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_aq);

    if in_id == kAudioQueueProperty_IsRunning {
        let host_object = State::get(&mut env.framework_state)
            .audio_queues
            .get_mut(&in_aq)
            .unwrap();

        host_object.aq_is_running_proc = None;
        host_object.aq_is_running_user_data = None;
    } else {
        log!(
            "TODO: AudioQueueRemovePropertyListener({:?}, {}, {:?}, {:?})",
            in_aq,
            debug_fourcc(in_id),
            in_proc,
            in_user_data
        );
    }
    0 // success
}

fn property_size(queue: &AudioQueueHostObject, property_id: AudioQueuePropertyID) -> GuestUSize {
    match property_id {
        kAudioQueueProperty_IsRunning => guest_size_of::<u32>(),
        kAudioQueueProperty_MagicCookie => queue.magic_cookie.len() as u32,
        _ => 0,
    }
}

fn AudioQueueGetPropertySize(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_property_id: AudioQueuePropertyID,
    out_data_size: MutPtr<u32>,
) -> OSStatus {
    return_if_null!(out_data_size);
    let Some(queue) = State::get(&mut env.framework_state)
        .audio_queues
        .get(&in_aq)
    else {
        return -50;
    };
    let size = property_size(queue, in_property_id);
    env.mem.write(out_data_size, size);
    if size != 0 {
        0
    } else {
        kAudioQueueErr_InvalidDevice
    }
}

fn AudioQueueGetProperty(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_property_id: AudioQueuePropertyID,
    out_property_data: MutVoidPtr,
    io_data_size: MutPtr<u32>,
) -> OSStatus {
    return_if_null!(out_property_data);
    return_if_null!(io_data_size);
    let Some(queue) = State::get(&mut env.framework_state)
        .audio_queues
        .get(&in_aq)
    else {
        return -50;
    };
    let required_size = property_size(queue, in_property_id);
    if required_size == 0 {
        return kAudioQueueErr_InvalidDevice;
    }
    if env.mem.read(io_data_size) < required_size {
        return kAudioQueueErr_InvalidPropertySize;
    }
    env.mem.write(io_data_size, required_size);
    match in_property_id {
        kAudioQueueProperty_IsRunning => {
            let is_running = u32::from(queue.is_running != AudioQueueIsRunning::Stopped);
            env.mem.write(out_property_data.cast(), is_running);
        }
        kAudioQueueProperty_MagicCookie => {
            env.mem
                .bytes_at_mut(out_property_data.cast(), required_size)
                .copy_from_slice(&queue.magic_cookie);
        }
        _ => return kAudioQueueErr_InvalidDevice,
    }
    0
}

pub(crate) fn set_magic_cookie(env: &mut Environment, aq: AudioQueueRef, data: &[u8]) -> OSStatus {
    let Some(queue) = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&aq)
    else {
        return -50;
    };
    if queue.format.format_id != kAudioFormatMPEG4AAC || !queue.buffer_queue.is_empty() {
        return kAudioQueueErr_InvalidDevice;
    }
    let Ok(decoder) = PacketDecoder::new(Some(data)) else {
        return -50;
    };
    queue.magic_cookie = data.to_vec();
    queue.packet_decoder = Some(decoder);
    0
}

fn AudioQueueSetProperty(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_property_id: AudioQueuePropertyID,
    in_property_data: ConstVoidPtr,
    in_data_size: u32,
) -> OSStatus {
    if in_property_id != kAudioQueueProperty_MagicCookie {
        return kAudioQueueErr_InvalidDevice;
    }
    if in_property_data.is_null() || !(2..=65536).contains(&in_data_size) {
        return kAudioQueueErr_InvalidPropertySize;
    }
    let bytes = env
        .mem
        .bytes_at(in_property_data.cast(), in_data_size)
        .to_owned();
    set_magic_cookie(env, in_aq, &bytes)
}

pub fn log_if_broken_audio_format(format: &AudioStreamBasicDescription) {
    let bytes_per_channel = format.bits_per_channel / 8;
    let expected_bytes_per_packet = format.bytes_per_frame * format.frames_per_packet;
    let expected_bytes_per_frame = format.channels_per_frame * bytes_per_channel;
    if format.bytes_per_packet < expected_bytes_per_packet
        || format.bytes_per_frame < expected_bytes_per_frame
    {
        log!(
            "Warning: Stream format has non-sensical values: {:?}",
            format
        );
    }
}

/// Check if the format of an audio queue is one we currently support.
/// If not, we should skip trying to play it rather than crash.
pub fn is_supported_audio_format(format: &AudioStreamBasicDescription) -> bool {
    let &AudioStreamBasicDescription {
        format_id,
        format_flags,
        channels_per_frame,
        bits_per_channel,
        bytes_per_frame,
        ..
    } = format;
    match format_id {
        kAudioFormatMPEGLayer3 | kAudioFormatMPEG4AAC => {
            channels_per_frame == 1 || channels_per_frame == 2
        }
        kAudioFormatAppleIMA4 => (channels_per_frame == 1) || (channels_per_frame == 2),
        kAudioFormatLinearPCM => {
            // TODO: support more PCM formats
            (channels_per_frame == 1 || channels_per_frame == 2)
                && (bits_per_channel == 8 || bits_per_channel == 16 || bits_per_channel == 32)
                && ((format_flags & kAudioFormatFlagIsPacked) != 0
                    || ((bits_per_channel / 8) * channels_per_frame) == bytes_per_frame)
                && (format_flags & kAudioFormatFlagIsBigEndian) == 0
                && (format_flags & kAudioFormatFlagIsFloat) == 0
        }
        _ => false,
    }
}

/// Decode an [AudioQueueBuffer] or [super::audio_unit::AudioBuffer]'s content
/// to raw PCM suitable for an OpenAL buffer.
pub fn decode_buffer(
    mem: &Mem,
    format: &AudioStreamBasicDescription,
    audio_data: MutPtr<u8>,
    audio_data_byte_size: GuestUSize,
) -> (ALenum, ALsizei, Vec<u8>) {
    let data_slice = mem.bytes_at(audio_data, audio_data_byte_size);

    assert!(is_supported_audio_format(format));

    match format.format_id {
        kAudioFormatMPEGLayer3 => {
            let file = read_packet_file(data_slice).expect("Invalid MP3 audio buffer");
            let pcm = PacketDecoder::new(None)
                .unwrap()
                .decode(file.packets.iter().map(|p| &file.bytes[p.clone()]))
                .expect("MP3 decode failed");
            (
                if pcm.channels == 1 {
                    al::AL_FORMAT_MONO16
                } else {
                    al::AL_FORMAT_STEREO16
                },
                pcm.sample_rate as _,
                pcm.bytes,
            )
        }
        kAudioFormatAppleIMA4 => {
            assert!(data_slice.len().is_multiple_of(34));
            let mut out_pcm = Vec::<u8>::with_capacity((data_slice.len() / 34) * 64 * 2);
            let packets = data_slice.chunks(34);

            if format.channels_per_frame == 1 {
                for packet in packets {
                    let pcm_packet: [i16; 64] = decode_ima4(packet.try_into().unwrap());
                    let pcm_bytes: &[u8] = unsafe {
                        std::slice::from_raw_parts(pcm_packet.as_ptr() as *const u8, 128)
                    };
                    out_pcm.extend_from_slice(pcm_bytes);
                }

                (al::AL_FORMAT_MONO16, format.sample_rate as ALsizei, out_pcm)
            } else {
                let mut peekable_packets = packets.peekable();
                while peekable_packets.peek().is_some() {
                    let left = peekable_packets.next().unwrap();
                    let left_pcm_packet: [i16; 64] = decode_ima4(left.try_into().unwrap());
                    let right = peekable_packets.next().unwrap();
                    let right_pcm_packet: [i16; 64] = decode_ima4(right.try_into().unwrap());
                    for (l, r) in left_pcm_packet.iter().zip(right_pcm_packet.iter()) {
                        out_pcm.extend_from_slice(&l.to_le_bytes());
                        out_pcm.extend_from_slice(&r.to_le_bytes());
                    }
                }

                (
                    al::AL_FORMAT_STEREO16,
                    format.sample_rate as ALsizei,
                    out_pcm,
                )
            }
        }
        kAudioFormatLinearPCM => {
            // The end of the data might be misaligned (this happens in Crash
            // Bandicoot Nitro Kart 3D somehow).
            let misaligned_by = data_slice.len() % (format.bytes_per_frame as usize);
            let data_slice = if misaligned_by != 0 {
                &data_slice[..data_slice.len() - misaligned_by]
            } else {
                data_slice
            };

            let bytes_per_channel = format.bits_per_channel / 8;
            let actual_bytes_per_frame = format.channels_per_frame * bytes_per_channel;
            let actual_channels_per_frame = format.bytes_per_frame / bytes_per_channel;

            // In case the audio format has inconsistent values, we apply some
            // processing before passing it to OpenAL.
            // This is the case in Resident Evil 4
            let processed_data: Vec<u8> = if actual_bytes_per_frame == format.bytes_per_frame {
                data_slice.to_owned()
            } else {
                let actual_frame_count = data_slice.len() / actual_bytes_per_frame as usize;
                let processed_frame_count = format.bytes_per_frame as usize * actual_frame_count;
                let mut processed_data = Vec::<u8>::with_capacity(processed_frame_count);
                for frame in data_slice.chunks(actual_bytes_per_frame as usize) {
                    // Fetch only frame bytes
                    let frame_bytes = &frame[frame.len() - format.bytes_per_frame as usize..];
                    // Change from big to little endian
                    // It's been observed in Resident Evil 4 that, although the
                    // audio format doesn't say anything about it being in big
                    // endian, the data in the buffer has their values in big
                    // endian and must be converted to little endian before
                    // passing them to OpenAL.
                    match format.bytes_per_frame {
                        1 => processed_data.extend(
                            &u8::from_be_bytes(frame_bytes.try_into().unwrap()).to_le_bytes(),
                        ),
                        2 => processed_data.extend_from_slice(
                            &u16::from_be_bytes(frame_bytes.try_into().unwrap()).to_le_bytes(),
                        ),
                        4 => processed_data.extend_from_slice(
                            &u32::from_be_bytes(frame_bytes.try_into().unwrap()).to_le_bytes(),
                        ),
                        8 => processed_data.extend_from_slice(
                            &u64::from_be_bytes(frame_bytes.try_into().unwrap()).to_le_bytes(),
                        ),
                        16 => processed_data.extend_from_slice(
                            &u128::from_be_bytes(frame_bytes.try_into().unwrap()).to_le_bytes(),
                        ),
                        _ => unimplemented!(),
                    };
                }
                processed_data
            };

            let f = match (actual_channels_per_frame, format.bits_per_channel) {
                (1, 8) => al::AL_FORMAT_MONO8,
                (1, 16) => al::AL_FORMAT_MONO16,
                (2, 8) => al::AL_FORMAT_STEREO8,
                (2, 16) => al::AL_FORMAT_STEREO16,
                (2, 32) => {
                    assert!((format.format_flags & kAudioFormatFlagIsSignedInteger) != 0);
                    assert!(processed_data.len().is_multiple_of(4));
                    let new_size = (processed_data.len() / 4) * 2; // size from 32-bit to 16-bit
                    let mut new_processed_data = Vec::<u8>::with_capacity(new_size);
                    for chunk in processed_data.chunks(4) {
                        let val: i32 = i32::from_le_bytes(chunk.try_into().unwrap());
                        let new_val: i16 = (val >> 16) as i16;
                        new_processed_data.extend(new_val.to_le_bytes());
                    }
                    return (
                        al::AL_FORMAT_STEREO16,
                        format.sample_rate as ALsizei,
                        new_processed_data,
                    );
                }
                _ => unreachable!(),
            };
            (f, format.sample_rate as ALsizei, processed_data)
        }
        _ => unreachable!(),
    }
}

/// Ensure an audio queue has an OpenAL source and at least one queued OpenAL
/// buffer.
fn prime_audio_queue(env: &mut Environment, in_aq: AudioQueueRef) -> Result<(), ()> {
    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();

    if !is_supported_audio_format(&host_object.format) {
        return Err(());
    }

    if host_object.al_source.is_none() {
        // If not clamped, OpenAL generates an error.
        // While Apple's docs states that this range is expected,
        // setting outside of range values do not generate errors
        // (tested on both macOS and iOS).
        let volume = host_object.volume.clamp(0.0, 1.0);
        let mut al_source = 0;
        unsafe {
            context.GenSources(1, &mut al_source);
            context.Sourcef(al_source, al::AL_MAX_GAIN, volume);
            assert!(context.GetError() == 0);
        };
        host_object.al_source = Some(al_source);
    }
    let al_source = host_object.al_source.unwrap();

    loop {
        let mut al_buffers_queued = 0;
        let mut al_buffers_processed = 0;
        unsafe {
            context.GetSourcei(al_source, al::AL_BUFFERS_QUEUED, &mut al_buffers_queued);
            context.GetSourcei(
                al_source,
                al::AL_BUFFERS_PROCESSED,
                &mut al_buffers_processed,
            );
            assert!(context.GetError() == 0);
        }
        let al_buffers_queued: usize = al_buffers_queued.try_into().unwrap();
        let al_buffers_processed: usize = al_buffers_processed.try_into().unwrap();

        assert!(al_buffers_queued <= host_object.buffer_queue.len());
        let unprocessed_buffers = al_buffers_queued - al_buffers_processed;

        if unprocessed_buffers > 1 || al_buffers_queued == host_object.buffer_queue.len() {
            break;
        }

        let next_buffer_idx = al_buffers_queued;
        let next_buffer_ref = host_object.buffer_queue[next_buffer_idx];
        let next_buffer = env.mem.read(next_buffer_ref);

        log_dbg!(
            "Decoding buffer {:?} for queue {:?}",
            next_buffer_ref,
            in_aq
        );

        let (al_format, al_frequency, data) = if let Some(decoder) = &mut host_object.packet_decoder
        {
            let bytes = env.mem.bytes_at(
                next_buffer.audio_data.cast(),
                next_buffer.audio_data_byte_size,
            );
            let ranges = &host_object.packet_ranges[&next_buffer_ref];
            let pcm = if ranges.is_empty() {
                let file = read_packet_file(bytes)?;
                decoder.decode(file.packets.iter().map(|p| &file.bytes[p.clone()]))?
            } else {
                decoder.decode(ranges.iter().map(|p| &bytes[p.clone()]))?
            };
            if pcm.channels != host_object.format.channels_per_frame
                || pcm.sample_rate as f64 != host_object.format.sample_rate
            {
                return Err(());
            }
            (
                if pcm.channels == 1 {
                    al::AL_FORMAT_MONO16
                } else {
                    al::AL_FORMAT_STEREO16
                },
                pcm.sample_rate as _,
                pcm.bytes,
            )
        } else {
            decode_buffer(
                &env.mem,
                &host_object.format,
                next_buffer.audio_data.cast(),
                next_buffer.audio_data_byte_size,
            )
        };
        let next_al_buffer = host_object.al_unused_buffers.pop().unwrap_or_else(|| {
            let mut al_buffer = 0;
            unsafe { context.GenBuffers(1, &mut al_buffer) };
            assert!(unsafe { context.GetError() } == 0);
            al_buffer
        });
        unsafe {
            context.BufferData(
                next_al_buffer,
                al_format,
                data.as_ptr() as *const ALvoid,
                data.len().try_into().unwrap(),
                al_frequency,
            )
        };
        unsafe { context.SourceQueueBuffers(al_source, 1, &next_al_buffer) };
        assert!(unsafe { context.GetError() } == 0);
    }
    Ok(())
}

fn unqueue_buffers<F: FnMut(ALuint)>(al_source: ALuint, context: &OpenAL<'_>, mut callback: F) {
    loop {
        let mut al_buffers_processed = 0;
        unsafe {
            context.GetSourcei(
                al_source,
                al::AL_BUFFERS_PROCESSED,
                &mut al_buffers_processed,
            );
            assert!(context.GetError() == 0);
        }
        if al_buffers_processed == 0 {
            break;
        }

        let mut al_buffer = 0;
        unsafe {
            context.SourceUnqueueBuffers(al_source, 1, &mut al_buffer);
            assert!(context.GetError() == 0);
        }

        callback(al_buffer);
    }
}

/// For use by `NSRunLoop`: check the status of an audio queue, recycle buffers,
/// call callbacks, push new buffers etc.
pub fn handle_audio_queue(env: &mut Environment, in_aq: AudioQueueRef) {
    if !State::get(&mut env.framework_state)
        .audio_queues
        .contains_key(&in_aq)
    {
        return;
    }
    // Collect used buffers and call the user callback so the app can provide
    // new buffers.

    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();
    let Some(al_source) = host_object.al_source else {
        return;
    };
    if !is_supported_audio_format(&host_object.format) {
        return;
    }
    if host_object.is_running_handler {
        // Already running, prevent infinite loop from reentrancy
        return;
    }

    host_object.is_running_handler = true;

    let mut buffers_to_reuse = Vec::new();

    unqueue_buffers(al_source, &context, |al_buffer| {
        host_object.al_unused_buffers.push(al_buffer);
        let buffer_ref = host_object.buffer_queue.pop_front().unwrap();
        host_object.played_samples = host_object
            .played_samples
            .saturating_add(host_object.buffer_frames.pop_front().unwrap());
        buffers_to_reuse.push(buffer_ref);
    });

    let &mut AudioQueueHostObject {
        callback_proc,
        callback_user_data,
        ..
    } = host_object;

    for buffer_ref in buffers_to_reuse.drain(..) {
        let Some(queue) = State::get(&mut env.framework_state)
            .audio_queues
            .get(&in_aq)
        else {
            return;
        };
        if queue.is_disposing {
            break;
        }
        log_dbg!(
            "Recyling buffer {:?} for queue {:?}. Calling callback {:?} with user data {:?}.",
            buffer_ref,
            in_aq,
            callback_proc,
            callback_user_data
        );

        let () = callback_proc.call_from_host(env, (callback_user_data, in_aq, buffer_ref));
    }

    // Push new buffers etc.
    let Some(host_object) = State::get(&mut env.framework_state)
        .audio_queues
        .get(&in_aq)
    else {
        return;
    };
    if host_object.is_disposing && host_object.buffer_queue.is_empty() {
        AudioQueueDispose(env, in_aq, true);
        return;
    }
    // A callback may stop the queue; use its current state before restarting AL.
    let is_running = host_object.is_running;
    _ = prime_audio_queue(env, in_aq);

    let context = env
        .framework_state
        .audio_toolbox
        .make_al_context_current(&mut env.openal_manager);

    if is_running != AudioQueueIsRunning::Stopped {
        unsafe {
            let mut al_source_state = 0;
            context.GetSourcei(al_source, al::AL_SOURCE_STATE, &mut al_source_state);
            assert!(context.GetError() == 0);
            // Source probably ran out data and needs restarting
            // TODO: We currently have to do this even when touchHLE is not
            // lagging, because we're not ensuring OpenAL always has at least
            // one buffer it hasn't processed yet. We need to change our queue
            // handling.
            if al_source_state == al::AL_STOPPED {
                context.SourcePlay(al_source);
                log_dbg!("Restarted OpenAL source for queue {:?}", in_aq);
            }
        }
    }

    if is_running == AudioQueueIsRunning::Stopping {
        let mut al_source_state = 0;
        unsafe {
            context.GetSourcei(al_source, al::AL_SOURCE_STATE, &mut al_source_state);
            assert!(context.GetError() == 0);
        }

        // If OpenAL still says the source is stopped, it must have run out of
        // data, and therefore it's time to complete the "asynchronous stop".
        if al_source_state == al::AL_STOPPED {
            log_dbg!(
                "OpenAL source stopped for queue {:?}, completing asynchronous stop.",
                in_aq
            );
            finish_stopping_audio_queue(env, in_aq);
        }
    }

    if let Some(host_object) = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
    {
        host_object.is_running_handler = false;
    }
}

fn AudioQueuePrime(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    _in_number_of_frames_to_prepare: u32,
    out_number_of_frames_prepared: MutPtr<u32>,
) -> OSStatus {
    return_if_null!(in_aq);

    match prime_audio_queue(env, in_aq) {
        Ok(_) => {
            assert!(out_number_of_frames_prepared.is_null()); // TODO
            0 // success
        }
        Err(_) => {
            log!("Warning: Cannot prime audio queue!");
            kAudioQueueErr_CannotStart
        }
    }
}

fn notify_aq_is_running(env: &mut Environment, in_aq: AudioQueueRef) {
    let host_object = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
        .unwrap();

    if let (Some(in_proc), Some(in_user_data)) = (
        host_object.aq_is_running_proc,
        host_object.aq_is_running_user_data,
    ) {
        <GuestFunction as CallFromHost<(), (MutVoidPtr, Ptr<OpaqueAudioQueue, true>, u32)>>::
        call_from_host(
            &in_proc, env, (in_user_data, in_aq, kAudioQueueProperty_IsRunning)
        );
    }
}

/// A queue's sample position is the sum of buffers already removed from
/// OpenAL and its offset into the buffers still attached to that source.
fn AudioQueueGetCurrentTime(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    timeline: MutVoidPtr,
    stamp: MutPtr<AudioTimeStamp>,
    discontinuity: MutPtr<u8>,
) -> OSStatus {
    return_if_null!(in_aq);
    return_if_null!(stamp);
    if !timeline.is_null() {
        return -50;
    }
    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);
    let Some(queue) = state.audio_queues.get(&in_aq) else {
        return kAudioQueueErr_InvalidDevice;
    };
    let mut offset = 0;
    if let Some(source) = queue.al_source {
        const SAMPLE_OFFSET: ALenum = 0x1025;
        unsafe {
            context.GetSourcei(source, SAMPLE_OFFSET, &mut offset);
            if context.GetError() != 0 {
                offset = 0;
            }
        }
    }
    let sample = queue.played_samples.saturating_add(offset.max(0) as u64);
    env.mem.write(
        stamp,
        AudioTimeStamp {
            flags: 1,
            sample_time: sample as f64,
            ..Default::default()
        },
    );
    if !discontinuity.is_null() {
        env.mem.write(discontinuity, 0);
    }
    0
}

pub fn AudioQueueStart(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_device_start_time: ConstPtr<AudioTimeStamp>,
) -> OSStatus {
    return_if_null!(in_aq);

    assert!(in_device_start_time.is_null()); // TODO

    _ = prime_audio_queue(env, in_aq);

    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();

    host_object.is_running = AudioQueueIsRunning::Running;

    if is_supported_audio_format(&host_object.format) {
        let al_source = host_object.al_source.unwrap();
        unsafe { context.SourcePlay(al_source) };
        assert!(unsafe { context.GetError() } == 0);
    } else {
        log!(
            "AudioQueueStart: Unsupported format {:?}",
            host_object.format
        );
    }

    notify_aq_is_running(env, in_aq);

    0 // success
}

pub fn AudioQueuePause(env: &mut Environment, in_aq: AudioQueueRef) -> OSStatus {
    return_if_null!(in_aq);

    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();
    // FIXME: is this correct? is it notifiable?
    host_object.is_running = AudioQueueIsRunning::Stopped;
    if let Some(al_source) = host_object.al_source {
        unsafe { context.SourcePause(al_source) };
        assert!(unsafe { context.GetError() } == 0);
    }

    0 // success
}

fn finish_stopping_audio_queue(env: &mut Environment, in_aq: AudioQueueRef) {
    // OpenAL stop is not done here because it would be redundant in the case
    // of an asynchronous stop, where the audio queue stopping is triggered by
    // the OpenAL queue stopping.
    AudioQueueReset(env, in_aq);
    State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
        .unwrap()
        .is_running = AudioQueueIsRunning::Stopped;
    notify_aq_is_running(env, in_aq);
}

pub fn AudioQueueStop(env: &mut Environment, in_aq: AudioQueueRef, in_immediate: bool) -> OSStatus {
    return_if_null!(in_aq);

    if in_immediate {
        log_dbg!("Performing immediate AudioQueueStop for {:?}.", in_aq);

        let (state, context) =
            State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

        let host_object = state.audio_queues.get_mut(&in_aq).unwrap();
        if let Some(al_source) = host_object.al_source {
            unsafe { context.SourceStop(al_source) };
            assert!(unsafe { context.GetError() } == 0);
        };

        finish_stopping_audio_queue(env, in_aq);
    } else {
        let state = State::get(&mut env.framework_state);
        let host_object = state.audio_queues.get_mut(&in_aq).unwrap();
        if host_object.is_running != AudioQueueIsRunning::Stopped {
            log_dbg!("Starting asynchronous AudioQueueStop for {:?}.", in_aq);
            host_object.is_running = AudioQueueIsRunning::Stopping;
        } else {
            log_dbg!(
                "Ignoring asynchronous AudioQueueStop for {:?} (already stopped).",
                in_aq
            );
        }
    }

    0 // success
}

fn AudioQueueReset(env: &mut Environment, in_aq: AudioQueueRef) -> OSStatus {
    return_if_null!(in_aq);

    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    log_dbg!("Resetting queue {:?}.", in_aq);

    let host_object = state.audio_queues.get_mut(&in_aq).unwrap();

    if let Some(al_source) = host_object.al_source {
        unsafe {
            let mut al_source_state = 0;
            context.GetSourcei(al_source, al::AL_SOURCE_STATE, &mut al_source_state);
            assert!(context.GetError() == 0);
            if al_source_state != al::AL_STOPPED {
                // If the source is not already stopped, it must be stopped in
                // order to be able to clear its buffer queue. Note that the
                // audio queue may still be considered "running".
                context.SourceStop(al_source);
                assert!(context.GetError() == 0);
            }
        }

        unqueue_buffers(al_source, &context, |al_buffer| {
            host_object.al_unused_buffers.push(al_buffer);
            host_object.buffer_queue.pop_front().unwrap();
        });
    }

    host_object.buffer_queue.clear();
    host_object.next_sample = 0;
    host_object.played_samples = 0;
    host_object.buffer_frames.clear();
    host_object.packet_ranges.clear();
    if let Some(decoder) = &mut host_object.packet_decoder {
        decoder.reset();
    }

    0 // success
}

fn AudioQueueFlush(_env: &mut Environment, in_aq: AudioQueueRef) -> OSStatus {
    return_if_null!(in_aq);
    // TODO
    0 // success
}

fn AudioQueueFreeBuffer(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_buffer: AudioQueueBufferRef,
) -> OSStatus {
    return_if_null!(in_aq);

    let host_object = State::get(&mut env.framework_state)
        .audio_queues
        .get_mut(&in_aq)
        .unwrap();

    if host_object.buffer_queue.contains(&in_buffer) {
        return kAudioQueueErr_BufferInQueue;
    }

    if let Some(index) = host_object.buffers.iter().position(|x| x == &in_buffer) {
        host_object.buffers.remove(index);

        log_dbg!("Freeing buffer: {:?}", in_buffer);

        let buffer = env.mem.read(in_buffer);
        env.mem.free(buffer.audio_data);
        if !buffer.packet_descriptions.is_null() {
            env.mem.free(buffer.packet_descriptions.cast());
        }
        host_object.packet_ranges.remove(&in_buffer);
        env.mem.free(in_buffer.cast());

        0 // success
    } else {
        kAudioQueueErr_InvalidBuffer
    }
}

pub fn AudioQueueDispose(
    env: &mut Environment,
    in_aq: AudioQueueRef,
    in_immediate: bool,
) -> OSStatus {
    return_if_null!(in_aq);

    if !in_immediate {
        let Some(queue) = State::get(&mut env.framework_state)
            .audio_queues
            .get_mut(&in_aq)
        else {
            return -50;
        };
        // A stopped queue has no pending playback to wait for. A playing queue
        // remains on its run loop until the already-enqueued buffers drain.
        // The caller may release callback context immediately after this call.
        if queue.is_running != AudioQueueIsRunning::Stopped && !queue.buffer_queue.is_empty() {
            queue.is_disposing = true;
            queue.aq_is_running_proc = None;
            queue.aq_is_running_user_data = None;
            return 0;
        }
    }

    let (state, context) =
        State::get_with_context(&mut env.framework_state, &mut env.openal_manager);

    let mut host_object = state.audio_queues.remove(&in_aq).unwrap();
    log_dbg!("Disposing of audio queue {:?}", in_aq);

    env.mem.free(in_aq.cast());

    for buffer_ptr in host_object.buffers {
        let buffer = env.mem.read(buffer_ptr);
        env.mem.free(buffer.audio_data);
        if !buffer.packet_descriptions.is_null() {
            env.mem.free(buffer.packet_descriptions.cast());
        }
        env.mem.free(buffer_ptr.cast());
    }

    if let Some(al_source) = host_object.al_source {
        unsafe {
            context.SourceStop(al_source);
            assert!(context.GetError() == 0);
        }

        unqueue_buffers(al_source, &context, |al_buffer| {
            host_object.al_unused_buffers.push(al_buffer)
        });

        unsafe {
            context.DeleteSources(1, &al_source);
            context.DeleteBuffers(
                host_object.al_unused_buffers.len().try_into().unwrap(),
                host_object.al_unused_buffers.as_ptr(),
            );
            assert!(context.GetError() == 0);
        }
    }

    ns_run_loop::remove_audio_queue(env, host_object.run_loop, in_aq);

    0 // success
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(AudioQueueNewOutput(_, _, _, _, _, _, _)),
    export_c_func!(AudioQueueGetParameter(_, _, _)),
    export_c_func!(AudioQueueSetParameter(_, _, _)),
    export_c_func!(AudioQueueAllocateBufferWithPacketDescriptions(_, _, _, _)),
    export_c_func!(AudioQueueAllocateBuffer(_, _, _)),
    export_c_func!(AudioQueueEnqueueBuffer(_, _, _, _)),
    export_c_func!(AudioQueueEnqueueBufferWithParameters(
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _,
        _
    )),
    export_c_func!(AudioQueueAddPropertyListener(_, _, _, _)),
    export_c_func!(AudioQueueRemovePropertyListener(_, _, _, _)),
    export_c_func!(AudioQueueGetPropertySize(_, _, _)),
    export_c_func!(AudioQueueGetProperty(_, _, _, _)),
    export_c_func!(AudioQueueSetProperty(_, _, _, _)),
    export_c_func!(AudioQueuePrime(_, _, _)),
    export_c_func!(AudioQueueStart(_, _)),
    export_c_func!(AudioQueueGetCurrentTime(_, _, _, _)),
    export_c_func!(AudioQueuePause(_)),
    export_c_func!(AudioQueueStop(_, _)),
    export_c_func!(AudioQueueReset(_)),
    export_c_func!(AudioQueueFlush(_)),
    export_c_func!(AudioQueueFreeBuffer(_, _)),
    export_c_func!(AudioQueueDispose(_, _)),
];
