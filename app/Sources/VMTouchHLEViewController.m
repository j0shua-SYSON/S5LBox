// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
// Kept out of the normal app until the integrated feature passes device tests.
#if S5LBOX_TOUCHHLE
#import "VMTouchHLEViewController.h"
#import "VMAdaptiveLayout.h"
#import "VMTouchHLESurface.h"
#import "VMTouchHLEFiles.h"
#import "VMTouchHLEOfflineFiles.h"
#import "VMInstanceStore.h"
#import "VMFirmwareLibraryViewController.h"
#import "VMSettings.h"
#import "VMIPALibraryViewController.h"
#import "VMIPAInstallViewController.h"
#import "VMLegacyStoreViewController.h"
#import "VMGuestApplications.h"
#import "VMPackageBridge.h"
#import "VMUSBService.h"
#import <CoreMotion/CoreMotion.h>
#include <math.h>
#include <errno.h>

static NSString *HLEChoiceKey(NSString *instance) { return [@"TouchHLEApps-" stringByAppendingString:instance]; }
static NSArray<NSString *> *HLEChoices(NSString *instance) {
    NSArray *saved=[NSUserDefaults.standardUserDefaults arrayForKey:HLEChoiceKey(instance)];
    NSMutableSet *valid=[NSMutableSet set];
    NSCharacterSet *bad=[[NSCharacterSet characterSetWithCharactersInString:
        @"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_.-"] invertedSet];
    for (id name in saved) if ([name isKindOfClass:NSString.class] && [name length] &&
        [name length]<=255 && [name rangeOfCharacterFromSet:bad].location==NSNotFound && valid.count<128) [valid addObject:name];
    return [valid.allObjects sortedArrayUsingSelector:@selector(compare:)];
}
static NSData *HLERouteRequest(uint8_t op,NSData *session,uint64_t ticket,NSArray<NSString *> *apps) {
    uint8_t header[27]={0}; header[0]=op; memcpy(header+1,session.bytes,16);
    for (unsigned i=0;i<8;i++) header[17+i]=(uint8_t)(ticket>>(56-i*8));
    header[25]=(uint8_t)(apps.count>>8); header[26]=(uint8_t)apps.count;
    NSMutableData *request=[NSMutableData dataWithBytes:header length:sizeof header];
    for (NSString *app in apps) {
        NSData *name=[app dataUsingEncoding:NSUTF8StringEncoding];
        uint8_t length[2]={(uint8_t)(name.length>>8),(uint8_t)name.length};
        [request appendBytes:length length:2]; [request appendData:name];
    }
    return request;
}
static NSError *HLEError(NSString *message) {
    return [NSError errorWithDomain:@"S5LBox.HLE" code:1 userInfo:@{NSLocalizedDescriptionKey:message}];
}
@interface VMTouchHLECoordinator ()
@property(atomic) BOOL invalidated;
@property(atomic,strong) VMPackageBridge *activeBridge;
+ (instancetype)forInstance:(NSString *)identifier;
- (void)openIdentifier:(NSString *)identifier name:(NSString *)name;
- (void)nativeIdentifier:(NSString *)identifier;
- (void)setIdentifier:(NSString *)identifier usesHLE:(BOOL)enabled completion:(void (^)(NSError *))completion;
@end

@interface HLEDisplayView : UIView <UIKeyInput>
@property(nonatomic,weak) VMTouchHLESurface *surface;
@property(nonatomic) BOOL inputEnabled;
@property(nonatomic) UIKeyboardType keyboardType;
@property(nonatomic) UIKeyboardAppearance keyboardAppearance;
@property(nonatomic) UIReturnKeyType returnKeyType;
@property(nonatomic) UITextAutocapitalizationType autocapitalizationType;
@property(nonatomic) UITextAutocorrectionType autocorrectionType;
@property(nonatomic) BOOL enablesReturnKeyAutomatically;
@property(nonatomic,getter=isSecureTextEntry) BOOL secureTextEntry;
- (void)applyKeyboard:(s5lbox_hle_keyboard_traits)traits;
- (void)showFrame:(NSData *)data width:(uint32_t)width height:(uint32_t)height;
@end
static void HLEReleaseFrame(void *context,const void *bytes,size_t count) {
    (void)bytes; (void)count; CFRelease(context);
}
@implementation HLEDisplayView {
    NSMutableDictionary<NSNumber *,NSValue *> *_pressed;
    s5lbox_hle_keyboard_traits _keyboard;
}
@synthesize inputEnabled=_inputEnabled;
- (void)applyKeyboard:(s5lbox_hle_keyboard_traits)t {
    BOOL changed=_keyboard.kind!=t.kind || _keyboard.return_key!=t.return_key ||
        _keyboard.appearance!=t.appearance || _keyboard.capitalization!=t.capitalization ||
        _keyboard.correction!=t.correction || _keyboard.automatic_return!=t.automatic_return ||
        _keyboard.secure!=t.secure || (t.automatic_return && _keyboard.has_text!=t.has_text);
    _keyboard=t;
    if (!changed) return;
    self.keyboardType=(t.kind>=0 && t.kind<=UIKeyboardTypeASCIICapableNumberPad)?(UIKeyboardType)t.kind:UIKeyboardTypeDefault;
    self.keyboardAppearance=(t.appearance>=0 && t.appearance<=UIKeyboardAppearanceLight)?(UIKeyboardAppearance)t.appearance:UIKeyboardAppearanceDefault;
    self.returnKeyType=(t.return_key>=0 && t.return_key<=UIReturnKeyContinue)?(UIReturnKeyType)t.return_key:UIReturnKeyDefault;
    self.autocapitalizationType=(t.capitalization>=0 && t.capitalization<=UITextAutocapitalizationTypeAllCharacters)?(UITextAutocapitalizationType)t.capitalization:UITextAutocapitalizationTypeNone;
    self.autocorrectionType=(t.correction>=0 && t.correction<=UITextAutocorrectionTypeYes)?(UITextAutocorrectionType)t.correction:UITextAutocorrectionTypeDefault;
    self.enablesReturnKeyAutomatically=t.automatic_return;
    self.secureTextEntry=t.secure;
    if (self.isFirstResponder) [self reloadInputViews];
}
- (void)setInputEnabled:(BOOL)enabled {
    if (_inputEnabled==enabled) return;
    if (!enabled) {
        // Finish fingers already delivered to the guest. New taps during a
        // pause must not become a delayed burst of input after Resume.
        for (NSNumber *finger in _pressed) {
            CGPoint point=_pressed[finger].CGPointValue;
            s5lbox_hle_input_event event={0}; event.kind=9;
            event.finger=finger.longLongValue; event.x=point.x; event.y=point.y;
            [self.surface enqueueInput:event];
        }
        [_pressed removeAllObjects];
    }
    _inputEnabled=enabled;
    self.userInteractionEnabled=enabled;
}
- (void)showFrame:(NSData *)data width:(uint32_t)width height:(uint32_t)height {
    if (!data || !width || !height || data.length!=(NSUInteger)width*height*4) return;
    void *retained=(__bridge_retained void *)data;
    CGDataProviderRef provider=CGDataProviderCreateWithData(retained,data.bytes,data.length,HLEReleaseFrame);
    if (!provider) { CFRelease(retained); return; }
    CGColorSpaceRef color=CGColorSpaceCreateDeviceRGB();
    CGImageRef frame=CGImageCreate(width,height,8,32,width*4,color,
        kCGBitmapByteOrder32Little|kCGImageAlphaNoneSkipFirst,provider,NULL,false,kCGRenderingIntentDefault);
    self.layer.contents=(__bridge id)frame;
    if (frame) CGImageRelease(frame);
    CGColorSpaceRelease(color); CGDataProviderRelease(provider);
}
- (void)touches:(NSSet<UITouch *> *)touches kind:(uint32_t)kind {
    if (!_inputEnabled || self.bounds.size.width<=0 || self.bounds.size.height<=0) return;
    for (UITouch *touch in touches) {
        CGPoint point=[touch locationInView:self];
        s5lbox_hle_input_event event={0}; event.kind=kind;
        event.finger=(int64_t)(uintptr_t)(__bridge void *)touch;
        event.x=fmaxf(0,fminf(1,(float)(point.x/self.bounds.size.width)));
        event.y=fmaxf(0,fminf(1,(float)(point.y/self.bounds.size.height)));
        if ([self.surface enqueueInput:event]) {
            if (!_pressed) _pressed=[NSMutableDictionary dictionary];
            NSNumber *finger=@(event.finger);
            if (kind==3 || kind==9) [_pressed removeObjectForKey:finger];
            else _pressed[finger]=[NSValue valueWithCGPoint:CGPointMake(event.x,event.y)];
        }
    }
}
- (void)touchesBegan:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { (void)event; [self touches:touches kind:1]; }
- (void)touchesMoved:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { (void)event; [self touches:touches kind:2]; }
- (void)touchesEnded:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { (void)event; [self touches:touches kind:3]; }
- (void)touchesCancelled:(NSSet<UITouch *> *)touches withEvent:(UIEvent *)event { (void)event; [self touches:touches kind:9]; }
- (BOOL)canBecomeFirstResponder { return _inputEnabled; }
- (BOOL)hasText { return _keyboard.has_text; }
- (void)deleteBackward { if (!_inputEnabled) return; s5lbox_hle_input_event event={0}; event.kind=5; [self.surface enqueueInput:event]; }
- (void)insertText:(NSString *)text {
    if (!_inputEnabled) return;
    if ([text isEqual:@"\n"]) { s5lbox_hle_input_event event={0}; event.kind=6; [self.surface enqueueInput:event]; return; }
    NSData *bytes=[text dataUsingEncoding:NSUTF8StringEncoding]; const uint8_t *p=bytes.bytes; NSUInteger left=bytes.length;
    while (left) {
        NSUInteger count=MIN(left,31u);
        // Split only at UTF-8 character boundaries, preserving pasted text.
        if (count<left) while (count && (p[count]&0xc0)==0x80) count--;
        if (!count) return;
        s5lbox_hle_input_event event={0}; event.kind=4; memcpy(event.text,p,count);
        if (![self.surface enqueueInput:event]) return;
        p+=count; left-=count;
    }
}
@end

// The optional pad supplies a unit gravity vector just like Core Motion.
// It is independent of the guest display, so steering and tapping can overlap.
@interface HLETiltPad : UIControl
@property(nonatomic) NSInteger restingDegrees;
@property(nonatomic,weak) VMTouchHLESurface *surface;
- (void)centerTilt;
@end

