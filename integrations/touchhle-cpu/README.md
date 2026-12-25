# touchHLE integration

This crate exposes S5LBox's ARMv6 user-mode interpreter to Rust. It executes
ARM and Thumb instructions without generating host code or requesting
executable memory. It runs alongside the existing full-system emulator.

`Cpu` owns one interpreter on one worker thread. A `Memory` provider supplies
bounded reads and writes during execution; its callbacks cannot unwind into C.
Execution returns on budget exhaustion, SVC, breakpoint, undefined instruction,
or memory failure. Thread contexts include general registers, VFP state, and
thread-local registers. Faults remain latched until a context is restored.

Run `cargo test --manifest-path integrations/touchhle-cpu/Cargo.toml --release`
from the repository root. The CMake `arm_user` test exercises the C boundary.

## Building for iOS

For user instructions see [Using Apps](../../docs/apps.md). The
[touchhle-tests workflow](../../.github/workflows/touchhle-tests.yml) builds
the integrated app. Run it on the revision you want to test. The
**S5LBox-iOS-with-Apps** artifact contains `S5LBox.ipa` with both tabs.
**S5LBox-touchHLE-test-app** uses a separate app identifier and data
container. The standalone `ios-build` workflow tests the Machines-only build.

To reproduce the integrated build on macOS, start in a clean checkout with
Xcode, stable Rust, PowerShell, CMake, Python 3 and XcodeGen 2.46.0.
The workflow contains the complete commands, including the release flags.

1. Follow the `interpreter-runtime` steps to unpack the community SDK
   v0.3.7 and run [build_guest_hle.ps1](../../tools/build_guest_hle.ps1).
   Place the resulting `s5lbox-hle-launch.deb` in `work/hle-guest-package`.
2. Export the `ios-library` job's environment with the checkout root in
   place of the workspace variable. Install the `aarch64-apple-ios` target
   and build the library with the locked dependencies.

   ```sh
   rustup target add --toolchain stable aarch64-apple-ios
   cargo +stable build --release --locked --target aarch64-apple-ios \
     --manifest-path third_party/touchhle/Cargo.toml --lib
   ```

3. Generate the static handlers, create the Xcode project and build the
   unsigned host. Run once per clean staging directory.

   ```sh
   mkdir -p app/Generated
   python3 tools/gen_a64_static.py app/Generated/a64_static_handlers.S
   xcodegen generate --spec app/project-touchhle.yml
   xcodebuild -project app/S5LBox.xcodeproj -target S5LBox -configuration Release \
     -sdk iphoneos -arch arm64 CONFIGURATION_BUILD_DIR="$PWD/work/hle-integrated" \
     PRODUCT_BUNDLE_IDENTIFIER=com.j0shua.S5LBox S5LBOX_DISPLAY_NAME=S5LBox \
     CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY="" build
   python3 tools/package_touchhle_ios.py
   ```

The [packager](../../tools/package_touchhle_ios.py) adds
[notices](../../docs/licenses.md) and produces both identities from the same
unsigned executable. It checks the bundles and their ad hoc signatures.
Install `work/hle-release/S5LBox.ipa` with your own signing setup. Use
`work/hle-integrated-package/S5LBox-touchHLE.ipa` for isolated device tests.

The iPhone app links the optimized Rust release library. Panic unwinding
allows the host boundary to catch guest faults and stop requests.

## How Apps shares a machine

Apps reads installed
user-app containers directly from the machine's HFSX disk and runs touchHLE
without starting the full-system emulator or virtual USB. An existing saved
machine must first shut down cleanly; its RAM checkpoint is never discarded
as a substitute for flushing the guest filesystem.

Apps provides a searchable icon grid, a machine-profile picker, Legacy Store,
and IPA import. Each profile retains its own installations and saved data.
A new profile can prepare its disk from configured firmware without executing
the guest. Offline installation validates the IPA, stages its bundle and the
iPhone OS installation registry together, and publishes only the completed
transaction. Updates preserve the existing app container and its Documents,
Library and temporary directories. The installer checkpoints batches inside the
unpublished clone. It writes large files directly from the mapped IPA contents
in 1 MiB chunks. Booting iPhone OS subsequently uses that same disk and registry.

