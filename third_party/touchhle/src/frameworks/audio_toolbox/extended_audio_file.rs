/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `ExtendedAudioFile.h` (Extended Audio File Services)
//!
//! Currently implemented as a dummy wrapper around Audio File Services.

// TODO: Audio format conversion

use super::audio_file::{
    kAudioFileReadPermission, AudioFileClose, AudioFileID, AudioFileOpenURL, AudioFileReadBytes,
};
use super::audio_queue::is_supported_audio_format;
use super::audio_unit::AudioBufferList;
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::carbon_core::{eofErr, OSStatus};
use crate::frameworks::core_audio_types::{
    fourcc, kAudioFormatLinearPCM, AudioStreamBasicDescription,
};
use crate::frameworks::core_foundation::cf_url::CFURLRef;
use crate::frameworks::foundation::ns_url::to_rust_path;
use crate::mem::{guest_size_of, ConstPtr, ConstVoidPtr, MutPtr, MutVoidPtr, SafeRead};
use crate::Environment;
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    pub extended_audio_files: HashMap<ExtAudioFileRef, ExtAudioFileHostObject>,
}
impl State {
    pub fn get(framework_state: &mut crate::frameworks::State) -> &mut Self {
        &mut framework_state.audio_toolbox.extended_audio_file
    }
}

pub struct ExtAudioFileHostObject {
    guest_audio_file: AudioFileID,
    decoded_audio_file: Option<crate::audio::AudioFile>,
    client_data_format: Option<AudioStreamBasicDescription>,
    current_bytes_read: i64,
}

#[repr(C, packed)]
pub struct OpaqueExtAudioFile {
    _filler: u8,
}
unsafe impl SafeRead for OpaqueExtAudioFile {}

type ExtAudioFileRef = MutPtr<OpaqueExtAudioFile>;

/// Usually a FourCC.
type ExtAudioFilePropertyID = u32;
const kExtAudioFileProperty_FileDataFormat: ExtAudioFilePropertyID = fourcc(b"ffmt");
const kExtAudioFileProperty_ClientDataFormat: ExtAudioFilePropertyID = fourcc(b"cfmt");
const kExtAudioFileProperty_FileLengthFrames: ExtAudioFilePropertyID = fourcc(b"#frm");
const kExtAudioFileError_InvalidProperty: OSStatus = -66561;
const kExtAudioFileError_InvalidPropertySize: OSStatus = -66562;
const kExtAudioFileError_NonPCMClientFormat: OSStatus = -66563;
const kExtAudioFileError_InvalidDataFormat: OSStatus = -66566;
fn ExtAudioFileOpenURL(
    env: &mut Environment,
    in_url: CFURLRef,
    out_ext_audio_file: MutPtr<ExtAudioFileRef>,
) -> OSStatus {
    return_if_null!(in_url);

    return_if_null!(out_ext_audio_file);
    let Some(path) = to_rust_path(env, in_url) else {
        return -50;
    };
    log_dbg!(
        "ExtAudioFileOpenURL({:?} '{:?}', {:?})",
        in_url,
        path,
        out_ext_audio_file
    );

    let audio_file_ptr: MutPtr<AudioFileID> = env.mem.alloc(guest_size_of::<AudioFileID>()).cast();
    let res = AudioFileOpenURL(env, in_url, kAudioFileReadPermission, 0, audio_file_ptr);
    let guest_audio_file = env.mem.read(audio_file_ptr);
    env.mem.free(audio_file_ptr.cast());
    if res != 0 {
        log!(
            "ExtAudioFileOpenURL({:?} '{:?}', {:?}) failed, error: {:?}",
            in_url,
            path,
            out_ext_audio_file,
            res
        );
        return res;
    }

    let host_object = ExtAudioFileHostObject {
        guest_audio_file,
        decoded_audio_file: None,
        client_data_format: None,
        current_bytes_read: 0,
    };

    let guest_extended_audio_file = env.mem.alloc_and_write(OpaqueExtAudioFile { _filler: 0 });
    State::get(&mut env.framework_state)
        .extended_audio_files
        .insert(guest_extended_audio_file, host_object);

    env.mem.write(out_ext_audio_file, guest_extended_audio_file);

    0 // success
}

