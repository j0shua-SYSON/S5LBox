//
//  S5LBox — application delegate.
//  Copyright (c) 2026 j0shua-SYSON. MIT licensed.
//
#import "AppDelegate.h"
#import "EmulatorViewController.h"
#import "VMDeviceAutomation.h"
#import "VMFrameTelemetry.h"
#import "VMSettings.h"
#import "VMInstanceListViewController.h"
#import "VMInstanceStore.h"
#import "VMTouchHLEViewController.h"
#import "VMIPALibrary.h"
#import "VMFirmwareImporter.h"
#import "VMFirmwareDownloader.h"
#import <AVFoundation/AVFoundation.h>

static NSString *const kAutomationOpenFirstMachineArgument =
    @"--s5lbox-automation-open-first-machine";

static BOOL VMLaunchRequestsFirstMachine(void) {
    return [[[NSProcessInfo processInfo] arguments]
        containsObject:kAutomationOpenFirstMachineArgument];
}

/*
 * iOS 26's content-wide interactive pop gesture is not an edge gesture.  A
 * rightward drag anywhere over the guest can therefore pop the emulator and
 * tear its machine down.  EmulatorViewController disables both public pop
 * recognizers while it is visible, but UIKit owns those recognizers and may
 * replace or re-enable one during a navigation transition.
 *
 * This navigation-level guard is independent of the enabled flags.  Both
 * system pop recognizers must wait for this non-cancelling pan recognizer to
 * fail.  It recognizes whenever the emulator is the top controller, so a
 * guest pan wins and the system pop fails.  cancelsTouchesInView=NO and the
 * simultaneous-recognition delegate preserve the raw touches delivered to the
 * framebuffer.  On every other screen the guard refuses to begin, preserving
 * normal interactive navigation there.
 */
static UIGestureRecognizer *VMNavigationContentPopGestureRecognizer(
        UINavigationController *navigationController) {
    SEL selector = NSSelectorFromString(@"interactiveContentPopGestureRecognizer");
    if (![navigationController respondsToSelector:selector]) return nil;
    return [navigationController valueForKey:NSStringFromSelector(selector)];
}

@interface VMNavigationController : UINavigationController
    <UIGestureRecognizerDelegate>
- (void)configureGuestPanGuard;
- (void)guestPanGuardChanged:(UIPanGestureRecognizer *)gesture;
@end

@implementation VMNavigationController {
    UIPanGestureRecognizer *_guestPanGuard;
    __weak UIGestureRecognizer *_configuredEdgePopGesture;
    __weak UIGestureRecognizer *_configuredContentPopGesture;
}

- (void)viewDidLoad {
    [super viewDidLoad];

    _guestPanGuard = [[UIPanGestureRecognizer alloc]
        initWithTarget:self action:@selector(guestPanGuardChanged:)];
    _guestPanGuard.delegate = self;
    _guestPanGuard.cancelsTouchesInView = NO;
    _guestPanGuard.delaysTouchesBegan = NO;
    _guestPanGuard.delaysTouchesEnded = NO;
    [self.view addGestureRecognizer:_guestPanGuard];
    [self configureGuestPanGuard];
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    [self configureGuestPanGuard];
}

- (void)viewDidLayoutSubviews {
    [super viewDidLayoutSubviews];
    /* Catch a recognizer that UIKit installs or replaces after a transition. */
    [self configureGuestPanGuard];
}

- (void)configureGuestPanGuard {
    if (!_guestPanGuard) return;

    UIGestureRecognizer *edge = self.interactivePopGestureRecognizer;
    UIGestureRecognizer *content =
        VMNavigationContentPopGestureRecognizer(self);

    if (edge && edge != _configuredEdgePopGesture) {
        [edge requireGestureRecognizerToFail:_guestPanGuard];
        _configuredEdgePopGesture = edge;
    }
    if (content && content != edge &&
        content != _configuredContentPopGesture) {
        [content requireGestureRecognizerToFail:_guestPanGuard];
        _configuredContentPopGesture = content;
    }
}

- (void)guestPanGuardChanged:(UIPanGestureRecognizer *)gesture {
    (void)gesture;
}

- (BOOL)gestureRecognizerShouldBegin:(UIGestureRecognizer *)gestureRecognizer {
    if (gestureRecognizer != _guestPanGuard) return YES;
    return [self.topViewController
        isKindOfClass:[EmulatorViewController class]];
}

