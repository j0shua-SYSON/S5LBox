/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Quartz paths are transformed as they are added to the context. Rasterize
//! coverage separately, so the existing bitmap drawer handles pixel formats,
//! saved clipping, alpha and compositing exactly as it does for rects and text.
mod geometry;

use super::cg_affine_transform::{CGAffineTransform, CGAffineTransformIdentity};
use super::cg_bitmap_context::{
    CGBitmapContextDrawer, CGBitmapContextGetHeight, CGBitmapContextGetWidth,
};
use super::cg_color::{self, CGColorRef};
use super::cg_context::{CGContextHostObject, CGContextRef};
use super::{CGPoint, CGRect};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::mem::ConstPtr;
use crate::objc::{objc_classes, ClassExports, HostObject};
use crate::Environment;
use std::sync::Arc;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Path, PathBuilder, Point, Rect, Stroke, Transform,
};

type CGPathRef = CFTypeRef;
type MatrixPtr = ConstPtr<CGAffineTransform>;
pub(super) type Color = (f32, f32, f32, f32);

#[derive(Clone)]
pub(super) struct PaintState {
    pub alpha: f32,
    pub clip: Option<Arc<Mask>>,
    pub stroke_color: Color,
    pub stroke: Stroke,
    pub fill_gray: bool,
    pub stroke_gray: bool,
}
impl Default for PaintState {
    fn default() -> Self {
        Self {
            alpha: 1.,
            clip: None,
            stroke_color: (0., 0., 0., 1.),
            stroke: Stroke::default(),
            fill_gray: false,
            stroke_gray: false,
        }
    }
}

#[derive(Default)]
struct MutablePath(PathBuilder);
impl HostObject for MutablePath {}

pub const CLASSES: ClassExports = objc_classes! {
(env,this,_cmd);
@implementation _touchHLE_CGPath: NSObject
@end
};

fn matrix(m: CGAffineTransform) -> Transform {
    Transform::from_row(m.a, m.b, m.c, m.d, m.tx, m.ty)
}

fn CGPathCreateMutable(env: &mut Environment) -> CGPathRef {
    let class = env.objc.get_known_class("_touchHLE_CGPath", &mut env.mem);
    env.objc
        .alloc_object(class, Box::<MutablePath>::default(), &mut env.mem)
}
fn CGPathCreateCopy(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    if path.is_null() {
        return path;
    }
    let copy = env.objc.borrow::<MutablePath>(path).0.clone();
    let new = CGPathCreateMutable(env);
    env.objc.borrow_mut::<MutablePath>(new).0 = copy;
    new
}

fn CGPathAddPath(env: &mut Environment, dst: CGPathRef, m: MatrixPtr, src: CGPathRef) {
    if src.is_null() {
        return;
    }
    let path = env.objc.borrow::<MutablePath>(src).0.clone().finish();
    mutable(env, dst, m, |p, t| append(p, t, path));
}

fn CGPathContainsPoint(
    env: &mut Environment,
    path: CGPathRef,
    m: MatrixPtr,
    point: CGPoint,
    even_odd: bool,
) -> bool {
    if path.is_null() {
        return false;
    }
    // Quartz applies this transform to the query point, not the path.
    let pt = if m.is_null() {
        point
    } else {
        env.mem.read(m).apply_to_point(point)
    };
    if !pt.x.is_finite() || !pt.y.is_finite() {
        return false;
    }
    let Some(p) = env.objc.borrow::<MutablePath>(path).0.clone().finish() else {
        return false;
    };
    geometry::contains(&p, pt.x, pt.y, even_odd)
}

fn CGPathRetain(env: &mut Environment, path: CGPathRef) -> CGPathRef {
    if path.is_null() {
        path
    } else {
        CFRetain(env, path)
    }
}
fn CGPathRelease(env: &mut Environment, path: CGPathRef) {
    if !path.is_null() {
        CFRelease(env, path);
    }
}
fn CGPathIsEmpty(env: &mut Environment, path: CGPathRef) -> bool {
    path.is_null() || env.objc.borrow::<MutablePath>(path).0.is_empty()
}

