/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Convert the guest's linear PCM render buffers to interleaved signed
//! samples. Each noninterleaved channel has its own mDataByteSize.
use crate::frameworks::core_audio_types::{
    kAudioFormatFlagIsBigEndian, kAudioFormatFlagIsFloat, kAudioFormatFlagIsNonInterleaved,
    kAudioFormatFlagIsSignedInteger, kAudioFormatLinearPCM, AudioStreamBasicDescription,
};

#[derive(Clone, Copy)]
enum Sample {
    Byte(bool),
    Int16,
    Int32(f32),
    Float,
    LegacyMono,
}

pub(super) struct Layout {
    pub planes: u32,
    pub channels_per_plane: u32,
    pub bytes_per_frame: u32,
    pub channels: u32,
    sample: Sample,
}

impl Layout {
    pub fn new(format: AudioStreamBasicDescription) -> Option<Self> {
        let channels = format.channels_per_frame;
        let flags = format.format_flags;
        let rate = format.sample_rate;
        let bits = format.bits_per_channel;
        if format.format_id != kAudioFormatLinearPCM
            || !matches!(channels, 1 | 2)
            || !(1.0..=384000.0).contains(&rate)
            || flags & kAudioFormatFlagIsBigEndian != 0
        {
            return None;
        }
        let separate = flags & kAudioFormatFlagIsNonInterleaved != 0;
        let bytes = bits / 8;
        let signed = flags & kAudioFormatFlagIsSignedInteger != 0;
        let float = flags & kAudioFormatFlagIsFloat != 0;
        // Some old output units (notably Resident Evil 4) specify two
        // channels but send identical buffers of padded, big-endian mono.
        if !separate && !float && channels == 2 && bits == 16 && format.bytes_per_frame == 2 {
            return Some(Self {
                planes: 2,
                channels_per_plane: 2,
                bytes_per_frame: 4,
                channels: 1,
                sample: Sample::LegacyMono,
            });
        }
        let channels_per_plane = if separate { 1 } else { channels };
        if format.bytes_per_frame != channels_per_plane * bytes {
            return None;
        }
        let sample = match (bits, float) {
            (8, false) => Sample::Byte(signed),
            (16, false) => Sample::Int16,
            (32, false) if signed => {
                let fraction = (flags >> 7) & 0x3f;
                if fraction > 31 {
                    return None;
                }
                let bits = if fraction == 0 { 31 } else { fraction };
                Sample::Int32(32768.0 / (1u32 << bits) as f32)
            }
            (32, true) => Sample::Float,
            _ => return None,
        };
        Some(Self {
            planes: if separate { channels } else { 1 },
            channels_per_plane,
            bytes_per_frame: format.bytes_per_frame,
            channels,
            sample,
        })
    }

    pub fn silence_byte(&self) -> u8 {
        if matches!(self.sample, Sample::Byte(false)) {
            128
        } else {
            0
        }
    }

    pub fn interleave(&self, data: [&[u8]; 2], frames: u32, volume: f32) -> Vec<i16> {
        let mut pcm = Vec::with_capacity(frames as usize * self.channels as usize);
        let stride = self.bytes_per_frame as usize;
        let size = stride / self.channels_per_plane as usize;
        for frame in 0..frames as usize {
            for channel in 0..self.channels as usize {
                let (plane, offset) = if self.planes == 1 {
                    (0, channel * size)
                } else {
                    (channel, 0)
                };
                let start = frame * stride
                    + offset
                    + if matches!(self.sample, Sample::LegacyMono) {
                        2
                    } else {
                        0
                    };
                let Some(raw) = data[plane].get(start..start + size) else {
                    pcm.push(0);
                    continue;
                };
                let value = match self.sample {
                    Sample::Byte(true) => (raw[0] as i8 as f32) * 256.0,
                    Sample::Byte(false) => (raw[0] as f32 - 128.0) * 256.0,
                    Sample::Int16 => i16::from_le_bytes([raw[0], raw[1]]) as f32,
                    Sample::Int32(scale) => {
                        i32::from_le_bytes(raw.try_into().unwrap()) as f32 * scale
                    }
                    Sample::Float => f32::from_le_bytes(raw.try_into().unwrap()) * 32768.0,
                    Sample::LegacyMono => i16::from_be_bytes([raw[0], raw[1]]) as f32,
                };
                pcm.push((value * volume) as i16);
            }
        }
        pcm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo(flags: u32, bits: u32, stride: u32) -> AudioStreamBasicDescription {
        AudioStreamBasicDescription {
            sample_rate: 44100.0,
            format_id: kAudioFormatLinearPCM,
            format_flags: flags,
            bytes_per_packet: stride,
            frames_per_packet: 1,
            bytes_per_frame: stride,
            channels_per_frame: 2,
            bits_per_channel: bits,
            _reserved: 0,
        }
    }
    #[test]
    fn float_planes_clip_and_pad_independently() {
        let layout = Layout::new(stereo(
            kAudioFormatFlagIsFloat | kAudioFormatFlagIsNonInterleaved,
            32,
            4,
        ))
        .unwrap();
        let left: Vec<_> = [0.5f32, -1.2, f32::NAN]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let right: Vec<_> = [1.5f32, -0.25]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        assert_eq!((layout.planes, layout.channels_per_plane), (2, 1));
        assert_eq!(
            layout.interleave([&left, &right], 3, 1.0),
            [16384, 32767, -32768, -8192, 0, 0]
        );
    }
    #[test]
    fn packed_pcm_and_canonical_fixed_point() {
        let layout = Layout::new(stereo(kAudioFormatFlagIsSignedInteger, 16, 4)).unwrap();
        assert_eq!(
            layout.interleave([&[0, 0x40, 0, 0x80], &[]], 1, 0.5),
            [8192, -16384]
        );
        let fixed =
            Layout::new(stereo(kAudioFormatFlagIsSignedInteger | (24 << 7), 32, 8)).unwrap();
        let input: Vec<_> = [1i32 << 23, -(1 << 24)]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();
        assert_eq!(fixed.interleave([&input, &[]], 1, 1.0), [16384, -32768]);
        let legacy = Layout::new(stereo(kAudioFormatFlagIsSignedInteger, 16, 2)).unwrap();
        assert_eq!(
            legacy.interleave([&[0, 0, 0x40, 0, 0, 0], &[]], 2, 1.0),
            [16384, 0]
        );
    }
    #[test]
    fn invalid_formats_are_rejected_before_allocating_buffers() {
        assert!(Layout::new(stereo(kAudioFormatFlagIsFloat, 16, 4)).is_none());
        assert!(Layout::new(stereo(kAudioFormatFlagIsSignedInteger, 32, 0)).is_none());
        assert!(Layout::new(stereo(kAudioFormatFlagIsSignedInteger, u32::MAX, 8)).is_none());
        let mut format = stereo(0, 8, 2);
        format.sample_rate = f64::NAN;
        assert!(Layout::new(format).is_none());
    }
}
