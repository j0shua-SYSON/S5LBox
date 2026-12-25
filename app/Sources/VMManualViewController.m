//
//  S5LBox — VMManualViewController. See the header.
//
//  Copyright (c) 2026 j0shua-SYSON. MIT licensed.
//
#import "VMManualViewController.h"

#import "VMSettings.h"

@implementation VMManualViewController {
    NSArray<NSDictionary<NSString *, NSString *> *> *_entries;
}

- (instancetype)init {
    self = [super initWithStyle:UITableViewStyleInsetGrouped];
    if (!self) return nil;
    self.title = @"Manual";
    return self;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    self.tableView.allowsSelection = NO;
    [self rebuild];

    self.navigationItem.rightBarButtonItem =
        [[UIBarButtonItem alloc] initWithBarButtonSystemItem:UIBarButtonSystemItemDone
                                                      target:self
                                                      action:@selector(dismissSelf)];

    [[NSNotificationCenter defaultCenter]
        addObserver:self selector:@selector(rebuild)
               name:VMSettingsDidChangeNotification object:nil];
}

- (void)dealloc {
    [[NSNotificationCenter defaultCenter] removeObserver:self];
}

- (void)dismissSelf {
    if (self.presentingViewController)
        [self dismissViewControllerAnimated:YES completion:nil];
    else
        [self.navigationController popViewControllerAnimated:YES];
}

- (void)rebuild {
    BOOL dev = [[VMSettings sharedSettings] developerMode];
    NSMutableArray *e = [NSMutableArray array];

    [e addObject:@{ @"h": @"Machines",
        @"b": @"Open a machine to use iPhone OS 3.1.3. Each machine has its own apps, "
              @"settings and files. Touch and hold a machine to rename, duplicate or delete it. "
              @"A duplicate starts with the same settings and firmware and a fresh disk. "
              @"Deleting a machine removes its disk and saves." }];

#if S5LBOX_TOUCHHLE
    [e addObject:@{ @"h": @"Apps",
        @"b": @"Launch supported apps with touchHLE without starting iPhone OS. "
              @"Tap the profile name to switch machines or choose New Profile. "
              @"Use Store to browse Legacy Store or + to install an IPA.\n\n"
              @"Apps and Machines use the same disk. If you saved a running machine, "
              @"resume it and choose Shut down before using its profile in Apps. "
              @"Tap Home to close an app and finish saving its files." }];

    [e addObject:@{ @"h": @"Typing in Apps",
        @"b": @"Tap a field to type. Tap again in a single-line field to move the cursor. "
              @"The keyboard button beside Home hides or reopens the keyboard without submitting the form." }];

    [e addObject:@{ @"h": @"Playing games",
        @"b": @"Tap the sliders beside Home to pause, turn the picture or reset rotation. "
              @"S5LBox saves rotation separately for each app and machine. "
              @"For games that use motion, tilt your device or choose Show Tilt Pad. "
              @"Resting Angle sets the tilt when you lift your finger.\n\n"
              @"Apps is a preview. Internet access is unavailable in touchHLE. "
              @"If an app stops or a feature is missing, try opening it in iPhone OS." }];

    [e addObject:@{ @"h": @"Using touchHLE from iPhone OS",
        @"b": @"On a jailbroken machine with Packages connected, choose Machine Settings → "
              @"touchHLE. Select an app, choose Use touchHLE and finish setup if prompted. "
              @"Open the app from SpringBoard. Choose Use iPhone OS to switch it back." }];
#endif

    [e addObject:@{ @"h": @"Saving and shutting down",
        @"b": @"Choose Save & close to return to the same screen later. Shut down closes "
              @"iPhone OS and lets it finish writing to disk. Restart guest shuts it down "
              @"and starts it again. If a machine stops responding, Force Power Off works "
              @"even during startup. You may lose unsaved changes." }];

    [e addObject:@{ @"h": @"Machine controls",
        @"b": @"The gear opens Machine Settings. Press or hold Home as you would on an "
              @"iPhone. The sliders open Device Controls for sleep, volume, silent mode "
              @"and pause. Pause freezes the machine while sleep turns off its display.\n\n"
              @"Choose App Settings → Advanced → Emulator interface to switch layouts. "
              @"In Home only, tap outside the display to reveal the controls. "
              @"VoiceOver offers the same action on Home." }];

    [e addObject:@{ @"h": @"Firmware and storage",
        @"b": @"Setup can download iPhone OS 3.1.3 from Apple or import an IPSW from Files. "
              @"Use App Settings → Advanced → Firmware to add more firmware or choose a "
              @"default. Existing machines keep their original firmware. Whited00r 7.1 "
              @"Normal for iPhone 3G is supported.\n\n"
              @"A new machine has an 8 GB limit and uses space as needed. Choose a smaller "
              @"limit under Advanced before creating a machine." }];

    [e addObject:@{ @"h": @"Installing apps in iPhone OS",
        @"b": @"Open Machine Settings → Install IPA while iPhone OS is running. "
              @"Import a file or copy it to S5LBox → IPAs in Files, then tap Install. "
              @"Use an unencrypted IPA built for ARMv6 and iPhone OS 3.1.3 or earlier. "
              @"Some apps require AppSync in the guest.\n\n"
              @"To transfer documents, open Machine Settings → Files. Full filesystem "
              @"access requires a jailbroken guest." }];

    [e addObject:@{ @"h": @"Packages and tweaks",
        @"b": @"Choose Jailbreak in App Settings for a stock machine. Packages and "
              @"AppSync are enabled by default. You can turn either off in Advanced "
              @"before jailbreaking.\n\n"
              @"Wait for the first respring. If Packages cannot connect, restart the "
              @"guest. Use Cydia or open Packages from Machine Settings. The catalog "
              @"stays loaded for the current boot. Refresh it to check for changes." }];

    [e addObject:@{ @"h": @"Advanced",
        @"b": @"Open App Settings → Advanced for graphics, microphone access, background "
              @"pause and licenses. New machines use MBX graphics and guest networking "
              @"by default. Developer Mode adds boot options, a console and diagnostics." }];

    if (dev) {
        [e addObject:@{ @"h": @"Developer Mode",
            @"b": @"Check Console for startup messages from the guest kernel. Use the "
                  @"instruction limit to stop a test at a chosen point. Execution speed "
                  @"depends on the host device and the workload." }];
    }

    _entries = e;
    [self.tableView reloadData];
}