fn mutable(
    env: &mut Environment,
    p: CGPathRef,
    m: MatrixPtr,
    f: impl FnOnce(&mut PathBuilder, Transform),
) {
    if p.is_null() {
        return;
    }
    let t = matrix(if m.is_null() {
        CGAffineTransformIdentity
    } else {
        env.mem.read(m)
    });
    f(&mut env.objc.borrow_mut::<MutablePath>(p).0, t)
}
fn current(env: &mut Environment, c: CGContextRef, f: impl FnOnce(&mut PathBuilder, Transform)) {
    if c.is_null() {
        return;
    }
    let state = env.objc.borrow_mut::<CGContextHostObject>(c);
    f(&mut state.path, matrix(state.transform));
}
fn append(path: &mut PathBuilder, t: Transform, other: Option<Path>) {
    if let Some(p) = other.and_then(|p| p.transform(t)) {
        path.push_path(&p);
    }
}
fn shape(rect: CGRect, oval: bool) -> Option<Path> {
    let x = rect.origin.x;
    let y = rect.origin.y;
    let w = rect.size.width;
    let h = rect.size.height;
    let bounds = Rect::from_xywh(x + w.min(0.), y + h.min(0.), w.abs(), h.abs())?;
    if oval {
        PathBuilder::from_oval(bounds)
    } else {
        Some(PathBuilder::from_rect(bounds))
    }
}
fn CGPathMoveToPoint(env: &mut Environment, p: CGPathRef, m: MatrixPtr, x: f32, y: f32) {
    mutable(env, p, m, |path, t| {
        let a = geometry::point(t, x, y);
        path.move_to(a.x, a.y);
    });
}
fn CGPathAddLineToPoint(env: &mut Environment, p: CGPathRef, m: MatrixPtr, x: f32, y: f32) {
    mutable(env, p, m, |path, t| {
        let a = geometry::point(t, x, y);
        path.line_to(a.x, a.y);
    });
}
fn CGPathAddRect(env: &mut Environment, p: CGPathRef, m: MatrixPtr, rect: CGRect) {
    mutable(env, p, m, |path, t| append(path, t, shape(rect, false)));
}
fn CGPathAddEllipseInRect(env: &mut Environment, p: CGPathRef, m: MatrixPtr, rect: CGRect) {
    mutable(env, p, m, |path, t| append(path, t, shape(rect, true)));
}
fn CGPathAddArc(
    env: &mut Environment,
    p: CGPathRef,
    m: MatrixPtr,
    x: f32,
    y: f32,
    r: f32,
    start: f32,
    end: f32,
    clockwise: bool,
) {
    mutable(env, p, m, |path, t| {
        geometry::arc(path, t, Point::from_xy(x, y), r, start, end, clockwise)
    });
}
fn CGPathAddArcToPoint(
    env: &mut Environment,
    p: CGPathRef,
    m: MatrixPtr,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    r: f32,
) {
    mutable(env, p, m, |path, t| {
        geometry::arc_to(path, t, Point::from_xy(x, y), Point::from_xy(u, v), r)
    });
}
fn CGPathCloseSubpath(env: &mut Environment, p: CGPathRef) {
    if !p.is_null() {
        env.objc.borrow_mut::<MutablePath>(p).0.close();
    }
}

