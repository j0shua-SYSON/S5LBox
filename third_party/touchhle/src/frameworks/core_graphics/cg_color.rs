/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CGColor.h`

use std::ops::{Add, Mul, Sub};
use std::rc::Rc;

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::frameworks::core_graphics::cg_color_space::{
    kCGColorSpaceGenericRGB, CGColorSpaceHostObject, CGColorSpaceRef,
};
use crate::frameworks::core_graphics::CGFloat;
use crate::image::Image;
use crate::mem::{ConstPtr, GuestUSize, MutPtr};
use crate::objc::{
    impl_HostObject_with_superclass, msg_super, objc_classes, ClassExports, HostObject, ObjC,
};
use crate::Environment;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// CGColor seems to be a CFType-based type, but in our implementation
// those are just Objective-C types, so we need a class for it, but its name is
// not visible anywhere.
@implementation _touchHLE_CGColor: NSObject
- (())dealloc {
    let components = env.objc.borrow::<ColorStorage>(this).components;
    if !components.is_null() { env.mem.free(components.cast()); }
    () = msg_super![env; this dealloc];
}
@end

};

#[derive(Copy, Clone)]
pub struct CGColorHostObject {
    pub color_space_name: &'static str,
    // this assumes usage of CGColorSpaceGenericRGB
    // TODO: support other color spaces
    pub r: CGFloat,
    pub g: CGFloat,
    pub b: CGFloat,
    pub a: CGFloat,
}
impl HostObject for CGColorHostObject {}

// Core Animation copies the RGBA value during interpolation. Keep the
// guest pointer returned by CGColorGetComponents tied to the color object
// itself, never to those temporary value copies.
struct ColorStorage {
    superclass: CGColorHostObject,
    components: MutPtr<CGFloat>,
    pattern: Option<ImagePattern>,
}
impl_HostObject_with_superclass!(ColorStorage);

/// Immutable pixels shared by colors, drawing state and layer snapshots.
pub type ImagePattern = Rc<Image>;

pub fn image_pattern(objc: &ObjC, color: CGColorRef) -> Option<ImagePattern> {
    if color.is_null() {
        return None;
    }
    objc.borrow::<ColorStorage>(color).pattern.clone()
}

pub fn from_pattern(env: &mut Environment, pattern: ImagePattern, alpha: CGFloat) -> CGColorRef {
    let color = from_rgba(env, (1.0, 1.0, 1.0, alpha));
    env.objc.borrow_mut::<ColorStorage>(color).pattern = Some(pattern);
    color
}
// Implemented to aid animation code.
// Theres are the operations needed for the interpolation.
impl Mul<f32> for CGColorHostObject {
    type Output = CGColorHostObject;

    fn mul(self, rhs: f32) -> Self::Output {
        CGColorHostObject {
            color_space_name: self.color_space_name,
            r: self.r * rhs,
            g: self.g * rhs,
            b: self.b * rhs,
            a: self.a * rhs,
        }
    }
}
impl Add<CGColorHostObject> for CGColorHostObject {
    type Output = CGColorHostObject;

    fn add(self, rhs: CGColorHostObject) -> Self::Output {
        CGColorHostObject {
            color_space_name: self.color_space_name,
            r: self.r + rhs.r,
            g: self.g + rhs.g,
            b: self.b + rhs.b,
            a: self.a + rhs.a,
        }
    }
}
impl Sub<CGColorHostObject> for CGColorHostObject {
    type Output = CGColorHostObject;

    fn sub(self, rhs: CGColorHostObject) -> Self::Output {
        CGColorHostObject {
            color_space_name: self.color_space_name,
            r: self.r - rhs.r,
            g: self.g - rhs.g,
            b: self.b - rhs.b,
            a: self.a - rhs.a,
        }
    }
}

pub type CGColorRef = CFTypeRef;
pub fn CGColorRelease(env: &mut Environment, c: CGColorRef) {
    if !c.is_null() {
        CFRelease(env, c);
    }
}
pub fn CGColorRetain(env: &mut Environment, c: CGColorRef) -> CGColorRef {
    if !c.is_null() {
        CFRetain(env, c)
    } else {
        c
    }
}

fn CGColorCreate(
    env: &mut Environment,
    space: CGColorSpaceRef,
    components: MutPtr<CGFloat>,
) -> CGColorRef {
    let color_space = env.objc.borrow::<CGColorSpaceHostObject>(space).name;
    assert_eq!(color_space, kCGColorSpaceGenericRGB);
    let r = env.mem.read(components);
    let g = env.mem.read(components + 1);
    let b = env.mem.read(components + 2);
    let a = env.mem.read(components + 3);
    from_rgba(env, (r, g, b, a))
}

fn CGColorCreateGenericRGB(
    env: &mut Environment,
    r: CGFloat,
    g: CGFloat,
    b: CGFloat,
    a: CGFloat,
) -> CGColorRef {
    from_rgba(env, (r, g, b, a))
}

fn CGColorEqualToColor(env: &mut Environment, a: CGColorRef, b: CGColorRef) -> bool {
    if a == b {
        return true;
    }
    if a.is_null() || b.is_null() || to_rgba(&env.objc, a) != to_rgba(&env.objc, b) {
        return false;
    }
    match (image_pattern(&env.objc, a), image_pattern(&env.objc, b)) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            Rc::ptr_eq(&a, &b) || (a.dimensions() == b.dimensions() && a.pixels() == b.pixels())
        }
        _ => false,
    }
}

fn CGColorGetNumberOfComponents(env: &mut Environment, color: CGColorRef) -> GuestUSize {
    if color.is_null() {
        return 0;
    }
    // A colored pattern supplies all components except opacity.
    if image_pattern(&env.objc, color).is_some() {
        1
    } else {
        4
    }
}

fn CGColorGetComponents(env: &mut Environment, color: CGColorRef) -> ConstPtr<CGFloat> {
    if color.is_null() {
        return ConstPtr::null();
    }
    let storage = env.objc.borrow_mut::<ColorStorage>(color);
    if storage.components.is_null() {
        let value = storage.superclass;
        let rgba = [value.r, value.g, value.b, value.a];
        let values = if storage.pattern.is_some() {
            &rgba[3..]
        } else {
            &rgba[..]
        };
        let components: MutPtr<CGFloat> = env
            .mem
            .alloc(values.len() as GuestUSize * crate::mem::guest_size_of::<CGFloat>())
            .cast();
        for (index, &component) in values.iter().enumerate() {
            env.mem.write(components + index as GuestUSize, component);
        }
        storage.components = components;
    }
    storage.components.cast_const()
}

fn CGColorGetAlpha(env: &mut Environment, color: CGColorRef) -> CGFloat {
    if color.is_null() {
        0.0
    } else {
        to_rgba(&env.objc, color).3
    }
}

pub fn CGColorCreateCopyWithAlpha(
    env: &mut Environment,
    color: CGColorRef,
    alpha: CGFloat,
) -> CGColorRef {
    if color.is_null() {
        return color;
    }
    if let Some(pattern) = image_pattern(&env.objc, color) {
        return from_pattern(env, pattern, alpha);
    }
    let (r, g, b, _) = to_rgba(&env.objc, color);
    from_rgba(env, (r, g, b, alpha))
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGColorGetNumberOfComponents(_)),
    export_c_func!(CGColorGetComponents(_)),
    export_c_func!(CGColorGetAlpha(_)),
    export_c_func!(CGColorCreateCopyWithAlpha(_, _)),
    export_c_func!(CGColorRetain(_)),
    export_c_func!(CGColorRelease(_)),
    export_c_func!(CGColorCreate(_, _)),
    export_c_func!(CGColorCreateGenericRGB(_, _, _, _)),
    export_c_func!(CGColorEqualToColor(_, _)),
];

/// Shortcut for use by `UIColor`: directly construct a `CGColor` instance from
/// an rgba tuple of CGFloats.
pub fn from_rgba(env: &mut Environment, rgba: (CGFloat, CGFloat, CGFloat, CGFloat)) -> CGColorRef {
    let (r, g, b, a) = rgba;
    let host_obj = Box::new(ColorStorage {
        superclass: CGColorHostObject {
            color_space_name: kCGColorSpaceGenericRGB,
            r,
            g,
            b,
            a,
        },
        components: MutPtr::null(),
        pattern: None,
    });
    let class = env.objc.get_known_class("_touchHLE_CGColor", &mut env.mem);
    env.objc.alloc_object(class, host_obj, &mut env.mem)
}

/// Shortcut for use by `UIColor`
pub fn to_rgba(objc: &ObjC, color: CGColorRef) -> (CGFloat, CGFloat, CGFloat, CGFloat) {
    let &CGColorHostObject {
        color_space_name,
        r,
        g,
        b,
        a,
        ..
    } = objc.borrow(color);
    assert_eq!(color_space_name, kCGColorSpaceGenericRGB);
    (r, g, b, a)
}
