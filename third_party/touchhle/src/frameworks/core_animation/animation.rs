/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Functions, traits, and all kinds of things to assist with bridging the gap
//! between guest and host when it comes to animations in Core Animation.
//! Based in Apple's documented behavior for Core Animation, although not an
//! exact match.
//! References:
//! - Core Animation Programming Guide
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/Introduction/Introduction.html>
//! - List of Animatable properties
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/AnimatableProperties/AnimatableProperties.html#//apple_ref/doc/uid/TP40004514-CH11-SW2>
//! - Animation timing behavior, layers' local time, autoreverses, etc.
//!   <https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/CoreAnimation_guide/AdvancedAnimationTricks/AdvancedAnimationTricks.html>
//! - Algorithm for choosing interpolation values
//!   <https://developer.apple.com/documentation/quartzcore/cabasicanimation?language=objc>
use std::ops::Sub;

use super::ca_animation::{is_transition, transition_frame, TransitionFrame};
use crate::frameworks::core_animation::ca_animation::{
    get_animation_start_time, kCAFillModeBackwards, kCAFillModeBoth, kCAFillModeForwards,
    CAMediaTimingFillMode,
};
use crate::frameworks::core_animation::ca_layer::remove_anonymous_animation;
use crate::frameworks::core_animation::{ca_layer::CALayerHostObject, CACurrentMediaTime};
use crate::frameworks::core_foundation::time::CFTimeInterval;
use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransform;
use crate::frameworks::core_graphics::cg_color::CGColorHostObject;
use crate::frameworks::foundation::ns_string::{from_rust_string, to_rust_string};
use crate::objc::{id, msg, nil, release, retain};
use crate::Environment;

#[derive(Default)]
pub struct State {
    started_animations: Vec<id>,
    finished_animations: Vec<(id, id, bool, bool, Option<String>)>,
}
impl State {
    pub fn create_presentation_layer(
        &mut self,
        env: &mut Environment,
        layer: id,
    ) -> (CALayerHostObject, Option<TransitionFrame>) {
        self.sample(env, layer, true)
    }

