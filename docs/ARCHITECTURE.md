# Architecture

S5LBox is a **full-system, low-level emulator project**. It does not fake or
reimplement iPhone OS — it emulates the *hardware* (the Samsung **S5L8900** SoC
and its ARM1176JZF-S core). The long-term target is for Apple's boot ROM, iBoot,
XNU kernel, `launchd`, and SpringBoard to run on top of it, believing they are on
a real 2009-era iPhone. Today `bootkernel` bypasses SecureROM and iBoot and
synthesizes the handoff into XNU; executing the full chain remains future work.

That target — a genuine Apple OS booting on emulated silicon — is why the design
looks the way it does.

```
┌──────────────────────────────────────────────────────────────┐
│  iOS 15 app (Objective-C, arm64)          app/                │
│  ┌────────────────────────────────────────────────────────┐  │
│  │ UIKit · CoreGraphics demo framebuffer · no input/audio  │  │
│  └───────────────▲───────────────────────┬────────────────┘  │
│                  │ copied frame            │ future host I/O   │
│  ┌───────────────┴───────────────────────▼────────────────┐  │
│  │           EMULATOR CORE (portable C11)     core/         │  │
│  │                                                          │  │
│  │   ARM1176 CPU  ──► interpreter ───────► guest execution  │  │
│  │   (ARMv6)       JIT translator (built/tested, inactive)  │  │
│  │        │                                                 │  │
│  │        ▼              system bus / MMU                   │  │
│  │   ┌──────────────────────────────────────────────────┐  │  │
│  │   │ Integrated: VICs · timer · power · UART0 · CLCD ·  │  │  │
│  │   │ NOR. Raw NAND substrate is standalone, not wired.  │  │  │
│  │   └──────────────────────────────────────────────────┘  │  │
│  └──────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘
        ▲                                    ▲
   user-supplied                        runs on the
   iPhone OS 3 IPSW + keys              jailbroken A9 host
```

## Why the core is plain C

The single most important structural decision: **the interpreter, MMU and device
core are portable C11 without third-party runtime dependencies.** They compile
on Windows, Linux and macOS and drop into the iOS app. Executable-memory
allocation and cache policy live behind a small platform shim.

This buys us three things that matter enormously for a project this hard:

1. **Short test loops off-device.** The ARM core is unit-tested on the
   development machine (see `core/tests/`) — no phone, no cloud, no Xcode. A CPU
   bug can be caught by `ctest` before a slower device round-trip; current test
   and CI logs, rather than a fixed time claim, are authoritative.
2. **A dependency-free build.** No glib, no pixman, no meson — the things that
   make porting QEMU to iOS a multi-month ordeal. The core uses a small CMake
   workflow in CI.
3. **The interpreter is the dynarec's oracle.** The JIT has separate emitted
   ALU and flag semantics, sharing helpers only where practical. Differential
   focused execution tests run short blocks through both engines and compare
   their final architectural state and touched memory. A full per-instruction
   boot differential harness remains planned.

The current iOS-specific code — UIKit, CoreGraphics, lifecycle and an executable-
memory preflight report — lives in `app/` and is the *only* part that needs
Xcode. Touch, audio and networking adapters are targets, not current components.

## Execution engines

The interpreter is the only backend used by the machine run loop today. A
second backend is under construction:

- **Interpreter** (`core/src/arm/arm_interp.c`) — the portable reference backend;
  unsupported forms trap. This is what boots today and what the dynarec is
  validated against. The reached path includes broad VFPv2 and the ARMv5TE
  `SMULxy`/`SMLAxy`/`SMLALxy`/`SMULWy`/`SMLAWy` families. Run20 exposed one
  VFP11 decoder edge: committed `590d224` misclassified the valid
  `FMDHR`/`VMOV.32 d7[1], r4` word transfer as NEON. Exact correction commit
  `debec04` passes the full local Release suite, focused strict tests, and
  hosted core/iOS workflows. Run21 then firmware-validated the correction by
  crossing the exact libm stop and reaching a clean 2.5 B cap. This clears that
  reached-path gate; it does not claim complete VFP or ARM coverage.
- **Dynarec / JIT** — an AArch64 emitter and ARM/Thumb block translator exist
  behind `S5LBOX_JIT`, and emitted blocks run in macOS arm64 CI. There is no code
  cache or dispatcher, nothing in `s5l8900_run()` calls it, and the iOS target
  excludes it. It is a parallel milestone, not a current execution engine.

## Why the iPhone 6s Plus (Apple A9) is the first host target

Counter-intuitively, an old phone is the better JIT target:

- The A9 is **arm64 (ARMv8-A), not arm64e.** It predates the later APRR/PAC/PPL
  mechanisms, making a plain simultaneous-RWX mapping a plausible and unusually
  simple JIT policy. That is still a hypothesis about the actual jailbroken
  process policy: a separate opt-in `mmap`/emit/call diagnostic must succeed on
  the target before the dynarec can rely on it. The launch path must never make
  this potentially fatal branch.
- A compatible test jailbreak may mark the process `CS_DEBUGGED`, and the
  current app can report that host fact through its capability probe. It is not
  a product requirement. The shipping entitlement dictionary is empty, the
  signed-static/interpreter path generates no executable memory, and neither
  startup nor guest execution invokes a jailbreak service. Any optional JIT
  experiment must remain non-load-bearing and outside stock-device acceptance.
- 2 GB RAM is tight for holding a guest OS image. The stock-compatible app
  requests no private increased-memory entitlement. The real-guest host must
  fit the ordinary app budget, measure it live,
  preserve the CLI's direct-to-guest rootfs streaming, and fail cleanly under
  pressure. A current CLI continuation dipped to 97 free guest pages
  (0.38 MiB), recovered to 253 near 2.944 B and ended at 214 against a 250-page
  target at the clean 2.98 B cap. The movement is encouraging, but
  such headroom is still a correctness/availability constraint, not future tuning.

