/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Search field, prompt and cancel control for iPhone OS 3 apps.

use super::text_input::responds;
use super::ui_control::{UIControlEventEditingChanged, UIControlEventTouchUpInside};
use super::UIViewHostObject;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string::get_static_str, NSInteger, NSRange};
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct SearchBar {
    superclass: UIViewHostObject,
    delegate: id, // weak
    // Retained by the view hierarchy.
    field: id,
    prompt: id,
    cancel: id,
    shows_cancel: bool,
    style: NSInteger,
}
impl_HostObject_with_superclass!(SearchBar);

fn layout(env: &mut Environment, bar: id) {
    let &SearchBar { field, prompt, cancel, shows_cancel, .. } = env.objc.borrow(bar);
    if field == nil { return; }
    let bounds: CGRect = msg![env; bar bounds];
    let size = bounds.size;
    let title: id = msg![env; prompt text];
    let has_prompt = title != nil && size.height > 48.0;
    let top = if has_prompt { (size.height - 38.0).min(22.0) } else { 0.0 };
    let height = (size.height - top - 8.0).clamp(0.0, 32.0);
    let y = bounds.origin.y + top + (size.height - top - height) / 2.0;
    let left = bounds.origin.x + 8.0;
    let width = (size.width - 16.0).max(0.0);
    let button = if shows_cancel { width.min(72.0) } else { 0.0 };
    () = msg![env; prompt setHidden:(!has_prompt)];
    () = msg![env; prompt setFrame:(CGRect {
        origin: CGPoint { x: left, y: bounds.origin.y + 2.0 },
        size: CGSize { width, height: top },
    })];
    () = msg![env; field setFrame:(CGRect {
        origin: CGPoint { x: left, y },
        size: CGSize { width: width - button, height },
    })];
    () = msg![env; cancel setHidden:(!shows_cancel)];
    if shows_cancel {
        () = msg![env; cancel setFrame:(CGRect {
            origin: CGPoint { x: left + width - button + 4.0, y },
            size: CGSize { width: (button - 4.0).max(0.0), height },
        })];
    }
}

