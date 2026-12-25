/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Discrete one-finger tap recognizers attached to views and their ancestors.

use super::ui_view::UIViewHostObject;
use crate::frameworks::core_graphics::CGPoint;
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::objc::{
    id, msg, msg_send, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr, SEL,
};
use crate::Environment;

#[derive(Default)]
pub(super) struct Recognizer {
    pub(super) view: id,     // weak
    targets: Vec<(id, SEL)>, // weak
    disabled: bool,
    pass_through: bool,
    taps: NSUInteger,
    fingers: NSUInteger,
    previous: Option<(f64, CGPoint, NSUInteger)>,
    touch: id, // valid during action dispatch
}
impl HostObject for Recognizer {}

fn count_tap(last: Option<(f64, CGPoint, NSUInteger)>, now: f64, at: CGPoint) -> NSUInteger {
    if let Some((previous, point, count)) = last {
        let dt = now - previous;
        if (0.0..=0.35).contains(&dt) && (point.x - at.x).hypot(point.y - at.y) <= 22.0 {
            return count.saturating_add(1);
        }
    }
    1
}

pub(super) fn ended(
    env: &mut Environment,
    mut view: id,
    touch: id,
    when: f64,
    at: CGPoint,
) -> bool {
    let mut listeners = Vec::new();
    while view != nil {
        let state = env.objc.borrow::<UIViewHostObject>(view);
        listeners.extend_from_slice(&state.gestures);
        view = state.superview;
    }
    for &listener in &listeners {
        retain(env, listener);
    }
    let mut cancel = false;
    for listener in listeners {
        let state = env.objc.borrow_mut::<Recognizer>(listener);
        if !state.disabled && state.view != nil && state.fingers == 1 {
            let count = count_tap(state.previous, when, at);
            if count < state.taps {
                state.previous = Some((when, at, count));
            } else {
                state.previous = None;
                state.touch = touch;
                cancel |= !state.pass_through;
                for (target, action) in state.targets.clone() {
                    if !env.objc.is_live_object(target) {
                        continue;
                    }
                    if action.as_str(&env.mem).ends_with(':') {
                        () = msg_send(env, (target, action, listener));
                    } else {
                        () = msg_send(env, (target, action));
                    }
                }
                env.objc.borrow_mut::<Recognizer>(listener).touch = nil;
            }
        }
        release(env, listener);
    }
    cancel
}

pub const CLASSES: ClassExports = objc_classes! {
(env,this,_cmd);
@implementation UIGestureRecognizer: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this,Box::new(Recognizer{taps:1,fingers:1,..Default::default()}),&mut env.mem)
}
- (id)initWithTarget:(id)target action:(SEL)selector {
    if target!=nil { ()=msg![env; this addTarget:target action:selector]; }
    this
}
- (())addTarget:(id)target action:(SEL)selector {
    let state=env.objc.borrow_mut::<Recognizer>(this);
    if target!=nil && !state.targets.contains(&(target,selector)) {state.targets.push((target,selector));}
}
- (())removeTarget:(id)target action:(SEL)selector {
    env.objc.borrow_mut::<Recognizer>(this).targets.retain(|&(t,s)| (target!=nil && target!=t) || s!=selector);
}
- (id)view {env.objc.borrow::<Recognizer>(this).view}
- (NSInteger)state {if env.objc.borrow::<Recognizer>(this).touch==nil {0} else {3}}
- (bool)isEnabled {!env.objc.borrow::<Recognizer>(this).disabled}
- (())setEnabled:(bool)enabled {
    let s=env.objc.borrow_mut::<Recognizer>(this);
    s.disabled=!enabled;
    s.previous=None;
}
- (bool)cancelsTouchesInView {!env.objc.borrow::<Recognizer>(this).pass_through}
- (())setCancelsTouchesInView:(bool)value {env.objc.borrow_mut::<Recognizer>(this).pass_through=!value;}
- (CGPoint)locationInView:(id)view {
    let touch=env.objc.borrow::<Recognizer>(this).touch;
    if touch==nil {CGPoint{x:0.0,y:0.0}} else {msg![env; touch locationInView:view]}
}
@end
@implementation UITapGestureRecognizer: UIGestureRecognizer
- (NSUInteger)numberOfTapsRequired {env.objc.borrow::<Recognizer>(this).taps}
- (())setNumberOfTapsRequired:(NSUInteger)count {
    let s=env.objc.borrow_mut::<Recognizer>(this);
    s.taps=count.max(1);
    s.previous=None;
}
- (NSUInteger)numberOfTouchesRequired {env.objc.borrow::<Recognizer>(this).fingers}
- (())setNumberOfTouchesRequired:(NSUInteger)count {env.objc.borrow_mut::<Recognizer>(this).fingers=count.max(1);}
@end
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_taps_must_be_close_in_space_and_time() {
        let p = CGPoint { x: 40.0, y: 30.0 };
        let prior = Some((1.0, p, 1));
        assert_eq!(count_tap(prior, 1.1, p), 2);
        assert_eq!(count_tap(prior, 1.1, CGPoint { x: 80.0, y: 30.0 }), 1);
        assert_eq!(count_tap(prior, 1.8, p), 1);
        assert_eq!(count_tap(prior, 0.9, p), 1);
    }
}
