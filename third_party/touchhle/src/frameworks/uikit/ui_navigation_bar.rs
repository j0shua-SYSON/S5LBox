/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Navigation bars share UIToolbar's rendering and target/action handling.
//! Keep the navigation items separate from the visible row of button items.

use super::ui_view::UIViewHostObject;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_array, ns_string::get_static_str, NSInteger, NSUInteger};
use crate::objc::{
    autorelease, id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes,
    release, retain, ClassExports, HostObject, NSZonePtr, SEL,
};
use crate::Environment;

#[derive(Default)]
struct Item {
    title: id,
    title_view: id,
    left: id,
    right: id,
    back: id,
    prompt: id,
    hide_back: bool,
    bar: id, // weak
}
impl HostObject for Item {}

#[derive(Default)]
struct Bar {
    superclass: UIViewHostObject,
    items: Vec<id>,
    delegate: id, // weak
    // The view hierarchy retains these.
    toolbar: id,
    title_view: id,
    laying_out: bool,
}
impl_HostObject_with_superclass!(Bar);

fn replace(env: &mut Environment, item: id, field: fn(&mut Item) -> &mut id, new: id) {
    retain(env, new);
    let state = env.objc.borrow_mut::<Item>(item);
    let old = std::mem::replace(field(state), new);
    let bar = state.bar;
    if bar != nil {
        layout(env, bar);
    }
    release(env, old);
}

fn setup(env: &mut Environment, bar: id) {
    let toolbar: id = msg_class![env; UIToolbar new];
    env.objc.borrow_mut::<Bar>(bar).toolbar = toolbar;
    () = msg![env; bar addSubview:toolbar];
    release(env, toolbar);
}

fn layout(env: &mut Environment, bar: id) {
    let state = env.objc.borrow_mut::<Bar>(bar);
    if state.laying_out || state.toolbar == nil {
        return;
    }
    state.laying_out = true;
    let toolbar = state.toolbar;
    let old_view = std::mem::replace(&mut state.title_view, nil);
    let mut stack = state.items.iter().rev();
    let top = stack.next().copied().unwrap_or(nil);
    let previous = stack.next().copied().unwrap_or(nil);
    () = msg![env; old_view removeFromSuperview];
    let bounds: CGRect = msg![env; bar bounds];
    () = msg![env; toolbar setFrame:bounds];
    let left: id = msg![env; top leftBarButtonItem];
    let right: id = msg![env; top rightBarButtonItem];
    let hide: bool = msg![env; top hidesBackButton];
    let mut buttons = Vec::new();
    if left != nil {
        retain(env, left);
        buttons.push(left);
    } else if previous != nil && !hide {
        let custom: id = msg![env; previous backBarButtonItem];
        let mut title: id = msg![env; custom title];
        if title == nil {
            title = msg![env; previous title];
        }
        if title == nil {
            title = get_static_str(env, "Back");
        }
        let action = env
            .objc
            .register_host_selector("_touchHLEBack:".into(), &mut env.mem);
        let button: id = msg_class![env; UIBarButtonItem alloc];
        let button: id = msg![env; button initWithTitle:title style:1i32 target:bar action:action];
        buttons.push(button);
    }
    let has_left = !buttons.is_empty();
    let flex: id = msg_class![env; UIBarButtonItem alloc];
    let flex: id = msg![env; flex initWithBarButtonSystemItem:5i32 target:nil action:(SEL::null())];
    buttons.push(flex);
    if right != nil {
        retain(env, right);
        buttons.push(right);
    }
    let array = ns_array::from_vec(env, buttons);
    () = msg![env; toolbar setItems:array];
    release(env, array);

    if top != nil {
        let custom: id = msg![env; top titleView];
        let title: id = msg![env; top title];
        if custom != nil || title != nil {
            let view = if custom != nil {
                retain(env, custom);
                custom
            } else {
                let label: id = msg_class![env; UILabel new];
                let font: id = msg_class![env; UIFont boldSystemFontOfSize:19.0f32];
                let clear: id = msg_class![env; UIColor clearColor];
                let white: id = msg_class![env; UIColor whiteColor];
                () = msg![env; label setBackgroundColor:clear];
                () = msg![env; label setTextColor:white];
                () = msg![env; label setTextAlignment:1i32];
                () = msg![env; label setFont:font];
                () = msg![env; label setMinimumFontSize:10.0f32];
                () = msg![env; label setAdjustsFontSizeToFitWidth:true];
                () = msg![env; label setText:title];
                () = msg![env; label setUserInteractionEnabled:false];
                label
            };
            let (start, end) = super::ui_toolbar::title_space(env, toolbar, has_left, right != nil);
            let width = (end - start).max(0.0);
            let size = if custom != nil {
                let frame: CGRect = msg![env; custom frame];
                frame.size
            } else {
                let font: id = msg![env; view font];
                let mut size: CGSize = msg![env; title sizeWithFont:font];
                size.width += 4.0;
                size.height = bounds.size.height;
                size
            };
            let w = width.min(size.width);
            let h = bounds.size.height.min(size.height);
            let x = ((bounds.size.width - w) / 2.0).min(end - w).max(start);
            let origin = CGPoint {
                x: bounds.origin.x + x,
                y: bounds.origin.y + (bounds.size.height - h) / 2.0,
            };
            let frame = CGRect {
                origin,
                size: CGSize {
                    width: w,
                    height: h,
                },
            };
            () = msg![env; view setFrame:frame];
            () = msg![env; bar addSubview:view];
            env.objc.borrow_mut::<Bar>(bar).title_view = view;
            release(env, view);
        }
    }
    env.objc.borrow_mut::<Bar>(bar).laying_out = false;
}

