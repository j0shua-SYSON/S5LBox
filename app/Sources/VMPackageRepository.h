#import <Foundation/Foundation.h>

// One guest boot owns this snapshot. Only the main thread reads or changes it.
// Installed records, finish actions and USB connections must always be live.
@interface VMPackageSourceSession : NSObject
- (BOOL)takeInitialRefresh;
- (NSArray<NSDictionary *> *)packagesForSources:(NSArray<NSDictionary *> *)sources;
- (void)acceptPackages:(NSArray<NSDictionary *> *)packages forSources:(NSArray<NSDictionary *> *)sources;
@property (nonatomic, copy) NSString *refreshMessage;
@end

@interface VMPackageRepository : NSObject <NSURLSessionDataDelegate>
@property (atomic) BOOL canceled;
@property (nonatomic, copy) void (^progress)(NSString *message);
+ (NSURL *)directory;
+ (NSString *)sha256:(NSData *)data;
+ (NSString *)checksumField:(NSDictionary *)package;
+ (BOOL)verify:(NSData *)data package:(NSDictionary *)package;
+ (NSDictionary *)bigBossSource;
+ (NSDictionary *)invoxiPlayGamesSource;
+ (NSArray<NSDictionary *> *)sourcesForDefaults:(NSUserDefaults *)defaults;
// HTTPS by default; BigBoss explicitly uses its published HTTP endpoint.
- (NSArray<NSDictionary *> *)refresh:(NSArray<NSDictionary *> *)sources error:(NSError **)error;
- (NSArray<NSDictionary *> *)refresh:(NSArray<NSDictionary *> *)sources
                           updating:(NSArray<NSDictionary *> *)updates
                           previous:(NSArray<NSDictionary *> *)previous
                              error:(NSError **)error;
- (NSURL *)download:(NSDictionary *)package error:(NSError **)error;
@end
