/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Tab containment for legacy UIKit. Each controller gets a visible tab.
//! The editable More controller and animated rearrangement are not emulated.
use super::{ui_navigation_controller, UIViewControllerHostObject};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_array, ns_string::get_static_str, NSInteger, NSUInteger};
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, Class, ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct Tabs {
    superclass: UIViewControllerHostObject,
    bar: id,
    delegate: id,    // weak
    controllers: id, // copied NSArray
    list: Vec<id>,   // owned by controllers
    selected: id,    // owned by controllers
    visible: id,     // retained separately through callbacks
    transitioning: bool,
    laying_out: bool,
}
impl_HostObject_with_superclass!(Tabs);

fn sync_selection(env: &mut Environment, tabs: id) {
    let state = env.objc.borrow::<Tabs>(tabs);
    let (bar, selected) = (state.bar, state.selected);
    if bar == nil {
        return;
    }
    let item: id = msg![env; selected tabBarItem];
    () = msg![env; bar setSelectedItem:item];
}

pub(super) fn update_items(env: &mut Environment, tabs: id) {
    let state = env.objc.borrow::<Tabs>(tabs);
    let (bar, controllers) = (state.bar, state.controllers);
    if bar == nil {
        return;
    }
    let list = state.list.clone();
    retain(env, controllers);
    let items = list
        .into_iter()
        .map(|controller| {
            let item: id = msg![env; controller tabBarItem];
            retain(env, item);
            item
        })
        .collect();
    let items = ns_array::from_vec(env, items);
    if env.objc.borrow::<Tabs>(tabs).controllers == controllers {
        () = msg![env; bar setItems:items];
        sync_selection(env, tabs);
    }
    release(env, items);
    release(env, controllers);
}

pub(super) fn layout(env: &mut Environment, tabs: id) {
    let state = env.objc.borrow_mut::<Tabs>(tabs);
    let (container, child, bar) = (state.superclass.view, state.visible, state.bar);
    if container == nil || bar == nil || state.laying_out {
        return;
    }
    state.laying_out = true;
    let nav: Class = msg_class![env; UINavigationController class];
    let navigation: bool = msg![env; child isKindOfClass:nav];
    let hide = if navigation {
        let top: id = msg![env; child topViewController];
        let hidden: bool = msg![env; top hidesBottomBarWhenPushed];
        hidden
    } else {
        false
    };
    let bounds: CGRect = msg![env; container bounds];
    let height = bounds.size.height.min(49.0).max(0.0);
    let bar_frame = CGRect {
        origin: CGPoint {
            x: bounds.origin.x,
            y: bounds.origin.y + bounds.size.height - height,
        },
        size: CGSize {
            width: bounds.size.width,
            height,
        },
    };
    if child != nil {
        let mut frame = bounds;
        if !hide {
            frame.size.height -= height;
        }
        let view = env.objc.borrow::<UIViewControllerHostObject>(child).view;
        () = msg![env; view setFrame:frame];
        if navigation {
            ui_navigation_controller::layout(env, child);
        }
    }
    () = msg![env; bar setFrame:bar_frame];
    () = msg![env; bar setHidden:hide];
    () = msg![env; container addSubview:bar];
    env.objc.borrow_mut::<Tabs>(tabs).laying_out = false;
}

/// Appearance callbacks may replace the tabs or select another controller.
/// Complete the in-flight transition before consuming the latest selection.
fn display(env: &mut Environment, tabs: id, animated: bool) {
    let state = env.objc.borrow_mut::<Tabs>(tabs);
    if state.transitioning || state.superclass.view == nil {
        return;
    }
    state.transitioning = true;
    retain(env, tabs);
    let _: id = msg![env; tabs tabBar];
    loop {
        let state = env.objc.borrow::<Tabs>(tabs);
        let (container, old, next) = (state.superclass.view, state.visible, state.selected);
        if old == next {
            layout(env, tabs);
            break;
        }
        retain(env, next);
        let old_view: id = msg![env; old view];
        let new_view: id = msg![env; next view];
        () = msg![env; old viewWillDisappear:animated];
        () = msg![env; old_view removeFromSuperview];
        env.objc.borrow_mut::<Tabs>(tabs).visible = next;
        if new_view != nil {
            () = msg![env; container addSubview:new_view];
        }
        layout(env, tabs);
        () = msg![env; next viewWillAppear:animated];
        () = msg![env; old viewDidDisappear:animated];
        () = msg![env; next viewDidAppear:animated];
        release(env, old);
    }
    env.objc.borrow_mut::<Tabs>(tabs).transitioning = false;
    release(env, tabs);
}

fn detach(env: &mut Environment, tabs: id, list: Vec<id>) {
    for child in list {
        let parent = &mut env
            .objc
            .borrow_mut::<UIViewControllerHostObject>(child)
            .tab_bar_controller;
        if *parent == tabs {
            *parent = nil;
        }
    }
}

