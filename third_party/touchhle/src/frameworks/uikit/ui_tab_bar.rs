/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Tab items and touch-driven selection. System items use their names.
//! Customization and the system's artwork are not implemented.

use super::ui_toolbar::{changed, observe_items, BarItem};
use super::ui_view::UIViewHostObject;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string::get_static_str, NSInteger, NSUInteger};
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct TabItem {
    superclass: BarItem,
    badge: id,
}
impl_HostObject_with_superclass!(TabItem);

#[derive(Default)]
struct TabBar {
    superclass: UIViewHostObject,
    items: id,
    list: Vec<id>,     // owned by items
    controls: Vec<id>, // owned by subviews
    delegate: id,      // weak
    selected: id,      // owned by items
    tint: id,
    laying_out: bool,
    needs_layout: bool,
}
impl_HostObject_with_superclass!(TabBar);

fn rect(x: f32, y: f32, width: f32, height: f32) -> CGRect {
    CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    }
}

fn label(env: &mut Environment, control: id, text: id, frame: CGRect, color: id, bg: id) {
    let view: id = msg_class![env; UILabel alloc];
    let view: id = msg![env; view initWithFrame:frame];
    let font: id = msg_class![env; UIFont boldSystemFontOfSize:11.0f32];
    () = msg![env; view setFont:font];
    () = msg![env; view setMinimumFontSize:8.0f32];
    () = msg![env; view setAdjustsFontSizeToFitWidth:true];
    () = msg![env; view setTextAlignment:1i32];
    () = msg![env; view setBackgroundColor:bg];
    () = msg![env; view setTextColor:color];
    () = msg![env; view setText:text];
    () = msg![env; control addSubview:view];
    release(env, view);
}

fn populate(env: &mut Environment, control: id, item: id, selected: bool, size: CGSize) {
    let CGSize { width, height } = size;
    let enabled: bool = msg![env; item isEnabled];
    () = msg![env; control setEnabled:enabled];
    () = msg![env; control setAlpha:(if enabled { 1.0f32 } else { 0.45f32 })];
    let clear: id = msg_class![env; UIColor clearColor];
    let white: id = msg_class![env; UIColor whiteColor];
    let fg: id = if selected {
        let bg: id = msg_class![env; UIColor colorWithWhite:1.0f32 alpha:0.19f32];
        () = msg![env; control setBackgroundColor:bg];
        white
    } else {
        msg_class![env; UIColor colorWithWhite:0.7f32 alpha:1.0f32]
    };
    let image: id = msg![env; item image];
    let title: id = msg![env; item title];
    let title_h = if title == nil {
        0.0
    } else if image == nil {
        height
    } else {
        height.min(16.0)
    };
    if image != nil {
        let sz: CGSize = msg![env; image size];
        let scale = ((width - 4.0).max(0.0) / sz.width.max(1.0))
            .min((height - title_h - 2.0).max(0.0) / sz.height.max(1.0))
            .min(1.0);
        let w = (sz.width * scale).round();
        let h = (sz.height * scale).round();
        let icon: id = msg_class![env; UIImageView alloc];
        let icon: id = msg![env; icon initWithImage:image];
        let frame = rect(
            ((width - w) * 0.5).round(),
            ((height - title_h - h) * 0.5).round(),
            w,
            h,
        );
        () = msg![env; icon setFrame:frame];
        () = msg![env; control addSubview:icon];
        release(env, icon);
    }
    if title != nil {
        label(
            env,
            control,
            title,
            rect(0.0, height - title_h, width, title_h),
            fg,
            clear,
        );
    }
    let badge: id = msg![env; item badgeValue];
    if badge != nil {
        let red: id =
            msg_class![env; UIColor colorWithRed:0.82f32 green:0.08f32 blue:0.1f32 alpha:1.0f32];
        let font: id = msg_class![env; UIFont boldSystemFontOfSize:11.0f32];
        let size: CGSize = msg![env; badge sizeWithFont:font];
        let w = (size.width + 8.0).clamp(17.0, width.max(17.0));
        label(
            env,
            control,
            badge,
            rect(width - w - 2.0, 1.0, w, height.min(17.0)),
            white,
            red,
        );
    }
}

