//
//  S5LBox — the emulator run loop.
//
//  The core in core/ is single-threaded and has no locks in it, by design. So
//  exactly one thread ever calls into it: the one this class owns. The UI never
//  touches the machine; it reads a snapshot this class publishes under a mutex.
//
//  Copyright (c) 2026 j0shua-SYSON. MIT licensed.
//
#import <Foundation/Foundation.h>
#import "VMGuest.h"
#import "VMTouchMap.h"
@class VMUSBTransport;
@class VMPackageSourceSession;

/* The iPhone 3G's physical inputs, in the order the control bar shows them.
 * The ringer is a sliding switch rather than a button on the real device; it is
 * reported the same way here because nothing downstream can tell the difference
 * yet. See +inputUnavailableReason. */
typedef NS_ENUM(NSUInteger, VMButton) {
    VMButtonHome = 0,
    VMButtonPower,
    VMButtonVolumeUp,
    VMButtonVolumeDown,
    VMButtonRingerSilent,
    VMButtonCount
};

typedef void (^VMEngineCheckpointCompletion)(BOOL saved, NSString *message);
typedef void (^VMEngineStopCompletion)(void);

@interface VMEngine : NSObject

/*
 * WHICH MACHINE THIS ENGINE RUNS.
 *
 * `identifier` is the machine list's stable id, and it is what names this
 * machine's own writable root filesystem on disk. Two engines with different
 * identifiers are two machines: they share the imported kernel, device tree
 * and pristine rootfs.img, which nothing ever writes to, and they do NOT share
 * the work image, which the guest writes to constantly.
 *
 * -init is -initWithInstanceID:nil, and an engine with no identifier will not
 * boot firmware at all: it has no work image it could call its own, and
 * inventing a shared one is how every machine became the same machine. It runs
 * the built-in test guest and -bringUpNote says so.
 */
- (instancetype)initWithInstanceID:(NSString *)identifier;

/*
 * Allocate the machine, install a guest, and start interpreting on a
 * background thread, including firmware preparation. Returns YES when startup
 * was scheduled (or already running), NO if scheduling fails or a transition
 * is in progress. Asynchronous startup errors are published in bringUpNote.
 *
 * WHICH GUEST depends on what has been imported. When the firmware directory
 * holds a kernel, a device tree, a root filesystem and the writable work image
 * made from it, this brings up Apple's own iPhone OS 3.1.3 kernel; otherwise
 * it installs the built-in test guest in VMGuest.c. -modeDescription says
 * which happened and -bringUpNote says why, when there is a why.
 *
 * A YES here never means "firmware booted". Ask -isRunningFirmware.
 */
- (BOOL)start;

/* Ask the emulator thread to finish and release the machine. */
- (void)stop;

/*
 * The completion runs on the main queue only after the emulator thread has
 * freed the machine and closed its writable work image. Reset must use this
 * form: opening the replacement sooner gives two guests concurrent access to
 * one HFS+ volume, and a process-local fcntl lock cannot prevent that.
 */
- (void)stopWithCompletion:(VMEngineStopCompletion)completion;

/* Stop without guest input or a saved checkpoint, then disarm automatic resume.
 * Completion runs on main after disk/USB teardown and marker invalidation.
 * Unsaved guest writes can be lost: never use this as a clean-shutdown witness.
 * A NO result means the machine stopped but cold-boot invalidation failed. */
- (void)forcePowerOffWithCompletion:(VMEngineCheckpointCompletion)completion;

/*
 * Save this live firmware machine as the next-run resume point, then stop it.
 * The request is handled by the emulator thread between guest instructions;
 * the completion always runs on the main queue after the machine and its work
 * image have been released. A failed save leaves the current machine running
 * and reports why, so the UI never has to leave on a checkpoint it only hoped
 * was written.
 */
- (void)saveCheckpointAndStopWithCompletion:
    (VMEngineCheckpointCompletion)completion;

/* Ask the guest to stop services and power off. Only a real PMU shutdown
 * can authorize maintenance. An ordinary close/restart can also cancel a
 * fresh boot before its first disk write. Never force on timeout. */
- (void)shutDownAllowingStartupCancellation:(BOOL)allow
                               completion:(VMEngineCheckpointCompletion)completion;

/* Suspend interpretation (used when the app leaves the foreground: burning a
 * core in the background is the fastest way to be terminated). */
- (void)setPaused:(BOOL)paused;

/* As above, but records the app-level cause in the visible status and console. */
- (void)setPaused:(BOOL)paused reason:(NSString *)reason;

/* The emulator's own flags, so the run controls can be drawn from what the
 * machine is actually doing rather than from a copy the UI keeps and forgets
 * to update. -isPaused is the flag -setPaused: writes; -isRunning is whether a
 * live machine exists, which a guest halt or a reached instruction cap ends
 * without anyone pressing anything. */