    pub(super) fn sample(
        &mut self,
        env: &mut Environment,
        layer: id,
        record: bool,
    ) -> (CALayerHostObject, Option<TransitionFrame>) {
        // Clone given layer
        let original = env.objc.borrow::<CALayerHostObject>(layer);
        let mut presentation = original.clone();
        let mut transition = None;

        // Loop over all animations and set the presentation layer's values
        let named_animations: Vec<(Option<String>, id)> = presentation
            .animations
            .iter()
            .map(|(key, anim)| (Some(key.clone()), *anim))
            .collect();
        let anonymous_animations: Vec<(Option<String>, id)> = presentation
            .anonymous_animations
            .iter()
            .map(|anim| (None, *anim))
            .collect();

        for (key, animation) in
            Iterator::chain(named_animations.iter(), anonymous_animations.iter())
        {
            let animation = *animation;

            let fill_mode: CAMediaTimingFillMode = msg![env; animation fillMode];
            let fill_mode = to_rust_string(env, fill_mode);

            // TODO: Convert to local time
            let current_time = CACurrentMediaTime(env);
            let begin_time: CFTimeInterval = msg![env; animation beginTime];
            let start_time = get_animation_start_time(env, animation);
            let just_started = current_time >= begin_time && start_time.is_none();

            if current_time >= begin_time {
                if record && start_time.is_none() {
                    // Animation started but isn't marked as such
                    start_time.replace(current_time);
                    self.started_animations.push(animation);
                }
            } else if fill_mode != kCAFillModeBackwards && fill_mode != kCAFillModeBoth {
                continue;
            }

            let effective_begin_time = start_time.unwrap_or(if just_started { current_time } else { begin_time });
            if record && just_started {
                retain(env, animation);
            }

            if let Some(key) = key {
                log_dbg!(
                    "Animate CALayer {:?} animation {} {:?}",
                    layer,
                    key,
                    animation
                );
            } else {
                log_dbg!("Animate CALayer {:?} animation {:?}", layer, animation);
            }

            let repeat_count: f32 = msg![env; animation repeatCount];
            assert!(repeat_count >= 0.0);
            // Setting [repeatCount] to greatestFiniteMagnitude will cause
            // the animation to repeat forever.
            let effective_repeat_count = if repeat_count == f32::MAX {
                f32::INFINITY
            } else if repeat_count == 0.0 {
                1.0
            } else {
                repeat_count
            };

            let duration: CFTimeInterval = msg![env; animation duration];
            let current_repeat = (((current_time - effective_begin_time).max(0.0) / duration)
                as f32)
                .min(effective_repeat_count);

            let mut progress = current_repeat.fract();
            if current_repeat >= effective_repeat_count && progress == 0.0 {
                progress = 1.0;
            }

            let autoreverses: bool = msg![env; animation autoreverses];
            if autoreverses {
                // From the docs:
                // Setting the repeat count to a whole number (such as 1.0) for
                // an autoreversing animation causes the animation to stop on
                // its starting value.
                // Adding an extra half step (such as a repeat count of 1.5)
                // causes the animation to stop on its end value
                progress = ((progress * 2.0 - 1.0).abs() - 1.0).abs();
            }

            let timing_function: id = msg![env; animation timingFunction];
            let interpolation_amount: f32 = if timing_function == nil {
                progress
            } else {
                msg![env; timing_function _solveForInput: progress]
            };

            if current_repeat >= effective_repeat_count {
                let removed_on_completion: bool = msg![env; animation isRemovedOnCompletion];
                if record && super::ca_animation::mark_finished(env, animation) {
                    retain(env, layer);
                    retain(env, animation);
                    self.finished_animations.push((
                        layer,
                        animation,
                        true,
                        removed_on_completion,
                        key.to_owned(),
                    ));
                }
                if fill_mode != kCAFillModeForwards && fill_mode != kCAFillModeBoth {
                    continue;
                }
            }

            if is_transition(env, animation) {
                transition = Some(transition_frame(env, animation, interpolation_amount));
                continue;
            }

            // Property animations follow their key path; transitions operate
            // on cached layer content in the compositor instead.

            let Some((from_value, to_value, by_value, interpolation_amount)) =
                super::ca_animation::property_values(env, animation, interpolation_amount)
            else {
                continue;
            };

            // Update values only in the presentation layer
            let key_path: id = msg![env; animation keyPath];
            if key_path == nil {
                continue;
            }
            let key_path = to_rust_string(env, key_path);
            // Only these properties are animatable
            // TODO: Implement for all properties
            match &*key_path {
                "anchorPoint" => {
                    let from_value =
                        id_as_option(from_value).map(|obj| msg![env; obj CGPointValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGPointValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGPointValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.anchor_point),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.anchor_point = from_value + by_value * interpolation_amount;
                }
                "backgroundColor" => {
                    let from_value = id_as_option(from_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let to_value = id_as_option(to_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let by_value = id_as_option(by_value)
                        .map(|obj| *env.objc.borrow::<CGColorHostObject>(obj));
                    let (from_value, by_value) = get_from_and_by_values(
                        presentation.background_color,
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.background_color =
                        Some(from_value + by_value * interpolation_amount)
                }
                "bounds" => {
                    let from_value = id_as_option(from_value).map(|obj| msg![env; obj CGRectValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGRectValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGRectValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.bounds),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.bounds = from_value + by_value * interpolation_amount;
                }
                "hidden" => {
                    let from_value = id_as_option(from_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let to_value = id_as_option(to_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let by_value = id_as_option(by_value)
                        .map(|obj| msg![env; obj boolValue])
                        .map(|val: bool| val as i32 as f32);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.hidden as i32 as f32),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.hidden = (from_value + by_value * interpolation_amount) > 0.5;
                }
                path @ ("cornerRadius"
                | "opacity"
                | "position.x"
                | "position.y"
                | "transform.rotation"
                | "transform.rotation.z"
                | "transform.scale"
                | "transform.scale.x"
                | "transform.scale.y"
                | "transform.translation.x"
                | "transform.translation.y") => {
                    let from = id_as_option(from_value).map(|obj| msg![env; obj floatValue]);
                    let to = id_as_option(to_value).map(|obj| msg![env; obj floatValue]);
                    let by = id_as_option(by_value).map(|obj| msg![env; obj floatValue]);
                    let interpolate = |current: f32| {
                        let (start, change) = get_from_and_by_values(Some(current), from, to, by);
                        start + change * interpolation_amount
                    };
                    match path {
                        "opacity" => presentation.opacity = interpolate(presentation.opacity),
                        "cornerRadius" => {
                            presentation.corner_radius = interpolate(presentation.corner_radius)
                        }
                        "position.x" => {
                            presentation.position.x = interpolate(presentation.position.x)
                        }
                        "position.y" => {
                            presentation.position.y = interpolate(presentation.position.y)
                        }
                        _ => apply_transform_component(
                            &mut presentation.affine_transform,
                            path,
                            interpolate,
                        ),
                    }
                }
                "position" => {
                    let from_value =
                        id_as_option(from_value).map(|obj| msg![env; obj CGPointValue]);
                    let to_value = id_as_option(to_value).map(|obj| msg![env; obj CGPointValue]);
                    let by_value = id_as_option(by_value).map(|obj| msg![env; obj CGPointValue]);
                    let (from_value, by_value) = get_from_and_by_values(
                        Some(presentation.position),
                        from_value,
                        to_value,
                        by_value,
                    );
                    presentation.position = from_value + by_value * interpolation_amount;
                }
                _ => log_dbg!("Unsupported animation key path: {}", key_path),
            }
        }

        (presentation, transition)
    }

    pub fn update_started_and_finished_animations(self, env: &mut Environment) {
        for animation in self.started_animations {
            let delegate = msg![env; animation delegate];
            let selector = env
                .objc
                .register_host_selector("animationDidStart:".into(), &mut env.mem);
            if delegate != nil && msg![env; delegate respondsToSelector:selector] {
                retain(env, delegate);
                () = msg![env; delegate animationDidStart: animation];
                release(env, delegate);
            }
            release(env, animation);
        }

        for (layer, animation, finished, removed_on_completion, key) in self.finished_animations {
            let delegate = msg![env; animation delegate];
            let selector = env
                .objc
                .register_host_selector("animationDidStop:finished:".into(), &mut env.mem);
            if delegate != nil && msg![env; delegate respondsToSelector:selector] {
                retain(env, delegate);
                () = msg![env; delegate animationDidStop: animation finished: finished];
                release(env, delegate);
            }

            if removed_on_completion {
                if let Some(key) = key {
                    // The delegate may replace the animation under this key.
                    if env
                        .objc
                        .borrow::<CALayerHostObject>(layer)
                        .animations
                        .get(&key)
                        == Some(&animation)
                    {
                        let key = from_rust_string(env, key);
                        () = msg![env; layer removeAnimationForKey: key];
                        release(env, key);
                    }
                } else if env
                    .objc
                    .borrow::<CALayerHostObject>(layer)
                    .anonymous_animations
                    .contains(&animation)
                {
                    remove_anonymous_animation(env, layer, animation);
                }
            }

            release(env, animation);
            release(env, layer);
        }
    }
}

// Animate a component in local layer space. Editing the linear part must
// preserve the layer's translation and any orientation already applied by UIKit.
fn apply_transform_component(
    t: &mut CGAffineTransform,
    path: &str,
    interpolate: impl FnOnce(f32) -> f32,
) {
    let sx = t.a.hypot(t.b);
    let sy = t.c.hypot(t.d);
    match path {
        "transform.rotation" | "transform.rotation.z" => {
            let angle = t.b.atan2(t.a);
            let (sin, cos) = (interpolate(angle) - angle).sin_cos();
            (t.a, t.b) = (t.a * cos - t.b * sin, t.a * sin + t.b * cos);
            (t.c, t.d) = (t.c * cos - t.d * sin, t.c * sin + t.d * cos);
        }
        "transform.scale" | "transform.scale.x" | "transform.scale.y" => {
            let scale = interpolate(if path == "transform.scale.y" { sy } else { sx });
            if path != "transform.scale.y" {
                (t.a, t.b) = if sx > 0.0 {
                    (t.a * scale / sx, t.b * scale / sx)
                } else {
                    (scale, 0.0)
                };
            }
            if path != "transform.scale.x" {
                (t.c, t.d) = if sy > 0.0 {
                    (t.c * scale / sy, t.d * scale / sy)
                } else {
                    (0.0, scale)
                };
            }
        }
        "transform.translation.x" => t.tx = interpolate(t.tx),
        "transform.translation.y" => t.ty = interpolate(t.ty),
        _ => log_dbg!("Unsupported layer transform component: {path}"),
    }
}

#[test]
fn scale_and_rotation_preserve_translation() {
    let mut t = CGAffineTransform::make_rotation(std::f32::consts::FRAC_PI_2)
        .concat(CGAffineTransform::make_translation(12.0, -43.0));
    apply_transform_component(&mut t, "transform.scale", |_| 2.0);
    assert!((t.b - 2.0).abs() < 0.001 && (t.c + 2.0).abs() < 0.001);
    apply_transform_component(&mut t, "transform.rotation.z", |_| 0.0);
    assert!((t.a - 2.0).abs() < 0.001 && (t.d - 2.0).abs() < 0.001);
    assert!(t.tx == 12.0 && t.ty == -43.0);
    apply_transform_component(&mut t, "transform.scale.x", |_| 0.0);
    apply_transform_component(&mut t, "transform.scale.x", |_| 0.5);
    assert!(t.a == 0.5 && t.b == 0.0 && (t.d - 2.0).abs() < 0.001);
}

fn get_from_and_by_values<T>(
    current_value: Option<T>,
    from_value: Option<T>,
    to_value: Option<T>,
    by_value: Option<T>,
) -> (T, T)
where
    T: Copy + Sub<Output = T>,
{
    if from_value.is_some() && to_value.is_some() && by_value.is_some() {
        panic!("Cannot specify all three of fromValue, toValue, and byValue");
    } else if let (Some(from_value), Some(to_value)) = (from_value, to_value) {
        let by_value = to_value - from_value.to_owned();
        (from_value, by_value)
    } else if let (Some(from_value), Some(by_value)) = (from_value, by_value) {
        (from_value.to_owned(), by_value.to_owned())
    } else if let (Some(to_value), Some(by_value)) = (to_value, by_value) {
        let from_value = to_value - by_value;
        (from_value, by_value.to_owned())
    } else if let Some(from_value) = from_value {
        let by_value = current_value.unwrap() - from_value;
        (from_value.to_owned(), by_value)
    } else if let Some(to_value) = to_value {
        let from_value = current_value.unwrap();
        let by_value = to_value - from_value;
        (from_value.to_owned(), by_value)
    } else if let Some(by_value) = by_value {
        let from_value = current_value.unwrap();
        (from_value.to_owned(), by_value.to_owned())
    } else {
        // TODO: All properties are nil. Interpolates between the previous
        // value of keyPath in the target layer’s presentation layer and the
        // current value of keyPath in the target layer’s presentation layer.
        unimplemented!()
    }
}

fn id_as_option(value: id) -> Option<id> {
    if value == nil {
        None
    } else {
        Some(value)
    }
}