fn ExtAudioFileGetProperty(
    env: &mut Environment,
    in_ext_audio_file: ExtAudioFileRef,
    in_property_id: ExtAudioFilePropertyID,
    io_property_data_size: MutPtr<u32>,
    out_property_data: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_ext_audio_file);

    return_if_null!(io_property_data_size);
    return_if_null!(out_property_data);
    let toolbox = &env.framework_state.audio_toolbox;
    let Some(host) = toolbox
        .extended_audio_file
        .extended_audio_files
        .get(&in_ext_audio_file)
    else {
        return -50;
    };
    let source = &toolbox.audio_file.audio_files[&host.guest_audio_file].audio_file;
    let size = env.mem.read(io_property_data_size);
    let written = match in_property_id {
        kExtAudioFileProperty_FileLengthFrames => {
            if size < guest_size_of::<i64>() {
                return kExtAudioFileError_InvalidPropertySize;
            }
            // Count frames in the file's format. A compressed packet may
            // contain many frames, independently of its size in bytes.
            let frames_per_packet = u64::from(source.audio_description().frames_per_packet);
            let Some(frames) = source
                .packet_count()
                .checked_mul(frames_per_packet)
                .and_then(|value| i64::try_from(value).ok())
            else {
                return kExtAudioFileError_InvalidDataFormat;
            };
            env.mem.write(out_property_data.cast(), frames);
            guest_size_of::<i64>()
        }
        kExtAudioFileProperty_FileDataFormat | kExtAudioFileProperty_ClientDataFormat => {
            if size < guest_size_of::<AudioStreamBasicDescription>() {
                return kExtAudioFileError_InvalidPropertySize;
            }
            let file =
                AudioStreamBasicDescription::from_audio_description(source.audio_description());
            let value = if in_property_id == kExtAudioFileProperty_ClientDataFormat {
                host.client_data_format.unwrap_or(file)
            } else {
                file
            };
            env.mem.write(out_property_data.cast(), value);
            guest_size_of::<AudioStreamBasicDescription>()
        }
        _ => return kExtAudioFileError_InvalidProperty,
    };
    env.mem.write(io_property_data_size, written);
    0
}
fn ExtAudioFileSetProperty(
    env: &mut Environment,
    in_ext_audio_file: ExtAudioFileRef,
    in_property_id: ExtAudioFilePropertyID,
    in_property_data_size: u32,
    in_property_data: ConstVoidPtr,
) -> OSStatus {
    return_if_null!(in_ext_audio_file);

    return_if_null!(in_property_data);
    if in_property_id != kExtAudioFileProperty_ClientDataFormat {
        return kExtAudioFileError_InvalidProperty;
    }
    if in_property_data_size != guest_size_of::<AudioStreamBasicDescription>() {
        return kExtAudioFileError_InvalidPropertySize;
    }
    let audio_desc_ptr: ConstPtr<AudioStreamBasicDescription> = in_property_data.cast();
    let client_audio_desc = env.mem.read(audio_desc_ptr);
    if client_audio_desc.format_id != kAudioFormatLinearPCM {
        return kExtAudioFileError_NonPCMClientFormat;
    }
    if client_audio_desc.bytes_per_frame == 0 || !is_supported_audio_format(&client_audio_desc) {
        return kExtAudioFileError_InvalidDataFormat;
    }
    let host_object = env
        .framework_state
        .audio_toolbox
        .extended_audio_file
        .extended_audio_files
        .get_mut(&in_ext_audio_file)
        .unwrap();
    let guest_audio_file = host_object.guest_audio_file;
    let other_host_object = env
        .framework_state
        .audio_toolbox
        .audio_file
        .audio_files
        .get(&guest_audio_file)
        .unwrap();
    let Ok(decoded) = other_host_object.audio_file.decoded_mp3() else {
        return -50;
    };
    let audio_desc = AudioStreamBasicDescription::from_audio_description(
        decoded
            .as_ref()
            .unwrap_or(&other_host_object.audio_file)
            .audio_description(),
    );
    // Sample-rate, channel-layout and sample-width conversion remain unsupported.
    if audio_desc != client_audio_desc {
        return -50;
    }
    let host_object = State::get(&mut env.framework_state)
        .extended_audio_files
        .get_mut(&in_ext_audio_file)
        .unwrap();
    host_object.client_data_format = Some(client_audio_desc);
    host_object.decoded_audio_file = decoded;

    0 // success
}

