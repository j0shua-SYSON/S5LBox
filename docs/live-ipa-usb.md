# Live IPA installation

To install on a stopped machine, use the [Apps tab](apps.md). The two
installation paths share the machine's disk. Apps takes exclusive access
while iPhone OS is off. This page describes the running guest.

Live installation is available from **Machine Settings > Install IPA**.
The IPA library remains in `Documents/IPAs`; importing a file must never
automatically install it. The target is one app at a time, through the running
guest's own AFC and `com.apple.mobile.installation_proxy` services.

The library displays each app's icon from its IPA, including legacy optimized
PNG icons. Artwork loads in the background; missing or unreadable icons use a
placeholder. Importing or previewing artwork never installs the app.

## Current boundary

- The old USB model only supplied configuration registers. The new
  device-mode DWC2 model handles RAM DMA, EP0 SETUP/data/status, bulk packets,
  short transfers, ZLPs, NAK/STALL, endpoint interrupts and VIC0 line 19.
- `usb_host` requests descriptors from the guest and selects its usbmux
  interface. It contains no fabricated descriptors and does not edit HFS.
- The virtual cable drives both DWC2 B-session-valid and PCF50635 USB supply
  status/insertion/removal events. No physical USB or global host driver is used.
- Virtual USB is enabled for new app boots unless explicitly disabled in saved
  options. The desktop harness baseline remains off for reproducible replay.
  Older saved sessions need a full shutdown and fresh boot to acquire the nub.
- Snapshot v33 includes all modeled USB registers and DMA cursors. V32 has an
  exact migration: its sole USB register is retained, all new state is disabled.
  Restoring an old running guest does not acquire a new device tree.
- The host session is not a snapshot. The app reconnects its virtual cable on
  restored USB guests; future upload/service requests must fail on that boundary,
  never silently resume a half-completed installation.

## Validation, not claims

Unit coverage includes guest RAM bounds, real IRQ routing and W1C behavior,
multi-packet DMA, control phases, snapshot continuation, v32 migration and a
small independent synthetic USB gadget for host-enumerator protocol tests.
Synthetic enumeration does not prove Apple firmware enumeration.

The first real 7E18 host run retired 4 billion instructions without a CPU error
and started `AppleSynopsysOTGCore`, but never connected: GAHBCFG/GINTMSK remained
zero and DCTL remained soft-disconnected. That run predated the PMU supply path.
That connection failure is now resolved. The 7E18 initialization sequence never
clears DCTL.SDIS after core reset; using the older integration's connected reset
state, and waiting for DMA/reset-interrupt readiness before issuing reset,
produced real enumeration at 6,567,000,000 retired instructions. Guest descriptors
reported VID/PID `05ac/1292`, configuration 3, bulk IN 3 / OUT 2. This reset value
is inferred from the actual driver sequence and cross-checked against the older
S5L8900 model, not measured from physical silicon.

The real guest also negotiated usbmux v2 and answered `QueryType` over a TCP-like
stream to port 62078: `com.apple.mobile.lockdown`, 346 framed reply bytes. Host
fixtures live under `work/usb-live-validation/lockdown-04.*` (not committed).
Two failed assumptions are covered by regressions: the guest's v2 reserved
signature is zero, not the host-to-device `feedface`; control warning/info
messages are not fatal transport errors.

The portable multiplexing layer has four bounded streams, fixed-scale windows,
fragment reassembly, sequence/ACK validation, cancellation, and bulk ZLP framing.
The native bridge uses nonblocking local socket pairs so service/TLS work runs
on a worker without touching emulator-owned state. The iPhone build now includes
private per-machine RSA pairing identities, pinned TLS 1.0, bounded AFC upload,
and installation_proxy progress/error handling. Runtime Settings → Install IPA
opens the same Files-visible library, but uses the running guest's services.
The existing Machines-side offline installer is still a separate path.

Native CI has 41 passing service/identity checks, including bounded/malformed AFC
frames, staging-path restrictions, cancellation, plist framing, and persistence.
The portable core has 77 passing tests; all nine core CI jobs at `553e5bb` passed.

Physical iPhone8,2 / iOS 15.8.5, clean jailbroken `rc-ipa-validation` guest:

- `0a4e71c`: real enumeration and usbmux v2; QueryType/GetValue reached the
  guest. Initial connection timeout happened while the guest was asleep on its
  lock screen. Unlocking it allowed progress; its Auto-Lock setting was Never.
- `c4f7acd`: explicit Pair → ValidatePair → StartSession succeeded; the following
  StartService disconnected. A saved host identity alone is not proof that a
  restored guest accepted it; pairing now precedes legacy validation.
- `c8edf29`: disabling TLS 1.0 BEAST one-byte record splitting on this private
  local connection fixed StartService. After restoring the saved machine,
  pairing/TLS, AFC upload of the 151349-byte MobileTerminal-426 IPA, and the real
  installation_proxy request all completed far enough for the guest to return
  `ApplicationVerificationFailed`. This is an honest rejection, not an install.

