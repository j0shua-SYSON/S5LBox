/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Range controls with thumb dragging, track images and value change actions.
use super::{send_actions, UIControlEventValueChanged, UIControlHostObject, UIControlState};
use crate::frameworks::core_graphics::cg_context::{CGContextFillRect, CGContextSetRGBFillColor};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::frameworks::uikit::ui_graphics::UIGraphicsGetCurrentContext;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_super, nil, objc_classes, release, retain,
    ClassExports, NSZonePtr,
};
use crate::Environment;
use std::collections::HashMap;

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Part {
    Thumb,
    Left,
    Right,
}

struct Slider {
    superclass: UIControlHostObject,
    min: f32,
    max: f32,
    value: f32,
    continuous: bool,
    grab_offset: f32,
    start_value: f32,
    endpoints: [id; 2],
    images: HashMap<(Part, UIControlState), id>,
}
impl_HostObject_with_superclass!(Slider);

impl Default for Slider {
    fn default() -> Self {
        Self {
            superclass: Default::default(),
            min: 0.0,
            max: 1.0,
            value: 0.0,
            continuous: true,
            grab_offset: 0.0,
            start_value: 0.0,
            endpoints: [nil; 2],
            images: HashMap::new(),
        }
    }
}

fn image(env: &Environment, this: id, part: Part, state: UIControlState) -> id {
    let map = &env.objc.borrow::<Slider>(this).images;
    map.get(&(part, state))
        .or_else(|| map.get(&(part, 0)))
        .copied()
        .unwrap_or(nil)
}

fn set_image(env: &mut Environment, this: id, part: Part, state: UIControlState, img: id) {
    retain(env, img);
    let map = &mut env.objc.borrow_mut::<Slider>(this).images;
    let old = if img == nil {
        map.remove(&(part, state))
    } else {
        map.insert((part, state), img)
    };
    release(env, old.unwrap_or(nil));
    () = msg![env; this setNeedsDisplay];
}

fn endpoint(env: &mut Environment, this: id, index: usize, img: id) {
    retain(env, img);
    let slot = &mut env.objc.borrow_mut::<Slider>(this).endpoints[index];
    let old = std::mem::replace(slot, img);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> CGRect {
    CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    }
}

fn geometry(env: &mut Environment, this: id, bounds: CGRect) -> (CGRect, CGSize) {
    let state: UIControlState = msg![env; this state];
    let img = image(env, this, Part::Thumb, state);
    let thumb = if img != nil {
        msg![env; img size]
    } else {
        CGSize {
            width: 23.0,
            height: 23.0,
        }
    };
    let [left, right] = env.objc.borrow::<Slider>(this).endpoints.map(|img| {
        if img == nil {
            0.0
        } else {
            let size: CGSize = msg![env; img size];
            size.width + 6.0
        }
    });
    let x = bounds.origin.x + left + thumb.width / 2.0;
    let y = bounds.origin.y + (bounds.size.height - 5.0) / 2.0;
    let width = (bounds.size.width - left - right - thumb.width).max(0.0);
    (rect(x, y, width, 5.0), thumb)
}

