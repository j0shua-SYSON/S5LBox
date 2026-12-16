/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `AudioFile.h` (Audio File Services)

use crate::abi::{CallFromHost, GuestFunction};
use crate::audio; // Keep this module namespaced to avoid confusion
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::carbon_core::{eofErr, OSStatus};
use crate::frameworks::core_audio_types::{
    fourcc, AudioStreamBasicDescription, AudioStreamPacketDescription,
};
use crate::frameworks::core_foundation::cf_url::CFURLRef;
use crate::frameworks::foundation::ns_url::to_rust_path;
use crate::mem::{guest_size_of, GuestUSize, MutPtr, MutVoidPtr, SafeRead};
use crate::Environment;
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    pub audio_files: HashMap<AudioFileID, AudioFileHostObject>,
}
impl State {
    pub fn get(framework_state: &mut crate::frameworks::State) -> &mut Self {
        &mut framework_state.audio_toolbox.audio_file
    }
}

pub struct AudioFileHostObject {
    pub audio_file: audio::AudioFile,
}

#[repr(C, packed)]
pub struct OpaqueAudioFileID {
    _filler: u8,
}
unsafe impl SafeRead for OpaqueAudioFileID {}

pub type AudioFileID = MutPtr<OpaqueAudioFileID>;

#[repr(C, packed)]
struct AudioFilePacketTableInfo {
    number_valid_frames: i64,
    priming_frames: i32,
    remainder_frames: i32,
}
unsafe impl SafeRead for AudioFilePacketTableInfo {}

#[allow(dead_code)]
const kAudioFileFileNotFoundError: OSStatus = -43;
pub const kAudioFileBadPropertySizeError: OSStatus = fourcc(b"!siz") as _;
const kAudioFileUnsupportedPropertyError: OSStatus = fourcc(b"pty?") as _;
const kAudioFileUnsupportedFileTypeError: OSStatus = fourcc(b"typ?") as _;
const kAudioFileUnspecifiedError: OSStatus = fourcc(b"wht?") as _;

type AudioFilePermissions = i8;
pub const kAudioFileReadPermission: AudioFilePermissions = 1;

/// Usually a FourCC.
type AudioFileTypeID = u32;
const kAudioFileCAFType: AudioFileTypeID = fourcc(b"caff");
const kAUdioFileAIFFType: AudioFileTypeID = fourcc(b"AIFF");

/// Usually a FourCC.
type AudioFilePropertyID = u32;
pub const kAudioFilePropertyFileFormat: AudioFilePropertyID = fourcc(b"ffmt");
pub const kAudioFilePropertyDataFormat: AudioFilePropertyID = fourcc(b"dfmt");
const kAudioFilePropertyAudioDataByteCount: AudioFilePropertyID = fourcc(b"bcnt");
const kAudioFilePropertyAudioDataPacketCount: AudioFilePropertyID = fourcc(b"pcnt");
pub const kAudioFilePropertyPacketSizeUpperBound: AudioFilePropertyID = fourcc(b"pkub");
const kAudioFilePropertyMaximumPacketSize: AudioFilePropertyID = fourcc(b"psze");
const kAudioFilePropertyMagicCookieData: AudioFilePropertyID = fourcc(b"mgic");
const kAudioFilePropertyEstimatedDuration: AudioFilePropertyID = fourcc(b"edur");
const kAudioFilePropertyPacketTableInfo: AudioFilePropertyID = fourcc(b"pnfo");

