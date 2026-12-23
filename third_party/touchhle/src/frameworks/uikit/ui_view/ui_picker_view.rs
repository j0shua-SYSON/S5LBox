/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `UIPickerView`.

use super::UIViewHostObject;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{ns_string::get_static_str, NSInteger};
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    ClassExports, NSZonePtr,
};
use crate::Environment;

#[derive(Clone, Copy)]
struct Column {
    x: CGFloat,
    size: CGSize,
    rows: NSInteger,
    selected: NSInteger,
}

#[derive(Clone, Copy)]
struct Drag {
    component: usize,
    row: NSInteger,
    y: CGFloat,
    moved: bool,
}

#[derive(Default)]
struct Picker {
    superclass: UIViewHostObject,
    source: id,
    delegate: id,
    indicator: bool,
    columns: Vec<Column>,
    // Only the visible rows are views. Their ownership belongs to the
    // non-interactive content view, which leaves gestures with the picker.
    content: id,
    custom: Vec<(NSInteger, NSInteger, id)>,
    drag: Option<Drag>,
    measuring: bool,
    dirty: bool,
    laying_out: bool,
}
impl_HostObject_with_superclass!(Picker);

fn responds(env: &Environment, object: id, selector: &str) -> bool {
    object != nil && env.objc.object_has_method_named(&env.mem, object, selector)
}

fn invalidate(env: &mut Environment, this: id) {
    let picker = env.objc.borrow_mut::<Picker>(this);
    picker.drag = None;
    picker.dirty = true;
    () = msg![env; this setNeedsDisplay];
}

fn measure(env: &mut Environment, this: id) {
    let picker = env.objc.borrow_mut::<Picker>(this);
    if !picker.dirty || picker.measuring {
        return;
    }
    picker.dirty = false;
    picker.measuring = true;
    let (source, delegate) = (picker.source, picker.delegate);
    let bounds: CGRect = msg![env; this bounds];
    let count: NSInteger = if source == nil {
        0
    } else {
        msg![env; source numberOfComponentsInPickerView:this]
    };
    let widths = responds(env, delegate, "pickerView:widthForComponent:");
    let heights = responds(env, delegate, "pickerView:rowHeightForComponent:");
    let mut columns = Vec::new();
    let mut x = 0.0;
    // Guard against a guest returning a bogus count. Row counts themselves
    // can be very large, e.g. a seemingly infinite wheel.
    for component in 0..count.min(128) {
        let rows: NSInteger = msg![env; source pickerView:this numberOfRowsInComponent:component];
        let width: CGFloat = if widths {
            msg![env; delegate pickerView:this widthForComponent:component]
        } else {
            0.0
        };
        let height: CGFloat = if heights {
            msg![env; delegate pickerView:this rowHeightForComponent:component]
        } else {
            0.0
        };
        let size = CGSize {
            width: if width.is_finite() && width > 0.0 {
                width
            } else {
                bounds.size.width / count as CGFloat
            },
            height: if height.is_finite() && height > 0.0 {
                height
            } else {
                44.0
            },
        };
        let previous = env
            .objc
            .borrow::<Picker>(this)
            .columns
            .get(component as usize)
            .map_or(0, |c| c.selected);
        let selected = if rows <= 0 {
            -1
        } else {
            previous.clamp(0, rows - 1)
        };
        columns.push(Column {
            x,
            size,
            rows: rows.max(0),
            selected,
        });
        x += size.width;
    }
    let margin = bounds.origin.x + (bounds.size.width - x).max(0.0) / 2.0;
    for column in &mut columns {
        column.x += margin;
    }
    let picker = env.objc.borrow_mut::<Picker>(this);
    picker.columns = columns;
    picker.measuring = false;
}

fn column(env: &mut Environment, this: id, component: NSInteger) -> Option<Column> {
    measure(env, this);
    env.objc
        .borrow::<Picker>(this)
        .columns
        .get(component as usize)
        .copied()
}