fn CGContextBeginPath(env: &mut Environment, c: CGContextRef) {
    current(env, c, |p, _| p.clear());
}
fn CGContextClosePath(env: &mut Environment, c: CGContextRef) {
    current(env, c, |p, _| p.close());
}
fn CGContextIsPathEmpty(env: &mut Environment, c: CGContextRef) -> bool {
    c.is_null() || env.objc.borrow::<CGContextHostObject>(c).path.is_empty()
}
fn CGContextAddPath(env: &mut Environment, c: CGContextRef, p: CGPathRef) {
    if p.is_null() {
        return;
    }
    let path = env.objc.borrow::<MutablePath>(p).0.clone().finish();
    current(env, c, |p, t| append(p, t, path));
}
fn CGContextMoveToPoint(env: &mut Environment, c: CGContextRef, x: f32, y: f32) {
    current(env, c, |p, t| {
        let a = geometry::point(t, x, y);
        p.move_to(a.x, a.y);
    });
}
fn CGContextAddLineToPoint(env: &mut Environment, c: CGContextRef, x: f32, y: f32) {
    current(env, c, |p, t| {
        let a = geometry::point(t, x, y);
        p.line_to(a.x, a.y);
    });
}
fn CGContextAddQuadCurveToPoint(
    env: &mut Environment,
    c: CGContextRef,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
) {
    current(env, c, |p, t| {
        let a = geometry::point(t, x, y);
        let b = geometry::point(t, u, v);
        p.quad_to(a.x, a.y, b.x, b.y);
    });
}
fn CGContextAddCurveToPoint(
    env: &mut Environment,
    c: CGContextRef,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    a: f32,
    b: f32,
) {
    current(env, c, |p, t| {
        let v1 = geometry::point(t, x, y);
        let v2 = geometry::point(t, u, v);
        let v3 = geometry::point(t, a, b);
        p.cubic_to(v1.x, v1.y, v2.x, v2.y, v3.x, v3.y);
    });
}
fn CGContextAddRect(env: &mut Environment, c: CGContextRef, r: CGRect) {
    current(env, c, |p, t| append(p, t, shape(r, false)));
}
fn CGContextAddRects(env: &mut Environment, c: CGContextRef, rects: ConstPtr<CGRect>, count: u32) {
    if !rects.is_null() {
        for i in 0..count {
            let r = env.mem.read(rects + i);
            CGContextAddRect(env, c, r);
        }
    }
}
fn CGContextAddEllipseInRect(env: &mut Environment, c: CGContextRef, r: CGRect) {
    current(env, c, |p, t| append(p, t, shape(r, true)));
}
fn CGContextAddArc(
    env: &mut Environment,
    c: CGContextRef,
    x: f32,
    y: f32,
    r: f32,
    start: f32,
    end: f32,
    clockwise: i32,
) {
    current(env, c, |p, t| {
        geometry::arc(p, t, Point::from_xy(x, y), r, start, end, clockwise != 0)
    });
}
fn CGContextAddArcToPoint(
    env: &mut Environment,
    c: CGContextRef,
    x: f32,
    y: f32,
    u: f32,
    v: f32,
    r: f32,
) {
    current(env, c, |p, t| {
        geometry::arc_to(p, t, Point::from_xy(x, y), Point::from_xy(u, v), r)
    });
}
fn CGContextSetLineWidth(env: &mut Environment, c: CGContextRef, width: f32) {
    if !c.is_null() && width >= 0. && width.is_finite() {
        env.objc
            .borrow_mut::<CGContextHostObject>(c)
            .paint
            .stroke
            .width = width;
    }
}
fn CGContextSetLineDash(
    env: &mut Environment,
    c: CGContextRef,
    phase: f32,
    lengths: ConstPtr<f32>,
    count: u32,
) {
    if c.is_null() || count > 65536 || (count != 0 && lengths.is_null()) {
        return;
    }
    let dash = if count == 0 {
        None
    } else {
        let mut parts: Vec<_> = (0..count).map(|i| env.mem.read(lengths + i)).collect();
        if count % 2 == 1 {
            parts.extend_from_within(..);
        }
        let Some(dash) = tiny_skia::StrokeDash::new(parts, phase) else {
            return;
        };
        Some(dash)
    };
    env.objc
        .borrow_mut::<CGContextHostObject>(c)
        .paint
        .stroke
        .dash = dash;
}