- (BOOL)isPaused;
- (BOOL)isRunning;
/* Published display-controller state, not an inspection of pixel colors. */
- (BOOL)isGuestDisplayAwake;
- (BOOL)isStarting;
/* Service clients run off-main; this transport never accesses the guest disk. */
- (VMUSBTransport *)usbTransport;
/* A kernel restart replaces the catalog session. USB reconnects keep it. */
@property (atomic, strong, readonly) VMPackageSourceSession *packageSources;

/* Stop after this many retired instructions, 0 for no limit. Checked between
 * chunks on the emulator thread, so a change takes effect within a few tens of
 * milliseconds; setting a cap already passed stops at the next check. The last
 * frame is deliberately left on screen, because a diagnostic limit is a place
 * to look at rather than a failure to clear. */
- (void)setInstructionCap:(uint64_t)cap;
- (uint64_t)instructionCap;

/*
 * Copy the most recent framebuffer snapshot into `dst`. Returns NO — without
 * copying — if nothing new has been published since the last call, so the UI
 * can skip rebuilding an identical image.
 *
 * The geometry comes back with the pixels because it is not ours to assume:
 * vm_guest_display() reads it out of whichever CLCD window the guest enabled,
 * and the guest is free to program one that is not 320x480. `outStride` is
 * bytes per row; the copied region is `outStride * outHeight` bytes and never
 * exceeds VM_FB_BYTES. `outARGB` reports whether the bytes are A,R,G,B (YES)
 * or B,G,R,A (NO). Every out parameter may be NULL.
 */
- (BOOL)copyFrameInto:(void *)dst
             capacity:(size_t)capacity
                width:(uint32_t *)outWidth
               height:(uint32_t *)outHeight
               stride:(uint32_t *)outStride
                 argb:(BOOL *)outARGB;

/* Everything the guest has written to the UART since the last call, or nil. */
- (NSString *)takePendingConsoleText;

/* One line for the status bar: which guest, work done, rate, and footprint. */
- (NSString *)statusLine;

/* The exact current state word used inside -statusLine, for stop alerts. */
- (NSString *)statusDescription;

#pragma mark - Which guest is running

/*
 * WHAT IS ACTUALLY EXECUTING, and why it is not the other thing.
 *
 * These exist because the app used to tell every user, on its first screen,
 * that machines run a built-in test program — which stopped being true the day
 * bring-up landed, and would have gone on being displayed. Every claim the UI
 * makes about the guest now comes from here, and every one of these is set
 * from what the engine did rather than from what it was asked to do.
 *
 * -modeDescription:  a short label for the running guest, or nil before a
 *                    machine exists. "built-in test guest", or a description
 *                    of the firmware, e.g. "iPhone OS 3.1.3 kernel, root on
 *                    /dev/md0".
 * -isRunningFirmware: NO unless Apple's kernel is what was installed. There is
 *                    no path that makes this YES without bring-up succeeding.
 * -bringUpNote:      why the firmware path was not taken, when there was
 *                    firmware to take it with, or what the app is doing about
 *                    it. nil when there is nothing to explain — which includes
 *                    the ordinary case of no firmware having been imported.
 *                    THIS MUST REACH THE USER: a failed bring-up that only
 *                    logs to the console is invisible outside developer mode.
 *                    A SUCCESSFUL boot can set it too, and that is not a
 *                    contradiction: most of the settings switches never reach
 *                    the request, and a machine running with a configuration
 *                    the settings screen does not show is exactly the thing
 *                    this pair of methods exists to stop being invisible. Read
 *                    -isRunningFirmware to title it, never the presence of a
 *                    note.
 * -isPreparingRootFilesystem: whether the one slow first-boot step is running
 *                    on the owning background worker, before guest execution.
 */
- (NSString *)modeDescription;
- (BOOL)isRunningFirmware;
/* Main-thread session controls; microphone inherits the app default, subject
 * to iOS permission. Changing this switch affects this session only. */
- (BOOL)microphoneEnabled;
- (NSString *)audioStatus;
- (void)setMicrophoneEnabled:(BOOL)enabled completion:(void (^)(BOOL, NSString *))completion;
- (NSString *)bringUpNote;
- (BOOL)isPreparingRootFilesystem;

/*
 * How far the one slow first-boot step has got, 0.0..1.0, or -1.0 when it is
 * not running or has not reported yet.
 *
 * REAL PROGRESS, not a timer. It is the byte count rootfs_work.c reports as it
 * copies the ~433 MB source, so a stalled copy shows a stalled bar rather than
 * an animation that keeps promising. -1.0 rather than 0.0 for "unknown" so a
 * caller can show an indeterminate spinner instead of a bar frozen at the left
 * edge, which reads as broken.
 */
