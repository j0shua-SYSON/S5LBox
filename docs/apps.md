# Playing from Apps

**Machines** starts iPhone OS. **Apps** opens a single installed app with
[touchHLE](https://touchhle.org/) while the machine is off. You can try a game
without waiting for iPhone OS to start or setting up a guest jailbreak.

## Play your first game

1. Finish firmware setup. In **Apps**, tap the name at the top left and select
   a machine, or choose **New Profile**. Give it a name and wait while S5LBox
   prepares its disk.
2. Open **Store** to browse [Legacy Store](legacy-store.md), or tap **+** to
   choose an IPA. Files copied into **On My iPhone → S5LBox → IPAs** also
   appear in the library. Choose **Install** for the app you want.
3. Tap the icon in **Apps**. Some games take over a minute to load on older
   devices. Save inside the game, then tap **Home** and let S5LBox finish
   closing it.

Choose an unencrypted IPA that includes ARMv6 code and supports iPhone OS
3.1.3 or earlier. Store filtering checks basic requirements. For examples
of working controls, saved progress and known problems, see the
[device tests](../integrations/touchhle-cpu/COMPATIBILITY.md).

## Controls

Tap the sliders beside **Home** for **Pause**, **Resume** and rotation.
If turning the device leaves the game sideways, use the arrows to turn the
picture in quarter turns. **Reset** restores the original angle. S5LBox
remembers manual rotation for each app on each machine.

Games that use tilt start with device motion. Choose **Show Tilt Pad** to
steer with a finger instead. Drag away from the center to tilt. Lifting
your finger returns to the **Resting Angle**. Try 25° for Super Monkey Ball
Lite's calibration or 30° for Cro-Mag Rally. Choose **Use Device Motion**
to switch back.

## Typing

Tap a text field to open the keyboard. Tap again inside a single-line
field to place the cursor. Use the keyboard button beside **Home** to hide
or reopen the keyboard without submitting the form. The app decides what
**Return** does.

## Switching between Apps and Machines

Each profile is a machine. Installing in one tab changes that same machine's
disk in the other tab. An app can read its own documents and preferences in
both modes. Apps that store data outside their container, require system
services or depend on the network can behave differently.

- **Save & close** keeps iPhone OS ready to resume. Its disk stays reserved.
  Choose **Open Machine**, resume it and use **Shut down** before opening
  that profile in Apps. To leave the session saved, use another profile.
- **Home** in Apps ends that run. Use the game's own save feature before
  leaving. S5LBox does not freeze a running game when you go Home.
- **Different profiles** have separate installed apps and saves. The IPA
  library is shared. Deleting a machine removes its installed apps and data.

If you prefer to run an app inside iPhone OS, use
[Machine Settings → Install IPA](live-ipa-usb.md). Some apps need AppSync in
the guest. On a jailbroken machine with Packages connected, **Machine
Settings → touchHLE** lets you choose **Use touchHLE** for individual
SpringBoard icons. Complete setup if prompted and wait for the respring.
**Use iPhone OS** switches the icon back.

## When an app has trouble

Apps is a preview. Internet access is unavailable inside touchHLE, even if
guest networking is enabled. Store downloads use S5LBox's own connection.
A working title screen does not guarantee that a game is playable.

Touch and hold an icon for **App Info** or **Clear Cache**. Clearing the
cache leaves documents and preferences in place. If an app keeps failing,
try it in iPhone OS. To [report a problem](https://github.com/j0shua-SYSON/S5LBox/issues),
include the app and version, S5LBox version, device model, iOS version, which
tab you used and the steps that reproduce it. Keep IPAs, firmware and private
data out of the report.
