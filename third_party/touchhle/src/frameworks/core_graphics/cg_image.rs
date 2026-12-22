/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGImage.h`

use super::cg_color_space::{
    kCGColorSpaceGenericGray, kCGColorSpaceGenericRGB, kCGColorSpaceModelRGB,
    CGColorSpaceCreateDeviceRGB, CGColorSpaceGetModel, CGColorSpaceHostObject, CGColorSpaceRef,
    CGColorSpaceRelease, CGColorSpaceRetain,
};
use super::cg_data_provider::{self, CGDataProviderRef};
use super::cg_geometry::{CGPointZero, CGRectIntegral, CGRectIntersection, CGRectNull};
use super::{CGFloat, CGRect, CGSize};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::image::Image;
use crate::mem::{ConstPtr, GuestUSize, MutPtr};
use crate::objc::{autorelease, nil, objc_classes, ClassExports, HostObject, ObjC};
use crate::Environment;

pub type CGImageAlphaInfo = u32;
pub const kCGImageAlphaNone: CGImageAlphaInfo = 0;
pub const kCGImageAlphaPremultipliedLast: CGImageAlphaInfo = 1;
pub const kCGImageAlphaPremultipliedFirst: CGImageAlphaInfo = 2;
pub const kCGImageAlphaLast: CGImageAlphaInfo = 3;
pub const kCGImageAlphaFirst: CGImageAlphaInfo = 4;
pub const kCGImageAlphaNoneSkipLast: CGImageAlphaInfo = 5;
pub const kCGImageAlphaNoneSkipFirst: CGImageAlphaInfo = 6;
pub const kCGImageAlphaOnly: CGImageAlphaInfo = 7;

pub type CGImageByteOrderInfo = u32;
pub const kCGImageByteOrderMask: CGImageByteOrderInfo = 0x7000;
pub const kCGImageByteOrderDefault: CGImageByteOrderInfo = 0 << 12;
#[allow(dead_code)]
pub const kCGImageByteOrder16Little: CGImageByteOrderInfo = 1 << 12;
pub const kCGImageByteOrder32Little: CGImageByteOrderInfo = 2 << 12;
#[allow(dead_code)]
pub const kCGImageByteOrder16Big: CGImageByteOrderInfo = 3 << 12;
pub const kCGImageByteOrder32Big: CGImageByteOrderInfo = 4 << 12;

pub type CGBitmapInfo = u32;
pub const kCGBitmapAlphaInfoMask: CGBitmapInfo = 0x1F; // huh, it's not 0x7?
pub const kCGBitmapByteOrderMask: CGBitmapInfo = kCGImageByteOrderMask;
// TODO: other stuff in this enum (for now, always assert the rest is 0)

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// CGImage seems to be a CFType-based type, but in our implementation those
// are just Objective-C types, so we need a class for it, but its name is not
// visible anywhere.
@implementation _touchHLE_CGImage: NSObject
- (())dealloc {
    let object = env.objc.borrow::<CGImageHostObject>(this);
    let space = object.color_space;
    if !object.decode.is_null() {
        env.mem.free(object.decode.cast());
    }
    CGColorSpaceRelease(env, space);
    env.objc.dealloc_object(this, &mut env.mem)
}
@end

};

struct CGImageHostObject {
    image: Image,
    is_mask: bool,
    decode: MutPtr<CGFloat>,
    // Lazily created and owned by this image. CGImageGetColorSpace borrows it.
    color_space: CGColorSpaceRef,
}
impl HostObject for CGImageHostObject {}

pub type CGImageRef = CFTypeRef;
pub fn CGImageRelease(env: &mut Environment, c: CGImageRef) {
    if !c.is_null() {
        CFRelease(env, c);
    }
}
pub fn CGImageRetain(env: &mut Environment, c: CGImageRef) -> CGImageRef {
    if !c.is_null() {
        CFRetain(env, c)
    } else {
        c
    }
}

/// Shortcut for use by `UIImage`: directly construct a `CGImage` instance from
/// an [Image] instance.
pub fn from_image(env: &mut Environment, image: Image) -> CGImageRef {
    let host_obj = Box::new(CGImageHostObject {
        image,
        is_mask: false,
        decode: MutPtr::null(),
        color_space: nil,
    });
    let class = env.objc.get_known_class("_touchHLE_CGImage", &mut env.mem);
    env.objc.alloc_object(class, host_obj, &mut env.mem)
}

/// Shortcut for use by `CGBitmapContext` etc: borrow the [Image] from a
/// `CGImage` instance.
pub fn borrow_image(objc: &ObjC, image: CGImageRef) -> &Image {
    &objc.borrow::<CGImageHostObject>(image).image
}

/// Shortcut used by the app picker, counterpart to [borrow_image].
/// FIXME: This should not exist!
pub fn borrow_image_mut(objc: &mut ObjC, image: CGImageRef) -> &mut Image {
    &mut objc.borrow_mut::<CGImageHostObject>(image).image
}

// TODO: More create methods.

fn CGImageCreate(
    env: &mut Environment,
    width: GuestUSize,
    height: GuestUSize,
    bits_per_component: GuestUSize,
    bits_per_pixel: GuestUSize,
    bytes_per_row: GuestUSize,
    colorspace: CGColorSpaceRef,
    bitmap_info: CGBitmapInfo,
    provider: CGDataProviderRef,
    decode: ConstPtr<CGFloat>,
    _should_interpolate: bool, // TODO
    _intent: i32,              // TODO (should be CGColorRenderingIntent)
) -> CGImageRef {
    log_dbg!(
        "CGImageCreate w {}, h {}, bpc {}, bpp {}, bpr {}, bi {}",
        width,
        height,
        bits_per_component,
        bits_per_pixel,
        bytes_per_row,
        bitmap_info
    );
    if !decode.is_null() || colorspace.is_null() || provider.is_null() || bits_per_component != 8 {
        return nil;
    }
    let space = env.objc.borrow::<CGColorSpaceHostObject>(colorspace).name;
    let components = match space {
        kCGColorSpaceGenericRGB => super::cg_bitmap_context::components_for_rgb(bitmap_info),
        kCGColorSpaceGenericGray => super::cg_bitmap_context::components_for_gray(bitmap_info),
        _ => return nil,
    };
    if components.map(|n| n * 8) != Ok(bits_per_pixel) {
        return nil;
    }
    let bytes = cg_data_provider::borrow_bytes(env, provider);
    let Some(image) = super::cg_bitmap_context::image_from_bitmap(
        width,
        height,
        bytes_per_row,
        space,
        bitmap_info,
        bytes,
    ) else {
        return nil;
    };
    from_image(env, image)
}

/// Decode the packed, high-bit-first samples of a Quartz image mask. A
/// mask describes coverage inversely, unlike a normal grayscale image.
fn mask_image(
    width: u32,
    height: u32,
    bits: u32,
    stride: u32,
    samples: &[u8],
    decode: [f32; 2],
) -> Option<Image> {
    if width == 0 || !matches!(bits, 1 | 2 | 4 | 8) {
        return None;
    }
    let bytes = width.checked_mul(bits)?.div_ceil(8);
    let required = height
        .checked_sub(1)?
        .checked_mul(stride)?
        .checked_add(bytes)?;
    if bytes > stride || required as usize > samples.len() || !decode.iter().all(|v| v.is_finite())
    {
        return None;
    }
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(width.checked_mul(height)?.checked_mul(4)? as usize)
        .ok()?;
    let max = (1 << bits) - 1;
    for row in samples[..required as usize].chunks(stride as usize) {
        for x in 0..width {
            let bit = x * bits;
            let sample = (u32::from(row[(bit / 8) as usize]) >> (8 - bits - bit % 8)) & max;
            let t = sample as f32 / max as f32;
            let a = ((1.0 - (decode[0] * (1.0 - t) + decode[1] * t)).clamp(0.0, 1.0) * 255.0)
                .round() as u8;
            pixels.extend_from_slice(&[a; 4]);
        }
    }
    Some(Image::from_pixel_vec(pixels, (width, height)))
}

fn CGImageMaskCreate(
    env: &mut Environment,
    width: GuestUSize,
    height: GuestUSize,
    bits_per_component: GuestUSize,
    bits_per_pixel: GuestUSize,
    bytes_per_row: GuestUSize,
    provider: CGDataProviderRef,
    decode: ConstPtr<CGFloat>,
    _interpolate: bool,
) -> CGImageRef {
    if provider.is_null() || bits_per_component != bits_per_pixel {
        return nil;
    }
    let range = if decode.is_null() {
        [0.0, 1.0]
    } else {
        [env.mem.read(decode), env.mem.read(decode + 1)]
    };
    let samples = cg_data_provider::borrow_bytes(env, provider);
    let Some(mask) = mask_image(
        width,
        height,
        bits_per_component,
        bytes_per_row,
        samples,
        range,
    ) else {
        return nil;
    };
    let image = from_image(env, mask);
    let obj = env.objc.borrow_mut::<CGImageHostObject>(image);
    obj.is_mask = true;
    if !decode.is_null() {
        obj.decode = copy_mask_decode(&mut env.mem, range);
    }
    image
}

fn copy_mask_decode(mem: &mut crate::mem::Mem, range: [CGFloat; 2]) -> MutPtr<CGFloat> {
    let ptr: MutPtr<CGFloat> = mem.alloc(2 * crate::mem::guest_size_of::<CGFloat>()).cast();
    mem.write(ptr, range[0]);
    mem.write(ptr + 1, range[1]);
    ptr
}

fn CGImageGetDecode(env: &mut Environment, image: CGImageRef) -> ConstPtr<CGFloat> {
    if image == nil {
        ConstPtr::null()
    } else {
        env.objc
            .borrow::<CGImageHostObject>(image)
            .decode
            .cast_const()
    }
}

pub(super) fn CGImageIsMask(env: &mut Environment, image: CGImageRef) -> bool {
    image != nil && env.objc.borrow::<CGImageHostObject>(image).is_mask
}

fn CGImageCreateWithMask(env: &mut Environment, image: CGImageRef, mask: CGImageRef) -> CGImageRef {
    if image == nil || mask == nil || CGImageIsMask(env, image) {
        return nil;
    }
    let channel = if CGImageIsMask(env, mask) { 3 } else { 0 };
    let source = borrow_image(&env.objc, image);
    let mask = borrow_image(&env.objc, mask);
    let (w, h) = source.dimensions();
    let (mw, mh) = mask.dimensions();
    if w == 0 || h == 0 || mw == 0 || mh == 0 {
        return nil;
    }
    let mut pixels = source.pixels().to_vec();
    for (y, row) in pixels.chunks_exact_mut(w as usize * 4).enumerate() {
        let my = (y as u64 * mh as u64 / h as u64) as usize;
        for (x, px) in row.chunks_exact_mut(4).enumerate() {
            let mx = (x as u64 * mw as u64 / w as u64) as usize;
            let factor = mask.pixels()[(my * mw as usize + mx) * 4 + channel] as u16;
            for component in px {
                *component = ((*component as u16 * factor + 127) / 255) as u8;
            }
        }
    }
    from_image(env, Image::from_pixel_vec(pixels, (w, h)))
}

#[test]
fn packed_image_masks_respect_stride_and_decode_direction() {
    let samples = [0b01100011, 0xff, 0b10000000];
    let mask = mask_image(3, 2, 1, 2, &samples, [0.0, 1.0]).unwrap();
    assert_eq!(
        mask.pixels().iter().step_by(4).copied().collect::<Vec<_>>(),
        [255, 0, 0, 0, 255, 255]
    );
    let inverted = mask_image(4, 1, 2, 1, &[0b00011011], [1.0, 0.0]).unwrap();
    assert_eq!(
        inverted
            .pixels()
            .iter()
            .step_by(4)
            .copied()
            .collect::<Vec<_>>(),
        [0, 85, 170, 255]
    );
    assert!(mask_image(9, 1, 1, 1, &samples, [0.0, 1.0]).is_none());
    assert!(mask_image(8, 2, 8, 8, &samples, [0.0, 1.0]).is_none());
}

fn CGImageCreateCopyWithColorSpace(
    env: &mut Environment,
    image: CGImageRef,
    color_space: CGColorSpaceRef,
) -> CGImageRef {
    // The backing pixels have already been expanded to RGBA.
    if image == nil
        || CGImageIsMask(env, image)
        || color_space == nil
        || CGColorSpaceGetModel(env, color_space) != kCGColorSpaceModelRGB
    {
        return nil;
    }
    let new_image = env.objc.borrow::<CGImageHostObject>(image).image.clone();
    let copy = from_image(env, new_image);
    let space = CGColorSpaceRetain(env, color_space);
    env.objc.borrow_mut::<CGImageHostObject>(copy).color_space = space;
    copy
}

fn CGImageCreateWithPNGDataProvider(
    env: &mut Environment,
    source: CGDataProviderRef,
    decode: ConstPtr<CGFloat>,
    _should_interpolate: bool, // TODO
    _intent: i32,              // TODO (should be CGColorRenderingIntent)
) -> CGImageRef {
    assert!(decode.is_null()); // TODO

    let bytes = cg_data_provider::borrow_bytes(env, source);
    let Ok(image) = Image::from_bytes(bytes) else {
        // Docs don't say what happens on failure, but this would make sense.
        return nil;
    };

    from_image(env, image)
}

fn CGImageCreateWithJPEGDataProvider(
    env: &mut Environment,
    source: CGDataProviderRef,
    decode: ConstPtr<CGFloat>,
    _should_interpolate: bool, // TODO
    _intent: i32,              // TODO (should be CGColorRenderingIntent)
) -> CGImageRef {
    assert!(decode.is_null());

    let bytes = cg_data_provider::borrow_bytes(env, source);
    let Ok(image) = Image::from_bytes(bytes) else {
        // Docs don't say what happens on failure, but this would make sense.
        return nil;
    };

    from_image(env, image)
}

fn CGImageGetAlphaInfo(env: &mut Environment, image: CGImageRef) -> CGImageAlphaInfo {
    // Report the normalized RGBA/RGBX storage, retaining the source's alpha
    // presence. In particular a JPEG must not claim to carry transparency.
    if borrow_image(&env.objc, image).has_alpha() {
        kCGImageAlphaPremultipliedLast
    } else {
        kCGImageAlphaNoneSkipLast
    }
}

fn CGImageGetColorSpace(env: &mut Environment, image: CGImageRef) -> CGColorSpaceRef {
    if image == nil || CGImageIsMask(env, image) {
        return nil;
    }
    let space = env.objc.borrow::<CGImageHostObject>(image).color_space;
    if space != nil {
        return space;
    }
    let space = CGColorSpaceCreateDeviceRGB(env);
    env.objc.borrow_mut::<CGImageHostObject>(image).color_space = space;
    space
}

pub fn CGImageGetWidth(env: &mut Environment, image: CGImageRef) -> GuestUSize {
    let (width, _height) = env
        .objc
        .borrow::<CGImageHostObject>(image)
        .image
        .dimensions();
    width
}
pub fn CGImageGetHeight(env: &mut Environment, image: CGImageRef) -> GuestUSize {
    let (_width, height) = env
        .objc
        .borrow::<CGImageHostObject>(image)
        .image
        .dimensions();
    height
}
fn CGImageGetBitsPerPixel(_env: &mut Environment, _image: CGImageRef) -> GuestUSize {
    32
}
fn CGImageGetBytesPerRow(env: &mut Environment, image: CGImageRef) -> GuestUSize {
    let (width, _height) = env
        .objc
        .borrow::<CGImageHostObject>(image)
        .image
        .dimensions();
    width * 4
}

fn CGImageGetDataProvider(env: &mut Environment, image: CGImageRef) -> CGDataProviderRef {
    // CGImageGetDataProvider() seems to be intended to return the underlying
    // data provider that is retained by the CGImage. That's not how CGImage is
    // implemented here though, so instead we make a data provider that
    // retains the CGImage: exactly the opposite approach!
    let cg_data_provider = cg_data_provider::from_cg_image(env, image);
    // CGImageGetDataProvider() isn't meant to return a new object, so the
    // caller won't free this. The CGImage can't retain the CGDataProvider
    // without causing a cycle, so let's autorelease it instead.
    autorelease(env, cg_data_provider)
}

fn CGImageGetBitsPerComponent(_: &mut Environment, _: CGImageRef) -> GuestUSize {
    8 // Fix this when we support anything else
}

fn CGImageCreateWithImageInRect(
    env: &mut Environment,
    image: CGImageRef,
    rect: CGRect,
) -> CGImageRef {
    if image == nil {
        return nil;
    }
    let (img_w, img_h) = borrow_image(&env.objc, image).dimensions();
    log_dbg!(
        "CGImageCreateWithImageInRect: rect {:?}, img dim {:?}",
        rect,
        (img_w, img_h)
    );
    let rect = CGRectIntegral(env, rect);
    let intersect = CGRectIntersection(
        env,
        rect,
        CGRect {
            origin: CGPointZero,
            size: CGSize {
                width: img_w as CGFloat,
                height: img_h as CGFloat,
            },
        },
    );
    if intersect == CGRectNull || intersect.size.width <= 0.0 || intersect.size.height <= 0.0 {
        return nil;
    }
    let (x, y, w, h) = (
        intersect.origin.x as u32,
        intersect.origin.y as u32,
        intersect.size.width as u32,
        intersect.size.height as u32,
    );
    assert_eq!(32, CGImageGetBitsPerPixel(env, image));
    let mut new_pixels = Vec::with_capacity((w * h * 4) as usize);
    let old_pixels = borrow_image(&env.objc, image).pixels();
    for i in 0..h {
        new_pixels.extend_from_slice(
            &old_pixels[((y + i) * img_w * 4 + x * 4) as usize..][..(w * 4) as usize],
        );
    }
    // Note: instead of keeping reference to the orig image,
    // we're creating a copy here
    let new_img = Image::from_pixel_vec_with_alpha(
        new_pixels,
        (w, h),
        borrow_image(&env.objc, image).has_alpha(),
    );
    let crop = from_image(env, new_img);
    let source = env.objc.borrow::<CGImageHostObject>(image);
    let is_mask = source.is_mask;
    let decode = source.decode;
    let space = source.color_space;
    let space = CGColorSpaceRetain(env, space);
    let result = env.objc.borrow_mut::<CGImageHostObject>(crop);
    result.is_mask = is_mask;
    if !decode.is_null() {
        let range = [env.mem.read(decode), env.mem.read(decode + 1)];
        result.decode = copy_mask_decode(&mut env.mem, range);
    }
    result.color_space = space;
    crop
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGImageRelease(_)),
    export_c_func!(CGImageRetain(_)),
    export_c_func!(CGImageCreate(_, _, _, _, _, _, _, _, _, _, _)),
    export_c_func!(CGImageMaskCreate(_, _, _, _, _, _, _, _)),
    export_c_func!(CGImageIsMask(_)),
    export_c_func!(CGImageCreateWithMask(_, _)),
    export_c_func!(CGImageCreateCopyWithColorSpace(_, _)),
    export_c_func!(CGImageCreateWithPNGDataProvider(_, _, _, _)),
    export_c_func!(CGImageCreateWithJPEGDataProvider(_, _, _, _)),
    export_c_func!(CGImageGetDecode(_)),
    export_c_func!(CGImageGetAlphaInfo(_)),
    export_c_func!(CGImageGetColorSpace(_)),
    export_c_func!(CGImageGetWidth(_)),
    export_c_func!(CGImageGetHeight(_)),
    export_c_func!(CGImageGetBitsPerPixel(_)),
    export_c_func!(CGImageGetBytesPerRow(_)),
    export_c_func!(CGImageGetDataProvider(_)),
    export_c_func!(CGImageGetBitsPerComponent(_)),
    export_c_func!(CGImageCreateWithImageInRect(_, _)),
];