fn setup(env: &mut Environment, bar: id) {
    let field: id = msg_class![env; UITextField new];
    () = msg![env; field setDelegate:bar];
    () = msg![env; field setReturnKeyType:6i32]; // UIReturnKeySearch
    () = msg![env; field setEnablesReturnKeyAutomatically:true];
    () = msg![env; field setAutocapitalizationType:0i32];
    () = msg![env; field setAutocorrectionType:1i32];
    let changed = env.objc.register_host_selector("_touchHLESearchChanged:".into(), &mut env.mem);
    () = msg![env; field addTarget:bar action:changed forControlEvents:UIControlEventEditingChanged];
    let prompt: id = msg_class![env; UILabel new];
    let clear: id = msg_class![env; UIColor clearColor];
    let white: id = msg_class![env; UIColor whiteColor];
    let font: id = msg_class![env; UIFont boldSystemFontOfSize:13.0f32];
    () = msg![env; prompt setFont:font];
    () = msg![env; prompt setTextAlignment:1i32];
    () = msg![env; prompt setBackgroundColor:clear];
    () = msg![env; prompt setTextColor:white];
    let cancel: id = msg_class![env; UIButton buttonWithType:1i32];
    let title = get_static_str(env, "Cancel");
    () = msg![env; cancel setTitle:title forState:0u32];
    let action = env.objc.register_host_selector("_touchHLECancel:".into(), &mut env.mem);
    () = msg![env; cancel addTarget:bar action:action forControlEvents:UIControlEventTouchUpInside];
    let color: id = msg_class![env; UIColor colorWithRed:0.35f32 green:0.43f32 blue:0.55f32 alpha:1.0f32];
    () = msg![env; bar setBackgroundColor:color];
    let state = env.objc.borrow_mut::<SearchBar>(bar);
    state.field = field;
    state.prompt = prompt;
    state.cancel = cancel;
    for child in [field, prompt, cancel] { () = msg![env; bar addSubview:child]; }
    release(env, field);
    release(env, prompt);
    layout(env, bar);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation UISearchBar: UIView
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<SearchBar>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    setup(env, this);
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    setup(env, this);
    let prompt: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIPrompt"))];
    let placeholder: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIPlaceholder"))];
    let text: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIText"))];
    let cancel: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UIShowsCancelButton"))];
    () = msg![env; this setPrompt:prompt];
    () = msg![env; this setPlaceholder:placeholder];
    () = msg![env; this setText:text];
    () = msg![env; this setShowsCancelButton:cancel];
    let field = env.objc.borrow::<SearchBar>(this).field;
    let key = get_static_str(env,"UIKeyboardType");
    if msg![env; coder containsValueForKey:key] {
        let value: NSInteger = msg![env; coder decodeIntegerForKey:key];
        () = msg![env; field setKeyboardType:value];
    }
    let key = get_static_str(env,"UIAutocapitalizationType");
    if msg![env; coder containsValueForKey:key] {
        let value: NSInteger = msg![env; coder decodeIntegerForKey:key];
        () = msg![env; field setAutocapitalizationType:value];
    }
    this
}
- (())layoutSubviews { layout(env, this); }
- (CGSize)sizeThatFits:(CGSize)size {
    let prompt: id = msg![env; this prompt];
    CGSize { width: size.width, height: if prompt == nil { 44.0 } else { 64.0 } }
}
- (())sizeToFit {
    let mut frame: CGRect = msg![env; this frame];
    frame.size = msg![env; this sizeThatFits:(frame.size)];
    () = msg![env; this setFrame:frame];
    layout(env, this);
}
- (id)delegate { env.objc.borrow::<SearchBar>(this).delegate }
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<SearchBar>(this).delegate = delegate; }
- (bool)showsCancelButton { env.objc.borrow::<SearchBar>(this).shows_cancel }
- (())setShowsCancelButton:(bool)value {
    () = msg![env; this setShowsCancelButton:value animated:false];
}
- (())setShowsCancelButton:(bool)value animated:(bool)_animated {
    env.objc.borrow_mut::<SearchBar>(this).shows_cancel = value;
    layout(env, this);
}
- (id)prompt {
    let label = env.objc.borrow::<SearchBar>(this).prompt;
    msg![env; label text]
}
- (())setPrompt:(id)prompt {
    let label = env.objc.borrow::<SearchBar>(this).prompt;
    () = msg![env; label setText:prompt];
    layout(env, this);
}
- (NSInteger)barStyle { env.objc.borrow::<SearchBar>(this).style }
- (())setBarStyle:(NSInteger)style {
    env.objc.borrow_mut::<SearchBar>(this).style = style;
    let color: id = if style == 0 {
        msg_class![env; UIColor colorWithRed:0.35f32 green:0.43f32 blue:0.55f32 alpha:1.0f32]
    } else {
        msg_class![env; UIColor blackColor]
    };
    () = msg![env; this setBackgroundColor:color];
}
- (())setTintColor:(id)color { () = msg![env; this setBackgroundColor:color]; }
- (id)tintColor { msg![env; this backgroundColor] }
- (id)text {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field text]
}
- (())setText:(id)value {
    let field = env.objc.borrow::<SearchBar>(this).field;
    () = msg![env; field setText:value];
}
- (id)placeholder {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field placeholder]
}
- (())setPlaceholder:(id)value {
    let field = env.objc.borrow::<SearchBar>(this).field;
    () = msg![env; field setPlaceholder:value];
}
- (NSInteger)keyboardType {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field keyboardType]
}
- (())setKeyboardType:(NSInteger)value {
    let field = env.objc.borrow::<SearchBar>(this).field;
    () = msg![env; field setKeyboardType:value];
}
- (NSInteger)autocapitalizationType {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field autocapitalizationType]
}
- (())setAutocapitalizationType:(NSInteger)value {
    let field = env.objc.borrow::<SearchBar>(this).field;
    () = msg![env; field setAutocapitalizationType:value];
}
- (NSInteger)autocorrectionType {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field autocorrectionType]
}
- (())setAutocorrectionType:(NSInteger)value {
    let field = env.objc.borrow::<SearchBar>(this).field;
    () = msg![env; field setAutocorrectionType:value];
}
- (bool)canBecomeFirstResponder {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field canBecomeFirstResponder]
}
- (bool)isFirstResponder {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field isFirstResponder]
}
- (bool)becomeFirstResponder {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field becomeFirstResponder]
}
- (bool)resignFirstResponder {
    let field = env.objc.borrow::<SearchBar>(this).field;
    msg![env; field resignFirstResponder]
}
- (bool)textFieldShouldBeginEditing:(id)_sender {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    !responds(env, delegate, "searchBarShouldBeginEditing:") || msg![env; delegate searchBarShouldBeginEditing:this]
}
- (bool)textFieldShouldEndEditing:(id)_sender {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    !responds(env, delegate, "searchBarShouldEndEditing:") || msg![env; delegate searchBarShouldEndEditing:this]
}
- (())textFieldDidBeginEditing:(id)_sender {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    if responds(env, delegate, "searchBarTextDidBeginEditing:") {
        () = msg![env; delegate searchBarTextDidBeginEditing:this];
    }
}
- (())textFieldDidEndEditing:(id)_sender {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    if responds(env, delegate, "searchBarTextDidEndEditing:") {
        () = msg![env; delegate searchBarTextDidEndEditing:this];
    }
}
- (())_touchHLECancel:(id)_sender {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    if responds(env, delegate, "searchBarCancelButtonClicked:") {
        () = msg![env; delegate searchBarCancelButtonClicked:this];
    }
}
- (bool)textField:(id)_field shouldChangeCharactersInRange:(NSRange)range replacementString:(id)text {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    !responds(env, delegate, "searchBar:shouldChangeTextInRange:replacementText:")
        || msg![env; delegate searchBar:this shouldChangeTextInRange:range replacementText:text]
}
- (())_touchHLESearchChanged:(id)field {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    if responds(env, delegate, "searchBar:textDidChange:") {
        let text: id = msg![env; field text];
        () = msg![env; delegate searchBar:this textDidChange:text];
    }
}
- (bool)textFieldShouldReturn:(id)_field {
    let delegate = env.objc.borrow::<SearchBar>(this).delegate;
    if responds(env, delegate, "searchBarSearchButtonClicked:") {
        () = msg![env; delegate searchBarSearchButtonClicked:this];
    }
    true
}
- (())dealloc {
    let &SearchBar { field, cancel, .. } = env.objc.borrow(this);
    () = msg![env; field setDelegate:nil];
    let changed = env.objc.register_host_selector("_touchHLESearchChanged:".into(), &mut env.mem);
    () = msg![env; field removeTarget:this action:changed forControlEvents:UIControlEventEditingChanged];
    let action = env.objc.register_host_selector("_touchHLECancel:".into(), &mut env.mem);
    () = msg![env; cancel removeTarget:this action:action forControlEvents:UIControlEventTouchUpInside];
    () = msg_super![env; this dealloc];
}
@end
};
