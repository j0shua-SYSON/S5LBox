/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGContext.h`

use super::cg_affine_transform::{CGAffineTransform, CGAffineTransformIdentity};
use super::cg_bitmap_context::CGBitmapContextDrawer;
use super::cg_color::CGColorRef;
use super::cg_color_space::{
    kCGColorSpaceModelMonochrome, kCGColorSpaceModelRGB, CGColorSpaceGetModel, CGColorSpaceRef,
};
use super::cg_font::{CGFontHostObject, CGFontRef, CGFontRelease, CGFontRetain, CGGlyph};
use super::cg_image::CGImageRef;
use super::{cg_bitmap_context, cg_color, cg_path, CGFloat, CGPoint, CGRect, CGSize};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::frameworks::uikit;
use crate::mem::{ConstPtr, GuestUSize};
use crate::objc::{objc_classes, ClassExports, HostObject};
use crate::Environment;

type CGInterpolationQuality = i32;

type CGTextDrawingMode = i32;
#[derive(Default, Copy, Clone)]
pub(super) struct TextStyle {
    mode: CGTextDrawingMode,
    spacing: CGFloat,
}

pub type CGBlendMode = i32;
pub const kCGBlendModeNormal: CGBlendMode = 0;
pub const kCGBlendModeMultiply: CGBlendMode = 1;
pub const kCGBlendModeScreen: CGBlendMode = 2;
#[allow(unused)]
pub const kCGBlendModeOverlay: CGBlendMode = 3;
pub const kCGBlendModeDarken: CGBlendMode = 4;
pub const kCGBlendModeLighten: CGBlendMode = 5;
pub const kCGBlendModeCopy: CGBlendMode = 17;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// CGContext seems to be a CFType-based type, but in our implementation those
// are just Objective-C types, so we need a class for it, but its name is not
// visible anywhere.
@implementation _touchHLE_CGContext: NSObject

- (())dealloc {
    let host_obj = env.objc.borrow::<CGContextHostObject>(this);
    let CGContextSubclass::CGBitmapContext(bitmap_data) = host_obj.subclass;
    if bitmap_data.data_is_owned {
        env.mem.free(bitmap_data.data);
    }
    for layer in host_obj.layers.iter().flatten() {
        env.mem.free(layer.bitmap.data);
    }
    let fonts:Vec<_>=host_obj.state_stack.iter().map(|state|state.2).collect();
    CGFontRelease(env, host_obj.font);
    for font in fonts { CGFontRelease(env,font); }

    env.objc.dealloc_object(this, &mut env.mem)
}

@end

};

// TODO: keep more states saved once they are implemented
type ContextState = (
    (CGFloat, CGFloat, CGFloat, CGFloat), // RGB fill color
    CGAffineTransform,                    // transform
    CGFontRef,                            // font
    CGFloat,                              // font size
    CGBlendMode,                          // blend mode
    bool,                                 // should antialias
    Option<cg_color::ImagePattern>,
    TextStyle,
    cg_path::PaintState,
);

pub(super) struct CGContextHostObject {
    pub(super) subclass: CGContextSubclass,
    pub(super) rgb_fill_color: (CGFloat, CGFloat, CGFloat, CGFloat),
    pub(super) fill_pattern: Option<cg_color::ImagePattern>,
    pub(super) font: CGFontRef,
    pub(super) font_size: CGFloat,
    /// Current transform.
    pub(super) transform: CGAffineTransform,
    pub(super) blend_mode: CGBlendMode,
    pub(super) allows_antialiasing: bool,
    pub(super) should_antialias: bool,
    pub(super) text_style: TextStyle,
    /// Includes the text pen. Independent of the saved graphics state.
    pub(super) text_transform: CGAffineTransform,
    pub(super) state_stack: Vec<ContextState>,
    pub(super) paint: cg_path::PaintState,
    // Quartz does not save or restore the current path with graphics state.
    pub(super) path: tiny_skia::PathBuilder,
    pub(super) layers: Vec<Option<cg_bitmap_context::TransparencyLayer>>,
}
impl HostObject for CGContextHostObject {}

pub(super) enum CGContextSubclass {
    CGBitmapContext(cg_bitmap_context::CGBitmapContextData),
}

pub type CGContextRef = CFTypeRef;

pub fn CGContextRelease(env: &mut Environment, c: CGContextRef) {
    if !c.is_null() {
        CFRelease(env, c);
    }
}
pub fn CGContextRetain(env: &mut Environment, c: CGContextRef) -> CGContextRef {
    if !c.is_null() {
        CFRetain(env, c)
    } else {
        c
    }
}

fn CGContextSetBlendMode(env: &mut Environment, context: CGContextRef, blend_mode: CGBlendMode) {
    if context.is_null() {
        return;
    }
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .blend_mode = blend_mode;
}

fn CGContextSetAlpha(env: &mut Environment, context: CGContextRef, alpha: CGFloat) {
    if !context.is_null() && alpha.is_finite() {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .paint
            .alpha = alpha.clamp(0., 1.);
    }
}

fn CGContextSetFillColorSpace(
    env: &mut Environment,
    context: CGContextRef,
    space: CGColorSpaceRef,
) {
    if context.is_null() || space.is_null() {
        return;
    }
    let model = CGColorSpaceGetModel(env, space);
    if matches!(model, kCGColorSpaceModelMonochrome | kCGColorSpaceModelRGB) {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .paint
            .fill_gray = model == kCGColorSpaceModelMonochrome;
    }
}

fn CGContextSetStrokeColorSpace(
    env: &mut Environment,
    context: CGContextRef,
    space: CGColorSpaceRef,
) {
    if context.is_null() || space.is_null() {
        return;
    }
    let model = CGColorSpaceGetModel(env, space);
    if matches!(model, kCGColorSpaceModelMonochrome | kCGColorSpaceModelRGB) {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .paint
            .stroke_gray = model == kCGColorSpaceModelMonochrome;
    }
}

fn components(env: &Environment, ptr: ConstPtr<CGFloat>, gray: bool) -> cg_path::Color {
    let first = env.mem.read(ptr);
    if gray {
        (first, first, first, env.mem.read(ptr + 1))
    } else {
        (
            first,
            env.mem.read(ptr + 1),
            env.mem.read(ptr + 2),
            env.mem.read(ptr + 3),
        )
    }
}

fn CGContextSetFillColor(env: &mut Environment, context: CGContextRef, ptr: ConstPtr<CGFloat>) {
    if context.is_null() || ptr.is_null() {
        return;
    }
    let gray = env
        .objc
        .borrow::<CGContextHostObject>(context)
        .paint
        .fill_gray;
    let rgba = components(env, ptr, gray);
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.fill_pattern = None;
    state.rgb_fill_color = rgba;
}

fn CGContextSetStrokeColor(env: &mut Environment, context: CGContextRef, ptr: ConstPtr<CGFloat>) {
    if context.is_null() || ptr.is_null() {
        return;
    }
    let gray = env
        .objc
        .borrow::<CGContextHostObject>(context)
        .paint
        .stroke_gray;
    let rgba = components(env, ptr, gray);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .paint
        .stroke_color = rgba;
}

pub fn CGContextSetFillColorWithColor(
    env: &mut Environment,
    context: CGContextRef,
    color: CGColorRef,
) {
    if context.is_null() || color.is_null() {
        return;
    }
    let pattern = cg_color::image_pattern(&env.objc, color);
    let rgba = cg_color::to_rgba(&env.objc, color);
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.rgb_fill_color = rgba;
    state.fill_pattern = pattern;
}

pub fn CGContextSetRGBFillColor(
    env: &mut Environment,
    context: CGContextRef,
    red: CGFloat,
    green: CGFloat,
    blue: CGFloat,
    alpha: CGFloat,
) {
    if context.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.paint.fill_gray = false;
    state.rgb_fill_color = (red, green, blue, alpha);
    state.fill_pattern = None;
}

fn CGContextSetGrayFillColor(
    env: &mut Environment,
    context: CGContextRef,
    gray: CGFloat,
    alpha: CGFloat,
) {
    if context.is_null() {
        return;
    }
    CGContextSetRGBFillColor(env, context, gray, gray, gray, alpha);
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .paint
        .fill_gray = true;
}

fn CGContextSetGrayStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    gray: CGFloat,
    alpha: CGFloat,
) {
    if context.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.paint.stroke_gray = true;
    state.paint.stroke_color = (gray, gray, gray, alpha);
}

pub fn CGContextSetStrokeColorWithColor(
    env: &mut Environment,
    context: CGContextRef,
    color: CGColorRef,
) {
    if !context.is_null() && !color.is_null() {
        let (r, g, b, a) = cg_color::to_rgba(&env.objc, color);
        CGContextSetRGBStrokeColor(env, context, r, g, b, a);
    }
}

fn CGContextSetRGBStrokeColor(
    env: &mut Environment,
    context: CGContextRef,
    r: CGFloat,
    g: CGFloat,
    b: CGFloat,
    a: CGFloat,
) {
    if context.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.paint.stroke_gray = false;
    state.paint.stroke_color = (r, g, b, a);
}

fn CGContextSetShadowWithColor(
    _env: &mut Environment,
    context: CGContextRef,
    offset: CGSize,
    blur: CGFloat,
    color: CGColorRef,
) {
    log!(
        "TODO: CGContextSetShadowWithColor({:?}, {}, {}, {:?})",
        context,
        offset,
        blur,
        color
    );
}

pub fn CGContextFillRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    if context.is_null() {
        return;
    }
    cg_bitmap_context::fill_rect(env, context, rect, /* clear: */ false);
}

/// UIKit's rectangle helpers operate independently of the current path and
/// leave the original blend mode and paint in place after drawing.
pub(crate) fn draw_ui_rects(
    env: &mut Environment,
    context: CGContextRef,
    rects: &[CGRect],
    mode: CGBlendMode,
    use_stroke: bool,
) {
    if context.is_null() { return; }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    let saved_mode = std::mem::replace(&mut state.blend_mode, mode);
    let paint = if use_stroke {
        let saved = (state.rgb_fill_color, state.fill_pattern.take());
        state.rgb_fill_color = state.paint.stroke_color;
        Some(saved)
    } else { None };
    for &rect in rects {
        CGContextFillRect(env, context, rect);
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.blend_mode = saved_mode;
    if let Some((color, pattern)) = paint {
        state.rgb_fill_color = color;
        state.fill_pattern = pattern;
    }
}

pub(crate) fn clip_ui_rect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    cg_path::CGContextClipToRect(env, context, rect);
}

pub fn CGContextClearRect(env: &mut Environment, context: CGContextRef, rect: CGRect) {
    if context.is_null() {
        return;
    }
    cg_bitmap_context::fill_rect(env, context, rect, /* clear: */ true);
}

pub fn CGContextConcatCTM(
    env: &mut Environment,
    context: CGContextRef,
    transform: CGAffineTransform,
) {
    if context.is_null() {
        return;
    }
    log_dbg!("CGContextConcatCTM({:?})", transform);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = transform.concat(host_obj.transform);
}
pub fn CGContextGetCTM(env: &mut Environment, context: CGContextRef) -> CGAffineTransform {
    if context.is_null() {
        return CGAffineTransformIdentity;
    }
    let res = env.objc.borrow::<CGContextHostObject>(context).transform;
    log_dbg!("CGContextGetCTM() => {:?}", res);
    res
}
pub fn CGContextRotateCTM(env: &mut Environment, context: CGContextRef, angle: CGFloat) {
    if context.is_null() {
        return;
    }
    log_dbg!("CGContextRotateCTM({:?})", angle);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.rotate(angle);
}
pub fn CGContextScaleCTM(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    if context.is_null() {
        return;
    }
    log_dbg!("CGContextScaleCTM({:?})", (x, y));
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.scale(x, y);
}
pub fn CGContextTranslateCTM(
    env: &mut Environment,
    context: CGContextRef,
    tx: CGFloat,
    ty: CGFloat,
) {
    if context.is_null() {
        return;
    }
    log_dbg!("CGContextTranslateCTM({:?})", (tx, ty));
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.transform = host_obj.transform.translate(tx, ty);
}

/// Draw with UIKit's per-call opacity and blend mode. Only these two
/// parameters change, so the current path and clip are left untouched.
pub(crate) fn draw_ui_image(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    image: CGImageRef,
    mode: CGBlendMode,
    alpha: CGFloat,
) {
    if context.is_null() || !alpha.is_finite() { return; }
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    let saved_mode = std::mem::replace(&mut state.blend_mode, mode);
    let saved_alpha = state.paint.alpha;
    state.paint.alpha *= alpha.clamp(0., 1.);
    CGContextDrawImage(env, context, rect, image);
    let state = env.objc.borrow_mut::<CGContextHostObject>(context);
    state.paint.alpha = saved_alpha;
    state.blend_mode = saved_mode;
}

pub fn CGContextDrawImage(
    env: &mut Environment,
    context: CGContextRef,
    rect: CGRect,
    image: CGImageRef,
) {
    if !context.is_null() && !image.is_null() && rect.size.width != 0.0 && rect.size.height != 0.0 {
        cg_bitmap_context::draw_image(env, context, rect, image);
    }
}

fn CGContextSaveGState(env: &mut Environment, context: CGContextRef) {
    if context.is_null() {
        return;
    }
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    host_obj.state_stack.push((
        host_obj.rgb_fill_color,
        host_obj.transform,
        host_obj.font,
        host_obj.font_size,
        host_obj.blend_mode,
        host_obj.should_antialias,
        host_obj.fill_pattern.clone(),
        host_obj.text_style,
        host_obj.paint.clone(),
    ));
    CGFontRetain(env, env.objc.borrow::<CGContextHostObject>(context).font);
}

fn CGContextRestoreGState(env: &mut Environment, context: CGContextRef) {
    if context.is_null() {
        return;
    }
    if env
        .objc
        .borrow::<CGContextHostObject>(context)
        .state_stack
        .is_empty()
    {
        return;
    }
    // We need to release _old_ font, there are 2 cases:
    // - font hasn't been set between save/restore -> this release corresponds
    // the font retain from save
    // - font has been set between save/restore -> we need to release old font
    // retained on the set
    CGFontRelease(env, env.objc.borrow::<CGContextHostObject>(context).font);
    let host_obj = env.objc.borrow_mut::<CGContextHostObject>(context);
    let state = host_obj.state_stack.pop().unwrap();
    host_obj.rgb_fill_color = state.0;
    host_obj.transform = state.1;
    host_obj.font = state.2;
    host_obj.font_size = state.3;
    host_obj.blend_mode = state.4;
    host_obj.should_antialias = state.5;
    host_obj.fill_pattern = state.6;
    host_obj.text_style = state.7;
    host_obj.paint = state.8;
}

fn CGContextSetInterpolationQuality(
    _env: &mut Environment,
    context: CGContextRef,
    quality: CGInterpolationQuality,
) {
    log!(
        "TODO: CGContextSetInterpolationQuality({:?}, {:?})",
        context,
        quality
    );
}
fn CGContextSetAllowsAntialiasing(env: &mut Environment, context: CGContextRef, allow: bool) {
    if context.is_null() {
        return;
    }
    // The context-wide switch is independent of the saved graphics state.
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .allows_antialiasing = allow;
}

fn CGContextSetShouldAntialias(env: &mut Environment, context: CGContextRef, should: bool) {
    if context.is_null() {
        return;
    }
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .should_antialias = should;
}

fn CGContextSetShouldSmoothFonts(_env: &mut Environment, context: CGContextRef, should: bool) {
    log!(
        "TODO: CGContextSetShouldSmoothFonts({:?}, {})",
        context,
        should
    );
}

fn CGContextSetFont(env: &mut Environment, context: CGContextRef, font: CGFontRef) {
    if context.is_null() {
        return;
    }
    CGFontRetain(env, font);
    let old_font = env.objc.borrow_mut::<CGContextHostObject>(context).font;
    CGFontRelease(env, old_font);
    env.objc.borrow_mut::<CGContextHostObject>(context).font = font;
}

fn CGContextSetFontSize(env: &mut Environment, context: CGContextRef, size: CGFloat) {
    if context.is_null() {
        return;
    }
    env.objc
        .borrow_mut::<CGContextHostObject>(context)
        .font_size = size;
}

fn CGContextSetTextDrawingMode(
    env: &mut Environment,
    context: CGContextRef,
    mode: CGTextDrawingMode,
) {
    if !context.is_null() && (0..=7).contains(&mode) {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .text_style
            .mode = mode;
    }
}
fn CGContextSetCharacterSpacing(env: &mut Environment, context: CGContextRef, spacing: CGFloat) {
    if !context.is_null() && spacing.is_finite() {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .text_style
            .spacing = spacing;
    }
}

fn CGContextSetTextMatrix(
    env: &mut Environment,
    context: CGContextRef,
    transform: CGAffineTransform,
) {
    if !context.is_null() {
        env.objc
            .borrow_mut::<CGContextHostObject>(context)
            .text_transform = transform;
    }
}
fn CGContextGetTextMatrix(env: &mut Environment, context: CGContextRef) -> CGAffineTransform {
    if context.is_null() {
        return CGAffineTransformIdentity;
    }
    env.objc
        .borrow::<CGContextHostObject>(context)
        .text_transform
}
fn CGContextSetTextPosition(env: &mut Environment, context: CGContextRef, x: CGFloat, y: CGFloat) {
    if context.is_null() {
        return;
    }
    let transform = &mut env
        .objc
        .borrow_mut::<CGContextHostObject>(context)
        .text_transform;
    transform.tx = x;
    transform.ty = y;
}
fn CGContextGetTextPosition(env: &mut Environment, context: CGContextRef) -> CGPoint {
    let transform = CGContextGetTextMatrix(env, context);
    CGPoint {
        x: transform.tx,
        y: transform.ty,
    }
}

fn CGContextShowGlyphsAtPoint(
    env: &mut Environment,
    context: CGContextRef,
    x: CGFloat,
    y: CGFloat,
    glyphs: ConstPtr<CGGlyph>,
    count: GuestUSize,
) {
    CGContextSetTextPosition(env, context, x, y);
    CGContextShowGlyphs(env, context, glyphs, count);
}

fn CGContextShowGlyphs(
    env: &mut Environment,
    context: CGContextRef,
    glyphs: ConstPtr<CGGlyph>,
    count: GuestUSize,
) {
    if context.is_null() || glyphs.is_null() || count == 0 {
        return;
    }
    let state = env.objc.borrow::<CGContextHostObject>(context);
    let (font, size, style) = (state.font, state.font_size, state.text_style);
    if font.is_null() || !size.is_finite() || size <= 0.0 {
        return;
    }
    let mut transform = state.text_transform;
    let origin = CGPoint {
        x: transform.tx,
        y: transform.ty,
    };
    transform.tx = 0.0;
    transform.ty = 0.0;
    let font = &env.objc.borrow::<CGFontHostObject>(font).font;
    let scale = size / f32::from(font.units_per_em());
    let mut pen = origin;
    // Chunking keeps temporary storage bounded even for long text runs.
    // The current position advances for spaces and invisible text as well.
    for start in (0..count).step_by(256) {
        let mut run = Vec::with_capacity(256);
        let mut width = 0.0;
        for index in start..count.min(start.saturating_add(256)) {
            let glyph = env.mem.read(glyphs + index);
            let Some(advance) = font.glyph_hor_advance(glyph) else {
                continue;
            };
            width += f32::from(advance) * scale + style.spacing;
            run.push(rusttype::GlyphId(glyph));
        }
        if style.mode != 3 && style.mode != 7 && !run.is_empty() {
            let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, context);
            let fill_color = drawer.rgb_fill_color();
            font.draw_glyphs(
                size,
                run,
                (pen.x, pen.y),
                transform,
                style.spacing,
                |glyph| uikit::ui_font::draw_font_glyph(&mut drawer, glyph, fill_color, None, None),
            );
        }
        let advance = transform.apply_to_size(CGSize { width, height: 0.0 });
        pen.x += advance.width;
        pen.y += advance.height;
    }
    CGContextSetTextPosition(env, context, pen.x, pen.y);
}

fn CGContextShowGlyphsAtPositions(
    env: &mut Environment,
    context: CGContextRef,
    glyphs: ConstPtr<CGGlyph>,
    positions: ConstPtr<CGPoint>,
    count: GuestUSize,
) {
    if context.is_null() || glyphs.is_null() || positions.is_null() {
        return;
    }
    let matrix = CGContextGetTextMatrix(env, context);
    for i in 0..count {
        let point = matrix.apply_to_point(env.mem.read(positions + i));
        CGContextShowGlyphsAtPoint(env, context, point.x, point.y, glyphs + i, 1);
    }
    CGContextSetTextMatrix(env, context, matrix);
}
fn CGContextShowGlyphsWithAdvances(
    env: &mut Environment,
    context: CGContextRef,
    glyphs: ConstPtr<CGGlyph>,
    advances: ConstPtr<CGSize>,
    count: GuestUSize,
) {
    if context.is_null() || glyphs.is_null() || advances.is_null() {
        return;
    }
    let matrix = CGContextGetTextMatrix(env, context);
    let mut pen = CGPoint {
        x: matrix.tx,
        y: matrix.ty,
    };
    for i in 0..count {
        CGContextShowGlyphsAtPoint(env, context, pen.x, pen.y, glyphs + i, 1);
        let advance = matrix.apply_to_size(env.mem.read(advances + i));
        pen.x += advance.width;
        pen.y += advance.height;
    }
    CGContextSetTextPosition(env, context, pen.x, pen.y);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGContextRetain(_)),
    export_c_func!(CGContextRelease(_)),
    export_c_func!(CGContextSetBlendMode(_, _)),
    export_c_func!(CGContextSetFillColorSpace(_, _)),
    export_c_func!(CGContextSetFillColorWithColor(_, _)),
    export_c_func!(CGContextSetRGBFillColor(_, _, _, _, _)),
    export_c_func!(CGContextSetGrayFillColor(_, _, _)),
    export_c_func!(CGContextSetGrayStrokeColor(_, _, _)),
    export_c_func!(CGContextSetStrokeColorWithColor(_, _)),
    export_c_func!(CGContextSetRGBStrokeColor(_, _, _, _, _)),
    export_c_func!(CGContextSetShadowWithColor(_, _, _, _)),
    export_c_func!(CGContextFillRect(_, _)),
    export_c_func!(CGContextClearRect(_, _)),
    export_c_func!(CGContextSetAlpha(_, _)),
    export_c_func!(CGContextSetFillColor(_, _)),
    export_c_func!(CGContextSetStrokeColor(_, _)),
    export_c_func!(CGContextSetStrokeColorSpace(_, _)),
    export_c_func!(CGContextConcatCTM(_, _)),
    export_c_func!(CGContextGetCTM(_)),
    export_c_func!(CGContextRotateCTM(_, _)),
    export_c_func!(CGContextScaleCTM(_, _, _)),
    export_c_func!(CGContextTranslateCTM(_, _, _)),
    export_c_func!(CGContextDrawImage(_, _, _)),
    export_c_func!(CGContextSaveGState(_)),
    export_c_func!(CGContextRestoreGState(_)),
    export_c_func!(CGContextSetInterpolationQuality(_, _)),
    export_c_func!(CGContextSetAllowsAntialiasing(_, _)),
    export_c_func!(CGContextSetShouldAntialias(_, _)),
    export_c_func!(CGContextSetShouldSmoothFonts(_, _)),
    export_c_func!(CGContextSetFont(_, _)),
    export_c_func!(CGContextSetFontSize(_, _)),
    export_c_func!(CGContextSetTextDrawingMode(_, _)),
    export_c_func!(CGContextSetCharacterSpacing(_, _)),
    export_c_func!(CGContextGetTextMatrix(_)),
    export_c_func!(CGContextSetTextMatrix(_, _)),
    export_c_func!(CGContextSetTextPosition(_, _, _)),
    export_c_func!(CGContextGetTextPosition(_)),
    export_c_func!(CGContextShowGlyphs(_, _, _)),
    export_c_func!(CGContextShowGlyphsWithAdvances(_, _, _, _)),
    export_c_func!(CGContextShowGlyphsAtPoint(_, _, _, _, _)),
    export_c_func!(CGContextShowGlyphsAtPositions(_, _, _, _)),
];
