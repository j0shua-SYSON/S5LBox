/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIGraphics.h`

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_graphics::{
    cg_bitmap_context::{CGBitmapContextCreate, CGBitmapContextCreateImage},
    cg_color_space::{CGColorSpaceCreateDeviceRGB, CGColorSpaceRelease},
    cg_context::{
        clip_ui_rect, draw_ui_rects, kCGBlendModeCopy, CGBlendMode, CGContextRef, CGContextRelease,
        CGContextRetain, CGContextScaleCTM, CGContextTranslateCTM,
    },
    cg_image::{
        kCGImageAlphaNoneSkipFirst, kCGImageAlphaPremultipliedFirst, kCGImageByteOrder32Little,
        CGImageRelease,
    },
    CGFloat, CGPoint, CGRect, CGSize,
};
use crate::mem::GuestUSize;
use crate::objc::{id, nil};
use crate::Environment;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Frame {
    context: CGContextRef,
    image_scale: Option<CGFloat>,
}

#[derive(Default)]
pub(super) struct State {
    stacks: HashMap<usize, Vec<Frame>>,
}

fn push(env: &mut Environment, frame: Frame) {
    env.framework_state
        .uikit
        .ui_graphics
        .stacks
        .entry(env.current_thread)
        .or_default()
        .push(frame);
}

fn current(env: &Environment) -> Option<Frame> {
    env.framework_state
        .uikit
        .ui_graphics
        .stacks
        .get(&env.current_thread)?
        .last()
        .copied()
}

pub fn UIGraphicsPushContext(env: &mut Environment, context: CGContextRef) {
    CGContextRetain(env, context);
    push(
        env,
        Frame {
            context,
            image_scale: None,
        },
    );
}

pub fn UIGraphicsPopContext(env: &mut Environment) {
    let stacks = &mut env.framework_state.uikit.ui_graphics.stacks;
    if let Some(stack) = stacks.get_mut(&env.current_thread) {
        if let Some(frame) = stack.pop() {
            CGContextRelease(env, frame.context);
        }
    }
}

pub fn UIGraphicsGetCurrentContext(env: &mut Environment) -> CGContextRef {
    current(env).map_or(nil, |frame| frame.context)
}

fn dimensions(size: CGSize, scale: CGFloat) -> Option<(GuestUSize, GuestUSize)> {
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let width = (size.width * scale).ceil() as GuestUSize;
    let height = (size.height * scale).ceil() as GuestUSize;
    let bytes = width.checked_mul(height)?.checked_mul(4)?;
    (bytes > 0 && bytes <= i32::MAX as u32).then_some((width, height))
}

fn UIGraphicsBeginImageContextWithOptions(
    env: &mut Environment,
    size: CGSize,
    opaque: bool,
    scale: CGFloat,
) {
    // The emulated iPhone has a one-pixel-per-point display.
    let scale = if scale == 0.0 { 1.0 } else { scale };
    let context = if let Some((width, height)) = dimensions(size, scale) {
        let space = CGColorSpaceCreateDeviceRGB(env);
        let alpha = if opaque {
            kCGImageAlphaNoneSkipFirst
        } else {
            kCGImageAlphaPremultipliedFirst
        };
        let bitmap = CGBitmapContextCreate(
            env,
            nil.cast(),
            width,
            height,
            8,
            0,
            space,
            kCGImageByteOrder32Little | alpha,
        );
        CGColorSpaceRelease(env, space);
        if !bitmap.is_null() {
            CGContextTranslateCTM(env, bitmap, 0.0, height as CGFloat);
            CGContextScaleCTM(env, bitmap, scale, -scale);
        }
        bitmap
    } else {
        nil
    };
    // Keep invalid sizes balanced too. A failed nested begin must never draw
    // into the enclosing view or release its backing store at end.
    push(
        env,
        Frame {
            context,
            image_scale: Some(scale),
        },
    );
}

fn UIGraphicsBeginImageContext(env: &mut Environment, size: CGSize) {
    UIGraphicsBeginImageContextWithOptions(env, size, false, 1.0);
}

fn UIGraphicsGetImageFromCurrentImageContext(env: &mut Environment) -> id {
    let Some(Frame {
        context,
        image_scale: Some(scale),
    }) = current(env)
    else {
        return nil;
    };
    let cg_image = CGBitmapContextCreateImage(env, context);
    if cg_image.is_null() {
        return nil;
    }
    let image = super::ui_image::from_scaled_image(env, cg_image, scale);
    CGImageRelease(env, cg_image);
    image
}

fn UIGraphicsEndImageContext(env: &mut Environment) {
    if current(env).is_some_and(|frame| frame.image_scale.is_some()) {
        UIGraphicsPopContext(env);
    }
}

fn UIRectFill(env: &mut Environment, rect: CGRect) {
    UIRectFillUsingBlendMode(env, rect, kCGBlendModeCopy);
}

fn UIRectFillUsingBlendMode(env: &mut Environment, rect: CGRect, mode: CGBlendMode) {
    let context = UIGraphicsGetCurrentContext(env);
    draw_ui_rects(env, context, &[rect], mode, false);
}

fn UIRectClip(env: &mut Environment, rect: CGRect) {
    let context = UIGraphicsGetCurrentContext(env);
    clip_ui_rect(env, context, rect);
}

fn UIRectFrame(env: &mut Environment, rect: CGRect) {
    draw_frame(env, rect, kCGBlendModeCopy, true);
}

fn UIRectFrameUsingBlendMode(env: &mut Environment, rect: CGRect, mode: CGBlendMode) {
    draw_frame(env, rect, mode, false);
}

// The frame lies inside the rectangle, independent of the CGContext line
// width. Avoid double-blending pixels where the four sides meet.
fn draw_frame(env: &mut Environment, rect: CGRect, mode: CGBlendMode, stroke: bool) {
    let context = UIGraphicsGetCurrentContext(env);
    let x = rect.origin.x;
    let y = rect.origin.y;
    let w = rect.size.width;
    let h = rect.size.height;
    if context.is_null() || !(w > 0.0 && h > 0.0) {
        return;
    }
    if w <= 2.0 || h <= 2.0 {
        draw_ui_rects(env, context, &[rect], mode, stroke);
        return;
    }
    let side = |x, y, width, height| CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    };
    draw_ui_rects(
        env,
        context,
        &[
            side(x, y, w, 1.0),
            side(x, y + h - 1.0, w, 1.0),
            side(x, y + 1.0, 1.0, h - 2.0),
            side(x + w - 1.0, y + 1.0, 1.0, h - 2.0),
        ],
        mode,
        stroke,
    );
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(UIRectClip(_)),
    export_c_func!(UIRectFill(_)),
    export_c_func!(UIRectFillUsingBlendMode(_, _)),
    export_c_func!(UIRectFrame(_)),
    export_c_func!(UIRectFrameUsingBlendMode(_, _)),
    export_c_func!(UIGraphicsPushContext(_)),
    export_c_func!(UIGraphicsPopContext()),
    export_c_func!(UIGraphicsGetCurrentContext()),
    export_c_func!(UIGraphicsBeginImageContext(_)),
    export_c_func!(UIGraphicsBeginImageContextWithOptions(_, _, _)),
    export_c_func!(UIGraphicsGetImageFromCurrentImageContext()),
    export_c_func!(UIGraphicsEndImageContext()),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn point_sizes_and_scales_must_fit_the_guest_bitmap() {
        let size = CGSize {
            width: 1.25,
            height: 2.5,
        };
        assert_eq!(dimensions(size, 2.0), Some((3, 5)));
        for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, 100000.0] {
            assert_eq!(dimensions(size, scale), None);
        }
        for width in [0.0, -1.0, f32::NAN, f32::INFINITY, 1.0e30] {
            assert_eq!(dimensions(CGSize { width, height: 1.0 }, 1.0), None);
        }
    }
}
