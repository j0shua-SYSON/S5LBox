// Copyright (c) 2026 j0shua-SYSON. MIT licensed.

#import "VMLicensesViewController.h"

@implementation VMLicensesViewController {
    NSArray<NSArray<NSString *> *> *_documents;
}

- (instancetype)init {
    self = [super initWithStyle:UITableViewStyleInsetGrouped];
    if (!self) return nil;
    self.title = @"Licenses";
    // Development builds can omit the Apps runtime. Only show bundled documents.
    NSArray<NSArray<NSString *> *> *all = @[
        @[@"Sources", @"Notices/Sources.txt"],
        @[@"S5LBox", @"Notices/S5LBox.txt"],
        @[@"touchHLE", @"Notices/touchHLE.txt"],
        @[@"GNU GPL 3.0", @"Notices/GPL-3.0.txt"],
        @[@"Rust dependencies", @"Notices/Rust-dependencies.txt"],
        @[@"Rust licenses", @"Notices/Rust-licenses.txt"],
        @[@"OpenAL Soft", @"Notices/OpenAL-Soft.txt"],
        @[@"PVRTDecompress", @"Notices/PVRTDecompress.txt"],
        @[@"stb", @"Notices/stb.txt"],
        @[@"Guest package service", @"GuestPackageNotices.txt"],
        @[@"Guest launcher", @"Notices/Guest-launch.txt"],
        @[@"Apple Public Source License", @"APSL-2.0.txt"],
        @[@"Guest libraries", @"touchHLE_dylibs/README.md"],
        @[@"libgcc", @"touchHLE_dylibs/COPYING.libgcc"],
        @[@"libstdc++", @"touchHLE_dylibs/COPYING.libstdcxx"],
        @[@"SQLite", @"touchHLE_dylibs/COPYING.libsqlite3"],
        @[@"libxml2", @"touchHLE_dylibs/COPYING.libxml2"],
        @[@"zlib", @"touchHLE_dylibs/COPYING.libz"],
        @[@"Liberation fonts", @"touchHLE_fonts/LICENSE.liberation"],
        @[@"Noto fonts", @"touchHLE_fonts/LICENSE.noto"]
    ];
    NSMutableArray *available = [NSMutableArray array];
    for (NSArray<NSString *> *document in all) {
        NSURL *url = [NSBundle.mainBundle.resourceURL URLByAppendingPathComponent:document.lastObject];
        if ([url checkResourceIsReachableAndReturnError:nil]) [available addObject:document];
    }
    _documents = [available copy];
    return self;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return (NSInteger)_documents.count;
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)path {
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:@"notice"];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleDefault reuseIdentifier:@"notice"];
        cell.textLabel.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
        cell.textLabel.adjustsFontForContentSizeCategory = YES;
        cell.textLabel.numberOfLines = 0;
        cell.accessoryType = UITableViewCellAccessoryDisclosureIndicator;
    }
    cell.textLabel.text = _documents[(NSUInteger)path.row].firstObject;
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)path {
    [tableView deselectRowAtIndexPath:path animated:YES];
    NSArray<NSString *> *document = _documents[(NSUInteger)path.row];
    NSURL *url = [NSBundle.mainBundle.resourceURL URLByAppendingPathComponent:document.lastObject];
    UIViewController *reader = [UIViewController new];
    reader.title = document.firstObject;
    reader.navigationItem.largeTitleDisplayMode = UINavigationItemLargeTitleDisplayModeNever;
    UITextView *text = [[UITextView alloc] initWithFrame:CGRectZero];
    text.accessibilityIdentifier = @"s5lbox.license-text";
    text.editable = NO;
    text.selectable = YES;
    if ([document.lastObject isEqualToString:@"Notices/Sources.txt"])
        text.dataDetectorTypes = UIDataDetectorTypeLink;
    text.backgroundColor = UIColor.systemBackgroundColor;
    text.textColor = UIColor.labelColor;
    text.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
    text.adjustsFontForContentSizeCategory = YES;
    text.textContainerInset = UIEdgeInsetsMake(16, 16, 32, 16);
    text.text = [NSString stringWithContentsOfURL:url encoding:NSUTF8StringEncoding error:nil]
        ?: @"This document could not be opened.";
    reader.view = text;
    [self.navigationController pushViewController:reader animated:YES];
}

@end
