/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Programmatic UISegmentedControl layout and tracking.

use super::{send_actions, UIControlEventValueChanged, UIControlHostObject};
use crate::frameworks::core_graphics::cg_context::{CGContextFillRect, CGContextSetRGBFillColor};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::frameworks::uikit::ui_color;
use crate::frameworks::uikit::ui_font::{UILineBreakModeTailTruncation, UITextAlignmentCenter};
use crate::frameworks::uikit::ui_graphics::UIGraphicsGetCurrentContext;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Clone, Copy)]
struct Segment {
    content: id,
    image: bool,
    enabled: bool,
    width: f32,
}

struct Segments {
    superclass: UIControlHostObject,
    items: Vec<Segment>,
    selected: NSInteger,
    pressed: NSInteger,
    momentary: bool,
    style: NSInteger,
    tint: id,
}
impl_HostObject_with_superclass!(Segments);
impl Default for Segments {
    fn default() -> Self {
        Self {
            superclass: Default::default(),
            items: Vec::new(),
            selected: -1,
            pressed: -1,
            momentary: false,
            style: 0,
            tint: nil,
        }
    }
}

fn frames(items: &[Segment], bounds: CGRect) -> Vec<CGRect> {
    let fixed = items.iter().map(|s| s.width).sum::<f32>();
    let automatic = items.iter().filter(|s| s.width == 0.0).count().max(1);
    let remaining = (bounds.size.width - fixed).max(0.0) / automatic as f32;
    let mut x = bounds.origin.x;
    let end = x + bounds.size.width;
    items
        .iter()
        .map(|s| {
            let start = x.round();
            x = (x + if s.width == 0.0 { remaining } else { s.width }).min(end);
            CGRect {
                origin: CGPoint {
                    x: start,
                    y: bounds.origin.y,
                },
                size: CGSize {
                    width: (x.round() - start).max(0.0),
                    height: bounds.size.height,
                },
            }
        })
        .collect()
}

fn insert(env: &mut Environment, this: id, index: usize, content: id, image: bool) {
    let content = if image {
        retain(env, content);
        content
    } else {
        msg![env; content copy]
    };
    let s = env.objc.borrow_mut::<Segments>(this);
    let index = index.min(s.items.len());
    s.items.insert(
        index,
        Segment {
            content,
            image,
            enabled: true,
            width: 0.0,
        },
    );
    if s.selected >= index as i32 {
        s.selected += 1;
    }
    s.pressed = -1;
    () = msg![env; this setNeedsDisplay];
}
fn replace(env: &mut Environment, this: id, index: NSUInteger, content: id, image: bool) {
    if index as usize >= env.objc.borrow::<Segments>(this).items.len() {
        return;
    }
    let new = if image {
        retain(env, content);
        content
    } else {
        msg![env; content copy]
    };
    let item = &mut env.objc.borrow_mut::<Segments>(this).items[index as usize];
    item.image = image;
    let old = std::mem::replace(&mut item.content, new);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}
fn clear(env: &mut Environment, this: id) {
    let s = env.objc.borrow_mut::<Segments>(this);
    s.selected = -1;
    s.pressed = -1;
    let items = std::mem::take(&mut s.items);
    for item in items {
        release(env, item.content);
    }
}
fn press(env: &mut Environment, this: id, touch: id) -> NSInteger {
    let bounds: CGRect = msg![env; this bounds];
    let p: CGPoint = msg![env; touch locationInView:this];
    let s = env.objc.borrow_mut::<Segments>(this);
    let index = frames(&s.items, bounds)
        .iter()
        .zip(&s.items)
        .position(|(f, item)| {
            item.enabled
                && p.x >= f.origin.x
                && p.x < f.origin.x + f.size.width
                && p.y >= f.origin.y
                && p.y < f.origin.y + f.size.height
        })
        .map_or(-1, |i| i as i32);
    if s.pressed != index {
        s.pressed = index;
        () = msg![env; this setNeedsDisplay];
    }
    index
}

