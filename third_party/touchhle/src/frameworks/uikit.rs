/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The UIKit framework.
//!
//! For the time being the focus of this project is on running games, which are
//! likely to use UIKit in very simple and limited ways, so this implementation
//! will probably take a lot of shortcuts.

use crate::{msg, Environment};
use std::time::Instant;

pub mod ui_accelerometer;
pub mod ui_activity_indicator_view;
pub mod ui_application;
pub mod ui_color;
pub mod ui_device;
pub mod ui_event;
pub mod ui_font;
pub mod ui_geometry;
pub mod ui_graphics;
pub mod ui_image;
pub mod ui_image_picker_controller;
pub mod ui_local_notification;
pub mod ui_nib;
pub mod ui_pasteboard;
pub mod ui_navigation_bar;
pub mod ui_progress_view;
pub mod ui_responder;
pub mod ui_screen;
pub mod ui_touch;
pub mod ui_tap_gesture_recognizer;
pub mod ui_tab_bar;
pub mod ui_toolbar;
pub mod ui_view;
pub mod ui_view_controller;

// Only the embedded-window tests register this controller. It accepts both
// landscape orientations and portrait, and uses its tag to record callbacks.
#[cfg(all(test, feature = "native-window"))]
const ROTATION_PROBE: crate::objc::ClassExports = crate::objc::objc_classes! {
    (env, this, _cmd);
    @implementation _RotationProbe: UIViewController
    - (bool)shouldAutorotateToInterfaceOrientation:(i32)next {
        next != 2
    }
    - (())willRotateToInterfaceOrientation:(i32)next duration:(f64)_duration {
        let view: crate::objc::id = msg![env; this view];
        () = msg![env; view setTag:next];
    }
    - (())didRotateFromInterfaceOrientation:(i32)previous {
        let view: crate::objc::id = msg![env; this view];
        let next: i32 = msg![env; view tag];
        let pair = previous * 10 + next;
        () = msg![env; view setTag:pair];
    }
    @end
};

pub const DYLIB: crate::dyld::HostDylib = crate::dyld::HostDylib {
    path: "/System/Library/Frameworks/UIKit.framework/UIKit",
    aliases: &[],
    class_exports: &[
        ui_accelerometer::CLASSES,
        ui_activity_indicator_view::CLASSES,
        ui_application::CLASSES,
        ui_color::CLASSES,
        ui_device::CLASSES,
        ui_event::CLASSES,
        ui_font::CLASSES,
        ui_image::CLASSES,
        ui_image_picker_controller::CLASSES,
        ui_local_notification::CLASSES,
        ui_nib::CLASSES,
        ui_pasteboard::CLASSES,
        ui_navigation_bar::CLASSES,
        ui_progress_view::CLASSES,
        ui_responder::CLASSES,
        ui_screen::CLASSES,
        ui_touch::CLASSES,
        ui_tap_gesture_recognizer::CLASSES,
        ui_toolbar::CLASSES,
        ui_tab_bar::CLASSES,
        ui_view::CLASSES,
        ui_view::ui_alert_view::CLASSES,
        ui_view::ui_control::CLASSES,
        ui_view::ui_control::ui_button::CLASSES,
        ui_view::ui_control::ui_segmented_control::CLASSES,
        ui_view::ui_control::ui_slider::CLASSES,
        ui_view::ui_control::ui_text_field::CLASSES,
        ui_view::ui_control::ui_switch::CLASSES,
        ui_view::ui_image_view::CLASSES,
        ui_view::ui_label::CLASSES,
        ui_view::ui_page_control::CLASSES,
        ui_view::ui_picker_view::CLASSES,
        ui_view::ui_scroll_view::CLASSES,
        ui_view::ui_scroll_view::ui_table_view::CLASSES,
        ui_view::ui_scroll_view::ui_text_view::CLASSES,
        ui_view::ui_search_bar::CLASSES,
        ui_view::ui_web_view::CLASSES,
        ui_view::ui_window::CLASSES,
        ui_view_controller::CLASSES,
        #[cfg(all(test, feature = "native-window"))]
        ROTATION_PROBE,
        ui_view_controller::ui_navigation_controller::CLASSES,
        ui_view_controller::ui_tab_bar_controller::CLASSES,
        ui_view_controller::ui_table_view_controller::CLASSES,
    ],
    constant_exports: &[
        ui_application::CONSTANTS,
        ui_device::CONSTANTS,
        ui_geometry::CONSTANTS,
        ui_view::ui_control::ui_text_field::CONSTANTS,
        ui_view::ui_scroll_view::ui_text_view::CONSTANTS,
        ui_view::ui_window::CONSTANTS,
    ],
    function_exports: &[
        ui_application::FUNCTIONS,
        ui_geometry::FUNCTIONS,
        ui_graphics::FUNCTIONS,
        ui_image::FUNCTIONS,
    ],
};

