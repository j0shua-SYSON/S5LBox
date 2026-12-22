/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `AudioUnit.h` (Audio Unit Services)
//!
//! [Audio Unit Programming Guide](https://developer.apple.com/library/archive/documentation/MusicAudio/Conceptual/AudioUnitProgrammingGuide/TheAudioUnit/TheAudioUnit.html)

use super::audio_components::{
    AURenderCallback, AURenderCallbackStruct, AudioComponentInstance,
    AudioComponentInstanceHostObject as UnitState, State,
};
use crate::abi::CallFromHost;
use crate::audio::openal::{
    self as al,
    al_types::{ALuint, ALvoid},
};
use crate::dyld::FunctionExports;
use crate::environment::Environment;
use crate::export_c_func;
use crate::frameworks::carbon_core::{paramErr, OSStatus};
use crate::frameworks::core_audio_types::{AudioStreamBasicDescription, AudioTimeStamp};
use crate::frameworks::core_foundation::cf_run_loop::CFRunLoopGetMain;
use crate::frameworks::foundation::ns_run_loop;
use crate::mem::{guest_size_of, ConstPtr, ConstVoidPtr, Mem, MutPtr, MutVoidPtr, SafeRead};
use std::time::Instant;

mod pcm;
use pcm::Layout;

pub type AudioUnit = AudioComponentInstance;

#[repr(C, packed)]
pub struct AudioBufferList<const COUNT: usize> {
    pub number_buffers: u32,
    pub buffers: [AudioBuffer; COUNT],
}
unsafe impl SafeRead for AudioBufferList<1> {}
unsafe impl SafeRead for AudioBufferList<2> {}

#[derive(Clone, Copy)]
#[repr(C, packed)]
pub struct AudioBuffer {
    pub number_channels: u32,
    pub data_byte_size: u32,
    pub data: MutVoidPtr,
}
unsafe impl SafeRead for AudioBuffer {}

const GLOBAL: u32 = 0;
const INPUT: u32 = 1;
const OUTPUT: u32 = 2;

const SAMPLE_RATE: u32 = 2;
const STREAM_FORMAT: u32 = 8;
const ELEMENT_COUNT: u32 = 11;
const MAXIMUM_FRAMES: u32 = 14;
const LAST_RENDER_ERROR: u32 = 22;
const SET_RENDER_CALLBACK: u32 = 23;
const IS_RUNNING: u32 = 2001;
const ENABLE_IO: u32 = 2003;

const PRE_RENDER: u32 = 1 << 2;
const POST_RENDER: u32 = 1 << 3;
const OUTPUT_IS_SILENCE: u32 = 1 << 4;
const POST_RENDER_ERROR: u32 = 1 << 8;

const INVALID_PROPERTY: OSStatus = -10879;
const INVALID_PARAMETER: OSStatus = -10878;
const UNINITIALIZED: OSStatus = -10867;
const INVALID_ELEMENT: OSStatus = -10877;
const TOO_MANY_FRAMES: OSStatus = -10874;
const FORMAT_NOT_SUPPORTED: OSStatus = -10868;
const CANNOT_DO_IN_CURRENT_CONTEXT: OSStatus = -10863;

fn unit(env: &mut Environment, handle: AudioUnit) -> Option<&mut UnitState> {
    State::get(&mut env.framework_state)
        .audio_component_instances
        .get_mut(&handle)
}

fn AudioUnitInitialize(env: &mut Environment, handle: AudioUnit) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if !state.initialized {
        state.initialized = true;
        state.rendered_frames = 0;
        state.last_render_error = 0;
        let run_loop = CFRunLoopGetMain(env);
        ns_run_loop::add_audio_unit(env, run_loop, handle);
    }
    0
}

pub(super) fn AudioUnitUninitialize(env: &mut Environment, handle: AudioUnit) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if state.initialized {
        state.initialized = false;
        AudioOutputUnitStop(env, handle);
        let run_loop = CFRunLoopGetMain(env);
        let _ = ns_run_loop::remove_audio_unit(env, run_loop, handle);
    }
    0
}

fn stream(state: &UnitState, scope: u32) -> AudioStreamBasicDescription {
    match scope {
        INPUT => state.input_stream_format,
        OUTPUT => state.output_stream_format,
        _ => None,
    }
    .unwrap_or(state.global_stream_format)
}

