# Licenses and source code

Open **App Settings → Advanced → Licenses** to read the notices included
with your build. **Sources** links to the exact revision used to build the
IPA. The licenses below apply to their respective components.

| Component | Source and notices |
| --- | --- |
| S5LBox, including its C interpreter and CPU adapter | [MIT](../LICENSE) |
| Modified touchHLE runtime | [Original project](https://github.com/touchHLE/touchHLE), [changes in S5LBox](../third_party/touchhle/S5LBOX-INTEGRATION.md), [MPL 2.0](../third_party/touchhle/LICENSE) |
| OpenAL Soft | [Bundled source](../third_party/touchhle/vendor/openal-soft), [GNU Library GPL](../third_party/touchhle/vendor/openal-soft/COPYING) |
| PVRTDecompress and stb | [PVRTDecompress notice](../third_party/touchhle/vendor/PVRTDecompress/LICENSE.md), [stb license](../third_party/touchhle/vendor/stb/LICENSE) |
| Rust dependencies, including the SDL bindings | [Locked versions](../third_party/touchhle/Cargo.lock), **Rust dependencies** and **Rust licenses** in the app |
| Guest libraries | [Origins, source links, rebuild instructions and licenses](../third_party/touchhle/touchHLE_dylibs/README.md) for libgcc, libstdc++, zlib, SQLite and libxml2 |
| Fonts | [Liberation](../third_party/touchhle/touchHLE_fonts/LICENSE.liberation) and [Noto](../third_party/touchhle/touchHLE_fonts/LICENSE.noto) |
| Guest package service and launch support | [Service notices](../app/Resources/GuestPackages/GuestPackageNotices.txt), [launcher notices](../integrations/touchhle-cpu/guest-launch-NOTICE.txt) and [APSL 2.0](../app/Resources/GuestPackages/APSL-2.0.txt) for Apple Csu startup code |

The touchHLE project distributes its [source under MPL 2.0 and upstream
binaries under GPL 3.0 or later](../third_party/touchhle/README.md#license).
The [GNU GPL 3.0 text](../third_party/touchhle/COPYING.GPL3) is also included.
S5LBox builds its modified copy from source with its own ARM interpreter.
The upstream Dynarmic backend is excluded from the build.

## Rebuilding from source

Check out the revision listed under **Sources** or use the matching source
archive from [Releases](https://github.com/j0shua-SYSON/S5LBox/releases).
The [integrated build instructions](../integrations/touchhle-cpu/README.md#building-for-ios)
cover the guest helper, Rust static library and iOS host. To relink changes
to OpenAL Soft, edit the bundled source before rebuilding the library in a
clean target directory and linking the app again.

The [packaging script](../tools/package_touchhle_ios.py) reads the dependency
list produced by the Rust build, collects notices from the resolved sources
and adds them to the IPA before signing. For offline access, unzip the IPA
and open `Payload/S5LBox.app/Notices`. Font and guest library licenses are
beside their files in `touchHLE_fonts` and `touchHLE_dylibs`. The guest package
service notice and APSL text are in the app bundle's root directory.

Thanks to the touchHLE team, the authors of its dependencies and everyone
who contributed hardware research, test results and bug reports.
