/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UITextField`.
//!
//! Useful resources:
//! - [UITextFieldDelegate overview](https://developer.apple.com/documentation/uikit/uitextfielddelegate?language=objc)

use super::super::text_input;
use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect};
use crate::frameworks::foundation::{ns_string, NSInteger, NSUInteger};
use crate::frameworks::uikit::ui_font::{UITextAlignment, UITextAlignmentLeft};
use crate::host::KeyboardTraits;
use crate::impl_HostObject_with_superclass;
use crate::objc::{
    id, msg, msg_class, msg_super, nil, objc_classes, release, retain, todo_objc_setter, ClassExports,
    NSZonePtr,
};
use crate::Environment;

const UITextFieldTextDidBeginEditingNotification: &str = "UITextFieldTextDidBeginEditingNotification";
const UITextFieldTextDidEndEditingNotification: &str = "UITextFieldTextDidEndEditingNotification";
const UITextFieldTextDidChangeNotification: &str = "UITextFieldTextDidChangeNotification";

pub const CONSTANTS: ConstantExports = &[
    (
        "_UITextFieldTextDidBeginEditingNotification",
        HostConstant::NSString(UITextFieldTextDidBeginEditingNotification),
    ),
    (
        "_UITextFieldTextDidEndEditingNotification",
        HostConstant::NSString(UITextFieldTextDidEndEditingNotification),
    ),
    (
        "_UITextFieldTextDidChangeNotification",
        HostConstant::NSString(UITextFieldTextDidChangeNotification),
    ),
];

#[derive(Clone, Copy)]
struct Accessory {
    view: id,
    mode: NSInteger,
}

struct UITextFieldHostObject {
    accessories: [Accessory; 2],
    superclass: super::UIControlHostObject,
    delegate: id,
    text_label: id,
    text: id,
    placeholder: id,
    color: id,
    traits: KeyboardTraits,
    clear_on_begin: bool,
    clear_button_mode: NSInteger,
    border_style: NSInteger,
}
impl_HostObject_with_superclass!(UITextFieldHostObject);
impl Default for UITextFieldHostObject {
    fn default() -> Self {
        Self {
            superclass: Default::default(),
            accessories: [Accessory { view: nil, mode: 0 }; 2],
            delegate: nil,
            text_label: nil,
            text: nil,
            placeholder: nil,
            color: nil,
            traits: KeyboardTraits::default(),
            clear_on_begin: false,
            clear_button_mode: 0,
            border_style: 0,
        }
    }
}

fn set_accessory(env: &mut Environment, field: id, side: usize, view: id) {
    let previous = env.objc.borrow::<UITextFieldHostObject>(field).accessories[side].view;
    if previous == view {
        return;
    }
    retain(env, view);
    env.objc
        .borrow_mut::<UITextFieldHostObject>(field)
        .accessories[side]
        .view = view;
    if previous != nil {
        () = msg![env; previous removeFromSuperview];
        release(env, previous);
    }
    if view != nil {
        () = msg![env; field addSubview:view];
    }
    layout_field(env, field);
}

fn layout_field(env: &mut Environment, field: id) {
    let &UITextFieldHostObject {
        text_label,
        accessories,
        ..
    } = env.objc.borrow(field);
    let editing = text_input::active(env, field);
    let mut area: CGRect = msg![env; field bounds];
    for (side, Accessory { view, mode }) in accessories.into_iter().enumerate() {
        if view == nil {
            continue;
        }
        let visible = match mode {
            1 => editing,
            2 => !editing,
            3 => true,
            _ => false,
        };
        let hidden = !visible;
        () = msg![env; view setHidden:hidden];
        if !visible {
            continue;
        }
        let mut frame: CGRect = msg![env; view frame];
        let width = frame.size.width.min(area.size.width).max(0.0);
        frame.origin.y = area.origin.y + (area.size.height - frame.size.height) / 2.0;
        area.size.width -= width;
        frame.origin.x = area.origin.x;
        if side == 0 {
            area.origin.x += width;
        } else {
            frame.origin.x += area.size.width;
        }
        () = msg![env; view setFrame:frame];
    }
    () = msg![env; text_label setFrame:area];
}

fn update_label(env: &mut Environment, this: id) {
    let &UITextFieldHostObject {
        text_label,
        text,
        placeholder,
        traits,
        color,
        ..
    } = env.objc.borrow(this);
    let length: NSUInteger = msg![env; text length];
    if length == 0 && placeholder != nil {
        let gray: id = msg_class![env; UIColor lightGrayColor];
        () = msg![env; text_label setTextColor:gray];
        () = msg![env; text_label setText:placeholder];
    } else {
        let display = text_input::display_text(env, text, traits.secure);
        () = msg![env; text_label setTextColor:color];
        () = msg![env; text_label setText:display];
        release(env, display);
    }
}

fn add_label(env: &mut Environment, this: id) {
    let label: id = msg_class![env; UILabel new];
    let clear: id = msg_class![env; UIColor clearColor];
    () = msg![env; label setBackgroundColor:clear];
    () = msg![env; label setUserInteractionEnabled:false];
    () = msg![env; label setTextAlignment:UITextAlignmentLeft];
    env.objc.borrow_mut::<UITextFieldHostObject>(this).text_label = label;
    () = msg![env; this addSubview:label];
    () = msg![env; this setTextColor:nil];
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UITextField: UIControl

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UITextFieldHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setOpaque:true];
    let bg_color: id = msg_class![env; UIColor whiteColor];
    () = msg![env; this setBackgroundColor:bg_color];
    add_label(env, this);
    this
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let traits = text_input::decode_traits(env, coder, KeyboardTraits::default());
    env.objc.borrow_mut::<UITextFieldHostObject>(this).traits = traits;
    add_label(env, this);
    let key = ns_string::get_static_str(env, "UIPlaceholder");
    let placeholder: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setPlaceholder:placeholder];
    let key = ns_string::get_static_str(env, "UITextColor");
    let color: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setTextColor:color];
    let key = ns_string::get_static_str(env, "UIText");
    let text: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setText:text];
    let key = ns_string::get_static_str(env, "UITextAlignment");
    let alignment: NSInteger = msg![env; coder decodeIntForKey:key];
    () = msg![env; this setTextAlignment:(alignment as UITextAlignment)];
    this
}

- (())dealloc {
    text_input::detach(env, this);
    let &UITextFieldHostObject { text_label, text, placeholder, color, accessories, .. } = env.objc.borrow(this);
    for accessory in accessories {
        release(env, accessory.view);
    }
    release(env, text_label);
    release(env, text);
    release(env, placeholder);
    release(env, color);
    msg_super![env; this dealloc]
}

- (())layoutSubviews {
    layout_field(env, this);
}

- (id)leftView {
    env.objc.borrow::<UITextFieldHostObject>(this).accessories[0].view
}
- (())setLeftView:(id)view {
    set_accessory(env, this, 0, view);
}
- (NSInteger)leftViewMode {
    env.objc.borrow::<UITextFieldHostObject>(this).accessories[0].mode
}
- (())setLeftViewMode:(NSInteger)mode {
    env.objc.borrow_mut::<UITextFieldHostObject>(this).accessories[0].mode = mode;
    layout_field(env, this);
}

- (id)rightView {
    env.objc.borrow::<UITextFieldHostObject>(this).accessories[1].view
}
- (())setRightView:(id)view {
    set_accessory(env, this, 1, view);
}
- (NSInteger)rightViewMode {
    env.objc.borrow::<UITextFieldHostObject>(this).accessories[1].mode
}
- (())setRightViewMode:(NSInteger)mode {
    env.objc.borrow_mut::<UITextFieldHostObject>(this).accessories[1].mode = mode;
    layout_field(env, this);
}

- (id)text {
    env.objc.borrow::<UITextFieldHostObject>(this).text
}
- (())setText:(id)text {
    let text: id = msg![env; text copy];
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    let old = std::mem::replace(&mut state.text, text);
    let traits = state.traits;
    release(env, old);
    update_label(env, this);
    text_input::refresh(env, this, traits);
}

- (id)placeholder {
    env.objc.borrow::<UITextFieldHostObject>(this).placeholder
}
- (())setPlaceholder:(id)placeholder {
    let placeholder: id = msg![env; placeholder copy];
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    let old = std::mem::replace(&mut state.placeholder, placeholder);
    release(env, old);
    update_label(env, this);
}

- (id)textColor {
    env.objc.borrow::<UITextFieldHostObject>(this).color
}
- (())setTextColor:(id)color {
    let color: id = if color == nil { msg_class![env; UIColor blackColor] } else { color };
    retain(env, color);
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    let old = std::mem::replace(&mut state.color, color);
    release(env, old);
    update_label(env, this);
}

- (UITextAlignment)textAlignment {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    msg![env; label textAlignment]
}
- (())setTextAlignment:(UITextAlignment)value {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    () = msg![env; label setTextAlignment:value];
}
- (id)font {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    msg![env; label font]
}
- (())setFont:(id)value {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    () = msg![env; label setFont:value];
}
- (CGFloat)minimumFontSize {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    msg![env; label minimumFontSize]
}
- (())setMinimumFontSize:(CGFloat)value {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    () = msg![env; label setMinimumFontSize:value];
}
- (bool)adjustsFontSizeToFitWidth {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    msg![env; label adjustsFontSizeToFitWidth]
}
- (())setAdjustsFontSizeToFitWidth:(bool)value {
    let label = env.objc.borrow::<UITextFieldHostObject>(this).text_label;
    () = msg![env; label setAdjustsFontSizeToFitWidth:value];
}

- (bool)clearsOnBeginEditing {
    env.objc.borrow::<UITextFieldHostObject>(this).clear_on_begin
}
- (())setClearsOnBeginEditing:(bool)value {
    env.objc.borrow_mut::<UITextFieldHostObject>(this).clear_on_begin = value;
}
- (NSInteger)clearButtonMode {
    env.objc.borrow::<UITextFieldHostObject>(this).clear_button_mode
}
- (())setClearButtonMode:(NSInteger)value {
    env.objc.borrow_mut::<UITextFieldHostObject>(this).clear_button_mode = value;
}
- (NSInteger)borderStyle {
    env.objc.borrow::<UITextFieldHostObject>(this).border_style
}
- (())setBorderStyle:(NSInteger)value {
    env.objc.borrow_mut::<UITextFieldHostObject>(this).border_style = value;
}

- (())setPosition:(CGPoint)position {
    todo_objc_setter!(this, position);
}

// weak/non-retaining
- (())setDelegate:(id)delegate { // something implementing UITextFieldDelegate
    log_dbg!("setDelegate:{:?}", delegate);
    let host_object = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    host_object.delegate = delegate;
}
- (id)delegate {
    env.objc.borrow::<UITextFieldHostObject>(this).delegate
}

- (NSInteger)keyboardType {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.kind
}
- (())setKeyboardType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.kind = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)keyboardAppearance {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.appearance
}
- (())setKeyboardAppearance:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.appearance = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)returnKeyType {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.return_key
}
- (())setReturnKeyType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.return_key = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)autocapitalizationType {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.capitalization
}
- (())setAutocapitalizationType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.capitalization = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)autocorrectionType {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.correction
}
- (())setAutocorrectionType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.correction = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (bool)enablesReturnKeyAutomatically {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.automatic_return
}
- (())setEnablesReturnKeyAutomatically:(bool)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.automatic_return = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (bool)isSecureTextEntry {
    env.objc.borrow::<UITextFieldHostObject>(this).traits.secure
}
- (())setSecureTextEntry:(bool)value {
    let state = env.objc.borrow_mut::<UITextFieldHostObject>(this);
    state.traits.secure = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
    update_label(env, this);
}

- (())touchesBegan:(id)_touches withEvent:(id)_event {
    let _: bool = msg![env; this becomeFirstResponder];
}

- (bool)isEditing {
    text_input::active(env, this)
}

- (bool)canBecomeFirstResponder {
    msg![env; this isEnabled]
}

- (bool)becomeFirstResponder {
    if text_input::active(env, this) { return true; }
    if !msg![env; this canBecomeFirstResponder] { return false; }
    let delegate: id = msg![env; this delegate];
    if text_input::responds(env, delegate, "textFieldShouldBeginEditing:") && !msg![env; delegate textFieldShouldBeginEditing:this] {
        return false;
    }
    let traits = env.objc.borrow::<UITextFieldHostObject>(this).traits;
    if !text_input::begin(env, this, traits) { return false; }
    let state = env.objc.borrow::<UITextFieldHostObject>(this);
    if state.text == nil || (state.clear_on_begin && (!text_input::responds(env, delegate, "textFieldShouldClear:") || msg![env; delegate textFieldShouldClear:this])) {
        let empty = ns_string::get_static_str(env, "");
        () = msg![env; this setText:empty];
    }
    layout_field(env, this);
    update_label(env, this);
    if text_input::responds(env, delegate, "textFieldDidBeginEditing:") {
        () = msg![env; delegate textFieldDidBeginEditing:this];
    }
    text_input::notify(env, this, UITextFieldTextDidBeginEditingNotification);
    true
}

- (bool)resignFirstResponder {
    resign(env, this, false)
}

- (bool)hasText {
    let text: id = msg![env; this text];
    let length: NSUInteger = msg![env; text length];
    length != 0
}

- (())insertText:(id)text {
    if text != nil { edit(env, this, text, false); }
}

- (())deleteBackward {
    let empty = ns_string::get_static_str(env, "");
    edit(env, this, empty, true);
}

@end

};

pub(crate) fn resign(env: &mut Environment, this: id, force: bool) -> bool {
    if !text_input::active(env, this) { return true; }
    let delegate: id = msg![env; this delegate];
    if !force && text_input::responds(env, delegate, "textFieldShouldEndEditing:") && !msg![env; delegate textFieldShouldEndEditing:this] {
        return false;
    }
    text_input::end(env, this);
    layout_field(env, this);
    update_label(env, this);
    if text_input::responds(env, delegate, "textFieldDidEndEditing:") {
        () = msg![env; delegate textFieldDidEndEditing:this];
    }
    text_input::notify(env, this, UITextFieldTextDidEndEditingNotification);
    true
}

fn edit(env: &mut Environment, this: id, input: id, backspace: bool) {
    if !msg![env; this isEnabled] { return; }
    let delegate: id = msg![env; this delegate];
    let text: id = msg![env; this text];
    let text = text_input::string(env, text);
    let replacement = text_input::string(env, input);
    if !backspace && replacement == "\n" {
        if text.is_empty() && env.objc.borrow::<UITextFieldHostObject>(this).traits.automatic_return { return; }
        if text_input::responds(env, delegate, "textFieldShouldReturn:") {
            let _: bool = msg![env; delegate textFieldShouldReturn:this];
        }
        return;
    }
    let (bytes, range) = text_input::selection(&text, u32::MAX, 0, backspace);
    if bytes.is_empty() && replacement.is_empty() { return; }
    if text_input::responds(env, delegate, "textField:shouldChangeCharactersInRange:replacementString:")
        && !msg![env; delegate textField:this shouldChangeCharactersInRange:range replacementString:input] {
        return;
    }
    text_input::replace(env, this, text, bytes, &replacement);
    super::send_actions(env, this, nil, super::UIControlEventEditingChanged);
    text_input::notify(env, this, UITextFieldTextDidChangeNotification);
}
