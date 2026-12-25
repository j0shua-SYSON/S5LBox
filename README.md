# S5LBox

**Classic iPhone OS. On your iPhone or iPad.**

Slide to unlock. Open an old favorite. Make it yours again.

Boot the iPhone 3G's **iPhone OS 3.1.3** in **Machines**, or open a favorite
game straight from **Apps** with [touchHLE](https://touchhle.org/). Both use
the same apps and saves for each machine. No JIT or jailbreak is required on
your iPhone or iPad.

[Download S5LBox](https://github.com/j0shua-SYSON/S5LBox/releases)

<table>
  <tr>
    <td align="center"><a href="docs/images/readme-classic-iphone.jpg"><img src="docs/images/readme-classic-iphone.jpg" width="180" alt="iPhone OS 3.1.3 running in S5LBox"></a><br><strong>iPhone OS</strong></td>
    <td align="center"><a href="docs/images/readme-device-controls.jpg"><img src="docs/images/readme-device-controls.jpg" width="180" alt="S5LBox device controls"></a><br><strong>Controls</strong></td>
    <td align="center"><a href="docs/images/readme-packages.jpg"><img src="docs/images/readme-packages.jpg" width="180" alt="WinterBoard listing in S5LBox Packages"></a><br><strong>Packages</strong></td>
  </tr>
</table>

## What you can do

- **Rediscover the classics.** Explore the familiar Home screen, built-in apps,
  and compatible apps from the early days of iPhone.
- **Jump straight into a game.** Play supported titles like Angry Birds and
  Fruit Ninja without booting iPhone OS. Rotate the screen, pause a game,
  or steer with device motion or the on-screen tilt pad.
- **Set up in a few taps.** Download iPhone OS inside S5LBox, or import your own
  firmware file. Keep multiple versions and pick one for each new machine.
- **Bring your apps.** Import `.ipa` files directly or put them in S5LBox's
  **IPAs** folder in Files. Choose what to install, one app at a time, without
  closing the running machine.
- **Browse Legacy Store.** Search for apps, choose compatible archived versions,
  and download them straight into your library.
- **Explore your files.** Browse, preview, import, and export guest files from
  Machine Settings. Full filesystem access is available after guest jailbreak.
- **Install tweaks and themes.** Add Cydia and use the built-in **Packages** browser
  to explore sources, search, install, update, and remove packages. It handles
  required packages and tells you when a restart is needed.
- **Keep your own collection.** Create separate machines for different apps
  and experiments. Name them, keep their data separate, and let storage grow
  as you fill it. New machines get up to 8 GB. Choose a smaller disk in **Advanced**.
- **Pick up where you left off.** Save and resume your session.
- **Stay in control.** Use Home, sleep, volume, and silent controls, pause when
  you need to, and connect your machine to the internet. Sound and microphone
  support are also available, though still experimental.

Everyday controls stay simple. Choose the modern, Home-only, or classic
interface in **Advanced**, alongside the extra options.

## Get started

You'll need an iPhone or iPad running **iOS / iPadOS 13 or later** and several gigabytes
of free storage.

1. Download **S5LBox.ipa** from [Releases](https://github.com/j0shua-SYSON/S5LBox/releases)
   and install it with your preferred IPA installer.
2. Open S5LBox and tap **Download iPhone OS**. Already have the iPhone 3G's
   iPhone OS 3.1.3 firmware file? Choose **Import IPSW** instead.
3. Keep S5LBox open while setup finishes, then tap **Start iPhone OS**.

Use **Save & close** to resume a machine later. To use its apps in the
[Apps tab](docs/apps.md), choose **Shut down** first. You can also create
a separate profile in Apps without starting iPhone OS.

[Whited00r 7.1 Normal for iPhone 3G](docs/firmware-library.md) is supported
through manual import. Stock downloads come directly from Apple.
S5LBox includes no Apple firmware or games.

## Good to know

- **Apps is a preview.** Some games take a minute or longer to load. Others
  have incomplete controls or graphics, or stop at startup. Apps running
  through touchHLE have no internet access.
  [See what we tested](integrations/touchhle-cpu/COMPATIBILITY.md).
- **For iPhone OS**, use unencrypted IPAs built for the iPhone 3G and
  iPhone OS 3.1.3 or earlier. Some need AppSync, included by default when
  you jailbreak a stock machine.
- **Packages** may need a guest restart after the first respring.
  You can also manage tweaks in Cydia.

Back up anything important before experimenting.

## Learn more

- [Changelog](CHANGELOG.md)
- [Using Apps](docs/apps.md) · [Legacy Store](docs/legacy-store.md) · [Firmware](docs/firmware-library.md)
- [Installing apps in iPhone OS](docs/live-ipa-usb.md) · [Packages and tweaks](docs/native-package-manager.md)
- [Guest files](docs/guest-files.md)
- [Audio](docs/audio.md) · [Storage options](docs/DISK-SIZE-PRESETS.md)
- [Building and technical details](docs/README-DETAILED.md) · [Architecture](docs/ARCHITECTURE.md)
- [Report a problem](https://github.com/j0shua-SYSON/S5LBox/issues)

## Credits and licenses

Created by [j0shua-SYSON](https://github.com/j0shua-SYSON). S5LBox's original
code is [MIT licensed](LICENSE). Thanks to the
[touchHLE contributors](https://github.com/touchHLE/touchHLE) for the runtime
behind Apps. Third-party components have their own licenses. See
[licenses and source code](docs/licenses.md) or **App Settings → Advanced → Licenses**.

S5LBox is an independent project with no affiliation with Apple.
