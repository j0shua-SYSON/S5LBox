/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Navigation controller ownership, stack changes, and synchronous transitions.
//! Slide animations are not yet rendered.

use super::UIViewControllerHostObject;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_array, ns_string::get_static_str, NSUInteger};
use crate::objc::{
    autorelease, id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes,
    release, retain, ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Default)]
struct Navigation {
    superclass: UIViewControllerHostObject,
    delegate: id, // weak
    stack: Vec<id>,
    bar: id,
    toolbar: id,
    hide_bar: bool,
    show_toolbar: bool,
    // Kept separately while delegate and appearance callbacks can change the stack.
    visible: id,
    transitioning: bool,
}
impl_HostObject_with_superclass!(Navigation);

fn array(env: &mut Environment, values: Vec<id>) -> id {
    for &value in &values {
        retain(env, value);
    }
    let result = ns_array::from_vec(env, values);
    autorelease(env, result)
}

pub(super) fn layout(env: &mut Environment, nav: id) {
    let n = env.objc.borrow::<Navigation>(nav);
    let container = n.superclass.view;
    if container == nil {
        return;
    }
    let (bar, toolbar, child) = (n.bar, n.toolbar, n.visible);
    let top = if n.hide_bar { 0.0 } else { 44.0 };
    let bottom = if n.show_toolbar { 44.0 } else { 0.0 };
    let bounds: CGRect = msg![env; container bounds];
    let width = bounds.size.width;
    let height = bounds.size.height;
    let frame = |y, h| CGRect {
        origin: CGPoint {
            x: bounds.origin.x,
            y: bounds.origin.y + y,
        },
        size: CGSize { width, height: h },
    };
    if child != nil {
        let view = env.objc.borrow::<UIViewControllerHostObject>(child).view;
        if view != nil {
            () = msg![env; view setFrame:(frame(top, (height - top - bottom).max(0.0)))];
        }
    }
    () = msg![env; bar setFrame:(frame(0.0, 44.0))];
    () = msg![env; bar setHidden:(top == 0.0)];
    () = msg![env; toolbar setFrame:(frame(height - 44.0, 44.0))];
    () = msg![env; toolbar setHidden:(bottom == 0.0)];
    if bar != nil {
        () = msg![env; container addSubview:bar];
    }
    if toolbar != nil {
        () = msg![env; container addSubview:toolbar];
    }
}

fn refresh_bar(env: &mut Environment, nav: id) {
    let n = env.objc.borrow::<Navigation>(nav);
    let bar = n.bar;
    if bar == nil {
        return;
    }
    let stack = n.stack.clone();
    let items = stack
        .into_iter()
        .map(|vc| msg![env; vc navigationItem])
        .collect();
    let items = array(env, items);
    () = msg![env; bar setItems:items];
}

fn display(env: &mut Environment, nav: id, animated: bool) {
    let n = env.objc.borrow_mut::<Navigation>(nav);
    if n.transitioning || n.superclass.view == nil {
        return;
    }
    n.transitioning = true;
    retain(env, nav);
    loop {
        let n = env.objc.borrow::<Navigation>(nav);
        let (container, old, delegate) = (n.superclass.view, n.visible, n.delegate);
        let next = n.stack.last().copied().unwrap_or(nil);
        if old == next {
            break;
        }
        retain(env, next);
        let old_view: id = msg![env; old view];
        let new_view: id = msg![env; next view];
        () = msg![env; old viewWillDisappear:animated];
        if next != nil {
            let will = env.objc.register_host_selector(
                "navigationController:willShowViewController:animated:".into(),
                &mut env.mem,
            );
            if msg![env; delegate respondsToSelector:will] {
                () = msg![env; delegate navigationController:nav willShowViewController:next animated:animated];
            }
        }
        () = msg![env; old_view removeFromSuperview];
        env.objc.borrow_mut::<Navigation>(nav).visible = next;
        if new_view != nil {
            () = msg![env; container addSubview:new_view];
        }
        let toolbar = env.objc.borrow::<Navigation>(nav).toolbar;
        if toolbar != nil {
            let items: id = msg![env; next toolbarItems];
            () = msg![env; toolbar setItems:items];
        }
        layout(env, nav);
        () = msg![env; next viewWillAppear:animated];
        () = msg![env; old viewDidDisappear:animated];
        () = msg![env; next viewDidAppear:animated];
        if next != nil {
            let delegate = env.objc.borrow::<Navigation>(nav).delegate;
            let did = env.objc.register_host_selector(
                "navigationController:didShowViewController:animated:".into(),
                &mut env.mem,
            );
            if msg![env; delegate respondsToSelector:did] {
                () = msg![env; delegate navigationController:nav didShowViewController:next animated:animated];
            }
        }
        release(env, old);
    }
    env.objc.borrow_mut::<Navigation>(nav).transitioning = false;
    release(env, nav);
}

