/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIImageView`.

use crate::frameworks::core_graphics::cg_image::CGImageRef;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::frameworks::foundation::NSTimeInterval;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_super, objc_classes, release, retain,
    ClassExports, NSZonePtr,
};
use crate::Environment;
use std::time::Instant;

#[derive(Default)]
struct UIImageViewHostObject {
    superclass: super::UIViewHostObject,
    /// `UIImage*`
    image: id,
    frames: id, // copied animationImages array
    duration: NSTimeInterval,
    count: u32,
    repeats: i32,
    started: Option<Instant>,
    current: Option<u32>,
}
impl_HostObject_with_superclass!(UIImageViewHostObject);

fn show_image(env: &mut Environment, this: id, image: id) {
    let layer: id = msg![env; this layer];
    let cg_image: CGImageRef = msg![env; image CGImage];
    () = msg![env; layer setContents:cg_image];
}

fn frame_at(elapsed: f64, duration: f64, count: u32, repeats: i32) -> Option<u32> {
    if count == 0 {
        return None;
    }
    // UIImageView defaults to 30 frames per second. Zero repeats loops forever.
    let cycles = if duration.is_finite() && duration > 0.0 {
        elapsed / duration
    } else {
        elapsed * 30.0 / count as f64
    };
    if repeats > 0 && cycles >= repeats as f64 {
        return None;
    }
    Some(((cycles.fract() * count as f64) as u32).min(count - 1))
}

fn advance(env: &mut Environment, this: id, now: Instant) {
    let state = env.objc.borrow_mut::<UIImageViewHostObject>(this);
    let Some(start) = state.started else {
        return;
    };
    let elapsed = now.saturating_duration_since(start).as_secs_f64();
    let Some(index) = frame_at(elapsed, state.duration, state.count, state.repeats) else {
        () = msg![env; this stopAnimating];
        return;
    };
    if state.current == Some(index) {
        return;
    }
    state.current = Some(index);
    let frames = state.frames;
    let image: id = msg![env; frames objectAtIndex:index];
    show_image(env, this, image);
}

// Share the compositor's clock. A paused or backgrounded game must not
// accumulate a queue of timer firings. The registry holds weak references.
pub(super) fn update_animations(env: &mut Environment) {
    let active = &env.framework_state.uikit.ui_view.animating_images;
    if active.is_empty() {
        return;
    }
    let views = active.clone();
    for &view in &views {
        retain(env, view);
    }
    let now = crate::host::guest_now();
    for view in views {
        advance(env, view, now);
        release(env, view);
    }
}

#[test]
fn image_animation_timing() {
    assert_eq!(frame_at(0., 0., 0, 0), None);
    assert_eq!(frame_at(0., 0., 4, 0), Some(0));
    assert_eq!(frame_at(0.1, 0., 4, 0), Some(3));
    assert_eq!(frame_at(2.625, 1., 4, 3), Some(2));
    assert_eq!(frame_at(3., 1., 4, 3), None);
    assert_eq!(frame_at(3., 1., 4, 0), Some(0));
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIImageView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIImageViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    // Unlike UIView, image views are passive unless explicitly enabled.
    () = msg![env; this setUserInteractionEnabled:false];
    // Not sure if UIImageView does this unconditionally, or only for images
    // with alpha channels.
    () = msg![env; this setOpaque:false];
    this
}

- (())dealloc {
    let &UIImageViewHostObject {
        superclass: _,
        image, frames, ..
    } = env.objc.borrow(this);
    env.framework_state.uikit.ui_view.animating_images.retain(|&view| view != this);
    release(env, image);
    release(env, frames);
    msg_super![env; this dealloc]
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];

    let key_ns_string = get_static_str(env, "UIImage");
    let image: id = msg![env; coder decodeObjectForKey:key_ns_string];

    () = msg![env; this setImage:image];

    this
}

- (id)initWithImage:(id)image { // UIImage*
    let size: CGSize = msg![env; image size];
    let frame = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size
    };
    let this = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setUserInteractionEnabled:false];
    () = msg![env; this setImage:image];
    // Not sure if UIImageView does this unconditionally, or only for images
    // with alpha channels.
    () = msg![env; this setOpaque:false];
    this
}

- (id)image {
    env.objc.borrow::<UIImageViewHostObject>(this).image
}

- (())setImage:(id)new_image { // UIImage*
    let host_obj = env.objc.borrow_mut::<UIImageViewHostObject>(this);
    let old_image = std::mem::replace(&mut host_obj.image, new_image);
    retain(env, new_image);
    release(env, old_image);

    if env.objc.borrow::<UIImageViewHostObject>(this).started.is_none() {
        show_image(env, this, new_image);
    }
}

- (id)animationImages {
    env.objc.borrow::<UIImageViewHostObject>(this).frames
}
- (())setAnimationImages:(id)images {
    let frames: id = msg![env; images copy];
    let count: u32 = msg![env; frames count];
    let state = env.objc.borrow_mut::<UIImageViewHostObject>(this);
    let old = std::mem::replace(&mut state.frames, frames);
    state.count = count;
    state.current = None;
    let playing = state.started.is_some();
    release(env, old);
    if playing {
        let now = crate::host::guest_now();
        env.objc.borrow_mut::<UIImageViewHostObject>(this).started = Some(now);
        advance(env, this, now);
    }
}
- (NSTimeInterval)animationDuration {
    env.objc.borrow::<UIImageViewHostObject>(this).duration
}
- (())setAnimationDuration:(NSTimeInterval)duration {
    env.objc.borrow_mut::<UIImageViewHostObject>(this).duration = duration;
}

- (i32)animationRepeatCount {
    env.objc.borrow::<UIImageViewHostObject>(this).repeats
}
- (())setAnimationRepeatCount:(i32)repeats {
    env.objc.borrow_mut::<UIImageViewHostObject>(this).repeats = repeats.max(0);
}
- (bool)isAnimating {
    env.objc.borrow::<UIImageViewHostObject>(this).started.is_some()
}
- (())startAnimating {
    let now = crate::host::guest_now();
    let state = env.objc.borrow_mut::<UIImageViewHostObject>(this);
    if state.count == 0 || state.started.is_some() { return; }
    state.started = Some(now);
    state.current = None;
    env.framework_state.uikit.ui_view.animating_images.push(this);
    advance(env, this, now);
}
- (())stopAnimating {
    let state = env.objc.borrow_mut::<UIImageViewHostObject>(this);
    if state.started.take().is_none() { return; }
    let image = state.image;
    env.framework_state.uikit.ui_view.animating_images.retain(|&view| view != this);
    show_image(env, this, image);
}

@end

};
