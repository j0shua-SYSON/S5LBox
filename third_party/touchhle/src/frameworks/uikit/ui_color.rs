/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIColor`.

use super::ui_graphics::UIGraphicsGetCurrentContext;
use crate::frameworks::core_graphics::cg_color::{CGColorRef, CGColorRelease, CGColorRetain};
use crate::frameworks::core_graphics::cg_context::{
    CGContextSetFillColorWithColor, CGContextSetStrokeColorWithColor,
};
use crate::frameworks::core_graphics::cg_image;
use crate::frameworks::core_graphics::{cg_color, CGFloat};
use crate::image::Image;
use crate::frameworks::foundation::ns_string::{get_static_str, to_rust_string};
use crate::frameworks::foundation::NSInteger;
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, ClassExports, HostObject, NSZonePtr, ObjC,
    SEL,
};
use crate::Environment;
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    standard_colors: HashMap<SEL, id>,
}

fn get_standard_color(
    env: &mut Environment,
    sel: SEL,
    r: CGFloat,
    g: CGFloat,
    b: CGFloat,
    a: CGFloat,
) -> id {
    if let Some(&existing) = env.framework_state.uikit.ui_color.standard_colors.get(&sel) {
        existing
    } else {
        let new: id = msg_class![env; _touchHLE_UIColor_Static alloc];
        let new: id = msg![env; new initWithRed:r green:g blue:b alpha:a];
        env.framework_state
            .uikit
            .ui_color
            .standard_colors
            .insert(sel, new);
        new
    }
}

fn hsb_components(h: CGFloat, s: CGFloat, v: CGFloat) -> (CGFloat, CGFloat, CGFloat) {
    let angle = h.rem_euclid(1.0) * 6.0;
    let brightness = v.clamp(0.0, 1.0);
    let chroma = brightness * s.clamp(0.0, 1.0);
    let x = chroma * (1.0 - (angle.rem_euclid(2.0) - 1.0).abs());
    let base = brightness - chroma;
    let (r, g, b) = match angle as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    (r + base, g + base, b + base)
}

struct UIColorHostObject {
    cg_color: CGColorRef,
}
impl HostObject for UIColorHostObject {}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIColor: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(UIColorHostObject {
        cg_color: nil,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)colorWithCGColor:(CGColorRef)cg_color {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithCGColor:cg_color];
    autorelease(env, new)
}

+ (id)colorWithPatternImage:(id)image {
    let result: id = msg![env; this alloc];
    let result: id = msg![env; result initWithPatternImage:image];
    autorelease(env, result)
}

+ (id)colorWithRed:(CGFloat)r
             green:(CGFloat)g
              blue:(CGFloat)b
             alpha:(CGFloat)a {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithRed:r green:g blue:b alpha:a];
    autorelease(env, new)
}

+ (id)colorWithHue:(CGFloat)h saturation:(CGFloat)s brightness:(CGFloat)v alpha:(CGFloat)a {
    let (r, g, b) = hsb_components(h, s, v);
    msg![env; this colorWithRed:r green:g blue:b alpha:a]
}

+ (id)viewFlipsideBackgroundColor {
    // Solid fallback for the system's textured dark gray background.
    get_standard_color(env, _cmd, 0.25, 0.26, 0.27, 1.0)
}

+ (id)colorWithWhite:(CGFloat)w alpha:(CGFloat)a {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithWhite:w alpha:a];
    autorelease(env, new)
}

+ (id)clearColor    { get_standard_color(env, _cmd, 0.0, 0.0, 0.0, 0.0) }
+ (id)blackColor    { get_standard_color(env, _cmd, 0.0, 0.0, 0.0, 1.0) }
+ (id)whiteColor    { get_standard_color(env, _cmd, 1.0, 1.0, 1.0, 1.0) }
+ (id)darkTextColor { get_standard_color(env, _cmd, 0.0, 0.0, 0.0, 1.0) }
+ (id)lightTextColor { get_standard_color(env, _cmd, 1.0, 1.0, 1.0, 0.6) }
+ (id)groupTableViewBackgroundColor {
    // Solid approximation of the pinstripe pattern on early iPhone OS.
    get_standard_color(env, _cmd, 0.80, 0.82, 0.85, 1.0)
}
+ (id)darkGrayColor {
    get_standard_color(env, _cmd, 1.0/3.0, 1.0/3.0, 1.0/3.0, 1.0)
}
+ (id)grayColor {
    get_standard_color(env, _cmd, 1.0/2.0, 1.0/2.0, 1.0/2.0, 1.0)
}
+ (id)lightGrayColor {
    get_standard_color(env, _cmd, 2.0/3.0, 2.0/3.0, 2.0/3.0, 1.0)
}
+ (id)blueColor     { get_standard_color(env, _cmd, 0.0, 0.0, 1.0, 1.0) }
+ (id)brownColor    { get_standard_color(env, _cmd, 0.6, 0.4, 0.2, 1.0) }
+ (id)cyanColor     { get_standard_color(env, _cmd, 0.0, 1.0, 1.0, 1.0) }
+ (id)greenColor    { get_standard_color(env, _cmd, 0.0, 1.0, 0.0, 1.0) }
+ (id)magentaColor  { get_standard_color(env, _cmd, 1.0, 0.0, 1.0, 1.0) }
+ (id)orangeColor   { get_standard_color(env, _cmd, 1.0, 0.5, 0.0, 1.0) }
+ (id)purpleColor   { get_standard_color(env, _cmd, 0.5, 0.0, 1.5, 1.0) }
+ (id)redColor      { get_standard_color(env, _cmd, 1.0, 0.0, 0.0, 1.0) }
+ (id)yellowColor   { get_standard_color(env, _cmd, 1.0, 1.0, 0.0, 1.0) }

// TODO: more initializers, set methods, more accessors

- (id)initWithPatternImage:(id)image {
    let cg: id = msg![env; image CGImage];
    if cg == nil {
        () = msg![env; this release];
        return nil;
    }
    let source = cg_image::borrow_image(&env.objc, cg);
    let image = Image::from_pixel_vec(source.pixels().to_vec(), source.dimensions());
    let color = cg_color::from_pattern(env, std::rc::Rc::new(image), 1.0);
    env.objc.borrow_mut::<UIColorHostObject>(this).cg_color = color;
    this
}

- (id)initWithCGColor:(CGColorRef)cg_color {
    CGColorRetain(env, cg_color);
    env.objc.borrow_mut::<UIColorHostObject>(this).cg_color = cg_color;
    this
}

- (id)initWithHue:(CGFloat)h saturation:(CGFloat)s brightness:(CGFloat)v alpha:(CGFloat)a {
    let (r, g, b) = hsb_components(h, s, v);
    msg![env; this initWithRed:r green:g blue:b alpha:a]
}

- (id)initWithWhite:(CGFloat)w alpha:(CGFloat)a {
    let w = w.clamp(0.0, 1.0);
    let a = a.clamp(0.0, 1.0);

    env.objc.borrow_mut::<UIColorHostObject>(this).cg_color = cg_color::from_rgba(env, (w, w, w, a));

    this
}

- (id)initWithRed:(CGFloat)r
            green:(CGFloat)g
             blue:(CGFloat)b
            alpha:(CGFloat)a {
    env.objc.borrow_mut::<UIColorHostObject>(this).cg_color = cg_color::from_rgba(env, (r, g, b, a));
    this
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    let name: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UISystemColorName"))];
    if name != nil {
        let color: id = match to_rust_string(env, name).as_ref() {
            "groupTableViewBackgroundColor" => msg_class![env; UIColor groupTableViewBackgroundColor],
            "darkTextColor" => msg_class![env; UIColor darkTextColor],
            "lightTextColor" => msg_class![env; UIColor lightTextColor],
            _ => nil,
        };
        if color != nil {
            let cg: CGColorRef = msg![env; color CGColor];
            return msg![env; this initWithCGColor:cg];
        }
    }
    let key_ns_string = get_static_str(env, "UIAlpha");
    let a: CGFloat = msg![env; coder decodeFloatForKey:key_ns_string];

    let key_ns_string = get_static_str(env, "UIColorComponentCount");
    let count: NSInteger = msg![env; coder decodeIntegerForKey:key_ns_string];

    match count {
        4 => {
            let key_ns_string = get_static_str(env, "UIRed");

            // Both RGBA and HSBA colors have 4 components.
            // We assume presence of the red component as the indication of RGBA
            // TODO: support HSBA decoding too
            assert!(msg![env; coder containsValueForKey:key_ns_string]);

            let r: CGFloat = msg![env; coder decodeFloatForKey:key_ns_string];

            let key_ns_string = get_static_str(env, "UIGreen");
            let g: CGFloat = msg![env; coder decodeFloatForKey:key_ns_string];

            let key_ns_string = get_static_str(env, "UIBlue");
            let b: CGFloat = msg![env; coder decodeFloatForKey:key_ns_string];

            log_dbg!(
                "[(UIColor*){:?} initWithCoder:{:?}] => count {}, r {}, g {}, b {}, a {}",
                this, coder, count, r, g, b, a
            );

            msg![env; this initWithRed:r green:g blue:b alpha:a]
        }
        2 => {
            let key_ns_string = get_static_str(env, "UIWhite");
            let w: CGFloat = msg![env; coder decodeFloatForKey:key_ns_string];

            log_dbg!(
                "[(UIColor*){:?} initWithCoder:{:?}] => count {}, w {}, a {}",
                this, coder, count, w, a
            );

            msg![env; this initWithWhite:w alpha:a]
        }
        0 if msg![env; coder containsValueForKey:(get_static_str(env, "UIPatternSelector"))] => {
            let color: id = msg_class![env; UIColor groupTableViewBackgroundColor];
            let cg: CGColorRef = msg![env; color CGColor];
            msg![env; this initWithCGColor:cg]
        }
        _ => unimplemented!("UIColor with {count} components")
    }
}

- (bool)getRed:(MutPtr<CGFloat>)r
         green:(MutPtr<CGFloat>)g
          blue:(MutPtr<CGFloat>)b
         alpha:(MutPtr<CGFloat>)a {
    let color = env.objc.borrow::<UIColorHostObject>(this).cg_color;
    if cg_color::image_pattern(&env.objc, color).is_some() { return false; }
    let (r_, g_, b_, a_) = cg_color::to_rgba(&env.objc, color);
    if !r.is_null() { env.mem.write(r, r_); }
    if !g.is_null() { env.mem.write(g, g_); }
    if !b.is_null() { env.mem.write(b, b_); }
    if !a.is_null() { env.mem.write(a, a_); }
    true
}

- (())set {
    () = msg![env; this setFill];
    msg![env; this setStroke]
}

- (())setStroke {
    let context = UIGraphicsGetCurrentContext(env);
    let color = env.objc.borrow::<UIColorHostObject>(this).cg_color;
    CGContextSetStrokeColorWithColor(env, context, color);
}

- (())setFill {
    let context = UIGraphicsGetCurrentContext(env);
    let color = env.objc.borrow::<UIColorHostObject>(this).cg_color;
    CGContextSetFillColorWithColor(env, context, color);
}

- (CGColorRef)CGColor {
    env.objc.borrow::<UIColorHostObject>(this).cg_color
}

- (())dealloc {
    let color = env.objc.borrow_mut::<UIColorHostObject>(this).cg_color;
    CGColorRelease(env, color);

    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)colorWithAlphaComponent:(CGFloat)a {
    let a = a.clamp(0.0, 1.0);
    let color = env.objc.borrow::<UIColorHostObject>(this).cg_color;
    let cg = cg_color::CGColorCreateCopyWithAlpha(env, color, a);
    let result: id = msg_class![env; UIColor colorWithCGColor:cg];
    CGColorRelease(env, cg);
    result
}

@end

// Undocumented classes used in NIBs
@implementation UICGColor: UIColor
@end
@implementation UIDeviceRGBColor: UIColor
@end

// Special subclass for standard colors with a static lifetime.
// See `get_standard_color`.
@implementation _touchHLE_UIColor_Static: UIColor

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(UIColorHostObject {
        cg_color: nil,
    });
    env.objc.alloc_static_object(this, host_object, &mut env.mem)
}

- (id) retain { this }
- (()) release {}
- (id) autorelease { this }

@end

};

/// Shortcut for use in Core Animation's compositor: get the RGBA triple for a
/// `UIColor*`.
pub fn get_rgba(objc: &ObjC, ui_color: id) -> (CGFloat, CGFloat, CGFloat, CGFloat) {
    let color = objc.borrow::<UIColorHostObject>(ui_color).cg_color;
    cg_color::to_rgba(objc, color)
}