The current S5L8900/iPhone 3G target had **128 MB** of RAM and an approximately
**412 MHz** single core. A later S5L8920/iPhone 3GS target would instead be in the
256 MB / 600 MHz class. The iPhone 6s Plus host has a dual ~1.85 GHz arm64 CPU and is the first
optimization and on-device validation target, not an excuse to couple emulator
semantics to UIKit, Darwin sockets or any jailbreak. Other hosts keep the
interpreter and device models and supply their own presentation, storage, audio,
network and JIT-memory adapters.

## The networking boundary

Networking is the cleanest example of the rule the whole core is organised
around, so it is worth stating where the boundary actually falls.

`core/src/net/` is three modules and **none of them contains a socket**:

- `ppp.c` — HDLC-async framing, LCP and IPCP (RFC 1662, 1661, 1332). Bytes in,
  bytes out.
- `net.c` — IPv4 admission, ICMP echo, UDP NAT and a DNS resolver that parses
  the query and asks the *host's* resolver rather than forwarding port 53.
- `tcp.c` — the TCP state machine, from handshake to both close directions,
  with window back-pressure, retransmission and a persist timer.

Their only include set is `<stdint.h>`, `<stdbool.h>`, `<stddef.h>` and
`<string.h>`. No I/O, no clock, no allocation, no platform header. Time arrives
as a number the caller chooses; every byte that must really leave the machine
leaves through the `net_egress_t` function table.

`tools/net_host.c` is the only implementation of that table, and it is the same
split as `tools/audio_capture.c` and `tools/file_block.c`. What it asks of a
host is deliberately small — an unprivileged `SOCK_STREAM`, an unprivileged
`SOCK_DGRAM`, and `getaddrinfo()`. No raw socket, no TUN device, no new
entitlement, which is why NAT was chosen over bridging and why this can ship
inside a sandboxed app unchanged.

**What that boundary buys, concretely.** A whole TCP handshake, a window
collapse and a retransmission storm are driven in microseconds by
`core/tests/test_net.c` against a scripted egress, on a runner with no network.
That is not a convenience: it is what let three real defects surface as failing
assertions rather than as a guest that stalls. The most consequential —
`tcp_consume_ack()` computing its acceptable-ACK ceiling from the send buffer,
which never contains the SYN — meant **no connection could ever have reached
ESTABLISHED**, and from inside a guest it would have looked like a hung socket
five layers away from the arithmetic that caused it.

## Current host boundary and next prerequisite

`tools/bootkernel` owns the real-firmware boot orchestration today. The iOS app
owns a separate synthetic guest and a fixed 320×480 publication buffer. Before
touch, audio or networking can form an on-device vertical slice, that
orchestration must become a shared, portable guest-session API with bounded
scratch memory and random-access firmware input. The portable `vm_source`
boundary now provides exact ranged reads, short-read/retry handling and
cancellation. Legacy checkpoint replay streams the RAM disk directly into final
guest memory, but the shared app session should adopt the guarded external block
backend and fixed 128 MiB geometry instead of pinning a roughly 445 MiB disk in
guest RAM.

Direct streaming fixes host duplication, but it does not fix the guest physical
layout: the entire grown RAM disk remains pinned below `topOfKernelData`. Free
pages fell to 542 at 2.8 B and 317 at 2.9 B, then reached a low of 97 before
recovering to 253 and ending at 214 at the clean 2.98 B cap; the guest target
is 250. The movement suggests guest reclamation is active, but the
headroom remains unsafe for an iOS host. The selected external storage bridge is
integrated without baking a desktop file API into the core. Its first 128 MiB
real cold-boot trace reached `launchd` at a 400 M cap with 21,826 free pages
(85.26 MiB), after 6,695 successful bridged reads and no storage failure. The
write exit was not reached in that bounded run. The old `UXTB16` stop is now
replay-cleared by a complete paired-extend implementation.

The audited near-term storage design retains the proven md0/HFS path but moves
its writable bytes behind a portable block backend. The core now has exact
64-bit ranged reads/writes, bounded host callback sizes, flush, cancellation,
and explicit identity/generation metadata. The host adapter uses retained file
descriptors, denies conflicting opens where the platform permits it, and
revalidates file size and identity around I/O. Its ARM bus also has a
privileged-only SVC seam: handled calls retire normally, ordinary calls remain
guest SVCs, and backend errors restore CPU state and halt without incrementing
the retired-instruction counter. The exact-site md strategy bridge stages reads
before publishing them to RAM, bounds each operation to one 4 KiB page, and
preserves the audited register file. A separate raw bridge owns a bounded
128 KiB scratch buffer and transfer plan; it validates the exact 32-bit XNU
`uio`/8-byte iovec layout, user-address ceiling, MMU permissions, media range,
and metadata aliasing before backend I/O. LC_UUID parsing and an atomic
expected-byte patch manifest gate the firmware-specific edits. The concrete
7E18 manifest also checks the complete decrypted image and parsed Mach-O
layout, fixed mapping, expected bytes at all five sites, and loaded zero-fill
tails before changing RAM. `bootkernel --external-md` wires both bridges into a
fixed 128 MiB cold-boot configuration. It exact-gates the original device tree
and rootfs too, provisions a create-only work image, publishes a synthetic media
token outside DRAM, and installs the bridge multiplexer only after setup
succeeds.

The boot integration uses five exact, kernel-identity-gated 7E18 patches: one
removes the unmodelled IORTC wait, one selects md physical mode, and two replace
only md strategy's `_bcopy_phys` calls with privileged, range-gated bulk-copy
exits. The fifth replaces `_mdevrw`'s audited four-byte Thumb prologue with
`svc #0xe3; svc #0xe4`. The raw handler returns `ARM_SVC_REDIRECTED`: a direct
result redirects to the saved caller LR, while a faultable request redirects to
the exact Thumb `_uiomove64` entry at `0xc0128d14` and returns through the
second, completion SVC. A plain external
physical aperture is not sufficient because this kernel's `_bcopy_phys`
converts both operands through the fixed DRAM direct-map delta and calls
ordinary `_bcopy`; it never reaches the emulator bus. The host-side
provisioner now creates a bounded full work image from an immutable source,
validates the narrowly supported HFS+/HFSX layout, performs the fstab/growth
transaction on an unpublished temporary, flushes it and publishes without
replacement. The generic provisioner does not authenticate firmware, so
`bootkernel` exact-gates the known 7E18 rootfs before calling it and additionally
authenticates the kernel and device tree. Snapshot coupling to backing identity
and overlay generation remains future work after the first cold-boot slice.
Backend failure pauses the VM visibly; it must never be converted to zero-filled
successful I/O.