fn render_format(state: &UnitState) -> AudioStreamBasicDescription {
    state
        .input_stream_format
        .or(state.output_stream_format)
        .unwrap_or(state.global_stream_format)
}

fn AudioUnitSetProperty(
    env: &mut Environment,
    handle: AudioUnit,
    property: u32,
    scope: u32,
    element: u32,
    data: ConstVoidPtr,
    size: u32,
) -> OSStatus {
    if element != 0 {
        return INVALID_ELEMENT;
    }
    if data.is_null() || scope > OUTPUT {
        return paramErr;
    }
    let Some(state) = State::get(&mut env.framework_state)
        .audio_component_instances
        .get_mut(&handle)
    else {
        return paramErr;
    };
    match property {
        SET_RENDER_CALLBACK => {
            if size != guest_size_of::<AURenderCallbackStruct>() || scope == OUTPUT {
                return paramErr;
            }
            let callback = env.mem.read(data.cast::<AURenderCallbackStruct>());
            state.render_callback =
                (callback.input_proc.addr_without_thumb_bit() != 0).then_some(callback);
        }
        STREAM_FORMAT | SAMPLE_RATE => {
            let format = if property == STREAM_FORMAT {
                if size != guest_size_of::<AudioStreamBasicDescription>() {
                    return paramErr;
                }
                env.mem.read(data.cast::<AudioStreamBasicDescription>())
            } else {
                if size != guest_size_of::<f64>() {
                    return paramErr;
                }
                AudioStreamBasicDescription {
                    sample_rate: env.mem.read(data.cast()),
                    ..stream(state, scope)
                }
            };
            if Layout::new(format).is_none() {
                return FORMAT_NOT_SUPPORTED;
            }
            if state.started && stream(state, scope) != format {
                return CANNOT_DO_IN_CURRENT_CONTEXT;
            }
            match scope {
                INPUT => state.input_stream_format = Some(format),
                OUTPUT => state.output_stream_format = Some(format),
                _ => state.global_stream_format = format,
            }
        }
        ENABLE_IO | MAXIMUM_FRAMES => {
            if size != guest_size_of::<u32>() {
                return paramErr;
            }
            let value = env.mem.read(data.cast::<u32>());
            if property == ENABLE_IO {
                if scope != OUTPUT || value > 1 {
                    return paramErr;
                }
                state.output_enabled = value != 0;
            } else {
                if !(1..=65536).contains(&value) {
                    return paramErr;
                }
                state.maximum_frames_per_slice = value;
            }
        }
        _ => return INVALID_PROPERTY,
    }
    0
}

fn write_property<T: SafeRead>(
    mem: &mut Mem,
    out: MutVoidPtr,
    len: MutPtr<u32>,
    value: T,
) -> OSStatus {
    let available = mem.read(len);
    let size = guest_size_of::<T>();
    mem.write(len, size);
    if available < size {
        return paramErr;
    }
    mem.write(out.cast(), value);
    0
}

fn AudioUnitGetProperty(
    env: &mut Environment,
    handle: AudioUnit,
    property: u32,
    scope: u32,
    element: u32,
    out: MutVoidPtr,
    len: MutPtr<u32>,
) -> OSStatus {
    if element != 0 {
        return INVALID_ELEMENT;
    }
    if out.is_null() || len.is_null() || scope > OUTPUT {
        return paramErr;
    }
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    let value = match property {
        STREAM_FORMAT | SAMPLE_RATE => {
            let format = stream(state, scope);
            return if property == SAMPLE_RATE {
                write_property(&mut env.mem, out, len, format.sample_rate)
            } else {
                write_property(&mut env.mem, out, len, format)
            };
        }
        ELEMENT_COUNT => 1,
        MAXIMUM_FRAMES => state.maximum_frames_per_slice,
        LAST_RENDER_ERROR => state.last_render_error as u32,
        IS_RUNNING => u32::from(state.started),
        ENABLE_IO => u32::from(state.output_enabled),
        _ => return INVALID_PROPERTY,
    };
    let status = write_property(&mut env.mem, out, len, value);
    if status == 0 && property == LAST_RENDER_ERROR {
        unit(env, handle).unwrap().last_render_error = 0;
    }
    status
}