fn thumb_x(env: &Environment, this: id, track: CGRect, value: f32) -> f32 {
    let s = env.objc.borrow::<Slider>(this);
    let t = if s.max > s.min {
        ((value - s.min) / (s.max - s.min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    track.origin.x + t * track.size.width
}

fn set_value(env: &mut Environment, this: id, value: f32) -> bool {
    if !value.is_finite() {
        return false;
    }
    let s = env.objc.borrow_mut::<Slider>(this);
    let value = value.max(s.min).min(s.max);
    if value == s.value {
        return false;
    }
    s.value = value;
    () = msg![env; this setNeedsDisplay];
    true
}

fn drag(env: &mut Environment, this: id, touch: id, event: id, end: bool) {
    let bounds: CGRect = msg![env; this bounds];
    let (track, _) = geometry(env, this, bounds);
    if track.size.width <= 0.0 || touch == nil {
        return;
    }
    let p: CGPoint = msg![env; touch locationInView:this];
    let s = env.objc.borrow::<Slider>(this);
    let t = ((p.x - s.grab_offset - track.origin.x) / track.size.width).clamp(0.0, 1.0);
    let next = s.min + t * (s.max - s.min);
    let (continuous, start) = (s.continuous, s.start_value);
    let changed = set_value(env, this, next);
    if (continuous && changed)
        || (!continuous && end && env.objc.borrow::<Slider>(this).value != start)
    {
        send_actions(env, this, event, UIControlEventValueChanged);
    }
}

fn redraw(env: &mut Environment, this: id, bounds: CGRect) {
    let ctx = UIGraphicsGetCurrentContext(env);
    let state: UIControlState = msg![env; this state];
    let (track, thumb) = geometry(env, this, bounds);
    let value = env.objc.borrow::<Slider>(this).value;
    let center = thumb_x(env, this, track, value);
    let mid = bounds.origin.y + bounds.size.height * 0.5;
    let endpoints = env.objc.borrow::<Slider>(this).endpoints;
    for (i, img) in endpoints.into_iter().enumerate() {
        if img == nil {
            continue;
        }
        let size: CGSize = msg![env; img size];
        let x = bounds.origin.x
            + if i == 0 {
                0.0
            } else {
                bounds.size.width - size.width
            };
        let dst = rect(x, mid - size.height * 0.5, size.width, size.height);
        () = msg![env; img drawInRect:dst];
    }
    let alpha = if state & super::UIControlStateDisabled != 0 {
        0.45
    } else {
        1.0
    };
    for (part, x, width, (r, g, b)) in [
        (
            Part::Left,
            track.origin.x,
            center - track.origin.x,
            (0.12, 0.49, 0.93),
        ),
        (
            Part::Right,
            center,
            track.size.width - (center - track.origin.x),
            (0.66, 0.68, 0.72),
        ),
    ] {
        if width <= 0.0 {
            continue;
        }
        let img = image(env, this, part, state);
        if img != nil {
            let size: CGSize = msg![env; img size];
            let dst = rect(x, mid - size.height * 0.5, width, size.height);
            () = msg![env; img drawInRect:dst];
        } else {
            CGContextSetRGBFillColor(env, ctx, r * 0.6, g * 0.6, b * 0.6, alpha);
            CGContextFillRect(env, ctx, rect(x, track.origin.y, width, track.size.height));
            CGContextSetRGBFillColor(env, ctx, r, g, b, alpha);
            CGContextFillRect(
                env,
                ctx,
                rect(x, track.origin.y + 1.0, width, track.size.height - 1.0),
            );
        }
    }
    let img = image(env, this, Part::Thumb, state);
    if img != nil {
        let dst = rect(
            center - thumb.width / 2.0,
            mid - thumb.height / 2.0,
            thumb.width,
            thumb.height,
        );
        () = msg![env; img drawInRect:dst];
    } else {
        let pressed = state & super::UIControlStateHighlighted != 0;
        for dy in -11i32..=11 {
            let y = mid.floor() + dy as f32;
            let r = ((11.5f32).powi(2) - (dy * dy) as f32).sqrt().round();
            CGContextSetRGBFillColor(env, ctx, 0.38, 0.40, 0.44, alpha);
            CGContextFillRect(env, ctx, rect(center.floor() - r, y, r * 2.0, 1.0));
            if dy.abs() < 11 {
                let color = (if pressed { 0.92 } else { 1.0 }) - (dy + 11) as f32 * 0.007;
                CGContextSetRGBFillColor(env, ctx, color, color, color, alpha);
                CGContextFillRect(
                    env,
                    ctx,
                    rect(center.floor() - r + 1.0, y, r * 2.0 - 2.0, 1.0),
                );
            }
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UISlider: UIControl

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Slider>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setOpaque:false];
    () = msg![env; this setNeedsDisplay];
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    () = msg![env; this setOpaque:false];
    for key in ["UIMinValue", "UIMaxValue", "UIValue"] {
        let name = get_static_str(env, key);
        if msg![env; coder containsValueForKey:name] {
            let value: f32 = msg![env; coder decodeFloatForKey:name];
            match key {
                "UIMinValue" => () = msg![env; this setMinimumValue:value],
                "UIMaxValue" => () = msg![env; this setMaximumValue:value],
                _ => () = msg![env; this setValue:value],
            }
        }
    }
    let key = get_static_str(env, "UIContinuous");
    if msg![env; coder containsValueForKey:key] {
        let continuous: bool = msg![env; coder decodeBoolForKey:key];
        () = msg![env; this setContinuous:continuous];
    }
    for (i, name) in ["UIMinimumValueImage", "UIMaximumValueImage"].into_iter().enumerate() {
        let key = get_static_str(env, name);
        if msg![env; coder containsValueForKey:key] {
            let img: id = msg![env; coder decodeObjectForKey:key];
            endpoint(env, this, i, img);
        }
    }
    () = msg![env; this setNeedsDisplay];
    this
}
- (f32)minimumValue { env.objc.borrow::<Slider>(this).min }
- (f32)maximumValue { env.objc.borrow::<Slider>(this).max }
- (f32)value { env.objc.borrow::<Slider>(this).value }
- (())setMinimumValue:(f32)min {
    if !min.is_finite() { return; }
    let s = env.objc.borrow_mut::<Slider>(this);
    s.min = min;
    s.max = s.max.max(min);
    s.value = s.value.max(min);
    () = msg![env; this setNeedsDisplay];
}
- (())setMaximumValue:(f32)max {
    if !max.is_finite() { return; }
    let s = env.objc.borrow_mut::<Slider>(this);
    s.max = max;
    s.min = s.min.min(max);
    s.value = s.value.min(max);
    () = msg![env; this setNeedsDisplay];
}
- (())setValue:(f32)value { set_value(env, this, value); }
- (())setValue:(f32)value animated:(bool)_animated { set_value(env, this, value); }
- (bool)isContinuous { env.objc.borrow::<Slider>(this).continuous }
- (())setContinuous:(bool)flag { env.objc.borrow_mut::<Slider>(this).continuous = flag; }
- (())setEnabled:(bool)enabled {
    () = msg_super![env; this setEnabled:enabled];
    () = msg![env; this setNeedsDisplay];
}
- (())setHighlighted:(bool)flag {
    () = msg_super![env; this setHighlighted:flag];
    () = msg![env; this setNeedsDisplay];
}
- (id)minimumValueImage { env.objc.borrow::<Slider>(this).endpoints[0] }
- (id)maximumValueImage { env.objc.borrow::<Slider>(this).endpoints[1] }
- (())setMinimumValueImage:(id)img { endpoint(env, this, 0, img); }
- (())setMaximumValueImage:(id)img { endpoint(env, this, 1, img); }
- (())setThumbImage:(id)img forState:(UIControlState)state { set_image(env, this, Part::Thumb, state, img); }
- (())setMinimumTrackImage:(id)img forState:(UIControlState)state { set_image(env, this, Part::Left, state, img); }
- (())setMaximumTrackImage:(id)img forState:(UIControlState)state { set_image(env, this, Part::Right, state, img); }
- (id)thumbImageForState:(UIControlState)state { image(env, this, Part::Thumb, state) }
- (id)minimumTrackImageForState:(UIControlState)state { image(env, this, Part::Left, state) }
- (id)maximumTrackImageForState:(UIControlState)state { image(env, this, Part::Right, state) }
- (id)currentThumbImage { let state = msg![env; this state]; image(env, this, Part::Thumb, state) }
- (id)currentMinimumTrackImage { let state = msg![env; this state]; image(env, this, Part::Left, state) }
- (id)currentMaximumTrackImage { let state = msg![env; this state]; image(env, this, Part::Right, state) }
- (CGRect)trackRectForBounds:(CGRect)bounds { geometry(env, this, bounds).0 }
- (CGRect)thumbRectForBounds:(CGRect)bounds trackRect:(CGRect)track value:(f32)value {
    let (_, size) = geometry(env, this, bounds);
    let x = thumb_x(env, this, track, value) - size.width / 2.0;
    rect(x, bounds.origin.y + (bounds.size.height - size.height) * 0.5, size.width, size.height)
}
- (bool)beginTrackingWithTouch:(id)touch withEvent:(id)_event {
    let bounds: CGRect = msg![env; this bounds];
    let p: CGPoint = msg![env; touch locationInView:this];
    let (track, thumb) = geometry(env, this, bounds);
    let start = env.objc.borrow::<Slider>(this).value;
    let offset = p.x - thumb_x(env, this, track, start);
    if offset.abs() > (thumb.width / 2.0).max(22.0) || track.size.width <= 0.0 { return false; }
    let s = env.objc.borrow_mut::<Slider>(this);
    s.grab_offset = offset;
    s.start_value = start;
    true
}
- (bool)continueTrackingWithTouch:(id)touch withEvent:(id)event {
    drag(env, this, touch, event, false);
    true
}
- (())endTrackingWithTouch:(id)touch withEvent:(id)event {
    drag(env, this, touch, event, true);
    () = msg_super![env; this endTrackingWithTouch:touch withEvent:event];
}
- (())drawRect:(CGRect)bounds { redraw(env, this, bounds); }
- (())dealloc {
    let s = env.objc.borrow_mut::<Slider>(this);
    let endpoints = std::mem::take(&mut s.endpoints);
    let images = std::mem::take(&mut s.images);
    for img in endpoints.into_iter().chain(images.into_values()) { release(env, img); }
    () = msg_super![env; this dealloc];
}

@end
};