fn layout(env: &mut Environment, bar: id) {
    let state = env.objc.borrow_mut::<TabBar>(bar);
    if state.laying_out {
        state.needs_layout = true;
        return;
    }
    state.laying_out = true;
    retain(env, bar);
    loop {
        let state = env.objc.borrow_mut::<TabBar>(bar);
        state.needs_layout = false;
        let old = std::mem::take(&mut state.controls);
        let (list, items, selected, tint) =
            (state.list.clone(), state.items, state.selected, state.tint);
        retain(env, items);
        retain(env, tint);
        for view in old {
            () = msg![env; view removeFromSuperview];
        }
        let color: id = if tint != nil {
            tint
        } else {
            msg_class![env; UIColor colorWithWhite:0.09f32 alpha:1.0f32]
        };
        () = msg![env; bar setBackgroundColor:color];
        release(env, tint);
        let bounds: CGRect = msg![env; bar bounds];
        let width = bounds.size.width / (list.len().max(1) as f32);
        let action = env
            .objc
            .register_host_selector("_touchHLESelectTab:".into(), &mut env.mem);
        let mut controls = Vec::with_capacity(list.len());
        for (i, &item) in list.iter().enumerate() {
            let left = (i as f32 * width).round();
            let right = ((i + 1) as f32 * width).round();
            let frame = rect(
                bounds.origin.x + left,
                bounds.origin.y,
                right - left,
                bounds.size.height,
            );
            let control: id = msg_class![env; UIControl alloc];
            let control: id = msg![env; control initWithFrame:frame];
            () = msg![env; control addTarget:bar action:action forControlEvents:64u32];
            populate(env, control, item, item == selected, frame.size);
            () = msg![env; bar addSubview:control];
            controls.push(control);
            release(env, control);
        }
        env.objc.borrow_mut::<TabBar>(bar).controls = controls;
        release(env, items);
        if !env.objc.borrow::<TabBar>(bar).needs_layout {
            break;
        }
    }
    env.objc.borrow_mut::<TabBar>(bar).laying_out = false;
    release(env, bar);
}

fn system_title(index: NSInteger) -> &'static str {
    match index {
        0 => "More",
        1 => "Favorites",
        2 => "Featured",
        3 => "Top Rated",
        4 => "Recents",
        5 => "Contacts",
        6 => "History",
        7 => "Bookmarks",
        8 => "Search",
        9 => "Downloads",
        10 => "Most Recent",
        11 => "Most Viewed",
        _ => "",
    }
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation UITabBarItem: UIBarItem
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<TabItem>::default(), &mut env.mem)
}
- (id)initWithTitle:(id)title image:(id)image tag:(NSInteger)tag {
    let this: id = msg_super![env; this init];
    () = msg![env; this setTitle:title];
    () = msg![env; this setImage:image];
    () = msg![env; this setTag:tag];
    this
}
- (id)initWithTabBarSystemItem:(NSInteger)kind tag:(NSInteger)tag {
    let title = get_static_str(env, system_title(kind));
    msg![env; this initWithTitle:title image:nil tag:tag]
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let key = get_static_str(env, "UISystemItem");
    if msg![env; coder containsValueForKey:key] {
        let kind: NSInteger = msg![env; coder decodeIntegerForKey:key];
        let title = get_static_str(env, system_title(kind));
        () = msg![env; this setTitle:title];
    }
    let badge: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIBadgeValue"))];
    () = msg![env; this setBadgeValue:badge];
    this
}
- (id)badgeValue { env.objc.borrow::<TabItem>(this).badge }
- (())setBadgeValue:(id)value {
    let value = msg![env; value copy];
    let old = std::mem::replace(&mut env.objc.borrow_mut::<TabItem>(this).badge, value);
    release(env, old);
    changed(env, this);
}
- (())dealloc {
    let badge = env.objc.borrow::<TabItem>(this).badge;
    release(env, badge);
    msg_super![env; this dealloc]
}
@end