The iOS app has three disjoint disk-replacement namespaces: the original package
install, 2 GiB capacity maintenance, and a versioned repair for the exact legacy
Cydia executable metadata. They all ultimately replace the same live image.
Boot therefore does not use a fixed maintenance order: it first detects which
journal/backup currently owns the temporarily missing live pathname, recovers
that transaction, then recovers the inert or committed namespace. Two active
maintenance transactions are contradictory and stop boot rather than being
guessed through.

Before either maintenance transaction becomes durable, a read-only pass
validates the source HFS geometry, allocation bitmap, primary/alternate volume
headers, clean-unmount bit, and host-file identity. A normal emulator checkpoint
captures a mounted, legitimately dirty unjournaled filesystem and is therefore
not an acceptable migration source. The default rule remains strict.

Physical iPhone OS 3.1.3 testing also found a narrower case the clean bit alone
cannot represent: the guest printed `reboot(RB_HALT)`, entered
`OOCSHDWN.GO_STANDBY`, and the emulator flushed the backing file, but the current
primary HFSX header still lacked `kHFSVolumeUnmountedBit`. Maintenance may bypass
only that missing bit when the exact non-empty one-shot marker, external-media
sidecar and checksummed snapshot all validate for the current disk size and
hardware RAM geometry, and the snapshot itself proves PMU standby. An absent,
running, corrupt, wrong-size or wrong-geometry checkpoint still refuses before
staging. Every other HFS check is repeated during the clone, and the dirty bit
is preserved so normal guest boot/fsck, not the host transformer, owns any
filesystem recovery. The sidecar records disk size rather than a disk digest;
this gate relies on the app-owned transaction ordering and does not claim to
authenticate out-of-band edits in a jailbroken container.

That shutdown witness also gates one narrower catalog recovery. The retained
unjournaled volume reached maintenance with a complete forward leaf chain and
index mapping, but one following leaf still named the predecessor from before a
node had been spliced into that chain. Generic catalog handling remains strict.
Only a witnessed powered-off maintenance clone may treat bLinks as recoverable,
and even then only after the forward chains terminate at the header's named
last nodes, every visited node is allocated and structurally valid, leaf keys
are globally ascending, leaf records match the header count, every index level
names exactly the chain below it, and each non-root node's first key descends
back to that node. Those checks independently determine each predecessor. The
clone rewrites only disagreeing bLinks, commits the requested maintenance, and
then repeats the ordinary strict audit from disk. A broken fLink, key route,
index child, node map, record count, node body, or header remains corruption and
publishes nothing. The live source is never repaired in place.

The Cydia repair is not a general host-side `chmod`. It resolves only
`/Applications/Cydia.app/Cydia_`, requires the pinned 320,704-byte data fork and
its exact SHA-256, and accepts only root:root `0755` as the legacy tuple or
root:root `06755` as the desired tuple. A different file, type, byte, owner,
group, or mode refuses during the in-memory catalog plan before the first write.
Only the BSD owner/group/mode fields change in the unpublished clone; file bytes,
CNID, extents, dates, Finder metadata, and resource fork remain untouched. A
separate marker records this migration because disk capacity and executable
privileges are independent version axes.

Fresh stock jailbreaks configure four sources in guest Cydia. Saurik, iOS 3
Party and InvoxiPlayGames use flat archives. BigBoss uses `stable main`.
Each source has its own root-owned `0644` file in `/etc/apt/sources.list.d`.
The installer uses the same list of paths and contents to build the disk and
compute the plan digest. InvoxiPlayGames uses its regular archive and is
added only on fresh installs. Existing guests keep their source selections.
The guest uses HTTP for compatibility with its legacy APT client. Adding a
source does not grant it trusted status or install any of its packages.
When first boot resumes after an interruption, the installer checks for a
nonempty package list for each enabled default before it skips the network.
If any list is missing, it attempts one bounded refresh and can still build
the cache from the available lists when a repository is offline.

The host Packages browser keeps repository records for one guest boot.
Opening it again reads the guest's installed packages over USB and reuses
the source catalog. A cable reconnect preserves the catalog. Starting a
new engine or rebooting the guest resets the automatic refresh. Manual
refresh remains available, and adding a source fetches only its index.

The BigBoss migration adds a missing `s5lbox-bigboss.list` to older guests.
It edits a private disk clone and replaces the live disk atomically, just
as the storage and Cydia permission repairs do.
The migration explicitly creates or reuses the two APT parent directories,
refuses a non-directory parent or unexpected existing file, and publishes an
independent recovery marker. It never rewrites arbitrary user APT files.

That APT build also hard-codes one `/etc/apt/trusted.gpg`; it does not scan the
modern `trusted.gpg.d` directory. Rootfs plan identity version 5 therefore
includes BigBoss's exact legacy public signing key in binary keyring form.
Already-installed guests use the disjoint `guest.apt-trust-v1` transaction, so
a machine that committed source/cache v2 still receives the missing key. A
missing file is created, the exact retained historical multi-key ring is
preserved, and an unknown existing keyring is refused rather than replaced.
The dynamic maintenance owner scan includes this journal before firmware opens
the shared live image. Signature checks remain enabled; the separate one-shot
guest helper removes only failed BigBoss index caches after publication.

Shut down and Restart share a virtual power switch for the two supported 7E18
kernels. The engine verifies the live kernel mappings and code fingerprints,
waits for user mode and delivers a deferred request to signal PID 1. This
lets launchd stop services before XNU syncs and unmounts the disk. The switch
selects halt at the normal reboot call so the engine can observe PMU standby.
It never synthesizes touches or waits for SpringBoard. An unknown kernel or a
timeout leaves the machine open. Force Power Off requires a separate action.