pub fn AudioFileOpenURL(
    env: &mut Environment,
    in_file_ref: CFURLRef,
    in_permissions: AudioFilePermissions,
    in_file_type_hint: AudioFileTypeID,
    out_audio_file: MutPtr<AudioFileID>,
) -> OSStatus {
    return_if_null!(out_audio_file);
    env.mem.write(out_audio_file, AudioFileID::null());
    return_if_null!(in_file_ref);

    assert!(in_permissions == kAudioFileReadPermission); // writing TODO

    // The hint is optional and is supposed to only be used for certain file
    // formats that can't be uniquely identified, which we don't support so far.
    // Hints for well-known types are ignored as well.
    match in_file_type_hint {
        0 => {}
        kAudioFileCAFType => {
            log!("Ignoring 'caff' file type hint for AudioFileOpenURL()");
        }
        kAUdioFileAIFFType => {
            log!("Ignoring 'AIFF' file type hint for AudioFileOpenURL()");
        }
        _ => log_dbg!("Ignoring file type hint for AudioFileOpenURL()"),
    }

    let Some(path) = to_rust_path(env, in_file_ref) else {
        return kAudioFileFileNotFoundError;
    };
    let audio_file = match audio::AudioFile::open_for_reading(path, &env.fs) {
        Ok(audio_file) => audio_file,
        Err(error) => {
            log!(
                "Warning: AudioFileOpenURL() for path {:?} failed",
                in_file_ref
            );
            return match error {
                audio::AudioFileOpenError::FileDecodeError => kAudioFileUnsupportedFileTypeError,
                _ => kAudioFileUnspecifiedError,
            };
        }
    };

    let host_object = AudioFileHostObject { audio_file };

    let guest_audio_file = env.mem.alloc_and_write(OpaqueAudioFileID { _filler: 0 });
    State::get(&mut env.framework_state)
        .audio_files
        .insert(guest_audio_file, host_object);

    env.mem.write(out_audio_file, guest_audio_file);

    log_dbg!(
        "AudioFileOpenURL() opened path {:?}, new audio file handle: {:?}",
        in_file_ref,
        guest_audio_file
    );

    0 // success
}

pub fn AudioFileOpenWithCallbacks(
    env: &mut Environment,
    client_data: MutVoidPtr,
    // typedef OSStatus (*AudioFile_ReadProc)
    //      (void *inClientData,
    //       SInt64 inPosition,
    //       UInt32 requestCount,
    //       void *buffer,
    //       UInt32 *actualCount);
    read_callback: GuestFunction,
    // typedef OSStatus (*AudioFile_WriteProc)
    //      (void *inClientData,
    //       SInt64 inPosition,
    //       UInt32 requestCount,
    //       const void *buffer,
    //       UInt32 *actualCount);
    _write_callback: GuestFunction,
    // typedef SInt64 (*AudioFile_GetSizeProc)(void *inClientData);
    getsize_callback: GuestFunction,
    // typedef OSStatus (*AudioFile_SetSizeProc)
    //      (void *inClientData, SInt64 inSize);
    _setsize_callback: GuestFunction,
    in_file_type_hint: AudioFileTypeID,
    out_audio_file: MutPtr<AudioFileID>,
) -> OSStatus {
    return_if_null!(out_audio_file);
    env.mem.write(out_audio_file, AudioFileID::null());
    if read_callback.to_ptr().is_null() || getsize_callback.to_ptr().is_null() {
        return -50;
    }
    if !_write_callback.to_ptr().is_null() || !_setsize_callback.to_ptr().is_null() {
        log_dbg!("AudioFileOpenWithCallbacks() called with (unsupported) write({:?})/set_size({:?}) callbacks!",
            _write_callback,
            _setsize_callback);
    }
    // The hint is optional and is supposed to only be used for certain file
    // formats that can't be uniquely identified, which we don't support so far.
    if in_file_type_hint != 0 {
        log!("Ignoring file type hint for AudioFileOpenWithCallbacks()");
    }

    // TODO: We're just reading in the whole file at once and parsing it here,
    // this should change when streaming parsing is implemented.
    let size: i64 = getsize_callback.call_from_host(env, (client_data,));
    let Ok(size) = u32::try_from(size) else {
        return -50;
    };
    if size == 0 {
        return kAudioFileUnsupportedFileTypeError;
    }
    // Use bounded guest scratch space and accept short reads. Both scratch
    // allocations must be freed on read failures as well as successful opens.
    let capacity = size.min(64 * 1024);
    let data_ptr: MutPtr<u8> = env.mem.alloc(capacity).cast();
    let bytes_read_ptr = env.mem.alloc_and_write(0u32);
    let mut data_vec = Vec::new();
    let status = loop {
        let position = data_vec.len() as u32;
        if position == size {
            break 0;
        }
        let request = capacity.min(size - position);
        env.mem.write(bytes_read_ptr, 0);
        let status: OSStatus = read_callback.call_from_host(
            env,
            (
                client_data,
                i64::from(position),
                request,
                data_ptr,
                bytes_read_ptr,
            ),
        );
        let actual = env.mem.read(bytes_read_ptr);
        if actual > request {
            break -50;
        }
        if status != 0 && status != -39 {
            break status;
        }
        if actual == 0 {
            break -39;
        }
        data_vec.extend_from_slice(env.mem.bytes_at(data_ptr, actual));
        if status == -39 && data_vec.len() != size as usize {
            break -39;
        }
    };
    env.mem.free(data_ptr.cast());
    env.mem.free(bytes_read_ptr.cast());
    if status != 0 {
        return status;
    }

    let Ok(guest_audio_file) = guest_audio_file_read_from_vec(env, data_vec) else {
        log!("Warning: AudioFileOpenWithCallbacks() failed parse");
        return kAudioFileUnsupportedFileTypeError;
    };

    env.mem.write(out_audio_file, guest_audio_file);

    log_dbg!(
        "AudioFileOpenWithCallbacks() opened, new audio file handle: {:?}",
        guest_audio_file
    );

    0 // success
}