Offline changes use an exclusive machine-storage lease. File sync, ordinary
writable-file close, rename and deletion save a bounded log of file operations
against the current disk identity. On exit, or when a batch outgrows the log,
the existing disk transaction publishes an updated clone and invalidates stale
CPU/RAM restore state. After an interruption, the next disk user finishes any
pending transaction and replays saved operations only against the original disk
and app container. A committed replacement already contains those changes.
Documents and preferences remain in the guest's original app containers.

Disposable files under the app's real `Library/Caches` are batched until explicit
sync, app exit, an ordinary save boundary, or 16 MiB of buffered file data. A host
crash may discard those pending cache changes. Classification uses resolved inode
ancestry, so moving a file out of the cache restores ordinary save behavior.
Read-only file closure does not trigger publication of unrelated cached data.

The offline backend is bounded: binary-order, nonjournaled HFSX; at most 64 MiB
of simultaneously modified file contents; and eight inline allocation extents
for modified forks. Overflow extents are readable. Unsupported layouts,
external-attribute deletion, allocation collisions and malformed metadata fail
without publishing the private clone.

Physical-device checks on the feature build verified a fresh profile, offline
IPA installation, an offline app update preserving its container, and a saved
counter passed from touchHLE to iPhone OS and back. A second profile started
with separate app data. These checks establish storage and installation paths,
not general app compatibility. Twenty Legacy Store archives also installed
successfully into a profile that had never booted iPhone OS. An app installed
offline into the original jailbroken profile appeared in SpringBoard after
a cold boot and reached its native loading screen. This integration remains
experimental; installation success does not establish runtime compatibility.

For the existing live-guest path, use a jailbroken iPhone OS 3.1.3 guest with Packages connected. Install apps
through the existing IPA library or Legacy Store. Machine Settings → touchHLE
discovers those installations through `installation_proxy`; there is no second
touchHLE app library to maintain.

Set Up installs a small guest support package and resprings iPhone OS. Choose
**Use touchHLE** for an app, then open its ordinary SpringBoard icon. Other apps
continue to open in iPhone OS. **Use iPhone OS** restores the native choice.
If support is missing when an app is selected, setup waits for the guest to
reconnect and applies that choice automatically.
Home closes the interpreted app and returns to the guest; a failed launch
offers **Try iPhone OS** when the guest is running. On failure, choose
**Show Details** for the underlying error.

In the live-guest path, app binaries, resources, documents and preferences use
the running guest's file service. Installation and
updates still belong to the guest's normal installer. No per-app re-signing or
executable-memory allocation is introduced by the interpreter.

### Rotation and tilt

Turn the phone to change orientation. UIKit apps can accept or decline the
change. For a fixed-orientation app, open **Controls** (the sliders icon) and
use the left or right arrow to turn the picture by 90°. **Reset** restores the
original angle. The controls stay upright. S5LBox remembers the manual rotation
for this app on this machine until you reset it.

The **Home** and **Controls** buttons share a dock beside or below the app.
The dock adapts to the window size and tilt pad. While typing, the app
and controls fit above a docked keyboard.

Games that request the accelerometer use device motion by default. For a
touch alternative, choose **Show Tilt Pad**. Drag to steer, then release to
return to the **Resting Angle**. Try 25° for Super Monkey Ball Lite's tutorial.
The chosen angle is stored per app and machine.
Choose **Use Device Motion** to switch back.

See [compatibility checks](COMPATIBILITY.md) for tested app versions, gameplay,
saved progress and known failures. Some apps take more than a minute to start.

## Verified behavior

On 2026-10-20, the integrated build passed CI and the following path passed on
an A9 iPhone running iOS 15.8.5 with a freshly jailbroken 3.1.3 guest:

- Install the ARMv6 `HLEVisual` fixture through virtual USB and discover it.
- Install guest support through the package helper and launch with native
  graphics and touch input.
- Save a document in touchHLE, read and change it from the native guest app,
  then read the updated value in touchHLE.
- Reject a touchHLE launch while the native app is running, then allow it
  after the native app exits.
- Return with Home and preserve preference writes made by termination
  callbacks across both runtimes.
- Save/close the guest, update the host test app, resume the guest, and reopen
  the same app and saved data through a newly connected file session.
- Pause without replaying taps on resume; preserve manual pause across host
  background/foreground transitions.
- Interrupt a held button press by switching host apps, resume without firing
  the button, and accept the next ordinary tap.