- (BOOL)       gestureRecognizer:(UIGestureRecognizer *)gestureRecognizer
 shouldRecognizeSimultaneouslyWithGestureRecognizer:
                 (UIGestureRecognizer *)otherGestureRecognizer {
    return gestureRecognizer == _guestPanGuard ||
           otherGestureRecognizer == _guestPanGuard;
}

@end

@interface AppDelegate ()
@property (strong, nonatomic) VMDeviceAutomation *deviceAutomation;
@property (nonatomic) BOOL importKeepsAwake;
@property (nonatomic) BOOL previousIdleTimerDisabled;
@property (nonatomic) BOOL requestingMicrophonePermission;
@end

@implementation AppDelegate

- (BOOL)application:(UIApplication *)application
    didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {
    /*
     * Before anything else, and specifically before the window exists: Files
     * shows Documents the moment the app is installed, and a Documents with
     * nothing in it is an empty folder. A user told to drop an IPSW in the
     * firmware folder must be able to FIND a firmware folder.
     */
    VMSettings *settings = [VMSettings sharedSettings];
    [settings ensureUserVisibleDirectories];
    [VMIPALibrary directoryWithError:NULL]; // Files-visible even before opening the library.
    // Reap abandoned downloads even when configured firmware skips setup.
    // Initialization performs local cleanup only; downloads always require a tap.
    [VMFirmwareDownloader sharedDownloader];

    (void)launchOptions; (void)application;
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(firmwareImportChanged)
        name:VMFirmwareImportDidChangeNotification object:nil];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(firmwareImportChanged)
        name:VMFirmwareDownloadDidChangeNotification object:nil];
    return YES;
}