#pragma mark - Table

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    (void)tableView;
    return (NSInteger)_entries.count;
}

- (NSInteger)tableView:(UITableView *)tableView
 numberOfRowsInSection:(NSInteger)section {
    (void)tableView; (void)section;
    return 1;
}

- (NSString *)tableView:(UITableView *)tableView
titleForHeaderInSection:(NSInteger)section {
    (void)tableView;
    return _entries[(NSUInteger)section][@"h"];
}

- (UITableViewCell *)tableView:(UITableView *)tableView
         cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *const kCell = @"manual";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:kCell];
    if (!cell)
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleDefault
                                      reuseIdentifier:kCell];
    /* numberOfLines = 0 plus an automatic row height is what makes a paragraph
     * render as a paragraph instead of one clipped line. */
    cell.textLabel.numberOfLines = 0;
    cell.textLabel.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    cell.textLabel.adjustsFontForContentSizeCategory = YES;
    cell.textLabel.text = _entries[(NSUInteger)indexPath.section][@"b"];
    cell.selectionStyle = UITableViewCellSelectionStyleNone;
    return cell;
}

- (CGFloat)tableView:(UITableView *)tableView
heightForRowAtIndexPath:(NSIndexPath *)indexPath {
    (void)tableView; (void)indexPath;
    return UITableViewAutomaticDimension;
}

- (CGFloat)tableView:(UITableView *)tableView
estimatedHeightForRowAtIndexPath:(NSIndexPath *)indexPath {
    (void)tableView; (void)indexPath;
    return 160.0;
}

@end