fn CGContextSetLineCap(env: &mut Environment, c: CGContextRef, cap: i32) {
    if !c.is_null() {
        env.objc
            .borrow_mut::<CGContextHostObject>(c)
            .paint
            .stroke
            .line_cap = match cap {
            1 => LineCap::Round,
            2 => LineCap::Square,
            _ => LineCap::Butt,
        };
    }
}
fn CGContextSetLineJoin(env: &mut Environment, c: CGContextRef, join: i32) {
    if !c.is_null() {
        env.objc
            .borrow_mut::<CGContextHostObject>(c)
            .paint
            .stroke
            .line_join = match join {
            1 => LineJoin::Round,
            2 => LineJoin::Bevel,
            _ => LineJoin::Miter,
        };
    }
}
fn CGContextSetStrokeColorWithColor(env: &mut Environment, c: CGContextRef, color: CGColorRef) {
    if !c.is_null() && !color.is_null() {
        let rgba = cg_color::to_rgba(&env.objc, color);
        env.objc
            .borrow_mut::<CGContextHostObject>(c)
            .paint
            .stroke_color = rgba;
    }
}

// A mask has one byte per device pixel. Keep the saved clip immutable so
// restoring a graphics state also restores the exact earlier intersection.
fn mask(
    env: &mut Environment,
    c: CGContextRef,
    path: Option<&Path>,
    rule: FillRule,
) -> Option<Mask> {
    let (w, h) = (
        CGBitmapContextGetWidth(env, c),
        CGBitmapContextGetHeight(env, c),
    );
    if w.checked_mul(h)? > 64 * 1024 * 1024 {
        return None;
    }
    let mut m = Mask::new(w, h)?;
    if let Some(p) = path {
        let state = env.objc.borrow::<CGContextHostObject>(c);
        m.fill_path(
            p,
            rule,
            state.allows_antialiasing && state.should_antialias,
            Transform::identity(),
        );
    }
    Some(m)
}
fn paint(
    env: &mut Environment,
    c: CGContextRef,
    path: &Path,
    rule: FillRule,
    stroke: Option<Color>,
) {
    let Some(m) = mask(env, c, Some(path), rule) else {
        return;
    };
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, c);
    let color = if let Some(color) = stroke {
        drawer.color(color)
    } else {
        drawer.rgb_fill_color()
    };
    for (y, row) in m.data().chunks_exact(m.width() as usize).enumerate() {
        for (x, &a) in row.iter().enumerate() {
            if a != 0 {
                drawer.cover((x as i32, y as i32), color, a as f32 / 255.);
            }
        }
    }
}
fn draw(env: &mut Environment, c: CGContextRef, path: Option<Path>, mode: i32) {
    let Some(path) = path else {
        return;
    };
    if matches!(mode, 0 | 1 | 3 | 4) {
        let rule = if matches!(mode, 1 | 4) {
            FillRule::EvenOdd
        } else {
            FillRule::Winding
        };
        paint(env, c, &path, rule, None);
    }
    if matches!(mode, 2..=4) {
        let s = env.objc.borrow::<CGContextHostObject>(c);
        let t = s.transform;
        let color = s.paint.stroke_color;
        let stroke = s.paint.stroke.clone();
        // The current path is in device space. Stroke in user space when
        // possible so an anisotropic CTM does not give every edge one width.
        let scale = t.a.hypot(t.b).max(t.c.hypot(t.d)).max(1.);
        let outline = geometry::stroked(path, stroke, matrix(t), scale);
        if let Some(p) = outline {
            paint(env, c, &p, FillRule::Winding, Some(color));
        }
    }
}
fn take_path(env: &mut Environment, c: CGContextRef) -> Option<Path> {
    if c.is_null() {
        return None;
    }
    std::mem::take(&mut env.objc.borrow_mut::<CGContextHostObject>(c).path).finish()
}
fn CGContextDrawPath(env: &mut Environment, c: CGContextRef, mode: i32) {
    let p = take_path(env, c);
    draw(env, c, p, mode);
}
fn CGContextFillPath(env: &mut Environment, c: CGContextRef) {
    CGContextDrawPath(env, c, 0)
}
fn CGContextEOFillPath(env: &mut Environment, c: CGContextRef) {
    CGContextDrawPath(env, c, 1)
}
fn CGContextStrokePath(env: &mut Environment, c: CGContextRef) {
    CGContextDrawPath(env, c, 2)
}

