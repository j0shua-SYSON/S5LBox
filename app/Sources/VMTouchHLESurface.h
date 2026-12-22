// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
#import <Foundation/Foundation.h>
#include "../../integrations/touchhle-cpu/s5lbox_hle.h"

@interface VMTouchHLESurface : NSObject
- (instancetype)initWithWidth:(uint32_t)width height:(uint32_t)height;
- (s5lbox_hle_presentation)configuration;
// ABI 3 presents and receives touches in the guest's visible rectangle.
- (s5lbox_hle_presentation)viewportConfiguration;
// Main-thread consumer; one immutable top-down BGRA frame, never a growing queue.
- (NSData *)takeFrame;
- (NSData *)takeFrameWithWidth:(uint32_t *)width height:(uint32_t *)height;
@property(nonatomic,readonly) uint32_t width,height;
@property(atomic,readonly) NSUInteger frameCount;
// Main thread produces input; the runtime worker drains it.
- (BOOL)enqueueInput:(s5lbox_hle_input_event)event;
@property(nonatomic,copy) void (^textInputChanged)(BOOL active);
@property(nonatomic,copy) void (^idleTimerChanged)(BOOL enabled);
// Invoked on main only when the guest first asks for acceleration.
@property(nonatomic,copy) void (^accelerationRequested)(void);
// Clockwise display override, independent of the system interface orientation.
- (void)setDisplayQuarterTurns:(NSUInteger)turns;
- (void)setAccelerationX:(float)x y:(float)y z:(float)z;
// Main thread: closes the graphics gate and drains all contexts before return.
// Resume opens it again. This does not depend on interpreter/file-I/O progress.
- (void)setGraphicsSuspended:(BOOL)suspended;
// Call on the runtime worker only, after the run returns, even after a fault.
- (void)finish;
@end