fn ExtAudioFileRead(
    env: &mut Environment,
    in_ext_audio_file: ExtAudioFileRef,
    io_number_frames: MutPtr<u32>,
    io_data: MutPtr<AudioBufferList<1>>,
) -> OSStatus {
    return_if_null!(in_ext_audio_file);

    return_if_null!(io_number_frames);
    return_if_null!(io_data);
    let mut audio_buffer_list = env.mem.read(io_data);
    if audio_buffer_list.number_buffers != 1 {
        return kExtAudioFileError_InvalidDataFormat;
    }
    let toolbox = &mut env.framework_state.audio_toolbox;
    let Some(host_object) = toolbox
        .extended_audio_file
        .extended_audio_files
        .get_mut(&in_ext_audio_file)
    else {
        return -50;
    };
    let client = host_object.client_data_format.unwrap_or_else(|| {
        let source = &toolbox.audio_file.audio_files[&host_object.guest_audio_file].audio_file;
        AudioStreamBasicDescription::from_audio_description(source.audio_description())
    });
    let bytes_per_frame = client.bytes_per_frame;
    if client.format_id != kAudioFormatLinearPCM || bytes_per_frame == 0 {
        return kExtAudioFileError_InvalidDataFormat;
    }
    audio_buffer_list.buffers[0].number_channels = client.channels_per_frame;
    let number_frames = env.mem.read(io_number_frames);
    let number_of_bytes = number_frames
        .saturating_mul(bytes_per_frame)
        .min(audio_buffer_list.buffers[0].data_byte_size);
    let number_of_bytes = number_of_bytes / bytes_per_frame * bytes_per_frame;
    let number_of_bytes_ptr = env.mem.alloc_and_write(number_of_bytes);
    let guest_audio_file = host_object.guest_audio_file;
    let current_bytes_read = host_object.current_bytes_read;
    let res = if let Some(file) = &mut host_object.decoded_audio_file {
        let buffer = env
            .mem
            .bytes_at_mut(audio_buffer_list.buffers[0].data.cast(), number_of_bytes);
        match file.read_bytes(host_object.current_bytes_read as u64, buffer) {
            Ok(count) => {
                env.mem.write(number_of_bytes_ptr, count as u32);
                0
            }
            Err(()) => -50,
        }
    } else {
        AudioFileReadBytes(
            env,
            guest_audio_file,
            false,
            current_bytes_read,
            number_of_bytes_ptr,
            audio_buffer_list.buffers[0].data,
        )
    };
    let number_of_bytes_read = env.mem.read(number_of_bytes_ptr);
    env.mem.free(number_of_bytes_ptr.cast());
    if res != 0 && res != eofErr {
        log!(
            "ExtAudioFileRead({:?}, {:?}, {:?}) failed, error: {:?}",
            in_ext_audio_file,
            io_number_frames,
            io_data,
            res
        );
        return res;
    }
    env.mem.write(
        io_number_frames,
        number_of_bytes_read.checked_div(bytes_per_frame).unwrap(),
    );
    audio_buffer_list.buffers[0].data_byte_size = number_of_bytes_read;

    let host_object = env
        .framework_state
        .audio_toolbox
        .extended_audio_file
        .extended_audio_files
        .get_mut(&in_ext_audio_file)
        .unwrap();
    host_object.current_bytes_read += number_of_bytes_read as i64;

    env.mem.write(io_data, audio_buffer_list);

    0 // success
}

fn ExtAudioFileDispose(env: &mut Environment, in_ext_audio_file: ExtAudioFileRef) -> OSStatus {
    return_if_null!(in_ext_audio_file);

    let host_object = env
        .framework_state
        .audio_toolbox
        .extended_audio_file
        .extended_audio_files
        .get(&in_ext_audio_file)
        .unwrap();

    let res = AudioFileClose(env, host_object.guest_audio_file);
    assert_eq!(res, 0); // success

    let _host_object = env
        .framework_state
        .audio_toolbox
        .extended_audio_file
        .extended_audio_files
        .remove(&in_ext_audio_file)
        .unwrap();
    env.mem.free(in_ext_audio_file.cast());

    0 // success
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(ExtAudioFileOpenURL(_, _)),
    export_c_func!(ExtAudioFileGetProperty(_, _, _, _)),
    export_c_func!(ExtAudioFileSetProperty(_, _, _, _)),
    export_c_func!(ExtAudioFileRead(_, _, _)),
    export_c_func!(ExtAudioFileDispose(_)),
];