The compact ARM engine keeps executing unrelated code while the switch is
armed. It hands the entire 1 KiB instruction window containing each target
back to the interpreter, including on branches and window refills. From
delivery of the shutdown signal through the kernel's final sync, an idle CPU
advances to each device event without making the host thread sleep for the
same interval. This preserves guest service deadlines. Interactive pacing
is restored when the request ends.

A fresh boot can be canceled while the disk is still untouched. The block
adapter records the first attempted write, including a partial or failed one.
Only a healthy, unwritten cold start is eligible. A restored checkpoint may
already have dirty buffers, and maintenance always needs real power-off evidence.
Canceling startup releases the disk without publishing a shutdown checkpoint.

`OOCSHDWN.GO_STANDBY` is full guest power-off, not an ordinary suspend point.
The quiesced CPU deliberately loops, so restoring its CPU/RAM and preserving the
instruction timeline only reproduces a black powered-off machine. The retained-
RAM experiment corrected two real model defects: PCF50635 event banks now latch
behind their masks, and the PMU's active-low `INT_N` output reaches GPIOIC line
85 with level relatching gated by `INTEN`. Exact replay then reached and returned
from XNU's GPIO handler, but neither the PMU child nor CLCD was re-enabled after
two billion additional instructions (about 4.85 guest seconds). Forcing a stale
host Power release also left PMU `INT2=0x01`, GPIO line 85 disabled, and the CLCD
frame counter frozen. That experiment improved interrupt fidelity; it did not
produce a defensible wake path.

After PMU standby, automatic saves record the board and its disk sidecar with
unpowered RAM encoded as ordinary zero pages. The same format and checksum
checks apply to older full-RAM records. Running and hibernating sessions keep
all RAM bytes, as do explicit full snapshots.

Firmware restore therefore loads and validates the snapshot and external-media
sidecar long enough to identify `GO_STANDBY`, then destroys the powered-off
machine, creates a new one, reapplies the already validated engine controls, and
runs normal kernel bring-up against the same structurally validated work image.
The image is often clean after guest shutdown, but that bit is no longer assumed
to be reliable across every iPhone OS 3.1.3 shutdown. The one-shot
marker is consumed only after the post-boot hooks succeed. Ordinary running
checkpoints bypass this fallback and retain exact CPU/RAM restore semantics.
Physical validation of `9f3d107` cold-booted a powered-off 2 GiB machine to real
guest pixels, accepted slide-to-unlock, saved the home screen, and restored that
ordinary checkpoint at exactly 3,926.8 M instructions on the next open.

`/dev/rmd0` is a separate raw-character path through `_uiomove64`/`_copypv`, not
one of the two strategy calls. The raw bridge reproduces the reached
`mdevrw`/`uio_update` contract, including physical-user segment variants,
partial final iovecs, the exclusive `0xc0000000` user limit, and legacy ARM
1 KiB permission subpages. Resident user mappings use the bounded host-direct
path. A missing translation instead allocates one of four 128 KiB guest-RAM
bounce slots keyed by the entry kernel SP, temporarily selects the corresponding
physical-user segment, and lets XNU's own `_uiomove64` perform demand-zero and
COW fault handling. The completion SVC validates the pending SP and resulting
`uio`, restores the original segment, persists any completed write prefix, and
redirects to the saved LR. The slots are page-aligned, pairwise disjoint, and
reserved below `topOfKernelData`, so the guest allocator cannot reuse them.
Malformed or out-of-aperture bounded requests still return guest `ENXIO`,
`EINVAL`, or `EFAULT`; a host backend failure remains a fail-closed VM halt.

The closest public XNU `_mdevrw` performs one `uiomove64` and does not enforce a
logical EOF bound. The compatibility aperture therefore extends only 128 KiB
beyond the work image. A zero-initialized host-memory overlay makes tail writes
visible to later reads while the source and work files retain their exact
sizes. Anything beyond that bounded tail fails closed. This is narrower than
silently extending the host file while preserving allocation-tail coherence.

Run03 proved that the old raw-entry guard can be crossed, reaching its
420,000,000-instruction cap with `launchd` and fsck active, but fsck exited with
signal 8. Run04 at 405 M isolated the two repeatable causes: a write-side
demand-page fault at user VA `0x01001000` (`FSR 0x807`) on the 32 KiB offset-zero
raw read, and a 32 KiB read at `0x1bd30000` crossing media end `0x1bd33000`
(12 KiB media plus 20 KiB allocation tail). The `-p` and `-fy` fsck passes
reproduced the pair.

Fresh run05 provides the real-firmware evidence for the redirected design. It
reached its 430,000,000-instruction cap with exit status 0 after `launchd`,
`Running fsck on the boot volume...`, and
`/dev/md0 on / (hfs, local, noatime)`. Both raw
reads completed through native `_uiomove64`: two redirects, two completions,
zero pending continuations, 45,056 media bytes, and 20,480 coherent-tail bytes.
The complete external path recorded 6,901 reads (28,295,168 bytes), one
512-byte write, and zero failures; the work image remained exactly 466,825,216
bytes. The lowest free-page observation was 20,820 pages (81.33 MiB) at
425,852,928 instructions.

Run06 extended the same architecture to a clean 1,000,000,000-instruction cap.
It retained the two-redirect/two-completion raw result with zero guest errors
and zero pending continuations, while the aggregate external path reached
10,004 reads (40,994,304 bytes), 27 writes (107,008 bytes), and zero failures.
Strategy handled 10,002 reads and all 27 writes; the raw split remained 45,056
media bytes plus 20,480 coherent-tail bytes. The low-water mark was 17,221
pages (67.27 MiB) at 980,615,168 instructions. The work image stayed exactly
466,825,216 bytes, stderr was empty, and the source firmware hashes were
unchanged.