- On the same `c8edf29` build, installed `us.hackulo.appsync31` 1.0.2 normally
  through guest Cydia. No raw guest filesystem edits were used. Retrying the
  identical MobileTerminal IPA reached Status=Complete, with its icon visible
  immediately. Launch reached Terminal's UI, but `fork` was denied by the guest
  container sandbox (also reported on the guest serial console). This is not
  proof of a working terminal: an IPA install does not grant a jailbreak utility
  the privileges it expects from a system/Cydia installation.
- The upstream touchHLE TestApp (`d34530b`, CI artifact 11319841548) also installed
  and registered but did not stay open. It links CoreMotion, which is not an
  iPhone OS 3 framework; it is not the app-compatibility acceptance fixture.
- An authored minimal ARMv6 UIKit fixture (`com.s5lbox.tests.liveipa`) installed
  through the same live UI. Version 1.0 launched but failed when its button was tapped;
  updating to corrected version 1.1 through virtual USB succeeded. Its icon
  opened the app, and tapping its button changed the label from "Installed over
  virtual USB" to "Tap received in the guest!". No reboot/respring was needed.
  Fixture sources and build outputs are local under `work/ipa-install-validation`;
  the 3236-byte `LiveIPATest-v2.ipa` SHA-256 is
  `6bfdf09bdff0373c7a83709c4063902635ce5c08e91374ef119c37333480e824`.

This closes the live install → registration → launch → interaction gate on the
physical iPhone, including a same-bundle update. It is not blanket app support,
an install-speed benchmark, or proof of preserving arbitrary app data on update.
Unsigned homebrew still needs a compatible guest signing setup; the emulator
does not silently replace guest policy or fall back to direct HFS writes.

Final candidate `c476d72`:

- All 77 Windows CTests pass. iOS build 37888846698 passes, including 41 native
  USB service/identity checks and the stock-host policy check. All nine jobs in
  core CI 37888846690 pass, including both macOS JIT variants and ASan/UBSan.
  Physical testing
  uses the resulting 2281692-byte IPA, SHA-256
  `a73859c6c8d788748c8ae53d9d9707b242296feaf468c1ebf45336297d0f8e3b`.
- Installed the candidate on the physical iPhone, restored the 31468.9-million-
  instruction checkpoint, and repeated a live install of the UIKit fixture.
  Status=Complete, app launch, and the button's label change all passed again.
- Put the guest display to sleep and canceled during TLS setup. The UI reported
  "Installation canceled." at the next observation, 1.364 seconds after issuing
  the cancel tap (includes automation overhead, not a precise UI benchmark).
  Immediate retry succeeded. Sleep itself did not prevent subsequent installs
  on this guest; the earlier first-connection timeout is not a universal rule.
- Invalid-Test.ipa was rejected during inspection, with Install disabled.
  Saved and closed the validation guest after testing; other machines untouched.

Cancellation after submitting Install explicitly has an unknown outcome because
the guest may keep working. That post-submission race is not covered by the
successful pre-submission cancellation test above.
Staging cleanup is bounded best effort; failed cleanup can leave that attempt's
unique `PublicStaging/S5LBox-*.ipa`, never a reason to remove unrelated files.

## Save and resume reconnection

The October 14, 2026 regression was shared by live IPA installation and
Packages: restoring guest USB registers does not restore the host's service
connections. The virtual cable is detached and reconnected, but two lifecycle
gaps could leave the new connection waiting indefinitely or for repeated
sleep/wake cycles:

- A sleeping guest was not woken for a pending service request. The worker now
  wakes confirmed hibernation through the existing Home-button input path.
  This does not unlock the guest, resume a paused machine, or power on a machine
  that was shut down. Canceled, expired and closed requests do not demand wake.
- A guest controller reset could clear the pending reset/enumeration interrupt
  between host polls. The host mistook this for acknowledgement and sent a
  descriptor request before the guest was ready. A host-only reset generation
  now invalidates that handshake and starts enumeration again. The snapshot
  format is unchanged.

Requests not yet assigned a USB stream retain their original deadline across
reconnection. Existing streams are invalidated, never silently replayed; an
interrupted installation still needs its actual outcome checked before retry.

Candidate `c4bc247` passed all 84 local CTests and iOS build `38560814490`.
On a physical iPhone 6s Plus running iOS 15.8.5, five consecutive save/resume
cycles on a disposable guest passed: three Packages connections and two live
installs of the authored UIKit fixture. Each fixture install was complete at
the five-second observation after confirmation; this is not a large-app
throughput measurement. The logs show the controller-reset race being caught
on all five cycles, with no failed handshake or manual Home press/reboot.
The originally reported Test2 guest also connected Packages after restore,
without changing its installed packages. These are bounded regression results,
not a guarantee for every guest state or app.

