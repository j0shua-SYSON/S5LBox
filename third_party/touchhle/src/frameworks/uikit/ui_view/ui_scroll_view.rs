/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIScrollView`.

pub mod ui_table_view;
pub mod ui_text_view;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string::get_static_str, NSInteger};
use crate::frameworks::uikit::ui_geometry::UIEdgeInsets;
use crate::mem::ConstVoidPtr;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes,
    todo_objc_setter, ClassExports, NSZonePtr, SEL,
};
use crate::Environment;

type UIScrollViewIndicatorStyle = NSInteger;

pub struct UIScrollViewHostObject {
    superclass: super::UIViewHostObject,
    /// UIScrollViewDelegate, weak reference
    delegate: id,
    scroll_enabled: bool,
    tracking: bool,
    dragging: bool,
    bounces: bool,
    always_bounce_vertical: bool,
    always_bounce_horizontal: bool,
    // Preserve the original finger displacement when applying edge resistance.
    drag_offset: Option<CGPoint>,
    content_offset: CGPoint,
    content_size: CGSize,
    content_inset: UIEdgeInsets,
    indicator_inset: UIEdgeInsets,
}
impl_HostObject_with_superclass!(UIScrollViewHostObject);
impl Default for UIScrollViewHostObject {
    fn default() -> Self {
        UIScrollViewHostObject {
            superclass: Default::default(),
            delegate: nil,
            scroll_enabled: true,
            tracking: false,
            dragging: false,
            bounces: true,
            always_bounce_vertical: false,
            always_bounce_horizontal: false,
            drag_offset: None,
            content_inset: UIEdgeInsets::default(),
            indicator_inset: UIEdgeInsets::default(),
            content_offset: CGPoint { x: 0.0, y: 0.0 },
            content_size: CGSize {
                width: 0.0,
                height: 0.0,
            },
        }
    }
}

fn constrained_offset(offset: CGPoint, view: CGSize, size: CGSize, inset: UIEdgeInsets) -> CGPoint {
    CGPoint {
        x: offset
            .x
            .min(size.width - view.width + inset.right)
            .max(-inset.left),
        y: offset
            .y
            .min(size.height - view.height + inset.bottom)
            .max(-inset.top),
    }
}

fn drag_position(state: &UIScrollViewHostObject, raw: CGPoint, view: CGSize, size: CGSize) -> CGPoint {
    let inset = state.content_inset;
    let edge = constrained_offset(raw, view, size, inset);
    let resist = |distance: f32, length: f32, scrollable: bool| {
        if !state.bounces || !scrollable || length <= 0.0 {
            0.0
        } else {
            // Approximately half speed near the edge, bounded by the viewport.
            distance / (2.0 + distance.abs() / length)
        }
    };
    let horizontal = state.always_bounce_horizontal || size.width + inset.left + inset.right > view.width;
    let vertical = state.always_bounce_vertical || size.height + inset.top + inset.bottom > view.height;
    CGPoint {
        x: edge.x + resist(raw.x - edge.x, view.width, horizontal),
        y: edge.y + resist(raw.y - edge.y, view.height, vertical),
    }
}

fn end_tracking(env: &mut Environment, view: id) {
    let state = env.objc.borrow_mut::<UIScrollViewHostObject>(view);
    state.tracking = false;
    state.drag_offset = None;
    if !std::mem::take(&mut state.dragging) {
        return;
    }
    let original = state.content_offset;
    let delegate: id = msg![env; view delegate];
    let selector = env.objc.register_host_selector(
        "scrollViewDidEndDragging:willDecelerate:".to_owned(),
        &mut env.mem,
    );
    if msg![env; delegate respondsToSelector:selector] {
        () = msg![env; delegate scrollViewDidEndDragging:view willDecelerate:false];
    }
    // A delegate can start a new scroll or change the inset during the callback.
    let bounds: CGRect = msg![env; view bounds];
    let size: CGSize = msg![env; view contentSize];
    let state = env.objc.borrow::<UIScrollViewHostObject>(view);
    let target = constrained_offset(original, bounds.size, size, state.content_inset);
    if !state.tracking && original == state.content_offset && original != target {
        let context = ConstVoidPtr::null();
        () = msg_class![env; UIView beginAnimations:nil context:context];
        () = msg_class![env; UIView setAnimationDuration:0.2f64];
        () = msg![env; view setContentOffset:target];
        () = msg_class![env; UIView commitAnimations];
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UIScrollView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::<UIScrollViewHostObject>::default();
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setClipsToBounds:true];
    this
}

- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let key = get_static_str(env, "UIClipsToBounds");
    let explicit: bool = msg![env; coder containsValueForKey:key];
    if !explicit {
        () = msg![env; this setClipsToBounds:true];
    }
    this
}

- (id)delegate {
    env.objc.borrow::<UIScrollViewHostObject>(this).delegate
}
- (())setDelegate:(id)delegate {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).delegate = delegate;
}

- (())setDelaysContentTouches:(id)_delay_content_touches{
    // TODO
}
- (bool)bounces {
    env.objc.borrow::<UIScrollViewHostObject>(this).bounces
}
- (())setBounces:(bool)bounces {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).bounces = bounces;
}
- (bool)alwaysBounceVertical {
    env.objc.borrow::<UIScrollViewHostObject>(this).always_bounce_vertical
}
- (())setAlwaysBounceVertical:(bool)enabled {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).always_bounce_vertical = enabled;
}
- (bool)alwaysBounceHorizontal {
    env.objc.borrow::<UIScrollViewHostObject>(this).always_bounce_horizontal
}
- (())setAlwaysBounceHorizontal:(bool)enabled {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).always_bounce_horizontal = enabled;
}

- (bool)scrollEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).scroll_enabled
}
- (bool)isScrollEnabled {
    env.objc.borrow::<UIScrollViewHostObject>(this).scroll_enabled
}
- (bool)isTracking {
    env.objc.borrow::<UIScrollViewHostObject>(this).tracking
}
- (bool)isDragging {
    env.objc.borrow::<UIScrollViewHostObject>(this).dragging
}
- (bool)isDecelerating {
    // Touch-driven scrolling stops when the last finger lifts.
    false
}
- (())setScrollEnabled:(bool)scroll_enabled {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).scroll_enabled = scroll_enabled;
    if !scroll_enabled { end_tracking(env, this); }
}

- (())setDirectionalLockEnabled:(bool)enabled {
    todo_objc_setter!(this, enabled);
}

- (())setPagingEnabled:(bool)enabled {
    todo_objc_setter!(this, enabled);
}

- (())setShowsHorizontalScrollIndicator:(bool)value {
    todo_objc_setter!(this, value);
}

- (())setShowsVerticalScrollIndicator:(bool)value {
    todo_objc_setter!(this, value);
}

- (())setScrollsToTop:(bool)value {
    todo_objc_setter!(this, value);
}

- (CGPoint)contentOffset {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_offset
}
- (())setContentOffset:(CGPoint)offset {
    let state = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
    let changed = state.content_offset != offset;
    state.content_offset = offset;
    // The content offset is the bounds origin.
    let mut bounds: CGRect = msg![env; this bounds];
    bounds.origin = offset;
    () = msg![env; this setBounds:bounds];
    if changed {
        () = msg![env; this setNeedsDisplay];
        let delegate: id = msg![env; this delegate];
        let sel: SEL = env.objc.register_host_selector("scrollViewDidScroll:".to_owned(), &mut env.mem);
        let responds: bool = msg![env; delegate respondsToSelector:sel];
        if responds { () = msg![env; delegate scrollViewDidScroll:this]; }
    }
}

- (UIEdgeInsets)contentInset {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_inset
}
- (())setContentInset:(UIEdgeInsets)inset {
    let state = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
    let previous = std::mem::replace(&mut state.content_inset, inset);
    let old = state.content_offset;
    let new = CGPoint { x: old.x + previous.left - inset.left, y: old.y + previous.top - inset.top };
    if old != new { () = msg![env; this setContentOffset:new]; }
}
- (UIEdgeInsets)scrollIndicatorInsets {
    env.objc.borrow::<UIScrollViewHostObject>(this).indicator_inset
}
- (())setScrollIndicatorInsets:(UIEdgeInsets)inset {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).indicator_inset = inset;
}

- (())setContentOffset:(CGPoint)offset animated:(bool)animated {
    let current: CGPoint = msg![env; this contentOffset];
    if current == offset { return; }
    if animated {
        let context = ConstVoidPtr::null();
        () = msg_class![env; UIView beginAnimations:nil context:context];
        let duration = 0.25f64;
        () = msg_class![env; UIView setAnimationDuration:duration];
        let selector = env.objc.register_host_selector("_touchHLE_scrollDidEnd:finished:context:".to_owned(), &mut env.mem);
        () = msg_class![env; UIView setAnimationDelegate:this];
        () = msg_class![env; UIView setAnimationDidStopSelector:selector];
    }
    () = msg![env; this setContentOffset:offset];
    if animated { () = msg_class![env; UIView commitAnimations]; }
}

- (())_touchHLE_scrollDidEnd:(id)_name finished:(id)finished context:(ConstVoidPtr)_context {
    let complete: bool = msg![env; finished boolValue];
    if complete {
        let delegate: id = msg![env; this delegate];
        let selector = env.objc.register_host_selector("scrollViewDidEndScrollingAnimation:".to_owned(), &mut env.mem);
        let responds: bool = msg![env; delegate respondsToSelector:selector];
        if responds { () = msg![env; delegate scrollViewDidEndScrollingAnimation:this]; }
    }
}

- (())scrollRectToVisible:(CGRect)rect animated:(bool)animated {
    let offset: CGPoint = msg![env; this contentOffset];
    let size: CGSize = msg![env; this contentSize];
    let bounds: CGRect = msg![env; this bounds];
    let inset = env.objc.borrow::<UIScrollViewHostObject>(this).content_inset;
    let axis = |origin: f32, length: f32, current: f32, extent: f32, before: f32, after: f32| {
        let start = current + before;
        let end = current + extent - after;
        if origin < start || length > end-start {
            origin - before
        } else if origin+length > end {
            origin + length + after - extent
        } else { current }
    };
    let desired = CGPoint {
        x: axis(rect.origin.x, rect.size.width, offset.x, bounds.size.width, inset.left, inset.right),
        y: axis(rect.origin.y, rect.size.height, offset.y, bounds.size.height, inset.top, inset.bottom),
    };
    let new = constrained_offset(desired, bounds.size, size, inset);
    () = msg![env; this setContentOffset:new animated:animated];
}

- (CGSize)contentSize {
    env.objc.borrow::<UIScrollViewHostObject>(this).content_size
}
- (())setContentSize:(CGSize)size {
    env.objc.borrow_mut::<UIScrollViewHostObject>(this).content_size = size;
}

- (())setIndicatorStyle:(UIScrollViewIndicatorStyle)style {
    todo_objc_setter!(this, style);
}

- (())touchesBegan:(id)_touches withEvent:(id)_event {
    let state = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
    state.tracking = state.scroll_enabled;
    state.drag_offset = None;
}

- (())touchesEnded:(id)_touches withEvent:(id)_event {
    end_tracking(env, this);
}

- (())touchesCancelled:(id)_touches withEvent:(id)_event {
    end_tracking(env, this);
}

- (())touchesMoved:(id)touches // NSSet* of UITouch*
         withEvent:(id)_event { // UIEvent*
    let scroll_enabled: bool = msg![env; this scrollEnabled];
    if !scroll_enabled {
        return;
    }

    // Assume single finger touches for now
    let touch: id = msg![env; touches anyObject];
    let bounds: CGRect = msg![env; this bounds];

    let prev_location: CGPoint = msg![env; touch previousLocationInView:this];
    let prev_x = prev_location.x;
    let prev_y = prev_location.y;

    let new_location: CGPoint = msg![env; touch locationInView:this];
    let y = new_location.y;
    let x = new_location.x;

    let delta_y = y - prev_y;
    let delta_x = x - prev_x;

    let offset: CGPoint = msg![env; this contentOffset];
    let content_size: CGSize = msg![env; this contentSize];

    let state = env.objc.borrow_mut::<UIScrollViewHostObject>(this);
    let raw = state.drag_offset.unwrap_or(offset);
    let raw = CGPoint { x: raw.x - delta_x, y: raw.y - delta_y };
    let new = drag_position(state, raw, bounds.size, content_size);
    let edge = constrained_offset(raw, bounds.size, content_size, state.content_inset);
    // Clamped axes should respond immediately when the drag reverses.
    state.drag_offset = Some(CGPoint {
        x: if new.x == edge.x { new.x } else { raw.x },
        y: if new.y == edge.y { new.y } else { raw.y },
    });
    if new == offset { return; }
    state.tracking = true;
    if !std::mem::replace(&mut state.dragging, true) {
        let delegate: id = msg![env; this delegate];
        let selector = env.objc.register_host_selector("scrollViewWillBeginDragging:".to_owned(), &mut env.mem);
        if msg![env; delegate respondsToSelector:selector] {
            () = msg![env; delegate scrollViewWillBeginDragging:this];
        }
        if !env.objc.borrow::<UIScrollViewHostObject>(this).dragging { return; }
    }
    () = msg![env; this setContentOffset:new];
}

@end

};
