/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! UIWebView for static, local documents. Active web content is unsupported.
mod markup;

use self::markup::{Block, Style};
use super::{ui_scroll_view::UIScrollViewHostObject, UIViewHostObject};
use crate::frameworks::core_graphics::cg_context::{CGContextFillRect, CGContextSetRGBFillColor};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::{
    ns_string::{get_static_str, to_rust_string},
    ns_url, NSInteger,
};
use crate::frameworks::uikit::ui_font::{
    self, UILineBreakModeWordWrap, UITextAlignmentLeft, UITextAlignmentRight,
};
use crate::frameworks::uikit::ui_graphics::UIGraphicsGetCurrentContext;
use crate::objc::{
    id, impl_HostObject_with_superclass, msg, msg_class, msg_super, nil, objc_classes, release,
    retain, ClassExports, NSZonePtr,
};
use crate::Environment;
use std::rc::Rc;

#[derive(Default)]
struct WebView {
    superclass: UIViewHostObject,
    delegate: id, // weak
    scroll: id,   // owned by subviews
    request: id,
    scales: bool,
    data_detector_types: u32,
    loading: bool,
    generation: u64,
}
impl_HostObject_with_superclass!(WebView);

#[derive(Default)]
struct DocumentView {
    superclass: UIScrollViewHostObject,
    blocks: Rc<Vec<Block>>,
    layout: Rc<Vec<Row>>,
    width: f32,
}
impl_HostObject_with_superclass!(DocumentView);

struct Row {
    y: f32,
    height: f32,
    cells: Vec<CGRect>,
}

fn responds(env: &mut Environment, object: id, name: &str) -> bool {
    let selector = env.objc.register_host_selector(name.into(), &mut env.mem);
    object != nil && msg![env; object respondsToSelector:selector]
}

fn setup(env: &mut Environment, this: id) {
    let bounds: CGRect = msg![env; this bounds];
    let scroll: id = msg_class![env; TouchHLEDocumentView alloc];
    let scroll: id = msg![env; scroll initWithFrame:bounds];
    let white: id = msg_class![env; UIColor whiteColor];
    () = msg![env; scroll setBackgroundColor:white];
    () = msg![env; this addSubview:scroll];
    env.objc.borrow_mut::<WebView>(this).scroll = scroll;
    release(env, scroll);
}

fn fonts(env: &mut Environment) -> [id; 4] {
    [
        msg_class![env; UIFont systemFontOfSize:15.0f32],
        msg_class![env; UIFont boldSystemFontOfSize:19.0f32],
        msg_class![env; UIFont boldSystemFontOfSize:13.0f32],
        msg_class![env; UIFont systemFontOfSize:13.0f32],
    ]
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> CGRect {
    CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    }
}

fn reflow(env: &mut Environment, scroll: id) {
    let bounds: CGRect = msg![env; scroll bounds];
    let width = bounds.size.width;
    let doc = env.objc.borrow::<DocumentView>(scroll);
    if width == doc.width || width <= 0.0 || !width.is_finite() {
        return;
    }
    let blocks = doc.blocks.clone();
    let fonts = fonts(env);
    let mut layout = Vec::with_capacity(blocks.len());
    let mut y = 6.0;
    for block in blocks.iter() {
        let font = fonts[block.style as usize];
        // Keep short rows aligned with the other rows in the same table.
        // Wrap excess columns onto a second line on narrow screens.
        let cols = block
            .columns
            .min((width / 68.0).floor().clamp(1.0, 4.0) as usize);
        let available = (width - 12.0).max(1.0);
        let edge = |i: usize| {
            available
                * match (cols, i) {
                    (2, 1) => 0.52,
                    (3, 1) => 0.42,
                    (3, 2) => 0.71,
                    _ => i as f32 / cols as f32,
                }
        };
        let top = y;
        let mut cells = Vec::with_capacity(block.cells.len());
        let mut line = 0;
        let mut height = 0.0f32;
        for (text, span) in block.cells.iter().zip(&block.spans) {
            if span.start / cols > line {
                y += height + 12.0;
                height = 0.0;
                line = span.start / cols;
            }
            let col = span.start % cols;
            let left = edge(col);
            let right = edge((col + span.width).min(cols));
            let size = CGSize {
                width: (right - left - 8.0).max(1.0),
                height: f32::MAX,
            };
            let measured =
                ui_font::size_with_font(env, font, text, Some((size, UILineBreakModeWordWrap)));
            let h = measured.height.ceil();
            cells.push(rect(10.0 + left, y + 6.0, size.width, h));
            height = height.max(h);
        }
        y += height + 12.0;
        layout.push(Row {
            y: top,
            height: y - top,
            cells,
        });
    }
    let doc = env.objc.borrow_mut::<DocumentView>(scroll);
    doc.width = width;
    doc.layout = Rc::new(layout);
    let size = CGSize {
        width,
        height: y + 6.0,
    };
    () = msg![env; scroll setContentSize:size];
    let mut offset: CGPoint = msg![env; scroll contentOffset];
    offset.y = offset.y.min((size.height - bounds.size.height).max(0.0));
    () = msg![env; scroll setContentOffset:offset];
    // A new document can be laid out over an already displayed blank page
    // without moving the viewport. Redraw even when the offset is unchanged.
    () = msg![env; scroll setNeedsDisplay];
}