Run07 extended the same 128 MiB external-md architecture to a clean
2,000,000,000-instruction cap. It ended at PC `0x3145ad4c` in USR mode
(`CPSR 0x20000010`), after 731,259,769 USR instructions (36.6%).
`_thread_bootstrap_return` reached 92,620 and `_unix_syscall` 58,166. The
external path completed 12,782 reads (52,372,992 bytes), 82 writes (325,120
bytes), and zero failures; strategy accounted for 12,780 reads and all writes.
The raw two-redirect/two-completion result remained unchanged, with no raw
writes, guest errors, pending continuations, or guard writes. Final free memory
was 13,000 pages (50.78 MiB); the low was 12,983 pages (50.71 MiB) at
1,836,056,576 instructions. The work image and source hashes remained exact,
and stderr was empty.

Run09 repeated that full cap with the corrected display handoff enabled. The
harness stopped `OK` with empty stderr, although its host wrapper did not
provide an OS process exit marker. It retired 729,934,906 instructions in USR
mode (36.5%) and completed 12,798 reads (52,438,528 bytes) plus 82 writes
(325,120 bytes), with zero external-bridge failures. Its free-page low was
12,976 pages (50.69 MiB) at instruction 1,829,371,904. Source firmware hashes
remained unchanged.

This validates the compatibility seam at the reached path, but it does not
prove that SpringBoard rendered. Run07 disabled the framebuffer, and its CLCD
status, mask, and scanning values were all zero; it provides no display-path
evidence. A future IOMedia device or full NAND/VFL/FTL model can replace this
compatibility seam without changing the block/session API.

## CLCD handoff and live-scanout invariant

The CLCD register map now distinguishes window configuration from panel timing.
Offsets `0x0d8..0x0ec` are per-window auxiliary configuration pairs; the old
`TIMING` label for that range was incorrect. Offset `0x0e8` is additionally the
update word used by `AppleH1CLCD` during a window update. The actual display
timing state is `VIDTCON0..3` at offsets `0x20c`, `0x210`, `0x214`, and
`0x218`. `VIDCON0` at `0x200` carries the display-clock selection and scanout
gate.

The host-side N82 seed models an iBoot-compatible handoff. It plants
`VIDCON0 = 0x00000441` for the 54 MHz display clock divided by five, scanout
enabled, and exposes `VIDCON1 = 0x00000008` for inverted VCLK polarity.
`VIDTCON0`, `VIDTCON1`, and `VIDTCON3` are `0x00030303`, `0x000e0e0f`, and
`0x00000001`. `VIDTCON2` is derived from the requested window geometry as
`((width - 1) << 16) | (height - 1)`; the production N82 320x480 request yields
`0x013f01df`. The initial window-configuration words at `0x0d8`, `0x0e0`, and
`0x0e8` are `0x00001000`, with their paired auxiliary words clear. This state
is guest-visible and remains part of snapshot state.

An enabled RGB window is remembered configuration, not proof of live scanout.
The controller is running only when its start/stop state, the `CLCD_CTRL` global
enable, and `VIDCON0` bit 0 are all active. Frame ticking, CLCD-driven WFI wake
selection, and host frame publication use that same invariant, so a powered-down
controller cannot emit stale frames or interrupts merely because a window is
still configured.

The machine now also models both S5L8900 I2C controllers: i2c0 and i2c1 use
their real `0x3c600000` and `0x3c900000` MMIO windows and drive VIC0 lines 21
and 22. The controller model implements the reached start/resume/stop,
byte-event, NAK, selective write-one-to-clear, and level-IRQ behavior. A
PCF50635 PMU/RTC slave is attached to i2c0 at seven-bit address `0x73`, with
deterministic clock advancement and a bounded register bank. Controller,
transaction, and PMU state are part of snapshot v3; focused tests cover normal
transfers, NAK and IRQ semantics, RTC rollover, malformed state, and callback
rebinding after restore. This is not yet a cycle-accurate bus: byte events
complete immediately without bus-clock, clock-stretching, or arbitration timing.
The production RTC starts at the fixed 2010-01-01 epoch and is not synchronized
to the host; guest RTC writes remain unsupported.

Run08 exercised this handoff in a fresh display-enabled 128 MiB external-md
boot through a 600,000,000-instruction cap. Exact instruction-entry coverage
observed PCs inside both display-driver bundle ranges:
`AppleH1DisplayDrivers` recorded 675 observations and `AppleMerlotLCD` 409.
These observations do not prove retirement or that either driver's `start()`
succeeded. The CLCD MMIO page recorded zero accesses, while seeded
configuration remained live and guest-time ticking advanced IRQ status and the
frame counter: status 1, mask 0, scanning 1, `CLCD_CTRL = 0x41`,
`VIDCON0 = 0x441`, `VIDCON1 = 0x8`, window 0 active, and 386 frames.

That distinction matters. The published RGB frame was technically nonblack but
contained only 128 white pixels in one 8x16 block at the top-left; every other
pixel was black. The lifecycle ring recorded 70 events, zero pathname-copy
failures, service spawns through `notifyd`, and zero exact SpringBoard path
attempts. Thus run08 proves that the CPU reached PCs in both bundle ranges and
the corrected seed survived; it does not prove a successful `AppleH1CLCD`
start, guest CLCD programming, SpringBoard, or a useful display. The zero-MMIO
observation narrows the investigation but does not identify the exact blocker
without a longer run and more lifecycle evidence.

Run09 supplied that longer evidence through a fresh 2,000,000,000-instruction
cap. Its lifecycle ring retained 120 events and one exact stock SpringBoard
`posix_spawn` pathname attempt at instruction 635,280,837; one unrelated later
pathname copy failed. The entry event does not prove syscall success, a child
process, or execution of SpringBoard. `AppleH1DisplayDrivers` accumulated 687
entry observations, first at 126,211,220 and last at 1,571,737,384, with the
late extension consisting of only six two-instruction callbacks.
`AppleMerlotLCD` remained frozen at 409 observations, last at 211,410,011.
SPI0 saw only 13 early platform writes, and the guest still made no recorded
CLCD MMIO access. Seeded scanout advanced to 589 frames, but its final PPM was
byte-identical to run08: one 8x16 white block, exactly 128 white pixels, on
black. The architecture has therefore reached the SpringBoard launch request,
not, in run09 alone, a proved SpringBoard process or display handoff.

