/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIViewController`.
//!
//! Resources:
//! - [View Controller Programming Guide for iOS (Legacy)](https://developer.apple.com/library/archive/documentation/WindowsViews/Conceptual/ViewControllerPGforiOSLegacy/BasicViewControllers/BasicViewControllers.html)

use crate::frameworks::core_graphics::CGRect;
use crate::frameworks::foundation::ns_objc_runtime::NSStringFromClass;
use crate::frameworks::foundation::ns_string::{from_rust_string, get_static_str, to_rust_string};
use crate::frameworks::foundation::NSInteger;
use crate::frameworks::uikit::ui_application::{
    UIInterfaceOrientation, UIInterfaceOrientationPortrait,
};
use crate::frameworks::uikit::ui_view::set_view_controller;
use crate::objc::{
    id, msg, msg_class, nil, objc_classes, release, retain, Class, ClassExports,
    HostObject, NSZonePtr,
};
use crate::Environment;

pub mod ui_navigation_controller;
pub mod ui_tab_bar_controller;
pub mod ui_table_view_controller;

#[derive(Default)]
struct UIViewControllerHostObject {
    /// The root view.
    /// `UIView*`
    view: id,
    loading_view: bool,
    did_load_view: bool,
    /// Nib name to be used at the load
    /// of the root view, may be nil.
    /// `NSString*`
    nib_name: id,
    /// Bundle to be used for load
    /// of the nib by name, may be nil.
    /// `NSBundle*`
    bundle: id,
    title: id,
    navigation_item: id,
    navigation_controller: id, // weak
    tab_bar_controller: id, // weak
    tab_bar_item: id,
    hides_bottom_bar: bool,
    toolbar_items: id,
    edit_button: id,
    editing: bool,
    presented: id,
    presenter: id, // weak
    dismissing: bool,
    modal_transition: UIModalTransitionStyle,
    modal_presentation: NSInteger,
    full_screen: bool,
}
impl HostObject for UIViewControllerHostObject {}

/// A main nib can supply the root view via a connection, without calling
/// loadView. Deliver the callback only once all outlets are in place. During
/// lazy loading, the outer view getter owns this step after loadView returns.
pub(super) fn finish_view_load(env: &mut Environment, controller: id) {
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(controller);
    if state.view == nil || state.loading_view || state.did_load_view {
        return;
    }
    state.did_load_view = true;
    () = msg![env; controller viewDidLoad];
}

type UIModalTransitionStyle = NSInteger;

// Full-screen modals cover all enclosing bars. Appearance callbacks belong
// to the visible child, which can be a navigation stack inside a tab.
fn presentation_owner(env: &Environment, controller: id) -> id {
    let nav = env.objc.borrow::<UIViewControllerHostObject>(controller).navigation_controller;
    let owner = if nav != nil { nav } else { controller };
    let tabs = env.objc.borrow::<UIViewControllerHostObject>(owner).tab_bar_controller;
    if tabs != nil { tabs } else { owner }
}

fn active_child(env: &mut Environment, controller: id) -> id {
    let tabs: Class = msg_class![env; UITabBarController class];
    let controller: id = if msg![env; controller isKindOfClass:tabs] {
        msg![env; controller selectedViewController]
    } else { controller };
    let nav: Class = msg_class![env; UINavigationController class];
    if msg![env; controller isKindOfClass:nav] {
        msg![env; controller topViewController]
    } else {
        controller
    }
}

fn dismiss_modal(env: &mut Environment, owner: id, animated: bool) {
    let child = env.objc.borrow::<UIViewControllerHostObject>(owner).presented;
    if child == nil || env.objc.borrow::<UIViewControllerHostObject>(child).dismissing { return; }
    env.objc.borrow_mut::<UIViewControllerHostObject>(child).dismissing = true;
    retain(env, owner);
    dismiss_modal(env, child, false);
    let incoming = active_child(env, owner);
    let outgoing = active_child(env, child);
    retain(env, incoming);
    retain(env, outgoing);
    let view = env.objc.borrow::<UIViewControllerHostObject>(child).view;
    let source = env.objc.borrow::<UIViewControllerHostObject>(owner).view;
    () = msg![env; outgoing viewWillDisappear:animated];
    () = msg![env; incoming viewWillAppear:animated];
    () = msg![env; view removeFromSuperview];
    () = msg![env; source setHidden:false];
    env.objc.borrow_mut::<UIViewControllerHostObject>(owner).presented = nil;
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(child);
    state.presenter = nil;
    state.dismissing = false;
    () = msg![env; outgoing viewDidDisappear:animated];
    () = msg![env; incoming viewDidAppear:animated];
    release(env, incoming);
    release(env, outgoing);
    release(env, child);
    release(env, owner);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIViewController: UIResponder

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIViewControllerHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

// TODO: this should be a designated initializer
- (id)initWithNibName:(id)nib_name // NSString *
               bundle:(id)bundle { // NSBundle *
    retain(env, nib_name);
    retain(env, bundle);

    log_dbg!("[(UIViewController*){:?} initWithNibName:{:?} bundle:{:?}]", this, nib_name, bundle);

    env.objc.borrow_mut::<UIViewControllerHostObject>(this).nib_name = nib_name;
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).bundle = bundle;

    this
}

- (id)initWithCoder:(id)coder {
    let name: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UINibName"))];
    let item: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UINavigationItem"))];
    let tab: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITabBarItem"))];
    let hide: bool = msg![env; coder decodeBoolForKey:(get_static_str(env, "UIHidesBottomBarWhenPushed"))];
    let title: id = msg![env; coder decodeObjectForKey:(get_static_str(env, "UITitle"))];
    retain(env, name);
    retain(env, item);
    retain(env, tab);
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    state.nib_name = name;
    state.navigation_item = item;
    state.tab_bar_item = tab;
    state.hides_bottom_bar = hide;
    if title != nil { () = msg![env; this setTitle:title]; }
    let key_ns_string = get_static_str(env, "UIView");
    let view: id = msg![env; coder decodeObjectForKey:key_ns_string];

    () = msg![env; this setView:view];

    this
}

- (())dealloc {
    let &UIViewControllerHostObject { view, nib_name, bundle, title, navigation_item, tab_bar_item, toolbar_items, presented, .. } = env.objc.borrow(this);

    if presented != nil {
        let child = env.objc.borrow_mut::<UIViewControllerHostObject>(presented);
        child.presenter = nil;
        let child_view = child.view;
        () = msg![env; child_view removeFromSuperview];
        release(env, presented);
    }

    if view != nil {
        set_view_controller(env, view, nil);
    }
    release(env, view);
    release(env, nib_name);
    release(env, bundle);
    release(env, title);
    release(env, navigation_item);
    release(env, tab_bar_item);
    release(env, toolbar_items);
    let edit = env.objc.borrow::<UIViewControllerHostObject>(this).edit_button;
    () = msg![env; edit setTarget:nil];
    release(env, edit);

    env.objc.dealloc_object(this, &mut env.mem);
}

- (id)nibBundle {
    let bundle: id = env.objc.borrow::<UIViewControllerHostObject>(this).bundle;
    if bundle == nil {
        msg_class![env; NSBundle mainBundle]
    } else {
        bundle
    }
}

- (id)nibName {
    let bundle: id = msg![env; this nibBundle];
    let name = get_nib_name(env, this, bundle);
    crate::objc::autorelease(env, name)
}

- (())loadView {
    let bundle: id = msg![env; this nibBundle];
    let nib_name: id = msg![env; this nibName];
    if nib_name != nil {
        // If we do have nib name, try to load it!
        log_dbg!(
            "Load {:?} view controller's view by nib, using name {}", this, to_rust_string(env, nib_name)
        );

        let nib: id = msg_class![env; UINib nibWithNibName:nib_name bundle:bundle];

        // The NIB's File's Owner will be substituted by `this`,
        // implicitly loading the view as well
        let _: id = msg![env; nib instantiateWithOwner:this options:nil];

        let view = env.objc.borrow::<UIViewControllerHostObject>(this).view;
        // Having nil view at this point probably mean that
        // out nib's parsing is wrong.
        // Also we assume here the case of a "detached nib file"
        // TODO: support "integrated nib file"
        assert!(view != nil);

        return;
    };

    // As a last resort, use plain UIVIew for the root view
    let class: Class = msg![env; this class];
    log!("Unable to load {:?} {} view controller's view by nib, using plain UIView", this, env.objc.get_class_name(class).to_string());
    let view: id = msg_class![env; UIView alloc];
    // Docs are saying that "an empty UIView" is created,
    // but testing reveals that frame matches the screen one
    // (at least on the simulator)
    let screen: id = msg_class![env; UIScreen mainScreen];
    let app_frame: CGRect = msg![env; screen applicationFrame];
    let view: id = msg![env; view initWithFrame:app_frame];
    () = msg![env; this setView:view];
    release(env, view);
}

- (())setView:(id)new_view { // UIView*
    let host_obj = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    let old_view = std::mem::replace(&mut host_obj.view, new_view);
    if old_view != new_view { host_obj.did_load_view = false; }
    if old_view != nil {
        set_view_controller(env, old_view, nil);
    }
    if new_view != nil {
        set_view_controller(env, new_view, this);
    }
    retain(env, new_view);
    release(env, old_view);
}
- (id)view {
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    if state.view == nil && !state.loading_view {
        state.loading_view = true;
        () = msg![env; this loadView];
        env.objc.borrow_mut::<UIViewControllerHostObject>(this).loading_view = false;
        finish_view_load(env, this);
    }
    env.objc.borrow::<UIViewControllerHostObject>(this).view
}

// Usually overridden by the application
- (())viewDidLoad {
    log_dbg!("[(UIViewController*){:?} viewDidLoad]", this);
}
- (())viewWillAppear:(bool)animated {
    log_dbg!("[(UIViewController*){:?} viewWillAppear:{}]", this, animated);
}
- (())viewDidAppear:(bool)animated {
    log_dbg!("[(UIViewController*){:?} viewDidAppear:{}]", this, animated);
}
- (())viewWillDisappear:(bool)animated {
    log_dbg!("[(UIViewController*){:?} viewWillDisappear:{}]", this, animated);
}
- (())viewDidDisappear:(bool)animated {
    log_dbg!("[(UIViewController*){:?} viewDidDisappear:{}]", this, animated);
}

- (bool)isViewLoaded { env.objc.borrow::<UIViewControllerHostObject>(this).view != nil }
- (id)title { env.objc.borrow::<UIViewControllerHostObject>(this).title }
- (())setTitle:(id)title {
    let copy: id = msg![env; title copy];
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    let old = std::mem::replace(&mut state.title, copy);
    let item = state.navigation_item;
    let tab = state.tab_bar_item;
    () = msg![env; item setTitle:copy];
    if tab != nil {
        let current: id = msg![env; tab title];
        if current == nil || current == old || msg![env; current isEqual:old] {
            () = msg![env; tab setTitle:copy];
        }
    }
    release(env, old);
}
- (id)navigationItem {
    let state = env.objc.borrow::<UIViewControllerHostObject>(this);
    if state.navigation_item != nil { return state.navigation_item; }
    let title = state.title;
    let item: id = msg_class![env; UINavigationItem alloc];
    let item: id = msg![env; item initWithTitle:title];
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).navigation_item = item;
    item
}
- (id)navigationController { env.objc.borrow::<UIViewControllerHostObject>(this).navigation_controller }
- (id)tabBarController {
    let state = env.objc.borrow::<UIViewControllerHostObject>(this);
    if state.navigation_controller != nil {
        env.objc.borrow::<UIViewControllerHostObject>(state.navigation_controller).tab_bar_controller
    } else { state.tab_bar_controller }
}
- (id)tabBarItem {
    let state = env.objc.borrow::<UIViewControllerHostObject>(this);
    if state.tab_bar_item != nil { return state.tab_bar_item; }
    let title = state.title;
    let item: id = msg_class![env; UITabBarItem alloc];
    let item: id = msg![env; item initWithTitle:title image:nil tag:0i32];
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).tab_bar_item = item;
    item
}
- (())setTabBarItem:(id)item {
    retain(env, item);
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    let old = std::mem::replace(&mut state.tab_bar_item, item);
    let owner = state.tab_bar_controller;
    if owner != nil { ui_tab_bar_controller::update_items(env, owner); }
    release(env, old);
}
- (id)parentViewController {
    let state = env.objc.borrow::<UIViewControllerHostObject>(this);
    if state.navigation_controller != nil { state.navigation_controller }
    else if state.tab_bar_controller != nil { state.tab_bar_controller }
    else { state.presenter }
}
- (id)toolbarItems { env.objc.borrow::<UIViewControllerHostObject>(this).toolbar_items }
- (())setToolbarItems:(id)items { () = msg![env; this setToolbarItems:items animated:false]; }
- (())setToolbarItems:(id)items animated:(bool)animated {
    let copy: id = msg![env; items copy];
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    let old = std::mem::replace(&mut state.toolbar_items, copy);
    let nav = state.navigation_controller;
    let top: id = msg![env; nav topViewController];
    if top == this {
        let toolbar: id = msg![env; nav toolbar];
        () = msg![env; toolbar setItems:copy animated:animated];
    }
    release(env, old);
}
- (UIInterfaceOrientation)interfaceOrientation {
    if env.window.is_none() { return UIInterfaceOrientationPortrait; }
    let app: id = msg_class![env; UIApplication sharedApplication];
    msg![env; app statusBarOrientation]
}
- (id)editButtonItem {
    let state = env.objc.borrow::<UIViewControllerHostObject>(this);
    if state.edit_button != nil { return state.edit_button; }
    let editing = state.editing;
    let title = get_static_str(env, if editing { "Done" } else { "Edit" });
    let action = env.objc.register_host_selector("_touchHLEToggleEditing:".into(), &mut env.mem);
    let item: id = msg_class![env; UIBarButtonItem alloc];
    let item: id = msg![env; item initWithTitle:title style:(if editing { 2i32 } else { 1i32 }) target:this action:action];
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).edit_button = item;
    item
}
- (())_touchHLEToggleEditing:(id)_sender {
    let editing: bool = msg![env; this isEditing];
    () = msg![env; this setEditing:(!editing) animated:true];
}
- (bool)isEditing { env.objc.borrow::<UIViewControllerHostObject>(this).editing }
- (())setEditing:(bool)editing { () = msg![env; this setEditing:editing animated:false]; }
- (())setEditing:(bool)editing animated:(bool)_animated {
    let state = env.objc.borrow_mut::<UIViewControllerHostObject>(this);
    state.editing = editing;
    let item = state.edit_button;
    if item != nil {
        let title = get_static_str(env, if editing { "Done" } else { "Edit" });
        () = msg![env; item setTitle:title];
        () = msg![env; item setStyle:(if editing { 2i32 } else { 1i32 })];
    }
}
- (bool)wantsFullScreenLayout { env.objc.borrow::<UIViewControllerHostObject>(this).full_screen }
- (())setWantsFullScreenLayout:(bool)wants { env.objc.borrow_mut::<UIViewControllerHostObject>(this).full_screen = wants; }
- (bool)hidesBottomBarWhenPushed { env.objc.borrow::<UIViewControllerHostObject>(this).hides_bottom_bar }
- (())setHidesBottomBarWhenPushed:(bool)hides {
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).hides_bottom_bar = hides;
    let tabs: id = msg![env; this tabBarController];
    if tabs != nil { ui_tab_bar_controller::layout(env, tabs); }
}
- (UIModalTransitionStyle)modalTransitionStyle { env.objc.borrow::<UIViewControllerHostObject>(this).modal_transition }
- (())setModalTransitionStyle:(UIModalTransitionStyle)style {
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).modal_transition = style;
}
- (NSInteger)modalPresentationStyle { env.objc.borrow::<UIViewControllerHostObject>(this).modal_presentation }
- (())setModalPresentationStyle:(NSInteger)style {
    env.objc.borrow_mut::<UIViewControllerHostObject>(this).modal_presentation = style;
}
- (id)modalViewController {
    let owner = presentation_owner(env, this);
    env.objc.borrow::<UIViewControllerHostObject>(owner).presented
}
- (id)presentedViewController { msg![env; this modalViewController] }
- (id)presentingViewController {
    let owner = presentation_owner(env, this);
    env.objc.borrow::<UIViewControllerHostObject>(owner).presenter
}
- (())presentModalViewController:(id)child animated:(bool)animated {
    let owner = presentation_owner(env, this);
    if child == nil || env.objc.borrow::<UIViewControllerHostObject>(owner).presented != nil { return; }
    let mut ancestor = owner;
    while ancestor != nil {
        if ancestor == child { return; }
        ancestor = env.objc.borrow::<UIViewControllerHostObject>(ancestor).presenter;
    }
    let c = env.objc.borrow::<UIViewControllerHostObject>(child);
    if c.presenter != nil || c.navigation_controller != nil || c.tab_bar_controller != nil { return; }
    let source: id = msg![env; owner view];
    let host: id = msg![env; source superview];
    if host == nil { return; }
    retain(env, child);
    env.objc.borrow_mut::<UIViewControllerHostObject>(owner).presented = child;
    env.objc.borrow_mut::<UIViewControllerHostObject>(child).presenter = owner;
    // Keep both controllers alive across a synchronous dismissal by a callback.
    retain(env, child);
    retain(env, owner);
    let outgoing = active_child(env, owner);
    retain(env, outgoing);
    let view: id = msg![env; child view];
    let full: bool = msg![env; child wantsFullScreenLayout];
    let frame: CGRect = if full { msg![env; host bounds] } else { msg![env; source frame] };
    () = msg![env; view setFrame:frame];
    if env.objc.borrow::<UIViewControllerHostObject>(owner).presented == child {
        () = msg![env; outgoing viewWillDisappear:animated];
        () = msg![env; child viewWillAppear:animated];
    }
    if env.objc.borrow::<UIViewControllerHostObject>(owner).presented == child {
        // UIWindow addSubview: also sends appearance callbacks. Insert directly
        // above the presenting container so the child receives them only once.
        () = msg![env; host insertSubview:view aboveSubview:source];
        () = msg![env; source setHidden:true];
        () = msg![env; outgoing viewDidDisappear:animated];
        if env.objc.borrow::<UIViewControllerHostObject>(owner).presented == child {
            () = msg![env; child viewDidAppear:animated];
        }
    }
    release(env, outgoing);
    release(env, child);
    release(env, owner);
}
- (())dismissModalViewControllerAnimated:(bool)animated {
    let owner = presentation_owner(env, this);
    let state = env.objc.borrow::<UIViewControllerHostObject>(owner);
    let presenter = if state.presented != nil { owner } else { state.presenter };
    if presenter != nil { dismiss_modal(env, presenter, animated); }
}
- (())dismissMoviePlayerViewControllerAnimated {
    log!("TODO: [(UIViewController*){:?} dismissMoviePlayerViewControllerAnimated]", this); // TODO
}

- (bool)shouldAutorotateToInterfaceOrientation:(UIInterfaceOrientation)interface_orientation {
    interface_orientation == UIInterfaceOrientationPortrait
}
- (())willRotateToInterfaceOrientation:(UIInterfaceOrientation)_orientation duration:(f64)_duration {}
- (())willAnimateRotationToInterfaceOrientation:(UIInterfaceOrientation)_orientation duration:(f64)_duration {}
- (())didRotateFromInterfaceOrientation:(UIInterfaceOrientation)_orientation {}

// UIResponder implementation
// From the Apple UIView docs regarding [UIResponder nextResponder]:
// "UIViewController similarly implements the method
// and returns its view’s superview."
// https://developer.apple.com/documentation/uikit/uiresponder/next?language=objc
- (id)nextResponder {
    let view = msg![env; this view];
    let next_responder = msg![env; view superview];
    log_dbg!("[(UIView*){:?} nextResponder] => {:?}", this, next_responder);
    next_responder
}

@end

};

/// A helper function to resolve suitable NIB name for a `view_controller`
/// in the `bundle`. Returns nil if fails.
///
/// Note: It's a responsibility of a caller to release the returned name
/// if not-nil!
fn get_nib_name(env: &mut Environment, view_controller: id, bundle: id) -> id {
    let provider_nib_name: id = env
        .objc
        .borrow::<UIViewControllerHostObject>(view_controller)
        .nib_name;
    if provider_nib_name != nil {
        retain(env, provider_nib_name);
        return provider_nib_name;
    };

    let class: Class = msg![env; view_controller class];
    let class_name: id = NSStringFromClass(env, class);
    let class_name_str = to_rust_string(env, class_name);

    if let Some(name) = class_name_str.strip_suffix("Controller") {
        let ns_name: id = from_rust_string(env, name.to_string());
        if check_nib_exists(env, bundle, ns_name) {
            release(env, class_name);
            return ns_name;
        }
        release(env, ns_name);
    }

    if check_nib_exists(env, bundle, class_name) {
        class_name
    } else {
        release(env, class_name);
        nil
    }
}

/// A helper function to check if `nib_name` NIB actually
/// existing in the `bundle`
fn check_nib_exists(env: &mut Environment, bundle: id, nib_name: id) -> bool {
    let type_: id = get_static_str(env, "nib");
    let res: id = msg![env; bundle pathForResource:nib_name ofType:type_];
    res != nil
}