fn property_size(property_id: AudioFilePropertyID, file: &audio::AudioFile) -> GuestUSize {
    match property_id {
        kAudioFilePropertyFileFormat => guest_size_of::<u32>(),
        kAudioFilePropertyDataFormat => guest_size_of::<AudioStreamBasicDescription>(),
        kAudioFilePropertyAudioDataByteCount => guest_size_of::<u64>(),
        kAudioFilePropertyAudioDataPacketCount => guest_size_of::<u64>(),
        kAudioFilePropertyPacketSizeUpperBound | kAudioFilePropertyMaximumPacketSize => {
            guest_size_of::<u32>()
        }
        kAudioFilePropertyEstimatedDuration => guest_size_of::<f64>(),
        kAudioFilePropertyPacketTableInfo => guest_size_of::<AudioFilePacketTableInfo>(),
        kAudioFilePropertyMagicCookieData => {
            file.magic_cookie().map_or(0, |bytes| bytes.len() as u32)
        }
        _ => 0,
    }
}

fn AudioFileGetPropertyInfo(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    in_property_id: AudioFilePropertyID,
    out_data_size: MutPtr<u32>,
    is_writable: MutPtr<u32>,
) -> OSStatus {
    return_if_null!(in_audio_file);

    let Some(host) = State::get(&mut env.framework_state)
        .audio_files
        .get(&in_audio_file)
    else {
        return -50;
    };
    let size = property_size(in_property_id, &host.audio_file);
    if !out_data_size.is_null() {
        env.mem.write(out_data_size, size);
    }
    if !is_writable.is_null() {
        env.mem.write(is_writable, 0);
    }
    if size == 0 {
        kAudioFileUnsupportedPropertyError
    } else {
        0
    }
}

