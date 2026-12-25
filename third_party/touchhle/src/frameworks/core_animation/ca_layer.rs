/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `CALayer`.

use super::ca_transform_3d::CATransform3D;
use crate::matrix::Matrix;
use crate::dyld::{ConstantExports, HostConstant};
use crate::frameworks::core_animation::ca_transaction;
use crate::frameworks::core_foundation::time::CFTimeInterval;
use crate::frameworks::core_graphics::cg_affine_transform::{
    CGAffineTransform, CGAffineTransformIdentity,
};
use crate::frameworks::core_graphics::cg_bitmap_context::{
    CGBitmapContextCreate, CGBitmapContextGetHeight, CGBitmapContextGetWidth,
};
use crate::frameworks::core_graphics::cg_color::{self, CGColorHostObject, CGColorRef, ImagePattern};
use crate::frameworks::core_graphics::cg_color_space::{
    CGColorSpaceCreateDeviceRGB, CGColorSpaceRelease,
};
use crate::frameworks::core_graphics::cg_context::{
    CGContextClearRect, CGContextRef, CGContextRelease, CGContextTranslateCTM,
};
use crate::frameworks::core_graphics::cg_image::{
    kCGImageAlphaPremultipliedLast, kCGImageByteOrder32Big,
};
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_array;
use crate::frameworks::foundation::ns_string::{self, get_static_str, to_rust_string};
use crate::mem::{GuestUSize, Ptr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, todo_objc_setter,
    ClassExports, HostObject, ObjC,
};
use crate::Environment;
use std::collections::{HashMap, HashSet};

pub(super) const UNIT_RECT: CGRect = CGRect {
    origin: CGPoint { x: 0.0, y: 0.0 },
    size: CGSize {
        width: 1.0,
        height: 1.0,
    },
};

#[derive(Clone)]
pub(super) struct CALayerHostObject {
    /// Possibly nil, usually a UIView. This is a weak reference.
    delegate: id,
    /// Sublayers in back-to-front order. These are strong references.
    pub(super) sublayers: Vec<id>,
    /// The superlayer. This is a weak reference.
    superlayer: id,
    pub(super) bounds: CGRect,
    pub(super) position: CGPoint,
    pub(super) anchor_point: CGPoint,
    pub(super) affine_transform: CGAffineTransform,
    non_affine_transform: Option<CATransform3D>,
    pub(super) hidden: bool,
    pub(super) opaque: bool,
    pub(super) masks_to_bounds: bool,
    fill_mode: id,
    pub(super) opacity: f32,
    pub(super) background_color: Option<CGColorHostObject>,
    pub(super) background_pattern: Option<ImagePattern>,
    pub(super) pattern_texture: Option<super::composition::PatternTexture>,
    pub(super) corner_radius: CGFloat,
    pub(super) needs_display: bool,
    pub(super) display_deferred: bool,
    pub(super) needs_display_on_bounds_change: bool,
    /// `CGImageRef*`
    pub(super) contents: id,
    pub(super) contents_scale: CGFloat,
    pub(super) contents_center: CGRect,
    pub(super) contents_rect: CGRect,
    custom_values: std::rc::Rc<HashMap<String, id>>,
    /// For CAEAGLLayer only
    pub(super) drawable_properties: id,
    /// For CAEAGLLayer only (internal state for compositor)
    pub(super) presented_pixels: Option<(Vec<u8>, u32, u32)>,
    /// Internal, only exposed when calling `drawLayer:inContext:`
    pub(super) cg_context: Option<CGContextRef>,
    /// Internal state for compositor
    pub(super) gles_texture: Option<std::rc::Rc<crate::gles::gles11_raw::types::GLuint>>,
    /// Internal state for compositor
    pub(super) gles_texture_is_up_to_date: bool,
    pub(super) animations: HashMap<String, id>, // CAAnimation*
    pub(super) anonymous_animations: HashSet<id>, // CAAnimation*
}
impl HostObject for CALayerHostObject {}

impl CALayerHostObject {
    pub(super) fn render_transform(&self) -> Matrix<4> {
        let Some(t) = self.non_affine_transform else {
            return self.superlayer_to_layer_transform().into();
        };
        let matrix: Matrix<4> = t.into();
        Matrix::translate_3d(
            -self.bounds.origin.x - self.bounds.size.width * self.anchor_point.x,
            -self.bounds.origin.y - self.bounds.size.height * self.anchor_point.y,
            0.0,
        )
        .multiply(&matrix)
        .multiply(&Matrix::translate_3d(self.position.x, self.position.y, 0.0))
    }

