"""Package the normal and isolated iOS builds from one unsigned executable."""

import json
from pathlib import Path
import plistlib
import re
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


def cargo_packages():
    # build.rs has already resolved these exact versions with cargo-license.
    return json.loads(subprocess.check_output([
        "cargo", "+stable", "metadata", "--format-version", "1", "--locked",
        "--offline", "--manifest-path", RUNTIME / "Cargo.toml",
    ], cwd=ROOT))["packages"]


def rust_notices(dependencies, destination):
    """Include full notices and group identical texts without losing attribution."""
    packages = {(p["name"], p["version"]): Path(p["manifest_path"]).parent
                for p in cargo_packages()}
    rows = dependencies.read_text(encoding="utf-8").splitlines()
    texts = {}
    for row in rows:
        match = re.match(r"^- (\S+) version ([^ ,]+)", row)
        check(match, "Unexpected dependency listing format")
        name, version = match.groups()
        base = packages[name, version]
        # Some components share the parent project's license. mach_object
        # declares Apache-2.0 but its crate does not ship a copy of the text.
        if name == "s5lbox-touchhle-cpu":
            paths = [ROOT / "LICENSE"]
        elif name == "sdl2-sys":
            paths = [base.parent / "LICENSE", base / "SDL/LICENSE.txt"]
        elif name == "mach_object":
            paths = [next(path for (dep, _), path in packages.items()
                          if dep == "serde") / "LICENSE-APACHE"]
        else:
            paths = sorted(p for p in base.iterdir()
                           if p.name.upper().startswith(("LICENSE", "LICENCE", "COPYING",
                                                        "COPYRIGHT", "NOTICE")) and p.is_file())
        check(paths, f"Missing notices for {name} {version}")
        for path in paths:
            text = path.read_text(encoding="utf-8").strip()
            check(text, f"Empty notice for {name} {version}")
            texts.setdefault(text, []).append(f"{name} {version} ({path.name})")
    check(texts, "Empty dependency inventory")
    with destination.open("w", encoding="utf-8") as out:
        for text, components in texts.items():
            out.write("\n".join(components) + "\n\n" + text + "\n\n---\n\n")
    print(f"Collected {len(texts)} notice texts for {len(rows)} Rust packages")


def dependency_list():
    # Cargo may place intermediates in a separate build directory. Its JSON
    # messages report the exact build script output, including cached builds.
    messages = WORK / "touchhle-ios-cargo.jsonl"
    if messages.is_file():
        outputs = set()
        for line in messages.read_text(encoding="utf-8").splitlines():
            if not line.startswith("{"):
                continue
            event = json.loads(line)
            if event.get("reason") == "build-script-executed":
                path = Path(event["out_dir"]) / "rust_dependencies.txt"
                if path.is_file():
                    outputs.add(path.resolve())
    else:
        # Direct local packaging following an ordinary cargo build.
        build = WORK / "touchhle-ios-target/aarch64-apple-ios/release"
        outputs = set(build.rglob("rust_dependencies.txt"))
    check(len(outputs) == 1, f"Expected one Cargo license inventory, found {len(outputs)}")
    return outputs.pop()


def add_notices(app):
    folder = app / "Notices"
    folder.mkdir()
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    # Carry the upstream binary notice verbatim alongside its license text.
    notices = (RUNTIME / "src/licenses.rs").read_text(encoding="utf-8")
    binary = re.search(r'const MAIN_LICENSE: &str = "(.*?)";', notices, re.DOTALL)
    check(binary and "GNU General Public License" in binary[1], "Missing binary notice")
    (folder / "Sources.txt").write_text(
        "S5LBox includes a modified version of touchHLE.\n"
        "touchHLE © 2023–2026 touchHLE project contributors.\n"
        "https://github.com/touchHLE/touchHLE\n"
        "The modified touchHLE source is available under MPL 2.0.\n"
        "The upstream touchHLE binary notice follows (see GPL-3.0.txt).\n"
        f"{binary[1]}\n"
        "Source code for this build, including modifications and build instructions\n"
        f"https://github.com/j0shua-SYSON/S5LBox/tree/{revision}\n\n"
        "See touchHLE_dylibs and touchHLE_fonts for library and font notices.\n",
        encoding="utf-8",
    )
    dependencies = dependency_list()
    rust_notices(dependencies, folder / "Rust-licenses.txt")
    for name, source in {
        "S5LBox": ROOT / "LICENSE",
        "touchHLE": RUNTIME / "LICENSE",
        "GPL-3.0": RUNTIME / "COPYING.GPL3",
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
                 "Notices/Sources.txt", "Notices/S5LBox.txt", "Notices/PVRTDecompress.txt",
                 "Notices/stb.txt", "Notices/touchHLE.txt", "Notices/Rust-dependencies.txt",
                 "Notices/GPL-3.0.txt", "Notices/Rust-licenses.txt", "APSL-2.0.txt",
                 "Notices/Guest-launch.txt", "Notices/OpenAL-Soft.txt",
                 "touchHLE_dylibs/libz.1.2.3.dylib", "touchHLE_dylibs/COPYING.libz",
                 "touchHLE_dylibs/README.md", "touchHLE_dylibs/COPYING.libstdcxx",
                 "touchHLE_dylibs/COPYING.libgcc", "touchHLE_dylibs/COPYING.libsqlite3",
                 "touchHLE_dylibs/COPYING.libxml2", "touchHLE_fonts/LICENSE.liberation",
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