- (double)rootFilesystemProgress;

/*
 * What a machine WOULD do if it were opened now, without opening one. For the
 * machine list and the settings screen, so neither has to keep its own idea of
 * what firmware is present.
 */
+ (NSString *)firmwareReadinessSummary;

/* This process's phys_footprint — the number jetsam actually judges — in
 * bytes, or 0 if the kernel would not tell us. */
+ (uint64_t)physFootprintBytes;

#pragma mark - Guest input

/*
 * WHAT REACHES THE GUEST, AND WHAT DOES NOT.
 *
 * These are reason strings rather than bare BOOLs on purpose: a control the
 * user cannot press must say why, the same way bootkernel's run header prints
 * "requested but NOT APPLIED" instead of quietly doing nothing. The UI asks
 * this class rather than hard-coding the answer, so each control lights up on
 * its own the day its path exists.
 *
 * BUTTONS NOW WORK — as far as the board. core/src/soc/buttons.c models all
 * five switches on the GPIO pins and interrupt lines /device-tree/buttons
 * names, and -setButton:pressed: queues a transition that the emulator thread
 * hands to that model. This class method therefore returns nil: the path
 * exists. Whether a particular guest is listening is a different and live
 * question, and -buttonUnavailableReason below is where it is asked.
 */
+ (NSString *)buttonUnavailableReason;

/*
 * Whether the GUEST can currently see a button, as opposed to whether this app
 * can send one.
 *
 * Returns nil once the board has accepted at least one transition; otherwise
 * one line saying what it is waiting for. The most likely answer while this app
 * runs the synthetic guest in VMGuest.c is that no driver has armed the button
 * interrupt lines — which is the truthful answer, because AppleM68Buttons never
 * polls a pin. It samples only after an interrupt it armed itself, so a press
 * on a line nobody armed is one the guest provably cannot observe, and the
 * board says so rather than pretending.
 */
- (NSString *)buttonUnavailableReason;

/* Button delivery counters, for the status line and the log. `delivered` counts
 * transitions the BOARD accepted; it is the only one that means the guest was
 * offered anything. `refused` counts board refusals, which are retried. */
- (void)buttonCountersQueued:(uint64_t *)queued
                   delivered:(uint64_t *)delivered
                     refused:(uint64_t *)refused
                     dropped:(uint64_t *)dropped;

/*
 * TOUCH does work — as far as the device. -sendTouchAtGuestX:y:phase: queues a
 * report and the emulator thread hands it to the emulated Z2 controller, which
 * reports it through its own registers when the guest's own driver reads them.
 *
 * Whether the guest then does anything with it is NOT this class's claim to
 * make, and this method will not make it. It reports only what it can see: the
 * device either accepted a report or refused it. A refusal is the truthful
 * answer while this app runs the synthetic guest in VMGuest.c, which has no
 * AppleMultitouchZ2 driver to have announced itself — the device declines to
 * queue a report that provably could not be read.
 *
 * Returns nil once the device has accepted at least one report; otherwise one
 * line saying what it last refused for.
 */
- (NSString *)touchUnavailableReason;

/* Short label for a button, for the control bar and for logs. */
+ (NSString *)nameForButton:(VMButton)button;

/*
 * Move a physical switch.
 *
 * Returns whether the transition was QUEUED — not whether the guest saw it. The
 * emulator thread hands it to the board between chunks, and the board is
 * entitled to refuse while the guest has not armed that line or has not
 * serviced the previous transition; a refusal is retried, not lost, and shows
 * up in -buttonUnavailableReason. A NO here means it never got that far: the
 * machine is not running, the button is not one of the five, or the queue was
 * full of edges that must not be coalesced away.
 */
- (BOOL)setButton:(VMButton)button pressed:(BOOL)pressed;

/* Whether that button is currently held, as last recorded. */
- (BOOL)isButtonPressed:(VMButton)button;

/*
 * Queue a touch, already converted to guest pixels by vm_touch_map().
 *
 * Returns whether the report was QUEUED — not whether the guest saw it. The
 * emulator thread hands it to the device between chunks, and the device is
 * entitled to refuse; -touchUnavailableReason is where that shows up. A NO
 * here means the report never even got that far: the machine is not running,
 * the coordinate is off the panel, or the queue was full of phase edges that
 * must not be coalesced away.
 */
- (BOOL)sendTouchAtGuestX:(int)x y:(int)y phase:(vm_touch_phase_t)phase;

/* Touch delivery counters, for the status line and the log. `delivered` counts
 * reports the DEVICE accepted; it is the only one of these that means the
 * guest was actually offered a frame. */
- (void)touchCountersQueued:(uint64_t *)queued
                  delivered:(uint64_t *)delivered
                  coalesced:(uint64_t *)coalesced
                    dropped:(uint64_t *)dropped;

@end
