/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! GL_OES_point_size_array. State lives in the EAGL context so that a
//! guest address is never retained by the graphics driver between draws.

use super::*;

#[derive(Default)]
pub(super) struct PointSizes {
    pub(super) enabled: bool,
    pub(super) binding: GLuint,
    pub(super) source: Option<ClientArray>,
}

impl PointSizes {
    pub(super) fn parameter(&self, name: GLenum) -> GLint {
        match name {
            gles11::POINT_SIZE_ARRAY_OES => self.enabled as _,
            gles11::POINT_SIZE_ARRAY_TYPE_OES => {
                self.source.map_or(gles11::FLOAT, |a| a.type_) as _
            }
            gles11::POINT_SIZE_ARRAY_STRIDE_OES => self.source.map_or(0, |a| a.stride),
            gles11::POINT_SIZE_ARRAY_BUFFER_BINDING_OES => self.binding as _,
            _ => unreachable!(),
        }
    }
}

pub(super) fn parameter(name: GLenum) -> bool {
    matches!(
        name,
        gles11::POINT_SIZE_ARRAY_OES
            | gles11::POINT_SIZE_ARRAY_TYPE_OES
            | gles11::POINT_SIZE_ARRAY_STRIDE_OES
            | gles11::POINT_SIZE_ARRAY_BUFFER_BINDING_OES
    )
}

pub(super) fn set(env: &mut Environment, type_: GLenum, stride: GLsizei, pointer: ConstVoidPtr) {
    with_client_arrays(env, |gles, _, arrays| unsafe {
        if !matches!(type_, gles11::FLOAT | gles11::FIXED) {
            arrays.set_error(gles11::INVALID_ENUM);
        } else if stride < 0 {
            arrays.set_error(gles11::INVALID_VALUE);
        } else {
            let mut binding = 0;
            gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut binding);
            arrays.points.binding = binding as _;
            arrays.points.source = Some(ClientArray {
                size: 1,
                type_,
                stride,
                pointer,
            });
        }
    });
}

// On desktop GL there is no fixed-function array for this attribute. Only
// point primitives need this fallback. Element indices are unsigned 8 or
// 16 bit values. Never interpret a VBO byte offset as a process address.
unsafe fn read<const N: usize>(
    gles: &mut dyn GLES,
    mem: &Mem,
    target: GLenum,
    buffer: GLuint,
    offset: u32,
) -> Option<[u8; N]> {
    offset.checked_add(N as u32)?;
    let mut bytes = [0; N];
    if buffer != 0 {
        if !gles.read_buffer_range(target, offset, &mut bytes) {
            return None;
        }
    } else {
        if offset == 0 {
            return None;
        }
        bytes.copy_from_slice(mem.bytes_at(ConstPtr::from_bits(offset), N as u32));
    }
    Some(bytes)
}

unsafe fn emulate(
    gles: &mut dyn GLES,
    mem: &Mem,
    source: ClientArray,
    buffer: GLuint,
    first: GLint,
    count: GLsizei,
    elements: Option<(GLenum, ConstVoidPtr)>,
) -> Option<()> {
    let mut ib = 0;
    if elements.is_some() {
        gles.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut ib);
    }
    let stride = if source.stride == 0 {
        4
    } else {
        source.stride as u32
    };
    let mut last = 0.0;
    for i in 0..count as u32 {
        let index = match elements {
            Some((gles11::UNSIGNED_BYTE, ptr)) => {
                let offset = ptr.to_bits().checked_add(i)?;
                read::<1>(gles, mem, ELEMENT_ARRAY_BUFFER, ib as _, offset)?[0] as u32
            }
            Some((_, ptr)) => {
                let offset = ptr.to_bits().checked_add(i.checked_mul(2)?)?;
                u16::from_le_bytes(read(gles, mem, ELEMENT_ARRAY_BUFFER, ib as _, offset)?) as u32
            }
            None => first.checked_add(i as i32)? as u32,
        };
        let offset = source
            .pointer
            .to_bits()
            .checked_add(index.checked_mul(stride)?)?;
        let bytes = read(gles, mem, ARRAY_BUFFER, buffer, offset)?;
        let size = match source.type_ {
            gles11::FIXED => i32::from_le_bytes(bytes) as f32 / 65536.0,
            _ => f32::from_le_bytes(bytes),
        };
        if !size.is_finite() || size <= 0.0 {
            continue;
        }
        if last != size {
            gles.PointSize(size);
            last = size;
        }
        gles.DrawArrays(gles11::POINTS, index as GLint, 1);
    }
    Some(())
}

pub(super) unsafe fn draw(
    gles: &mut dyn GLES,
    mem: &Mem,
    arrays: &mut ClientArrays,
    first: GLint,
    count: GLsizei,
    elements: Option<(GLenum, ConstVoidPtr)>,
) {
    let buffer = arrays.points.binding;
    let Some(source) = arrays
        .points
        .source
        .filter(|s| buffer != 0 || !s.pointer.is_null())
    else {
        arrays.set_error(gles11::INVALID_OPERATION);
        return;
    };
    let mut old = 0;
    gles.GetIntegerv(gles11::ARRAY_BUFFER_BINDING, &mut old);
    if old as GLuint != buffer {
        gles.BindBuffer(ARRAY_BUFFER, buffer);
    }
    if gles.supports_point_size_array() {
        let ptr = if buffer == 0 {
            mem.ptr_at(source.pointer.cast::<u8>(), 0).cast()
        } else {
            source.pointer.to_bits() as usize as *const GLvoid
        };
        gles.PointSizePointerOES(source.type_, source.stride, ptr);
        gles.EnableClientState(gles11::POINT_SIZE_ARRAY_OES);
        if let Some((type_, indices)) = elements {
            let ptr = translate_pointer_or_offset_to_host(
                gles,
                mem,
                indices,
                ELEMENT_ARRAY_BUFFER_BINDING,
            );
            gles.DrawElements(gles11::POINTS, count, type_, ptr);
        } else {
            gles.DrawArrays(gles11::POINTS, first, count);
        }
        gles.DisableClientState(gles11::POINT_SIZE_ARRAY_OES);
        gles.PointSizePointerOES(gles11::FLOAT, 0, std::ptr::null());
    } else {
        let mut old_size = 1.0;
        gles.GetFloatv(gles11::POINT_SIZE, &mut old_size);
        if emulate(gles, mem, source, buffer, first, count, elements).is_none() {
            arrays.set_error(gles11::INVALID_OPERATION);
        }
        gles.PointSize(old_size);
    }
    if old as GLuint != buffer {
        gles.BindBuffer(ARRAY_BUFFER, old as _);
    }
}