fn draw_shape(env: &mut Environment, c: CGContextRef, rect: CGRect, oval: bool, mode: i32) {
    if c.is_null() {
        return;
    }
    let t = matrix(env.objc.borrow::<CGContextHostObject>(c).transform);
    draw(env, c, shape(rect, oval).and_then(|p| p.transform(t)), mode)
}
fn CGContextFillEllipseInRect(env: &mut Environment, c: CGContextRef, rect: CGRect) {
    draw_shape(env, c, rect, true, 0);
}
fn CGContextStrokeEllipseInRect(env: &mut Environment, c: CGContextRef, rect: CGRect) {
    draw_shape(env, c, rect, true, 2);
}
fn CGContextStrokeRect(env: &mut Environment, c: CGContextRef, rect: CGRect) {
    draw_shape(env, c, rect, false, 2);
}
fn CGContextStrokeLineSegments(
    env: &mut Environment,
    c: CGContextRef,
    points: ConstPtr<CGPoint>,
    count: u32,
) {
    if c.is_null() || points.is_null() {
        return;
    }
    let t = matrix(env.objc.borrow::<CGContextHostObject>(c).transform);
    let mut path = PathBuilder::new();
    for i in 0..count / 2 {
        let a = env.mem.read(points + i * 2);
        let b = env.mem.read(points + i * 2 + 1);
        path.move_to(a.x, a.y);
        path.line_to(b.x, b.y);
    }
    draw(env, c, path.finish().and_then(|p| p.transform(t)), 2);
}

fn clip(env: &mut Environment, c: CGContextRef, path: Option<Path>, rule: FillRule) {
    if c.is_null() {
        return;
    }
    let Some(new) = mask(env, c, path.as_ref(), rule) else {
        return;
    };
    intersect_clip(env, c, new);
}

fn CGContextClipToMask(
    env: &mut Environment,
    c: CGContextRef,
    rect: CGRect,
    image: super::cg_image::CGImageRef,
) {
    if c.is_null() || image.is_null() {
        return;
    }
    let Some(mut result) = mask(env, c, None, FillRule::Winding) else {
        return;
    };
    // Mask creation already inverts the samples and applies its decode
    // array. Ordinary monochrome images carry positive coverage in red.
    let channel = if super::cg_image::CGImageIsMask(env, image) {
        3
    } else {
        0
    };
    let source = super::cg_image::borrow_image(&env.objc, image);
    let (w, h) = source.dimensions();
    if w > 0 && h > 0 {
        let stride = result.width() as usize;
        let drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, c);
        for ((x, y), (u, v)) in drawer.iter_transformed_pixels(rect) {
            let row = h - 1 - ((v * h as f32) as u32).min(h - 1);
            let col = ((u * w as f32) as u32).min(w - 1);
            result.data_mut()[y as usize * stride + x as usize] =
                source.pixels()[((row * w + col) as usize) * 4 + channel];
        }
    }
    intersect_clip(env, c, result);
}