pub fn AudioFileGetProperty(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    in_property_id: AudioFilePropertyID,
    io_data_size: MutPtr<u32>,
    out_property_data: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_audio_file);

    return_if_null!(io_data_size);
    return_if_null!(out_property_data);
    let Some(host_object) = State::get(&mut env.framework_state)
        .audio_files
        .get(&in_audio_file)
    else {
        return -50;
    };
    let required_size = property_size(in_property_id, &host_object.audio_file);
    if required_size == 0 {
        return kAudioFileUnsupportedPropertyError;
    }
    if env.mem.read(io_data_size) < required_size {
        return kAudioFileBadPropertySizeError;
    }
    env.mem.write(io_data_size, required_size);
    match in_property_id {
        kAudioFilePropertyMagicCookieData => {
            let config = host_object.audio_file.magic_cookie().unwrap();
            env.mem
                .bytes_at_mut(out_property_data.cast(), required_size)
                .copy_from_slice(config);
        }
        kAudioFilePropertyFileFormat => {
            let bundle_id = env.bundle.bundle_identifier();
            if bundle_id.starts_with("com.ea.mirrorsedge.bv")
                || bundle_id.starts_with("com.ea.mirrorsedge.inc")
            {
                log!("Applying game-specific hack for Mirror's Edge: returning WAVE for kAudioFilePropertyFileFormat in AudioFileGetProperty()");
                env.mem.write(out_property_data.cast(), fourcc(b"WAVE"));
            } else {
                let Some(kind) = host_object.audio_file.container_type() else {
                    return kAudioFileUnsupportedPropertyError;
                };
                env.mem.write(out_property_data.cast(), fourcc(&kind));
            }
        }
        kAudioFilePropertyDataFormat => {
            let desc = AudioStreamBasicDescription::from_audio_description(
                host_object.audio_file.audio_description(),
            );
            env.mem.write(out_property_data.cast(), desc);
        }
        kAudioFilePropertyAudioDataByteCount => {
            let byte_count: u64 = host_object.audio_file.byte_count();
            env.mem.write(out_property_data.cast(), byte_count);
        }
        kAudioFilePropertyAudioDataPacketCount => {
            let packet_count: u64 = host_object.audio_file.packet_count();
            env.mem.write(out_property_data.cast(), packet_count);
        }
        kAudioFilePropertyPacketSizeUpperBound | kAudioFilePropertyMaximumPacketSize => {
            let packet_size_upper_bound: u32 = host_object.audio_file.packet_size_upper_bound();
            env.mem
                .write(out_property_data.cast(), packet_size_upper_bound);
        }
        kAudioFilePropertyEstimatedDuration => {
            let estimated_duration = host_object.audio_file.estimated_duration();
            env.mem.write(out_property_data.cast(), estimated_duration);
        }
        kAudioFilePropertyPacketTableInfo => {
            log!("TODO: AudioFileGetProperty({:?}, kAudioFilePropertyPacketTableInfo, {:?}, {:?}) -> kAudioFileUnsupportedPropertyError", in_audio_file, io_data_size, out_property_data);
            return kAudioFileUnsupportedPropertyError;
        }
        _ => unreachable!(),
    }

    0 // success
}

pub fn AudioFileReadBytes(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    _in_use_cache: bool,
    in_starting_byte: i64,
    io_num_bytes: MutPtr<u32>,
    out_buffer: MutVoidPtr,
) -> OSStatus {
    return_if_null!(in_audio_file);
    if in_starting_byte < 0 {
        env.mem.write(io_num_bytes, 0);
        return -50;
    }

    let host_object = State::get(&mut env.framework_state)
        .audio_files
        .get_mut(&in_audio_file)
        .unwrap();

    let bytes_to_read = env.mem.read(io_num_bytes);
    let buffer_slice = env.mem.bytes_at_mut(out_buffer.cast(), bytes_to_read);

    let Ok(bytes_read) = host_object
        .audio_file
        .read_bytes(in_starting_byte as u64, buffer_slice)
    else {
        env.mem.write(io_num_bytes, 0);
        return kAudioFileUnspecifiedError;
    };
    env.mem.write(io_num_bytes, bytes_read.try_into().unwrap());

    if bytes_read < bytes_to_read as usize {
        eofErr
    } else {
        0 // success
    }
}

fn AudioFileReadPacketData(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    in_use_cache: bool,
    out_num_bytes: MutPtr<u32>,
    out_packet_descriptions: MutVoidPtr,
    in_starting_packet: i64,
    io_num_packets: MutPtr<u32>,
    out_buffer: MutVoidPtr,
) -> OSStatus {
    let capacity = env.mem.read(out_num_bytes);
    read_packets(
        env,
        in_audio_file,
        in_use_cache,
        out_num_bytes,
        out_packet_descriptions,
        in_starting_packet,
        io_num_packets,
        out_buffer,
        Some(capacity),
    )
}

pub fn AudioFileReadPackets(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    in_use_cache: bool,
    out_num_bytes: MutPtr<u32>,
    out_packet_descriptions: MutVoidPtr,
    in_starting_packet: i64,
    io_num_packets: MutPtr<u32>,
    out_buffer: MutVoidPtr,
) -> OSStatus {
    read_packets(
        env,
        in_audio_file,
        in_use_cache,
        out_num_bytes,
        out_packet_descriptions,
        in_starting_packet,
        io_num_packets,
        out_buffer,
        None,
    )
}