// RemoteIO playback gain (kHALOutputParam_Volume).
fn AudioUnitSetParameter(
    env: &mut Environment,
    handle: AudioUnit,
    parameter: u32,
    scope: u32,
    element: u32,
    value: f32,
    offset: u32,
) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if parameter != 14 || element != 0 || scope > OUTPUT {
        return INVALID_PARAMETER;
    }
    if !value.is_finite() || offset != 0 {
        return paramErr;
    }
    state.volume = value.clamp(0.0, 1.0);
    0
}
fn AudioUnitGetParameter(
    env: &mut Environment,
    handle: AudioUnit,
    parameter: u32,
    scope: u32,
    element: u32,
    out: MutPtr<f32>,
) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if parameter != 14 || element != 0 || scope > OUTPUT {
        return INVALID_PARAMETER;
    }
    if out.is_null() {
        return paramErr;
    }
    let volume = state.volume;
    env.mem.write(out, volume);
    0
}

fn same_listener(a: AURenderCallbackStruct, b: AURenderCallbackStruct) -> bool {
    a.input_proc.addr_with_thumb_bit() == b.input_proc.addr_with_thumb_bit()
        && a.input_proc_ref_con.to_bits() == b.input_proc_ref_con.to_bits()
}

fn AudioUnitAddRenderNotify(
    env: &mut Environment,
    handle: AudioUnit,
    input_proc: AURenderCallback,
    input_proc_ref_con: ConstVoidPtr,
) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if input_proc.addr_without_thumb_bit() == 0 {
        return paramErr;
    }
    let listener = AURenderCallbackStruct {
        input_proc,
        input_proc_ref_con,
    };
    if !state
        .render_listeners
        .iter()
        .any(|&other| same_listener(other, listener))
    {
        state.render_listeners.push(listener);
    }
    0
}

fn AudioUnitRemoveRenderNotify(
    env: &mut Environment,
    handle: AudioUnit,
    input_proc: AURenderCallback,
    input_proc_ref_con: ConstVoidPtr,
) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    let listener = AURenderCallbackStruct {
        input_proc,
        input_proc_ref_con,
    };
    state
        .render_listeners
        .retain(|&other| !same_listener(other, listener));
    0
}

// Each channel plane follows the count in a variable-length AudioBufferList.
fn plane(mem: &Mem, data: MutVoidPtr, index: u32) -> AudioBuffer {
    mem.read((data.cast::<u32>() + 1).cast::<AudioBuffer>() + index)
}

#[derive(Clone, Copy)]
struct Slice {
    flags: MutPtr<u32>,
    stamp: ConstPtr<AudioTimeStamp>,
    frames: u32,
    data: MutVoidPtr,
}

impl Slice {
    fn invoke(self, env: &mut Environment, callback: AURenderCallbackStruct) -> OSStatus {
        let proc = callback.input_proc;
        proc.call_from_host(
            env,
            (
                callback.input_proc_ref_con,
                self.flags,
                self.stamp,
                0u32,
                self.frames,
                self.data,
            ),
        )
    }

    fn notify(
        self,
        env: &mut Environment,
        handle: AudioUnit,
        listeners: &[AURenderCallbackStruct],
        phase: u32,
    ) {
        // Callbacks may unregister themselves or another listener, or tear
        // down the unit. Never hold a state reference during guest execution.
        for &listener in listeners {
            let Some(state) = unit(env, handle) else {
                break;
            };
            if !state
                .render_listeners
                .iter()
                .any(|&other| same_listener(listener, other))
            {
                continue;
            }
            let flags = env.mem.read(self.flags);
            env.mem.write(self.flags, flags | phase);
            let _ = self.invoke(env, listener);
            let updated = env.mem.read(self.flags);
            env.mem.write(self.flags, updated & !phase);
        }
    }
}