fn render(env: &mut Environment, this: id) {
    let bounds: CGRect = msg![env; this bounds];
    let enabled: bool = msg![env; this isEnabled];
    let context = UIGraphicsGetCurrentContext(env);
    let s = env.objc.borrow::<Segments>(this);
    let active = if s.pressed >= 0 {
        s.pressed
    } else {
        s.selected
    };
    let items = s.items.clone();
    let color = if s.tint == nil {
        (0.16, 0.39, 0.73, 1.)
    } else {
        ui_color::get_rgba(&env.objc, s.tint)
    };
    let font: id = msg_class![env; UIFont boldSystemFontOfSize:13.0f32];
    let line: f32 = msg![env; font lineHeight];
    for (i, (item, mut f)) in items.iter().zip(frames(&items, bounds)).enumerate() {
        if f.size.width <= 1.0 || f.size.height <= 1.0 {
            continue;
        }
        let selected = active == i as i32;
        let (r, g, b, a) = if selected {
            color
        } else {
            (0.84, 0.87, 0.91, 1.)
        };
        let alpha = if enabled && item.enabled { a } else { 0.45 * a };
        CGContextSetRGBFillColor(env, context, 0.28, 0.34, 0.43, alpha);
        CGContextFillRect(env, context, f);
        f.origin.x += 1.;
        f.origin.y += 1.;
        f.size.width -= if i + 1 == items.len() { 2. } else { 1. };
        f.size.height -= 2.;
        CGContextSetRGBFillColor(env, context, r, g, b, alpha);
        CGContextFillRect(env, context, f);
        if item.content == nil || f.size.width < 5. || f.size.height < 1. {
            continue;
        }
        let content = item.content;
        if item.image {
            let size: CGSize = msg![env; content size];
            if size.width <= 0. || size.height <= 0. {
                continue;
            }
            let scale = (f.size.width / size.width)
                .min(f.size.height / size.height)
                .min(1.);
            f.origin.x += ((f.size.width - size.width * scale) * 0.5).floor();
            f.origin.y += ((f.size.height - size.height * scale) * 0.5).floor();
            f.size = CGSize {
                width: size.width * scale,
                height: size.height * scale,
            };
            () = msg![env; content drawInRect:f];
        } else {
            let c = if selected && r * 0.299 + g * 0.587 + b * 0.114 < 0.6 {
                1.
            } else {
                0.12
            };
            CGContextSetRGBFillColor(env, context, c, c, c, alpha);
            f.origin.x += 2.;
            f.size.width -= 4.;
            f.origin.y += ((f.size.height - line) * 0.5).max(0.).floor();
            f.size.height = f.size.height.min(line.ceil() + 1.);
            let _: CGSize = msg![env; content drawInRect:f withFont:font
                lineBreakMode:UILineBreakModeTailTruncation alignment:UITextAlignmentCenter];
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);

@implementation UISegmentedControl: UIControl
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Segments>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setOpaque:false];
    this
}
- (id)initWithItems:(id)items {
    let count: NSUInteger = msg![env; items count];
    let frame = CGRect {
        origin: CGPoint::default(),
        size: CGSize { width: count as f32 * 80.0, height: 30.0 },
    };
    let this: id = msg![env; this initWithFrame:frame];
    let image_class: id = msg_class![env; UIImage class];
    for i in 0..count {
        let item: id = msg![env; items objectAtIndex:i];
        let image: bool = msg![env; item isKindOfClass:image_class];
        insert(env, this, i as usize, item, image);
    }
    this
}
- (id)initWithCoder:(id)coder {
    msg_super![env; this initWithCoder:coder]
}
- (())dealloc {
    clear(env, this);
    let tint = env.objc.borrow::<Segments>(this).tint;
    release(env, tint);
    msg_super![env; this dealloc]
}
- (CGSize)sizeThatFits:(CGSize)_size {
    let s = env.objc.borrow::<Segments>(this);
    let width = s.items.iter().map(|item| {
        if item.width > 0.0 { item.width } else { 80.0 }
    }).sum();
    CGSize { width, height: if s.style == 2 { 44.0 } else { 30.0 } }
}
- (NSInteger)segmentedControlStyle { env.objc.borrow::<Segments>(this).style }
- (())setSegmentedControlStyle:(NSInteger)style {
    env.objc.borrow_mut::<Segments>(this).style = style;
    () = msg![env; this setNeedsDisplay];
}
- (id)tintColor { env.objc.borrow::<Segments>(this).tint }
- (())setTintColor:(id)color {
    retain(env, color);
    let old = std::mem::replace(&mut env.objc.borrow_mut::<Segments>(this).tint, color);
    release(env, old);
    () = msg![env; this setNeedsDisplay];
}
- (NSUInteger)numberOfSegments { env.objc.borrow::<Segments>(this).items.len() as _ }
- (NSInteger)selectedSegmentIndex { env.objc.borrow::<Segments>(this).selected }
- (())setSelectedSegmentIndex:(NSInteger)index {
    let s = env.objc.borrow_mut::<Segments>(this);
    s.selected = if (index as usize) < s.items.len() { index } else { -1 };
    () = msg![env; this setNeedsDisplay];
}
- (bool)isMomentary { env.objc.borrow::<Segments>(this).momentary }
- (())setMomentary:(bool)momentary {
    let s = env.objc.borrow_mut::<Segments>(this);
    s.momentary = momentary;
    if momentary { s.selected = -1; }
    () = msg![env; this setNeedsDisplay];
}
- (())insertSegmentWithTitle:(id)title atIndex:(NSUInteger)i animated:(bool)_animated {
    insert(env, this, i as usize, title, false);
}
- (())insertSegmentWithImage:(id)image atIndex:(NSUInteger)i animated:(bool)_animated {
    insert(env, this, i as usize, image, true);
}
- (())setTitle:(id)title forSegmentAtIndex:(NSUInteger)i { replace(env, this, i, title, false); }
- (())setImage:(id)image forSegmentAtIndex:(NSUInteger)i { replace(env, this, i, image, true); }
- (id)titleForSegmentAtIndex:(NSUInteger)i {
    env.objc.borrow::<Segments>(this).items.get(i as usize).filter(|x| !x.image).map_or(nil, |x| x.content)
}
- (id)imageForSegmentAtIndex:(NSUInteger)i {
    env.objc.borrow::<Segments>(this).items.get(i as usize).filter(|x| x.image).map_or(nil, |x| x.content)
}
- (())removeSegmentAtIndex:(NSUInteger)i animated:(bool)_animated {
    let s = env.objc.borrow_mut::<Segments>(this);
    if (i as usize) < s.items.len() {
        let item = s.items.remove(i as usize);
        if s.selected == i as i32 { s.selected = -1; }
        else if s.selected > i as i32 { s.selected -= 1; }
        s.pressed = -1;
        release(env, item.content);
        () = msg![env; this setNeedsDisplay];
    }
}
- (())removeAllSegments {clear(env, this); () = msg![env; this setNeedsDisplay]; }
- (bool)isEnabledForSegmentAtIndex:(NSUInteger)i {
    env.objc.borrow::<Segments>(this).items.get(i as usize).is_some_and(|x| x.enabled)
}
- (())setEnabled:(bool)enabled forSegmentAtIndex:(NSUInteger)i {
    if let Some(item) = env.objc.borrow_mut::<Segments>(this).items.get_mut(i as usize) {
        item.enabled = enabled;
        () = msg![env; this setNeedsDisplay];
    }
}
- (())setEnabled:(bool)enabled {
    () = msg_super![env; this setEnabled:enabled];
    () = msg![env; this setNeedsDisplay];
}
- (f32)widthForSegmentAtIndex:(NSUInteger)i {
    env.objc.borrow::<Segments>(this).items.get(i as usize).map_or(0., |x| x.width)
}
- (())setWidth:(f32)width forSegmentAtIndex:(NSUInteger)i {
    if let Some(item) = env.objc.borrow_mut::<Segments>(this).items.get_mut(i as usize) {
        item.width = if width.is_finite() { width.max(0.0) } else { 0.0 };
        () = msg![env; this setNeedsDisplay];
    }
}
- (())drawRect:(CGRect)_rect { render(env, this); }
- (bool)beginTrackingWithTouch:(id)touch withEvent:(id)_event { press(env, this, touch) >= 0 }
- (bool)continueTrackingWithTouch:(id)touch withEvent:(id)_event {
    press(env, this, touch);
    true
}
- (())cancelTrackingWithEvent:(id)event {
    env.objc.borrow_mut::<Segments>(this).pressed = -1;
    () = msg_super![env; this cancelTrackingWithEvent:event];
    () = msg![env; this setNeedsDisplay];
}
- (())endTrackingWithTouch:(id)touch withEvent:(id)event {
    () = msg_super![env; this endTrackingWithTouch:touch withEvent:event];
    let i = press(env, this, touch);
    let s = env.objc.borrow_mut::<Segments>(this);
    s.pressed = -1;
    let changed = i >= 0 && (i != s.selected || s.momentary);
    if changed {
        s.selected = i;
        send_actions(env, this, event, UIControlEventValueChanged);
        let s = env.objc.borrow_mut::<Segments>(this);
        if s.momentary { s.selected = -1; }
    }
    () = msg![env; this setNeedsDisplay];
}
@end

// Undocumented class used by UISegmentedControl
@implementation UISegment: UIControl

- (id)initWithFrame:(CGRect)frame {
    log!("[(UISegment*){:?} initWithFrame:{:?}] Attempted to initialize undocumented class from outside of the NIB.", this, frame);
    unreachable!()
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    log!("[(UISegment*){:?} initWithCoder:{:?}] TODO: Implement UISegment. The control won't be rendered.", this, coder);
    msg_super![env; this initWithCoder:coder]
}

// TODO: all of it

@end

};