fn select(env: &mut Environment, tabs: id, child: id, tapped: bool) {
    let state = env.objc.borrow::<Tabs>(tabs);
    if child == nil || !state.list.contains(&child) {
        return;
    }
    let delegate = state.delegate;
    retain(env, tabs);
    retain(env, child);
    let mut allowed = true;
    if tapped {
        let should = env.objc.register_host_selector(
            "tabBarController:shouldSelectViewController:".into(),
            &mut env.mem,
        );
        if msg![env; delegate respondsToSelector:should] {
            allowed = msg![env; delegate tabBarController:tabs shouldSelectViewController:child];
        }
    }
    let state = env.objc.borrow_mut::<Tabs>(tabs);
    if allowed && state.list.contains(&child) {
        let repeated = state.selected == child;
        state.selected = child;
        sync_selection(env, tabs);
        if !repeated {
            display(env, tabs, false);
        } else if tapped {
            let nav: Class = msg_class![env; UINavigationController class];
            if msg![env; child isKindOfClass:nav] {
                let _: id = msg![env; child popToRootViewControllerAnimated:true];
            }
        }
        if tapped && env.objc.borrow::<Tabs>(tabs).selected == child {
            let delegate = env.objc.borrow::<Tabs>(tabs).delegate;
            let did = env.objc.register_host_selector(
                "tabBarController:didSelectViewController:".into(),
                &mut env.mem,
            );
            if msg![env; delegate respondsToSelector:did] {
                () = msg![env; delegate tabBarController:tabs didSelectViewController:child];
            }
        }
    } else {
        sync_selection(env, tabs);
    }
    release(env, child);
    release(env, tabs);
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation UITabBarController: UIViewController
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Tabs>::default(), &mut env.mem)
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let bar: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITabBar"))];
    retain(env, bar);
    env.objc.borrow_mut::<Tabs>(this).bar = bar;
    () = msg![env; bar setDelegate:this];
    let mut list: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIViewControllers"))];
    if list == nil {
        list = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIChildViewControllers"))];
    }
    () = msg![env; this setViewControllers:list];
    let index: NSInteger = msg![env; coder decodeIntegerForKey:(get_static_str(env, "UISelectedIndex"))];
    if let Ok(index) = NSUInteger::try_from(index) {
        () = msg![env; this setSelectedIndex:index];
    }
    this
}
- (())loadView {
    let screen: id = msg_class![env; UIScreen mainScreen];
    let frame: CGRect = msg![env; screen applicationFrame];
    let view: id = msg_class![env; UIView alloc];
    let view: id = msg![env; view initWithFrame:frame];
    () = msg![env; this setView:view];
    release(env, view);
    display(env, this, false);
}
- (id)delegate { env.objc.borrow::<Tabs>(this).delegate }
- (())setDelegate:(id)value { env.objc.borrow_mut::<Tabs>(this).delegate = value; }
- (id)tabBar {
    let state = env.objc.borrow::<Tabs>(this);
    if state.bar != nil { return state.bar; }
    let bar: id = msg_class![env; UITabBar alloc];
    let bar: id = msg![env; bar initWithFrame:(CGRect::default())];
    env.objc.borrow_mut::<Tabs>(this).bar = bar;
    () = msg![env; bar setDelegate:this];
    update_items(env, this);
    bar
}
- (id)viewControllers { env.objc.borrow::<Tabs>(this).controllers }
- (())setViewControllers:(id)controllers {
    () = msg![env; this setViewControllers:controllers animated:false];
}
- (())setViewControllers:(id)controllers animated:(bool)animated {
    let array: id = msg![env; controllers copy];
    let count: NSUInteger = msg![env; array count];
    let list: Vec<id> = (0..count).map(|i| msg![env; array objectAtIndex:i]).collect();
    if list.contains(&this) { release(env, array); return; }
    let state = env.objc.borrow_mut::<Tabs>(this);
    let old = std::mem::replace(&mut state.controllers, array);
    let previous = std::mem::replace(&mut state.list, list.clone());
    if !list.contains(&state.selected) {
        let index = previous.iter().position(|&c| c == state.selected).unwrap_or(0);
        state.selected = list.get(index).or_else(|| list.first()).copied().unwrap_or(nil);
    }
    detach(env, this, previous);
    for controller in list {
        env.objc.borrow_mut::<UIViewControllerHostObject>(controller).tab_bar_controller = this;
    }
    update_items(env, this);
    display(env, this, animated);
    release(env, old);
}
- (id)selectedViewController { env.objc.borrow::<Tabs>(this).selected }
- (())setSelectedViewController:(id)child { select(env, this, child, false); }
- (NSUInteger)selectedIndex {
    let state = env.objc.borrow::<Tabs>(this);
    state.list.iter().position(|&child| child == state.selected)
        .map(|i| i as NSUInteger).unwrap_or(i32::MAX as NSUInteger)
}
- (())setSelectedIndex:(NSUInteger)index {
    let child = env.objc.borrow::<Tabs>(this).list.get(index as usize).copied().unwrap_or(nil);
    select(env, this, child, false);
}
- (())tabBar:(id)bar didSelectItem:(id)item {
    let state = env.objc.borrow::<Tabs>(this);
    if bar != state.bar { return; }
    let list = state.list.clone();
    let index = list.iter().position(|&child|
        env.objc.borrow::<UIViewControllerHostObject>(child).tab_bar_item == item);
    if let Some(index) = index { select(env, this, list[index], true); }
}
- (())dealloc {
    let state = env.objc.borrow_mut::<Tabs>(this);
    let (controllers, bar, visible) = (state.controllers, state.bar, state.visible);
    let list = std::mem::take(&mut state.list);
    detach(env, this, list);
    () = msg![env; bar setDelegate:nil];
    release(env, visible);
    release(env, controllers);
    release(env, bar);
    msg_super![env; this dealloc]
}
@end
};