    /// Internal helper method: generate a transformation matrix to transform
    /// from the superlayer's co-ordinate space (the space that the layer's
    /// position is specified in) to the layer's internal co-ordinate space
    /// (the space that the layer's bounds and its sublayers' positions are
    /// specified in).
    pub(super) fn superlayer_to_layer_transform(&self) -> CGAffineTransform {
        CGAffineTransform::make_translation(-self.bounds.origin.x, -self.bounds.origin.y)
            .concat(CGAffineTransform::make_translation(
                -self.bounds.size.width * self.anchor_point.x,
                -self.bounds.size.height * self.anchor_point.y,
            ))
            .concat(self.affine_transform)
            .concat(CGAffineTransform::make_translation(
                self.position.x,
                self.position.y,
            ))
    }
}

pub const kCAFilterLinear: &str = "kCAFilterLinear";
pub const kCAFilterNearest: &str = "kCAFilterNearest";
pub const kCAFilterTrilinear: &str = "kCAFilterTrilinear";

pub const CONSTANTS: ConstantExports = &[
    ("_kCAFilterLinear", HostConstant::NSString(kCAFilterLinear)),
    (
        "_kCAFilterNearest",
        HostConstant::NSString(kCAFilterNearest),
    ),
    (
        "_kCAFilterTrilinear",
        HostConstant::NSString(kCAFilterTrilinear),
    ),
];