#[derive(Default)]
pub struct State {
    ui_accelerometer: ui_accelerometer::State,
    ui_application: ui_application::State,
    ui_color: ui_color::State,
    ui_device: ui_device::State,
    ui_font: ui_font::State,
    ui_graphics: ui_graphics::State,
    ui_image: ui_image::State,
    ui_screen: ui_screen::State,
    ui_touch: ui_touch::State,
    pub ui_view: ui_view::State,
    ui_responder: ui_responder::State,
}

/// For use by `NSRunLoop`: handles any events that have queued up.
///
/// Returns the next time this function must be called, if any, e.g. the next
/// time an accelerometer input is due.
pub fn handle_events(env: &mut Environment) -> Option<Instant> {
    use crate::window::Event;
    use crate::window::TextInputEvent;

    // NSRunLoop will never call this function in headless mode.
    while let Some(event) = env.window_mut().pop_event() {
        match event {
            Event::Quit => {
                echo!("User requested quit, exiting.");
                ui_application::exit(env);
            }
            Event::TouchesDown(..)
            | Event::TouchesMove(..)
            | Event::TouchesUp(..)
            | Event::TouchesCancel(..) => ui_touch::handle_event(env, event),
            Event::InterfaceOrientation(orientation) => {
                ui_device::host_orientation_changed(env, orientation);
            }
            Event::AppWillResignActive => {
                // Getting this event means touchHLE is becoming inactive, e.g.
                // due to switching apps. The obvious way to handle this would
                // be to just send `applicationWillResignActive:` to the
                // UIApplicationDelegate. However:
                // - touchHLE's event loop can't handle an inactive app well
                //   right now. For example, audio isn't paused.
                // - touchHLE's event loop can't handle the subsequent
                //   termination of an app right now: it doesn't manage to send
                //   the `applicationWillTerminate:` message in time. This can
                //   mean loss of data!
                // Therefore, for the moment we will simulate the early iOS
                // behavior where switching app usually resulted in termination.
                // We can usually handle this in time, so there won't be data
                // loss, nor problems with background resource usage or audio.
                // TODO: Handle this better.
                log!("Handling app-will-resign-active event: exiting.");
                ui_application::interrupted(env);
            }
            Event::AppWillTerminate => {
                log!("Handling app-will-terminate event.");
                ui_application::exit(env);
            }
            Event::EnterDebugger => {
                if env.is_debugging_enabled() {
                    log!("Handling EnterDebugger event: entering debugger.");
                    env.enter_debugger(/* reason: */ None);
                } else {
                    log!("Ignoring EnterDebugger event: no debugger connected.");
                }
            }
            Event::TextInput(text_event) => {
                let responder = env.framework_state.uikit.ui_responder.first_responder;
                if responder.is_null() { continue; }
                use crate::frameworks::foundation::ns_string;
                match text_event {
                    TextInputEvent::Text(text) => {
                        let text = ns_string::from_rust_string(env, text);
                        () = msg![env; responder insertText:text];
                        crate::objc::release(env, text);
                    }
                    TextInputEvent::Backspace => () = msg![env; responder deleteBackward],
                    TextInputEvent::Return => {
                        let newline = ns_string::get_static_str(env, "\n");
                        () = msg![env; responder insertText:newline];
                    }
                }
            }
        }
    }

    ui_accelerometer::handle_accelerometer(env)
}
