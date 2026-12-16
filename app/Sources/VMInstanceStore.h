//
//  S5LBox — the machine list, on disk.
//
//  VMInstances.c owns the list and everything that can be wrong about it; this
//  is the thin Objective-C layer that gives it a file and a place to live. It
//  holds no rules of its own: every validation, every refusal and the entire
//  persisted format come from the C, which is where they can be tested without
//  a device.
//
//  WRITES ARE ATOMIC, and that is the whole reason this class exists rather
//  than a couple of calls in a view controller. The list is written to a
//  temporary file and then renamed over the real one, so a process killed
//  mid-save leaves the previous list intact rather than a truncated file. The
//  parser refuses a truncated file outright — it will not return half a list —
//  which turns "killed while saving" into "lost the last change" instead of
//  "lost every machine".
//
//  Copyright (c) 2026 j0shua-SYSON. MIT licensed.
//
#import <Foundation/Foundation.h>

#import "VMInstances.h"

NS_ASSUME_NONNULL_BEGIN

/* Posted after any change that altered the stored list. */
extern NSString *const VMInstanceStoreDidChangeNotification;

@interface VMInstanceStore : NSObject

/* The one store the app uses. Loads on first access; a missing file is an
 * empty list and not an error, because that is what a first launch looks
 * like. */
+ (instancetype)sharedStore;

/* How many machines, and the row at an index (nil when out of range). */
- (NSUInteger)count;
- (nullable NSDictionary<NSString *, id> *)instanceAtIndex:(NSUInteger)index;

/*
 * Create a machine. The identifier is generated here, not by the caller, so
 * that nothing outside this class has to know it must be 16 lower-case hex
 * digits. Returns the new identifier, or nil with `error` describing which
 * refusal the C layer returned.
 * The convenience form records the current new-machine storage preference
 * (8 GiB by default). Later preference changes never alter that record.
 */
- (nullable NSString *)createInstanceNamed:(NSString *)name
                                     error:(NSError **)error;
- (nullable NSString *)createInstanceNamed:(NSString *)name
                               diskSizeGiB:(NSUInteger)gib
                                     error:(NSError **)error;
- (nullable NSString *)createInstanceNamed:(NSString *)name
                       firmwareIdentifier:(nullable NSString *)firmwareIdentifier
                               diskSizeGiB:(NSUInteger)gib
                                     error:(NSError **)error;

/* Rename, duplicate and delete. Each returns NO with `error` set on refusal,
 * and none of them changes anything when they refuse. */
- (BOOL)renameInstanceAtIndex:(NSUInteger)index
                           to:(NSString *)name
                        error:(NSError **)error;
- (nullable NSString *)duplicateInstanceAtIndex:(NSUInteger)index
                                          error:(NSError **)error;
- (BOOL)deleteInstanceAtIndex:(NSUInteger)index error:(NSError **)error;

/* Record that a machine was opened, and add to its lifetime instruction
 * count. Both are best-effort: a failure to persist them is not worth
 * refusing to run a machine over. */
- (void)noteOpenedInstanceWithID:(NSString *)identifier;
- (void)addRetired:(uint64_t)retired toInstanceWithID:(NSString *)identifier;

/*
 * Per-instance option values, in option-table order. Current creation paths
 * snapshot the new-machine settings; the raw accessors remain for future
 * machine-specific UI. Out-of-range indices are ignored rather than growing
 * the array. Historical rows are not automatically trustworthy; the graphics
 * record below is the explicit ownership boundary for the renderer pair.
 */
- (BOOL)optionValueAtIndex:(NSUInteger)optionIndex
      forInstanceWithID:(NSString *)identifier;
- (void)setOptionValue:(BOOL)value
               atIndex:(NSUInteger)optionIndex
     forInstanceWithID:(NSString *)identifier;

/*
 * Resolve the graphics pair for an opening machine. Returns YES and fills the
 * pair when a trustworthy versioned record exists. If the machine has never
 * had a work image, this method atomically records the current new-machine
 * setting first: first open is the actual image-time boundary. Returns NO with
 * no error for a legacy machine that already has a work image but no record;
 * that is the explicit signal to retain app-wide launch behaviour. Returns NO
 * with an error for a malformed or unwritable record, which must refuse launch
 * rather than risk mismatching the image.
 *
 * machines.txt has always contained option bits, but older create paths filled
 * them from compile-time defaults while VMEngine actually read app-wide
 * Settings. Inferring an old machine's renderer from those bits can therefore
 * pair an MBX boot with a software-renderer image, or the reverse. New machines
 * carry a small versioned record beside their mutable image. Only that record
 * authorizes a per-machine launch override; absence or malformed content falls
 * back to the unchanged app-wide behaviour.
 */
- (BOOL)graphicsForOpeningInstanceWithID:(NSString *)identifier
                              mbxEnabled:(BOOL * _Nullable)mbxEnabled
                 softwareRendererEnabled:
                     (BOOL * _Nullable)softwareRendererEnabled
                                   error:(NSError **)error;

/*
 * Where this machine's mutable files belong — its work image and, later, its
 * snapshots. One directory per identifier, created on demand.
 *
 * This is now load-bearing rather than a placeholder: VMInstancePaths.c derives
 * <this>/rootfs-work.img and the engine boots that file, so two machines have
 * two root filesystems. -deleteInstanceAtIndex:error: removes the whole
 * directory, which is how a machine's ~465 MB disk is reclaimed.
 *
 * The IMPORTED artefacts are deliberately NOT here. They are read-only for
 * their whole life, so one shared copy in Documents/firmware is the right
 * number and a per-machine copy would multiply the largest thing on the device
 * for nothing.
 */
- (NSString *)directoryForInstanceWithID:(NSString *)identifier;

/* Resolve the disk's source before either offline preparation or a full boot.
 * A missing or damaged pin must never fall back to the library default. */
- (nullable NSString *)firmwareDirectoryForInstanceWithID:(NSString *)identifier
                                                   error:(NSError **)error;

/*
 * The directory those per-machine directories sit in. Exposed because the path
 * derivation lives in C (VMInstancePaths.c) and takes the container plus an
 * identifier rather than a finished path — deriving the container by stripping
 * a component off the one above would work today and break silently the day
 * the layout gains a level.
 */
- (NSString *)machinesDirectory;

@end

NS_ASSUME_NONNULL_END
