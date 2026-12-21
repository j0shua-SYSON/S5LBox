/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Shared UITextField and UITextView editing and keyboard lifecycle.
use super::ui_window::{
    UIKeyboardDidHideNotification, UIKeyboardDidShowNotification, UIKeyboardWillHideNotification,
    UIKeyboardWillShowNotification,
};
use crate::frameworks::foundation::{ns_string, NSRange};
use crate::host::{set_keyboard_traits, KeyboardTraits};
use crate::objc::{id, msg, msg_class, nil, release};
use crate::Environment;
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn responds(env: &mut Environment, delegate: id, name: &str) -> bool {
    if delegate == nil {
        return false;
    }
    let selector = env
        .objc
        .register_host_selector(name.to_owned(), &mut env.mem);
    msg![env; delegate respondsToSelector:selector]
}

pub(super) fn notify(env: &mut Environment, this: id, name: &'static str) {
    let center: id = msg_class![env; NSNotificationCenter defaultCenter];
    let name = ns_string::get_static_str(env, name);
    () = msg![env; center postNotificationName:name object:this userInfo:nil];
}

pub(super) fn active(env: &Environment, this: id) -> bool {
    env.framework_state.uikit.ui_responder.first_responder == this
}

pub(super) fn begin(env: &mut Environment, this: id, traits: KeyboardTraits) -> bool {
    let previous = env.framework_state.uikit.ui_responder.first_responder;
    if previous == this {
        return true;
    }
    if previous != nil && !msg![env; previous resignFirstResponder] {
        return false;
    }
    // A delegate can move focus to a third control as it resigns.
    if env.framework_state.uikit.ui_responder.first_responder != nil {
        return active(env, this);
    }
    env.framework_state.uikit.ui_responder.first_responder = this;
    notify(env, this, UIKeyboardWillShowNotification);
    if !active(env, this) {
        return false;
    }
    refresh(env, this, traits);
    if env.window.is_some() {
        env.on_parent_stack_in_coroutine(|window, _| window.start_text_input());
    }
    notify(env, this, UIKeyboardDidShowNotification);
    active(env, this)
}

pub(super) fn refresh(env: &mut Environment, this: id, mut traits: KeyboardTraits) {
    if active(env, this) {
        traits.has_text = msg![env; this hasText];
        set_keyboard_traits(traits);
    }
}

// Destruction must remove the weak first responder without invoking the guest
// object's delegates, even if no explicit resignFirstResponder was sent.
pub(super) fn detach(env: &mut Environment, this: id) {
    if !active(env, this) {
        return;
    }
    env.framework_state.uikit.ui_responder.first_responder = nil;
    if env.window.is_some() {
        env.on_parent_stack_in_coroutine(|window, _| window.stop_text_input());
    }
}

pub(super) fn end(env: &mut Environment, this: id) {
    notify(env, this, UIKeyboardWillHideNotification);
    detach(env, this);
    notify(env, this, UIKeyboardDidHideNotification);
}

pub(super) fn decode_traits(
    env: &mut Environment,
    coder: id,
    mut traits: KeyboardTraits,
) -> KeyboardTraits {
    for (name, target) in [
        ("UIKeyboardType", &mut traits.kind),
        ("UIKeyboardAppearance", &mut traits.appearance),
        ("UIReturnKeyType", &mut traits.return_key),
        ("UIAutocapitalizationType", &mut traits.capitalization),
        ("UIAutocorrectionType", &mut traits.correction),
    ] {
        let key = ns_string::get_static_str(env, name);
        if msg![env; coder containsValueForKey:key] {
            *target = msg![env; coder decodeIntForKey:key];
        }
    }
    let key = ns_string::get_static_str(env, "UIEnablesReturnKeyAutomatically");
    traits.automatic_return = msg![env; coder decodeBoolForKey:key];
    let key = ns_string::get_static_str(env, "UISecureTextEntry");
    traits.secure = msg![env; coder decodeBoolForKey:key];
    traits
}

pub(super) fn string(env: &mut Environment, text: id) -> String {
    if text == nil {
        String::new()
    } else {
        ns_string::to_rust_string(env, text).into_owned()
    }
}

pub(super) fn display_text(env: &mut Environment, text: id, secure: bool) -> id {
    if secure && text != nil {
        let text = string(env, text);
        let masked = text
            .graphemes(true)
            .map(|g| if g == "\n" { '\n' } else { '•' })
            .collect();
        ns_string::from_rust_string(env, masked)
    } else {
        msg![env; text copy]
    }
}

/// Resolve guest UTF-16 selection offsets to complete graphemes in UTF-8.
/// Backspace removes the selection, or the preceding character at a caret.
pub(super) fn selection(
    text: &str,
    start: u32,
    length: u32,
    backspace: bool,
) -> (std::ops::Range<usize>, NSRange) {
    let end = start.saturating_add(length);
    let mut offset = 0;
    let mut left = (0, 0);
    let mut previous = left;
    for (byte, grapheme) in text.grapheme_indices(true) {
        let next = offset + grapheme.encode_utf16().count() as u32;
        if start >= next {
            previous = left;
            left = (byte + grapheme.len(), next);
        }
        offset = next;
        if offset >= end {
            if length > 0 && end > left.1 {
                return (
                    left.0..byte + grapheme.len(),
                    NSRange {
                        location: left.1,
                        length: offset - left.1,
                    },
                );
            }
            break;
        }
    }
    let right = if length > 0 {
        (text.len(), offset)
    } else {
        left
    };
    if backspace && length == 0 {
        left = previous;
    }
    (
        left.0..right.0,
        NSRange {
            location: left.1,
            length: right.1 - left.1,
        },
    )
}

pub(super) fn replace(
    env: &mut Environment,
    this: id,
    mut text: String,
    bytes: std::ops::Range<usize>,
    replacement: &str,
) {
    text.replace_range(bytes, replacement);
    let result = ns_string::from_rust_string(env, text);
    () = msg![env; this setText:result];
    release(env, result);
}