- (void)connectWindowScene:(UIWindowScene *)scene {
    // Keep one machine owner if the system reconnects the app's single scene.
    if (self.window) {
        self.window.windowScene = scene;
        [self.window makeKeyAndVisible];
        return;
    }
    UIApplication *application = UIApplication.sharedApplication;
    VMSettings *settings = VMSettings.sharedSettings;
    BOOL launchAutomationRequested = VMLaunchRequestsFirstMachine();
    BOOL touchAutomationRequested =
        settings.developerMode && [VMDeviceAutomation hasPendingTouchPlan];
    BOOL automationRequested =
        launchAutomationRequested || touchAutomationRequested;
    if (automationRequested) vm_frame_telemetry_reset(true);
    /* A long phone profile must not turn into a lock-screen measurement half
     * way through. This lasts only for the explicitly automated app process;
     * ordinary launches keep the user's normal Auto-Lock setting. */
    if (automationRequested) application.idleTimerDisabled = YES;

    self.window = [[UIWindow alloc] initWithWindowScene:scene];
    /* Keep the shell native rather than painting a second design system over
     * UIKit.  One explicit accent and large navigation titles are enough to
     * make the app read like a current iOS utility, while semantic system
     * colours continue to follow light mode, dark mode and increased contrast. */
    self.window.tintColor = [UIColor systemBlueColor];
    /* The machine list is the root now, with the emulator pushed on top of it.
     * A navigation stack rather than a modal presentation because going back
     * to the list is the common action once there is more than one machine. */
    VMInstanceListViewController *machines =
        [[VMInstanceListViewController alloc] init];
    machines.showsSetupWhenNeeded = !automationRequested;
    UINavigationController *nav = [[VMNavigationController alloc]
        initWithRootViewController:machines];
    nav.navigationBar.prefersLargeTitles = YES;
    self.window.rootViewController = nav;
#if S5LBOX_TOUCHHLE
    if (!automationRequested) {
        VMTouchHLEOfflineAppsViewController *apps=[VMTouchHLEOfflineAppsViewController new];
        UINavigationController *appNavigation=[[VMNavigationController alloc] initWithRootViewController:apps];
        appNavigation.navigationBar.prefersLargeTitles=YES;
        appNavigation.tabBarItem=[[UITabBarItem alloc] initWithTitle:@"Apps" image:[UIImage systemImageNamed:@"square.grid.2x2"] tag:0];
        nav.tabBarItem=[[UITabBarItem alloc] initWithTitle:@"Machines" image:[UIImage systemImageNamed:@"iphone"] tag:1];
        UITabBarController *tabs=[UITabBarController new]; tabs.viewControllers=@[nav,appNavigation];
        if (VMInstanceStore.sharedStore.count && VMFirmwareImporter.hasConfiguredFirmware) tabs.selectedIndex=1;
        __weak UITabBarController *weakTabs=tabs; __weak VMInstanceListViewController *weakMachines=machines;
        apps.openMachine=^(NSString *identifier) { weakTabs.selectedIndex=0; if (identifier) [weakMachines openMachineWithIdentifier:identifier]; };
        self.window.rootViewController=tabs;
    }
#endif
    [self.window makeKeyAndVisible];

    /*
     * Device profiling needs a deterministic way to reach the running guest.
     * This exact argument is opt-in and uses the same list-controller method as
     * a real row tap. Dispatching once lets the root finish appearing before a
     * no-animation push; normal launches remain on the machine list.
     */
    if (automationRequested) {
        dispatch_async(dispatch_get_main_queue(), ^{
            VMDeviceAutomationMode mode = touchAutomationRequested
                ? VMDeviceAutomationModeInjectTouchOnce
                : VMDeviceAutomationModePrepareAndReopen;
            /* The one-shot observer must exist BEFORE the push. UIKit may
             * spend long enough completing that push for a fast restored
             * guest to cross a small diagnostic cap. Its navigation delegate
             * callback therefore queues the input as the emulator is shown,
             * while the ordinary launch-argument workflow still starts only
             * after the same normal machine-opening path has succeeded. */
            if (touchAutomationRequested) {
                self.deviceAutomation = [[VMDeviceAutomation alloc]
                    initWithNavigationController:nav
                                      machineList:machines
                                             mode:mode];
                [self.deviceAutomation start];
            }
            BOOL opened = [machines openFirstMachineForAutomation];
            NSLog(@"[automation] open first machine: %@",
                  opened ? @"started" : @"refused");
            if (!opened) {
                self.deviceAutomation = nil;
            } else if (!touchAutomationRequested) {
                self.deviceAutomation = [[VMDeviceAutomation alloc]
                    initWithNavigationController:nav
                                      machineList:machines
                                             mode:mode];
                [self.deviceAutomation start];
            }
        });
    } else {
        /* Developer Mode exposes the exact same telemetry through UIKit's
         * accessibility tree without driving the UI or machine lifecycle.
         * Re-read it after the window is live instead of trusting a value
         * captured before an app-data migration has settled. Ordinary launches
         * do one defaults read and return without creating a timer. */
        dispatch_async(dispatch_get_main_queue(), ^{
            if (!settings.developerMode) return;
            vm_frame_telemetry_reset(true);
            self.deviceAutomation = [[VMDeviceAutomation alloc]
                initWithNavigationController:nav
                                  machineList:machines
                                         mode:VMDeviceAutomationModeObserveOnly];
            [self.deviceAutomation start];
        });
    }
}

- (void)firmwareImportChanged {
    BOOL running = VMFirmwareImporter.sharedImporter.isRunning || VMFirmwareDownloader.sharedDownloader.running;
    UIApplication *application = UIApplication.sharedApplication;
    if (running && !self.importKeepsAwake) {
        self.previousIdleTimerDisabled = application.idleTimerDisabled;
        application.idleTimerDisabled = YES;
        self.importKeepsAwake = YES;
    } else if (!running && self.importKeepsAwake) {
        application.idleTimerDisabled = self.previousIdleTimerDisabled;
        self.importKeepsAwake = NO;
    }
}

- (void)applicationDidBecomeActive:(UIApplication *)application {
    (void)application;
    /* Ask once at first foreground launch, without opening an input route or
     * starting capture. Denial never blocks setup, boot, or audio playback. */
    if (self.requestingMicrophonePermission ||
        !VMSettings.sharedSettings.guestMicrophoneEnabled ||
        AVAudioSession.sharedInstance.recordPermission != AVAudioSessionRecordPermissionUndetermined)
        return;
    self.requestingMicrophonePermission = YES;
    __weak AppDelegate *weakSelf = self;
    [AVAudioSession.sharedInstance requestRecordPermission:^(__unused BOOL granted) {
        dispatch_async(dispatch_get_main_queue(), ^{
            weakSelf.requestingMicrophonePermission = NO;
        });
    }];
}

@end
