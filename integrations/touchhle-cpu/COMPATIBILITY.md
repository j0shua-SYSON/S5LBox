# touchHLE compatibility checks

## Apps preview on iPhone

These checks used an iPhone 6s Plus on iOS 15.8.5 and a stopped iPhone OS
3.1.3 profile. They cover the installed collection across several development
builds. The table records what happened in each test. It is not a guarantee
for other builds, versions, devices or entire playthroughs.

### Games

26 of 35 games responded to gameplay input. Two more reached a playable scene
with limited input checks. Seven stopped, stalled or failed before sustained
play. A short build ID identifies the test where recorded.

| Game | Version | Build | Observed on the phone |
| --- | --- | --- | --- |
| Angry Birds | 1.0 | `fe321321` | Cleared 1-3. Stars and access to 1-4 survived an update. |
| Aqua Forest | 1.1.3 | `dda0d6e7` | Drew water before and after rotating. The material picker had missing icons and offset taps. |
| Battleship | 1.0.6 | `dda0d6e7` | Resumed the board, fired at G7 and confirmed the correct peg after the opponent's turn. Slow loading. |
| Beer Pong U | 1.2 | `dda0d6e7` | Made two Lob throws with the tilt pad. The timer stayed paused. |
| Bejeweled 2 + Blitz | 1.0 | `a965fb80` | Two swaps raised the score to 20 in Classic. Paused and resumed. |
| Bowmaster | 1.0 | `dda0d6e7` | **Partial.** Moving targets and pause worked. Black boxes covered counters. Two-thumb shooting unverified. |
| Canabalt | 1.7 | `dda0d6e7` | Jumped, retried after 104 m and reached 264 m. |
| Crash Bandicoot Nitro Kart 3D | 1.0 | `dda0d6e7` | Steered, hit a barrier, paused and resumed a race. |
| Chopper | 1.3.1 | `dda0d6e7` | Resumed a mission, turned, changed altitude and paused. |
| Cro-Mag Rally | 3.0.3 | `dda0d6e7` | Drove forward and reversed. A 30° resting angle leveled the road. |
| Doodle Jump | 1.0 | `fe321321` | Recovered from an offline scores error. A new run retained the best score after an update. |
| EDGE | 1.62 | `fe321321` | Resumed Training 2, moved by swiping and respawned after a fall. |
| Enigmo | 4.1 | `fe321321` | Solved level 1, saved, closed and continued at level 2. |
| Fieldrunners | 1.6.2 | `462b6242` | Resumed four towers, upgraded, placed another and reached round 5. Save & Quit was slow. |
| Flight Control | 1.9.2 | `462b6242` | Landed a plane, saw results and retained the high score after relaunch. |
| Fruit Ninja | 1.0 | `462b6242` | Sliced fruit, reached results and scored again after Retry. |
| iCopter | 1.4 | `462b6242` | Short and long holds changed altitude. Restarted and beat the earlier best. |
| Labyrinth | 1.9.1 | `fe321321` | **Blocked.** Stayed on the intro. A button tap caused an error. |
| Minigore | 7.0 | `462b6242` | Tested movement and fire separately, reached Game Over and returned to New Game. |
| MONOPOLY | 1.1.13 | — | **Stalled.** The title animated, but no menu appeared after 90 seconds. |
| Paper Toss | 1.0 | `6d1f49cd` | Two throws scored against changing wind on Easy. Best score 2 survived a relaunch. |
| Pocket God | 1.0 | `462b6242` | Added and dragged characters, paused, resumed and added another. |
| Plants vs. Zombies | 1.0 | `6d1f49cd` | **Blocked.** The loading bar filled, then the game stopped on a directory creation error. |
| R.Thunder | 1.0 | `fe321321` | Steered both ways in Quick Race. Rotation persisted after updating. |
| Ragdoll Blaster 2 | 1.0 | — | **Blocked.** Memory error at startup. |
| Rolando | 1.9 | — | **Blocked.** An unexpected notification caused an error at startup. |
| Skee-Ball | 1.0 | `fe321321` | Played nine balls, replayed and retained a ticket after updating. Leaderboard offline. |
| SPACE DEADBEEF | 1.01 | — | **Blocked.** The first stage appeared and stopped within seconds. |
| Super Monkey Ball | 1.01 | `462b6242` | Resumed stage 2, steered, accelerated and collected three bananas. No completed stage checked. |
| Super Monkey Ball Lite | 1.0 | `462b6242` | Calibrated at 25° and steered in the tutorial. No completed stage checked. |
| Tap Tap Revenge | 1.7 | `fe321321` | **Blocked.** Stopped during startup. |
| Tetris | 1.0.55 | `462b6242` | Resumed Marathon, moved, rotated and dropped pieces. Pause worked. About 88 seconds to the menu. |
| Touchgrind | 1.4.1 | `462b6242` | **Partial.** Steering, zoom, pause and restart worked. Two-finger tricks unverified. |
| Trace | 1.3 | `fe321321` | Times through level 4 survived an update. Drew a bridge in level 5. Back did not respond there. |
| Trism | 1.4 | `462b6242` | Resumed at 140 and matched triangles to reach 180. |

