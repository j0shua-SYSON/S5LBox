/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Axial CAGradientLayer rendering for the Core Animation compositor.

use super::ca_layer::CALayerHostObject;
use crate::frameworks::core_graphics::{cg_color, cg_image, CGPoint};
use crate::frameworks::foundation::NSUInteger;
use crate::image::Image;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_super, nil, objc_classes, release, ClassExports,
};
use crate::Environment;

struct Gradient {
    superclass: CALayerHostObject,
    colors: id,
    locations: id,
    start: CGPoint,
    end: CGPoint,
}
impl_HostObject_with_superclass!(Gradient);

type Stop = (f32, [f32; 4]);

fn sample(stops: &[Stop], t: f32) -> [u8; 4] {
    let next = stops.partition_point(|(location, _)| *location <= t);
    let color = if next == 0 {
        stops[0].1
    } else if next == stops.len() {
        stops[next - 1].1
    } else {
        let (left, a) = stops[next - 1];
        let (right, b) = stops[next];
        let weight = (t - left) / (right - left);
        std::array::from_fn(|i| a[i] + weight * (b[i] - a[i]))
    };
    color.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn render(stops: &[Stop], start: CGPoint, end: CGPoint, w: u32, h: u32) -> Vec<u8> {
    // Project pixel centers onto the gradient axis in layer space. Normalizing
    // x and y independently distorts diagonal gradients in rectangular views.
    let x0 = start.x * w as f32;
    let y0 = start.y * h as f32;
    let dx = (end.x - start.x) * w as f32;
    let dy = (end.y - start.y) * h as f32;
    let length_squared = dx * dx + dy * dy;
    let inv = if length_squared > 0.0 {
        length_squared.recip()
    } else {
        0.0
    };
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        let row = (y as f32 + 0.5 - y0) * dy;
        if dx == 0.0 {
            let color = sample(stops, row * inv);
            for _ in 0..w {
                pixels.extend_from_slice(&color);
            }
        } else {
            for x in 0..w {
                let t = ((x as f32 + 0.5 - x0) * dx + row) * inv;
                pixels.extend_from_slice(&sample(stops, t));
            }
        }
    }
    pixels
}

fn display(env: &mut Environment, layer: id) {
    let state = env.objc.borrow_mut::<Gradient>(layer);
    state.superclass.needs_display = false;
    let (colors, locations, start, end) = (state.colors, state.locations, state.start, state.end);
    let size = state.superclass.bounds.size;
    let scale = state.superclass.contents_scale;
    let width = (size.width * scale).ceil() as u32;
    let height = (size.height * scale).ceil() as u32;
    let count: NSUInteger = msg![env; colors count];
    let locations_count: NSUInteger = msg![env; locations count];
    if width == 0
        || height == 0
        || u64::from(width) * u64::from(height) > 4096 * 4096
        || count == 0
        || count > 65536
    {
        () = msg![env; layer setContents:nil];
        return;
    }
    let mut stops = Vec::<Stop>::with_capacity(count as usize);
    for i in 0..count {
        let color: id = msg![env; colors objectAtIndex:i];
        let (r, g, b, a) = cg_color::to_rgba(&env.objc, color);
        let position: f32 = if locations_count == count {
            let value: id = msg![env; locations objectAtIndex:i];
            msg![env; value floatValue]
        } else {
            i as f32 / (count - 1).max(1) as f32
        };
        let previous = stops.last().map_or(0.0, |s| s.0);
        stops.push((position.max(previous).min(1.0), [r * a, g * a, b * a, a]));
    }
    let pixels = render(&stops, start, end, width, height);
    let image = cg_image::from_image(env, Image::from_pixel_vec(pixels, (width, height)));
    () = msg![env; layer setContents:image];
    cg_image::CGImageRelease(env, image);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation CAGradientLayer: CALayer
+ (id)alloc {
    let mut superclass = CALayerHostObject::default();
    superclass.needs_display_on_bounds_change = true;
    let layer = Gradient {
        superclass, colors: nil, locations: nil,
        start: CGPoint { x: 0.5, y: 0.0 },
        end: CGPoint { x: 0.5, y: 1.0 },
    };
    env.objc.alloc_object(this, Box::new(layer), &mut env.mem)
}
- (id)colors { env.objc.borrow::<Gradient>(this).colors }
- (())setColors:(id)values {
    let copy: id = msg![env; values copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Gradient>(this).colors, copy);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}
- (id)locations { env.objc.borrow::<Gradient>(this).locations }
- (())setLocations:(id)values {
    let copy: id = msg![env; values copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Gradient>(this).locations, copy);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}
- (CGPoint)startPoint { env.objc.borrow::<Gradient>(this).start }
- (())setStartPoint:(CGPoint)point {
    env.objc.borrow_mut::<Gradient>(this).start = point;
    () = msg![env; this setNeedsDisplay];
}
- (CGPoint)endPoint { env.objc.borrow::<Gradient>(this).end }
- (())setEndPoint:(CGPoint)point {
    env.objc.borrow_mut::<Gradient>(this).end = point;
    () = msg![env; this setNeedsDisplay];
}
- (())displayIfNeeded {
    if env.objc.borrow::<Gradient>(this).superclass.needs_display { display(env, this); }
}
- (())display { display(env, this); }
- (())dealloc {
    let state = env.objc.borrow::<Gradient>(this);
    let (colors, locations) = (state.colors, state.locations);
    release(env, colors);
    release(env, locations);
    () = msg_super![env; this dealloc];
}
@end
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stops_clamp_and_interpolate_at_pixel_centers() {
        let stops = [(0.25, [1.0, 0.0, 0.0, 1.0]), (0.75, [0.0, 0.0, 0.0, 0.0])];
        let top = CGPoint { x: 0.5, y: 0.0 };
        let bottom = CGPoint { x: 0.5, y: 1.0 };
        let forward = render(&stops, top, bottom, 2, 3);
        assert_eq!(&forward[0..4], &[255, 0, 0, 255]);
        assert_eq!(&forward[8..12], &[128, 0, 0, 128]);
        assert_eq!(&forward[20..24], &[0, 0, 0, 0]);
        let reverse = render(&stops, bottom, top, 1, 3);
        assert_eq!(&reverse[0..4], &[0, 0, 0, 0]);
        assert_eq!(&reverse[8..12], &[255, 0, 0, 255]);
    }
    #[test]
    fn hard_stop_and_single_color() {
        let stops = [(0.5, [0.0; 4]), (0.5, [1.0; 4])];
        assert_eq!(sample(&stops, 0.49), [0; 4]);
        assert_eq!(sample(&stops, 0.5), [255; 4]);
        assert_eq!(sample(&stops[..1], 0.97), [0; 4]);
    }
}
