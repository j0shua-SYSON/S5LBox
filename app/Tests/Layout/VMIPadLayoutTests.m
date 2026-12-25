// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
#import <XCTest/XCTest.h>
#import "VMAdaptiveLayout.h"
#import "EmulatorViewController.h"
#import "VMFramebufferView.h"
#import "VMDeviceControlsViewController.h"
#import "VMSetupViewController.h"
#import "VMSettings.h"
#import "VMTouchMap.h"

// Exercise the real view/controller code without opening firmware or a disk.
@interface LayoutEmulator : EmulatorViewController
@end
@implementation LayoutEmulator
- (void)startEmulator {}
@end

@interface VMIPadLayoutTests : XCTestCase
@end
@implementation VMIPadLayoutTests
- (NSArray<NSValue *> *)sizes {
    return @[[NSValue valueWithCGSize:CGSizeMake(320,480)],
        [NSValue valueWithCGSize:CGSizeMake(375,667)],
        [NSValue valueWithCGSize:CGSizeMake(744,1133)],
        [NSValue valueWithCGSize:CGSizeMake(768,1024)],
        [NSValue valueWithCGSize:CGSizeMake(820,1180)],
        [NSValue valueWithCGSize:CGSizeMake(1024,768)],
        [NSValue valueWithCGSize:CGSizeMake(1366,1024)],
        [NSValue valueWithCGSize:CGSizeMake(320,1024)],
        [NSValue valueWithCGSize:CGSizeMake(507,768)],
        [NSValue valueWithCGSize:CGSizeMake(960,600)],
        [NSValue valueWithCGSize:CGSizeMake(500,300)]];
}
- (void)testGuestGeometryAcrossWindowSizes {
    for (NSValue *value in self.sizes) for (NSNumber *console in @[@NO,@YES]) {
        CGRect bounds = (CGRect){CGPointZero,value.CGSizeValue};
        UIEdgeInsets safe = UIEdgeInsetsMake(64,20,21,20);
        VMEmulatorLayout layout = VMLayoutEmulator(bounds,safe,console.boolValue);
        CGRect usable = UIEdgeInsetsInsetRect(bounds,safe);
        XCTAssertTrue(CGRectContainsRect(usable,layout.screen));
        XCTAssertTrue(CGRectContainsRect(usable,layout.dock));
        XCTAssertFalse(CGRectIntersectsRect(layout.screen,layout.dock));
        XCTAssertGreaterThan(layout.screen.size.height,0);
        XCTAssertEqualWithAccuracy(layout.screen.size.width / layout.screen.size.height,2.0/3.0,0.00001);
        vm_touch_point_t point = vm_touch_map(layout.screen.size.width,layout.screen.size.height,
            320,480,layout.screen.size.width*(160.5/320),layout.screen.size.height*(240.5/480));
        XCTAssertTrue(point.inside); XCTAssertEqual(point.x,160); XCTAssertEqual(point.y,240);
    }
}
- (void)testAppLayoutKeepsControlsOutOfTheGuest {
    NSArray *windows=[self.sizes arrayByAddingObjectsFromArray:@[
        [NSValue valueWithCGSize:CGSizeMake(667,375)],
        [NSValue valueWithCGSize:CGSizeMake(852,393)],
        [NSValue valueWithCGSize:CGSizeMake(667,152)],
        [NSValue valueWithCGSize:CGSizeMake(320,198)]]];
    for (NSValue *value in windows) for (int turn=0;turn<4;turn++) {
        CGRect area=CGRectMake(24,12,value.CGSizeValue.width-48,value.CGSizeValue.height-32);
        CGFloat aspect=(turn&1)?1.5:2.0/3.0;
        for (int mode=0;mode<3;mode++) {
            VMAppLayout layout=VMLayoutApp(area,aspect,mode==1,mode==2);
            XCTAssertTrue(CGRectContainsRect(CGRectInset(area,-0.01,-0.01),layout.screen));
            XCTAssertTrue(CGRectContainsRect(area,layout.dock));
            XCTAssertGreaterThan(layout.screen.size.height,0);
            XCTAssertEqualWithAccuracy(layout.screen.size.width/layout.screen.size.height,aspect,0.00001);
            XCTAssertGreaterThanOrEqual(MIN(layout.dock.size.width,layout.dock.size.height),44);
            XCTAssertFalse(CGRectIntersectsRect(layout.dock,layout.screen));
            if (mode==1) {
                XCTAssertTrue(CGRectContainsRect(area,layout.pad));
                XCTAssertFalse(CGRectIntersectsRect(layout.pad,layout.screen));
                XCTAssertFalse(CGRectIntersectsRect(layout.pad,layout.dock));
            } else XCTAssertTrue(CGRectIsEmpty(layout.pad));
        }
    }
    CGRect landscape=CGRectMake(0,0,667,375);
    VMAppLayout normal=VMLayoutApp(landscape,1.5,NO,NO);
    XCTAssertTrue(normal.verticalDock);
    XCTAssertEqualWithAccuracy(normal.screen.size.height,375,0.001);
    VMAppLayout steering=VMLayoutApp(landscape,1.5,YES,NO);
    XCTAssertGreaterThan(steering.screen.size.width,500);
    VMAppLayout upright=VMLayoutApp(CGRectMake(0,0,375,667),2.0/3.0,NO,NO);
    XCTAssertFalse(upright.verticalDock);
    XCTAssertEqualWithAccuracy(upright.screen.size.width,375,0.001);
}
- (void)testAppKeyboardRemainsClearOfTheDisplayAndControls {
    CGRect safe=CGRectMake(0,0,375,667);
    CGRect floating=CGRectMake(80,200,200,170);
    XCTAssertTrue(CGRectEqualToRect(VMAppTypingArea(safe,floating),safe));
    XCTAssertTrue(CGRectEqualToRect(VMAppTypingArea(safe,CGRectZero),safe));
    for (NSValue *value in @[
        [NSValue valueWithCGRect:CGRectMake(0,0,375,667)],
        [NSValue valueWithCGRect:CGRectMake(0,0,667,375)],
        [NSValue valueWithCGRect:CGRectMake(0,0,568,320)],
        [NSValue valueWithCGRect:CGRectMake(8,24,320,440)],
        [NSValue valueWithCGRect:CGRectMake(20,40,780,980)]]) {
        CGRect window=value.CGRectValue;
        for (CGFloat height=90;height<=CGRectGetHeight(window)-100;height+=36) {
            CGRect keyboard=CGRectMake(0,CGRectGetMinY(window)+height,1024,1024);
            CGRect available=VMAppTypingArea(window,keyboard);
            XCTAssertEqualWithAccuracy(available.size.height,height,0.001);
            for (NSNumber *aspect in @[@(2.0/3.0),@1.5]) {
                VMAppLayout app=VMLayoutAppControls(available,aspect.doubleValue,NO,3);
                XCTAssertGreaterThan(app.screen.size.height,0);
                XCTAssertTrue(CGRectContainsRect(CGRectInset(available,-0.01,-0.01),app.screen));
                XCTAssertTrue(CGRectContainsRect(available,app.dock));
                XCTAssertFalse(CGRectIntersectsRect(app.dock,app.screen));
                XCTAssertEqual(MAX(app.dock.size.width,app.dock.size.height),154);
                XCTAssertEqual(MIN(app.dock.size.width,app.dock.size.height),46);
            }
        }
    }
}