impl Default for CALayerHostObject {
    fn default() -> Self {
        Self {
            delegate: nil,
            sublayers: Vec::new(),
            superlayer: nil,
            bounds: CGRect::default(),
            position: CGPoint { x: 0.0, y: 0.0 },
            anchor_point: CGPoint { x: 0.5, y: 0.5 },
            affine_transform: CGAffineTransformIdentity,
            non_affine_transform: None,
            hidden: false,
            opaque: false,
            masks_to_bounds: false,
            fill_mode: nil,
            opacity: 1.0,
            background_color: None,
            background_pattern: None,
            pattern_texture: None,
            corner_radius: 0.0,
            needs_display: false,
            display_deferred: false,
            needs_display_on_bounds_change: false,
            contents: nil,
            contents_scale: 1.0,
            contents_center: UNIT_RECT,
            contents_rect: UNIT_RECT,
            custom_values: Default::default(),
            drawable_properties: nil,
            presented_pixels: None,
            cg_context: None,
            gles_texture: None,
            gles_texture_is_up_to_date: false,
            animations: HashMap::new(),
            anonymous_animations: HashSet::new(),
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation CALayer: NSObject

+ (id)alloc {
    env.objc.alloc_object(this, Box::<CALayerHostObject>::default(), &mut env.mem)
}

+ (id)layer {
    let new_layer: id = msg![env; this alloc];
    msg![env; new_layer init]
}

- (())dealloc {
    super::composition::forget_layer(env, this);
    let &mut CALayerHostObject {
        drawable_properties,
        fill_mode,
        contents,
        superlayer,
        cg_context,
        ref mut sublayers,
        ref mut animations,
        ref mut anonymous_animations,
        ref mut custom_values,
        ..
    } = env.objc.borrow_mut(this);
    let sublayers = std::mem::take(sublayers);
    let animations = std::mem::take(animations);
    let anonymous_animations = std::mem::take(anonymous_animations);
    let custom_values = std::mem::take(custom_values);
    for &value in custom_values.values() {
        release(env, value);
    }

    for animation in animations.into_values().chain(anonymous_animations) {
        release(env, animation);
    }

    release(env, fill_mode);
    if drawable_properties != nil {
        release(env, drawable_properties);
    }

    if contents != nil {
        release(env, contents);
    }

    if let Some(cg_context) = cg_context {
        CGContextRelease(env, cg_context);
    }

    assert!(superlayer == nil);
    for sublayer in sublayers {
        env.objc.borrow_mut::<CALayerHostObject>(sublayer).superlayer = nil;
        release(env, sublayer);
    }

    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)delegate {
    env.objc.borrow::<CALayerHostObject>(this).delegate
}
- (())setDelegate:(id)delegate {
    env.objc.borrow_mut::<CALayerHostObject>(this).delegate = delegate;
}

- (id)superlayer {
    env.objc.borrow::<CALayerHostObject>(this).superlayer
}
- (id)sublayers {
    let layers = env.objc.borrow::<CALayerHostObject>(this).sublayers.clone();
    if layers.is_empty() { return nil; }
    for &layer in &layers { retain(env, layer); }
    let array = ns_array::from_vec(env, layers);
    autorelease(env, array)
}
// TODO: setSublayers:

- (())addSublayer:(id)layer {
    if env.objc.borrow::<CALayerHostObject>(layer).superlayer == this {
        () = msg![env; this bringSublayerToFront:layer];
    } else {
        retain(env, layer);
        () = msg![env; layer removeFromSuperlayer];
        env.objc.borrow_mut::<CALayerHostObject>(layer).superlayer = this;
        env.objc.borrow_mut::<CALayerHostObject>(this).sublayers.push(layer);
    }
}

- (())insertSublayer:(id)layer atIndex:(u32)idx {
    retain(env, layer);
    () = msg![env; layer removeFromSuperlayer];
    env.objc.borrow_mut::<CALayerHostObject>(layer).superlayer = this;

    let CALayerHostObject { ref mut sublayers, .. } = env.objc.borrow_mut(this);
    sublayers.insert(idx.try_into().unwrap(), layer);
}

- (())insertSublayer:(id)layer below:(id)sibling {
    assert!(layer != nil && layer != this);
    if sibling != nil {
        assert_eq!(env.objc.borrow::<CALayerHostObject>(sibling).superlayer, this);
    }
    if layer == sibling { return; }
    retain(env, layer);
    () = msg![env; layer removeFromSuperlayer];
    env.objc.borrow_mut::<CALayerHostObject>(layer).superlayer = this;

    let CALayerHostObject { ref mut sublayers, .. } = env.objc.borrow_mut(this);
    let idx = if sibling == nil { 0 } else {
        sublayers.iter().position(|&sublayer| sublayer == sibling).unwrap()
    };
    sublayers.insert(idx, layer);
}

- (())insertSublayer:(id)layer above:(id)sibling {
    assert!(layer != nil && layer != this);
    if sibling != nil {
        assert_eq!(env.objc.borrow::<CALayerHostObject>(sibling).superlayer, this);
    }
    if layer == sibling { return; }
    retain(env, layer);
    () = msg![env; layer removeFromSuperlayer];
    env.objc.borrow_mut::<CALayerHostObject>(layer).superlayer = this;
    let host = env.objc.borrow_mut::<CALayerHostObject>(this);
    let idx = if sibling == nil { host.sublayers.len() } else {
        host.sublayers.iter().position(|&child| child == sibling).unwrap() + 1
    };
    host.sublayers.insert(idx, layer);
}

- (())removeFromSuperlayer {
    let CALayerHostObject { ref mut superlayer, .. } = env.objc.borrow_mut(this);
    let superlayer = std::mem::take(superlayer);
    if superlayer == nil {
        return;
    }

    let CALayerHostObject { ref mut sublayers, .. } = env.objc.borrow_mut(superlayer);
    let idx = sublayers.iter().position(|&sublayer| sublayer == this).unwrap();
    let sublayer = sublayers.remove(idx);
    assert!(sublayer == this);
    release(env, this);
}

- (id)fillMode {
    let value = env.objc.borrow::<CALayerHostObject>(this).fill_mode;
    if value == nil { get_static_str(env, super::ca_animation::kCAFillModeRemoved) } else { value }
}
- (())setFillMode:(id)value {
    let copy: id = msg![env; value copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<CALayerHostObject>(this).fill_mode, copy);
    release(env, old);
}

- (CGRect)bounds {
    env.objc.borrow::<CALayerHostObject>(this).bounds
}
- (())setBounds:(CGRect)bounds {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_bounds = std::mem::replace(&mut host_object.bounds, bounds);
    if host_object.display_deferred && bounds.size.width > 0.0 && bounds.size.height > 0.0 {
        host_object.needs_display = true;
    }
    if is_implicit_animation_enabled(env, this) && old_bounds != bounds {
        let old_bounds: id = msg_class![env; NSValue valueWithCGRect:old_bounds];
        let bounds: id = msg_class![env; NSValue valueWithCGRect:bounds];
        add_default_implied_basic_animation(env, this, "bounds", old_bounds, bounds);
    }
    if env.objc.borrow::<CALayerHostObject>(this).needs_display_on_bounds_change {
        () = msg![env; this setNeedsDisplay];
    }
}

- (CGPoint)position {
    env.objc.borrow::<CALayerHostObject>(this).position
}
- (())setPosition:(CGPoint)position {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_position = std::mem::replace(&mut host_object.position, position);
    if is_implicit_animation_enabled(env, this) && old_position != position {
        let old_position: id = msg_class![env; NSValue valueWithCGPoint:old_position];
        let position: id = msg_class![env; NSValue valueWithCGPoint:position];
        add_default_implied_basic_animation(env, this, "position", old_position, position);
    }
}

- (CGPoint)anchorPoint {
    env.objc.borrow::<CALayerHostObject>(this).anchor_point
}
- (())setAnchorPoint:(CGPoint)anchor_point {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_anchor_point = std::mem::replace(&mut host_object.anchor_point, anchor_point);
    if is_implicit_animation_enabled(env, this) && old_anchor_point != anchor_point {
        let old_anchor_point: id = msg_class![env; NSValue valueWithCGPoint:old_anchor_point];
        let anchor_point: id = msg_class![env; NSValue valueWithCGPoint:anchor_point];
        add_default_implied_basic_animation(env, this, "anchorPoint", old_anchor_point, anchor_point);
    }
}

- (CATransform3D)transform {
    let layer = env.objc.borrow::<CALayerHostObject>(this);
    layer.non_affine_transform.unwrap_or_else(|| layer.affine_transform.into())
}
- (())setTransform:(CATransform3D)transform {
    let layer = env.objc.borrow_mut::<CALayerHostObject>(this);
    layer.non_affine_transform = (!transform.is_affine()).then_some(transform);
    layer.affine_transform = transform.affine();
}

- (CGAffineTransform)affineTransform {
    env.objc.borrow::<CALayerHostObject>(this).affine_transform
}
- (())setAffineTransform:(CGAffineTransform)affine_transform {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    host_object.non_affine_transform = None;
    let old_affine_transform = std::mem::replace(&mut host_object.affine_transform, affine_transform);
    if is_implicit_animation_enabled(env, this) && old_affine_transform != affine_transform {
        log!("TODO: Implicit animation for affineTransform change from {old_affine_transform:?} to {affine_transform:?}");
    }
}

- (CGRect)frame {
    let host_obj @ &CALayerHostObject {
        bounds,
        ..
    } = env.objc.borrow(this);
    host_obj.superlayer_to_layer_transform().apply_to_rect(CGRect {
        origin: CGPoint { x: bounds.origin.x, y: bounds.origin.y },
        size: bounds.size,
    })
}
- (())setFrame:(CGRect)frame {
    let CALayerHostObject {
        anchor_point,
        affine_transform,
        ..
    } = env.objc.borrow_mut(this);

    let inverse_transform = CGAffineTransform::make_translation(
        -frame.size.width * anchor_point.x,
        -frame.size.height * anchor_point.y,
    )
    .concat(*affine_transform).invert();

    // Not the same as ::apply_to_size() as this does not ignore translation.
    let transformed_size = inverse_transform.apply_to_rect(CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: frame.size
    }).size;
    let transformed_offset = inverse_transform.apply_to_point(CGPoint { x: 0.0, y: 0.0 });

    let new_position = CGPoint {
        x: frame.origin.x + transformed_offset.x,
        y: frame.origin.y + transformed_offset.y,
    };
    () = msg![env; this setPosition:new_position];
    let new_bounds = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: transformed_size,
    };
    () = msg![env; this setBounds:new_bounds];
}

- (bool)isHidden {
    env.objc.borrow::<CALayerHostObject>(this).hidden
}
- (())setHidden:(bool)hidden {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_hidden = std::mem::replace(&mut host_object.hidden, hidden);
    if is_implicit_animation_enabled(env, this) && old_hidden != hidden {
        // i kinda hate this
        let old_hidden: id = msg_class![env; NSNumber numberWithBool:old_hidden];
        let hidden: id = msg_class![env; NSNumber numberWithBool:hidden];
        add_default_implied_basic_animation(env, this, "hidden", old_hidden, hidden);
    }
}

- (bool)isOpaque {
    env.objc.borrow::<CALayerHostObject>(this).opaque
}
- (())setOpaque:(bool)opaque {
    env.objc.borrow_mut::<CALayerHostObject>(this).opaque = opaque;
}

- (bool)masksToBounds {
    env.objc.borrow::<CALayerHostObject>(this).masks_to_bounds
}
- (())setMasksToBounds:(bool)mask {
    env.objc.borrow_mut::<CALayerHostObject>(this).masks_to_bounds = mask;
}

- (f32)opacity {
    env.objc.borrow::<CALayerHostObject>(this).opacity
}
- (())setOpacity:(f32)opacity {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_opacity = std::mem::replace(&mut host_object.opacity, opacity);
    if is_implicit_animation_enabled(env, this) && old_opacity != opacity {
        let old_opacity: id = msg_class![env; NSNumber numberWithFloat:old_opacity];
        let opacity: id = msg_class![env; NSNumber numberWithFloat:opacity];
        add_default_implied_basic_animation(env, this, "opacity", old_opacity, opacity);
    }
}

- (CGColorRef)backgroundColor {
    if let Some(bg_color) = env.objc.borrow::<CALayerHostObject>(this).background_color {
        let CGColorHostObject { r, g, b, a, .. } = bg_color;
        let pattern = env.objc.borrow::<CALayerHostObject>(this).background_pattern.clone();
        let obj = match pattern {
            Some(image) => cg_color::from_pattern(env, image, a),
            None => cg_color::from_rgba(env, (r, g, b, a)),
        };
        autorelease(env, obj)
    } else {
        nil
    }
}
- (())setBackgroundColor:(CGColorRef)new_color_ref {
    let old_color_ref = msg![env; this backgroundColor];
    let new_color = if new_color_ref == nil {
        None
    } else {
        Some(*env.objc.borrow::<CGColorHostObject>(new_color_ref))
    };
    let pattern = cg_color::image_pattern(&env.objc, new_color_ref);
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    // Interpolating RGB components does not interpolate a pattern's pixels.
    let solid = pattern.is_none() && host_object.background_pattern.is_none();
    if !matches!((&pattern, &host_object.background_pattern),
        (Some(a), Some(b)) if std::rc::Rc::ptr_eq(a,b)) {
        host_object.pattern_texture = None;
    }
    host_object.background_pattern = pattern;
    host_object.background_color = new_color;
    if solid && is_implicit_animation_enabled(env, this) && old_color_ref != nil && new_color_ref != nil {
        add_default_implied_basic_animation(env, this, "backgroundColor", old_color_ref, new_color_ref);
    }
}

- (CGFloat)cornerRadius {
    env.objc.borrow::<CALayerHostObject>(this).corner_radius
}
- (())setCornerRadius:(CGFloat)corner_radius {
    let host_object = env.objc.borrow_mut::<CALayerHostObject>(this);
    let old_corner_radius = std::mem::replace(&mut host_object.corner_radius, corner_radius);
    if is_implicit_animation_enabled(env, this) && old_corner_radius != corner_radius {
        let old_corner_radius: id = msg_class![env; NSNumber numberWithFloat:old_corner_radius];
        let corner_radius: id = msg_class![env; NSNumber numberWithFloat:corner_radius];
        add_default_implied_basic_animation(env, this, "cornerRadius", old_corner_radius, corner_radius);
    }
}

- (bool)needsDisplay {
    env.objc.borrow::<CALayerHostObject>(this).needs_display
}
- (())setNeedsDisplay {
    env.objc.borrow_mut::<CALayerHostObject>(this).needs_display = true;
}

- (bool)needsDisplayOnBoundsChange {
    env.objc.borrow::<CALayerHostObject>(this).needs_display_on_bounds_change
}
- (())setNeedsDisplayOnBoundsChange:(bool)value {
    env.objc.borrow_mut::<CALayerHostObject>(this).needs_display_on_bounds_change = value;
}

- (())setNeedsDisplayInRect:(CGRect)rect {
    let bounds = env.objc.borrow::<CALayerHostObject>(this).bounds;
    if intersects_display_bounds(rect, bounds) {
        // Backing stores are currently redrawn as a whole. Preserve deferred,
        // coalesced invalidation until partial backing-store updates exist.
        () = msg![env; this setNeedsDisplay];
    }
}
- (())displayIfNeeded {
    let &mut CALayerHostObject {
        ref mut needs_display,
        delegate,
        ..
    } = env.objc.borrow_mut(this);
    if !std::mem::take(needs_display) {
        return;
    }

    if delegate == nil {
        return;
    }

    let delegate_class = ObjC::read_isa(delegate, &env.mem);

    // According to the Core Animation Programming Guide, a layer delegate must
    // provide either displayLayer: or drawLayer:inContext:, and the former is
    // called if both are defined.

    if env.objc.class_has_method_named(delegate_class, "displayLayer:") {
        () = msg![env; delegate displayLayer:this];
        return;
    }

    let &mut CALayerHostObject {
        cg_context,
        ref mut gles_texture_is_up_to_date,
        bounds: CGRect { origin, size },
        ..
    } = env.objc.borrow_mut(this);

    *gles_texture_is_up_to_date = false;

    // TODO: more correctly handle non-integer sizes?
    let int_width = size.width.round() as GuestUSize;
    let int_height = size.height.round() as GuestUSize;

    let need_new_context = cg_context.is_none_or(|existing|
            CGBitmapContextGetWidth(env, existing) != int_width ||
            CGBitmapContextGetHeight(env, existing) != int_height
    );
    let cg_context = if need_new_context {
        let layer = env.objc.borrow_mut::<CALayerHostObject>(this);
        layer.cg_context = None;
        if let Some(old_context) = cg_context {
            if layer.contents == nil && layer.presented_pixels.is_none() {
                layer.gles_texture = None;
            }
            CGContextRelease(env, old_context);
        }

        // Make sure this is in sync with the code in composition.rs that
        // uploads the texture!
        // TODO: is this the right color space?
        let color_space = CGColorSpaceCreateDeviceRGB(env);
        let cg_context = CGBitmapContextCreate(
            env,
            Ptr::null(),
            int_width,
            int_height,
            8, // bpp
            0, // let Core Graphics choose and validate the stride
            color_space,
            kCGImageByteOrder32Big | kCGImageAlphaPremultipliedLast
        );
        CGColorSpaceRelease(env, color_space);
        // A layer awaiting layout can have an empty drawable. A null context
        // is not a backing store and must never reach drawing or texture upload.
        let layer = env.objc.borrow_mut::<CALayerHostObject>(this);
        layer.display_deferred = cg_context.is_null();
        if layer.display_deferred { return; }
        layer.cg_context = Some(cg_context);
        cg_context
    } else {
        cg_context.unwrap()
    };

    CGContextTranslateCTM(env, cg_context, -origin.x, -origin.y);
    // TODO: move clearing to UIKit (clearsContextBeforeDrawing)?
    CGContextClearRect(env, cg_context, CGRect { origin, size });
    () = msg![env; delegate drawLayer:this inContext:cg_context];
    CGContextTranslateCTM(env, cg_context, origin.x, origin.y);
}

// Core Animation supports per-layer keys that have no accessor or ivar.
// Leave ordinary properties on NSObject's existing KVC path.
- (id)valueForUndefinedKey:(id)key {
    let key = to_rust_string(env, key);
    env.objc.borrow::<CALayerHostObject>(this).custom_values.get(key.as_ref()).copied().unwrap_or(nil)
}

- (())setValue:(id)value forUndefinedKey:(id)key {
    let key = to_rust_string(env, key);
    retain(env, value);
    let layer = env.objc.borrow_mut::<CALayerHostObject>(this);
    let values = std::rc::Rc::make_mut(&mut layer.custom_values);
    let previous = if value == nil { values.remove(key.as_ref()) } else { values.insert(key.into_owned(), value) };
    if let Some(previous) = previous { release(env, previous); }
}

- (CGRect)contentsCenter { env.objc.borrow::<CALayerHostObject>(this).contents_center }
- (())setContentsCenter:(CGRect)rect {
    env.objc.borrow_mut::<CALayerHostObject>(this).contents_center = rect;
}
- (CGRect)contentsRect { env.objc.borrow::<CALayerHostObject>(this).contents_rect }
- (())setContentsRect:(CGRect)rect {
    env.objc.borrow_mut::<CALayerHostObject>(this).contents_rect = rect;
}

- (CGFloat)contentsScale { env.objc.borrow::<CALayerHostObject>(this).contents_scale }
- (())setContentsScale:(CGFloat)scale {
    if scale.is_finite() && scale > 0.0 {
        let layer = env.objc.borrow_mut::<CALayerHostObject>(this);
        if layer.contents_scale != scale {
            layer.contents_scale = scale;
            layer.needs_display = true;
        }
    }
}
// CGImageRef*
- (id)contents {
    env.objc.borrow::<CALayerHostObject>(this).contents
}
- (())setContents:(id)new_contents {
    let host_obj = env.objc.borrow_mut::<CALayerHostObject>(this);
    host_obj.gles_texture_is_up_to_date = false;
    let old_contents = std::mem::replace(&mut host_obj.contents, new_contents);
    retain(env, new_contents);
    release(env, old_contents);
}

- (())setEdgeAntialiasingMask:(u32)mask {
    todo_objc_setter!(this, mask);
}

- (())setMagnificationFilter:(id)filter {
    todo_objc_setter!(this, ns_string::to_rust_string(env, filter));
}

- (())setMinificationFilter:(id)filter {
    todo_objc_setter!(this, ns_string::to_rust_string(env, filter));
}

- (bool)containsPoint:(CGPoint)point {
    let bounds: CGRect = msg![env; this bounds];
    let x_range = bounds.origin.x..(bounds.origin.x + bounds.size.width);
    let y_range = bounds.origin.y..(bounds.origin.y + bounds.size.height);
    let CGPoint {x, y} = point;
    x_range.contains(&x) && y_range.contains(&y)
}

- (CGPoint)convertPoint:(CGPoint)point
              fromLayer:(id)other { // CALayer*

    if this == other {
        return point;
    }

    let res = transform_for_conversion(env, this, other).apply_to_point(point);
    log_dbg!("Converted {point:?} from {other:?} to {this:?}: {res:?}");
    res
}
- (CGPoint)convertPoint:(CGPoint)point
                toLayer:(id)other { // CALayer*
    if this == other {
        return point;
    }

    let res = transform_for_conversion(env, other, this).apply_to_point(point);
    log_dbg!("Converted {point:?} from {this:?} to {other:?}: {res:?}");
    res
}
- (CGRect)convertRect:(CGRect)rect
            fromLayer:(id)other { // CALayer*

    if this == other {
        return rect;
    }

    let res = transform_for_conversion(env, this, other).apply_to_rect(rect);
    log_dbg!("Converted {rect:?} from {other:?} to {this:?}: {res:?}");
    res
}
- (CGRect)convertRect:(CGRect)rect
              toLayer:(id)other { // CALayer*
    if this == other {
        return rect;
    }

    let res = transform_for_conversion(env, other, this).apply_to_rect(rect);
    log_dbg!("Converted {rect:?} from {this:?} to {other:?}: {res:?}");
    res
}

- (())addAnimation:(id)anim // CAAnimation*
            forKey:(id)key { // NSString*
    let transition = super::ca_animation::is_transition(env, anim);
    // Playback state belongs to the installed copy, not the caller's object.
    let anim: id = msg![env; anim copy];
    if transition { super::ca_animation::capture_transition(env, anim, this); }
    let duration: CFTimeInterval = msg![env; anim duration];
    if duration <= 0.0 {
        // From the docs:
        //  If the duration property of the animation is zero or negative, the
        //  duration is changed to the current value of the
        //  kCATransactionAnimationDuration transaction property (if set) or to
        //  the default value of 0.25 seconds.
        let duration: CFTimeInterval = msg_class![env; CATransaction animationDuration];
        () = msg![env; anim setDuration:duration];
    }

    if key == nil {
        log_dbg!("[(CALayer*){:?} addAnimation:{:?} forKey:{:?}]", this, anim, key);
        let inserted = env.objc.borrow_mut::<CALayerHostObject>(this).anonymous_animations.insert(anim);
        assert!(inserted);
    } else {
        let key_string = to_rust_string(env, key);
        log_dbg!("[(CALayer*){:?} addAnimation:{:?} forKey:{:?} ({:?})]", this, anim, key, key_string);
        let replaced = env.objc.borrow_mut::<CALayerHostObject>(this).animations.insert(key_string.to_string(), anim);
        if let Some(replaced) = replaced {
            super::ca_animation::cancel(env, replaced);
            release(env, replaced);
        }
    }
}

- (())removeAnimationForKey:(id)key { // NSString*
    let key_string = to_rust_string(env, key);
    log_dbg!("[(CALayer*){:?} removeAnimationForKey:{:?} ({:?})]", this, key, key_string);
    if let Some(anim) = env.objc.borrow_mut::<CALayerHostObject>(this).animations.remove(&*key_string) {
        super::ca_animation::cancel(env, anim);
        release(env, anim);
    };
}

- (())removeAllAnimations {
    let state = env.objc.borrow_mut::<CALayerHostObject>(this);
    let named = std::mem::take(&mut state.animations);
    let anonymous = std::mem::take(&mut state.anonymous_animations);
    for animation in named.into_values().chain(anonymous) {
        super::ca_animation::cancel(env, animation);
        release(env, animation);
    }
}

- (id)animationForKey:(id)key {
    let key = to_rust_string(env, key);
    env.objc.borrow::<CALayerHostObject>(this).animations.get(key.as_ref()).copied().unwrap_or(nil)
}

// TODO: more

@end

};

