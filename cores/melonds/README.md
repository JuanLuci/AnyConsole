# melonDS (libretro plugin)

AnyConsole plugin for Nintendo DS, using the
[melonDS](https://github.com/libretro/melonDS) libretro core through [`libretro-host`](../../libretro-host).
Both screens come out stacked in a single frame (256x384). Without the
console files (`bios7.bin`, `bios9.bin`, `firmware.bin` in the system folder), the core
uses the FreeBIOS that comes with it and boots the game directly.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- melonDS is by Arisotura and contributors, under the **GNU General Public License 3.0**.
  The APK ships `libmelonds_libretro.so` unmodified, built from
  <https://github.com/libretro/melonDS> at commit `4081e8358e66f1ea11879560be6b813dfeaab75a`
  (pinned in `build-core.ps1`). Anyone distributing the APK must offer the
  corresponding source code (that address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of melonDS.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\melonds\build-core.ps1
```

```powershell
.\gradlew.bat :cores:melonds:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in. It is built with
melonDS's own software renderer and ARM64 JIT.

## Tested

On Windows, with the libretro buildbot DLL: `argvTest.nds` from
[nds-hb-menu](https://github.com/devkitPro/nds-hb-menu) (GPLv2, release
v0.11.0) boots through the FreeBIOS and writes "No arguments!" on the bottom screen.