- Close with Home while paused, reopen the app, and read the saved document.
- Upgrade the fixture through live IPA installation without losing its document.
- Start OpenAL playback in both the native guest and touchHLE; observe advancing
  playback positions in touchHLE after pause/resume and host background/foreground
  transitions, then close and reopen normally. This checks backend operation,
  not audible quality or audio-route/interruption recovery.
- Recover from a real app's CPU fault in the same host process and reopen the
  fixture with its saved data intact.
- Choose a runtime per app, launch through its actual SpringBoard icon, and
  retain that choice across a host update and guest save/resume.
- Recover from an unsupported Geekbench launch with **Try iPhone OS**, opening
  the native app's system-information screen in the same host process.
- Read physical accelerometer samples, stop sensing while paused, and resume
  after a host background/foreground transition.
- Leave an interpreted app open for two minutes with guest Auto-Lock set to
  one minute, then return directly to an awake SpringBoard. Guest auto-lock
  subsequently resumes after the interpreted app closes.
- Enter a multi-character string in one keyboard event; honor the text-field
  delegate's rejected edit; delete a composed accent and a joined emoji as
  whole characters; deliver editing-change actions and Return.
- Use Home while the host keyboard is visible, then launch the same app
  natively and read the exact saved UTF-8 text from its guest document.
- Remove guest support through Packages, respring, select **Use touchHLE**,
  and complete the offered setup. The app list refreshes with the original
  selection applied, without closing and reopening the screen.
- Sleep the guest with interpreted apps selected, leave it asleep for over
  one minute, then wake/unlock and launch through its icon. Background routing
  does not wake the sleeping guest.
- Install the upstream TestApp through the live IPA library, select touchHLE,
  and open its actual guest icon. Its animated menu, second window, 20 layer
  screens, eight glyph screens and seven blend-mode screens run. The blend
  colors match the displayed expectations; this is not a pixel-exact visual
  comparison of every layer and glyph case.
- Repeatedly return Home and reopen TestApp, then save/close and resume the
  guest and launch it again through its selected icon.

The keyboard checks used integrated build `15e4bee4`; the subsequent setup,
sleep/wake and upstream GUI checks used `7fe721a5`, all with guest support
package 1.1.1. All three CI workflows passed for both builds. No new host
crash report appeared during these checks. These are observations, not a
claim that every UIKit API or every app is supported.

On 2026-11-07, optimized build `c1ca099a` passed the following additional
checks on the same device and guest support version:

- Run an ARMv6 fixture with an endless CPU loop, request Home, and use Force
  Close after the graceful-close deadline. The host process stays alive.
- Immediately launch another interpreted app, then its native version, and
  read the same saved UTF-8 document. The stopped runtime releases its file
  lease; neither a host restart nor a guest reboot is required.
- Recover from Geekbench's unsupported class through **Try iPhone OS** in the
  same host process using the optimized, unwinding-enabled Rust library.
- Uninstall the hanging fixture through SpringBoard and verify that it
  disappears from touchHLE's authoritative installed-app list.

The optimized build's three CI workflows passed. Its Windows native-window
unit suite passed 62 tests; three audio tests were skipped on Windows and
tested with a null backend in macOS CI. The phone also recorded a CPU-resource
report during cold boot, with no termination action. Cold-boot app discovery
can wait over a minute for the guest USB driver. After boot and unlock, a
fresh query completed; subsequent warm queries took about four seconds.
Those measurements precede the arithmetic changes described below.

Subsequent guest CPU sampling identified big-integer multiply and square loops
executing before the USB driver became ready. The signed ARM64 interpreter now
executes those exact, instruction-checked loops in bounded compiled C. It uses
existing user-mode memory grants, preserves registers, flags and instruction
budgets, and falls back to ordinary execution when a check fails. It does not
enable optional string/search caches or introduce JIT compilation.

On the same guest, the measured interval from the first USB-driver wait sample
to a successful lockdown connection fell from 179 seconds to 92 and 82 seconds
in two runs with build `38260e93`. Warm app discovery took 3.4 seconds. These
are observed startup improvements, not a general app-performance multiplier.
Build `80030483` also handles the square loop and removes the temporary logging.
Its clean UI test populated the app list automatically about 87 seconds after
the guest entered Running. That UI measurement has a different starting point;
it does not establish a further speedup from the square loop. Cold startup can
still take over a minute.