fn render_slice(env: &mut Environment, handle: AudioUnit, slice: Slice) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if !state.initialized {
        return UNINITIALIZED;
    }
    if state.is_running_handler {
        return CANNOT_DO_IN_CURRENT_CONTEXT;
    }
    if slice.frames > state.maximum_frames_per_slice {
        return TOO_MANY_FRAMES;
    }
    let Some(layout) = Layout::new(render_format(state)) else {
        return FORMAT_NOT_SUPPORTED;
    };
    if slice.data.is_null()
        || slice.stamp.is_null()
        || env.mem.read(slice.data.cast::<u32>()) != layout.planes
    {
        return paramErr;
    }
    let bytes = slice.frames * layout.bytes_per_frame;
    for i in 0..layout.planes {
        let buf = plane(&env.mem, slice.data, i);
        if buf.data.is_null()
            || buf.data_byte_size < bytes
            || buf.number_channels != layout.channels_per_plane
            || !env.mem.is_range_mapped(buf.data.to_bits(), bytes as usize)
        {
            return paramErr;
        }
    }

    let state = unit(env, handle).unwrap();
    state.is_running_handler = true;
    let listeners = state.render_listeners.clone();
    slice.notify(env, handle, &listeners, PRE_RENDER);
    let status = match unit(env, handle) {
        Some(state) if state.initialized => {
            if let Some(callback) = state.render_callback {
                slice.invoke(env, callback)
            } else {
                for i in 0..layout.planes {
                    let buf = plane(&env.mem, slice.data, i);
                    env.mem
                        .bytes_at_mut(buf.data.cast(), bytes)
                        .fill(layout.silence_byte());
                }
                let flags = env.mem.read(slice.flags);
                env.mem.write(slice.flags, flags | OUTPUT_IS_SILENCE);
                0
            }
        }
        _ => UNINITIALIZED,
    };
    let phase = if status == 0 {
        POST_RENDER
    } else {
        POST_RENDER | POST_RENDER_ERROR
    };
    slice.notify(env, handle, &listeners, phase);
    if let Some(state) = unit(env, handle) {
        state.is_running_handler = false;
        if status != 0 {
            state.last_render_error = status;
        }
    } else {
        // Dispose from a callback removed the state but left the address
        // reserved for the duration of this render.
        env.mem.free(handle.cast());
    }
    status
}

fn AudioUnitRender(
    env: &mut Environment,
    handle: AudioUnit,
    flags: MutPtr<u32>,
    stamp: ConstPtr<AudioTimeStamp>,
    bus: u32,
    frames: u32,
    data: MutVoidPtr,
) -> OSStatus {
    if bus != 0 {
        return INVALID_ELEMENT;
    }
    let owned = flags.is_null();
    let flags = if owned {
        env.mem.alloc_and_write(0u32)
    } else {
        flags
    };
    let status = render_slice(
        env,
        handle,
        Slice {
            flags,
            stamp,
            frames,
            data,
        },
    );
    if owned {
        env.mem.free(flags.cast());
    }
    status
}

fn AudioOutputUnitStart(env: &mut Environment, handle: AudioUnit) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    if !state.initialized {
        return UNINITIALIZED;
    }
    if state.started {
        return 0;
    }
    let mut source: ALuint = 0;
    {
        let context = env
            .framework_state
            .audio_toolbox
            .make_al_context_current(env.openal_manager.as_mut());
        unsafe {
            context.GenSources(1, &mut source);
            if context.GetError() != 0 || source == 0 {
                return CANNOT_DO_IN_CURRENT_CONTEXT;
            }
        }
    }
    let state = unit(env, handle).unwrap();
    state.started = true;
    state.al_source = Some(source);
    state.last_render_time = None;
    0
}

fn AudioOutputUnitStop(env: &mut Environment, handle: AudioUnit) -> OSStatus {
    let Some(state) = unit(env, handle) else {
        return paramErr;
    };
    state.started = false;
    state.last_render_time = None;
    if let Some(source) = state.al_source.take() {
        let buffers = std::mem::take(&mut state.al_buffers);
        let context = env
            .framework_state
            .audio_toolbox
            .make_al_context_current(env.openal_manager.as_mut());
        unsafe {
            context.SourceStop(source);
            context.DeleteSources(1, &source);
            if !buffers.is_empty() {
                context.DeleteBuffers(buffers.len() as i32, buffers.as_ptr());
            }
            if context.GetError() != 0 {
                return CANNOT_DO_IN_CURRENT_CONTEXT;
            }
        }
    }
    0
}

