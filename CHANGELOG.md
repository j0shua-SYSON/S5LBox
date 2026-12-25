# Changelog

## 1.2.0 — 2026-12-25

### Added

- Launch supported ARMv6 apps from the new [Apps tab](docs/apps.md) with a
  modified version of touchHLE and S5LBox's interpreter. This preview works
  without starting iPhone OS. Network access in touchHLE is unavailable.
- Select a machine profile, browse installed apps, search Legacy Store or install
  an IPA on a shut-down machine. Apps and iPhone OS share its installation
  registry, documents and preferences. Each profile keeps its own disk.
- Choose touchHLE for individual SpringBoard icons on a running jailbroken
  machine with the guest support package installed.
- Pause, rotate and recenter the picture. Use device motion or an on-screen
  tilt pad with an adjustable resting angle. Manual rotation is remembered
  per app and machine.
- Adapt the interface to iPad rotation and resizable windows.
- Keep multiple [firmware imports](docs/firmware-library.md), choose a default
  and select firmware for new machines. Support Whited00r 7.1 Normal for iPhone 3G.
- Read bundled licenses, acknowledgements and the source revision in
  App Settings → Advanced → Licenses.

### Fixed and improved

- Request shutdown and restart directly from the guest, replacing the
  simulated power-slider gesture. Keep the guest running at full speed
  while it closes services.
- Correct repeated graphics during iFile and Activator transitions, and
  fix clipping and scrolling artifacts in WebKit views.
- Keep the Packages catalog available for the current boot across screen
  changes and failed installs. Cancel a refresh without disconnecting.
  Check the guest firmware before selecting dependency versions.
- Restore BigBoss in Packages and add InvoxiPlayGames to its default sources.
  Add InvoxiPlayGames to Cydia on fresh stock jailbreaks and retry incomplete
  repository indexes during first-boot recovery.
- Allow changing stock checksum verification after importing firmware.
  Existing imports keep their own validation settings.

## 1.1.0 — 2026-10-19

Legacy Store, live guest Files, and reliability improvements. See the
[release notes](docs/releases/1.1.0.md) for installation and upgrade guidance.

### Added and improved

- Add a native live guest file manager in Machine Settings, with Media access,
  jailbreak-provisioned full filesystem access, preview/export, import, folder
  creation, rename, and confirmed nonrecursive deletion over virtual USB.
- Choose archived app versions from the Legacy Store detail page. Versions are
  filtered for the guest, and the exact selected copy is checked again before download.
- Accept validated in-bundle file links in IPAs, including legacy CodeResources
  links. Preserve links during guest installation; reject unsafe paths, missing
  targets, cycles and directory links.
- Install AppSync for OS 3.1 during new jailbreaks by default. Advanced Settings
  includes an independent opt-out alongside Packages with jailbreak. The
  downloaded package is checksum-verified and installed by the guest's dpkg
  after firmware registration; existing jailbreaks are left unchanged.
- Add a native **Legacy Store** browser inside IPA Library, with search, app
  artwork, automatic guest compatibility filtering, individual downloads and
  installation through the existing IPA flow. Downloads are size/checksum
  checked and locally validated before publication; failed or cancelled
  downloads do not appear in the library.
- Add an opt-in **Skip stock checksums** switch to Advanced > Firmware, available
  before importing an IPSW. The choice stays with the imported firmware; archive
  integrity, supported-device and kernel patch-safety checks remain required.
  This does not guarantee compatibility with custom firmware.
- Remember the silent switch separately for each machine, including restart
  and saved-session resume. Saving releases held keys without clearing silent mode.
- Buffer uneven audio delivery before playback and smooth playback starvation
  and recovery, reducing discontinuities without changing guest clocks or pitch.
- Optional Home-only interface in Advanced, with margin-tap and VoiceOver access
  to the hidden controls. Modern remains the default; Legacy remains available.
- Apply the bounded Home wake pulse when the guest display is asleep, even if
  the guest has not entered full PMU hibernation.
