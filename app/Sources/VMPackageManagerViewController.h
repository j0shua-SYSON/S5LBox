#import <UIKit/UIKit.h>
@class VMUSBTransport;
@class VMPackageSourceSession;
@interface VMPackageManagerViewController : UITabBarController
- (instancetype)initWithTransport:(VMUSBTransport *)transport instanceID:(NSString *)identifier
                    sourceSession:(VMPackageSourceSession *)sourceSession;
@property (nonatomic, copy) void (^setupRequest)(void);
@end