fn set_items(env: &mut Environment, bar: id, items: Vec<id>) {
    for &item in &items {
        retain(env, item);
    }
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Bar>(bar).items, items.clone());
    for item in old {
        let owner = &mut env.objc.borrow_mut::<Item>(item).bar;
        if *owner == bar {
            *owner = nil;
        }
        release(env, item);
    }
    for item in items {
        env.objc.borrow_mut::<Item>(item).bar = bar;
    }
    layout(env, bar);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation UINavigationItem: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Item>::default(), &mut env.mem)
}
- (id)initWithTitle:(id)title { () = msg![env; this setTitle:title]; this }
- (id)initWithCoder:(id)coder {
    let title: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITitle"))];
    let left: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UILeftBarButtonItem"))];
    let right: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIRightBarButtonItem"))];
    let back: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIBackBarButtonItem"))];
    let view: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITitleView"))];
    let hide: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UIHidesBackButton"))];
    () = msg![env; this setTitle:title];
    () = msg![env; this setTitleView:view];
    () = msg![env; this setLeftBarButtonItem:left];
    () = msg![env; this setRightBarButtonItem:right];
    () = msg![env; this setBackBarButtonItem:back];
    () = msg![env; this setHidesBackButton:hide];
    this
}
- (id)title { env.objc.borrow::<Item>(this).title }
- (())setTitle:(id)value { replace(env, this, |i| &mut i.title, value); }
- (id)prompt { env.objc.borrow::<Item>(this).prompt }
- (())setPrompt:(id)value { replace(env, this, |i| &mut i.prompt, value); }
- (id)titleView { env.objc.borrow::<Item>(this).title_view }
- (())setTitleView:(id)value { replace(env, this, |i| &mut i.title_view, value); }
- (id)leftBarButtonItem { env.objc.borrow::<Item>(this).left }
- (())setLeftBarButtonItem:(id)value { replace(env, this, |i| &mut i.left, value); }
- (())setLeftBarButtonItem:(id)value animated:(bool)_animated { () = msg![env; this setLeftBarButtonItem:value]; }
- (id)rightBarButtonItem { env.objc.borrow::<Item>(this).right }
- (())setRightBarButtonItem:(id)value { replace(env, this, |i| &mut i.right, value); }
- (())setRightBarButtonItem:(id)value animated:(bool)_animated { () = msg![env; this setRightBarButtonItem:value]; }
- (id)backBarButtonItem { env.objc.borrow::<Item>(this).back }
- (())setBackBarButtonItem:(id)value { replace(env, this, |i| &mut i.back, value); }
- (bool)hidesBackButton { env.objc.borrow::<Item>(this).hide_back }
- (())setHidesBackButton:(bool)value {
    let item = env.objc.borrow_mut::<Item>(this);
    item.hide_back = value;
    let bar = item.bar;
    if bar != nil { layout(env, bar); }
}
- (())setHidesBackButton:(bool)value animated:(bool)_animated { () = msg![env; this setHidesBackButton:value]; }
- (())dealloc {
    let i = env.objc.borrow::<Item>(this);
    for value in [i.title, i.title_view, i.left, i.right, i.back, i.prompt] { release(env, value); }
    env.objc.dealloc_object(this, &mut env.mem);
}
@end