Run15 supplied the missing process proof. Its exact SETEXEC trace followed
image activation and `_load_machfile`, observed the kernel result epilogue at
`r0=0`, and committed user execution only after task/uthread/proc/PID
revalidation. That replacement address space retired 37,134,545 attributed user
instructions, including the untouched stock SpringBoard executable's
`LC_UNIXTHREAD`/exported `start` at `0x34e8` and later genuine SpringBoard
Objective-C methods. It took 882 exact traps, never entered exact-process
`_exit1`, and ended merely scheduled out in a validated `mach_msg` episode.

Run16 is the first real-firmware display smoke run with the I2C/PCF50635 model.
It reached its 250,000,000-instruction cap with host exit status 0 and empty
stderr. I2C0 recorded 57 START events, and all 44 observed controller wait-loop
conditions reached the exact post-wait checkpoint. The PMU start-failure path
was not taken; the pre-I2C parent and first-I2C call checkpoints were reached.
Together with the PMU console output and exact control flow, this proves PMU
start success and live PCF50635 bus traffic. The run still used the existing
zero-timeout IORTC patch, however, so direct `IORTC` resource publication
requires a one-patch diagnostic option or clearly identified targeted build
before that patch can be removed. The existing `-K` switch is not that
experiment: it disables the whole patch table and external-md rejects it.

Run16 also supersedes run09's “Merlot remained frozen” observation as a
historical stopping point. Both observed `AppleMerlotLCD` start calls returned
success, and `AppleH1CLCD::start_hardware` returned success. Exact
instruction-entry coverage rose to 10,803 observations in
`AppleH1DisplayDrivers` and 948 in `AppleMerlotLCD`. The CLCD page received 795
reads and 32 writes, including guest changes to the control and interrupt-mask
state. The display-adjacent pages at `0x39100000`, `0x39200000`, and
`0x39300000` also received traffic but were still unmodelled at that checkpoint;
their use alone was not evidence that any one of them was the current blocker.

The process and display contracts remain separate. Run15 recorded zero
exact-process or live-scanout framebuffer mutations; the CLCD state and PPM
remained seed-only. Run16 ended before any userspace instruction and its PPM
was still the seed-only 8x16 block, so the successful observed Merlot `start`
and H1 `start_hardware` returns are not a rendering claim.

Run17 performed the full 2,000,000,000-instruction display-enabled cold boot
with the I2C/PMU model and stopped normally at the configured cap with `OK`.
The exact SETEXEC activation succeeded again, the replacement process did not
enter exact-process `_exit1`, and the CLCD remained active at 320x480. The PPM
was byte-identical to the run15/run16 seed-only capture: 384 of 460,800 RGB
bytes were non-zero. The low-flow evidence reached SpringBoard's
`UIApplicationMain` call at `0x381e`, returned from
`registerForSystemEvents` to UIKit at `0x324a509c`, and returned `YES` from
`+[SpringBoard rendersLocally]` at `0x324a5b88`. It did not reach
`-[SpringBoard applicationDidFinishLaunching:]` at `0xa6f4`.

That narrowed the run17 boundary to UIKit's local CAWindowServer/display
startup before SpringBoard's launch callback. Run17 reached
`_IOMobileFramebufferGetDisplaySize+0x18` at `0x3110d024` with LR
`0x3123ef50`, inside
`CA::WindowServer::IOMFBDisplay::update_framebuffer`, so the path advanced into
the framebuffer geometry query. The most recent exact-process Mach episode
retained by run17 carried message ID 2816, the `io_service_close` routine ID,
and switched the target out while its receive path waited. H1 display-driver
instruction entries were observed during that episode through instruction
1,873,360,702, before `_wait_queue_assert_wait` at 1,873,361,179. These facts
do not identify the task-local port or connection, the userspace caller, or a
particular CLCD versus TV-out object. They also do not distinguish additional
latency from an emulation defect.

Run18 exercised that instrumentation in a normal display-enabled
2,500,000,000-instruction cold boot and stopped at the configured cap with
`OK`; it did not panic or enter the kernel debugger. The exact SETEXEC result
epilogue returned `r0=0` at 609,608,299, and the replacement process first
retired an identity-validated instruction at 609,722,091. It called
`UIApplicationMain` at 1,828,280,094, returned `YES` from
`+[SpringBoard rendersLocally]` at 1,852,111,473, and entered
`CAWindowServer` display discovery. SpringBoard's
`applicationDidFinishLaunching:` was still not observed.

The primary `AppleH1CLCD` display completed its open, framebuffer update,
layer-surface, constructor, and `new_server` paths. Display discovery then
opened a second, optional 720x480 `AppleH1TVOut` object. Its selector path
legitimately leaves the generic IOMobileFramebuffer surface ID at zero; that
zero is not evidence that primary CLCD setup failed. The optional object's
finalizer was reached at 1,873,357,991 and called `IOServiceClose` at
1,873,358,007. Exact message episode 2267 began at 1,873,358,082 with message ID
2816, asserted its wait at 1,873,361,179, and switched the SpringBoard thread
out at 1,873,362,063. No close return was observed. Other guest threads
continued normally to the 2.5 B cap, so this is a task-local wait rather than a
whole-emulator deadlock.

Static control flow and the run18 bus trace establish causality for that exact
wait. The TV-out close sleeps while queued or active swap work remains; only
the TV-out IRQ 30 filter/action clears that work and wakes the gate. Run18
recorded every access to its then-unmapped control, mixer, and SDO pages:
`0x39100000` had 86 reads and 201 writes, `0x39200000` had 105 reads and 45
writes, and `0x39300000` had 94 reads and 181 writes. VIC0 line 30 was enabled
in `0xc006269f`, but raw IRQ 30 never asserted because no device model supplied
the SDO VSYNC completion. This proves the cause of the observed close wait; it
does not prove that TV-out is the only remaining boot blocker.

