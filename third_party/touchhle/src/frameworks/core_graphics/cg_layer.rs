/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Offscreen Quartz drawing layers backed by the existing bitmap renderer.
use super::cg_bitmap_context::{CGBitmapContextCreate, CGBitmapContextCreateImage};
use super::cg_color_space::{CGColorSpaceCreateDeviceRGB, CGColorSpaceRelease};
use super::cg_context::{CGContextDrawImage, CGContextRef, CGContextRelease};
use super::cg_image::{kCGImageAlphaPremultipliedLast, CGImageRelease};
use super::{CGPoint, CGRect, CGSize};
use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::core_foundation::{CFRelease, CFRetain, CFTypeRef};
use crate::mem::MutVoidPtr;
use crate::objc::{nil, objc_classes, ClassExports, HostObject};
use crate::Environment;

struct Layer {
    context: CGContextRef,
    size: CGSize,
}
impl HostObject for Layer {}
pub const CLASSES: ClassExports = objc_classes! {
(env,this,_cmd);
@implementation _touchHLE_CGLayer: NSObject
- (())dealloc {
    let context = env.objc.borrow::<Layer>(this).context;
    CGContextRelease(env, context);
    env.objc.dealloc_object(this, &mut env.mem);
}
@end
};

type CGLayerRef = CFTypeRef;

fn CGLayerCreateWithContext(
    env: &mut Environment,
    source: CGContextRef,
    size: CGSize,
    _options: CFTypeRef,
) -> CGLayerRef {
    let (width, height) = (size.width, size.height);
    if source.is_null()
        || !width.is_finite()
        || !height.is_finite()
        || width <= 0.0
        || height <= 0.0
    {
        return nil;
    }
    let rgb = CGColorSpaceCreateDeviceRGB(env);
    let context = CGBitmapContextCreate(
        env,
        MutVoidPtr::null(),
        width.ceil() as u32,
        height.ceil() as u32,
        8,
        0,
        rgb,
        kCGImageAlphaPremultipliedLast,
    );
    CGColorSpaceRelease(env, rgb);
    if context.is_null() {
        return nil;
    }
    let class = env.objc.get_known_class("_touchHLE_CGLayer", &mut env.mem);
    env.objc
        .alloc_object(class, Box::new(Layer { context, size }), &mut env.mem)
}
fn CGLayerGetContext(env: &mut Environment, layer: CGLayerRef) -> CGContextRef {
    if layer == nil {
        return nil;
    }
    env.objc.borrow::<Layer>(layer).context
}
fn CGLayerGetSize(env: &mut Environment, layer: CGLayerRef) -> CGSize {
    if layer == nil {
        return CGSize {
            width: 0.0,
            height: 0.0,
        };
    }
    env.objc.borrow::<Layer>(layer).size
}
fn CGLayerRetain(env: &mut Environment, layer: CGLayerRef) -> CGLayerRef {
    if layer != nil {
        CFRetain(env, layer);
    }
    layer
}
fn CGLayerRelease(env: &mut Environment, layer: CGLayerRef) {
    if layer != nil {
        CFRelease(env, layer);
    }
}
fn CGContextDrawLayerInRect(
    env: &mut Environment,
    dst: CGContextRef,
    rect: CGRect,
    layer: CGLayerRef,
) {
    if dst == nil || layer == nil {
        return;
    }
    // Snapshot per draw, including a layer drawn back into its own context.
    let source = CGLayerGetContext(env, layer);
    let image = CGBitmapContextCreateImage(env, source);
    if image != nil {
        CGContextDrawImage(env, dst, rect, image);
        CGImageRelease(env, image);
    }
}
fn CGContextDrawLayerAtPoint(
    env: &mut Environment,
    dst: CGContextRef,
    origin: CGPoint,
    layer: CGLayerRef,
) {
    let size = CGLayerGetSize(env, layer);
    CGContextDrawLayerInRect(env, dst, CGRect { origin, size }, layer);
}
pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CGLayerCreateWithContext(_, _, _)),
    export_c_func!(CGLayerGetContext(_)),
    export_c_func!(CGLayerGetSize(_)),
    export_c_func!(CGLayerRetain(_)),
    export_c_func!(CGLayerRelease(_)),
    export_c_func!(CGContextDrawLayerAtPoint(_, _, _)),
    export_c_func!(CGContextDrawLayerInRect(_, _, _)),
];