/// Keep unrelated backing layers in their original slots during a view swap.
pub(crate) fn exchange_sublayers(env: &mut Environment, parent: id, a: id, b: id) {
    let children = &mut env.objc.borrow_mut::<CALayerHostObject>(parent).sublayers;
    if let (Some(i), Some(j)) = (
        children.iter().position(|&child| child == a),
        children.iter().position(|&child| child == b),
    ) {
        children.swap(i, j);
    }
}

pub fn remove_anonymous_animation(env: &mut Environment, layer: id, animation: id) {
    let removed = env
        .objc
        .borrow_mut::<CALayerHostObject>(layer)
        .anonymous_animations
        .remove(&animation);
    assert!(removed);
    release(env, animation);
}

pub(crate) fn intersects_display_bounds(rect: CGRect, bounds: CGRect) -> bool {
    rect.size.width > 0.0
        && rect.size.height > 0.0
        && bounds.size.width > 0.0
        && bounds.size.height > 0.0
        && rect.origin.x < bounds.origin.x + bounds.size.width
        && rect.origin.x + rect.size.width > bounds.origin.x
        && rect.origin.y < bounds.origin.y + bounds.size.height
        && rect.origin.y + rect.size.height > bounds.origin.y
}

fn transform_for_conversion(env: &mut Environment, this: id, other: id) -> CGAffineTransform {
    // The convertPoint methods can be used in two ways:
    // - If two layers are provided (one as the receiver, one as a parameter),
    //   then the layers are required to have a common ancestor, and it will be
    //   used to provide a reference for converting the point/rect.
    // - If one layer is provided, and the other layer is nil, then the layer
    //   is resolved to the co-ordinate space of the origin of the layer at the
    //   top of the hierarchy. This is effectively the same as screen space, or
    //   the co-ordinate space that windows live in.
    let need_common_ancestor = this != nil && other != nil;
    assert!(!(this == nil && other == nil));

    // This algorithm attempts to efficiently find the common ancestor of the
    // two layers by walking up each layer's superlayer chain, one at a time,
    // alternating between layers until it finds a match.
    // For the single-layer case, it of course only walks its superlayer chain.

    // Maps of layer pointers to transforms that map that layer's co-ordinate
    // space to that of the starting layer for the iteration.
    let mut this_map = HashMap::from([(this, CGAffineTransformIdentity)]);
    let mut other_map = HashMap::from([(other, CGAffineTransformIdentity)]);
    // Current iteration state.
    let mut this_superlayer = this;
    let mut this_transform = CGAffineTransformIdentity;
    let mut other_superlayer = other;
    let mut other_transform = CGAffineTransformIdentity;
    let (common_ancestor, this_transform, other_transform) = loop {
        if this_superlayer != nil {
            let this_hostobj: &CALayerHostObject = env.objc.borrow(this_superlayer);
            let next = this_hostobj.superlayer;
            let next_transform =
                this_transform.concat(this_hostobj.superlayer_to_layer_transform());
            if need_common_ancestor && next != nil {
                if let Some(&other_transform) = other_map.get(&next) {
                    break (next, next_transform, other_transform);
                }
                this_map.insert(next, next_transform);
            }
            this_superlayer = next;
            this_transform = next_transform;
        }

        if other_superlayer != nil {
            let other_hostobj: &CALayerHostObject = env.objc.borrow(other_superlayer);
            let next = other_hostobj.superlayer;
            let next_transform =
                other_transform.concat(other_hostobj.superlayer_to_layer_transform());
            if need_common_ancestor && next != nil {
                if let Some(&this_transform) = this_map.get(&next) {
                    break (next, this_transform, next_transform);
                }
                other_map.insert(next, next_transform);
            }
            other_superlayer = next;
            other_transform = next_transform;
        }

        if this_superlayer == nil && other_superlayer == nil {
            if need_common_ancestor {
                panic!("Layers {this:?} and {other:?} have no common ancestor!");
            } else {
                break (nil, this_transform, other_transform);
            }
        }
    };

    assert!((common_ancestor == nil) != need_common_ancestor);
    if need_common_ancestor {
        log_dbg!("{this:?} and {other:?}'s common ancestor: {common_ancestor:?}",);
    }
    log_dbg!("{this:?}'s transform in {common_ancestor:?}: {this_transform:?}");
    log_dbg!("{other:?}'s transform in {common_ancestor:?}: {other_transform:?}");
    let other_to_this = other_transform.concat(this_transform.invert());
    log_dbg!("Transform from {other:?} to {this:?}: {other_to_this:?}");
    other_to_this
}