### Ten non-game apps

This sample uses the [Legacy Store Top Free iPhone chart](https://legacystore.app/charts)
for June 1, 2010, in chart order among the available compatible archives
selected for testing. Tests started on `fe321321` with follow-ups on
`ed5c1f7c`, `6d1f49cd` and `cf7f071b`. Tests ran offline with sound muted and no accounts. Opening
a screen does not verify the service.

| App | Version | Observed on the phone |
| --- | --- | --- |
| Textfree | 1.01 | Stopped on a missing address book function at startup. |
| Mirror in Your Pocket | 1.4.2 | Showed a framed dark mirror, accepted taps and reopened. No camera tested. |
| Twitter | 2.0 | Stopped while preparing the accounts table. |
| Facebook | 1.0 | Opened the sign-in form, accepted typing and deletion, switched fields and reopened. |
| Pandora Radio | 1.0 | Stopped while loading a search bar. |
| PingChat! 2 | 2.0.2 | Stopped on a missing address book function. |
| Phone Security Theft Protection | 2.4 | Stopped while loading a settings table. |
| Air Horn | 2.4 | Showed a horn, accepted taps and reopened. Sound unverified. |
| Bing | 1.0.0.0 | Stopped while setting up proximity monitoring. |
| Skype | 1.0.0 | Memory error at startup. |

### Follow-up checks

On iPhone build `beb85e1a`, Geekbench 2.2.8 completed its offline benchmark
in about 13 minutes. The result list scrolled and Back returned to System
Information. The update preserved the Easy high score in Paper Toss, all
three earned star ratings in Angry Birds and access to level 1-4.

Separate desktop interpreter checks reached the Dictionary search field
and The Weather Channel's location search. iHandy Level opened and responded
to Hold. These checks did not verify live services, sensor accuracy or
the same behavior on iPhone.

### Earlier test plan and results

The following tables preserve earlier checks and failures for comparison.
The [integration notes](README.md) describe the original Legacy Store sample
and how to use rotation and tilt.

A pass requires the listed functions, readable graphics, responsive input,
sustained use without a crash or stall, and save/relaunch checks where applicable.
Record startup and interaction delays separately. Installation or a splash screen
alone is never a pass. Results apply only to the exact version and tested build.

The initial device baseline uses build `d9052b50`, an iPhone 6s Plus running iOS
15.8.5, and an offline iPhone OS 3.1.3 profile. The guest OS is not booted.
Archives and private test logs are not distributed in this repository.
An early 40-app desktop startup sweep used `00d5abae` with a shared OpenAL
library on Windows. Thirteen apps remained running for 25 seconds; the other
27 encountered a startup failure. These observations identify blockers and do
not establish functionality. Device results below identify their tested build.

#### Earlier utilities

| App | Version | Required functional checks | Observed result |
| --- | --- | --- | --- |
| PCalc RPN Calculator | 2.3.3 | Arithmetic, scientific and RPN operations; settings persist | On `65f7d7a1`, startup reached an undo manager subclass and stopped. |
| Convertbot — The Amazing Unit Converter | 1.6.1 | Convert units and switch categories; saved choices persist | On `65f7d7a1`, startup reached a missing collection callback. |
| Units - Unit Converter for your iPhone | 1.9.1 | Convert length, mass and temperature; navigate categories | On `a182cfec`, the screen stayed black for two minutes. A tap did not reveal controls. Home returned to Apps. |
| Flashlight RGB | 1.0.2 | Change RGB controls and restore saved color | On `e7db5a0a`, swipes changed the color from cyan to blue to white. It reopened on white. Persistence of a non-default color still needs checking. |
| iHandy Level Free | 1.60.0 | Tilt response, calibration and saved calibration | Desktop startup: missing NSCalendar. |
| Clock | 2.0.2 | Clock updates, settings and timer behavior | On `e7db5a0a`, Info opened and the analog selection survived Home and relaunch. On `a182cfec`, local time matched the phone. The timer remains untested. |
| Notes | 1.0 | Create, edit, delete and reopen a saved note | The importer rejected the archive because its identifier is reserved for the system Notes app. |
| ToDo | 2.0 | Create, complete and edit tasks; relaunch persistence | On `b3e0041b`, startup stopped at NSPersistentStoreCoordinator. |
| SketchBook Mobile | 1.5 | Draw, undo, save and reopen a sketch | On `e7db5a0a`, the terms screen appeared. The test ended there. Drawing and persistence remain unverified. |
| Good Reader (large PDF viewer) - read big PDF files with reflow | 3.8.1 | Open a local document, navigate pages and remember position | Desktop startup: guest CPU memory fault; cause unconfirmed. |
| Stanza | 3.2 | Open an offline book, turn pages and save position | On `c708b57a`, startup stopped while setting the selected tab index. |
| Brushes - iPhone Edition | 2.2.2 | Draw, undo and reopen saved artwork | On `b3e0041b`, Gallery loaded all four example paintings. Creating a painting stopped at a forwarded drawing command. |
| Color Splash | 1.6.2 | Import a test image, edit and save the result | On `b3e0041b`, startup stopped at a dictionary capacity assertion. |
| Recorder | 1.1.1 | Record, play back, rename and reopen a recording | Desktop startup: missing UINavigationBar. |
| iTalk Recorder Premium | 1.0.4 | Record, play back and reopen saved audio | Desktop startup blocked: missing navigationItem. Replaces the non-Premium archive, which failed duplicate-path validation. |
| Merriam-Webster Dictionary | 1.2.1 | Offline word lookup, definitions and navigation | Desktop startup reaches a missing UIColor pattern image method. |
| Batterie Gratuite HD | 2.24 | Battery state updates and settings navigation | The desktop build reaches the animated battery view. Several labels overlap. Battery readings and settings have not been verified. |
| Ruler | 1.1 | Switch units and measure using the ruler | On `b3e0041b`, both scales rendered. A drag changed 1.50 in / 3.81 cm to 2.01 in / 5.10 cm. The lock prevented changes until unlocked. Physical scale accuracy is unverified. |
| Convert ~ the unit calculator | 1.0.1 | Arithmetic and unit conversion; history or choices persist | Desktop startup: missing NSNumberFormatter. |
| WiFi HD FREE (Wireless Hard Disk Drive) | 1.2 | Transfer a local file and reopen it | Desktop startup: missing UINavigationBar. |

#### Earlier games

| App | Version | Required functional checks | Observed result |
| --- | --- | --- | --- |
| Super Monkey Ball | 1.01 | Steer through a complete stage; restart and save progress | On `a9fdf85a`, Continue opened stage 2. The tilt pad at 25° let the ball accelerate and turn. Continue worked after falling off. Finishing a stage remains unverified. |
| Crash Bandicoot Nitro Kart 3D | 1.0 | Complete a race, pause/resume and retain progress | On `a182cfec`, Quick Race responded to left and right steering with the optional tilt pad. Pause and Resume worked. Race completion and persistence remain unverified. |
| Rolando | 1.9 | Complete a level using touch and tilt, then resume saved progress | On `4d0c96da`, startup reached an error handler but the receiver did not understand the domain selector. |
| Labyrinth | 1.9.1 | Tilt through a maze, calibrate and restart | On `c708b57a`, the initial instructions stayed up for over three minutes while the app wrote artwork and its registry. No playable maze or tilt input appeared. Home took 2.7 seconds. |
| Cro-Mag Rally | 3.0.3 | Complete a race, pause/resume and retain settings | On `a9fdf85a`, rotating the phone during course selection preserved the menu. Jungle loaded, acceleration moved the car past the start line, and the game resumed after a collision and after pausing. Race completion and settings persistence remain unverified. |
| R.Thunder | 1.0 | Complete a race; responsive steering and pause/resume | On `4d0c96da`, Quick Race reached over 150 km/h. Steering, pause, resume, restart, a checkpoint time bonus and Game Over worked. On `c708b57a`, the tilt pad steered the car. Finishing a race remains unverified. |
| Enigmo | 4.1 | Solve a level, manipulate tools and reopen saved progress | On `7533f055`, placing and rotating the drum redirected water and completed level 1 with 4,090 points. Save and Continue stopped at a fixed-capacity string assertion. |
| Touchgrind | 1.4.1 | Multitouch tricks, scoring, pause/resume and score persistence | On `91f29d67`, Competition with the Noob board ran until the timer expired. Pause, resume and restart worked. Two-finger tricks and scoring remain unverified. |
| Edge | 1.62 | Complete a level, precise controls and saved progress | On `c30fa4e2`, level 1 rendered and swipes moved the cube over steps. A shared playthrough collected all four prisms with zero deaths. After Home and relaunch, Continue opened level 2 (Training). |
| Canabalt | 1.7 | Sustained run, jumping, restart and saved high score | On `54e9c8ae`, a jump cleared the first gap and the run reached 180 m. Retry, pause, Resume and Exit worked. Local Scores retained the run and earlier 104 m scores, and Back worked. |
| Fieldrunners | 1.6.2 | Build and upgrade towers through several waves, then resume | On `e7db5a0a`, four towers were placed in Grasslands. Pause, fast-forward and Save & Quit worked. Reopening and resuming restored all four towers. Loading took about 45–55 seconds. See the older cache notes below. |
| Minigore | 7.0 | Movement and firing through sustained combat; restart | On `a9fdf85a`, the move and fire controls worked in Dark Forest. The character screen still showed 10 kills after Home and relaunch. |
| iCopter | 1.4 | Sustained flight, restart and saved high score | Device build cf7c00bf: transitions now complete; short flights render and touch holds/releases work. Collisions return to the title normally. Score 122 survives Home and relaunch. Longer play and frame pacing remain unverified. |
| Flight Control | 1.9.2 | Draw landing paths through a session; saved score | On `4d0c96da`, two routes were drawn and a collision led to results. A switch covered the runway and unexpected keyboard input interfered with play. |
| Tap Tap Revenge | 1.7 | Play a bundled song, timing/scoring and restart | On `7533f055`, Continue at the welcome screen stopped at URL percent encoding. |
| Trism | 1.4 | Complete a puzzle session and retain progress | On `a9fdf85a`, Infinism resumed at 90 points. A swipe reached 100. After relaunch, another swipe at 90° reached 140. Home and Continue restored the board and score. |
| Aqua Forest | 1.1.3 | Draw and interact with a physics scene; complete a level | Device build b6082ad3: category and level menus work; touch-tutorial scenes respond to swipes, and a drawing tutorial displays water drawn with a sustained stroke. The material picker opens but clips some labels. Level completion, saved progress, sustained frame pacing and audio remain unverified. |
| Chopper | 1.3.1 | Complete a mission, steer/fire and pause/resume | On `ffc80772`, a saved mission resumed. The tilt pad lifted the helicopter, moved it right and turned it left. The fire button highlighted and pause opened. A complete mission remains unverified. |
| SPACE DEADBEEF | 1.01 | Sustained gameplay, firing, pause/resume and restart | On `a9fdf85a`, Game Start opened the first stage at 90°. A memory error stopped play within nine seconds, including a run with no further input. |
| Trace | 1.3 | Draw paths, complete a stage and retain progress | On `e7db5a0a`, drawing, moving and jumping completed World 1 level 3 and opened level 4. On `23a5d292`, the level 1 time survived relaunch and reinstall. |

#### Earlier additional iPhone tests

| App | Version | Observed result |
| --- | --- | --- |
| Angry Birds | 1.0 | On `b0714bec`, level 1 reached 31,080. On `e6e719ea` the high score, two stars and unlocked level 3 remained. Two shots at 90° completed the level again with 19,160. Initial loading still takes tens of seconds. |
| Super Monkey Ball Lite | 1.0 | On `a182cfec`, the optional tilt pad at 25° held the calibration target for five seconds. Forward movement advanced the tutorial to the right-turn instruction. Completing a stage and physical tilt remain unverified. |
| Beer Pong U | 1.2 | On `ffc80772`, menu taps worked at all four screen angles. In Time Attack the rotated tilt pad charged and released a Lob. Reset Rotation worked during pause, but the game clock advanced on resume. Scoring remains unverified. |
| Doodle Jump | 1.0 | On `a182cfec`, tilt steering reached 1,266. On `e6e719ea`, a rotated run reached 511, then resumed after Reset Rotation and reached 912. |
| Fruit Ninja | 1.0 | On `e7db5a0a`, swipe input cut fruit and improved the best score from 36 to 40. Retry and pause worked. |
| Pocket God | 1.0 | On `e7db5a0a`, the add button created two characters and dragging moved a character. |
| Tetris | 1.0.55 | On `e6e719ea`, Marathon reopened at 74 points. Moving and dropping pieces at 90° reached 111. Pause, Reset Rotation and Resume worked. Startup took about 100 seconds. |
| Geekbench | 2.2.8 | On `54e9c8ae`, the offline benchmark completed in about 15 minutes. Results scrolled and Back returned to the start. Nothing was uploaded. |
| Battleship | 1.0.6 | On `ffc80772`, the keyboard accepted a name and Classic opened. A ship dragged to the selected squares after a quarter turn. After Reset Rotation, a shot at E5 landed on E5, the opponent took its turn and the menu reopened. Loading to name entry took about 105 seconds. |
| Bowmaster | 1.0 | On `65f7d7a1`, Tutorial opened the shooting range. The transition left repeated text on the screen. A successful two-finger shot remains unverified. |
| MONOPOLY | 1.1.13 | On `a9fdf85a`, the title animation ran, but no playable menu appeared within three minutes. |
| Plants vs. Zombies | 1.0 | On `c708b57a`, the screen stayed black after 140 seconds. Home worked. |

## Earlier runtime investigations

These notes follow individual fixes in development order. A later build in
the tables above supersedes an earlier result for the same app.

Thread exit now runs Darwin cleanup handlers and thread-local destructors before
waking joiners. Normal return and explicit `pthread_exit` use the same cleanup;
exiting the main thread leaves other workers running. `NSThread` remains retained
until completion, including explicit exit. ARMv6 regression fixtures pass locally.

Double floating-point classification is implemented; `nan()` uses the double
return ABI, and `hypot()` avoids premature overflow and underflow. ARMv6 math
checks pass locally. These checks do not yet establish PCalc functionality.

Objective-C method lookup and replacement, current-app preference conversion,
hexadecimal scanning, run-loop cancellation, and checked formatting now have
passing ARMv6 regression fixtures. A targeted desktop startup check progresses
past the original failures in PCalc, Convertbot, Rolando, Labyrinth, and
Fieldrunners, but each still has a later failure. None is a functional pass.
Host method type encodings and preference domains for other applications remain
unsupported. The desktop graphics failures require separate device diagnosis.

Link-time strings and booleans no longer invoke guest class initializers before
`+load`. First instance messages now initialize constant-object classes; reentrant
and concurrent initialization are covered by the ARMv6 startup fixture. Runtime
class lookup returns nil for unavailable classes, and nil selector conversion is
handled. The Core Foundation version constant has the correct double layout.
Screen-mode size and identity have regression coverage. These checks pass locally;
the corresponding app paths still require device verification.

On device build `60bd8788`, Angry Birds 1.0 reaches its first level and Home returns
to the launcher in 3.5 seconds after loading. Closing during loading took much
longer in a separate attempt; that remains unresolved. This is a regression check
for an original app, not one of the 40 additional compatibility passes.

Instance-variable lookup, type encodings, offsets, inherited lookup, list ownership,
and manual-reference-counted object ivar access pass ARMv6 regression checks and
CI on `b065e116`. On the physical iPhone, Clock 2.0.2 now reaches its splash screen
and subsequently fails on `Preferences valueForKey:`. Convertbot 1.6.1 on
`af788f74` progresses to missing `AudioServicesAddSystemSoundCompletion`.
Neither observation establishes functional compatibility.

Trace 1.3's device stack overflow was traced to MP3 files being exposed as linear
PCM: its streaming callback computed a zero packet count and recursively retried
the read. MP3 packet handling and audio completion callbacks were added in
`6fb1e3b7`. The ARMv6 audio fixture on `39dfa4bd` passes playback, pause/resume,
packet boundaries, EOF, reset, completion callbacks, PCM conversion, and invalid
AVAudioPlayer input checks in macOS CI. Device build `39dfa4bd` reaches Trace's
world and level menus, but selecting a level exposes unsupported asynchronous
queue disposal. A deferred disposal path now drains active queues and suppresses
all subsequent callbacks; its regression fixture passes CI, and device build
`dd948eb4` loads the first level. Callback file reads now free guest scratch memory,
accept partial reads, and report malformed input through error codes. These
checks also pass CI and a Windows build with an isolated shared OpenAL library.
The Windows desktop audio fixture separately crashes in OpenAL initialization's
native `std::call_once`/`pthread_once` path, before playback decoding. Desktop
access violations must not be treated as proof of the same failure on iOS. The
isolated shared-library build avoids that local toolchain failure.

Basic key-value getters, setters, and nested key paths pass local ARMv6 tests,
including inherited ivars, numeric boxing/unboxing, common Core Graphics structs,
typed host accessors, nil and undefined-key overrides, setter precedence, and
retain/release ownership when replacing object ivars. Collection proxies and
arbitrary struct encodings remain unsupported. Clock's device retest confirms
progress to the separate missing key-value observation API.

Client vertex/color/normal/texture-coordinate pointers are now translated at draw
time, preserving disabled pointers, VBO offsets, per-texture-unit state, and
context isolation. Invalid array parameters and empty draws no longer panic.
An ARMv6 rendering fixture verifies pixels, fixed-point arrays, pointer queries,
and state restoration on the Windows OpenGL backend and in macOS CI. Both CI
workflows pass. On the iPhone, Crash Nitro Kart's Quick Race now renders and runs
past its previous crash, including working pause and options menus.

The `rand48` family now implements Darwin's 48-bit generator, independent global
and caller-owned seeds, configurable coefficients, and the static `seed48`
return buffer. ARMv6 checks pass for known sequences, signed and floating-point
returns, seed aliasing, coefficient reset, and independence from `rand()`.
Both CI workflows pass, and Cro-Mag Rally reaches race rendering on the iPhone.

Filesystem-stat queries now accept existing paths outside Documents and report
invalid paths, pointers and descriptors through errno. `fstatvfs` shares the
descriptor path, maps Darwin mount flags to POSIX flags, and reports count
overflow. ARMv6 regression checks pass locally. Volume capacity remains a
virtual compatibility value; the filesystem service does not yet supply actual
volume statistics.

System queries distinguish legacy numeric OIDs from named 64-bit properties,
support Darwin's four-byte numeric output conversion, and return errno for
unknown queries, invalid buffers, read-only writes and insufficient space.
Page size, memory size, CPU frequency and kernel-revision ABI checks pass in
the ARMv6 fixture. The hardware values describe the emulated environment.

Guest alerts now create a modal window with tappable buttons, copied titles,
weak delegates, and presentation/dismissal callbacks. ARMv6 tests cover variadic
buttons, real control events, nested windows, and callbacks that dismiss or
reopen the alert. Presentation animations and text-entry alert styles remain
unsupported; Cro-Mag Rally's pause menu still needs a device retest.

Bundle enumeration includes the main bundle and instantiated resource bundles,
excludes frameworks, and returns an independent array. The ARMv6 resource and
ownership fixture passes locally; Merriam-Webster still needs other APIs.

Repeated input now releases temporary touch sets and event objects, including
duplicate presses and cancelled drags. Hidden windows no longer intercept
touches. A local 200-cycle ownership test checks event destruction and stable
view reference counts; physical-device sustained-use checks remain pending.

The touchHLE CPU adapter now supplies checked plain-RAM mappings to the core's
existing instruction/read/write caches. All mappings are invalidated when a CPU
batch returns, so framework calls can unmap or replace memory safely. Callback
fallback remains available for refused mappings. C and Rust checks cover faults,
permissions, changed backing and self-modifying code. This uses no generated
code or executable allocation. All three CI workflows pass. The first device
comparison improves Angry Birds loading; other apps still need timed checks.

File reads now handle short resources without requiring the unused destination
range to be mapped. Reads and writes also support adjacent guest mappings backed
by separate host allocations, reject invalid ranges through errno, and preserve
position and errors for pread/pwrite. Local unit and ARMv6 checks pass for EOF,
oversized fread, invalid buffers and descriptors, split mappings and positioning.
Both CI workflows pass. Beer Pong U now starts Time Attack on the iPhone.

Landscape alerts now counter-rotate their contents. Showing a window captures
the preceding fullscreen GL frame once for composition, including paused games.
The ARMv6 graphics fixture checks context switching, preserved framebuffer and
renderbuffer bindings, unchanged pixels, and deleted-buffer handling. Normal
fullscreen presentation retains its direct path. Cro-Mag's appearance needs a
device retest. The subsequent 6fde244b device check confirms the upright dialog
and preserved race background, but exposes a separate failure on Resume.

Sort descriptors now compare key paths or whole objects with a chosen selector,
reverse ordering, and sort arrays by multiple keys. ARMv6 checks pass locally for
numeric and case-insensitive comparisons, nested keys, nil values, copied keys,
immutable results, ties, empty descriptor lists and reversed order. iCopter's
desktop startup advances to the separate missing toolbar API. Block comparators
and descriptor archiving are not implemented.

Programmatic toolbars now lay out title/image buttons, custom views, fixed spaces
and flexible spaces, resize their contents, and deliver actions with the bar item
as sender. ARMv6 tests cover touch activation, disabled and nil actions, explicit
targets, responder-chain dispatch, callbacks that remove items, and items that
outlive the toolbar. System items use text labels; original system artwork,
insertion animations and NIB item decoding are not implemented. The three app
startup retests above establish progress, not functional compatibility.

Cro-Mag's Resume failure was reproduced on the iPhone and traced to dismissal
notifying a delegate released by the click callback. Alerts now retain the
assigned delegate only for the active callback sequence. An ARMv6 fixture
reproduces the original failure and passes after the fix, including release
during programmatic dismissal. Both CI workflows pass on 1f8d4c8e. The device
retest confirms Resume, a second pause, and End Game without the original panic.

The single-precision hypotf entry point now uses a scaled hypotenuse calculation.
ARMv6 checks pass for ordinary values, large and tiny inputs, signed zero,
infinity and NaN. Aqua Forest progresses beyond this missing function but still
fails later during guest execution.

Rectangular redraw invalidation now schedules the existing deferred full backing
store redraw for nonempty regions intersecting view/layer bounds. ARMv6 checks
cover coalescing, empty and outside rectangles, partial overlap and direct layer
invalidation. Transition action and direction string constants are also exported
and checked. SketchBook progresses to its archive handling, and Aqua Forest to
implicit transaction handling. Partial backing-store redraw and transition
animation rendering are not implemented by these changes.

Animation transaction property access now creates an implicit transaction when
needed. Flush defers while an explicit transaction is open, and timing functions
are retained for the transaction lifetime. ARMv6 checks cover default and changed
settings, custom values, replacement, nested flush, reset and ownership. Aqua
Forest progresses to the separate unsupported transition rendering path.

Keyed archives now support sequential object entries alongside named keys,
including escaped dollar-prefixed keys, per-object ordering, nil, shared identity
and cycles. Unarchiving releases its internal reader while preserving returned
objects. Number encoding covers floating-point and signed/unsigned integer
variants. ARMv6 round-trip checks cover nested objects, mixed keys, lifetime,
cycles, large integers and fractional values. SketchBook advances to NIB toolbar
item decoding; this does not yet establish working sketch persistence.

Programmatically initialized image views and labels now ignore touches by
default, as UIKit specifies. Explicitly enabling interaction remains supported.
An ARMv6 test verifies that an image-view subclass with empty touch handlers no
longer blocks the underlying receiver, and that opting in restores hit testing.
iCopter uses this overlay pattern. Device build cc5d2bb6 confirms that input now
reaches game-start code, exposing missing CATransition subtype support.

NIB toolbars now decode bar-item titles, images, enabled state, tags, styles,
widths, system items and custom views, along with toolbar appearance and items.
NIB event connections assign bar-button targets/actions and release their
retained references on destruction. ARMv6 checks cover decoding, layout,
disabled actions, enabled actions and connection ownership. SketchBook advances
to geometry dictionary serialization; this is startup progress, not a drawing
or persistence pass.

Core Graphics geometry dictionaries now serialize and restore points, sizes and
rectangles with numeric components and CF Create ownership. Native iOS 15.8.5
probes confirmed the flat key format and sequential decoding of missing fields;
ARMv6 checks cover negative dimensions, ownership, archive round trips, mixed
numeric values and incomplete dictionaries. SketchBook advances to navigation
controller configuration. These checks do not establish its drawing support.

Transition animations now have separate slide/fade rendering, direction and
progress properties, and copies with independent playback state. The compositor
retains outgoing render trees and freezes their texture versions when content
changes. It releases unused textures after those trees are no longer referenced.
An ARMv6 desktop visual fixture completes push, move-in, reveal and fade, then
checks cancellation; completion callbacks remove and replace their own animation.
Foundation checks also cover copied properties and retained-value ownership.
iCopter's iPhone retest on cf7c00bf reaches flight and restart; a high score of
122 survives Home and relaunch. This is short interaction and persistence
coverage, not a sustained-play or frame-pacing measurement.

Transition visuals are not pixel-identical to Core Animation: translucent
subtrees use per-layer alpha, arbitrary rotations use rectangular clip bounds,
and the direct fullscreen OpenGL path does not supply an outgoing cached tree.
Opaque, compositor-rendered scenes have the outgoing texture available. Custom
transition filters and keyframe animation rendering remain unsupported.

Progress views now decode their NIB state, clamp progress to the documented
range, and draw default/bar tracks that update when progress decreases or the
view resizes. ARMv6 checks cover properties, missing archive keys and actual
empty/partial/full track pixels. Shading approximates the legacy controls;
pixel-identical UIKit assets and newer animated progress APIs are not provided.

Table cells retain normal and selected background views, keep them behind the
content, and size them during layout. Selected backgrounds enter and leave the
hierarchy with selection/highlighting; reuse clears those states. ARMv6 checks
cover replacement, nil, self-assignment, layering, resizing and retained-view
cleanup. These changes address Aqua Forest's observed menu-construction failure;
selection fades and complete legacy cell styling remain unimplemented.

String scanners now fail at end-of-input without replacing the output string;
scanning an empty match also fails. ARMv6 checks cover a bounded replacement
loop, absent and adjacent delimiters, skipped whitespace, null output pointers
and UTF-16 positions. This fixes Fieldrunners' unbounded startup replacement
loop; it does not establish the game's functionality.

NSThread main-thread lookup shares the same object as currentThread on the main
thread, including when a worker requests it first. Thread-targeted selectors use
the target's existing run loop, with synchronous same-thread delivery and
queued asynchronous delivery. Delayed-request cancellation leaves these
cross-thread messages intact. ARMv6 checks cover identity, FIFO delivery,
worker-to-main and main-to-worker waiting, class targets and retained-object
cleanup; the existing cancellation/exit suite also passes. Custom run-loop
modes and dispatch to threads that have not started or have exited remain
unsupported.

UIImagePNGRepresentation encodes the existing CGImage pixels as ordinary PNG
and returns autoreleased NSData. It converts premultiplied alpha without
changing the source image. Rust and ARMv6 fixtures check round-trip pixels,
transparency, row order, and nil/empty-image handling. The 71 active Rust unit
tests pass; four pre-existing tests remain ignored. This covers the runtime's
existing 8-bit RGBA image representation, not additional UIImage orientation
or bitmap-format support.

NSDictionary valueForKey: now forwards nil keys to objectForKey: without trying
to convert nil into a host string. ARMv6 tests cover empty, populated and mutable
dictionaries. Native Foundation on the iOS 15 test device also returns nil for
the empty and populated cases; that reference is not an iPhone OS 3 measurement.

The default file manager now has a stable shared lifetime, following Apple's
[archived singleton description](https://developer.apple.com/library/archive/documentation/General/Conceptual/DevPedia-CocoaCore/Singleton.html).
Fieldrunners releases this shared object while checking its texture-cache
version; that previously left resource lookup pointing at a freed object.
ARMv6 checks verify shared identity across retain/release and pool drainage,
while independently allocated managers retain and deallocate normally. This is
a legacy singleton compatibility policy, not a measured iPhone OS 3 retain-count
match; modern Foundation does not necessarily tolerate releasing its default.

Offline disposable app-cache writes now share bounded transactions instead of
rebuilding and publishing the whole HFS catalog for each file. Read-only closes
do not flush unrelated pending changes. Ordinary writable-file closes, explicit
fsync, session close and the 16 MiB buffer threshold still publish pending data;
renaming a file across the cache boundary also publishes it. Real inode ancestry
determines cache eligibility, including open files moved into Documents.
The filesystem suite passes 1,481 checks, and both core and touchHLE CI pass on
6c8c452d. The Fieldrunners observations above verify a real loading improvement,
but do not measure a completely empty cache or establish gameplay compatibility.

The follow-up file-lifetime fix releases unlinked or replaced buffers after their
last open handle closes. Replacing a file with no open handles no longer retains
its old contents until the app exits. New tests also cover deleting freshly
buffered files before their data forks are published. The filesystem suite passes
1,522 checks, with core and touchHLE CI passing on 1d72f4b5. Device build 4e3ec07d
includes this fix and completes Fieldrunners' warm startup and normal Home closure;
the repeated-replacement memory bound is verified by the filesystem tests.

Keyed archivers now accept caller-owned mutable output, preserve its existing
prefix, and finish idempotently. NSDate values and primitive boolean, floating
point and signed integer fields round-trip through binary archives. ARMv6 checks
cover ownership, shared objects, negative dates, exact 64-bit integers and repeated
finish calls; touchHLE CI passes on ad3bdfa0. These changes advance Fieldrunners
and Chopper to the later failures listed above; they do not establish complete
save-game compatibility.

NSScanner now parses decimal floating-point values, including signs, exponents
and BMP Unicode decimal digits. Failed scans preserve the output and original
UTF-16 position. ARMv6 checks cover rollback, overflow, underflow and null outputs;
both CI workflows pass on 4e3ec07d. Fieldrunners progresses past this API on device.

NSDateFormatter now provides English Gregorian date/time styles and common
explicit format fields, owns copied formats and retained timezones, and handles
dates outside the 32-bit POSIX timestamp range. The local ARMv6 Foundation suite
passes on 101c3562, including style changes, quoted literals, millisecond rollover
and timezone ownership. Configurable locales/calendars and general timezone data
remain outside this change. Device build 52d6dcea verifies Chopper's save-slot
display and save/load across closing and reopening the app, as recorded above.

Image loading now preserves whether the source has an alpha channel. Opaque
JPEGs and RGB/RGBX images report padding rather than premultiplied alpha;
copies, crops and PNG exports retain that distinction. RGBX snapshots normalize
unused bytes to opaque pixels without changing the caller's buffer. The change
includes Rust decoding tests and an ARMv6 fixture for image metadata, copying,
cropping, export and padding. Local image tests and the ARMv6 Foundation suite
pass, and both core and touchHLE CI pass on 3f2ea14f.

On device build b0714bec, Fieldrunners 1.6.2 had an empty but tappable map
chooser on an older test profile. The same IPA installed offline in a new
profile showed all the thumbnails, labels and close button. Scrolling worked
and the chooser still rendered after closing and reopening the game.
On the older profile, long-pressing Fieldrunners in Apps and choosing **Clear
Cache** removed the generated textures. The files under Documents and
Preferences matched their previous hashes. The next launch rebuilt the
textures and restored the map chooser. This first launch takes longer than
subsequent launches.

## Offline checks on iPhone build 90738e2f

Canabalt reached gameplay and stopped at 104 m. Home returned to Apps.
Bowmaster reported a missing `sigaltstack` call. Battleship took over a
minute to load and then reported a missing `AudioFileStreamParseBytes`.
In both cases Home returned to the launcher. On build b0714bec, Bejeweled 2
showed a black screen after the loading image. It also presented black
frames for over two minutes on the desktop runtime.