fn layout(env: &mut Environment, this: id) {
    let picker = env.objc.borrow_mut::<Picker>(this);
    if picker.laying_out || picker.measuring {
        return;
    }
    picker.laying_out = true;
    measure(env, this);
    let picker = env.objc.borrow_mut::<Picker>(this);
    let (previous, delegate, indicator) = (picker.content, picker.delegate, picker.indicator);
    picker.custom.clear();
    let columns = picker.columns.clone();
    let bounds: CGRect = msg![env; this bounds];
    let center = bounds.size.height / 2.0;
    let content: id = msg_class![env; UIView alloc];
    let content: id = msg![env; content initWithFrame:bounds];
    () = msg![env; content setUserInteractionEnabled:false];
    () = msg![env; content setClipsToBounds:true];
    let background: id = msg_class![env; UIColor colorWithWhite:0.95f32 alpha:1.0f32];
    () = msg![env; content setBackgroundColor:background];
    let highlight: id =
        msg_class![env; UIColor colorWithRed:0.74f32 green:0.83f32 blue:0.98f32 alpha:1.0f32];
    let views = responds(
        env,
        delegate,
        "pickerView:viewForRow:forComponent:reusingView:",
    );
    let titles = responds(env, delegate, "pickerView:titleForRow:forComponent:");
    for (i, c) in columns.iter().enumerate() {
        if c.rows == 0 || c.size.width <= 0.0 {
            continue;
        }
        let component = i as NSInteger;
        let radius = (center / c.size.height + 0.5).floor().clamp(0.0, 48.0) as NSInteger;
        let first = (c.selected - radius).max(0);
        let last = c.selected.saturating_add(radius).min(c.rows - 1);
        for row in first..=last {
            let y = center + ((row - c.selected) as CGFloat - 0.5) * c.size.height;
            let rect = CGRect {
                origin: CGPoint {
                    x: c.x - bounds.origin.x,
                    y,
                },
                size: c.size,
            };
            let mut view: id = if views {
                msg![env; delegate pickerView:this viewForRow:row forComponent:component reusingView:nil]
            } else {
                nil
            };
            if view == nil {
                let title: id = if titles {
                    msg![env; delegate pickerView:this titleForRow:row forComponent:component]
                } else {
                    nil
                };
                view = msg_class![env; UILabel alloc];
                view = msg![env; view initWithFrame:rect];
                () = msg![env; view setTextAlignment:1i32];
                () = msg![env; view setText:title];
                let color = if indicator && row == c.selected {
                    highlight
                } else {
                    background
                };
                () = msg![env; view setBackgroundColor:color];
                () = msg![env; content addSubview:view];
                release(env, view);
            } else {
                () = msg![env; view setFrame:rect];
                () = msg![env; content addSubview:view];
                env.objc
                    .borrow_mut::<Picker>(this)
                    .custom
                    .push((component, row, view));
            }
        }
    }
    () = msg![env; previous removeFromSuperview];
    () = msg![env; this addSubview:content];
    release(env, content);
    let picker = env.objc.borrow_mut::<Picker>(this);
    picker.content = content;
    picker.laying_out = false;
}

fn location(env: &mut Environment, this: id, touches: id) -> CGPoint {
    let touch: id = msg![env; touches anyObject];
    msg![env; touch locationInView:this]
}

fn track(env: &mut Environment, this: id, touches: id, end: bool) {
    let point = location(env, this, touches);
    let bounds: CGRect = msg![env; this bounds];
    let picker = env.objc.borrow_mut::<Picker>(this);
    let Some(mut drag) = picker.drag else {
        return;
    };
    let c = &mut picker.columns[drag.component];
    drag.moved |= (point.y - drag.y).abs() > 5.0;
    let distance = if drag.moved {
        drag.y - point.y
    } else if end {
        point.y - bounds.origin.y - bounds.size.height / 2.0
    } else {
        return;
    };
    let index = drag
        .row
        .saturating_add((distance / c.size.height).round() as NSInteger)
        .clamp(0, c.rows - 1);
    let changed = c.selected != index;
    c.selected = index;
    picker.drag = (!end).then_some(drag);
    if changed {
        layout(env, this);
    }
    if end && index != drag.row {
        let delegate = env.objc.borrow::<Picker>(this).delegate;
        if responds(env, delegate, "pickerView:didSelectRow:inComponent:") {
            let component = drag.component as NSInteger;
            () = msg![env; delegate pickerView:this didSelectRow:index inComponent:component];
        }
    }
}