@implementation HLETiltPad {
    UIView *_knob;
    CGPoint _offset;
}
- (instancetype)initWithFrame:(CGRect)frame {
    if ((self=[super initWithFrame:frame])) {
        self.backgroundColor=UIColor.secondarySystemFillColor;
        self.layer.borderColor=[UIColor.separatorColor CGColor];
        self.layer.borderWidth=1;
        self.accessibilityLabel=@"Tilt pad";
        self.accessibilityHint=@"Drag to tilt. Release to return to the resting angle.";
        self.isAccessibilityElement=YES;
        self.accessibilityTraits=UIAccessibilityTraitAllowsDirectInteraction;
        _knob=[[UIView alloc] initWithFrame:CGRectMake(0,0,30,30)];
        _knob.userInteractionEnabled=NO;
        _knob.backgroundColor=UIColor.systemBlueColor;
        _knob.layer.cornerRadius=15;
        [self addSubview:_knob];
    }
    return self;
}
- (void)layoutSubviews {
    [super layoutSubviews];
    CGFloat r=MIN(self.bounds.size.width,self.bounds.size.height)/2;
    self.layer.cornerRadius=r;
    CGFloat travel=MAX(r-17,1);
    _knob.center=CGPointMake(CGRectGetMidX(self.bounds)+_offset.x*travel,
                             CGRectGetMidY(self.bounds)+_offset.y*travel);
}
- (void)sendX:(CGFloat)x y:(CGFloat)y z:(CGFloat)z {
    // Rotate gravity about the displayed X axis. Adding a constant Y bias
    // instead would change its magnitude and fail some calibration checks.
    CGFloat pitch=self.restingDegrees*M_PI/180.0;
    [self.surface setAccelerationX:(float)x y:(float)(y*cos(pitch)+z*sin(pitch))
                               z:(float)(z*cos(pitch)-y*sin(pitch))];
}
- (void)centerTilt {
    _offset=CGPointZero;
    [self sendX:0 y:0 z:-1];
    [self setNeedsLayout];
}
- (void)trackTouch:(UITouch *)touch {
    CGPoint p=[touch locationInView:self];
    CGFloat x=p.x-CGRectGetMidX(self.bounds),y=p.y-CGRectGetMidY(self.bounds);
    CGFloat radius=MAX(1,MIN(self.bounds.size.width,self.bounds.size.height)/2-17);
    CGFloat distance=hypot(x,y);
    if (distance<=radius*0.06) { [self centerTilt]; return; }
    CGFloat scale=1/MAX(radius,distance);
    _offset=CGPointMake(x*scale,y*scale);
    // A smooth response just outside the dead zone permits small corrections.
    CGFloat t=(MIN(1,distance/radius)-0.06)/0.94;
    CGFloat angle=t*(0.30+0.70*t)*M_PI_2;
    [self sendX:sin(angle)*x/distance y:-sin(angle)*y/distance z:-cos(angle)];
    [self setNeedsLayout];
}
- (BOOL)beginTrackingWithTouch:(UITouch *)touch withEvent:(UIEvent *)event {
    (void)event; [self trackTouch:touch]; return YES;
}
- (BOOL)continueTrackingWithTouch:(UITouch *)touch withEvent:(UIEvent *)event {
    (void)event; [self trackTouch:touch]; return YES;
}
- (void)endTrackingWithTouch:(UITouch *)touch withEvent:(UIEvent *)event {
    (void)touch; (void)event; [self centerTilt];
}
- (void)cancelTrackingWithEvent:(UIEvent *)event {
    [super cancelTrackingWithEvent:event]; [self centerTilt];
}
@end

// A compact native popover keeps all three rotation actions together even in
// landscape. A scroll view handles unusually small windows and large text.
typedef NS_ENUM(NSInteger, HLEControlAction) {
    HLETurnLeft, HLEResetTurn, HLETurnRight, HLEMotion, HLEAngle, HLEPause
};
@interface HLEControlsPanel : UIViewController <UIPopoverPresentationControllerDelegate>
@property(nonatomic) BOOL paused,hasMotion,hasPad;
@property(nonatomic) NSInteger angle;
@property(nonatomic) NSUInteger turns;
@property(nonatomic,copy) void (^selection)(HLEControlAction);
@end
@implementation HLEControlsPanel
- (BOOL)prefersStatusBarHidden { return YES; }
- (UIModalPresentationStyle)adaptivePresentationStyleForPresentationController:(UIPresentationController *)controller {
    (void)controller; return UIModalPresentationNone;
}
- (UIModalPresentationStyle)adaptivePresentationStyleForPresentationController:(UIPresentationController *)controller
    traitCollection:(UITraitCollection *)traits {
    (void)controller; (void)traits; return UIModalPresentationNone;
}
- (void)choose:(UIButton *)button {
    HLEControlAction action=(HLEControlAction)button.tag;
    void (^selection)(HLEControlAction)=self.selection;
    self.selection=nil;
    [self dismissViewControllerAnimated:YES completion:^{ if (selection) selection(action); }];
}
- (UIButton *)button:(HLEControlAction)action title:(NSString *)title symbol:(NSString *)symbol {
    UIButton *button=[UIButton buttonWithType:UIButtonTypeSystem];
    button.tag=action;
    button.tintColor=UIColor.whiteColor;
    button.backgroundColor=action==HLEPause?UIColor.systemBlueColor:UIColor.tertiarySystemFillColor;
    button.layer.cornerRadius=12; button.layer.cornerCurve=kCACornerCurveContinuous;
    button.titleLabel.font=[UIFont preferredFontForTextStyle:UIFontTextStyleHeadline];
    button.titleLabel.adjustsFontForContentSizeCategory=YES;
    button.titleLabel.adjustsFontSizeToFitWidth=YES;
    button.titleLabel.minimumScaleFactor=0.65;
    button.accessibilityLabel=title;
    UIImage *icon=symbol?[UIImage systemImageNamed:symbol]:nil;
    BOOL arrow=action==HLETurnLeft || action==HLETurnRight;
    if (arrow && !icon) icon=[UIImage systemImageNamed:action==HLETurnLeft?@"arrow.counterclockwise":@"arrow.clockwise"];
    if (icon) [button setImage:icon forState:UIControlStateNormal];
    if (!arrow || !icon) [button setTitle:icon?[@"  " stringByAppendingString:title]:title forState:UIControlStateNormal];
    [button addTarget:self action:@selector(choose:) forControlEvents:UIControlEventTouchUpInside];
    return button;
}
- (void)viewDidLoad {
    [super viewDidLoad];
    self.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.view.backgroundColor=UIColor.secondarySystemBackgroundColor;
    UIScrollView *scroll=[UIScrollView new];
    scroll.frame=self.view.bounds;
    scroll.autoresizingMask=UIViewAutoresizingFlexibleWidth|UIViewAutoresizingFlexibleHeight;
    [self.view addSubview:scroll];
    UIStackView *rows=[UIStackView new];
    rows.axis=UILayoutConstraintAxisVertical; rows.spacing=8;
    rows.translatesAutoresizingMaskIntoConstraints=NO;
    [scroll addSubview:rows];
    UIButton *left=[self button:HLETurnLeft title:@"Rotate Left" symbol:@"rotate.left"];
    UIButton *right=[self button:HLETurnRight title:@"Rotate Right" symbol:@"rotate.right"];
    UIButton *reset=[self button:HLEResetTurn title:@"Reset" symbol:nil];
    reset.accessibilityLabel=@"Reset Rotation";
    reset.accessibilityValue=[NSString stringWithFormat:@"%lu°",(unsigned long)(_turns*90)];
    reset.enabled=_turns!=0;
    UIStackView *rotation=[[UIStackView alloc] initWithArrangedSubviews:@[left,reset,right]];
    rotation.distribution=UIStackViewDistributionFillEqually; rotation.spacing=6;
    rotation.semanticContentAttribute=UISemanticContentAttributeForceLeftToRight;
    [rows addArrangedSubview:rotation];
    if (_hasMotion || _hasPad) {
        [rows addArrangedSubview:[self button:HLEMotion title:_hasPad?@"Use Device Motion":@"Show Tilt Pad"
            symbol:_hasPad?@"iphone":@"scope"]];
    }
    if (_hasPad) {
        NSString *title=[NSString stringWithFormat:@"Resting Angle · %ld°",(long)_angle];
        [rows addArrangedSubview:[self button:HLEAngle title:title symbol:nil]];
    }
    [rows addArrangedSubview:[self button:HLEPause title:_paused?@"Resume":@"Pause" symbol:_paused?@"play.fill":@"pause.fill"]];
    CGFloat height=MAX(46,ceil([UIFont preferredFontForTextStyle:UIFontTextStyleHeadline].lineHeight)+18);
    for (UIView *row in rows.arrangedSubviews) [row.heightAnchor constraintEqualToConstant:height].active=YES;
    UILayoutGuide *content=scroll.contentLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [rows.leftAnchor constraintEqualToAnchor:content.leftAnchor constant:12],
        [rows.rightAnchor constraintEqualToAnchor:content.rightAnchor constant:-12],
        [rows.topAnchor constraintEqualToAnchor:content.topAnchor constant:12],
        [rows.bottomAnchor constraintEqualToAnchor:content.bottomAnchor constant:-12],
        [rows.widthAnchor constraintEqualToAnchor:scroll.frameLayoutGuide.widthAnchor constant:-24]
    ]];
    self.preferredContentSize=CGSizeMake(274,16+rows.arrangedSubviews.count*(height+8));
}
- (BOOL)accessibilityPerformEscape {
    [self dismissViewControllerAnimated:YES completion:nil]; return YES;
}
@end