fn queue_pcm(
    env: &mut Environment,
    handle: AudioUnit,
    source: ALuint,
    sample_rate: i32,
    channels: u32,
    pcm: &[i16],
) {
    let audio = &mut env.framework_state.audio_toolbox;
    let state = audio
        .audio_components
        .audio_component_instances
        .get_mut(&handle)
        .unwrap();
    let context = audio
        .al_context
        .make_al_context_current(env.openal_manager.as_mut());
    unsafe {
        let mut processed = 0;
        context.GetSourcei(source, al::AL_BUFFERS_PROCESSED, &mut processed);
        let mut buffer = 0;
        if processed > 0 {
            if processed as usize > state.al_buffers.len() {
                return;
            }
            let mut done = [0u32; 6];
            context.SourceUnqueueBuffers(source, processed, done.as_mut_ptr());
            if context.GetError() != 0 {
                return;
            }
            buffer = done[0];
            if processed > 1 {
                let extra = &done[1..processed as usize];
                context.DeleteBuffers(processed - 1, extra.as_ptr());
                state.al_buffers.retain(|id| !extra.contains(id));
            }
        } else if state.al_buffers.len() < 6 {
            context.GenBuffers(1, &mut buffer);
            if buffer != 0 {
                state.al_buffers.push(buffer);
            }
        } else {
            // A slow or suspended audio backend must not grow an unbounded queue.
            return;
        }
        if context.GetError() != 0 || buffer == 0 {
            return;
        }
        let format = if channels == 1 {
            al::AL_FORMAT_MONO16
        } else {
            al::AL_FORMAT_STEREO16
        };
        context.BufferData(
            buffer,
            format,
            pcm.as_ptr() as *const ALvoid,
            std::mem::size_of_val(pcm) as i32,
            sample_rate,
        );
        context.SourceQueueBuffers(source, 1, &buffer);
        let mut playback = 0;
        context.GetSourcei(source, al::AL_SOURCE_STATE, &mut playback);
        if playback != al::AL_PLAYING {
            context.SourcePlay(source);
        }
        if context.GetError() != 0 {
            state.last_render_error = CANNOT_DO_IN_CURRENT_CONTEXT;
        }
    }
}

// Nothing is queued when an output unit starts or restarts. Prime the
// first slice on the next run-loop turn, even when no time has elapsed.
// The callback may stop or dispose its own unit, so never call it from Start.
fn slice_frames(elapsed: Option<std::time::Duration>, rate: f64, limit: u32) -> u32 {
    let Some(elapsed) = elapsed else {
        return ((rate / 60.0).ceil() as u32).clamp(1, limit);
    };
    let frames = ((elapsed.as_secs_f64() * rate) as u32).min(limit);
    if frames < limit.min(64) {
        return 0;
    }
    frames
}

#[test]
fn first_slice_does_not_depend_on_wall_clock_progress() {
    use std::time::Duration;
    assert_eq!(slice_frames(None, 22050.0, 256), 256);
    assert_eq!(slice_frames(None, 44100.0, 1024), 735);
    assert_eq!(slice_frames(None, 44100.0, 32), 32);
    assert_eq!(slice_frames(Some(Duration::ZERO), 44100.0, 1024), 0);
    assert_eq!(
        slice_frames(Some(Duration::from_millis(1)), 22050.0, 256),
        0
    );
    assert_eq!(
        slice_frames(Some(Duration::from_millis(4)), 22050.0, 256),
        88
    );
    assert_eq!(
        slice_frames(Some(Duration::from_secs(2)), 22050.0, 256),
        256
    );
}