fn intersect_clip(env: &mut Environment, c: CGContextRef, mut new: Mask) {
    let state = env.objc.borrow_mut::<CGContextHostObject>(c);
    if let Some(previous) = &state.paint.clip {
        for (dst, &src) in new.data_mut().iter_mut().zip(previous.data()) {
            *dst = ((*dst as u16 * src as u16 + 127) / 255) as u8;
        }
    }
    state.paint.clip = Some(Arc::new(new));
}
fn CGContextClip(env: &mut Environment, c: CGContextRef) {
    let p = take_path(env, c);
    clip(env, c, p, FillRule::Winding);
}
fn CGContextEOClip(env: &mut Environment, c: CGContextRef) {
    let p = take_path(env, c);
    clip(env, c, p, FillRule::EvenOdd);
}
fn CGContextClipToRect(env: &mut Environment, c: CGContextRef, rect: CGRect) {
    if c.is_null() {
        return;
    }
    let t = env.objc.borrow::<CGContextHostObject>(c).transform;
    if t.is_identity()
        && rect.origin.x == 0.
        && rect.origin.y == 0.
        && rect.size.width == CGBitmapContextGetWidth(env, c) as f32
        && rect.size.height == CGBitmapContextGetHeight(env, c) as f32
    {
        return;
    }
    let path = shape(rect, false).and_then(|p| p.transform(matrix(t)));
    clip(env, c, path, FillRule::Winding);
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGPathCreateMutable()),
    export_c_func!(CGPathCreateCopy(_)),
    export_c_func!(CGPathAddPath(_, _, _)),
    export_c_func!(CGPathContainsPoint(_, _, _, _)),
    export_c_func!(CGPathRetain(_)),
    export_c_func!(CGPathRelease(_)),
    export_c_func!(CGPathIsEmpty(_)),
    export_c_func!(CGPathMoveToPoint(_, _, _, _)),
    export_c_func!(CGPathAddLineToPoint(_, _, _, _)),
    export_c_func!(CGPathAddRect(_, _, _)),
    export_c_func!(CGPathAddEllipseInRect(_, _, _)),
    export_c_func!(CGPathAddArc(_, _, _, _, _, _, _, _)),
    export_c_func!(CGPathAddArcToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGPathCloseSubpath(_)),
    export_c_func!(CGContextBeginPath(_)),
    export_c_func!(CGContextClosePath(_)),
    export_c_func!(CGContextIsPathEmpty(_)),
    export_c_func!(CGContextAddPath(_, _)),
    export_c_func!(CGContextMoveToPoint(_, _, _)),
    export_c_func!(CGContextAddLineToPoint(_, _, _)),
    export_c_func!(CGContextAddQuadCurveToPoint(_, _, _, _, _)),
    export_c_func!(CGContextAddCurveToPoint(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddRect(_, _)),
    export_c_func!(CGContextAddRects(_, _, _)),
    export_c_func!(CGContextAddEllipseInRect(_, _)),
    export_c_func!(CGContextAddArc(_, _, _, _, _, _, _)),
    export_c_func!(CGContextAddArcToPoint(_, _, _, _, _, _)),
    export_c_func!(CGContextSetLineWidth(_, _)),
    export_c_func!(CGContextSetLineDash(_, _, _, _)),
    export_c_func!(CGContextSetLineCap(_, _)),
    export_c_func!(CGContextSetLineJoin(_, _)),
    export_c_func!(CGContextSetStrokeColorWithColor(_, _)),
    export_c_func!(CGContextDrawPath(_, _)),
    export_c_func!(CGContextFillPath(_)),
    export_c_func!(CGContextEOFillPath(_)),
    export_c_func!(CGContextStrokePath(_)),
    export_c_func!(CGContextFillEllipseInRect(_, _)),
    export_c_func!(CGContextStrokeEllipseInRect(_, _)),
    export_c_func!(CGContextStrokeRect(_, _)),
    export_c_func!(CGContextStrokeLineSegments(_, _, _)),
    export_c_func!(CGContextClip(_)),
    export_c_func!(CGContextClipToMask(_, _, _)),
    export_c_func!(CGContextEOClip(_)),
    export_c_func!(CGContextClipToRect(_, _)),
];
