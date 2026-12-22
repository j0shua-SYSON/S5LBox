/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIWindow`.
//!
//! Useful resources:
//! - [Technical Q&A QA1588: Automatic orientation support for iPhone and iPad apps](https://developer.apple.com/library/archive/qa/qa1588/_index.html)
//! - [Technical Q&A QA1688: Why won't my UIViewController rotate with the device?](https://developer.apple.com/library/archive/qa/qa1688/_index.html)

use super::UIViewHostObject;
use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransform;
use crate::frameworks::core_graphics::{CGPoint, CGRect};
use crate::frameworks::foundation::ns_string;
use crate::frameworks::uikit::ui_application::{
    UIInterfaceOrientationLandscapeLeft, UIInterfaceOrientationLandscapeRight,
    UIInterfaceOrientationPortraitUpsideDown,
};
use crate::frameworks::uikit::ui_device::{
    UIDeviceOrientationLandscapeLeft, UIDeviceOrientationLandscapeRight,
    UIDeviceOrientationPortraitUpsideDown,
};
use crate::objc::{
    id, msg, msg_class, msg_super, nil, objc_classes, release, retain, ClassExports,
};
use crate::window::DeviceOrientation;
use crate::Environment;
use std::collections::HashMap;

const NORMAL: f32 = 0.0;
const STATUS_BAR: f32 = 1000.0;
pub(super) const ALERT: f32 = 2000.0;

#[derive(Default)]
pub struct State {
    /// All windows, back to front. Non-retaining.
    ///
    /// This is public because Core Animation also uses it.
    pub windows: Vec<id>,
    levels: HashMap<id, f32>,
    /// The most recent window which received `makeKeyAndVisible` message.
    /// Non-retaining!
    pub key_window: Option<id>,
}

impl State {
    fn level(&self, window: id) -> f32 {
        self.levels.get(&window).copied().unwrap_or(NORMAL)
    }

    /// Drawing, hit testing and UIApplication.windows share this ordering.
    fn bring_forward(&mut self, window: id) {
        let level = self.level(window);
        self.windows.retain(|&other| other != window);
        let index = self
            .windows
            .partition_point(|&other| self.level(other) <= level);
        self.windows.insert(index, window);
    }
}

fn orient_view(env: &mut Environment, window: id, view: id, orientation: i32) {
    let transform = match orientation {
        UIInterfaceOrientationPortraitUpsideDown => {
            CGAffineTransform::make_rotation(-std::f32::consts::PI)
        }
        UIInterfaceOrientationLandscapeLeft => {
            CGAffineTransform::make_rotation(-std::f32::consts::FRAC_PI_2)
        }
        UIInterfaceOrientationLandscapeRight => {
            CGAffineTransform::make_rotation(std::f32::consts::FRAC_PI_2)
        }
        _ => crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransformIdentity,
    };
    let frame: CGRect = msg![env; window frame];
    () = msg![env; view setTransform:transform];
    () = msg![env; view setFrame:frame];
}

/// Early UIKit applications commonly install their root view directly on
/// UIWindow. A game with no such controller owns its own GL orientation.
pub(crate) fn rotate_for_device(env: &mut Environment, orientation: i32) {
    let next = match orientation {
        1 => DeviceOrientation::Portrait,
        2 => DeviceOrientation::PortraitUpsideDown,
        3 => DeviceOrientation::LandscapeLeft,
        4 => DeviceOrientation::LandscapeRight,
        _ => return,
    };
    if env.window().current_rotation() == next {
        return;
    }
    let Some(window) = env.framework_state.uikit.ui_view.ui_window.key_window else {
        return;
    };
    let target = env
        .objc
        .borrow::<UIViewHostObject>(window)
        .subviews
        .iter()
        .rev()
        .find_map(|&view| {
            let controller = env.objc.borrow::<UIViewHostObject>(view).view_controller;
            (controller != nil).then_some((view, controller))
        });
    let Some((view, controller)) = target else {
        return;
    };
    // UIKit callbacks can replace the active hierarchy. Retain it while
    // calling out, and never transform a view that has since been detached.
    retain(env, window);
    retain(env, view);
    retain(env, controller);
    let supported: bool = msg![env; controller shouldAutorotateToInterfaceOrientation:orientation];
    if supported {
        let application: id = msg_class![env; UIApplication sharedApplication];
        let previous: i32 = msg![env; application statusBarOrientation];
        let duration = 0.0f64;
        () = msg![env; controller willRotateToInterfaceOrientation:orientation duration:duration];
        if env.framework_state.uikit.ui_view.ui_window.key_window == Some(window)
            && env.objc.borrow::<UIViewHostObject>(view).superview == window
        {
            env.window_mut().rotate_device(next);
            orient_view(env, window, view, orientation);
            () = msg![env; controller willAnimateRotationToInterfaceOrientation:orientation duration:duration];
            () = msg![env; controller didRotateFromInterfaceOrientation:previous];
        }
    }
    release(env, controller);
    release(env, view);
    release(env, window);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIWindow: UIView

// TODO: more?

- (id)initWithFrame:(CGRect)frame {
    let this = msg_super![env; this initWithFrame:frame];
    // Undocumented: windows seem to be hidden by default on iOS, unlike views.
    // Super call to bypass the overriden setter on this class, which would post
    // a notification.
    () = msg_super![env; this setHidden:true];

    env.framework_state.uikit.ui_view.ui_window.bring_forward(this);

    this
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    let this = msg_super![env; this initWithCoder:coder];
    // Undocumented: windows seem to be hidden by default on iOS, unlike views.
    // Super call to bypass the overriden setter on this class, which would post
    // a notification.
    () = msg_super![env; this setHidden:true];

    env.framework_state.uikit.ui_view.ui_window.bring_forward(this);

    this
}

- (())dealloc {
    if let Some(key_window) = env.framework_state.uikit.ui_view.ui_window.key_window {
        if key_window == this {
            env.framework_state.uikit.ui_view.ui_window.key_window = None;
        }
    }
    let state = &mut env.framework_state.uikit.ui_view.ui_window;
    state.windows.retain(|&window| window != this);
    state.levels.remove(&this);
    msg_super![env; this dealloc]
}

- (f32)windowLevel {
    env.framework_state.uikit.ui_view.ui_window.level(this)
}

- (())setWindowLevel:(f32)level {
    let state = &mut env.framework_state.uikit.ui_view.ui_window;
    if level.is_finite() && state.level(this) != level {
        state.levels.insert(this, level);
        if state.windows.contains(&this) { state.bring_forward(this); }
    }
}

- (())setHidden:(bool)is_hidden {
    if !is_hidden && msg![env; this isHidden] {
        crate::frameworks::opengles::preserve_fullscreen_frame(env);
    }
    () = msg_super![env; this setHidden:is_hidden];

    // TODO: post UIWindowDidBecomeVisibleNotification,
    //            UIWindowDidBecomeHiddenNotification
    log_dbg!("[(UIWindow*){:?} setHidden:{:?}]", this, is_hidden);
}

- (())makeKeyWindow {
    // TODO: post UIWindowDidResignKeyNotification for previous key window
    env.framework_state.uikit.ui_view.ui_window.key_window = Some(this);

    let center: id = msg_class![env; NSNotificationCenter defaultCenter];
    let notif_name = ns_string::get_static_str(env, UIWindowDidBecomeKeyNotification);
    () = msg![env; center postNotificationName:notif_name object:this userInfo:nil];
}

- (bool)isKeyWindow {
    env.framework_state.uikit.ui_view.ui_window.key_window == Some(this)
}

- (())makeKeyAndVisible {
    // TODO: We don't currently have send any non-touch events to windows,
    // so there's no meaning in it yet.

    env.framework_state.uikit.ui_view.ui_window.bring_forward(this);

    () = msg![env; this makeKeyWindow];

    // TODO: post UIWindowDidBecomeVisibleNotification
    () = msg![env; this setHidden:false];
}

// We only model the single main screen
- (id)screen {
    msg_class![env; UIScreen mainScreen]
}
- (())setScreen:(id)screen {
    log_dbg!("[(UIWindow*){:?} setScreen:{:?}]", this, screen);
}

// UIResponder implementation
// From the Apple UIView docs regarding [UIResponder nextResponder]:
// "UIWindow returns the application object."
- (id)nextResponder {
    msg_class![env; UIApplication sharedApplication]
}

- (())addSubview:(id)view {
    log_dbg!("[(UIWindow*){:?} addSubview:{:?}] => ()", this, view);

    if view == nil || env.objc.borrow::<UIViewHostObject>(view).view_controller == nil {
        () = msg_super![env; this addSubview:view];
        return;
    }

    // Below we treat a special case of adding view controller's view
    // to a window, in order to generate display related notifications

    if env.objc.borrow::<UIViewHostObject>(this).subviews.contains(&view) {
        // For the case of existing view hidden by another view,
        // we need to delay a below sequence up until obstructions are removed
        log!("TODO: case of existing view hidden by another view for sending view[Will,Did]Appear");
    }

    let vc = env.objc.borrow::<UIViewHostObject>(view).view_controller;
    () = msg![env; vc viewWillAppear:false];
    () = msg_super![env; this addSubview:view];
    () = msg![env; vc viewDidAppear:false];

    // Use the same geometry for launch orientation and later device events.
    if let Some(orientation) = match env.window.as_ref().unwrap().current_rotation() {
        crate::window::DeviceOrientation::PortraitUpsideDown => Some(UIDeviceOrientationPortraitUpsideDown),
        crate::window::DeviceOrientation::LandscapeLeft => Some(UIDeviceOrientationLandscapeLeft),
        crate::window::DeviceOrientation::LandscapeRight => Some(UIDeviceOrientationLandscapeRight),
        // Portrait is the default so we don't do anything here.
        crate::window::DeviceOrientation::Portrait => None,
    } {
        // (UIInterfaceOrientation and UIDeviceOrientation are compatible enums,
        //  here we use whichever is clearer contextually.)
        let should = msg![env; vc shouldAutorotateToInterfaceOrientation:orientation];
        log_dbg!("[{:?} shouldAutorotateToInterfaceOrientation:{:?}] => {:?}", vc, orientation, should);
        if should {
            orient_view(env, this, view, orientation);
        }
    }
}

- (CGPoint)convertPoint:(CGPoint)point
             fromWindow:(id)other { // UIWindow*
    let this_layer: id = msg![env; this layer];
    // Resolves to nil if other is nil.
    let other_layer: id = msg![env; other layer];
    msg![env; this_layer convertPoint:point fromLayer:other_layer]
}
- (CGPoint)convertPoint:(CGPoint)point
               toWindow:(id)other { // UIWindow*
    let this_layer: id = msg![env; this layer];
    // Resolves to nil if other is nil.
    let other_layer: id = msg![env; other layer];
    msg![env; this_layer convertPoint:point toLayer:other_layer]
}

@end

};

/// Window life-cycle notifications
/// TODO: more notifications
const UIWindowDidBecomeKeyNotification: &str = "UIWindowDidBecomeKeyNotification";
/// Keyboard notifications
/// TODO: more keyboard notifications
pub const UIKeyboardWillShowNotification: &str = "UIKeyboardWillShowNotification";
pub const UIKeyboardDidShowNotification: &str = "UIKeyboardDidShowNotification";
pub const UIKeyboardWillHideNotification: &str = "UIKeyboardWillHideNotification";
pub const UIKeyboardDidHideNotification: &str = "UIKeyboardDidHideNotification";
pub const UIKeyboardBoundsUserInfoKey: &str = "UIKeyboardBoundsUserInfoKey";

pub const CONSTANTS: ConstantExports = &[
    (
        "_UIWindowLevelNormal",
        HostConstant::Custom(|env| env.mem.alloc_and_write(NORMAL).cast_void().cast_const()),
    ),
    (
        "_UIWindowLevelStatusBar",
        HostConstant::Custom(|env| env.mem.alloc_and_write(STATUS_BAR).cast_void().cast_const()),
    ),
    (
        "_UIWindowLevelAlert",
        HostConstant::Custom(|env| env.mem.alloc_and_write(ALERT).cast_void().cast_const()),
    ),
    (
        "_UIWindowDidBecomeKeyNotification",
        HostConstant::NSString(UIWindowDidBecomeKeyNotification),
    ),
    (
        "_UIKeyboardWillShowNotification",
        HostConstant::NSString(UIKeyboardWillShowNotification),
    ),
    (
        "_UIKeyboardDidShowNotification",
        HostConstant::NSString(UIKeyboardDidShowNotification),
    ),
    (
        "_UIKeyboardWillHideNotification",
        HostConstant::NSString(UIKeyboardWillHideNotification),
    ),
    (
        "_UIKeyboardDidHideNotification",
        HostConstant::NSString(UIKeyboardDidHideNotification),
    ),
    (
        "_UIKeyboardBoundsUserInfoKey",
        HostConstant::NSString(UIKeyboardBoundsUserInfoKey),
    ),
];