## Calendar and timezone synchronization

The hardware RTC supplies current UTC time during boot. That alone does not
update the kernel's software calendar restored from a saved guest. The engine
therefore also schedules a bounded background synchronization through the same
paired lockdownd connection used by IPA installation. It reads and sets
`TimeIntervalSince1970`, preserving the guest's integer/real plist type, then
reads the value back before reporting success. The host time is sampled after
connection and pairing, not when the job was scheduled.

The same session synchronizes `TimeZone` to `NSTimeZone.systemTimeZone.name`.
It skips the write when the name already matches, then verifies both the name
and `TimeZoneOffsetFromUTC` against the host zone's current rules. Host timezone
change notifications schedule a fresh attempt; a change during pause waits
until resume. This uses the guest's own setter, including its notifications,
not direct disk edits or an offset added to UTC. It works independently of the
Packages helper and does not require guest jailbreak. Invalid host identifiers,
unsupported guest zones and offset disagreement are reported in the console;
there is no fallback to an arbitrary timezone. The old guest timezone database
may not contain recently introduced zone names or current rules for every region.

This does not change the emulator's monotonic clock, CPU timing, animation
timing or saved-state format. Pausing, saving, shutting down, stopping or rebooting cancels
the current attempt; a later run never adopts an old worker's cancellation
state. Each attempt has a 45-second deadline and at most three attempts are
made per start/resume or host timezone change. Sleeping guests use the existing service wake path,
without unlocking. USB-disabled or unsupported guests cannot use this path.
Pairing-record creation is serialized so simultaneous calendar and IPA requests
do not generate competing host identities.

Native tests cover malformed responses, integer/real preservation, invalid host
time, rejected updates, read-back disagreement, cancellation and concurrent
identity creation. Timezone cases include matching-name no-op, DST/winter,
negative and fractional-hour offsets, invalid names, rejection, cancellation
at each request, and incorrect offset confirmation.

Before timezone synchronization was added, build `631891d` passed 118 native USB checks and the iOS 13
API/build gates. On the physical iPhone 6s Plus / iOS 15.8.5, the saved
`Reliability test` guest restored with an October 15 calendar and automatically
updated to October 16, 2026, 18:54 Pacific (October 17, 01:54 UTC). The console
reported `guest calendar synchronized`, which requires successful read-back.
This result does not establish arbitrary firmware or timezone compatibility.

On the same build, a roughly 59-second user pause followed by resume produced
a second successful calendar read-back. A separate saved v5 guest then installed
the supplied 15 MB Geekbench 2.2.8 IPA through the refactored pairing/AFC/
installation_proxy path. Cydia and Geekbench were visible in SpringBoard.
No manual guest reboot, respring or Cydia launch was used to make that install
work. These are physical regression checks, not a throughput benchmark.

### Timezone validation, 2026-10-17

On the physical test device, a saved guest retained its default timezone
instead of matching the host. Restoring it with the updated build changed the
still-open Date & Time screen to the host's timezone and current local time.
No guest reboot, respring or manual timezone selection was needed. Read-only
inspection confirmed that the guest persisted the updated timezone.

A separate fresh, non-jailbroken guest synchronized before its first unlock.
One initial USB service timeout was followed by a successful bounded retry.
The console confirmed both calendar and timezone/offset read-back, and the
lock-screen date and time matched the host. Save & close followed by resume
produced another successful confirmation. The disposable guest was removed
after testing. Personal location and local wall-clock details are omitted.

The [iOS build](https://github.com/j0shua-SYSON/S5LBox/actions/runs/38995829240)
passed 270 native USB checks. All nine jobs in the
[core matrix](https://github.com/j0shua-SYSON/S5LBox/actions/runs/38995829360)
passed; the local full suite passed 84/84 in 34.02 seconds. Other regions' rules,
physical host-timezone changes while running, and other host devices were not
physically exercised in this pass. The host's timezone setting was not changed.

## References

- Synopsys DWC2 register definitions in Linux `drivers/usb/dwc2/hw.h`.
- iDroid openiBoot `plat-s5l8900/pmu.c` and `includes/hardware/pmu.h` for
  USB supply detection, cross-checked with PCF5063x register definitions.
- libimobiledevice/usbmuxd `usb.c` and `device.c` for the wire protocol, and
  ideviceinstaller for the AFC/installation_proxy service sequence.
- libimobiledevice [idevicedate.c](https://github.com/libimobiledevice/libimobiledevice/blob/master/tools/idevicedate.c)
  for the paired calendar-time service and legacy integer/real handling.
- pymobiledevice3 [lockdown.py](https://github.com/doronz88/pymobiledevice3/blob/master/pymobiledevice3/lockdown.py)
  for the named `TimeZone` service key; the setter and offset getter were also
  checked against the imported iPhone OS 3.1.3 lockdownd binary.

Reference implementations are not vendored into this MIT-licensed code.