fn read_packets(
    env: &mut Environment,
    in_audio_file: AudioFileID,
    _in_use_cache: bool,
    out_num_bytes: MutPtr<u32>,
    out_packet_descriptions: MutVoidPtr,
    in_starting_packet: i64,
    io_num_packets: MutPtr<u32>,
    out_buffer: MutVoidPtr,
    capacity: Option<u32>,
) -> OSStatus {
    return_if_null!(in_audio_file);
    let requested = env.mem.read(io_num_packets);
    env.mem.write(io_num_packets, 0);
    env.mem.write(out_num_bytes, 0);
    if in_starting_packet < 0 {
        return -50;
    }
    let Some(host) = State::get(&mut env.framework_state)
        .audio_files
        .get_mut(&in_audio_file)
    else {
        return -50;
    };
    let total = host.audio_file.packet_count();
    let Ok((bytes, packets)) = host.audio_file.read_packets(
        in_starting_packet as u64,
        requested,
        capacity.unwrap_or(u32::MAX),
    ) else {
        return kAudioFileUnspecifiedError;
    };
    if !bytes.is_empty() {
        env.mem
            .bytes_at_mut(out_buffer.cast(), bytes.len() as u32)
            .copy_from_slice(&bytes);
    }
    if !out_packet_descriptions.is_null() {
        let descriptions: MutPtr<AudioStreamPacketDescription> = out_packet_descriptions.cast();
        for (i, packet) in packets.iter().enumerate() {
            env.mem.write(
                descriptions + i as u32,
                AudioStreamPacketDescription {
                    start_offset: packet.start as i64,
                    variable_frames_in_packet: 0,
                    data_byte_size: packet.len() as u32,
                },
            );
        }
    }
    let count = packets.len() as u32;
    env.mem.write(io_num_packets, count);
    env.mem.write(out_num_bytes, bytes.len() as u32);
    if count < requested && in_starting_packet as u64 + count as u64 >= total {
        eofErr
    } else if count == 0 && requested != 0 {
        -50 // The supplied byte capacity cannot hold even one packet.
    } else {
        0
    }
}

pub fn AudioFileClose(env: &mut Environment, in_audio_file: AudioFileID) -> OSStatus {
    return_if_null!(in_audio_file);

    let Some(_host_object) = State::get(&mut env.framework_state)
        .audio_files
        .remove(&in_audio_file)
    else {
        log!(
            "Bad AudioFileClose for {:?} (likely double close), ignoring!",
            in_audio_file
        );
        return kAudioFileUnspecifiedError;
    };
    env.mem.free(in_audio_file.cast());
    log_dbg!(
        "AudioFileClose() destroyed audio file handle: {:?}",
        in_audio_file
    );
    0 // success
}

fn AudioFileStreamOpen(
    _env: &mut Environment,
    _in_client_data: MutVoidPtr,
    _in_property_listener_proc: MutVoidPtr,
    _in_packets_proc: MutVoidPtr,
    _in_file_type_hint: AudioFileTypeID,
    _out_audio_file_stream: MutVoidPtr,
) -> OSStatus {
    log!("TODO: AudioFileStreamOpen(), returning kAudioFileUnspecifiedError!");
    kAudioFileUnspecifiedError
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(AudioFileOpenURL(_, _, _, _)),
    export_c_func!(AudioFileGetPropertyInfo(_, _, _, _)),
    export_c_func!(AudioFileGetProperty(_, _, _, _)),
    export_c_func!(AudioFileReadBytes(_, _, _, _, _)),
    export_c_func!(AudioFileReadPackets(_, _, _, _, _, _, _)),
    export_c_func!(AudioFileReadPacketData(_, _, _, _, _, _, _)),
    export_c_func!(AudioFileOpenWithCallbacks(_, _, _, _, _, _, _)),
    export_c_func!(AudioFileClose(_)),
    export_c_func!(AudioFileStreamOpen(_, _, _, _, _)),
];

/// Helper function. Used by `AudioFileOpenWithCallbacks()` function and
/// `[AVAudioPlayer initWithData:error:]` method.
pub(crate) fn guest_audio_file_read_from_vec(
    env: &mut Environment,
    data_vec: Vec<u8>,
) -> Result<AudioFileID, audio::AudioFileOpenError> {
    let audio_file = audio::AudioFile::read_from_vec(data_vec)?;
    let guest_audio_file = env.mem.alloc_and_write(OpaqueAudioFileID { _filler: 0 });

    let host_object = AudioFileHostObject { audio_file };

    State::get(&mut env.framework_state)
        .audio_files
        .insert(guest_audio_file, host_object);

    Ok(guest_audio_file)
}