- (void)testModernAndLegacyControllersResize {
    BOOL legacy = VMSettings.sharedSettings.legacyEmulatorUI;
    for (NSNumber *style in @[@NO,@YES]) {
        VMSettings.sharedSettings.legacyEmulatorUI = style.boolValue;
        LayoutEmulator *controller = [LayoutEmulator new];
        [controller loadViewIfNeeded];
        for (NSValue *value in self.sizes) {
            controller.view.frame = (CGRect){CGPointZero,value.CGSizeValue};
            [controller.view setNeedsLayout]; [controller.view layoutIfNeeded];
            VMFramebufferView *screen = nil;
            for (UIView *view in controller.view.subviews)
                if ([view isKindOfClass:VMFramebufferView.class]) screen = (VMFramebufferView *)view;
            XCTAssertNotNil(screen);
            XCTAssertTrue(CGRectContainsRect(controller.view.bounds,screen.frame));
            XCTAssertGreaterThan(screen.bounds.size.height,0);
            XCTAssertEqualWithAccuracy(screen.bounds.size.width/screen.bounds.size.height,2.0/3.0,0.02);
        }
    }
    VMSettings.sharedSettings.legacyEmulatorUI = legacy;
}
- (void)testReadableFormsResize {
    for (UIViewController *controller in @[[VMSetupViewController new],[VMDeviceControlsViewController new]]) {
        [controller loadViewIfNeeded];
        for (NSValue *value in self.sizes) {
            controller.view.frame = (CGRect){CGPointZero,value.CGSizeValue};
            [controller.view setNeedsLayout]; [controller.view layoutIfNeeded];
            UIScrollView *scroll = nil;
            for (UIView *view in controller.view.subviews) if ([view isKindOfClass:UIScrollView.class]) scroll = (UIScrollView *)view;
            XCTAssertNotNil(scroll);
            XCTAssertLessThanOrEqual(scroll.contentSize.width,scroll.bounds.size.width + 1);
            XCTAssertGreaterThan(scroll.bounds.size.height,0);
        }
    }
}
- (void)testSceneAndTransportConfiguration {
    NSDictionary *info = NSBundle.mainBundle.infoDictionary;
    XCTAssertEqual([info[@"UISupportedInterfaceOrientations~ipad"] count],4u);
    XCTAssertFalse([info[@"UIApplicationSceneManifest"][@"UIApplicationSupportsMultipleScenes"] boolValue]);
    XCTAssertTrue([info[@"NSAppTransportSecurity"][@"NSExceptionDomains"][@"apt.thebigboss.org"][@"NSExceptionAllowsInsecureHTTPLoads"] boolValue]);
    XCTAssertNil(info[@"NSAppTransportSecurity"][@"NSAllowsArbitraryLoads"]);
    XCTAssertGreaterThan(UIApplication.sharedApplication.connectedScenes.count,0u);
}
@end