The first post-run18 TV-out model mapped three independent byte-lane-safe 4 KiB
banks, retained unknown registers, derived each bank's ready bit from its own
run state, and modeled SDO `+0x280` bit 0 as a latched write-one-to-clear
pending bit with `+0x284` bit 0 as its mask. Mixer `+0x4c` remains a
nonasserting write-one-to-clear acknowledgement. IRQ 38, hotplug, TV signal,
IOSurface, framebuffer, and pixel synthesis are deliberately absent. Snapshot
v4 persists the three banks, phase, and frame counter, and WFI may advance to
the next deliverable TV-out IRQ.

Run19 supplied the first real-firmware verdict for that model. It routed all
three pages correctly and removed run18's shutdown-ready timeout warnings, but
ended control/mixer/SDO `0/5/1`, SDO pending/mask `0/0`. The initial aggregate
predicate therefore reported stopped, generated zero frames and no raw IRQ 30,
and never reached the shipped filter/action, gate wake, or close return. Static
driver control flow shows the architectural distinction: control `+0` is
conditional source-programming state with a valid independent run/ready
handshake; mixer `+0` and SDO `+0` are the persistent timing eligibility pair,
and the IRQ filter does not consult control `+0`. A surgical predicate change
must preserve control-ready behavior while letting `0/5/1` accumulate phase
and emit SDO VSYNC. The corrected local tree passes 23/23 Release tests, SoC
5,504/0, and snapshot 469/0. Exact correction commit `590d224` also passed
hosted
[core run 30091220128](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30091220128)
and [unsigned iOS run 30091220122](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30091220122).
Run20 supplied the real-firmware validation and completed the exact TV-out
filter/action/wake/close chain. It did not produce a rendered frame.

That verdict used exact source commit
`afa650e284c2b27b6a4a2a2b2d772e0f68e5dac9`; post-run hashes remained kernel
`0D8CDB339D37CF37A1DB2638FFF79272ECD63A17764BF7666EFA1618725DF70C`,
device tree
`4867C95FEDF544BDA2ECAA2626AE14C01A60D7771DC53FFE6FD3A6AAC8B8BA57`,
and rootfs
`C3251E7F092C939D5818E92086CB47680981CFB03731DE7B55D238C942EB5E82`.

Run19 otherwise repeated the SpringBoard boundary. `UIApplicationMain` was
called at 1,849,444,535, `rendersLocally` returned `YES` at 1,869,087,332, the
optional finalizer/close ran at 1,887,341,013/1,887,341,029, and ID-2816 waited
at 1,887,344,201 before the exact thread switched out at 1,887,345,137. The
finalizer-through-wait checkpoints are exactly 13,983,022 instructions later
than run18 without any later UI checkpoint. CLCD scanned the corrected
320x480, stride-1280 window for 662 frames, but the PPM remained exactly the
128-white-pixel seed with zero live-scanout writes. The separate targeted
unpatched-IORTC experiment also remains open.

Run20 exercised exact commit
`590d2248af4d7e5e92ec7bbd1be079c3bb415542`. Its architecture-level result is
that the modeled mixer+SDO clock/IRQ path is sufficient for the shipped
completion chain: the device counted 4 frames, VIC0 IRQ 30 entered the driver's
filter/action, the swap gate woke, and the PID 20 `IOServiceClose` user return
carried `r0=0` at 1,915,263,517. UIKit returned from `startWindowServer` at
1,919,831,289 with a decoded 320x480, stride-1280 display, and SpringBoard
entered `applicationDidFinishLaunching:` at 1,923,358,329.

Those callbacks do not change the presentation contract. `UIController` was
unreached, the live observer saw no RGB-visible scanout write, and the PPM
remained the seed with 0 changed pixels. Run20 then exited 9 at 1,937,979,818
on `0xEE274B10` in PID 20's libm `_fmod+0x1a8`. VFP11 defines that cp11
high-word transfer as `FMDHR d7, r4` (modern `VMOV.32 d7[1], r4`); it is not a
NEON lane operation.

The correction accepts VFPv2's low/high 32-bit transfers for `d0..d15` while
retaining traps for NEON-only lane widths, `d16..d31`, and reserved forms. It
also distinguishes an architectural guest Undefined exception from a fatal
emulator capability gap: denied user-mode FPEXC/FPSID access vectors into the
guest without exposing state or stopping the host. The local Release suite
passes 23/23; targeted VFP/ARM/JIT binaries pass 452/0, 810/0, and 347/0 under
focused strict builds. Exact-commit hosted
[core run 30095081111](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30095081111)
and
[unsigned iOS run 30095081184](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30095081184)
passed for `debec04`.

### Run21 architecture boundary

Run21 exercised that exact `debec04ff9b0faa469d5ad2ee7d75d1bf3b53b1a`
source against the original firmware. It exited 0 at the configured
2,500,000,000-instruction cap, **562,020,182 instructions beyond** run20's
libm failure. This makes the `FMDHR` / `VMOV.32 d7[1], r4` implementation a
firmware-validated reached-path correction.

The next observed boundary is not another CPU trap. SpringBoard entered
`applicationDidFinishLaunching:` at 1,923,358,329.
`-[SBTetherController isTethered]` returned false at 1,924,647,850, after which
SpringBoard continued through debugging/demo preferences, lock-button, and
platform-controller initialization. It then entered
`+[SBTelephonyManager sharedTelephonyManager]` at 1,965,837,070 and `-init`.
PID 20's last exact user instruction was 1,966,242,080, and its thread switched
out at 1,966,246,193 inside a shared-cache `mach_msg` before returning to the
telephony caller.

Post-run resolution identifies the architectural dependency exactly.
`_CTTelephonyCenterGetDefault` creates a CTServerConnection. A bootstrap lookup
for the literal `com.apple.commcenter` succeeds and returns port name
**0x4f07**. Its initial generated handshake enters at **0x30a1177c** and calls
`mach_msg` at **0x30a117e0** with request ID **0x0054b557**, send size
**0x834**, and receive size **0x30**. The SpringBoard thread blocks before
**0x30a117e4**. The generated stub leaves `msgh_size` and `reserved`
uninitialized, so the observed header size **6** is stale stock stack state,
not emulator corruption.