@interface HLERunViewController : UIViewController
@property(nonatomic,strong) VMUSBTransport *transport;
@property(nonatomic,copy) NSString *instanceID;
@property(nonatomic,copy) NSString *appIdentifier,*appName;
@property(nonatomic,strong) VMTouchHLECoordinator *coordinator;
@property(nonatomic) BOOL offline;
@end
@implementation HLERunViewController {
    HLEDisplayView *_display;
    UILabel *_status;
    UIButton *_home,*_controls,*_keyboardToggle;
    UIScrollView *_failureView;
    UIStackView *_failureStack;
    NSString *_failureDetails;
    UIView *_dock,*_divider,*_typingDivider;
    UIActivityIndicatorView *_spinner;
    CADisplayLink *_link;
    VMTouchHLESurface *_surface;
    VMPackageBridge *_bridge;
    VMGuestApplications *_discovery;
    CMMotionManager *_motion;
    HLETiltPad *_tiltPad;
    CGFloat _frameAspect;
    CGRect _keyboardFrameOnScreen;
    NSUInteger _focusChange;
    BOOL _keyboardHiddenByUser;
    NSUInteger _displayTurns;
    UIInterfaceOrientation _lastOrientation;
    const s5lbox_hle_control *_control;
    BOOL _paused,_closing,_forceAvailable,_finished,_inactive,_wantsTextInput;
    BOOL _wantsIdleTimerDisabled,_holdsIdleTimer,_previousIdleTimerDisabled;
}
- (void)configureHomeButton {
    _home.tintColor=nil;
    _home.accessibilityLabel=@"Home";
    _home.accessibilityHint=@"Close the app and return to the launcher.";
    [_home setImage:[UIImage systemImageNamed:@"house.fill"] forState:UIControlStateNormal];
}
- (NSString *)tiltAngleKey {
    return [NSString stringWithFormat:@"TouchHLETiltAngle-%@/%@",self.instanceID,self.appIdentifier];
}
- (NSArray<NSNumber *> *)tiltAngles {
    return @[@0,@15,@25,@30,@45,@60,@90];
}
- (NSString *)rotationKey {
    return [NSString stringWithFormat:@"TouchHLERotation-%@/%@",self.instanceID,self.appIdentifier];
}
- (BOOL)prefersStatusBarHidden { return YES; }
- (BOOL)prefersHomeIndicatorAutoHidden { return YES; }
- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor=UIColor.blackColor;
    self.overrideUserInterfaceStyle=UIUserInterfaceStyleDark;
    self.title=self.appName; self.modalInPresentation=YES;
    _display=[HLEDisplayView new]; _display.backgroundColor=UIColor.blackColor;
    _display.multipleTouchEnabled=YES; _display.layer.magnificationFilter=kCAFilterNearest;
    _display.accessibilityLabel=self.appName;
    _status=[UILabel new]; _status.font=[UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    _status.adjustsFontForContentSizeCategory=YES; _status.numberOfLines=0;
    _status.textAlignment=NSTextAlignmentCenter; _status.textColor=UIColor.whiteColor; _status.text=@"Opening app…";
    _spinner=[[UIActivityIndicatorView alloc] initWithActivityIndicatorStyle:UIActivityIndicatorViewStyleMedium];
    _spinner.color=UIColor.whiteColor;
    [_spinner startAnimating];
    _dock=[UIView new];
    _dock.layer.cornerRadius=23;
    _dock.backgroundColor=[UIColor colorWithWhite:0.12 alpha:1];
    _dock.layer.borderColor=[UIColor colorWithWhite:1 alpha:0.14].CGColor;
    _dock.layer.borderWidth=0.5;
    _dock.tintColor=UIColor.whiteColor;
    _divider=[UIView new]; _divider.backgroundColor=[UIColor colorWithWhite:1 alpha:0.18];
    _typingDivider=[UIView new]; _typingDivider.backgroundColor=_divider.backgroundColor;
    _keyboardToggle=[UIButton buttonWithType:UIButtonTypeSystem];
    _keyboardToggle.accessibilityIdentifier=@"s5lbox.apps.keyboard";
    [_keyboardToggle addTarget:self action:@selector(toggleKeyboard) forControlEvents:UIControlEventTouchUpInside];
    _home=[UIButton buttonWithType:UIButtonTypeSystem];
    [self configureHomeButton];
    [_home addTarget:self action:@selector(home) forControlEvents:UIControlEventTouchUpInside];
    _controls=[UIButton buttonWithType:UIButtonTypeSystem];
    [_controls setImage:[UIImage systemImageNamed:@"slider.horizontal.3"] forState:UIControlStateNormal];
    _controls.accessibilityLabel=@"App controls";
    [_controls addTarget:self action:@selector(controls) forControlEvents:UIControlEventTouchUpInside];
    UIImageSymbolConfiguration *style=[UIImageSymbolConfiguration configurationWithPointSize:18 weight:UIImageSymbolWeightMedium];
    for (UIButton *button in @[_home,_keyboardToggle,_controls]) {
        [button setPreferredSymbolConfiguration:style forImageInState:UIControlStateNormal];
        [_dock addSubview:button];
    }
    [_dock addSubview:_divider];
    [_dock addSubview:_typingDivider];
    for (UIView *view in @[_display,_status,_spinner,_dock]) [self.view addSubview:view];
    // Keep one framebuffer large enough for either orientation. Only the
    // active 320 x 480 or 480 x 320 viewport is read back on each frame.
    _surface=[[VMTouchHLESurface alloc] initWithWidth:480 height:480]; _display.surface=_surface;
    NSInteger saved=[NSUserDefaults.standardUserDefaults integerForKey:self.rotationKey];
    _displayTurns=(saved>0 && saved<4)?(NSUInteger)saved:0;
    [_surface setDisplayQuarterTurns:_displayTurns];
    __weak HLERunViewController *weakSelf=self;
    _surface.textInputChanged=^(BOOL enabled) {
        HLERunViewController *owner=weakSelf;
        if (!owner || owner->_finished || owner->_closing) return;
        // Moving to another field sends stop then start. Keep the native
        // responder in place and switch its traits without bouncing the dock.
        NSUInteger change=++owner->_focusChange;
        if (enabled) {
            owner->_wantsTextInput=YES;
            owner->_keyboardHiddenByUser=NO;
            [owner updateInputState];
        } else {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW,50*NSEC_PER_MSEC),dispatch_get_main_queue(), ^{
                HLERunViewController *run=weakSelf;
                if (!run || run->_focusChange!=change || run->_closing || run->_finished) return;
                run->_wantsTextInput=NO;
                run->_keyboardHiddenByUser=NO;
                [run updateInputState];
            });
        }
    };
    _surface.idleTimerChanged=^(BOOL enabled) {
        HLERunViewController *owner=weakSelf;
        if (!owner) return;
        owner->_wantsIdleTimerDisabled=!enabled;
        [owner updateIdleTimerState];
    };
    _surface.accelerationRequested=^{
        HLERunViewController *owner=weakSelf;
        if (!owner || owner->_finished || owner->_closing) return;
        if (!owner->_motion) {
            owner->_motion=[CMMotionManager new]; owner->_motion.accelerometerUpdateInterval=1.0/60.0;
        }
        [owner updateMotionState];
    };
    _link=[CADisplayLink displayLinkWithTarget:self selector:@selector(frame)];
    [_link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(inactive) name:UIApplicationWillResignActiveNotification object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(active) name:UIApplicationDidBecomeActiveNotification object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(keyboardFrameChanged:) name:UIKeyboardWillChangeFrameNotification object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(keyboardFrameChanged:) name:UIKeyboardWillHideNotification object:nil];
    _inactive=UIApplication.sharedApplication.applicationState!=UIApplicationStateActive;
    [_surface setGraphicsSuspended:_inactive];
    [self updateInputState];
    [self start];
}
- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    if (_wantsTextInput) [self updateInputState];
}
- (void)toggleKeyboard {
    if (!_display.inputEnabled || !_wantsTextInput) return;
    // Dismissing the host keyboard must not submit a form or discard focus.
    _keyboardHiddenByUser=!_keyboardHiddenByUser;
    [self updateInputState];
}
- (void)keyboardFrameChanged:(NSNotification *)note {
    if ([note.object isKindOfClass:UIScreen.class] && note.object!=self.view.window.screen) return;
    NSValue *end=note.userInfo[UIKeyboardFrameEndUserInfoKey];
    BOOL hide=[note.name isEqualToString:UIKeyboardWillHideNotification];
    CGRect next=(hide || !end) ? CGRectZero : end.CGRectValue;
    if (CGRectEqualToRect(_keyboardFrameOnScreen,next)) return;
    _keyboardFrameOnScreen=next;
    [self.view setNeedsLayout];
    NSTimeInterval duration=[note.userInfo[UIKeyboardAnimationDurationUserInfoKey] doubleValue];
    if (duration>0 && self.view.window && !_closing && !_finished) {
        UIViewAnimationOptions curve=[note.userInfo[UIKeyboardAnimationCurveUserInfoKey] unsignedIntegerValue]<<16;
        [UIView animateWithDuration:duration delay:0
            options:curve|UIViewAnimationOptionBeginFromCurrentState|UIViewAnimationOptionAllowUserInteraction
            animations:^{ [self.view layoutIfNeeded]; } completion:nil];
    }
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews]; CGRect safe=self.view.safeAreaLayoutGuide.layoutFrame;
    CGFloat aspect=_frameAspect>0?_frameAspect:2.0/3.0;
    BOOL sideways=(_displayTurns&1)!=0;
    if (sideways) aspect=1.0/aspect;
    BOOL single=_closing || _finished;
    BOOL typing=_wantsTextInput && _display.inputEnabled;
    CGRect keyboard=CGRectZero;
    if (typing && !_keyboardHiddenByUser && self.view.window && !CGRectIsEmpty(_keyboardFrameOnScreen))
        keyboard=[self.view convertRect:_keyboardFrameOnScreen fromCoordinateSpace:self.view.window.screen.coordinateSpace];
    safe=VMAppTypingArea(safe,keyboard);
    _home.enabled=!_closing || _forceAvailable || _finished;
    _controls.hidden=_divider.hidden=single;
    _keyboardToggle.hidden=_typingDivider.hidden=!typing;
    if (typing && _tiltPad && !_tiltPad.hidden) [_tiltPad centerTilt];
    _tiltPad.hidden=typing || single;
    VMAppLayout layout=VMLayoutAppControls(safe,aspect,_tiltPad && !_tiltPad.hidden,typing?3:(single?1:2));
    _dock.frame=layout.dock; _tiltPad.frame=layout.pad;
    CGFloat button=MIN(layout.dock.size.width,layout.dock.size.height);
    _home.frame=CGRectMake(0,0,button,button);
    _controls.frame=CGRectMake(layout.dock.size.width-button,layout.dock.size.height-button,button,button);
    CGFloat midX=CGRectGetMidX(_dock.bounds),midY=CGRectGetMidY(_dock.bounds);
    _keyboardToggle.frame=CGRectMake(midX-button/2,midY-button/2,button,button);
    CGFloat offset=typing?27:0;
    _divider.frame=layout.verticalDock?CGRectMake(midX-10,midY-offset-0.25,20,0.5):CGRectMake(midX-offset-0.25,midY-10,0.5,20);
    _typingDivider.frame=CGRectOffset(_divider.frame,layout.verticalDock?0:2*offset,layout.verticalDock?2*offset:0);
    CGRect displayRect=layout.screen;
    CGFloat width=displayRect.size.width,height=displayRect.size.height;
    // Set bounds and center independently. UIKit's point conversion then
    // gives the original guest coordinates at all four display angles.
    _display.bounds=CGRectMake(0,0,sideways?height:width,sideways?width:height);
    _display.center=CGPointMake(CGRectGetMidX(displayRect),CGRectGetMidY(displayRect));
    _display.transform=CGAffineTransformMakeRotation(_displayTurns*M_PI_2);
    CGRect labelRect=CGRectInset(displayRect,16,16);
    BOOL overlay=(_paused || _closing) && !_finished;
    if (overlay && labelRect.size.width>0 && labelRect.size.height>0) {
        CGSize fit=[_status sizeThatFits:CGSizeMake(MAX(1,labelRect.size.width-36),CGFLOAT_MAX)];
        CGFloat w=MIN(labelRect.size.width,ceil(fit.width)+36);
        CGFloat h=MIN(labelRect.size.height,ceil(fit.height)+20);
        labelRect=CGRectMake(CGRectGetMidX(displayRect)-w/2,CGRectGetMidY(displayRect)-h/2,w,h);
    }
    _status.backgroundColor=overlay?[UIColor.blackColor colorWithAlphaComponent:0.78]:UIColor.clearColor;
    _status.layer.cornerRadius=overlay?12:0;
    _status.clipsToBounds=YES;
    _status.frame=labelRect;
    _spinner.center=CGPointMake(CGRectGetMidX(displayRect),CGRectGetMidY(displayRect)-38);
    if (_failureView) {
        CGRect content=layout.content;
        _failureView.frame=content;
        CGFloat w=MIN(380,MAX(1,content.size.width-40));
        CGSize fit=[_failureStack systemLayoutSizeFittingSize:CGSizeMake(w,0)
            withHorizontalFittingPriority:UILayoutPriorityRequired verticalFittingPriority:UILayoutPriorityFittingSizeLevel];
        CGFloat h=ceil(fit.height);
        CGFloat y=MAX(12,(content.size.height-h)/2);
        _failureStack.frame=CGRectMake((content.size.width-w)/2,y,w,h);
        _failureView.contentSize=CGSizeMake(content.size.width,h+2*y);
    }
}
- (void)viewWillTransitionToSize:(CGSize)size withTransitionCoordinator:(id<UIViewControllerTransitionCoordinator>)coordinator {
    [super viewWillTransitionToSize:size withTransitionCoordinator:coordinator];
    _display.inputEnabled=NO;
    [_tiltPad centerTilt];
    [coordinator animateAlongsideTransition:^(__unused id<UIViewControllerTransitionCoordinatorContext> context) {
        [self.view setNeedsLayout];
        [self.view layoutIfNeeded];
    } completion:^(__unused id<UIViewControllerTransitionCoordinatorContext> context) {
        [self updateInputState];
    }];
}
- (void)rotateDisplay:(NSUInteger)turns {
    if (_closing || _finished) return;
    _display.inputEnabled=NO;
    [_tiltPad centerTilt];
    _displayTurns=turns%4;
    if (_displayTurns) [NSUserDefaults.standardUserDefaults setInteger:(NSInteger)_displayTurns forKey:self.rotationKey];
    else [NSUserDefaults.standardUserDefaults removeObjectForKey:self.rotationKey];
    [_surface setDisplayQuarterTurns:_displayTurns];
    [self.view setNeedsLayout];
    [self.view layoutIfNeeded];
    [self updateInputState];
}
- (void)start {
    _control=s5lbox_hle_control_create();
    s5lbox_hle_control_set_activity(_control,_paused,_inactive);
    _bridge=self.offline?nil:[[VMPackageBridge alloc] initWithTransport:self.transport instanceID:self.instanceID];
    _discovery=self.offline?nil:[[VMGuestApplications alloc] initWithTransport:self.transport instanceID:self.instanceID];
    VMPackageBridge *bridge=_bridge; VMTouchHLESurface *surface=_surface;
    VMGuestApplications *discovery=_discovery;
    const s5lbox_hle_control *control=_control;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        @autoreleasepool {
            NSError *error=nil; id<VMTouchHLEFileChannel> files=nil;
            VMTouchHLEOfflineFiles *offline=self.offline?[[VMTouchHLEOfflineFiles alloc] initWithInstanceID:self.instanceID error:&error]:nil;
            VMGuestApplication *app=nil;
            NSArray *applications=self.offline?[offline installedApplications:&error]:[discovery installedApplications:&error];
            for (VMGuestApplication *candidate in applications)
                if ([candidate.identifier isEqual:self.appIdentifier]) { app=candidate; break; }
            if (!app && !error) error=HLEError(@"This app is no longer installed in the guest.");
            if (app) dispatch_async(dispatch_get_main_queue(), ^{
                self.title=app.name; self->_display.accessibilityLabel=app.name;
            });
            VMUSBService *service=app && !self.offline?[bridge openLiveFilesForContainer:app.containerID error:&error]:nil;
            s5lbox_hle_outcome outcome={0}; int result=S5LBOX_HLE_ERROR;
            if (app && offline && [offline selectApplication:app error:&error]) files=offline;
            else if (service) files=[[VMTouchHLEFiles alloc] initWithService:service homeDirectory:app.homeDirectory bundleDirectory:app.bundleDirectory];
            if (files) {
                NSURL *support=[NSFileManager.defaultManager URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask].firstObject;
                NSURL *data=[[support URLByAppendingPathComponent:@"touchHLE"] URLByAppendingPathComponent:self.instanceID];
                if ([NSFileManager.defaultManager createDirectoryAtURL:data withIntermediateDirectories:YES attributes:nil error:&error]) {
                    NSString *resources=NSBundle.mainBundle.resourcePath;
                    s5lbox_hle_config config={0}; config.abi_version=1;
                    config.resource_directory=resources.fileSystemRepresentation; config.data_directory=data.fileSystemRepresentation;
                    s5lbox_hle_live_config live=files.configuration;
                    s5lbox_hle_presentation presentation=surface.viewportConfiguration;
                    result=s5lbox_hle_run_presented(&config,&live,&presentation,control,&outcome);
                    if (files.error) error=files.error;
                }
            }
            [surface finish]; [files close]; [service close];
            [offline close]; if (files.error) error=files.error;
            NSString *message=error.localizedDescription ?: [NSString stringWithUTF8String:outcome.message] ?: @"The app could not run.";
            dispatch_async(dispatch_get_main_queue(), ^{
                s5lbox_hle_control_release(control); self->_control=NULL; self->_finished=YES;
                [self->_link invalidate]; self->_link=nil; [self->_spinner stopAnimating];
                [self updateInputState];
                [self updateMotionState];
                [self.presentedViewController dismissViewControllerAnimated:NO completion:nil];
                if (!error && (self->_closing || result==S5LBOX_HLE_OK)) [self dismissViewControllerAnimated:YES completion:nil];
                else {
                    [self showFailure:message result:result error:error];
                }
            });
        }
    });
}
- (void)frame {
    UIInterfaceOrientation orientation=self.view.window.windowScene.interfaceOrientation;
    if (_frameAspect>0 && !_closing && !_finished && !_inactive && !_paused &&
        orientation!=UIInterfaceOrientationUnknown && orientation!=_lastOrientation) {
        // A portrait launch must preserve the orientation the guest requested
        // in its Info.plist. Subsequent host rotations are real device events.
        if (_lastOrientation!=UIInterfaceOrientationUnknown || orientation!=UIInterfaceOrientationPortrait) {
            s5lbox_hle_input_event event={0};
            event.kind=10; event.finger=(int64_t)orientation;
            [_surface enqueueInput:event];
        }
        _lastOrientation=orientation;
    }
    if (_wantsTextInput && _control && _display.inputEnabled)
        [_display applyKeyboard:s5lbox_hle_control_keyboard(_control)];
    CMAccelerometerData *sample=_motion.accelerometerData;
    if (sample && !_tiltPad && !_paused && !_inactive && !_closing && !_finished) {
        CMAcceleration a=sample.acceleration;
        float x=(float)a.x,y=(float)a.y;
        switch (self.view.window.windowScene.interfaceOrientation) {
            case UIInterfaceOrientationPortraitUpsideDown: x=-a.x; y=-a.y; break;
            case UIInterfaceOrientationLandscapeLeft: x=a.y; y=-a.x; break;
            case UIInterfaceOrientationLandscapeRight: x=-a.y; y=a.x; break;
            default: break;
        }
        [_surface setAccelerationX:x y:y z:(float)a.z];
    }
    uint32_t width=0,height=0;
    NSData *frame=[_surface takeFrameWithWidth:&width height:&height];
    if (!frame || !width || !height) return;
    CGFloat aspect=(CGFloat)width/height;
    if (aspect!=_frameAspect) {
        _frameAspect=aspect;
        [self.view setNeedsLayout];
        [self.view layoutIfNeeded];
    }
    [_display showFrame:frame width:width height:height]; if (!_closing && !_paused) _status.hidden=YES; [_spinner stopAnimating];
}
- (void)updateInputState {
    _display.inputEnabled=!(_paused||_inactive||_closing||_finished);
    BOOL keyboard=_display.inputEnabled && _wantsTextInput && !_keyboardHiddenByUser;
    if (keyboard) {
        if (_control) [_display applyKeyboard:s5lbox_hle_control_keyboard(_control)];
        if (!_display.isFirstResponder) [_display becomeFirstResponder];
    } else {
        [_display resignFirstResponder];
        _keyboardFrameOnScreen=CGRectZero;
    }
    if (_wantsTextInput) {
        NSString *symbol=_keyboardHiddenByUser?@"keyboard":@"keyboard.chevron.compact.down";
        UIImage *image=[UIImage systemImageNamed:symbol] ?: [UIImage systemImageNamed:@"chevron.down"];
        [_keyboardToggle setImage:image forState:UIControlStateNormal];
        _keyboardToggle.accessibilityLabel=_keyboardHiddenByUser?@"Show Keyboard":@"Hide Keyboard";
    }
    _link.paused=_paused||_inactive;
    [self updateMotionState];
    [self updateIdleTimerState];
    if (!_closing && !_finished) {
        _status.text=_paused?@"Paused":@"Opening app…";
        _status.hidden=!_paused && _surface.frameCount>0;
    }
    [self.view setNeedsLayout];
}
- (void)updateIdleTimerState {
    BOOL hold=_wantsIdleTimerDisabled && !(_paused||_inactive||_closing||_finished);
    UIApplication *application=UIApplication.sharedApplication;
    if (hold && !_holdsIdleTimer) {
        _previousIdleTimerDisabled=application.idleTimerDisabled;
        application.idleTimerDisabled=YES;
        _holdsIdleTimer=YES;
    } else if (!hold && _holdsIdleTimer) {
        application.idleTimerDisabled=_previousIdleTimerDisabled;
        _holdsIdleTimer=NO;
    }
}
- (void)updateMotionState {
    BOOL enabled=!(_paused||_inactive||_closing||_finished);
    if (_tiltPad) {
        _tiltPad.enabled=enabled;
        _tiltPad.hidden=_closing||_finished;
        if (!enabled) [_tiltPad centerTilt];
        enabled=NO;
    }
    if (!_motion) return;
    if (enabled && _motion.accelerometerAvailable && !_motion.accelerometerActive) [_motion startAccelerometerUpdates];
    else if (!enabled && _motion.accelerometerActive) [_motion stopAccelerometerUpdates];
}
- (void)inactive {
    _inactive=YES; [self updateInputState];
    if (_control) s5lbox_hle_control_set_activity(_control,_paused,_inactive);
    [_surface setGraphicsSuspended:YES];
}
- (void)active {
    [_surface setGraphicsSuspended:_paused];
    _inactive=NO; [self updateInputState];
    if (_control) s5lbox_hle_control_set_activity(_control,_paused,_inactive);
}
- (void)home {
    if (_finished) { [self dismissViewControllerAnimated:YES completion:nil]; return; }
    if (_forceAvailable) { if (_control) s5lbox_hle_control_stop(_control); _bridge.canceled=YES; _discovery.canceled=YES; return; }
    if (_closing) return;
    _closing=YES; _paused=NO; [_surface setGraphicsSuspended:_inactive];
    if (_control) s5lbox_hle_control_set_activity(_control,_paused,_inactive);
    [self updateInputState];
    s5lbox_hle_input_event event={0}; event.kind=8; [_surface enqueueInput:event];
    _status.text=@"Closing app…"; _status.textColor=UIColor.whiteColor; _status.hidden=NO;
    [_display resignFirstResponder];
    __weak HLERunViewController *weakSelf=self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,5*NSEC_PER_SEC),dispatch_get_main_queue(), ^{
        HLERunViewController *owner=weakSelf; if (!owner || owner->_finished) return;
        owner->_forceAvailable=YES;
        owner->_home.accessibilityLabel=@"Force Close";
        owner->_home.accessibilityHint=@"Unsaved changes may be lost.";
        [owner->_home setImage:[UIImage systemImageNamed:@"xmark"] forState:UIControlStateNormal];
        owner->_home.tintColor=UIColor.systemRedColor;
        owner->_status.text=@"Still closing…\nTap × to force close. Unsaved changes may be lost.";
        [owner.view setNeedsLayout];
    });
}
- (void)showFailure:(NSString *)details result:(int)result error:(NSError *)error {
    _failureDetails=details.length?[details copy]:@"No additional details are available.";
    _display.hidden=_status.hidden=YES;
    _forceAvailable=NO;
    [self configureHomeButton];

    NSString *name=self.title.length?self.title:@"The app";
    UILabel *heading=[UILabel new], *reason=[UILabel new];
    heading.font=[UIFont preferredFontForTextStyle:UIFontTextStyleTitle2];
    heading.accessibilityTraits|=UIAccessibilityTraitHeader;
    heading.text=_frameAspect>0?[name stringByAppendingString:@" stopped"]:
        [@"Couldn’t open " stringByAppendingString:name];
    reason.font=[UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    reason.textColor=UIColor.secondaryLabelColor;
    if (error && details.length && details.length<=160) {
        reason.text=details;
    } else if (result==S5LBOX_HLE_BUSY) {
        reason.text=@"Another app is running. Close it and try again.";
    } else if ([_failureDetails localizedCaseInsensitiveContainsString:@"unimplemented"] ||
               [_failureDetails localizedCaseInsensitiveContainsString:@"not yet implemented"]) {
        reason.text=@"This app uses a feature touchHLE doesn’t support yet.";
    } else if (error) {
        reason.text=@"There was a problem accessing the app’s files.";
    } else {
        reason.text=@"touchHLE encountered an unexpected error.";
    }
    for (UILabel *label in @[heading,reason]) {
        label.adjustsFontForContentSizeCategory=YES;
        label.textAlignment=NSTextAlignmentCenter;
        label.numberOfLines=0;
    }
    _failureStack=[[UIStackView alloc] initWithArrangedSubviews:@[heading,reason]];
    _failureStack.axis=UILayoutConstraintAxisVertical;
    _failureStack.spacing=10;
    [_failureStack setCustomSpacing:16 afterView:reason];
    if (!self.offline) [self addFailureAction:@"Try iPhone OS" selector:@selector(tryNative) style:UIFontTextStyleHeadline];
    [self addFailureAction:@"Show Details" selector:@selector(showDetails) style:UIFontTextStyleBody];
    _failureView=[UIScrollView new];
    _failureView.contentInsetAdjustmentBehavior=UIScrollViewContentInsetAdjustmentNever;
    [_failureView addSubview:_failureStack];
    [self.view addSubview:_failureView];
    [self.view setNeedsLayout];
    UIAccessibilityPostNotification(UIAccessibilityScreenChangedNotification,heading);
}
- (void)addFailureAction:(NSString *)title selector:(SEL)selector style:(UIFontTextStyle)style {
    UIButton *button=[UIButton buttonWithType:UIButtonTypeSystem];
    [button setTitle:title forState:UIControlStateNormal];
    button.titleLabel.font=[UIFont preferredFontForTextStyle:style];
    button.titleLabel.adjustsFontForContentSizeCategory=YES;
    [button.heightAnchor constraintGreaterThanOrEqualToConstant:44].active=YES;
    [button addTarget:self action:selector forControlEvents:UIControlEventTouchUpInside];
    [_failureStack addArrangedSubview:button];
}
- (void)showDetails {
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"Details"
        message:_failureDetails preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"Done" style:UIAlertActionStyleCancel handler:nil]];
    [self presentViewController:alert animated:YES completion:nil];
}
- (void)tryNative {
    if (!_finished) return;
    VMTouchHLECoordinator *coordinator=self.coordinator; NSString *identifier=self.appIdentifier;
    [self dismissViewControllerAnimated:YES completion:^{ [coordinator nativeIdentifier:identifier]; }];
}
- (void)toggleTiltPad {
    if (_closing || _finished) return;
    if (_tiltPad) {
        _tiltPad.restingDegrees=0;
        [_tiltPad centerTilt];
        [_tiltPad removeFromSuperview];
        _tiltPad=nil;
    } else {
        _tiltPad=[[HLETiltPad alloc] initWithFrame:CGRectZero];
        _tiltPad.surface=_surface;
        NSInteger angle=[NSUserDefaults.standardUserDefaults integerForKey:self.tiltAngleKey];
        if ([self.tiltAngles containsObject:@(angle)]) _tiltPad.restingDegrees=angle;
        [_tiltPad centerTilt];
        [self.view addSubview:_tiltPad];
    }
    [self updateMotionState];
    [self.view setNeedsLayout];
}
- (void)presentControlsSheet:(UIAlertController *)sheet {
    UIPopoverPresentationController *popover=sheet.popoverPresentationController;
    popover.sourceView=_controls; popover.sourceRect=_controls.bounds;
    [self presentViewController:sheet animated:YES completion:nil];
}
- (void)chooseRestingAngle {
    if (!_tiltPad || _closing || _finished) return;
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Resting Angle"
        message:@"The pad returns to this angle when you lift your finger."
        preferredStyle:UIAlertControllerStyleActionSheet];
    for (NSNumber *choice in self.tiltAngles) {
        NSInteger degrees=choice.integerValue;
        NSString *title=degrees==0?@"Flat (0°)":degrees==90?@"Upright (90°)":
            [NSString stringWithFormat:@"%ld°",(long)degrees];
        UIAlertAction *item=[UIAlertAction actionWithTitle:title style:UIAlertActionStyleDefault
            handler:^(__unused UIAlertAction *action) {
                if (self->_closing || self->_finished) return;
                if (degrees) [NSUserDefaults.standardUserDefaults setInteger:degrees forKey:self.tiltAngleKey];
                else [NSUserDefaults.standardUserDefaults removeObjectForKey:self.tiltAngleKey];
                self->_tiltPad.restingDegrees=degrees;
                [self->_tiltPad centerTilt];
            }];
        if (_tiltPad.restingDegrees==degrees) item.enabled=NO;
        [sheet addAction:item];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [self presentControlsSheet:sheet];
}
- (void)applyControl:(HLEControlAction)action {
    if (_closing || _finished) return;
    switch (action) {
        case HLETurnLeft: [self rotateDisplay:_displayTurns+3]; break;
        case HLETurnRight: [self rotateDisplay:_displayTurns+1]; break;
        case HLEResetTurn: [self rotateDisplay:0]; break;
        case HLEMotion: [self toggleTiltPad]; break;
        case HLEAngle: [self chooseRestingAngle]; break;
        case HLEPause:
            _paused=!_paused; [self updateInputState];
            if (_control) s5lbox_hle_control_set_activity(_control,_paused,_inactive);
            [_surface setGraphicsSuspended:_paused||_inactive];
            break;
    }
}
- (void)controls {
    if (_closing || _finished || self.presentedViewController) return;
    HLEControlsPanel *panel=[HLEControlsPanel new];
    panel.modalPresentationStyle=UIModalPresentationPopover;
    panel.turns=_displayTurns; panel.paused=_paused;
    panel.hasMotion=_motion!=nil; panel.hasPad=_tiltPad!=nil;
    panel.angle=_tiltPad.restingDegrees;
    __weak HLERunViewController *runner=self;
    panel.selection=^(HLEControlAction action) { [runner applyControl:action]; };
    UIPopoverPresentationController *popover=panel.popoverPresentationController;
    popover.delegate=panel;
    popover.sourceView=_controls; popover.sourceRect=_controls.bounds;
    popover.permittedArrowDirections=UIPopoverArrowDirectionDown|UIPopoverArrowDirectionRight;
    [panel loadViewIfNeeded];
    [self presentViewController:panel animated:YES completion:nil];
}
- (void)dealloc {
    if (_holdsIdleTimer) UIApplication.sharedApplication.idleTimerDisabled=_previousIdleTimerDisabled;
    [_motion stopAccelerometerUpdates]; [NSNotificationCenter.defaultCenter removeObserver:self]; [_link invalidate];
}
@end

