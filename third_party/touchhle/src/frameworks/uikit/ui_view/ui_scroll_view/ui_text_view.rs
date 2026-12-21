/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UITextView`.

use super::super::text_input;
use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::core_graphics::cg_context::{CGContextFillRect, CGContextSetRGBFillColor};
use crate::frameworks::core_graphics::cg_geometry::CGPointZero;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string, NSInteger, NSRange, NSUInteger};
use crate::frameworks::uikit::ui_color;
use crate::frameworks::uikit::ui_font::{
    break_lines_with_font, size_with_font, UITextAlignmentCenter, UITextAlignmentRight, UILineBreakModeWordWrap, UITextAlignment,
    UITextAlignmentLeft,
};
use crate::frameworks::uikit::ui_graphics::UIGraphicsGetCurrentContext;
use crate::host::KeyboardTraits;
use unicode_segmentation::UnicodeSegmentation;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, ClassExports, NSZonePtr,
};
use crate::Environment;

const UITextViewTextDidBeginEditingNotification: &str = "UITextViewTextDidBeginEditingNotification";
const UITextViewTextDidEndEditingNotification: &str = "UITextViewTextDidEndEditingNotification";
const UITextViewTextDidChangeNotification: &str = "UITextViewTextDidChangeNotification";

pub const CONSTANTS: ConstantExports = &[
    ("_UITextViewTextDidBeginEditingNotification", HostConstant::NSString(UITextViewTextDidBeginEditingNotification)),
    ("_UITextViewTextDidEndEditingNotification", HostConstant::NSString(UITextViewTextDidEndEditingNotification)),
    ("_UITextViewTextDidChangeNotification", HostConstant::NSString(UITextViewTextDidChangeNotification)),
];

type UIDataDetectorTypes = NSUInteger;

pub struct UITextViewHostObject {
    superclass: super::UIScrollViewHostObject,
    editable: bool,
    traits: KeyboardTraits,
    detectors: UIDataDetectorTypes,
    selection: (u32, u32),
    display: id,
    /// `NSString*`
    text: id,
    /// `UIFont*`
    font: id,
    /// `UIColor*`
    text_color: id,
    text_alignment: UITextAlignment,
}
impl_HostObject_with_superclass!(UITextViewHostObject);
impl Default for UITextViewHostObject {
    fn default() -> Self {
        UITextViewHostObject {
            superclass: Default::default(),
            editable: true,
            traits: KeyboardTraits { capitalization: 2, ..Default::default() },
            detectors: 0,
            selection: (0, 0),
            display: nil,
            font: nil,
            text: nil,
            text_color: nil,
            text_alignment: UITextAlignmentLeft,
        }
    }
}

fn update_display(env: &mut Environment, this: id) {
    let state = env.objc.borrow::<UITextViewHostObject>(this);
    let (text, traits) = (state.text, state.traits);
    let display = text_input::display_text(env, text, traits.secure);
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    let old = std::mem::replace(&mut state.display, display);
    release(env, old);
    text_input::refresh(env, this, traits);
    update_scroll(env, this);
    () = msg![env; this setNeedsDisplay];
}

// Use identical line breaking for rendering, scrolling and caret placement.
// Source positions are always in UTF-16. The display string may be masked.
fn caret(env: &mut Environment, this: id, position: u32) -> CGRect {
    let &UITextViewHostObject { text, display, font, traits, text_alignment, .. } = env.objc.borrow(this);
    let bounds: CGRect = msg![env; this bounds];
    let line_height: CGFloat = msg![env; font lineHeight];
    let original = text_input::string(env, text);
    let (selection, _) = text_input::selection(&original, position, 0, false);
    let index = if traits.secure {
        original[..selection.start].graphemes(true).map(|g| if g == "\n" { 1 } else { '•'.len_utf8() }).sum()
    } else { selection.start };
    let value = text_input::string(env, display);
    let lines = break_lines_with_font(env, font, &value, Some((bounds.size, UILineBreakModeWordWrap)));
    let mut row = 0;
    let mut x = 0.0;
    for (i, (width, line)) in lines.iter().enumerate() {
        // All lines are borrowed subslices of the displayed string.
        let start = line.as_ptr() as usize - value.as_ptr() as usize;
        if start > index { break; }
        row = i;
        let len = (index - start).min(line.len());
        let prefix = &line[..len];
        let offset = match text_alignment {
            UITextAlignmentCenter => (bounds.size.width - width) / 2.0,
            UITextAlignmentRight => bounds.size.width - width,
            _ => 0.0,
        };
        x = offset + size_with_font(env, font, prefix, None).width;
    }
    if index == value.len() && value.ends_with('\n') {
        row = lines.len();
        x = 0.0;
    }
    CGRect {
        origin: CGPoint { x: x.min((bounds.size.width-1.0).max(0.0)), y: row as f32 * line_height },
        size: CGSize { width: 1.0, height: line_height },
    }
}

fn update_scroll(env: &mut Environment, this: id) {
    let &UITextViewHostObject { display, font, .. } = env.objc.borrow(this);
    if font == nil { return; }
    let bounds: CGRect = msg![env; this bounds];
    let text = text_input::string(env, display);
    let mut size = size_with_font(env, font, &text, Some((bounds.size, UILineBreakModeWordWrap)));
    if text.is_empty() || text.ends_with('\n') {
        let line_height: CGFloat = msg![env; font lineHeight];
        size.height += line_height;
    }
    size.width = bounds.size.width;
    () = msg![env; this setContentSize:size];
    let offset: CGPoint = msg![env; this contentOffset];
    let y = offset.y.min((size.height - bounds.size.height).max(0.0));
    if y != offset.y {
        () = msg![env; this setContentOffset:(CGPoint { x: offset.x, y })];
    }
}

fn select(env: &mut Environment, this: id, start: u32, length: u32) {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    if state.selection == (start, length) { return; }
    state.selection = (start, length);
    () = msg![env; this setNeedsDisplay];
    let delegate: id = msg![env; this delegate];
    if text_input::responds(env, delegate, "textViewDidChangeSelection:") {
        () = msg![env; delegate textViewDidChangeSelection:this];
    }
}

fn edit(env: &mut Environment, this: id, input: id, backspace: bool) {
    let &UITextViewHostObject { text, editable, selection, traits, .. } = env.objc.borrow(this);
    if !editable { return; }
    let value = text_input::string(env, text);
    let replacement = text_input::string(env, input);
    if value.is_empty() && replacement == "\n" && traits.automatic_return { return; }
    let (bytes, range) = text_input::selection(&value, selection.0, selection.1, backspace);
    if bytes.is_empty() && replacement.is_empty() { return; }
    let new_pos = range.location + replacement.encode_utf16().count() as u32;
    let delegate: id = msg![env; this delegate];
    if text_input::responds(env, delegate, "textView:shouldChangeTextInRange:replacementText:")
        && !msg![env; delegate textView:this shouldChangeTextInRange:range replacementText:input] {
        return;
    }
    text_input::replace(env, this, value, bytes, &replacement);
    env.objc.borrow_mut::<UITextViewHostObject>(this).selection = selection;
    select(env, this, new_pos, 0);
    () = msg![env; this scrollRangeToVisible:(NSRange { location: new_pos, length: 0 })];
    if text_input::responds(env, delegate, "textViewDidChange:") {
        () = msg![env; delegate textViewDidChange:this];
    }
    text_input::notify(env, this, UITextViewTextDidChangeNotification);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UITextView: UIScrollView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UITextViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setFont:nil];
    () = msg![env; this setTextColor:nil];
    () = msg![env; this setText:nil];
    this
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let defaults = env.objc.borrow::<UITextViewHostObject>(this).traits;
    let traits = text_input::decode_traits(env, coder, defaults);
    env.objc.borrow_mut::<UITextViewHostObject>(this).traits = traits;
    let key = ns_string::get_static_str(env, "UIEditable");
    if msg![env; coder containsValueForKey:key] {
        let value: bool = msg![env; coder decodeBoolForKey:key];
        () = msg![env; this setEditable:value];
    }
    let key = ns_string::get_static_str(env, "UIReadOnly");
    if msg![env; coder decodeBoolForKey:key] {
        () = msg![env; this setEditable:false];
    }
    let key = ns_string::get_static_str(env, "UIFont");
    let font: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setFont:font];
    let key = ns_string::get_static_str(env, "UITextColor");
    let color: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setTextColor:color];
    let key = ns_string::get_static_str(env, "UITextAlignment");
    let alignment: UITextAlignment = msg![env; coder decodeIntForKey:key];
    () = msg![env; this setTextAlignment:alignment];
    let key = ns_string::get_static_str(env, "UIText");
    let text: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setText:text];
    this
}

- (())dealloc {
    text_input::detach(env, this);
    let &UITextViewHostObject { font, text, display, text_color, .. } = env.objc.borrow(this);
    release(env, font);
    release(env, text_color);
    release(env, text);
    release(env, display);
    msg_super![env; this dealloc]
}

- (id)text {
    env.objc.borrow::<UITextViewHostObject>(this).text
}
- (())setText:(id)text {
    let text = if text == nil { ns_string::get_static_str(env, "") } else { text };
    let text: id = msg![env; text copy];
    let length: NSUInteger = msg![env; text length];
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.selection = (length, 0);
    let old = std::mem::replace(&mut state.text, text);
    release(env, old);
    update_display(env, this);
}

- (id)textColor {
    env.objc.borrow::<UITextViewHostObject>(this).text_color
}
- (())setTextColor:(id)new_text_color { // UIColor*
    let new_text_color: id = if new_text_color == nil {
        msg_class![env; UIColor blackColor]
    } else {
        new_text_color
    };

    let hostobj  = env.objc.borrow_mut::<UITextViewHostObject>(this);
    let old_text_color = std::mem::replace(&mut hostobj.text_color, new_text_color);
    retain(env, new_text_color);
    release(env, old_text_color);
    () = msg![env; this setNeedsDisplay];
}

- (UITextAlignment)textAlignment {
    env.objc.borrow::<UITextViewHostObject>(this).text_alignment
}
- (())setTextAlignment:(UITextAlignment)new_text_alignment {
    env.objc.borrow_mut::<UITextViewHostObject>(this).text_alignment = new_text_alignment;
    () = msg![env; this setNeedsDisplay];
}

- (id)font {
    env.objc.borrow::<UITextViewHostObject>(this).font
}
- (())setFont:(id)new_font { // UIFont*
    let new_font: id = if new_font == nil {
        // reset to default
        let size: CGFloat = 17.0;
        msg_class![env; UIFont systemFontOfSize:size]
    } else {
        new_font
    };

    let hostobj  = env.objc.borrow_mut::<UITextViewHostObject>(this);
    let old_font = std::mem::replace(&mut hostobj.font, new_font);
    retain(env, new_font);
    release(env, old_font);
    update_scroll(env,this);
    () = msg![env; this setNeedsDisplay];
}

- (())flashScrollIndicators {
    // TODO
}

- (bool)isEditable {
    env.objc.borrow::<UITextViewHostObject>(this).editable
}
- (())setEditable:(bool)editable {
    env.objc.borrow_mut::<UITextViewHostObject>(this).editable = editable;
    if !editable { resign(env, this, true); }
}

- (UIDataDetectorTypes)dataDetectorTypes {
    env.objc.borrow::<UITextViewHostObject>(this).detectors
}
- (())setDataDetectorTypes:(UIDataDetectorTypes)types {
    env.objc.borrow_mut::<UITextViewHostObject>(this).detectors = types;
}

- (NSRange)selectedRange {
    let (location, length) = env.objc.borrow::<UITextViewHostObject>(this).selection;
    NSRange { location, length }
}
- (())setSelectedRange:(NSRange)range {
    let text: id = msg![env; this text];
    let value = text_input::string(env, text);
    let (_, range) = text_input::selection(&value, range.location, range.length, false);
    select(env, this, range.location, range.length);
}

- (())scrollRangeToVisible:(NSRange)range {
    let bounds: CGRect = msg![env; this bounds];
    let target = caret(env, this, range.location);
    let size: CGSize = msg![env; this contentSize];
    let y = bounds.origin.y.min(target.origin.y)
        .max(target.origin.y + target.size.height - bounds.size.height)
        .min(size.height - bounds.size.height).max(0.0);
    if y != bounds.origin.y {
        () = msg![env; this setContentOffset:(CGPoint { x: 0.0, y })];
    }
}

- (())touchesEnded:(id)touches withEvent:(id)event {
    let dragged: bool = msg![env; this isDragging];
    () = msg_super![env; this touchesEnded:touches withEvent:event];
    if !dragged {
        let _: bool = msg![env; this becomeFirstResponder];
    }
}

- (NSInteger)keyboardType {
    env.objc.borrow::<UITextViewHostObject>(this).traits.kind
}
- (())setKeyboardType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.kind = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)keyboardAppearance {
    env.objc.borrow::<UITextViewHostObject>(this).traits.appearance
}
- (())setKeyboardAppearance:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.appearance = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)returnKeyType {
    env.objc.borrow::<UITextViewHostObject>(this).traits.return_key
}
- (())setReturnKeyType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.return_key = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)autocapitalizationType {
    env.objc.borrow::<UITextViewHostObject>(this).traits.capitalization
}
- (())setAutocapitalizationType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.capitalization = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (NSInteger)autocorrectionType {
    env.objc.borrow::<UITextViewHostObject>(this).traits.correction
}
- (())setAutocorrectionType:(NSInteger)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.correction = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (bool)enablesReturnKeyAutomatically {
    env.objc.borrow::<UITextViewHostObject>(this).traits.automatic_return
}
- (())setEnablesReturnKeyAutomatically:(bool)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.automatic_return = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
}
- (bool)isSecureTextEntry {
    env.objc.borrow::<UITextViewHostObject>(this).traits.secure
}
- (())setSecureTextEntry:(bool)value {
    let state = env.objc.borrow_mut::<UITextViewHostObject>(this);
    state.traits.secure = value;
    let traits = state.traits;
    text_input::refresh(env, this, traits);
    update_display(env, this);
}

- (bool)canBecomeFirstResponder {
    msg![env; this isEditable]
}

- (bool)becomeFirstResponder {
    if text_input::active(env, this) { return true; }
    if !msg![env; this canBecomeFirstResponder] { return false; }
    let delegate: id = msg![env; this delegate];
    if text_input::responds(env, delegate, "textViewShouldBeginEditing:") && !msg![env; delegate textViewShouldBeginEditing:this] {
        return false;
    }
    let traits = env.objc.borrow::<UITextViewHostObject>(this).traits;
    if !text_input::begin(env, this, traits) { return false; }
    () = msg![env; this setNeedsDisplay];
    if text_input::responds(env, delegate, "textViewDidBeginEditing:") {
        () = msg![env; delegate textViewDidBeginEditing:this];
    }
    text_input::notify(env, this, UITextViewTextDidBeginEditingNotification);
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

- (())drawRect:(CGRect)_rect {
    let bounds: CGRect = msg![env; this bounds];
    let context = UIGraphicsGetCurrentContext(env);
    let &UITextViewHostObject {
        font, display, text_color, text_alignment, selection, ..
    } = env.objc.borrow(this);
    let (r, g, b, a) = ui_color::get_rgba(&env.objc, text_color);
    CGContextSetRGBFillColor(env, context, r, g, b, a);
    let rect = CGRect {
        origin: CGPointZero,
        size: CGSize {
            width: bounds.size.width,
            height: bounds.size.height + bounds.origin.y.max(0.0),
        }
    };
    let _size: CGSize = msg![env; display drawInRect:rect
                                         withFont:font
                                    lineBreakMode:UILineBreakModeWordWrap
                                        alignment:text_alignment];
    if text_input::active(env, this) && selection.1 == 0 {
        let rect = caret(env, this, selection.0);
        CGContextSetRGBFillColor(env, context, 0.1, 0.38, 0.86, 1.0);
        CGContextFillRect(env, context, rect);
    }
}

@end

};

pub(crate) fn resign(env: &mut Environment, this: id, force: bool) -> bool {
    if !text_input::active(env, this) { return true; }
    let delegate: id = msg![env; this delegate];
    if !force && text_input::responds(env, delegate, "textViewShouldEndEditing:") && !msg![env; delegate textViewShouldEndEditing:this] {
        return false;
    }
    text_input::end(env, this);
    () = msg![env; this setNeedsDisplay];
    if text_input::responds(env, delegate, "textViewDidEndEditing:") {
        () = msg![env; delegate textViewDidEndEditing:this];
    }
    text_input::notify(env, this, UITextViewTextDidEndEditingNotification);
    true
}