@implementation UITabBar: UIView
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<TabBar>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    layout(env, this);
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let delegate: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIDelegate"))];
    let items: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIItems"))];
    let selected: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UISelectedItem"))];
    let tint: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITintColor"))];
    () = msg![env; this setDelegate:delegate];
    () = msg![env; this setTintColor:tint];
    () = msg![env; this setItems:items];
    () = msg![env; this setSelectedItem:selected];
    this
}
- (id)delegate { env.objc.borrow::<TabBar>(this).delegate }
- (())setDelegate:(id)value { env.objc.borrow_mut::<TabBar>(this).delegate = value; }
- (id)tintColor { env.objc.borrow::<TabBar>(this).tint }
- (())setTintColor:(id)value {
    retain(env, value);
    let old = std::mem::replace(&mut env.objc.borrow_mut::<TabBar>(this).tint, value);
    release(env, old);
    layout(env, this);
}
- (())setFrame:(CGRect)frame {
    () = msg_super![env; this setFrame:frame];
    layout(env, this);
}
- (CGSize)sizeThatFits:(CGSize)size { CGSize { width: size.width, height: 49.0 } }
- (())layoutSubviews { layout(env, this); }
- (id)items { env.objc.borrow::<TabBar>(this).items }
- (())setItems:(id)items { () = msg![env; this setItems:items animated:false]; }
- (())setItems:(id)items animated:(bool)_animated {
    let items: id = msg![env; items copy];
    let count: NSUInteger = msg![env; items count];
    let list: Vec<id> = (0..count).map(|i| msg![env; items objectAtIndex:i]).collect();
    let state = env.objc.borrow_mut::<TabBar>(this);
    let old = std::mem::replace(&mut state.items, items);
    if !list.contains(&state.selected) { state.selected = nil; }
    let previous = std::mem::replace(&mut state.list, list.clone());
    observe_items(env, this, previous, &list);
    layout(env, this);
    release(env, old);
}
- (id)selectedItem { env.objc.borrow::<TabBar>(this).selected }
- (())setSelectedItem:(id)item {
    let state = env.objc.borrow_mut::<TabBar>(this);
    if state.selected == item || (item != nil && !state.list.contains(&item)) { return; }
    state.selected = item;
    layout(env, this);
}
- (())_touchHLESelectTab:(id)sender {
    let state = env.objc.borrow::<TabBar>(this);
    let Some(index) = state.controls.iter().position(|&control| control == sender) else { return; };
    let Some(&item) = state.list.get(index) else { return; };
    let enabled: bool = msg![env; item isEnabled];
    if !enabled { return; }
    retain(env, this);
    retain(env, item);
    // Keep the sender alive through the relayout and any delegate mutations.
    retain(env, sender);
    () = msg![env; this setSelectedItem:item];
    let delegate = env.objc.borrow::<TabBar>(this).delegate;
    let did = env.objc.register_host_selector("tabBar:didSelectItem:".into(), &mut env.mem);
    if msg![env; delegate respondsToSelector:did] {
        () = msg![env; delegate tabBar:this didSelectItem:item];
    }
    release(env, sender);
    release(env, item);
    release(env, this);
}
- (())dealloc {
    let state = env.objc.borrow_mut::<TabBar>(this);
    let (items, tint) = (state.items, state.tint);
    let list = std::mem::take(&mut state.list);
    observe_items(env, this, list, &[]);
    release(env, items);
    release(env, tint);
    msg_super![env; this dealloc]
}
@end
};