fn layout(env: &mut Environment, this: id) {
    let scroll = env.objc.borrow::<WebView>(this).scroll;
    if scroll == nil {
        return;
    }
    let bounds: CGRect = msg![env; this bounds];
    let frame: CGRect = msg![env; scroll frame];
    if frame.size != bounds.size {
        () = msg![env; scroll setFrame:bounds];
    }
    reflow(env, scroll);
}

// Draw only rows in the viewport. A long report shouldn't allocate a bitmap
// or a view hierarchy proportional to the height of the document.
fn draw(env: &mut Environment, this: id, rect: CGRect) {
    let bottom = rect.origin.y + rect.size.height;
    let doc = env.objc.borrow::<DocumentView>(this);
    let blocks = doc.blocks.clone();
    let rows = doc.layout.clone();
    let fonts = fonts(env);
    let ctx = UIGraphicsGetCurrentContext(env);
    CGContextSetRGBFillColor(env, ctx, 1.0, 1.0, 1.0, 1.0);
    CGContextFillRect(env, ctx, rect);
    let first = rows.partition_point(|row| row.y + row.height <= rect.origin.y);
    for (i, row) in rows.iter().enumerate().skip(first) {
        let y = row.y;
        if y >= bottom {
            break;
        }
        let block = &blocks[i];
        let heading = block.style == Style::Header;
        if heading || (block.style == Style::Row && i % 2 == 0) {
            let shade = if heading { 0.33 } else { 0.95 };
            CGContextSetRGBFillColor(env, ctx, shade, shade + 0.02, shade + 0.05, 1.0);
            let top = y.max(rect.origin.y);
            let height = (y + row.height).min(bottom) - top;
            CGContextFillRect(env, ctx, self::rect(0.0, top, rect.size.width, height));
        }
        if heading {
            CGContextSetRGBFillColor(env, ctx, 1.0, 1.0, 1.0, 1.0);
        } else {
            CGContextSetRGBFillColor(env, ctx, 0.09, 0.13, 0.20, 1.0);
        }
        let font = fonts[block.style as usize];
        for (text, cell) in block.cells.iter().zip(&row.cells) {
            let alignment = if cell.origin.x > 10.0 {
                UITextAlignmentRight
            } else {
                UITextAlignmentLeft
            };
            ui_font::draw_in_rect(env, font, text, *cell, UILineBreakModeWordWrap, alignment);
        }
    }
}

fn file_html(env: &mut Environment, request: id) -> Result<String, NSInteger> {
    let url: id = msg![env; request URL];
    let path = ns_url::to_rust_path(env, url).ok_or(-1002)?;
    if env.fs.size(&path).map_err(|_| -1100)? > markup::MAX_BYTES as u64 {
        return Err(-1103);
    }
    let data = env.fs.read(&*path).map_err(|_| -1102)?;
    String::from_utf8(data).map_err(|_| -1016)
}

