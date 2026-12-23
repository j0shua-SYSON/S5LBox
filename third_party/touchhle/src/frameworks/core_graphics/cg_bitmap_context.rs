/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGBitmapContext.h`

use super::cg_affine_transform::{CGAffineTransform, CGAffineTransformIdentity};
use super::cg_color_space::{
    kCGColorSpaceGenericGray, kCGColorSpaceGenericRGB, CGColorSpaceHostObject, CGColorSpaceRef,
};
use super::cg_context::{
    kCGBlendModeCopy, kCGBlendModeDarken, kCGBlendModeLighten, kCGBlendModeMultiply,
    kCGBlendModeNormal, kCGBlendModeScreen, CGBlendMode, CGContextHostObject, CGContextRef,
    CGContextSubclass,
};
use super::cg_image::{
    self, kCGBitmapAlphaInfoMask, kCGBitmapByteOrderMask, kCGImageAlphaFirst, kCGImageAlphaLast,
    kCGImageAlphaNone, kCGImageAlphaNoneSkipFirst, kCGImageAlphaNoneSkipLast, kCGImageAlphaOnly,
    kCGImageAlphaPremultipliedFirst, kCGImageAlphaPremultipliedLast, kCGImageByteOrder32Big,
    kCGImageByteOrder32Little, kCGImageByteOrderDefault, CGBitmapInfo, CGImageAlphaInfo,
    CGImageRef,
};
use super::{CGFloat, CGPoint, CGRect};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::CFTypeRef;
use crate::image::{gamma_decode, gamma_encode, Image};
use crate::mem::{GuestUSize, Mem, MutVoidPtr, Ptr};
use crate::objc::ObjC;
use crate::Environment;
use std::sync::Arc;

const DEFAULT_FILL_COLOR: super::cg_path::Color = (0.0, 0.0, 0.0, 1.0);

#[derive(Copy, Clone)]
pub(super) struct CGBitmapContextData {
    pub(super) data: MutVoidPtr,
    pub(super) data_is_owned: bool,
    width: GuestUSize,
    height: GuestUSize,
    bits_per_component: GuestUSize,
    bytes_per_row: GuestUSize,
    color_space: &'static str,
    alpha_info: CGImageAlphaInfo,
    little_endian: bool,
}

pub(super) struct TransparencyLayer {
    pub(super) bitmap: CGBitmapContextData,
    opacity: CGFloat,
    blend_mode: CGBlendMode,
}

fn target(state: &CGContextHostObject) -> CGBitmapContextData {
    let CGContextSubclass::CGBitmapContext(root) = state.subclass;
    state
        .layers
        .iter()
        .rev()
        .flatten()
        .next()
        .map_or(root, |layer| layer.bitmap)
}

fn CGContextBeginTransparencyLayer(env: &mut Environment, c: CGContextRef, _options: CFTypeRef) {
    if c.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(c);
    let parent = target(state);
    // Keep the destination visible to CGBitmapContextGetData. Only drawing
    // should be redirected. Balance the end call even if allocation fails.
    let bytes = parent
        .width
        .checked_mul(parent.height)
        .and_then(|n| n.checked_mul(4));
    let Some((data, len)) = bytes
        .filter(|&n| n <= 64 * 1024 * 1024)
        .and_then(|n| env.mem.try_alloc_in_heap(None, n).map(|p| (p, n)))
    else {
        state.layers.push(None);
        return;
    };
    env.mem.bytes_at_mut(data.cast(), len).fill(0);
    let bitmap = CGBitmapContextData {
        data,
        data_is_owned: true,
        width: parent.width,
        height: parent.height,
        bits_per_component: 8,
        bytes_per_row: parent.width * 4,
        color_space: kCGColorSpaceGenericRGB,
        alpha_info: kCGImageAlphaPremultipliedLast,
        little_endian: false,
    };
    state.layers.push(Some(TransparencyLayer {
        bitmap,
        opacity: state.paint.alpha,
        blend_mode: state.blend_mode,
    }));
    state.paint.alpha = 1.;
    state.blend_mode = kCGBlendModeNormal;
}

fn CGContextEndTransparencyLayer(env: &mut Environment, c: CGContextRef) {
    if c.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(c);
    let Some(Some(layer)) = state.layers.pop() else {
        return;
    };
    let src = layer.bitmap;
    state.paint.alpha = layer.opacity;
    state.blend_mode = layer.blend_mode;
    let dst = target(state);
    // Copy a scanline at a time, keeping the temporary cost independent
    // of the number of rows. Both images already use device coordinates.
    let mut row = vec![0u8; src.bytes_per_row as usize];
    for y in 0..src.height {
        let ptr = src.data.cast::<u8>() + y * src.bytes_per_row;
        row.copy_from_slice(env.mem.bytes_at(ptr, src.bytes_per_row));
        let pixels = get_pixels(&dst, &mut env.mem);
        for (x, s) in row.chunks_exact(4).enumerate() {
            if s[3] == 0 && layer.blend_mode != kCGBlendModeCopy {
                continue;
            }
            let alpha = s[3] as f32 / 255.;
            let scale = if matches!(dst.alpha_info, kCGImageAlphaFirst | kCGImageAlphaLast) {
                if alpha == 0. {
                    0.
                } else {
                    1. / alpha
                }
            } else {
                layer.opacity
            };
            let rgb = |v: u8| gamma_decode((v as f32 / 255. * scale).min(1.));
            let color = (rgb(s[0]), rgb(s[1]), rgb(s[2]), alpha * layer.opacity);
            put_pixel(
                &dst,
                pixels,
                (x as i32, (src.height - 1 - y) as i32),
                color,
                true,
                layer.blend_mode,
            );
        }
    }
    env.mem.free(src.data);
}

pub fn CGBitmapContextCreate(
    env: &mut Environment,
    data: MutVoidPtr,
    width: GuestUSize,
    height: GuestUSize,
    bits_per_component: GuestUSize,
    bytes_per_row: GuestUSize,
    color_space: CGColorSpaceRef,
    bitmap_info: u32,
) -> CGContextRef {
    // UIKit can ask for a bitmap before a view has a nonempty layout.
    if width == 0 || height == 0 || bits_per_component != 8 {
        return Ptr::null();
    }

    let color_space = if color_space.is_null() {
        if bitmap_info != kCGImageAlphaOnly {
            return Ptr::null();
        }
        kCGColorSpaceGenericGray
    } else {
        env.objc.borrow::<CGColorSpaceHostObject>(color_space).name
    };

    let Ok(component_count) = (match color_space {
        kCGColorSpaceGenericRGB => components_for_rgb(bitmap_info),
        kCGColorSpaceGenericGray => components_for_gray(bitmap_info),
        _ => Err(()),
    }) else {
        return Ptr::null();
    };
    let Some(minimum_stride) = width.checked_mul(component_count) else {
        return Ptr::null();
    };
    let bytes_per_row = if data.is_null() && bytes_per_row == 0 {
        minimum_stride
    } else {
        bytes_per_row
    };
    let Some(total_size) = bytes_per_row.checked_mul(height) else {
        return Ptr::null();
    };
    if bytes_per_row < minimum_stride {
        return Ptr::null();
    }
    let data_is_owned = data.is_null();
    let data = if data_is_owned {
        let Some(buffer) = env.mem.try_alloc_in_heap(None, total_size) else {
            return Ptr::null();
        };
        buffer
    } else {
        data
    };

    let host_object = CGContextHostObject {
        subclass: CGContextSubclass::CGBitmapContext(CGBitmapContextData {
            data,
            data_is_owned,
            width,
            height,
            bits_per_component,
            bytes_per_row,
            color_space,
            alpha_info: bitmap_info & kCGBitmapAlphaInfoMask,
            little_endian: bitmap_info & kCGBitmapByteOrderMask == kCGImageByteOrder32Little,
        }),
        rgb_fill_color: DEFAULT_FILL_COLOR,
        fill_pattern: None,
        font: Ptr::null(),
        font_size: 14.0,
        transform: CGAffineTransformIdentity,
        blend_mode: kCGBlendModeNormal,
        allows_antialiasing: true,
        should_antialias: true,
        text_transform: CGAffineTransformIdentity,
        text_style: Default::default(),
        state_stack: Vec::new(),
        paint: Default::default(),
        path: Default::default(),
        layers: Vec::new(),
    };
    let isa = env
        .objc
        .get_known_class("_touchHLE_CGContext", &mut env.mem);
    env.objc
        .alloc_object(isa, Box::new(host_object), &mut env.mem)
}

fn CGBitmapContextGetData(env: &mut Environment, context: CGContextRef) -> MutVoidPtr {
    if context.is_null() {
        return Ptr::null();
    }
    let host_obj = env.objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    bitmap_data.data
}

pub fn CGBitmapContextGetWidth(env: &mut Environment, context: CGContextRef) -> GuestUSize {
    if context.is_null() {
        return 0;
    }
    let host_obj = env.objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    bitmap_data.width
}

pub fn CGBitmapContextGetHeight(env: &mut Environment, context: CGContextRef) -> GuestUSize {
    if context.is_null() {
        return 0;
    }
    let host_obj = env.objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    bitmap_data.height
}

fn CGBitmapContextGetBytesPerRow(env: &mut Environment, context: CGContextRef) -> GuestUSize {
    if context.is_null() {
        return 0;
    }
    let host_obj = env.objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    bitmap_data.bytes_per_row
}

/// Convert provider data and bitmap contexts through the same path. Our
/// renderer stores tightly packed, top-down premultiplied RGBA pixels.
pub(super) fn image_from_bitmap(
    width: u32,
    height: u32,
    stride: u32,
    color_space: &'static str,
    bitmap_info: CGBitmapInfo,
    pixels: &[u8],
) -> Option<Image> {
    let layout = CGBitmapContextData {
        width,
        height,
        data: Ptr::null(),
        data_is_owned: false,
        bits_per_component: 8,
        bytes_per_row: stride,
        color_space,
        alpha_info: bitmap_info & kCGBitmapAlphaInfoMask,
        little_endian: bitmap_info & kCGBitmapByteOrderMask == kCGImageByteOrder32Little,
    };
    let bpp = match color_space {
        kCGColorSpaceGenericRGB => components_for_rgb(bitmap_info),
        kCGColorSpaceGenericGray => components_for_gray(bitmap_info),
        _ => return None,
    }
    .ok()?;
    let row_bytes = width.checked_mul(bpp)?;
    let required = (height.checked_sub(1)?)
        .checked_mul(stride)?
        .checked_add(row_bytes)?;
    if width == 0 || stride < row_bytes || required as usize > pixels.len() {
        return None;
    }
    let nbytes = width.checked_mul(height)?.checked_mul(4)? as usize;
    let (ri, gi, bi, ai) = pixel_offsets(&layout);
    let mut rgba = Vec::new();
    rgba.try_reserve_exact(nbytes).ok()?;
    let straight = matches!(layout.alpha_info, kCGImageAlphaFirst | kCGImageAlphaLast);
    let copy_row = (ri, gi, bi, ai) == (0, 1, 2, Some(3)) && bpp == 4 && !straight;
    for row in pixels[..required as usize].chunks(stride as usize) {
        let row = &row[..row_bytes as usize];
        if copy_row {
            rgba.extend_from_slice(row);
            continue;
        }
        for px in row.chunks_exact(bpp as usize) {
            let a = ai.map_or(255, |i| px[i]);
            if layout.alpha_info == kCGImageAlphaOnly {
                rgba.extend_from_slice(&[0, 0, 0, a]);
                continue;
            }
            let component = |i: usize| {
                if straight {
                    ((px[i] as u16 * a as u16 + 127) / 255) as u8
                } else {
                    px[i]
                }
            };
            rgba.extend_from_slice(&[component(ri), component(gi), component(bi), a]);
        }
    }
    Some(Image::from_pixel_vec_with_alpha(
        rgba,
        (width, height),
        ai.is_some(),
    ))
}

#[test]
fn bitmap_snapshots_normalize_padding_channel_order_and_alpha() {
    let rgba = |fmt, bytes: &[u8]| {
        image_from_bitmap(1, 1, 4, kCGColorSpaceGenericRGB, fmt, bytes).unwrap()
    };
    let bgra = kCGImageByteOrder32Little | kCGImageAlphaPremultipliedFirst;
    assert_eq!(rgba(bgra, &[30, 20, 10, 40]).pixels(), [10, 20, 30, 40]);
    assert_eq!(
        rgba(kCGImageAlphaPremultipliedFirst, &[40, 10, 20, 30]).pixels(),
        [10, 20, 30, 40]
    );
    assert_eq!(
        rgba(kCGImageAlphaFirst, &[128, 255, 128, 0]).pixels(),
        [128, 64, 0, 128]
    );
    let skip = rgba(kCGImageAlphaNoneSkipFirst, &[0, 10, 20, 30]);
    assert_eq!(skip.pixels(), [10, 20, 30, 255]);
    assert!(!skip.has_alpha());
    let skip_last = rgba(kCGImageAlphaNoneSkipLast, &[10, 20, 30, 0]);
    assert_eq!(skip_last.pixels(), [10, 20, 30, 255]);
    assert!(!skip_last.has_alpha());
    let padded = image_from_bitmap(1, 2, 4, kCGColorSpaceGenericGray, 0, &[8, 7, 6, 5, 4]).unwrap();
    assert_eq!(padded.pixels(), [8, 8, 8, 255, 4, 4, 4, 255]);
    assert!(image_from_bitmap(2, 1, 4, kCGColorSpaceGenericRGB, bgra, &[0; 8]).is_none());
    assert!(image_from_bitmap(1, 2, 4, kCGColorSpaceGenericRGB, bgra, &[0; 7]).is_none());
}

pub fn CGBitmapContextCreateImage(env: &mut Environment, context: CGContextRef) -> CGImageRef {
    if context.is_null() {
        return Ptr::null();
    }
    let host_obj = env.objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(data) = host_obj.subclass;
    let format = if data.little_endian {
        data.alpha_info | kCGImageByteOrder32Little
    } else {
        data.alpha_info
    };
    let pixels = env
        .mem
        .bytes_at(data.data.cast(), data.bytes_per_row * data.height);
    let Some(image) = image_from_bitmap(
        data.width,
        data.height,
        data.bytes_per_row,
        data.color_space,
        format,
        pixels,
    ) else {
        return Ptr::null();
    };
    cg_image::from_image(env, image)
}

pub(super) fn components_for_rgb(bitmap_info: CGBitmapInfo) -> Result<GuestUSize, ()> {
    let byte_order = bitmap_info & kCGBitmapByteOrderMask;
    if !matches!(
        byte_order,
        kCGImageByteOrderDefault | kCGImageByteOrder32Big | kCGImageByteOrder32Little
    ) {
        return Err(());
    }

    let alpha_info = bitmap_info & kCGBitmapAlphaInfoMask;
    if (alpha_info | byte_order) != bitmap_info {
        return Err(()); // TODO: handle other cases (float)
    }
    match alpha_info & kCGBitmapAlphaInfoMask {
        kCGImageAlphaNone if byte_order != kCGImageByteOrder32Little => Ok(3), // RGB
        kCGImageAlphaPremultipliedLast
        | kCGImageAlphaPremultipliedFirst
        | kCGImageAlphaLast
        | kCGImageAlphaFirst
        | kCGImageAlphaNoneSkipLast
        | kCGImageAlphaNoneSkipFirst => Ok(4), // RGBA/ARGB/RGBX/XRGB
        kCGImageAlphaOnly if byte_order != kCGImageByteOrder32Little => Ok(1), // A
        _ => Err(()),                                                          // unknown values
    }
}

pub(super) fn components_for_gray(bitmap_info: CGBitmapInfo) -> Result<GuestUSize, ()> {
    let byte_order = bitmap_info & kCGBitmapByteOrderMask;
    if byte_order != kCGImageByteOrderDefault && byte_order != kCGImageByteOrder32Big {
        return Err(()); // TODO: handle other byte orders
    }

    let alpha_info = bitmap_info & kCGBitmapAlphaInfoMask;
    if (alpha_info | byte_order) != bitmap_info {
        return Err(()); // TODO: handle other cases (float)
    }
    match alpha_info & kCGBitmapAlphaInfoMask {
        kCGImageAlphaNone => Ok(1), // gray
        kCGImageAlphaPremultipliedLast
        | kCGImageAlphaPremultipliedFirst
        | kCGImageAlphaLast
        | kCGImageAlphaFirst
        | kCGImageAlphaNoneSkipLast
        | kCGImageAlphaNoneSkipFirst => Ok(2), // gray + alpha
        kCGImageAlphaOnly => Ok(1), // A
        _ => Err(()),               // unknown values
    }
}

fn bytes_per_pixel(data: &CGBitmapContextData) -> GuestUSize {
    let &CGBitmapContextData {
        bits_per_component,
        color_space,
        alpha_info,
        ..
    } = data;
    assert!(bits_per_component == 8);
    match color_space {
        kCGColorSpaceGenericRGB => components_for_rgb(alpha_info).unwrap(),
        kCGColorSpaceGenericGray => components_for_gray(alpha_info).unwrap(),
        _ => unimplemented!("support other color spaces"),
    }
}

fn get_pixels<'a>(data: &CGBitmapContextData, mem: &'a mut Mem) -> &'a mut [u8] {
    let pixel_data_size = data.height.checked_mul(data.bytes_per_row).unwrap();
    mem.bytes_at_mut(data.data.cast(), pixel_data_size)
}

/// Blends two RGBA non gamma-encoded values, with straight alpha,
/// using a blend mode.
fn blend_straight(
    bg: (f32, f32, f32, f32),
    fg: (f32, f32, f32, f32),
    blend_mode: CGBlendMode,
) -> (f32, f32, f32, f32) {
    if blend_mode != kCGBlendModeNormal {
        let premultiply = |(r, g, b, a): (f32, f32, f32, f32)| (r * a, g * a, b * a, a);
        let (r, g, b, a) = blend_premultiplied(premultiply(bg), premultiply(fg), blend_mode);
        return if a > 0. {
            (r / a, g / a, b / a, a)
        } else {
            (0., 0., 0., 0.)
        };
    }
    if fg.3 == 0.0 {
        // If fg.3 == 0.0 we attempt to blend fully transparent color.
        bg
    } else {
        let neg_fg_a = 1.0 - fg.3;
        let new_a = fg.3 + bg.3 * neg_fg_a; // Can't be 0 if fg.3 != 0
        (
            (fg.0 * fg.3 + bg.0 * bg.3 * neg_fg_a) / new_a,
            (fg.1 * fg.3 + bg.1 * bg.3 * neg_fg_a) / new_a,
            (fg.2 * fg.3 + bg.2 * bg.3 * neg_fg_a) / new_a,
            new_a,
        )
    }
}

/// Blends two RGBA non gamma-encoded values, with premultiplied alpha,
/// using a blend mode.
/// See [Blending](https://www.w3.org/TR/compositing-1/#blending) for details.
fn blend_premultiplied(
    bg: (f32, f32, f32, f32),
    fg: (f32, f32, f32, f32),
    blend_mode: CGBlendMode,
) -> (f32, f32, f32, f32) {
    if blend_mode == kCGBlendModeCopy {
        return fg;
    }
    // Blend
    let blend_res = match blend_mode {
        kCGBlendModeNormal => (bg.3 * fg.0, bg.3 * fg.1, bg.3 * fg.2),
        kCGBlendModeMultiply => (bg.0 * fg.0, bg.1 * fg.1, bg.2 * fg.2),
        kCGBlendModeScreen => (
            fg.3 * bg.0 + bg.3 * fg.0 - bg.0 * fg.0,
            fg.3 * bg.1 + bg.3 * fg.1 - bg.1 * fg.1,
            fg.3 * bg.2 + bg.3 * fg.2 - bg.2 * fg.2,
        ),
        kCGBlendModeDarken => (
            (fg.3 * bg.0).min(bg.3 * fg.0),
            (fg.3 * bg.1).min(bg.3 * fg.1),
            (fg.3 * bg.2).min(bg.3 * fg.2),
        ),
        kCGBlendModeLighten => (
            (fg.3 * bg.0).max(bg.3 * fg.0),
            (fg.3 * bg.1).max(bg.3 * fg.1),
            (fg.3 * bg.2).max(bg.3 * fg.2),
        ),
        _ => unimplemented!("blend mode {}", blend_mode),
    };
    // Compose
    let neg_bg_a = 1.0 - bg.3;
    let neg_fg_a = 1.0 - fg.3;
    (
        fg.0 * neg_bg_a + blend_res.0 + bg.0 * neg_fg_a,
        fg.1 * neg_bg_a + blend_res.1 + bg.1 * neg_fg_a,
        fg.2 * neg_bg_a + blend_res.2 + bg.2 * neg_fg_a,
        fg.3 + bg.3 * neg_fg_a,
    )
}

/// per component offsets (r, g, b, a)
fn pixel_offsets(data: &CGBitmapContextData) -> (usize, usize, usize, Option<usize>) {
    let (r, g, b, a) = match data.color_space {
        kCGColorSpaceGenericRGB => {
            match data.alpha_info {
                kCGImageAlphaNone => (0, 1, 2, None),
                kCGImageAlphaPremultipliedLast | kCGImageAlphaLast => (0, 1, 2, Some(3)),
                kCGImageAlphaPremultipliedFirst | kCGImageAlphaFirst => (1, 2, 3, Some(0)),
                kCGImageAlphaNoneSkipLast => (0, 1, 2, None),
                kCGImageAlphaNoneSkipFirst => (1, 2, 3, None),
                kCGImageAlphaOnly => (0, 0, 0, Some(0)),
                _ => unreachable!(), // checked by bytes_per_pixel
            }
        }
        kCGColorSpaceGenericGray => {
            match data.alpha_info {
                kCGImageAlphaNone => (0, 0, 0, None),
                kCGImageAlphaPremultipliedLast | kCGImageAlphaLast => (0, 0, 0, Some(1)),
                kCGImageAlphaPremultipliedFirst | kCGImageAlphaFirst => (1, 1, 1, Some(0)),
                kCGImageAlphaNoneSkipLast => (0, 0, 0, None),
                kCGImageAlphaNoneSkipFirst => (1, 1, 1, None),
                kCGImageAlphaOnly => (0, 0, 0, Some(0)),
                _ => unreachable!(), // checked by bytes_per_pixel
            }
        }
        _ => unreachable!(),
    };
    if data.little_endian {
        (3 - r, 3 - g, 3 - b, a.map(|i| 3 - i))
    } else {
        (r, g, b, a)
    }
}

/// Get gamma-decoded RGBA value.
fn get_pixel(
    data: &CGBitmapContextData,
    pixels: &mut [u8],
    first_component_idx: usize,
) -> (f32, f32, f32, f32) {
    let pixel_offset = pixel_offsets(data);
    let pixel = (
        pixels[first_component_idx + pixel_offset.0] as f32 / 255.0,
        pixels[first_component_idx + pixel_offset.1] as f32 / 255.0,
        pixels[first_component_idx + pixel_offset.2] as f32 / 255.0,
        if let Some(alpha_offest) = pixel_offset.3 {
            pixels[first_component_idx + alpha_offest] as f32 / 255.0
        } else {
            1.0
        },
    );

    (
        gamma_decode(pixel.0),
        gamma_decode(pixel.1),
        gamma_decode(pixel.2),
        pixel.3,
    )
}

fn put_pixel(
    data: &CGBitmapContextData,
    pixels: &mut [u8],
    coords: (i32, i32),
    pixel: (CGFloat, CGFloat, CGFloat, CGFloat),
    blend: bool,
    blend_mode: CGBlendMode,
) {
    let (x, y) = coords;
    if x < 0 || y < 0 {
        return;
    }
    let (x, y) = (x as GuestUSize, y as GuestUSize);
    if x >= data.width || y >= data.height {
        return;
    }

    // CG's co-ordinate system puts the origin in the bottom-left corner, but it
    // *seems* like the rows are nonetheless in top-to-bottom order?
    let y = data.height - 1 - y;

    let pixel_size = bytes_per_pixel(data);
    let first_component_idx = (y * data.bytes_per_row + x * pixel_size) as usize;

    let bg_pixel = get_pixel(data, pixels, first_component_idx);

    // Blending like this must be done in linear RGB, so this must come before
    // gamma encoding.
    let (r, g, b, a) = if blend {
        match data.alpha_info {
            kCGImageAlphaLast | kCGImageAlphaFirst => blend_straight(bg_pixel, pixel, blend_mode),
            kCGImageAlphaPremultipliedLast | kCGImageAlphaPremultipliedFirst => {
                blend_premultiplied(bg_pixel, pixel, blend_mode)
            }
            kCGImageAlphaOnly => (
                pixel.0,
                pixel.1,
                pixel.2,
                pixel.3 + bg_pixel.3 * (1.0 - pixel.3),
            ),
            _ => blend_premultiplied(bg_pixel, pixel, blend_mode),
        }
    } else {
        pixel
    };

    // Alpha is always linear.
    let (r, g, b) = (gamma_encode(r), gamma_encode(g), gamma_encode(b));
    let pixel_offset = pixel_offsets(data);
    match data.alpha_info {
        kCGImageAlphaOnly => {
            pixels[first_component_idx] = (a * 255.0) as u8;
        }
        _ => {
            if data.color_space == kCGColorSpaceGenericGray {
                let gray = 0.299 * r + 0.587 * g + 0.114 * b;
                pixels[first_component_idx + pixel_offset.0] = (gray * 255.0).round() as u8;
            } else {
                pixels[first_component_idx + pixel_offset.0] = (r * 255.0) as u8;
                pixels[first_component_idx + pixel_offset.1] = (g * 255.0) as u8;
                pixels[first_component_idx + pixel_offset.2] = (b * 255.0) as u8;
            }
            if let Some(alpha_offset) = pixel_offset.3 {
                pixels[first_component_idx + alpha_offset] = (a * 255.0) as u8;
            }
        }
    }
}

/// Abstract interface for use by host code that wants to draw in a bitmap
/// context.
pub struct CGBitmapContextDrawer<'a> {
    pub(crate) antialias: bool,
    alpha: CGFloat,
    clip: Option<Arc<tiny_skia::Mask>>,
    bitmap_info: CGBitmapContextData,
    rgb_fill_color: (CGFloat, CGFloat, CGFloat, CGFloat),
    blend_mode: CGBlendMode,
    transform: CGAffineTransform,
    pixels: &'a mut [u8],
}
impl CGBitmapContextDrawer<'_> {
    pub fn new<'a>(
        objc: &ObjC,
        mem: &'a mut Mem,
        context: CGContextRef,
    ) -> CGBitmapContextDrawer<'a> {
        let context = objc.borrow::<CGContextHostObject>(context);
        let bitmap_info = target(context);
        let &CGContextHostObject {
            allows_antialiasing,
            should_antialias,
            rgb_fill_color,
            transform,
            blend_mode,
            ..
        } = context;

        let pixels = get_pixels(&bitmap_info, mem);

        CGBitmapContextDrawer {
            bitmap_info,
            antialias: allows_antialiasing && should_antialias,
            clip: context.paint.clip.clone(),
            alpha: context.paint.alpha,
            rgb_fill_color,
            blend_mode,
            transform,
            pixels,
        }
    }

    pub fn width(&self) -> GuestUSize {
        self.bitmap_info.width
    }
    pub fn height(&self) -> GuestUSize {
        self.bitmap_info.height
    }
    /// Get the current fill color. The returned color is linear RGB, not sRGB.
    /// It has premultiplied alpha if the context does.
    pub fn rgb_fill_color(&self) -> (CGFloat, CGFloat, CGFloat, CGFloat) {
        self.color(self.rgb_fill_color)
    }

    pub(super) fn color(
        &self,
        rgba: super::cg_path::Color,
    ) -> (CGFloat, CGFloat, CGFloat, CGFloat) {
        let multiply_by = match self.bitmap_info.alpha_info {
            kCGImageAlphaPremultipliedLast | kCGImageAlphaPremultipliedFirst => rgba.3,
            _ => 1.0,
        };
        // Multiplying before decoding matches the Simulator's output.
        (
            gamma_decode(rgba.0 * multiply_by),
            gamma_decode(rgba.1 * multiply_by),
            gamma_decode(rgba.2 * multiply_by),
            rgba.3, // alpha is always linear
        )
    }
    /// Set the pixel at `coords` to `color`. `color` must be linear RGB, not
    /// sRGB! Note that `coords` are absolute: you must do transformation
    /// yourself.
    pub fn put_pixel(
        &mut self,
        coords: (i32, i32),
        color: (CGFloat, CGFloat, CGFloat, CGFloat),
        blend: bool,
    ) {
        self.composite(coords, color, blend, 1.);
    }
    pub(super) fn cover(
        &mut self,
        coords: (i32, i32),
        color: super::cg_path::Color,
        coverage: f32,
    ) {
        self.composite(coords, color, true, coverage);
    }
    fn composite(
        &mut self,
        coords: (i32, i32),
        mut color: super::cg_path::Color,
        blend: bool,
        mut coverage: f32,
    ) {
        if let Some(clip) = &self.clip {
            let (x, y) = (coords.0 as u32, coords.1 as u32);
            if x >= clip.width() || y >= clip.height() {
                return;
            }
            coverage *= clip.data()[(y * clip.width() + x) as usize] as f32 / 255.;
            if coverage == 0. {
                return;
            }
        }
        if blend {
            let alpha = coverage * self.alpha;
            if alpha != 1. {
                if !matches!(
                    self.bitmap_info.alpha_info,
                    kCGImageAlphaFirst | kCGImageAlphaLast
                ) {
                    // Premultiplied components are stored in the bitmap's
                    // encoded color space, as in rgb_fill_color above.
                    let fade = |v| gamma_decode(gamma_encode(v) * alpha);
                    color.0 = fade(color.0);
                    color.1 = fade(color.1);
                    color.2 = fade(color.2);
                }
                color.3 *= alpha;
            }
        }
        put_pixel(
            &self.bitmap_info,
            self.pixels,
            coords,
            color,
            blend,
            self.blend_mode,
        )
    }

    /// Takes a [CGRect] and applies the current transform to it, and iterates
    /// over the transformed, clipped, absolute integer pixel co-ordinates in
    /// raster order for the target bitmap while providing floating-point
    /// co-ordinates from (0,0) to (1,1) as a reference for sampling e.g. a
    /// texture.
    pub fn iter_transformed_pixels(
        &self,
        untransformed_rect: CGRect,
    ) -> impl Iterator<Item = ((i32, i32), (f32, f32))> {
        let bounding_rect = self.transform.apply_to_rect(untransformed_rect);

        let x_start = bounding_rect.origin.x.round().max(0.0) as GuestUSize;
        let y_start = bounding_rect.origin.y.round().max(0.0) as GuestUSize;
        let x_end = (bounding_rect.origin.x + bounding_rect.size.width)
            .round()
            .min(self.width() as f32) as GuestUSize;
        let y_end = (bounding_rect.origin.y + bounding_rect.size.height)
            .round()
            .min(self.height() as f32) as GuestUSize;

        let inverse_transform = self.transform.invert();

        // TODO: Doing a matrix multiply per-pixel is not optimally efficient.
        // A scanline rasterizer would be better, though we should probably use
        // an existing library for this.
        (y_start..y_end).flat_map(move |y| {
            (x_start..x_end).flat_map(move |x| {
                let untransformed = inverse_transform.apply_to_point(CGPoint {
                    x: x as f32 + 0.5,
                    y: y as f32 + 0.5,
                });
                let x_within =
                    (untransformed.x - untransformed_rect.origin.x) / untransformed_rect.size.width;
                let y_within = (untransformed.y - untransformed_rect.origin.y)
                    / untransformed_rect.size.height;
                if !(0.0..1.0).contains(&x_within) || !(0.0..1.0).contains(&y_within) {
                    None
                } else {
                    Some(((x as i32, y as i32), (x_within, y_within)))
                }
            })
        })
    }
}

#[cfg(test)]
#[test]
fn test_iter_transformed_pixels() {
    use super::CGSize;

    fn make_context(
        width: GuestUSize,
        height: GuestUSize,
        transform: CGAffineTransform,
    ) -> CGBitmapContextDrawer<'static> {
        CGBitmapContextDrawer {
            bitmap_info: CGBitmapContextData {
                data: crate::mem::Ptr::null(),
                data_is_owned: false,
                width,
                height,
                bits_per_component: 8,
                bytes_per_row: 3 * width,
                color_space: "kCGColorSpaceGenericRGB",
                alpha_info: 0,
                little_endian: false,
            },
            rgb_fill_color: DEFAULT_FILL_COLOR,
            blend_mode: kCGBlendModeNormal,
            antialias: true,
            clip: None,
            alpha: 1.,
            transform,
            pixels: &mut [],
        }
    }

    let square_2x2_at_0_0 = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: 2.0,
            height: 2.0,
        },
    };
    let square_2x2_at_2_2 = CGRect {
        origin: CGPoint { x: 2.0, y: 2.0 },
        size: CGSize {
            width: 2.0,
            height: 2.0,
        },
    };
    let square_4x4_at_0_0 = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: 4.0,
            height: 4.0,
        },
    };

    let upright_square_2x2_at_0_0 = [
        ((0, 0), (0.25, 0.25)),
        ((1, 0), (0.75, 0.25)),
        ((0, 1), (0.25, 0.75)),
        ((1, 1), (0.75, 0.75)),
    ];
    let inverted_square_2x2_at_0_0 = [
        ((0, 0), (0.75, 0.75)),
        ((1, 0), (0.25, 0.75)),
        ((0, 1), (0.75, 0.25)),
        ((1, 1), (0.25, 0.25)),
    ];
    let corner_pixel_of_upright_square_2x2_at_1_1 = [((1, 1), (0.25, 0.25))];

    // Constructed by hand so the results are precise
    let rotation_by_180deg = CGAffineTransform {
        a: -1.0,
        c: 0.0,
        b: 0.0,
        d: -1.0,
        tx: 0.0,
        ty: 0.0,
    };

    assert!(make_context(2, 2, CGAffineTransformIdentity)
        .iter_transformed_pixels(square_2x2_at_0_0)
        .eq(upright_square_2x2_at_0_0.into_iter()));
    assert!(
        make_context(2, 2, CGAffineTransform::make_translation(-2.0, -2.0))
            .iter_transformed_pixels(square_2x2_at_2_2)
            .eq(upright_square_2x2_at_0_0.into_iter())
    );
    assert!(
        make_context(2, 2, CGAffineTransform::make_translation(-1.0, -1.0))
            .iter_transformed_pixels(square_2x2_at_2_2)
            .eq(corner_pixel_of_upright_square_2x2_at_1_1.into_iter())
    );
    assert!(make_context(2, 2, CGAffineTransform::make_scale(0.5, 0.5))
        .iter_transformed_pixels(square_4x4_at_0_0)
        .eq(upright_square_2x2_at_0_0.into_iter()));
    assert!(make_context(2, 2, rotation_by_180deg.translate(-2.0, -2.0))
        .iter_transformed_pixels(square_2x2_at_0_0)
        .eq(inverted_square_2x2_at_0_0.into_iter()));
}

/// Implementation of `CGContextFillRect` (`clear` == [false]) and
/// `CGContextClearRect` (`clear` == [true]) for `CGBitmapContext`.
pub(super) fn fill_rect(env: &mut Environment, context: CGContextRef, rect: CGRect, clear: bool) {
    let pattern = env
        .objc
        .borrow::<CGContextHostObject>(context)
        .fill_pattern
        .clone();
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
    let color = if clear {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        drawer.rgb_fill_color()
    };
    // Anchor each tile in user space so splitting a fill into several
    // rectangles preserves the phase, including negative coordinates.
    if let Some(image) = pattern.filter(|_| !clear) {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return;
        }
        let t = drawer.transform;
        let flipped = t.a * t.d - t.b * t.c < 0.0;
        let opacity = color.3;
        for (point, (u, v)) in drawer.iter_transformed_pixels(rect) {
            let x = (rect.origin.x + u * rect.size.width)
                .floor()
                .rem_euclid(width as f32) as i32;
            let y = (rect.origin.y + v * rect.size.height)
                .floor()
                .rem_euclid(height as f32) as i32;
            let y = if flipped { y } else { height as i32 - 1 - y };
            if let Some((r, g, b, a)) = image.get_pixel((x, y)) {
                drawer.put_pixel(
                    point,
                    (r * opacity, g * opacity, b * opacity, a * opacity),
                    true,
                );
            }
        }
        return;
    }
    // TODO: correct anti-aliasing
    for ((x, y), _) in drawer.iter_transformed_pixels(rect) {
        drawer.put_pixel((x, y), color, /* blend: */ !clear)
    }
}

/// Implementation of `CGContextDrawImage` for `CGBitmapContext`.
pub(super) fn draw_image(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    image: CGImageRef,
) {
    let image = cg_image::borrow_image(&env.objc, image);

    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);

    //let _ = std::fs::write(
    //  format!(
    //      "image-{:?}-{:?}.data",
    //      (image as *const _ as *const ()),
    //      image.dimensions()
    //  ),
    //  image.pixels()
    //);

    //let _ = std::fs::write(
    //  format!(
    //      "bitmap-{:?}-{:?}-before.data",
    //      (image as *const _ as *const ()),
    //      (drawer.width(), drawer.height())
    //  ),
    //  &drawer.pixels
    //);

    let (image_width, image_height) = image.dimensions();

    // TODO: non-nearest-neighbour filtering? (what does CG actually do?)

    for ((x, y), (texel_x, texel_y)) in drawer.iter_transformed_pixels(rect) {
        let texel_x = (image_width as f32 * texel_x) as i32;
        // Image is in top-to-bottom order, but the bitmap is bottom-to-top
        let texel_y = (image_height as f32 * (1.0 - texel_y)) as i32;
        // FIXME: might need alpha format conversion here
        if let Some(color) = image.get_pixel((texel_x, texel_y)) {
            drawer.put_pixel((x, y), color, /* blend: */ true)
        }
    }

    //let _ = std::fs::write(
    //  format!(
    //      "bitmap-{:?}-{:?}-after.data",
    //      (image as *const _ as *const ()),
    //      (drawer.width(), drawer.height())
    //  ),
    //  &drawer.pixels
    //);
}

#[allow(rustdoc::broken_intra_doc_links)] // https://github.com/rust-lang/rust/issues/83049
/// Shortcut for [crate::frameworks::core_animation::composition]. This is a
/// workaround for not having a `&mut Environment` that should eventually be
/// removed somehow (TODO).
pub fn get_data(objc: &ObjC, context: CGContextRef) -> (GuestUSize, GuestUSize, MutVoidPtr) {
    let host_obj = objc.borrow::<CGContextHostObject>(context);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    (bitmap_data.width, bitmap_data.height, bitmap_data.data)
}

/// Sample a repeating image in user space. The image origin is at the top
/// of a tile while bitmap coordinates start at the lower left.
fn CGContextDrawTiledImage(
    env: &mut Environment,
    c: CGContextRef,
    tile: CGRect,
    image: CGImageRef,
) {
    if c.is_null() || image.is_null() || tile.size.width <= 0. || tile.size.height <= 0. {
        return;
    }
    let as_mask = cg_image::CGImageIsMask(env, image);
    let image = cg_image::borrow_image(&env.objc, image);
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, c);
    let inverse = drawer.transform.invert();
    let fill = drawer.rgb_fill_color();
    for y in 0..drawer.height() {
        for x in 0..drawer.width() {
            let user = inverse.apply_to_point(CGPoint {
                x: x as f32 + 0.5,
                y: y as f32 + 0.5,
            });
            let u = ((user.x - tile.origin.x) / tile.size.width).rem_euclid(1.);
            let v = ((user.y - tile.origin.y) / tile.size.height).rem_euclid(1.);
            let sx = ((u * w as f32) as u32).min(w - 1);
            let sy = h - 1 - ((v * h as f32) as u32).min(h - 1);
            let dest = (x as i32, y as i32);
            if let Some(color) = image.get_pixel((sx as i32, sy as i32)) {
                if as_mask {
                    drawer.cover(dest, fill, color.3);
                } else {
                    drawer.put_pixel(dest, color, true);
                }
            }
        }
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGContextDrawTiledImage(_, _, _)),
    export_c_func!(CGContextBeginTransparencyLayer(_, _)),
    export_c_func!(CGContextEndTransparencyLayer(_)),
    export_c_func!(CGBitmapContextCreate(_, _, _, _, _, _, _)),
    export_c_func!(CGBitmapContextCreateImage(_)),
    export_c_func!(CGBitmapContextGetData(_)),
    export_c_func!(CGBitmapContextGetWidth(_)),
    export_c_func!(CGBitmapContextGetHeight(_)),
    export_c_func!(CGBitmapContextGetBytesPerRow(_)),
];