fn set_stack(env: &mut Environment, nav: id, stack: Vec<id>, animated: bool) {
    for &vc in &stack {
        retain(env, vc);
    }
    let old = std::mem::replace(
        &mut env.objc.borrow_mut::<Navigation>(nav).stack,
        stack.clone(),
    );
    for vc in old {
        let owner = &mut env
            .objc
            .borrow_mut::<UIViewControllerHostObject>(vc)
            .navigation_controller;
        if *owner == nav {
            *owner = nil;
        }
        release(env, vc);
    }
    for vc in stack {
        env.objc
            .borrow_mut::<UIViewControllerHostObject>(vc)
            .navigation_controller = nav;
    }
    refresh_bar(env, nav);
    display(env, nav, animated);
    let tabs = env.objc.borrow::<Navigation>(nav).superclass.tab_bar_controller;
    if tabs != nil {
        super::ui_tab_bar_controller::layout(env, tabs);
    }
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation UINavigationController: UIViewController
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Navigation>::default(), &mut env.mem)
}
- (id)initWithRootViewController:(id)root {
    let this: id = msg_super![env; this initWithNibName:nil bundle:nil];
    if root != nil { set_stack(env, this, vec![root], false); }
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let bar: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UINavigationBar"))];
    let toolbar: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIToolbar"))];
    let hide: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UINavigationBarHidden"))];
    let show: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UIShowsToolbar"))];
    let mut stack: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIViewControllers"))];
    if stack == nil {
        stack = msg![env; coder decodeObjectForKey:(get_static_str(env, "UIChildViewControllers"))];
    }
    retain(env, bar);
    retain(env, toolbar);
    let n = env.objc.borrow_mut::<Navigation>(this);
    n.bar = bar;
    n.toolbar = toolbar;
    n.hide_bar = hide;
    n.show_toolbar = show;
    () = msg![env; bar setDelegate:this];
    () = msg![env; this setViewControllers:stack];
    this
}
- (())loadView {
    let screen: id = msg_class![env; UIScreen mainScreen];
    let frame: CGRect = msg![env; screen applicationFrame];
    let view: id = msg_class![env; UIView alloc];
    let view: id = msg![env; view initWithFrame:frame];
    () = msg![env; this setView:view];
    release(env, view);
    let _: id = msg![env; this navigationBar];
    if env.objc.borrow::<Navigation>(this).show_toolbar { let _: id = msg![env; this toolbar]; }
    layout(env, this);
    display(env, this, false);
}
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<Navigation>(this).delegate = delegate; }
- (id)delegate { env.objc.borrow::<Navigation>(this).delegate }
- (id)topViewController { env.objc.borrow::<Navigation>(this).stack.last().copied().unwrap_or(nil) }
- (id)visibleViewController {
    let modal: id = msg![env; this modalViewController];
    if modal == nil { msg![env; this topViewController] } else { modal }
}
- (id)viewControllers {
    let stack = env.objc.borrow::<Navigation>(this).stack.clone();
    array(env, stack)
}
- (())setViewControllers:(id)controllers { () = msg![env; this setViewControllers:controllers animated:false]; }
- (())setViewControllers:(id)controllers animated:(bool)animated {
    let count: NSUInteger = msg![env; controllers count];
    let stack = (0..count).map(|index| msg![env; controllers objectAtIndex:index]).collect();
    set_stack(env, this, stack, animated);
}
- (())pushViewController:(id)vc animated:(bool)animated {
    let mut stack = env.objc.borrow::<Navigation>(this).stack.clone();
    if vc == nil || stack.contains(&vc) { return; }
    stack.push(vc);
    set_stack(env, this, stack, animated);
}
- (id)popViewControllerAnimated:(bool)animated {
    let mut stack = env.objc.borrow::<Navigation>(this).stack.clone();
    if stack.len() < 2 { return nil; }
    let old = stack.pop().unwrap();
    retain(env, old);
    set_stack(env, this, stack, animated);
    autorelease(env, old)
}
- (id)popToViewController:(id)vc animated:(bool)animated {
    let mut stack = env.objc.borrow::<Navigation>(this).stack.clone();
    let Some(index) = stack.iter().position(|&v| v == vc) else { return nil; };
    let popped = array(env, stack.drain(index+1..).rev().collect());
    set_stack(env, this, stack, animated);
    popped
}
- (id)popToRootViewControllerAnimated:(bool)animated {
    let root = env.objc.borrow::<Navigation>(this).stack.first().copied().unwrap_or(nil);
    msg![env; this popToViewController:root animated:animated]
}
- (id)navigationBar {
    let bar = env.objc.borrow::<Navigation>(this).bar;
    if bar != nil { return bar; }
    let bar: id = msg_class![env; UINavigationBar new];
    env.objc.borrow_mut::<Navigation>(this).bar = bar;
    () = msg![env; bar setDelegate:this];
    refresh_bar(env, this);
    bar
}
- (bool)navigationBar:(id)_bar shouldPopItem:(id)_item {
    // set_stack has already updated the bar, so suppress the second pop.
    let _: id = msg![env; this popViewControllerAnimated:true];
    false
}
- (bool)isNavigationBarHidden { env.objc.borrow::<Navigation>(this).hide_bar }
- (())setNavigationBarHidden:(bool)value { () = msg![env; this setNavigationBarHidden:value animated:false]; }
- (())setNavigationBarHidden:(bool)value animated:(bool)_animated {
    env.objc.borrow_mut::<Navigation>(this).hide_bar = value;
    layout(env, this);
}
- (id)toolbar {
    let toolbar = env.objc.borrow::<Navigation>(this).toolbar;
    if toolbar != nil { return toolbar; }
    let toolbar: id = msg_class![env; UIToolbar new];
    env.objc.borrow_mut::<Navigation>(this).toolbar = toolbar;
    let top: id = msg![env; this topViewController];
    let items: id = msg![env; top toolbarItems];
    () = msg![env; toolbar setItems:items];
    layout(env, this);
    toolbar
}
- (bool)isToolbarHidden { !env.objc.borrow::<Navigation>(this).show_toolbar }
- (())setToolbarHidden:(bool)value { () = msg![env; this setToolbarHidden:value animated:false]; }
- (())setToolbarHidden:(bool)value animated:(bool)_animated {
    env.objc.borrow_mut::<Navigation>(this).show_toolbar = !value;
    if !value { let _: id = msg![env; this toolbar]; }
    layout(env, this);
}
- (())dealloc {
    let n = env.objc.borrow_mut::<Navigation>(this);
    let (bar, toolbar, visible) = (n.bar, n.toolbar, n.visible);
    let stack = std::mem::take(&mut n.stack);
    () = msg![env; bar setDelegate:nil];
    for vc in stack {
        let owner = &mut env.objc.borrow_mut::<UIViewControllerHostObject>(vc).navigation_controller;
        if *owner == this { *owner = nil; }
        release(env, vc);
    }
    release(env, visible);
    release(env, bar);
    release(env, toolbar);
    () = msg_super![env; this dealloc];
}
@end
};