@implementation VMTouchHLECoordinator {
    VMUSBTransport *_transport;
    NSString *_instanceID;
    __weak UIViewController *_presenter;
    NSData *_session;
    dispatch_queue_t _queue;
    BOOL _busy,_armed,_canRoute;
    NSTimeInterval _next;
}
static NSMapTable<NSString *,VMTouchHLECoordinator *> *HLECoordinators;
+ (instancetype)forInstance:(NSString *)identifier { return [HLECoordinators objectForKey:identifier]; }
- (instancetype)initWithTransport:(VMUSBTransport *)transport instanceID:(NSString *)identifier presenter:(UIViewController *)presenter {
    self=[super init]; if (self) {
        _transport=transport; _instanceID=[identifier copy]; _presenter=presenter;
        uuid_t bytes; [NSUUID.UUID getUUIDBytes:bytes]; _session=[NSData dataWithBytes:bytes length:16];
        _queue=dispatch_queue_create("com.j0shua.s5lbox.app-routing",DISPATCH_QUEUE_SERIAL);
        if (!HLECoordinators) HLECoordinators=[NSMapTable strongToWeakObjectsMapTable];
        [HLECoordinators setObject:self forKey:identifier];
    } return self;
}
- (NSData *)exchange:(NSData *)request error:(NSError **)error {
    if (self.invalidated) { if (error) *error=HLEError(@"The machine session has ended."); return nil; }
    VMPackageBridge *bridge=[[VMPackageBridge alloc] initWithTransport:_transport instanceID:_instanceID];
    self.activeBridge=bridge;
    if (self.invalidated) bridge.canceled=YES;
    NSData *reply=[bridge exchangeAppRoute:request error:error]; self.activeBridge=nil;
    if (!reply && error && !*error) *error=HLEError(@"The guest app service did not respond.");
    if (reply) {
        const uint8_t *p=reply.bytes;
        unsigned length=((unsigned)p[16]<<8)|p[17];
        if (p[4]||p[5]||p[6]||p[7]||reply.length!=18+length) {
            if (error) *error=HLEError(!p[4]&&!p[5]&&!p[6]&&p[7]==EACCES ?
                @"Unlock iPhone OS, then open the app from its icon." :
                @"The guest could not complete the app request. Return to iPhone OS and try again.");
            return nil;
        }
    }
    return reply;
}
- (void)tick:(BOOL)canRoute guestAwake:(BOOL)guestAwake {
    _canRoute=canRoute && guestAwake;
    // Sleeping guests cannot tap icons. Do not wake one just to renew or
    // disarm a routing lease; it expires on its own, and refreshes on wake.
    if (!guestAwake) return;
    NSTimeInterval now=NSProcessInfo.processInfo.systemUptime;
    if (self.invalidated || _busy || now<_next) return;
    NSArray *choices=canRoute?HLEChoices(_instanceID):@[];
    if (!choices.count && !_armed) return;
    _busy=YES; _next=now+1;
    NSData *request=HLERouteRequest(1,_session,0,choices);
    dispatch_async(_queue, ^{
        NSError *error=nil; NSData *reply=[self exchange:request error:&error];
        uint64_t ticket=0; NSString *identifier=nil;
        if (reply) {
            const uint8_t *p=reply.bytes;
            for (unsigned i=0;i<8;i++) ticket=(ticket<<8)|p[8+i];
            if (ticket) identifier=[[NSString alloc] initWithBytes:p+18 length:reply.length-18 encoding:NSUTF8StringEncoding];
        }
        if (ticket) {
            NSData *ack=[self exchange:HLERouteRequest(2,self->_session,ticket,@[]) error:&error];
            if (!ack) identifier=nil; // Unknown acknowledgement is not permission to run twice.
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            self->_busy=NO; self->_armed=reply && choices.count>0;
            if (!reply) self->_next=NSProcessInfo.processInfo.systemUptime+3;
            if (identifier.length && self->_canRoute && !self.invalidated)
                [self openIdentifier:identifier name:identifier];
        });
    });
}
- (void)openIdentifier:(NSString *)identifier name:(NSString *)name {
    UIViewController *presenter=_presenter;
    if (self.invalidated || !presenter.viewIfLoaded.window || presenter.presentedViewController) return;
    HLERunViewController *run=[HLERunViewController new];
    run.appIdentifier=identifier; run.appName=name; run.transport=_transport; run.instanceID=_instanceID; run.coordinator=self;
    run.modalPresentationStyle=UIModalPresentationFullScreen;
    [presenter presentViewController:run animated:YES completion:nil];
}
- (void)showError:(NSError *)error {
    UIViewController *presenter=_presenter; if (!presenter.viewIfLoaded.window || presenter.presentedViewController || self.invalidated) return;
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"Could not open app"
        message:error.localizedDescription preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleCancel handler:nil]];
    [presenter presentViewController:alert animated:YES completion:nil];
}
- (void)nativeIdentifier:(NSString *)identifier {
    _busy=YES; NSArray *choices=HLEChoices(_instanceID);
    dispatch_async(_queue, ^{
        NSError *error=nil;
        if ([self exchange:HLERouteRequest(1,self->_session,0,choices) error:&error])
            [self exchange:HLERouteRequest(3,self->_session,0,@[identifier]) error:&error];
        dispatch_async(dispatch_get_main_queue(), ^{ self->_busy=NO; if (error) [self showError:error]; });
    });
}
- (void)setIdentifier:(NSString *)identifier usesHLE:(BOOL)enabled completion:(void (^)(NSError *))completion {
    NSMutableArray *choices=[HLEChoices(_instanceID) mutableCopy]; [choices removeObject:identifier];
    if (enabled) [choices addObject:identifier];
    if (choices.count>128) { completion(HLEError(@"Up to 128 apps can use touchHLE in one machine.")); return; }
    if (!enabled) {
        // Recovery must remain available even if the guest helper is offline.
        [NSUserDefaults.standardUserDefaults setObject:choices forKey:HLEChoiceKey(_instanceID)];
        _armed=YES; _next=0; completion(nil); return;
    }
    _busy=YES;
    dispatch_async(_queue, ^{
        NSError *error=nil;
        [self exchange:HLERouteRequest(1,self->_session,0,choices) error:&error];
        dispatch_async(dispatch_get_main_queue(), ^{
            self->_busy=NO;
            if (!error && !self.invalidated) {
                [NSUserDefaults.standardUserDefaults setObject:choices forKey:HLEChoiceKey(self->_instanceID)];
                self->_armed=choices.count>0;
            }
            completion(error);
        });
    });
}
- (void)invalidate { self.invalidated=YES; self.activeBridge.canceled=YES; }
@end

