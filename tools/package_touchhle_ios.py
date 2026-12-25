"""Package the normal and isolated iOS builds from one unsigned executable."""

from pathlib import Path
import plistlib
import shutil
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "work"
INPUT = WORK / "hle-integrated/S5LBox.app"
NORMAL = "com.j0shua.S5LBox"
TEST = NORMAL + ".TouchHLETest"
RUNTIME = ROOT / "third_party/touchhle"


def check(condition, message):
    if not condition:
        raise SystemExit(message)


def add_notices(app):
    folder = app / "Notices"
    folder.mkdir()
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    (folder / "Sources.txt").write_text(
        "S5LBox includes a modified version of touchHLE.\n"
        "touchHLE © 2023–2026 touchHLE project contributors.\n"
        "https://github.com/touchHLE/touchHLE\n\n"
        "Source code for this build, including modifications and build instructions\n"
        f"https://github.com/j0shua-SYSON/S5LBox/tree/{revision}\n\n"
        "See touchHLE_dylibs and touchHLE_fonts for library and font notices.\n",
        encoding="utf-8",
    )
    build = WORK / "touchhle-ios-target/aarch64-apple-ios/release/build"
    dependencies, = build.glob("touchHLE-*/out/rust_dependencies.txt")
    for name, source in {
        "S5LBox": ROOT / "LICENSE",
        "touchHLE": RUNTIME / "LICENSE",
        "OpenAL-Soft": RUNTIME / "vendor/openal-soft/COPYING",
        "PVRTDecompress": RUNTIME / "vendor/PVRTDecompress/LICENSE.md",
        "stb": RUNTIME / "vendor/stb/LICENSE",
        "Rust-dependencies": dependencies,
        "Guest-launch": ROOT / "integrations/touchhle-cpu/guest-launch-NOTICE.txt",
    }.items():
        shutil.copyfile(source, folder / (name + ".txt"))


def validate(app, identifier, display):
    info = plistlib.loads((app / "Info.plist").read_bytes())
    spec = plistlib.loads((ROOT / "app/Info.plist").read_bytes())
    for key, value in {
        "CFBundleIdentifier": identifier,
        "CFBundleDisplayName": display,
        "CFBundleExecutable": "S5LBox",
        "CFBundleShortVersionString": spec["CFBundleShortVersionString"],
        "CFBundleVersion": spec["CFBundleVersion"],
        "MinimumOSVersion": "13.0",
        "UIDeviceFamily": [1, 2],
    }.items():
        check(info.get(key) == value, f"Unexpected {key} in {app.name}")
    check(not (app / "embedded.mobileprovision").exists(), "Unexpected profile")
    check(b"VMTouchHLEOfflineAppsViewController" in (app / "S5LBox").read_bytes(),
          "Apps launcher missing from executable")
    for name in ("s5lbox-hle-launch.deb", "s5lbox-package-service",
                 "touchHLE_default_options.txt", "GuestPackageNotices.txt",
                 "Notices/touchHLE.txt", "Notices/Rust-dependencies.txt",
                 "touchHLE_dylibs/libz.1.2.3.dylib", "touchHLE_dylibs/COPYING.libz",
                 "touchHLE_fonts/LiberationSans-Regular.ttf", "touchHLE_fonts/LICENSE.noto"):
        check((app / name).is_file() and (app / name).stat().st_size, f"Missing {name}")
    for path in app.rglob("*"):
        check(not path.is_symlink() and path.suffix.lower() not in {
            ".ipa", ".ipsw", ".dmg", ".img", ".mobileprovision", ".p12", ".app"
        }, f"Unexpected resource {path.name}")


def package(directory, filename, identifier, display):
    output = WORK / directory
    app = output / "Payload/S5LBox.app"
    shutil.copytree(INPUT, app)
    if identifier == TEST:
        path = app / "Info.plist"
        info = plistlib.loads(path.read_bytes())
        info.update(CFBundleIdentifier=identifier, CFBundleDisplayName=display)
        path.write_bytes(plistlib.dumps(info, fmt=plistlib.FMT_BINARY))
    validate(app, identifier, display)
    subprocess.run(["codesign", "--force", "--sign", "-", "--timestamp=none",
                    "--identifier", identifier, "--entitlements",
                    ROOT / "app/S5LBox.entitlements", app], check=True)
    subprocess.run(["codesign", "--verify", "--strict", app], check=True)
    entitlements = subprocess.check_output(
        ["codesign", "--display", "--entitlements", ":-", app]
    )
    check(plistlib.loads(entitlements) == {}, "Unexpected signing entitlements")
    subprocess.run(["zip", "-qry", filename, "Payload"], cwd=output, check=True)
    with zipfile.ZipFile(output / filename) as archive:
        check(archive.testzip() is None, "Corrupt IPA")
        signed_info = plistlib.loads(archive.read("Payload/S5LBox.app/Info.plist"))
        check(signed_info["CFBundleIdentifier"] == identifier, "Wrong IPA identifier")
        print(filename, identifier, signed_info["CFBundleShortVersionString"])


if __name__ == "__main__":
    subprocess.run(["xcrun", "lipo", INPUT / "S5LBox", "-verify_arch", "arm64"], check=True)
    add_notices(INPUT)
    package("hle-release", "S5LBox.ipa", NORMAL, "S5LBox")
    package("hle-integrated-package", "S5LBox-touchHLE.ipa", TEST, "S5LBox touchHLE")