@implementation UINavigationBar: UIView
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Bar>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    setup(env, this);
    layout(env, this);
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    setup(env, this);
    let style: NSInteger = msg![env; coder decodeIntegerForKey:(get_static_str(env, "UIBarStyle"))];
    let tint: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITintColor"))];
    let items: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIItems"))];
    let translucent: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UITranslucent"))];
    () = msg![env; this setBarStyle:style];
    () = msg![env; this setTintColor:tint];
    () = msg![env; this setTranslucent:translucent];
    () = msg![env; this setItems:items];
    this
}
- (id)delegate { env.objc.borrow::<Bar>(this).delegate }
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<Bar>(this).delegate = delegate; }
- (NSInteger)barStyle {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    msg![env; toolbar barStyle]
}
- (())setBarStyle:(NSInteger)style {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    () = msg![env; toolbar setBarStyle:style];
}
- (bool)isTranslucent {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    msg![env; toolbar isTranslucent]
}
- (())setTranslucent:(bool)value {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    () = msg![env; toolbar setTranslucent:value];
}
- (id)tintColor {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    msg![env; toolbar tintColor]
}
- (())setTintColor:(id)color {
    let toolbar = env.objc.borrow::<Bar>(this).toolbar;
    () = msg![env; toolbar setTintColor:color];
}
- (id)topItem { env.objc.borrow::<Bar>(this).items.last().copied().unwrap_or(nil) }
- (id)backItem { env.objc.borrow::<Bar>(this).items.iter().rev().nth(1).copied().unwrap_or(nil) }
- (id)items {
    let items = env.objc.borrow::<Bar>(this).items.clone();
    for &item in &items { retain(env, item); }
    let result = ns_array::from_vec(env, items);
    autorelease(env, result)
}
- (())setItems:(id)array { () = msg![env; this setItems:array animated:false]; }
- (())setItems:(id)array animated:(bool)_animated {
    let count: NSUInteger = msg![env; array count];
    let items = (0..count).map(|i| msg![env; array objectAtIndex:i]).collect();
    set_items(env, this, items);
}
- (())pushNavigationItem:(id)item animated:(bool)_animated {
    let delegate = env.objc.borrow::<Bar>(this).delegate;
    let should = env.objc.register_host_selector("navigationBar:shouldPushItem:".into(), &mut env.mem);
    if msg![env; delegate respondsToSelector:should] {
        let allowed: bool = msg![env; delegate navigationBar:this shouldPushItem:item];
        if !allowed { return; }
    }
    let mut items = env.objc.borrow::<Bar>(this).items.clone();
    items.push(item);
    set_items(env, this, items);
    let did = env.objc.register_host_selector("navigationBar:didPushItem:".into(), &mut env.mem);
    if msg![env; delegate respondsToSelector:did] {
        () = msg![env; delegate navigationBar:this didPushItem:item];
    }
}
- (id)popNavigationItemAnimated:(bool)_animated {
    let item: id = msg![env; this topItem];
    if item == nil { return nil; }
    let delegate = env.objc.borrow::<Bar>(this).delegate;
    let should = env.objc.register_host_selector("navigationBar:shouldPopItem:".into(), &mut env.mem);
    if msg![env; delegate respondsToSelector:should] {
        let allowed: bool = msg![env; delegate navigationBar:this shouldPopItem:item];
        if !allowed { return nil; }
    }
    let mut items = env.objc.borrow::<Bar>(this).items.clone();
    if items.last() != Some(&item) { return nil; }
    retain(env, item);
    items.pop();
    set_items(env, this, items);
    let did = env.objc.register_host_selector("navigationBar:didPopItem:".into(), &mut env.mem);
    if msg![env; delegate respondsToSelector:did] {
        () = msg![env; delegate navigationBar:this didPopItem:item];
    }
    autorelease(env, item)
}
- (())_touchHLEBack:(id)_sender {
    let _: id = msg![env; this popNavigationItemAnimated:true];
}
- (())setFrame:(CGRect)frame { () = msg_super![env; this setFrame:frame]; layout(env, this); }
- (())layoutSubviews { layout(env, this); }
- (CGSize)sizeThatFits:(CGSize)size { CGSize { width: size.width, height: 44.0 } }
- (())sizeToFit {
    let mut frame: CGRect = msg![env; this frame];
    if frame.size.width == 0.0 {
        let screen: id = msg_class![env; UIScreen mainScreen];
        let bounds: CGRect = msg![env; screen bounds];
        frame.size.width = bounds.size.width;
    }
    frame.size.height = 44.0;
    () = msg![env; this setFrame:frame];
}
- (())dealloc {
    let state = env.objc.borrow_mut::<Bar>(this);
    state.toolbar = nil;
    set_items(env, this, Vec::new());
    () = msg_super![env; this dealloc];
}
@end
};