@implementation VMTouchHLEAppsViewController {
    VMUSBTransport *_transport;
    NSString *_instanceID;
    VMGuestApplications *_discovery;
    VMPackageBridge *_setup;
    NSArray<VMGuestApplication *> *_apps;
    NSString *_pendingSelection;
    BOOL _busy,_connecting;
    UILabel *_message;
}
- (instancetype)initWithTransport:(VMUSBTransport *)transport instanceID:(NSString *)identifier {
    self=[super initWithStyle:UITableViewStyleInsetGrouped];
    if (self) { _transport=transport; _instanceID=[identifier copy]; }
    return self;
}
- (void)viewDidLoad {
    [super viewDidLoad]; self.title=@"touchHLE";
    self.navigationItem.largeTitleDisplayMode=UINavigationItemLargeTitleDisplayModeNever;
    self.navigationItem.rightBarButtonItem=[[UIBarButtonItem alloc] initWithTitle:@"Set Up" style:UIBarButtonItemStylePlain target:self action:@selector(setup)];
    self.refreshControl=[UIRefreshControl new]; [self.refreshControl addTarget:self action:@selector(refresh) forControlEvents:UIControlEventValueChanged];
    self.tableView.rowHeight=UITableViewAutomaticDimension; self.tableView.estimatedRowHeight=60;
    _message=[UILabel new]; _message.textAlignment=NSTextAlignmentCenter; _message.numberOfLines=0;
    _message.font=[UIFont preferredFontForTextStyle:UIFontTextStyleBody]; _message.adjustsFontForContentSizeCategory=YES;
    [self refresh];
}
- (void)message:(NSString *)text {
    _message.text=text; self.tableView.backgroundView=text.length?_message:nil;
}
- (void)viewWillDisappear:(BOOL)animated {
    [super viewWillDisappear:animated];
    if (self.isMovingFromParentViewController || self.navigationController.isBeingDismissed)
        _discovery.canceled=YES;
}
- (void)refresh {
    if (_busy) return; _busy=YES; _connecting=YES;
    [self message:_apps.count?nil:@"Connecting to iPhone OS…"];
    _discovery=[[VMGuestApplications alloc] initWithTransport:_transport instanceID:_instanceID];
    VMGuestApplications *discovery=_discovery;
    __weak VMTouchHLEAppsViewController *weakSelf=self;
    __weak VMGuestApplications *weakDiscovery=discovery;
    discovery.progress=^(VMGuestApplicationsStage stage) {
        dispatch_async(dispatch_get_main_queue(), ^{
            VMTouchHLEAppsViewController *owner=weakSelf;
            if (!owner || owner->_discovery!=weakDiscovery || weakDiscovery.canceled || !owner->_busy) return;
            owner->_connecting=stage==VMGuestApplicationsConnecting;
            [owner message:owner->_apps.count?nil:owner->_connecting?
                @"Connecting to iPhone OS…":@"Loading installed apps…"];
        });
    };
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,8*NSEC_PER_SEC),dispatch_get_main_queue(), ^{
        VMTouchHLEAppsViewController *owner=weakSelf;
        if (owner && owner->_discovery==discovery && !discovery.canceled &&
            owner->_busy && owner->_connecting && !owner->_apps.count)
            [owner message:@"Waiting for iPhone OS…\nLet the guest finish booting and unlock it."];
    });
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSError *error=nil; NSArray *apps=[discovery installedApplications:&error];
        dispatch_async(dispatch_get_main_queue(), ^{
            self->_busy=NO; [self.refreshControl endRefreshing];
            self->_apps=apps?:@[];
            [self.tableView reloadData];
            [self message:error.localizedDescription ?: (apps.count?nil:@"Install an app in this guest to open it here.")];
        });
    });
}
- (NSInteger)tableView:(UITableView *)table numberOfRowsInSection:(NSInteger)section { (void)table; (void)section; return _apps.count; }
- (UITableViewCell *)tableView:(UITableView *)table cellForRowAtIndexPath:(NSIndexPath *)path {
    UITableViewCell *cell=[table dequeueReusableCellWithIdentifier:@"app"];
    if (!cell) cell=[[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:@"app"];
    VMGuestApplication *app=_apps[path.row]; cell.textLabel.text=app.name;
    cell.detailTextLabel.text=[HLEChoices(_instanceID) containsObject:app.identifier]?@"Opens with touchHLE":@"Opens in iPhone OS";
    cell.textLabel.font=[UIFont preferredFontForTextStyle:UIFontTextStyleBody]; cell.textLabel.adjustsFontForContentSizeCategory=YES;
    cell.detailTextLabel.font=[UIFont preferredFontForTextStyle:UIFontTextStyleCaption1]; cell.detailTextLabel.adjustsFontForContentSizeCategory=YES;
    cell.accessoryType=UITableViewCellAccessoryDisclosureIndicator; return cell;
}
- (void)tableView:(UITableView *)table didSelectRowAtIndexPath:(NSIndexPath *)path {
    [table deselectRowAtIndexPath:path animated:YES]; if (_busy) return;
    VMGuestApplication *app=_apps[path.row];
    VMTouchHLECoordinator *coordinator=[VMTouchHLECoordinator forInstance:_instanceID];
    if (!coordinator) return;
    BOOL usesHLE=[HLEChoices(_instanceID) containsObject:app.identifier];
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:app.name
        message:@"Choose how this app opens from its iPhone OS icon." preferredStyle:UIAlertControllerStyleActionSheet];
    [sheet addAction:[UIAlertAction actionWithTitle:usesHLE?@"Use iPhone OS":@"Use touchHLE"
        style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) {
        self->_busy=YES;
        [coordinator setIdentifier:app.identifier usesHLE:!usesHLE completion:^(NSError *error) {
            self->_busy=NO; [self.tableView reloadData];
            if (error) {
                UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"Guest support needed"
                    message:@"Install guest support and respring iPhone OS. Your app choice will be applied automatically."
                    preferredStyle:UIAlertControllerStyleAlert];
                [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
                [alert addAction:[UIAlertAction actionWithTitle:@"Set Up" style:UIAlertActionStyleDefault
                    handler:^(__unused UIAlertAction *a) { self->_pendingSelection=app.identifier; [self installSupport]; }]];
                [self presentViewController:alert animated:YES completion:nil];
            }
        }];
    }]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Open with touchHLE" style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) {
        UIViewController *presenter=self.navigationController.presentingViewController;
        [presenter dismissViewControllerAnimated:YES completion:^{ [coordinator openIdentifier:app.identifier name:app.name]; }];
    }]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.sourceView=[table cellForRowAtIndexPath:path];
    sheet.popoverPresentationController.sourceRect=[table cellForRowAtIndexPath:path].bounds;
    [self presentViewController:sheet animated:YES completion:nil];
}
- (void)setup {
    if (_busy) return;
    _pendingSelection=nil;
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"Set up touchHLE?"
        message:@"Install guest support and respring iPhone OS. Close guest apps first."
        preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Set Up" style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) { [self installSupport]; }]];
    [self presentViewController:alert animated:YES completion:nil];
}
- (void)installSupport {
    if (_busy) return;
    _apps=@[]; [self.tableView reloadData];
    _busy=YES; self.navigationItem.hidesBackButton=YES; self.navigationController.modalInPresentation=YES;
    self.navigationItem.rightBarButtonItem.enabled=NO; [self message:@"Setting up touchHLE…"];
    _setup=[[VMPackageBridge alloc] initWithTransport:_transport instanceID:_instanceID];
    VMPackageBridge *setup=_setup;
    NSString *selection=_pendingSelection; _pendingSelection=nil;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSError *error=nil; NSData *status=[setup status:&error];
        NSURL *package=[NSBundle.mainBundle URLForResource:@"s5lbox-hle-launch" withExtension:@"deb"];
        if (status && package) status=[setup install:@[package] status:status error:&error];
        else if (status) error=[NSError errorWithDomain:@"S5LBox.HLE" code:1 userInfo:@{NSLocalizedDescriptionKey:@"The guest launch package is missing from this build."}];
        BOOL okay=status && !error;
        if (okay && setup.finishAction) okay=[setup performFinish:status error:&error];
        if (okay) {
            dispatch_async(dispatch_get_main_queue(), ^{ [self message:@"Waiting for iPhone OS…"]; });
            // A successful package install is not a ready SpringBoard hook.
            // Probe its authenticated handshake through the respring, with a
            // fresh empty session so an old ticket cannot be replayed.
            uuid_t bytes; [NSUUID.UUID getUUIDBytes:bytes];
            NSData *session=[NSData dataWithBytes:bytes length:16];
            NSData *probe=HLERouteRequest(1,session,0,@[]);
            NSTimeInterval deadline=NSProcessInfo.processInfo.systemUptime+45;
            okay=NO;
            while (!setup.canceled && NSProcessInfo.processInfo.systemUptime<deadline) {
                error=nil; NSData *reply=[setup exchangeAppRoute:probe error:&error];
                const uint8_t *p=reply.bytes;
                if (reply.length==18 && !p[4]&&!p[5]&&!p[6]&&!p[7]) { okay=YES; error=nil; break; }
                [NSThread sleepForTimeInterval:1];
            }
            if (!okay) error=HLEError(@"Guest support is installed, but iPhone OS has not reconnected. Let it finish the respring, then try again.");
        }
        dispatch_async(dispatch_get_main_queue(), ^{
            if (okay && selection.length) {
                [self message:@"Updating app preference…"];
                VMTouchHLECoordinator *coordinator=[VMTouchHLECoordinator forInstance:self->_instanceID];
                if (coordinator) {
                    [coordinator setIdentifier:selection usesHLE:YES completion:^(NSError *choiceError) {
                        [self finishSetup:choiceError];
                    }];
                } else [self finishSetup:HLEError(@"The machine session has ended.")];
            } else [self finishSetup:okay?nil:error];
        });
    });
}
- (void)finishSetup:(NSError *)error {
    _busy=NO; self.navigationItem.hidesBackButton=NO; self.navigationController.modalInPresentation=NO;
    self.navigationItem.rightBarButtonItem.enabled=YES;
    if (error) [self message:error.localizedDescription];
    else [self refresh];
}
- (void)dealloc { _discovery.canceled=YES; _setup.canceled=YES; }
@end

