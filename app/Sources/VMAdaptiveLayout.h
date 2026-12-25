// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
#import <UIKit/UIKit.h>
#include <math.h>

// A readable column in a vertically scrolling form, including narrow windows.
static inline void VMConstrainReadableColumn(UIStackView *column, UIScrollView *scroll, CGFloat maximumWidth) {
    NSLayoutConstraint *fill = [column.widthAnchor constraintEqualToAnchor:scroll.frameLayoutGuide.widthAnchor constant:-40];
    fill.priority = UILayoutPriorityDefaultHigh;
    [NSLayoutConstraint activateConstraints:@[
        [scroll.contentLayoutGuide.widthAnchor constraintEqualToAnchor:scroll.frameLayoutGuide.widthAnchor],
        [column.centerXAnchor constraintEqualToAnchor:scroll.contentLayoutGuide.centerXAnchor],
        [column.widthAnchor constraintLessThanOrEqualToAnchor:scroll.frameLayoutGuide.widthAnchor constant:-40],
        [column.widthAnchor constraintLessThanOrEqualToConstant:maximumWidth], fill
    ]];
}

typedef struct { CGRect screen, dock, console; BOOL verticalDock; } VMEmulatorLayout;
static inline VMEmulatorLayout VMLayoutEmulator(CGRect bounds, UIEdgeInsets safe, BOOL console) {
    CGRect area = UIEdgeInsetsInsetRect(bounds, safe);
    area = CGRectInset(area, MIN(12, MAX(0, area.size.width / 2)), MIN(8, MAX(0, area.size.height / 2)));
    area.size.width = MAX(0, area.size.width); area.size.height = MAX(0, area.size.height);
    VMEmulatorLayout layout = {0};
    // A short floating window cannot hold three vertically stacked controls.
    layout.verticalDock = area.size.width > area.size.height && area.size.height >= 236;
    if (layout.verticalDock) {
        layout.dock = CGRectMake(CGRectGetMaxX(area) - 76, CGRectGetMidY(area) - 118, 76, 236);
        area.size.width = MAX(0, area.size.width - 92);
    } else {
        CGFloat width = MIN(300, area.size.width);
        layout.dock = CGRectMake(CGRectGetMidX(area) - width / 2, CGRectGetMaxY(area) - 76, width, 76);
        area.size.height = MAX(0, area.size.height - 88);
    }
    CGFloat band = console ? floor(area.size.height * 0.62) : area.size.height;
    CGFloat scale = MAX(0, MIN(area.size.width / 320, band / 480));
    layout.screen = CGRectMake(CGRectGetMidX(area) - 160 * scale,
        area.origin.y + (band - 480 * scale) / 2, 320 * scale, 480 * scale);
    layout.console = console ? CGRectMake(area.origin.x, area.origin.y + band + 6,
        area.size.width, MAX(0, area.size.height - band - 6)) : CGRectZero;
    return layout;
}

// Keep the guest at its native aspect ratio. Compare both possible dock
// positions after reserving only the controls that will actually be visible.
typedef struct { CGRect screen, dock, pad, content; BOOL verticalDock; } VMAppLayout;
static inline VMAppLayout VMLayoutAppControls(CGRect area, CGFloat aspect, BOOL showPad, NSUInteger buttons) {
    VMAppLayout layout = {0};
    if (CGRectIsEmpty(area) || !(aspect > 0) || !isfinite(aspect)) return layout;
    const CGFloat button = 46, length = button + 54 * (buttons - 1);
    const CGFloat w = area.size.width, h = area.size.height;
    const CGFloat pad = showPad ? MIN(104, MAX(72, floor(MIN(w,h)*0.24))) : 0;
    // With a landscape keyboard there may be too little height for three
    // targets. Reserve a horizontal dock beside the app in that case.
    BOOL rowBeside = buttons==3 && h<length+8 && w>=length+button+20;
    const CGFloat left = showPad ? pad+12 : 0, right = (rowBeside ? length : button)+10;
    const CGFloat bottom = MAX(button+16,left);
    CGFloat sideHeight = MIN(h, (w-left-right)/aspect);
    CGFloat bottomHeight = MIN(h-bottom, w/aspect);
    layout.verticalDock = h >= MAX(length,pad)+8 && sideHeight >= bottomHeight;
    CGRect stage = area;
    if (rowBeside || layout.verticalDock) {
        stage.origin.x += left;
        stage.size.width = MAX(0,w-left-right);
        CGSize size = rowBeside ? CGSizeMake(length,button) : CGSizeMake(button,length);
        layout.dock = CGRectMake(CGRectGetMaxX(area)-size.width-5,CGRectGetMidY(area)-size.height/2,
            size.width,size.height);
        if (showPad) {
            CGFloat y = MIN(CGRectGetMidY(area)+h*0.2-pad/2,CGRectGetMaxY(area)-pad-6);
            layout.pad = CGRectMake(CGRectGetMinX(area)+6,y,pad,pad);
        }
    } else {
        stage.size.height = MAX(0,h-bottom);
        CGFloat y = CGRectGetMaxY(area)-bottom/2;
        CGFloat x = MAX(CGRectGetMidX(area)-length/2,CGRectGetMinX(area)+left);
        layout.dock = CGRectMake(x,y-button/2,length,button);
        if (showPad) layout.pad = CGRectMake(CGRectGetMinX(area)+6,y-pad/2,pad,pad);
    }
    CGFloat height = MIN(stage.size.height,stage.size.width/aspect), width = height*aspect;
    // Center on the physical screen whenever the side margins allow it.
    CGFloat x = MIN(CGRectGetMaxX(stage)-width,MAX(CGRectGetMinX(stage),CGRectGetMidX(area)-width/2));
    layout.screen = CGRectMake(x,CGRectGetMidY(stage)-height/2,width,height);
    layout.content = stage;
    return layout;
}

static inline VMAppLayout VMLayoutApp(CGRect area, CGFloat aspect, BOOL showPad, BOOL singleButton) {
    return VMLayoutAppControls(area,aspect,showPad,singleButton ? 1 : 2);
}

static inline CGRect VMAppTypingArea(CGRect area, CGRect keyboard) {
    CGRect overlap = CGRectIntersection(area,keyboard);
    // Floating and undocked iPad keyboards move independently of the app.
    if (!CGRectIsEmpty(overlap) && CGRectGetWidth(overlap)>=CGRectGetWidth(area)-1 &&
        CGRectGetMaxY(overlap)>=CGRectGetMaxY(area)-1 &&
        CGRectGetMinY(overlap)>=CGRectGetMinY(area)+54) {
        area.size.height = CGRectGetMinY(overlap)-CGRectGetMinY(area);
    }
    return area;
}