pub const CLASSES: ClassExports = objc_classes! {
(env, this, _cmd);
@implementation UIPickerView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<Picker>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let mut frame = frame;
    if frame.size.width<=0.0 { frame.size.width = 320.0; }
    if frame.size.height<=0.0 { frame.size.height = 216.0; }
    let this: id = msg_super![env; this initWithFrame:frame];
    () = msg![env; this setClipsToBounds:true];
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    let key = get_static_str(env,"UIShowsSelectionBar");
    let indicator: bool = msg![env; coder decodeBoolForKey:key];
    () = msg![env; this setShowsSelectionIndicator:indicator];
    () = msg![env; this setClipsToBounds:true];
    this
}
- (())setFrame:(CGRect)frame {
    () = msg_super![env; this setFrame:frame];
    invalidate(env,this);
}
- (())setBounds:(CGRect)bounds {
    () = msg_super![env; this setBounds:bounds];
    invalidate(env,this);
}
- (())setShowsSelectionIndicator:(bool)shows {
    env.objc.borrow_mut::<Picker>(this).indicator = shows;
    () = msg![env; this setNeedsDisplay];
}
- (bool)showsSelectionIndicator { env.objc.borrow::<Picker>(this).indicator }
- (())setDelegate:(id)delegate {
    env.objc.borrow_mut::<Picker>(this).delegate = delegate;
    invalidate(env,this);
}
- (id)delegate { env.objc.borrow::<Picker>(this).delegate }
- (())setDataSource:(id)source {
    let picker = env.objc.borrow_mut::<Picker>(this);
    if picker.source!=source { picker.columns.clear(); }
    picker.source = source;
    // Nibs may connect data sources before their other outlets are wired.
    invalidate(env,this);
}
- (id)dataSource { env.objc.borrow::<Picker>(this).source }
- (NSInteger)numberOfComponents {
    measure(env,this);
    env.objc.borrow::<Picker>(this).columns.len() as NSInteger
}
- (NSInteger)numberOfRowsInComponent:(NSInteger)component {
    column(env,this,component).map_or(0,|c| c.rows)
}
- (CGSize)rowSizeForComponent:(NSInteger)component {
    column(env,this,component).map_or_else(CGSize::default,|c| c.size)
}
- (NSInteger)selectedRowInComponent:(NSInteger)component {
    column(env,this,component).map_or(-1,|c| c.selected)
}
- (())selectRow:(NSInteger)row inComponent:(NSInteger)component animated:(bool)_animated {
    let Some(c) = column(env,this,component) else { return; };
    if (0..c.rows).contains(&row) {
        let picker = env.objc.borrow_mut::<Picker>(this);
        picker.drag = None;
        picker.columns[component as usize].selected = row;
        layout(env,this);
    }
}
- (id)viewForRow:(NSInteger)row forComponent:(NSInteger)component {
    let picker = env.objc.borrow::<Picker>(this);
    if picker.dirty || picker.content==nil { layout(env,this); }
    env.objc.borrow::<Picker>(this).custom.iter()
        .find(|(i,r,_)| *i==component && *r==row).map_or(nil,|(_,_,view)| *view)
}
- (())reloadAllComponents { invalidate(env,this); layout(env,this); }
- (())reloadComponent:(NSInteger)_component { invalidate(env,this); layout(env,this); }
- (())layoutSubviews { layout(env,this); }
- (())drawRect:(CGRect)_rect { layout(env,this); }
- (())touchesBegan:(id)touches withEvent:(id)_event {
    measure(env,this);
    let point = location(env,this,touches);
    let picker = env.objc.borrow_mut::<Picker>(this);
    picker.drag = picker.columns.iter().enumerate()
        .find(|(_,c)| c.rows>0 && point.x>=c.x && point.x<c.x+c.size.width)
        .map(|(component,c)| Drag{component,row:c.selected,y:point.y,moved:false});
}
- (())touchesMoved:(id)touches withEvent:(id)_event { track(env,this,touches,false); }
- (())touchesEnded:(id)touches withEvent:(id)_event { track(env,this,touches,true); }
- (())touchesCancelled:(id)_touches withEvent:(id)_event {
    let picker = env.objc.borrow_mut::<Picker>(this);
    if let Some(drag) = picker.drag.take() {
        picker.columns[drag.component].selected = drag.row;
        layout(env,this);
    }
}
@end
};
