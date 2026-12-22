/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UILabel`.

use crate::frameworks::core_graphics::cg_context::CGContextSetRGBFillColor;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::frameworks::foundation::NSInteger;
use crate::frameworks::uikit::ui_color;
use crate::frameworks::uikit::ui_font::{
    UILineBreakMode, UILineBreakModeTailTruncation, UITextAlignment, UITextAlignmentCenter,
    UITextAlignmentLeft, UITextAlignmentRight,
};
use crate::frameworks::uikit::ui_graphics::UIGraphicsGetCurrentContext;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, todo_objc_setter, ClassExports, NSZonePtr,
};

type UIBaselineAdjustment = NSInteger;

pub struct UILabelHostObject {
    superclass: super::UIViewHostObject,
    /// `NSString*`
    text: id,
    /// `UIFont*`
    font: id,
    /// `UIColor*`
    text_color: id,
    highlighted_color: id,
    enabled: bool,
    highlighted: bool,
    /// `UIColor*`; nil disables the unblurred text shadow.
    shadow_color: id,
    shadow_offset: CGSize,
    text_alignment: UITextAlignment,
    line_break_mode: UILineBreakMode,
    number_of_lines: NSInteger,
    adjusts_font_size: bool,
    minimum_font_size: CGFloat,
}
impl_HostObject_with_superclass!(UILabelHostObject);
impl Default for UILabelHostObject {
    fn default() -> Self {
        UILabelHostObject {
            superclass: Default::default(),
            text: nil,
            font: nil,
            text_color: nil,
            highlighted_color: nil,
            enabled: true,
            highlighted: false,
            shadow_color: nil,
            shadow_offset: CGSize {
                width: 0.0,
                height: -1.0,
            },
            text_alignment: UITextAlignmentLeft,
            line_break_mode: UILineBreakModeTailTruncation,
            number_of_lines: 1,
            adjusts_font_size: false,
            minimum_font_size: 0.0,
        }
    }
}

fn measured_size(env: &mut crate::Environment, this: id, size: CGSize, lines: NSInteger) -> CGSize {
    let label = env.objc.borrow::<UILabelHostObject>(this);
    let (text, font) = (label.text, label.font);
    let mode = label.line_break_mode;
    if text == nil || font == nil {
        return CGSize {
            width: 0.0,
            height: 0.0,
        };
    }
    // With no initial frame there is no width constraint. This is common
    // when a label is first laid out for drawing into a texture.
    let mut fit: CGSize = if lines == 1 || size.width <= 0.0 {
        msg![env; text sizeWithFont:font]
    } else {
        msg![env; text sizeWithFont:font constrainedToSize:size lineBreakMode:mode]
    };
    if lines > 0 {
        let height: CGFloat = msg![env; font lineHeight];
        fit.height = fit.height.min(height * lines as CGFloat);
    }
    CGSize {
        width: fit.width.ceil(),
        height: fit.height.ceil(),
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UILabel: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UILabelHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];

    let font_key = get_static_str(env, "UIFont");
    let font: id = msg![env; coder decodeObjectForKey:font_key];
    () = msg![env; this setFont:font];

    let key_ns_string = get_static_str(env, "UIText");
    let text: id = msg![env; coder decodeObjectForKey:key_ns_string];
    () = msg![env; this setText:text];

    let key_ns_string = get_static_str(env, "UITextColor");
    let text_color: id = msg![env; coder decodeObjectForKey:key_ns_string];
    () = msg![env; this setTextColor:text_color];

    let key = get_static_str(env, "UIHighlightedTextColor");
    let color: id = msg![env; coder decodeObjectForKey:key];
    () = msg![env; this setHighlightedTextColor:color];
    let key = get_static_str(env, "UIEnabled");
    if msg![env; coder containsValueForKey:key] {
        let enabled: bool = msg![env; coder decodeBoolForKey:key];
        () = msg![env; this setEnabled:enabled];
    }
    let key_ns_string = get_static_str(env, "UIBackgroundColor");
    let bg_color: id = msg![env; coder decodeObjectForKey:key_ns_string];
    let bg_color = if bg_color == nil {
        // Setting nil to the background color will fall back
        // to a white color, but testing with BoD screens,
        // it seems to use the transparent one
        msg_class![env; UIColor clearColor]
    } else {
        bg_color
    };
    () = msg![env; this setBackgroundColor:bg_color];

    // Built-in views don't have user-controlled opaqueness.
    () = msg_super![env; this setOpaque:false];
    this
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setUserInteractionEnabled:false];
    // These aren't redundant, the setters fetch the real defaults.
    () = msg![env; this setFont:nil];
    () = msg![env; this setTextColor:nil];
    () = msg![env; this setBackgroundColor:nil];
    // Built-in views don't have user-controlled opaqueness.
    () = msg_super![env; this setOpaque:false];
    this
}

- (())dealloc {
    let &UILabelHostObject {
        superclass: _,
        text,
        font,
        text_color,
        highlighted_color,
        enabled: _,
        highlighted: _,
        shadow_color,
        shadow_offset: _,
        text_alignment: _,
        line_break_mode: _,
        number_of_lines: _,
        adjusts_font_size: _,
        minimum_font_size: _,
    } = env.objc.borrow(this);
    release(env, text);
    release(env, font);
    release(env, text_color);
    release(env, highlighted_color);
    release(env, shadow_color);
    msg_super![env; this dealloc]
}

- (id)text {
    env.objc.borrow::<UILabelHostObject>(this).text
}
- (())setText:(id)new_text { // NSString*
    let new_text: id = msg![env; new_text copy];
    let old_text = std::mem::replace(
        &mut env.objc.borrow_mut::<UILabelHostObject>(this).text,
        new_text
    );
    release(env, old_text);

    () = msg![env; this setNeedsDisplay];
}

- (id)font {
    env.objc.borrow::<UILabelHostObject>(this).font
}
- (())setFont:(id)new_font { // UIFont*
    let new_font: id = if new_font == nil {
        // reset to default
        let size: CGFloat = 17.0;
        msg_class![env; UIFont systemFontOfSize:size]
    } else {
        new_font
    };

    let old_font = std::mem::replace(
        &mut env.objc.borrow_mut::<UILabelHostObject>(this).font,
        new_font
    );
    retain(env, new_font);
    release(env, old_font);

    () = msg![env; this setNeedsDisplay];
}

- (bool)adjustsFontSizeToFitWidth {
    env.objc.borrow::<UILabelHostObject>(this).adjusts_font_size
}
- (())setAdjustsFontSizeToFitWidth:(bool)adjusts {
    env.objc.borrow_mut::<UILabelHostObject>(this).adjusts_font_size = adjusts;
    () = msg![env; this setNeedsDisplay];
}

- (CGFloat)minimumFontSize {
    env.objc.borrow::<UILabelHostObject>(this).minimum_font_size
}
- (())setMinimumFontSize:(CGFloat)size {
    env.objc.borrow_mut::<UILabelHostObject>(this).minimum_font_size = size.max(0.0);
    () = msg![env; this setNeedsDisplay];
}

- (bool)isEnabled {
    env.objc.borrow::<UILabelHostObject>(this).enabled
}
- (())setEnabled:(bool)enabled {
    env.objc.borrow_mut::<UILabelHostObject>(this).enabled = enabled;
    () = msg![env; this setNeedsDisplay];
}
- (bool)isHighlighted {
    env.objc.borrow::<UILabelHostObject>(this).highlighted
}
- (())setHighlighted:(bool)highlighted {
    env.objc.borrow_mut::<UILabelHostObject>(this).highlighted = highlighted;
    () = msg![env; this setNeedsDisplay];
}
- (id)highlightedTextColor {
    env.objc.borrow::<UILabelHostObject>(this).highlighted_color
}
- (())setHighlightedTextColor:(id)color {
    retain(env, color);
    let old = std::mem::replace(&mut env.objc.borrow_mut::<UILabelHostObject>(this).highlighted_color, color);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}

- (id)textColor {
    env.objc.borrow::<UILabelHostObject>(this).text_color
}
- (())setTextColor:(id)new_text_color { // UIFont*
    let new_text_color: id = if new_text_color == nil {
        msg_class![env; UIColor blackColor]
    } else {
        new_text_color
    };

    let old_text_color = std::mem::replace(
        &mut env.objc.borrow_mut::<UILabelHostObject>(this).text_color,
        new_text_color
    );
    retain(env, new_text_color);
    release(env, old_text_color);

    () = msg![env; this setNeedsDisplay];
}

- (())setBackgroundColor:(id)color { // UIColor*
    // This overrides the standard setBackgroundColor: accessor on UIView.
    // UILabel seems to default to white, and setting the background color to
    // nil also just gives white, rather than the normal transparency. I don't
    // know how or why it does that, but overriding this setter seems like a
    // reasonable way to match that behavior.
    let color: id = if color == nil {
        msg_class![env; UIColor whiteColor]
    } else {
        color
    };
    msg_super![env; this setBackgroundColor:color]
}

- (id)shadowColor {
    env.objc.borrow::<UILabelHostObject>(this).shadow_color
}
- (())setShadowColor:(id)color { // UIColor*
    retain(env, color);
    let old = std::mem::replace(&mut env.objc.borrow_mut::<UILabelHostObject>(this).shadow_color, color);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}
- (CGSize)shadowOffset {
    env.objc.borrow::<UILabelHostObject>(this).shadow_offset
}
- (())setShadowOffset:(CGSize)value {
    env.objc.borrow_mut::<UILabelHostObject>(this).shadow_offset = value;
    () = msg![env; this setNeedsDisplay];
}

- (())setOpaque:(bool)_opaque {
    // Built-in views don't have user-controlled opaqueness.
}

- (UITextAlignment)textAlignment {
    env.objc.borrow::<UILabelHostObject>(this).text_alignment
}
- (())setTextAlignment:(UITextAlignment)text_alignment { // UIFont*
    env.objc.borrow_mut::<UILabelHostObject>(this).text_alignment = text_alignment;
    () = msg![env; this setNeedsDisplay];
}

- (UILineBreakMode)lineBreakMode {
    env.objc.borrow::<UILabelHostObject>(this).line_break_mode
}
- (())setLineBreakMode:(UILineBreakMode)line_break_mode { // UIFont*
    env.objc.borrow_mut::<UILabelHostObject>(this).line_break_mode = line_break_mode;
    () = msg![env; this setNeedsDisplay];
}

- (NSInteger)numberOfLines {
    env.objc.borrow::<UILabelHostObject>(this).number_of_lines
}
- (())setNumberOfLines:(NSInteger)number {
    env.objc.borrow_mut::<UILabelHostObject>(this).number_of_lines = number;
    if number != 0 && number != 1 {
        log!("TODO: UILabel numberOfLines > 1 (label {:?})", this);
    }
    () = msg![env; this setNeedsDisplay];
}

- (CGSize)sizeThatFits:(CGSize)size {
    let lines = env.objc.borrow::<UILabelHostObject>(this).number_of_lines;
    measured_size(env, this, size, lines)
}

- (CGRect)textRectForBounds:(CGRect)bounds limitedToNumberOfLines:(NSInteger)lines {
    let alignment = env.objc.borrow::<UILabelHostObject>(this).text_alignment;
    let mut size = measured_size(env, this, bounds.size, lines);
    size.width = size.width.min(bounds.size.width.max(0.0));
    size.height = size.height.min(bounds.size.height.max(0.0));
    let padding = bounds.size.width - size.width;
    let inset = match alignment {
        UITextAlignmentCenter => padding / 2.0,
        UITextAlignmentRight => padding,
        _ => 0.0,
    };
    let origin = CGPoint {
        x: bounds.origin.x + inset,
        y: bounds.origin.y + (bounds.size.height - size.height) / 2.0,
    };
    CGRect { origin, size }
}

- (())setBaselineAdjustment:(UIBaselineAdjustment)value {
    todo_objc_setter!(this, value);
}

- (())drawRect:(CGRect)_rect {
    let bounds: CGRect = msg![env; this bounds];
    () = msg![env; this drawTextInRect:bounds];
}

- (())drawTextInRect:(CGRect)bounds {
    let context = UIGraphicsGetCurrentContext(env);

    let &mut UILabelHostObject {
        superclass: _,
        text,
        font,
        text_color,
        highlighted_color,
        enabled,
        highlighted,
        shadow_color,
        shadow_offset,
        text_alignment,
        line_break_mode,
        number_of_lines,
        adjusts_font_size,
        minimum_font_size,
    } = env.objc.borrow_mut(this);

    if text == nil || bounds.size.width <= 0.0 { return; }
    // TODO: handle line counts other than 0 and 1 properly. 0 = unlimited
    // (note the log message in setNumberOfLines:)
    let single_line = number_of_lines == 1;

    let mut font = font;
    let mut calculated_size: CGSize = if single_line {
        msg![env; text sizeWithFont:font]
    } else {
        msg![env; text sizeWithFont:font
                  constrainedToSize:(bounds.size)
                      lineBreakMode:line_break_mode]
    };

    // Use a transient font so the label returns to its requested size after
    // changing the text or widening the view.
    if single_line && adjusts_font_size && calculated_size.width > bounds.size.width {
        let size: CGFloat = msg![env; font pointSize];
        let fit = size * (bounds.size.width - 1.0).max(1.0) / calculated_size.width;
        let target = fit.max(minimum_font_size).max(1.0);
        if target < size {
            font = msg![env; font fontWithSize:target];
            calculated_size = msg![env; text sizeWithFont:font];
        }
    }

    // UILabel always vertically centers text
    // (TODO: check whether this is actually a UILabel thing, or a property of
    // UIStringDrawing?)
    let rect = CGRect {
        origin: CGPoint {
            x: bounds.origin.x,
            y: bounds.origin.y + (bounds.size.height - calculated_size.height) / 2.0,
        },
        size: CGSize {
            width: bounds.size.width,
            // This is necessary for when the calculated size is actually larger
            // than the bounds.
            height: calculated_size.height,
        },
    };

    let text_color = if highlighted && highlighted_color != nil { highlighted_color } else { text_color };
    // Draw the same glyph layout twice: an offset, unblurred shadow behind the
    // foreground. Both passes use the existing context transform and clipping.
    for (color, offset) in [(shadow_color, shadow_offset), (text_color, CGSize::default())] {
        if color == nil { continue; }
        let (r, g, b, a) = ui_color::get_rgba(&env.objc, color);
        let opacity = if enabled { a } else { 0.5 * a };
        CGContextSetRGBFillColor(env, context, r, g, b, opacity);
        let mut rect = rect;
        rect.origin.x += offset.width;
        rect.origin.y += offset.height;
        let _size: CGSize = if single_line {
            let x_offset = match text_alignment {
                UITextAlignmentLeft => 0.0,
                UITextAlignmentCenter => 0.5,
                UITextAlignmentRight => 1.0,
                _ => unimplemented!(),
            };
            let point = CGPoint {
                x: rect.origin.x + x_offset * (bounds.size.width - calculated_size.width),
                y: rect.origin.y
            };
            msg![env; text drawAtPoint:point
                              withFont:font]
        } else {
            msg![env; text drawInRect:rect
                             withFont:font
                        lineBreakMode:line_break_mode
                            alignment:text_alignment]
        };
    }
}

@end

};