- Update Machine Settings availability when boot or restore finishes while
  the screen is open; IPA and Packages no longer need the screen reopened.
- Firmware preparation runs off the main thread on the machine's owning worker.
  Force Power Off stays available during startup, saving and restart, and cancels
  unfinished disk copies and checkpoint writes before releasing the machine.
  It remains an unclean shutdown and can lose unsaved guest work.
- Supply the guest hardware clock with the host date instead of the fixed 2010
  default, independently of CPU and animation timing. Resynchronize calendar
  time through the guest's virtual USB service after saved-state restore or
  a host pause. Synchronize the guest timezone to the host iPhone on those paths
  and when the host timezone changes, verifying the named zone and UTC offset.
- Start physical microphone capture only when the guest audio hardware requests
  input, rather than whenever microphone access is allowed.
- Initialize firmware dependency records during first-boot jailbreak setup,
  without requiring Cydia to be opened first. Packages waits for setup to
  complete before changing packages or applying a restart.
- Keep the package connection screen waiting until first-boot setup finishes,
  rather than offering installations that are not ready to run.
- Avoid misleading boot alerts after successful disk preparation or a completed
  jailbreak. Genuine settings mismatches remain visible.
- Retry affected Saurik archive downloads through its HTTPS CDN on TLS errors,
  retaining certificate validation and the existing archive checks.
- Allow the stock AFC service to finish pairing after a cold boot before
  declaring the guest file connection unavailable.

### Compatibility and upgrade notes

- Host requirement remains arm64 iOS 13 or later. The supported guest remains
  iPhone 3G / iPhone OS 3.1.3 (7E18). Neither iOS 6 nor touchHLE is included.
- Packages, app compatibility, graphics, audio and performance remain experimental.
  Packages may need a guest respring or reboot and is not a full Cydia replacement.
- Existing jailbreaks are not automatically changed. To add full filesystem
  access to an older jailbreak, shut down the machine and run Jailbreak again
  with Packages setup enabled.
- File transfers support regular files up to 512 MB. Folder deletion is
  nonrecursive; symbolic links are displayed but not followed for export.
  Back up important guest data before updating or changing system files.

## 1.0.0 — 2026-10-15

The first public release of S5LBox: the iPhone 3G's iPhone OS 3.1.3 running inside an iOS app. This release is experimental; compatibility and performance are still being improved.

### Firmware and first-run setup

- Native first-run setup with progress, cancellation, errors and retry paths.
- Download the supported IPSW directly from Apple using metadata from ipsw.me, with SHA-256 verification before import.
- Import an existing IPSW as an alternative. Selection is handled immediately, without reopening Settings or choosing the file a second time.
- Automatically identify iPhone1,2 / iPhone OS 3.1.3 / build 7E18, resolve its publicly documented keys, decrypt and extract the required components, and validate them before preparing a machine.
- Keep firmware details and manual overrides in Advanced settings. Skip setup once firmware is configured. No Apple firmware is bundled.

### Machines, storage and controls

- Create multiple independent machines, with long-press actions to rename, duplicate or delete them.
- Save and resume running sessions, or shut down for a fresh boot. Keep machine files accessible through the Files app.
- Use an 8 GiB virtual disk for new machines by default, with 2 and 4 GiB alternatives under Advanced. Sparse storage avoids allocating the full capacity immediately; guest data and saved sessions still use real storage.
- Modern emulator toolbar and a separate device-controls sheet for Home, sleep/wake, silent mode, volume, pause, restart and Save & close.
- Separate app settings from running-machine settings; keep the legacy interface available in Advanced.
- Pause in the background by default. Provide Force Power Off for guests that cannot complete an ordinary shutdown, including during boot.
- Use guest shutdown confirmation before restarting a running machine. Forced power-off remains an unclean stop and can lose unsaved work.

### Guest apps and jailbreak

