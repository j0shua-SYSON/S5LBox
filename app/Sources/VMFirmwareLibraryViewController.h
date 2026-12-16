// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
#import <UIKit/UIKit.h>
@interface VMFirmwareLibraryViewController : UITableViewController
+ (void)chooseFirmwareFrom:(UIViewController *)presenter
                    anchor:(UIBarButtonItem *)anchor
                completion:(void (^)(NSDictionary *firmware))completion;
@end