fn load(env: &mut Environment, this: id, request: id, html: Result<String, NSInteger>) {
    // Delegate calls can release the view, cancel, or replace its document.
    retain(env, this);
    retain(env, request);
    let view = env.objc.borrow_mut::<WebView>(this);
    let old = std::mem::replace(&mut view.request, request);
    view.loading = true;
    view.generation = view.generation.wrapping_add(1);
    let generation = view.generation;
    let delegate = view.delegate;
    let scroll = view.scroll;
    release(env, old);
    if responds(env, delegate, "webViewDidStartLoad:") {
        () = msg![env; delegate webViewDidStartLoad:this];
    }
    if env.objc.borrow::<WebView>(this).generation != generation {
        release(env, this);
        return;
    }
    let view = env.objc.borrow_mut::<WebView>(this);
    view.loading = false;
    let delegate = view.delegate;
    match html.and_then(|s| {
        if s.len() <= markup::MAX_BYTES {
            Ok(s)
        } else {
            Err(-1103)
        }
    }) {
        Ok(html) => {
            let doc = env.objc.borrow_mut::<DocumentView>(scroll);
            doc.blocks = Rc::new(markup::parse(&html));
            doc.layout = Rc::default();
            doc.width = 0.0;
            () = msg![env; scroll setContentOffset:(CGPoint::default())];
            layout(env, this);
            if responds(env, delegate, "webViewDidFinishLoad:") {
                () = msg![env; delegate webViewDidFinishLoad:this];
            }
        }
        Err(code) => {
            if responds(env, delegate, "webView:didFailLoadWithError:") {
                let domain = get_static_str(env, "NSURLErrorDomain");
                let error: id =
                    msg_class![env; NSError errorWithDomain:domain code:code userInfo:nil];
                () = msg![env; delegate webView:this didFailLoadWithError:error];
            }
        }
    }
    release(env, this);
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation TouchHLEDocumentView: UIScrollView

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<DocumentView>::default(), &mut env.mem)
}
- (())drawRect:(CGRect)rect { draw(env, this, rect); }

@end

@implementation UIWebView: UIView

+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this, Box::<WebView>::default(), &mut env.mem)
}
- (id)initWithFrame:(CGRect)frame {
    let this: id = msg_super![env; this initWithFrame:frame];
    setup(env, this);
    this
}
- (id)initWithCoder:(id)coder {
    let this: id = msg_super![env; this initWithCoder:coder];
    setup(env, this);
    this
}
- (id)scrollView { env.objc.borrow::<WebView>(this).scroll }
// Keep requested traits when displaying local documents. No host actions
// are opened automatically for detected numbers, addresses or links.
- (u32)dataDetectorTypes { env.objc.borrow::<WebView>(this).data_detector_types }
- (())setDataDetectorTypes:(u32)types { env.objc.borrow_mut::<WebView>(this).data_detector_types = types; }
- (bool)detectsPhoneNumbers { env.objc.borrow::<WebView>(this).data_detector_types & 1 != 0 }
- (())setDetectsPhoneNumbers:(bool)detect {
    let types = &mut env.objc.borrow_mut::<WebView>(this).data_detector_types;
    *types = (*types & !1) | u32::from(detect);
}
- (bool)scalesPageToFit { env.objc.borrow::<WebView>(this).scales }
- (())setScalesPageToFit:(bool)scales { env.objc.borrow_mut::<WebView>(this).scales = scales; }
- (id)delegate { env.objc.borrow::<WebView>(this).delegate }
- (())setDelegate:(id)delegate { env.objc.borrow_mut::<WebView>(this).delegate = delegate; }
- (bool)isLoading { env.objc.borrow::<WebView>(this).loading }
- (id)request { env.objc.borrow::<WebView>(this).request }
- (())stopLoading {
    let view = env.objc.borrow_mut::<WebView>(this);
    view.loading = false;
    view.generation = view.generation.wrapping_add(1);
}
- (())loadHTMLString:(id)html baseURL:(id)_base {
    let text = if html == nil { Err(-1016) } else { Ok(to_rust_string(env, html).into_owned()) };
    load(env, this, nil, text);
}
- (())loadRequest:(id)request {
    let html = file_html(env, request);
    load(env, this, request, html);
}
- (())layoutSubviews { layout(env, this); }
- (())setFrame:(CGRect)frame { () = msg_super![env; this setFrame:frame]; layout(env, this); }
- (())dealloc {
    let request = env.objc.borrow::<WebView>(this).request;
    release(env, request);
    () = msg_super![env; this dealloc];
}

@end
};