This proves the service and call boundary, not a reply, deadlock, queue-full
condition, or baseband cause. The next architecture trace must identify the
`ipc_mqueue_send` receiver and queue state and correlate CommCenter PID 24's
wait with the baseband/SPI observations. Because the unmodified UI startup
visits this synchronous dependency, M5 now requires implementing enough
faithful **graceful no-modem** behavior to let boot continue. Full telephony,
SIM, and cellular emulation remains later work.

The host-presentation contract also remains unfulfilled. `UIController` had
zero hits, the live-scanout observer recorded zero mutations, and the final PPM
was the exact seed, SHA-256
`CBAD1C110E67CAD553A2B4EEBBF46E7BF09255389851902B24816249294AF2AB`,
with zero changed pixels. The original firmware hashes were unchanged,
external-md failures were zero, guest-free memory bottomed at 50.63 MiB, and
the retained run directory occupies 447.27 MiB on F:. These data validate
continued execution and resource bounds, not rendered SpringBoard.

Later test-only commit `0670ab8` passes VFP 469/0 and hosted core/iOS runs
30096115501/30096115527. Latest hosted test-only `657e8d8` expands local helper
coverage to VFP 488/0 and passes hosted
[core run 30097023293](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30097023293)
and
[unsigned iOS run 30097023356](https://github.com/j0shua-SYSON/S5LBox/actions/runs/30097023356).
Neither later test tree inherits run21's firmware evidence.

In the planned shared-session design, host services cross explicit non-blocking
seams: frame descriptors out; bounded touch, PCM and network queues in/out;
storage and monotonic-clock operations; and a platform-specific JIT allocator.
The CPU thread remains the sole owner of machine state. UIKit, AVFAudio,
`kqueue` and similar APIs stay in host adapters.

## Memory map and idle-time invariants

The historical direct-RAM configuration models 512 MiB of SDRAM at
`[0x08000000, 0x28000000)`. NOR begins at `0x28000000`, so those half-open ranges
meet exactly and do not overlap. External-md instead fixes real-device-sized
128 MiB DRAM at `[0x08000000, 0x10000000)` and keeps its media token in
`[0xe0000000, 0x100000000)`, outside guest RAM. Machine initialization rejects a
larger direct aperture; older `-R 768` measurements are retained only as history.
The loader proves the active kernel, device tree, boot arguments, optional
direct RAM disk, external-md bounce reservation, and framebuffer ranges are
contained and pairwise disjoint before execution. Firmware-specific edits are
made only to the loaded kernel and device-tree copies; the exact-gated source
files remain original and immutable.

The current external-md planner puts the 320x480x4 framebuffer immediately
after the aligned static/raw-bounce reserve at
`[0x0885c000, 0x088f2000)` and advances physical `topOfKernelData` to the next
16 KiB boundary, `0x088f4000`, while preserving at least `0x11000` bytes of
bootstrap headroom. A firmware-free startup self-check pins those addresses.
Run18 predates this unified planner: its framebuffer was still at
`0x0ff6a000`, above its physical `topOfKernelData` of `0x0885c000`. Run19
validated boot arguments at `0x087db000`, raw bounce
`0x087dc000..0x0885c000`, framebuffer
`0x0885c000..0x088f2000`, and physical `topOfKernelData 0x088f4000` with the
exact 466,825,216-byte work image. The unchanged seed frame means this validates
layout and controller handoff, not SpringBoard rendering.

The CLCD handoff now validates the page-rounded physical mapping requested by
`AppleH1CLCD`: `stride * height` and its 4 KiB round-up must fit the driver's
32-bit allocation-size argument, and the complete mapping must end at or below
4 GiB. Invalid geometry fails atomically without partially changing window
state. This bounds host reads and frame publication, but it is memory-safety
hardening rather than evidence that SpringBoard rendered.

ARM1176 idle is modelled as a device-time operation rather than a fake CPU loop.
The exact CP15 wait-for-interrupt form used by XNU invokes a machine callback
that advances the timer and CLCD to the earliest enabled VIC edge capable of
waking the core. It does not increment the retired-instruction counter while the
CPU waits, and falls back safely when no future wake event is known. This keeps
snapshot instruction indices meaningful while avoiding billions of artificial
idle iterations.

## Guest hardware target: S5L8900

| | |
|---|---|
| SoC | Samsung **S5L8900** |
| CPU | ARM1176JZF-S, **ARMv6** (ARM + Thumb) @ 412 MHz |
| Used by | original iPhone, iPhone 3G, iPod touch 1G |
| Display | 320×480 |
| Target OS | **iPhone OS 3.1.3** (last of the 3.x line; decryption keys are public) |

The S5L8900 is deliberately chosen: it is the application processor of the
**iPhone 2G/3G** (minus the baseband/telephony block), so reaching it is the
shortest path to something that boots a *real iPhone's* OS. ARMv6 is also
simpler to emulate correctly than the ARMv7 (Cortex-A8, S5L8920) of the 3GS.

See [BOOT_CHAIN.md](BOOT_CHAIN.md) for how the firmware actually boots, and
[ROADMAP.md](ROADMAP.md) for the milestone plan.

## Build & deploy pipeline

```
  Development host (workspace-local builds and caches)
        │  write C + Obj-C, test core locally with MinGW/CMake
        ▼
  git push  ──►  GitHub Actions
        ├─ core-tests.yml   ubuntu + macOS: cmake + ctest   (seconds)
        └─ ios-build.yml    macOS runner: xcodebuild → ldid fake-sign → .ipa
        ▼
  download .ipa  ──►  install demo app on an iPhone (no jailbreak needed)
```

No macOS, Xcode, or WSL is needed on the development machine — a hosted macOS
runner performs the Apple-specific build. The workflow **fake-signs** the app
with `ldid -S` and does not use an Apple Developer account; installation still
depends on a compatible jailbreak/signing setup on the device.