/// Interrupt only implicit animations affecting the same property. Reading the
/// presentation state here must not send start/finish messages or advance
/// other animations on this layer.
pub(super) fn begin_from_current_state(env: &mut Environment, layer: id, animation: id) {
    if !env.objc.object_has_method_named(&env.mem, animation, "setFromValue:") {
        return;
    }
    let path: id = msg![env; animation keyPath];
    if path == nil { return; }
    let key = to_rust_string(env, path).into_owned();
    if !matches!(key.as_str(), "bounds" | "position" | "anchorPoint" | "opacity" | "hidden" | "cornerRadius") {
        return;
    }
    let mut previous: Vec<id> = env.objc.borrow::<CALayerHostObject>(layer)
        .anonymous_animations.iter().copied().collect();
    previous.retain(|&old| {
        if !env.objc.object_has_method_named(&env.mem, old, "keyPath") {
            return false;
        }
        let old_path: id = msg![env; old keyPath];
        old_path != nil && to_rust_string(env, old_path) == key
    });
    if previous.is_empty() { return; }
    let (current, _) = super::animation::State::default().sample(env, layer, false);
    let value: id = match key.as_str() {
        "bounds" => msg_class![env; NSValue valueWithCGRect:(current.bounds)],
        "position" => msg_class![env; NSValue valueWithCGPoint:(current.position)],
        "anchorPoint" => msg_class![env; NSValue valueWithCGPoint:(current.anchor_point)],
        "opacity" => msg_class![env; NSNumber numberWithFloat:(current.opacity)],
        "hidden" => msg_class![env; NSNumber numberWithBool:(current.hidden)],
        "cornerRadius" => msg_class![env; NSNumber numberWithFloat:(current.corner_radius)],
        _ => unreachable!(),
    };
    () = msg![env; animation setFromValue:value];
    // Detach all replaced entries before calling any guest delegates.
    for &old in &previous {
        env.objc.borrow_mut::<CALayerHostObject>(layer).anonymous_animations.remove(&old);
    }
    for old in previous {
        super::ca_animation::cancel(env, old);
        release(env, old);
    }
}

fn add_default_implied_basic_animation(
    env: &mut Environment,
    layer: id,
    key_path: &'static str,
    from_value: id,
    to_value: id,
) {
    let key_path = get_static_str(env, key_path);
    let animation = msg_class![env; CABasicAnimation animationWithKeyPath:key_path];
    () = msg![env; animation setFromValue: from_value];
    () = msg![env; animation setToValue: to_value];
    ca_transaction::ThreadLocalState::add_animation(env, layer, animation);
}

// TODO: Remove once CAActions are implemented
fn is_implicit_animation_enabled(env: &mut Environment, layer: id) -> bool {
    // CALayers have implicit animations enabled by default, but UIKit doesn't
    // unless there's an active UIView animation block.
    let delegate = msg![env; layer delegate];
    let uiview_class = env.objc.get_known_class("UIView", &mut env.mem);
    let delegate_is_uiview: bool = msg![env; delegate isKindOfClass:uiview_class];
    let state = &env.framework_state.uikit.ui_view;
    !delegate_is_uiview || (!state.animations_disabled && state.animation_block_count > 0)
}
