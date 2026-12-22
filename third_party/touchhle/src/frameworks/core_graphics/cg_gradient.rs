/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! RGB and gray Quartz gradients in bitmap contexts.
use super::cg_bitmap_context::CGBitmapContextDrawer;
use super::cg_color;
use super::cg_color_space::{
    kCGColorSpaceModelMonochrome, kCGColorSpaceModelRGB, CGColorSpaceGetModel, CGColorSpaceRef,
};
use super::cg_context::{CGContextHostObject, CGContextRef};
use super::cg_path::Color;
use super::CGPoint;
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::mem::ConstPtr;
use crate::objc::{id, msg, nil, objc_classes, ClassExports, HostObject};
use crate::Environment;

type CGGradientRef = CFTypeRef;
pub const CLASSES: ClassExports = objc_classes! {
    (env, this, _cmd);
    @implementation _touchHLE_CGGradient: NSObject
    @end
};

struct Gradient(Vec<(f32, Color)>);
impl HostObject for Gradient {}

impl Gradient {
    fn at(&self, t: f32, options: u32) -> Option<Color> {
        if !t.is_finite() || (t < 0. && options & 1 == 0) || (t > 1. && options & 2 == 0) {
            return None;
        }
        // Coincident stops form a hard edge. Pick the last stop at the edge.
        let i = self.0.partition_point(|s| s.0 <= t);
        if i == 0 {
            return Some(self.0[0].1);
        }
        let (x, a) = self.0[i - 1];
        let Some(&(y, b)) = self.0.get(i) else {
            return Some(a);
        };
        let f = (t - x) / (y - x);
        let mix = |a: f32, b: f32| a + (b - a) * f;
        Some((mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3)))
    }
}

fn create(
    env: &mut Environment,
    count: u32,
    locations: ConstPtr<f32>,
    mut color: impl FnMut(&mut Environment, u32) -> Option<Color>,
) -> CGGradientRef {
    if !(1..=65536).contains(&count) {
        return nil;
    }
    let mut stops = Vec::with_capacity(count as usize);
    let mut last = 0.;
    for i in 0..count {
        let loc = if locations.is_null() {
            i as f32 / (count - 1).max(1) as f32
        } else {
            env.mem.read(locations + i)
        };
        if !(last..=1.).contains(&loc) {
            return nil;
        }
        let Some(rgba) = color(env, i) else {
            return nil;
        };
        if ![rgba.0, rgba.1, rgba.2, rgba.3]
            .iter()
            .all(|x| x.is_finite())
        {
            return nil;
        }
        stops.push((loc, rgba));
        last = loc;
    }
    let class = env
        .objc
        .get_known_class("_touchHLE_CGGradient", &mut env.mem);
    env.objc
        .alloc_object(class, Box::new(Gradient(stops)), &mut env.mem)
}

fn CGGradientCreateWithColorComponents(
    env: &mut Environment,
    space: CGColorSpaceRef,
    components: ConstPtr<f32>,
    locations: ConstPtr<f32>,
    count: u32,
) -> CGGradientRef {
    if space == nil || components.is_null() {
        return nil;
    }
    let gray = match CGColorSpaceGetModel(env, space) {
        kCGColorSpaceModelMonochrome => true,
        kCGColorSpaceModelRGB => false,
        _ => return nil,
    };
    create(env, count, locations, |env, i| {
        let p = components + i * if gray { 2 } else { 4 };
        let value = env.mem.read(p);
        Some(if gray {
            (value, value, value, env.mem.read(p + 1))
        } else {
            (
                value,
                env.mem.read(p + 1),
                env.mem.read(p + 2),
                env.mem.read(p + 3),
            )
        })
    })
}

fn CGGradientCreateWithColors(
    env: &mut Environment,
    space: CGColorSpaceRef,
    colors: id,
    locations: ConstPtr<f32>,
) -> CGGradientRef {
    if colors == nil
        || (space != nil
            && !matches!(
                CGColorSpaceGetModel(env, space),
                kCGColorSpaceModelMonochrome | kCGColorSpaceModelRGB
            ))
    {
        return nil;
    }
    let count: u32 = msg![env; colors count];
    create(env, count, locations, |env, i| {
        let c: id = msg![env; colors objectAtIndex:i];
        if c == nil || cg_color::image_pattern(&env.objc, c).is_some() {
            return None;
        }
        Some(cg_color::to_rgba(&env.objc, c))
    })
}

fn CGGradientRetain(env: &mut Environment, gradient: CGGradientRef) -> CGGradientRef {
    if gradient == nil {
        nil
    } else {
        CFRetain(env, gradient)
    }
}
fn CGGradientRelease(env: &mut Environment, gradient: CGGradientRef) {
    if gradient != nil {
        CFRelease(env, gradient);
    }
}

fn CGContextDrawLinearGradient(
    env: &mut Environment,
    c: CGContextRef,
    g: CGGradientRef,
    start: CGPoint,
    end: CGPoint,
    options: u32,
) {
    if c == nil || g == nil {
        return;
    }
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let len = dx * dx + dy * dy;
    if len == 0. || !len.is_finite() {
        return;
    }
    // Project pixel centers back onto the axis in user space. Inverting
    // the CTM once handles rotations, shears and nonuniform scale.
    let t = env.objc.borrow::<CGContextHostObject>(c).transform;
    let det = t.a * t.d - t.b * t.c;
    if det == 0. || !det.is_finite() {
        return;
    }
    let inv = t.invert();
    let x_step = (inv.a * dx + inv.b * dy) / len;
    let y_step = (inv.c * dx + inv.d * dy) / len;
    let origin = ((inv.tx - start.x) * dx + (inv.ty - start.y) * dy) / len;
    let gradient = env.objc.borrow::<Gradient>(g);
    let mut drawer = CGBitmapContextDrawer::new(&env.objc, &mut env.mem, c);
    for y in 0..drawer.height() {
        let row = origin + (y as f32 + 0.5) * y_step;
        for x in 0..drawer.width() {
            if let Some(value) = gradient.at(row + (x as f32 + 0.5) * x_step, options) {
                let color = drawer.color(value);
                drawer.put_pixel((x as i32, y as i32), color, true);
            }
        }
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGGradientCreateWithColors(_, _, _)),
    export_c_func!(CGGradientCreateWithColorComponents(_, _, _, _)),
    export_c_func!(CGGradientRetain(_)),
    export_c_func!(CGGradientRelease(_)),
    export_c_func!(CGContextDrawLinearGradient(_, _, _, _, _)),
];