- A Files-visible IPAs folder and in-app import, with individual app selection and real IPA icons, including supported legacy optimized PNG artwork.
- Install apps while the guest is running through virtual USB, pairing, AFC and the guest's installation_proxy service—not by editing its live disk.
- Installation progress, cancellation, guest verification errors and per-machine pairing identities.
- Guided guest jailbreak with Cydia, centered preparation progress and automatic entry into the machine afterward.
- First-boot setup performs a respring. The completion notice explains that Cydia may appear afterward and Packages may need a guest reboot.
- Packages helper setup is included with jailbreak by default, with an Advanced opt-out and a setup path for existing jailbroken machines.

### Built-in Packages

- Native package browsing, categories, search, sources, installed packages and available updates.
- Download and process repository indexes on the host, with dependency planning, conflict checks and package downloads outside the emulated CPU.
- Install, update and remove packages using the running guest's own dpkg and maintainer scripts. Unsupported dependency plans are refused rather than silently applied.
- Handle supported package finish requests for respring or reboot after changes, with progress and connection-recovery feedback.
- First-use helper setup and first-boot waiting are integrated into Packages; missing setup is not treated as a successful connection.

### Emulation, networking and audio

- ARMv6 guest execution with a no-JIT shipping path; no host jailbreak or JIT activation is required to run the emulator.
- Experimental MBX graphics enabled by default for new machines, with the existing software-rendering configuration retained for machines that use it.
- Guest internet access enabled by default for new machines, using the host's network connection. Includes guest packet-transfer and repository-processing improvements developed before this release.
- Experimental audio playback and microphone input, guest digital volume/mute, host audio-session handling and saved audio-device state.
- Microphone access enabled by default subject to iOS permission, with an Advanced opt-out. Declining permission does not block setup or boot.
- A firmware-specific software-decoder compatibility path for supported audio playback; this is not emulation of the missing audio accelerator.

### Reliability fixes included in 1.0.0

- Fix virtual USB reconnection after Save & close for both Packages and live IPA installation. Wake a sleeping guest for pending service work, and detect controller resets instead of mistaking cleared interrupts for a completed handshake.
- Preserve deadlines for requests waiting for a connection, release canceled requests, and discard stale streams without replaying in-flight installs.
- Improve jailbreak/helper first-boot recovery, stale filesystem metadata handling and protection of referenced disk blocks during supported stopped maintenance operations.
- Preserve sparse disk allocation during maintenance copies and validate disk geometry and firmware identity before applying supported compatibility fixes.
- Fix firmware picker/import state handling, setup progress presentation, retained setup state and the separation of everyday and Advanced controls.
- Include regression coverage for USB transport, installation, storage, firmware preparation, input, audio and package operations.

### Compatibility and known limitations

- Host requirement: an arm64 iOS device running iOS 13 or later. Physical-device validation has focused on iPhone 6s Plus with iOS 15.8.5; it does not establish identical behavior on every supported host version or device.
- Supported guest: iPhone 3G (iPhone1,2), iPhone OS 3.1.3, build 7E18. iOS 6 is not included in this release.
- Apps and tweaks must support this guest. Copy-protected IPAs cannot be installed; some otherwise compatible apps require AppSync inside the guest.
- Graphics, audio, input latency and performance remain experimental. Not all hardware, apps, tweaks, media formats or audio routes are supported, and original-device animation speed is not guaranteed.
- Packages is not a complete replacement for every Cydia/APT dependency plan. Unsupported plans may require Cydia. Guest scripts and initial jailbreak configuration can still take time; first boot may need a respring or reboot.
- Back up important machine data before experimenting. An interrupted installation can have an uncertain outcome; reconnecting does not undo it.

### Installation

Download **S5LBox.ipa** from the [1.0.0 release](https://github.com/j0shua-SYSON/S5LBox/releases/tag/v1.0.0) and install it with your preferred IPA installer. The download is ad-hoc signed; on stock iOS, your installer must apply a valid provisioning signature. Keep several gigabytes free, open S5LBox, and choose **Download iPhone OS** or **Import IPSW**. Keep the app open while firmware preparation finishes.

Apple firmware, machine disks and test-device data are not part of the release assets.