All three workflows passed for both builds. The final portable arithmetic suite
passed 48,144,748 checks; native ARM64 CI additionally exercised fallback and
budgets ending partway through a loop iteration. On the iPhone, the clean build
also installed a fixture update through live virtual USB, retained its runtime
choice and documents, and launched it through its guest icon. A subsequent
native launch read the new counter written by touchHLE. Packages, media files
and the full guest filesystem remained accessible without restarting the host.

The pre-existing upstream Objective-C TestApp also passed **107/107 CLI
tests** through the portable interpreter on Windows. Those cover additional
Foundation, Objective-C and C-library behavior; they are desktop framework
tests, not physical-iPhone results.

The host tests additionally cover file isolation and locks, launch races,
installer validation/removal, runtime exits/faults, and audio resource cleanup.
Routing tests exercise bounded requests, stale sessions, idempotent
acknowledgements, native fallback, real file locks and unauthorized/replayed
requests. Native transport tests distinguish passive polling from connections
that are allowed to wake a sleeping guest.
Audio tests use a null output device to verify teardown, frozen playback
positions during pause, resume, and devices opened while paused. They do not
verify audible output on the iPhone.

The Mach-O loader selects ARMv6-compatible slices for apps and libraries. It
rejects ARMv7-only binaries before execution; the portable CPU does not provide
upstream touchHLE's ARMv7 execution support.
Bundled zlib, SQLite and libxml2 are rebuilt for ARMv6. The library smoke test
executes compression/decompression, database creation and queries, and XML
parsing through the interpreter. The loader follows transitive library
dependencies and deduplicates aliases before running library initializers.
The same fixture initializes the bundled C++ runtime and exercises its
allocation/deallocation entry points.

Geekbench 2.2.8 completed a full benchmark on the test iPhone in the offline
profile on build `b0714bec`. The run took about 19 minutes. The results page
was initially blank. Scrolling revealed the score and details, and Back
returned to the main screen. The document view now requests a redraw even
when the scroll position is unchanged. An ARMv6 test checks the first paint
without a scroll. The older fallback tests above predate this work.

Presentation ABI 3 reports the active viewport so portrait and landscape
frames can use the original 320 × 480 or 480 × 320 pixels. The host crops
the inactive border and supplies touch positions relative to that viewport.
The older ABI 2 still presents the full surface.

Presentation ABI 2 and later bracket each native GLES borrow with a host graphics gate.
Context creation, destruction and frame presentation use the same gate. On
pause or loss of host activity, it excludes the worker and drains every live
context before returning; startup and cleanup also wait until the gate reopens.
Raw GL calls must not escape the GLES borrow. The device checks above exercise
the integrated lifecycle but are not a long-duration interruption stress test.

## Earlier Legacy Store compatibility checks

All 20 selected ARMv6 app versions passed offline installation on the iOS 15.8.5
test phone. Runtime checks found shared failures in large-file transfers,
landscape frame presentation, resource bundles and Objective-C method lookup.
The file service now completes reads/writes across its 64 KiB transport frames;
the presenter rotates texture coordinates about their center so edge clamping
does not stretch a single row across the screen.

Build `b1182130` passed the touchHLE CI workflow and was installed on the phone.
Its retests establish the following, without claiming complete compatibility:

| App/version | Observed result |
| --- | --- |
| Fruit Ninja 1.0 | Correct landscape menu; New Game starts a round and reaches Game Over. Swipe scoring remains unverified. |
| Pocket God 1.0 | Correct landscape scene; adding characters and dragging one into the air work. |
| Skee-Ball 1.0 | Resource-bundle failure resolved; now stops at a superclass `+load` call. |
| Monopoly 1.1.13 | Bundle lookup failure resolved; now stops at `NSData` URL/options/error loading. |
| Paper Toss 1.0 | Method lookup failure resolved; now stops at `CGContextGetTextPosition`. |
| Ragdoll Blaster 2 1.0 | Selector lookup failure resolved; now stops at `class_getInstanceMethod`. |

The other tested versions were Angry Birds 1.0, Doodle Jump 1.0, Bowmaster 1.0,
Tetris 1.0.55, Battleship 1.0.6, Bejeweled 2 1.0, Plants vs. Zombies 1.0,
Tweetie 2.0, Facebook 1.0, Pandora 1.0, Skype 1.0.0, Google Mobile 0.1.337,
The Weather Channel 1.0 and IMDb 1.0.0. Their initial runtime tests encountered
missing APIs, CPU faults or loading stalls. None is counted as fully compatible.
No app archives or firmware are included in this repository.