@interface HLELauncherCell : UICollectionViewCell
@property(nonatomic,strong) UIImageView *artwork;
@property(nonatomic,strong) UILabel *name;
@end
@implementation HLELauncherCell
- (instancetype)initWithFrame:(CGRect)frame {
    self=[super initWithFrame:frame]; if (!self) return nil;
    _artwork=[UIImageView new]; _artwork.contentMode=UIViewContentModeScaleAspectFit;
    _artwork.layer.cornerRadius=15; _artwork.clipsToBounds=YES;
    _name=[UILabel new]; _name.font=[UIFont preferredFontForTextStyle:UIFontTextStyleCaption1];
    _name.adjustsFontForContentSizeCategory=YES; _name.numberOfLines=2; _name.textAlignment=NSTextAlignmentCenter;
    [self.contentView addSubview:_artwork]; [self.contentView addSubview:_name];
    self.isAccessibilityElement=YES; self.accessibilityTraits=UIAccessibilityTraitButton; return self;
}
- (void)layoutSubviews {
    [super layoutSubviews]; CGFloat width=self.contentView.bounds.size.width;
    _artwork.frame=CGRectMake((width-64)/2,0,64,64);
    _name.frame=CGRectMake(0,72,width,self.contentView.bounds.size.height-72);
}
- (void)setHighlighted:(BOOL)highlighted { [super setHighlighted:highlighted]; self.contentView.alpha=highlighted?0.55:1; }
@end
@interface VMTouchHLEOfflineAppsViewController () <UISearchResultsUpdating,UICollectionViewDataSource,UICollectionViewDelegateFlowLayout>
@end
@implementation VMTouchHLEOfflineAppsViewController {
    NSString *_instanceID,*_machineName,*_message,*_loadingMessage;
    NSArray<VMGuestApplication *> *_apps,*_visibleApps;
    NSDictionary<NSString *,UIImage *> *_icons;
    UISearchController *_search;
    UILabel *_emptyLabel;
    UIButton *_machineButton;
    UIActivityIndicatorView *_loadingIndicator;
    UICollectionView *_collection;
    CGFloat _layoutWidth;
    BOOL _loading, _returningFromApp;
}
- (void)viewDidLoad {
    [super viewDidLoad]; self.title=@"Apps";
    UICollectionViewFlowLayout *layout=[UICollectionViewFlowLayout new];
    layout.minimumInteritemSpacing=12; layout.minimumLineSpacing=20; layout.sectionInset=UIEdgeInsetsMake(24,20,24,20);
    _collection=[[UICollectionView alloc] initWithFrame:self.view.bounds collectionViewLayout:layout];
    _collection.autoresizingMask=UIViewAutoresizingFlexibleWidth|UIViewAutoresizingFlexibleHeight;
    _collection.backgroundColor=UIColor.systemBackgroundColor; _collection.alwaysBounceVertical=YES;
    _collection.dataSource=self; _collection.delegate=self; _collection.accessibilityIdentifier=@"s5lbox.offline.apps";
    [_collection registerClass:HLELauncherCell.class forCellWithReuseIdentifier:@"App"];
    [self.view addSubview:_collection];
    self.navigationItem.leftBarButtonItem=[[UIBarButtonItem alloc] initWithTitle:@"Profiles" style:UIBarButtonItemStylePlain target:self action:@selector(chooseMachine)];
    UIBarButtonItem *add=[[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemAdd target:self action:@selector(openLibrary)];
    add.accessibilityLabel=@"Import apps";
    self.navigationItem.rightBarButtonItems=@[add,[[UIBarButtonItem alloc] initWithTitle:@"Store" style:UIBarButtonItemStylePlain target:self action:@selector(openStore)]];
    _search=[[UISearchController alloc] initWithSearchResultsController:nil];
    _search.obscuresBackgroundDuringPresentation=NO; _search.searchResultsUpdater=self;
    _search.searchBar.placeholder=@"Search apps"; self.navigationItem.searchController=_search;
    self.definesPresentationContext=YES;
    _collection.refreshControl=[UIRefreshControl new]; [_collection.refreshControl addTarget:self action:@selector(refreshApps) forControlEvents:UIControlEventValueChanged];
    _emptyLabel=[UILabel new]; _emptyLabel.font=[UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    _emptyLabel.adjustsFontForContentSizeCategory=YES; _emptyLabel.numberOfLines=0;
    _emptyLabel.textAlignment=NSTextAlignmentCenter; _emptyLabel.textColor=UIColor.secondaryLabelColor;
    _machineButton=[UIButton buttonWithType:UIButtonTypeSystem]; [_machineButton setTitle:@"Open Machine" forState:UIControlStateNormal];
    _machineButton.titleLabel.font=[UIFont preferredFontForTextStyle:UIFontTextStyleHeadline];
    [_machineButton addTarget:self action:@selector(showMachine) forControlEvents:UIControlEventTouchUpInside];
    _loadingIndicator=[[UIActivityIndicatorView alloc] initWithActivityIndicatorStyle:UIActivityIndicatorViewStyleMedium];
    UIStackView *stack=[[UIStackView alloc] initWithArrangedSubviews:@[_loadingIndicator,_emptyLabel,_machineButton]];
    stack.axis=UILayoutConstraintAxisVertical; stack.spacing=16; stack.alignment=UIStackViewAlignmentCenter;
    UIView *background=[UIView new]; [background addSubview:stack]; stack.translatesAutoresizingMaskIntoConstraints=NO;
    [NSLayoutConstraint activateConstraints:@[[stack.centerYAnchor constraintEqualToAnchor:background.centerYAnchor],
        [stack.leadingAnchor constraintEqualToAnchor:background.leadingAnchor constant:28],
        [stack.trailingAnchor constraintEqualToAnchor:background.trailingAnchor constant:-28],
        [_machineButton.heightAnchor constraintGreaterThanOrEqualToConstant:44]]];
    _collection.backgroundView=background;
}
- (void)viewWillAppear:(BOOL)animated {
    [super viewWillAppear:animated];
    // Offline apps have write access only to their own data.
    // Keep the grid, search query and scroll position when the player closes.
    if (_returningFromApp) {
        _returningFromApp=NO;
        return;
    }
    [self refreshApps];
}
- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    if (_layoutWidth!=_collection.bounds.size.width) { _layoutWidth=_collection.bounds.size.width; [_collection.collectionViewLayout invalidateLayout]; }
}
- (void)traitCollectionDidChange:(UITraitCollection *)previous {
    [super traitCollectionDidChange:previous];
    if (![previous.preferredContentSizeCategory isEqual:self.traitCollection.preferredContentSizeCategory]) [_collection.collectionViewLayout invalidateLayout];
}
- (void)chooseMachine {
    if (_loading) return;
    UIAlertController *sheet=[UIAlertController alertControllerWithTitle:@"Machine profile" message:nil preferredStyle:UIAlertControllerStyleActionSheet];
    VMInstanceStore *store=VMInstanceStore.sharedStore;
    for (NSUInteger i=0;i<store.count;i++) {
        NSDictionary *row=[store instanceAtIndex:i]; NSString *identifier=row[@"id"];
        [sheet addAction:[UIAlertAction actionWithTitle:row[@"name"] style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) {
            self->_instanceID=identifier; [NSUserDefaults.standardUserDefaults setObject:identifier forKey:@"OfflineAppsMachine"];
            [self refreshApps];
        }]];
    }
    [sheet addAction:[UIAlertAction actionWithTitle:@"New Profile…" style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) { [self createProfile]; }]];
    [sheet addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    sheet.popoverPresentationController.barButtonItem=self.navigationItem.leftBarButtonItem;
    [self presentViewController:sheet animated:YES completion:nil];
}
- (void)showMachine {
    if (!_instanceID) { [self createProfile]; return; }
    if (self.openMachine) self.openMachine(_instanceID);
}
- (void)createProfile {
    [VMFirmwareLibraryViewController chooseFirmwareFrom:self anchor:self.navigationItem.leftBarButtonItem
        completion:^(NSDictionary *firmware) { [self createProfileWithFirmware:firmware]; }];
}
- (void)createProfileWithFirmware:(NSDictionary *)firmware {
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:@"New Profile" message:nil preferredStyle:UIAlertControllerStyleAlert];
    NSString *defaultName=firmware[@"name"] ?: @"iPhone OS 3.1.3";
    [alert addTextFieldWithConfigurationHandler:^(UITextField *field) { field.placeholder=defaultName; field.autocapitalizationType=UITextAutocapitalizationTypeWords; }];
    __weak UIAlertController *weakAlert=alert;
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Create" style:UIAlertActionStyleDefault handler:^(__unused UIAlertAction *action) {
        NSError *error=nil; NSString *name=[weakAlert.textFields.firstObject.text stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
        NSString *identifier=[VMInstanceStore.sharedStore createInstanceNamed:name.length?name:defaultName
            firmwareIdentifier:firmware[@"id"] diskSizeGiB:VMSettings.sharedSettings.newMachineDiskSizeGiB error:&error];
        if (identifier) { self->_instanceID=identifier; [NSUserDefaults.standardUserDefaults setObject:identifier forKey:@"OfflineAppsMachine"]; [self refreshApps]; }
        else { self->_message=error.localizedDescription; [self filterApps]; }
    }]];
    [self presentViewController:alert animated:YES completion:nil];
}
- (void)installURL:(NSURL *)url {
    if (!_instanceID) { [self showMachine]; return; }
    VMIPAInstallViewController *install=[[VMIPAInstallViewController alloc] initWithInstanceID:_instanceID machineName:_machineName];
    install.offlineTouchHLE=YES;
    __weak VMTouchHLEOfflineAppsViewController *weakSelf=self;
    install.readyHandler=^{ VMTouchHLEOfflineAppsViewController *owner=weakSelf; if (owner) [owner.navigationController popToViewController:owner animated:YES]; };
    [self.navigationController pushViewController:install animated:YES]; [install inspectURL:url];
}
- (void)openLibrary {
    if (_loading) return;
    if (!_instanceID) { [self showMachine]; return; }
    VMIPALibraryViewController *library=[VMIPALibraryViewController new]; library.storeTarget=VMLegacyStoreTarget.supportedGuest;
    __weak VMTouchHLEOfflineAppsViewController *weakSelf=self;
    library.selectionHandler=^(NSURL *url) { [weakSelf installURL:url]; };
    [self.navigationController pushViewController:library animated:YES];
}
- (void)openStore {
    if (_loading) return;
    if (!_instanceID) { [self showMachine]; return; }
    VMLegacyStoreViewController *store=[[VMLegacyStoreViewController alloc] initWithTarget:VMLegacyStoreTarget.supportedGuest];
    __weak VMTouchHLEOfflineAppsViewController *weakSelf=self;
    store.selectionHandler=^(NSURL *url) { [weakSelf installURL:url]; };
    [self.navigationController pushViewController:store animated:YES];
}
- (void)refreshApps {
    if (_loading) return;
    VMInstanceStore *store=VMInstanceStore.sharedStore;
    if (!_instanceID) _instanceID=[NSUserDefaults.standardUserDefaults stringForKey:@"OfflineAppsMachine"];
    NSDictionary *selected=nil;
    for (NSUInteger i=0;i<store.count;i++) { NSDictionary *row=[store instanceAtIndex:i]; if ([row[@"id"] isEqual:_instanceID]) selected=row; }
    if (!selected) selected=[store instanceAtIndex:0];
    _instanceID=selected[@"id"]; _machineName=selected[@"name"];
    self.navigationItem.leftBarButtonItem.title=_machineName ?: @"Profiles";
    self.navigationItem.leftBarButtonItem.accessibilityLabel=[@"Machine profile, " stringByAppendingString:_machineName ?: @"None"];
    _apps=@[]; _visibleApps=@[]; _icons=@{}; _message=nil;
    if (!_instanceID) {
        _message=@"Create a machine to start your app collection."; [self filterApps]; [_collection.refreshControl endRefreshing]; return;
    }
    _loading=YES; self.navigationItem.leftBarButtonItem.enabled=NO;
    NSString *disk=[[store directoryForInstanceWithID:_instanceID] stringByAppendingPathComponent:@"rootfs-work.img"];
    _loadingMessage=[NSFileManager.defaultManager fileExistsAtPath:disk]?@"Reading apps…":@"Preparing profile…";
    [_loadingIndicator startAnimating]; [self filterApps];
    NSString *identifier=_instanceID;
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        @autoreleasepool {
            NSError *error=nil;
            VMTouchHLEOfflineFiles *files=[[VMTouchHLEOfflineFiles alloc] initWithInstanceID:identifier error:&error];
            NSArray *apps=[files installedApplications:&error]; NSMutableDictionary *icons=[NSMutableDictionary dictionary];
            for (VMGuestApplication *app in apps) {
                NSData *data=[files iconForApplication:app]; UIImage *image=data?[UIImage imageWithData:data]:nil;
                if (image) {
                    UIGraphicsImageRenderer *renderer=[[UIGraphicsImageRenderer alloc] initWithSize:CGSizeMake(64,64)];
                    icons[app.identifier]=[renderer imageWithActions:^(__unused UIGraphicsImageRendererContext *context) { [image drawInRect:CGRectMake(0,0,64,64)]; }];
                }
            }
            [files close];
            dispatch_async(dispatch_get_main_queue(), ^{
                self->_loading=NO; self.navigationItem.leftBarButtonItem.enabled=YES;
                self->_apps=apps?:@[]; self->_icons=icons;
                self->_message=error.localizedDescription;
                [self->_loadingIndicator stopAnimating]; [self->_collection.refreshControl endRefreshing]; [self filterApps];
            });
        }
    });
}
- (void)updateSearchResultsForSearchController:(UISearchController *)searchController { (void)searchController; [self filterApps]; }
- (void)filterApps {
    NSString *query=_search.searchBar.text;
    _visibleApps=query.length?[_apps filteredArrayUsingPredicate:[NSPredicate predicateWithBlock:^BOOL(VMGuestApplication *app,__unused NSDictionary *bindings) {
        return [app.name localizedCaseInsensitiveContainsString:query] || [app.identifier localizedCaseInsensitiveContainsString:query];
    }]]:_apps;
    BOOL empty=!_visibleApps.count; _collection.backgroundView.hidden=!empty;
    _emptyLabel.text=_loading?_loadingMessage:_message ?: (_apps.count?@"No matching apps.":@"Your apps appear here. Browse the Store or import an IPA to get started.");
    _machineButton.hidden=_loading || !_message.length;
    [_machineButton setTitle:_instanceID?@"Open Machine":@"New Profile" forState:UIControlStateNormal];
    _loadingIndicator.hidden=!_loading;
    [_collection reloadData];
}
- (NSInteger)collectionView:(UICollectionView *)collectionView numberOfItemsInSection:(NSInteger)section { (void)collectionView; (void)section; return (NSInteger)_visibleApps.count; }
- (CGSize)collectionView:(UICollectionView *)collectionView layout:(UICollectionViewLayout *)layout sizeForItemAtIndexPath:(NSIndexPath *)indexPath {
    (void)layout; (void)indexPath; CGFloat width=collectionView.bounds.size.width-40;
    BOOL large=UIContentSizeCategoryIsAccessibilityCategory(self.traitCollection.preferredContentSizeCategory);
    NSUInteger columns=large?2:MAX(3,(NSUInteger)(width/100));
    return CGSizeMake(floor((width-12*(columns-1))/columns),76+2*[UIFont preferredFontForTextStyle:UIFontTextStyleCaption1].lineHeight);
}
- (UICollectionViewCell *)collectionView:(UICollectionView *)collectionView cellForItemAtIndexPath:(NSIndexPath *)indexPath {
    HLELauncherCell *cell=[collectionView dequeueReusableCellWithReuseIdentifier:@"App" forIndexPath:indexPath];
    VMGuestApplication *app=_visibleApps[(NSUInteger)indexPath.row]; cell.name.text=app.name;
    UIImage *icon=_icons[app.identifier];
    cell.artwork.image=icon ?: [UIImage systemImageNamed:@"app" withConfiguration:[UIImageSymbolConfiguration configurationWithPointSize:32 weight:UIImageSymbolWeightRegular]];
    cell.artwork.contentMode=icon?UIViewContentModeScaleAspectFill:UIViewContentModeCenter;
    cell.artwork.tintColor=UIColor.secondaryLabelColor;
    cell.artwork.backgroundColor=icon?UIColor.clearColor:UIColor.secondarySystemBackgroundColor;
    cell.accessibilityLabel=app.name; cell.accessibilityHint=@"Opens with touchHLE";
    return cell;
}
- (void)collectionView:(UICollectionView *)collectionView didSelectItemAtIndexPath:(NSIndexPath *)indexPath {
    [collectionView deselectItemAtIndexPath:indexPath animated:YES];
    if (_loading || (NSUInteger)indexPath.row>=_visibleApps.count) return;
    VMGuestApplication *app=_visibleApps[(NSUInteger)indexPath.row];
    [self openApplication:app];
}
- (void)openApplication:(VMGuestApplication *)app {
    if (_loading) return;
    HLERunViewController *run=[HLERunViewController new]; run.offline=YES;
    run.instanceID=_instanceID; run.appIdentifier=app.identifier; run.appName=app.name;
    run.modalPresentationStyle=UIModalPresentationFullScreen;
    _returningFromApp=YES;
    [self presentViewController:run animated:YES completion:nil];
}
- (void)confirmClearCache:(VMGuestApplication *)app profile:(NSString *)identifier {
    if (_loading || ![_instanceID isEqual:identifier]) return;
    UIAlertController *alert=[UIAlertController alertControllerWithTitle:[NSString stringWithFormat:@"Clear %@ Cache?",app.name]
        message:@"Cached files will be removed from this profile. Documents and preferences will stay."
        preferredStyle:UIAlertControllerStyleAlert];
    [alert addAction:[UIAlertAction actionWithTitle:@"Cancel" style:UIAlertActionStyleCancel handler:nil]];
    [alert addAction:[UIAlertAction actionWithTitle:@"Clear Cache" style:UIAlertActionStyleDestructive handler:^(__unused UIAlertAction *action) {
        if (self->_loading || ![self->_instanceID isEqual:identifier]) return;
        self->_loading=YES;
        self.navigationItem.leftBarButtonItem.enabled=NO;
        self->_loadingMessage=@"Clearing cache…";
        self->_apps=@[];
        [self->_loadingIndicator startAnimating];
        [self filterApps];
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
            NSError *error=nil;
            VMTouchHLEOfflineFiles *files=[[VMTouchHLEOfflineFiles alloc] initWithInstanceID:identifier error:&error];
            if (files) [files clearCacheForApplication:app error:&error];
            [files close];
            dispatch_async(dispatch_get_main_queue(), ^{
                self->_loading=NO;
                self.navigationItem.leftBarButtonItem.enabled=YES;
                [self refreshApps];
                if (!error || !self.viewIfLoaded.window) return;
                UIAlertController *failure=[UIAlertController alertControllerWithTitle:@"Couldn’t Clear Cache"
                    message:error.localizedDescription preferredStyle:UIAlertControllerStyleAlert];
                [failure addAction:[UIAlertAction actionWithTitle:@"OK" style:UIAlertActionStyleDefault handler:nil]];
                [self presentViewController:failure animated:YES completion:nil];
            });
        });
    }]];
    [self presentViewController:alert animated:YES completion:nil];
}
- (UIContextMenuConfiguration *)collectionView:(UICollectionView *)collectionView contextMenuConfigurationForItemAtIndexPath:(NSIndexPath *)indexPath point:(CGPoint)point {
    if (_loading || (NSUInteger)indexPath.row>=_visibleApps.count) return nil;
    (void)collectionView; (void)point; VMGuestApplication *app=_visibleApps[(NSUInteger)indexPath.row];
    NSString *identifier=_instanceID;
    return [UIContextMenuConfiguration configurationWithIdentifier:nil previewProvider:nil actionProvider:^UIMenu *(__unused NSArray<UIMenuElement *> *suggested) {
        UIAction *open=[UIAction actionWithTitle:@"Open" image:[UIImage systemImageNamed:@"play"] identifier:nil handler:^(__unused UIAction *action) {
            if ([self->_instanceID isEqual:identifier]) [self openApplication:app];
        }];
        UIAction *details=[UIAction actionWithTitle:@"App Info" image:[UIImage systemImageNamed:@"info.circle"] identifier:nil handler:^(__unused UIAction *action) {
            UIAlertController *alert=[UIAlertController alertControllerWithTitle:app.name
                message:[NSString stringWithFormat:@"Version %@\n%@\n%@",app.version,self->_machineName,app.identifier] preferredStyle:UIAlertControllerStyleAlert];
            [alert addAction:[UIAlertAction actionWithTitle:@"Done" style:UIAlertActionStyleCancel handler:nil]]; [self presentViewController:alert animated:YES completion:nil];
        }];
        UIAction *clear=[UIAction actionWithTitle:@"Clear Cache" image:[UIImage systemImageNamed:@"trash"] identifier:nil handler:^(__unused UIAction *action) {
            [self confirmClearCache:app profile:identifier];
        }];
        clear.attributes=UIMenuElementAttributesDestructive;
        return [UIMenu menuWithTitle:@"" children:@[open,details,clear]];
    }];
}
@end
#endif