pub fn render_audio_unit(env: &mut Environment, handle: AudioUnit) {
    if env.bundle.bundle_identifier().starts_with("com.ea.simcity") {
        // Preserve the earlier workaround for crashes inside this game's callback.
        return;
    }
    let hardware_rate = env
        .framework_state
        .audio_toolbox
        .audio_session
        .current_hardware_sample_rate;
    let Some(state) = unit(env, handle) else {
        return;
    };
    if !state.started
        || !state.output_enabled
        || state.is_running_handler
        || (state.render_callback.is_none() && state.render_listeners.is_empty())
    {
        return;
    }
    let Some(source) = state.al_source else {
        return;
    };
    let format = render_format(state);
    let Some(layout) = Layout::new(format) else {
        return;
    };
    let rate = if matches!(layout.channels, 1)
        && layout.channels_per_plane == 2
        && state.input_stream_format.is_none()
    {
        // Legacy output-only units supply samples at the hardware rate.
        hardware_rate
    } else {
        format.sample_rate
    };
    let now = Instant::now();
    // Keep Ace Combat Xi within its 2048-frame limit and honor any smaller
    // slice size the application negotiated. Avoid spinning on tiny buffers.
    let limit = state.maximum_frames_per_slice.min(2048);
    let frames = slice_frames(
        state.last_render_time.map(|last| now.duration_since(last)),
        rate,
        limit,
    );
    if frames == 0 {
        return;
    }
    state.last_render_time = Some(now);
    let start = state.rendered_frames;
    state.rendered_frames += u64::from(frames);
    let stamp = env.mem.alloc_and_write(AudioTimeStamp {
        sample_time: start as f64,
        flags: 1,
        ..Default::default()
    });
    let flags = env.mem.alloc_and_write(0u32);
    let bytes = frames * layout.bytes_per_frame;
    let mut list = AudioBufferList::<2> {
        number_buffers: layout.planes,
        buffers: [AudioBuffer {
            number_channels: layout.channels_per_plane,
            data_byte_size: bytes,
            data: MutVoidPtr::null(),
        }; 2],
    };
    // A callback can replace a buffer pointer. Only free allocations we made.
    let mut owned = [MutVoidPtr::null(); 2];
    for i in 0..layout.planes as usize {
        owned[i] = env.mem.alloc(bytes);
        if layout.silence_byte() != 0 {
            env.mem
                .bytes_at_mut(owned[i].cast(), bytes)
                .fill(layout.silence_byte());
        }
        list.buffers[i].data = owned[i];
    }
    let data = env.mem.alloc_and_write(list).cast_void();
    let status = render_slice(
        env,
        handle,
        Slice {
            flags,
            stamp: stamp.cast_const(),
            frames,
            data,
        },
    );
    let playback = unit(env, handle)
        .filter(|state| {
            state.al_source == Some(source)
                && state.last_render_time == Some(now)
                && state.output_enabled
        })
        .map(|state| state.volume);
    if let Some(volume) = playback.filter(|_| status == 0) {
        let mut inputs: [&[u8]; 2] = [&[], &[]];
        if env.mem.read(flags) & OUTPUT_IS_SILENCE == 0
            && env.mem.read(data.cast::<u32>()) == layout.planes
        {
            for i in 0..layout.planes {
                let buf = plane(&env.mem, data, i);
                let len = buf.data_byte_size.min(bytes);
                if len != 0 && env.mem.is_range_mapped(buf.data.to_bits(), len as usize) {
                    inputs[i as usize] = env.mem.bytes_at(buf.data.cast(), len);
                }
            }
        }
        let pcm = layout.interleave(inputs, frames, volume);
        queue_pcm(env, handle, source, rate as i32, layout.channels, &pcm);
    }
    for ptr in owned.into_iter().take(layout.planes as usize) {
        env.mem.free(ptr);
    }
    env.mem.free(flags.cast());
    env.mem.free(stamp.cast());
    env.mem.free(data);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(AudioUnitInitialize(_)),
    export_c_func!(AudioUnitUninitialize(_)),
    export_c_func!(AudioUnitSetProperty(_, _, _, _, _, _)),
    export_c_func!(AudioUnitGetProperty(_, _, _, _, _, _)),
    export_c_func!(AudioUnitSetParameter(_, _, _, _, _, _)),
    export_c_func!(AudioUnitGetParameter(_, _, _, _, _)),
    export_c_func!(AudioUnitAddRenderNotify(_, _, _)),
    export_c_func!(AudioUnitRemoveRenderNotify(_, _, _)),
    export_c_func!(AudioUnitRender(_, _, _, _, _, _)),
    export_c_func!(AudioOutputUnitStart(_)),
    export_c_func!(AudioOutputUnitStop(_)),
];