The later Angry Birds loading abort was preceded by `EMFILE` from the offline
adapter's 64-handle ceiling. Both adapters now allow 256 concurrent handles;
the live-service test covers the ceiling, reuse after close, stale IDs and
disconnect cleanup. Build `121ccd77` was installed on the phone: Angry Birds
now reaches its menu and first level, responds to slingshot gestures and opens
the pause menu. Home returns to the launcher, but the shutdown log exposes a
missing `NSThread cancel` method. Later builds completed level 1 and saved the result.
The live helper is published under a new versioned executable path so existing
installations can upgrade safely.

The UIKit work adds read-only table data sources, visible-cell reuse, row
selection and scrolling, with `NSIndexPath` and `UITableViewController` support.
An ARMv6 fixture exercises 2,000 rows, variable heights, bounded cell creation,
reuse, programmatic selection, touch selection and cancellation. Table editing,
insertion animations, grouped styling and indexed navigation remain incomplete.
On the phone, build `3f3c252a` advances Doodle Jump 1.0 into gameplay and a
Game Over screen showing a score and high score of 217; its menu images were
still invisible. IMDb advances past table-controller creation and stops at
`CFGetTypeID`. These are narrower results than full app compatibility.
With `121ccd77`, Doodle Jump scored 371; closing and relaunching the app and
finishing a zero-point round still showed the saved high score of 371.

Bowmaster's later CPU fault was traced to a null import for
`NSFilePosixPermissions`. Foundation now exports that key and applies ordinary
permission bits through both file adapters, including newly created parent
directories. Offline catalog tests verify persistence after commit and reopen;
the live helper performs changes as the app owner. The live path requires the
`service-hle-v9` helper generation. Other file attributes and special mode bits
return errors rather than being silently ignored.

Build `c2f808ea` passed all touchHLE and core CI jobs and was installed on the
phone. Doodle Jump's Play, Scores and Play Again image buttons now render;
an offline round reached Game Over with score 593. Angry Birds reaches the
menu and level selector after a slow initial load; closing it advances beyond
`NSThread cancel` and exposes missing `pthread_exit` support. Battleship advances
beyond `CGDataProviderCreateDirect` and later fails during loading. Skee-Ball
advances beyond `+load` into Mono initialization, but gameplay is not verified.
Monopoly advances beyond `NSData` loading to `CGFontCreateWithFontName`; IMDb
advances beyond `CFGetTypeID` to `navigationItem`.

Bowmaster's retest exposed recursive creation trying to recreate the mounted
app container. Recursive creation now skips existing directories and preserves
their permissions; a transport regression test covers the mount root and new
nested directories. `NSError` supports description, domain and user-info
accessors so logging a filesystem failure does not itself stop the app.
Device verification of these follow-up fixes is pending.

Condition-variable waits now support relative deadlines and reacquire their
mutex before returning after a timeout. An ARMv6 fixture checks an otherwise
idle timed waiter, invalid times, and signal/timeout paths while another thread
holds the mutex beyond the deadline. These checks do not establish Bejeweled 2
gameplay compatibility.

A longer Skee-Ball run reaches an optional dynamic-symbol lookup during Mono
initialization. Dynamic lookup now searches external definitions in loaded
guest images, preserves Thumb addresses, and returns null with a per-thread
`dlerror` for missing symbols. Local definitions are not treated as exports.
Known framework handles are owned and reference counted; they no longer borrow
the caller's path string. The ARMv6 fixture covers guest functions and data,
private-symbol rejection, missing symbols, thread-local errors and repeated
open/close. Loading additional guest libraries at runtime and complete
library-scoped lookup remain unsupported; the Skee-Ball device retest is pending.

## Boundaries

Guest support currently targets the verified iPhone OS 3.1.3 SpringBoard
selectors. It never hooks the physical host's SpringBoard. Native launch
exclusion and authenticated, bounded file access are required for interpreted
execution; the host does not silently fall back to editing a mounted disk.

This remains a feature-branch build, not a claim of universal compatibility.
The device evidence includes open-source fixtures, the upstream framework demo,
and the limited real-app checks above; it does not establish broad compatibility.
Upstream framework gaps, ARMv7-only apps, audible quality across audio-route
changes, and host iOS versions other than the tested device must not be
presented as verified. The keyboard bridge covers insertion, deletion and
Return; full text selection, marked-text composition and secure-entry behavior
are not established by these tests.
