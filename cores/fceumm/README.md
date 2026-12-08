# FCEUmm (libretro plugin)

AnyConsole plugin for NES and Famicom (including the Famicom Disk System), using
the [FCEUmm](https://github.com/libretro/libretro-fceumm) libretro core
through [`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, script) is MIT, see [LICENSE](LICENSE).
- FCEUmm (derived from FCE Ultra) belongs to its authors, under the **GNU General
  Public License 2.0** (or later). The APK ships
  `libfceumm_libretro.so` unmodified, built from
  <https://github.com/libretro/libretro-fceumm> at commit
  `fb919fb6fa881aaa6279b765d480220579e5c606` (pinned in `build-core.ps1`).
  Anyone distributing the APK must offer the corresponding source code (that
  address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of FCEUmm.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\fceumm\build-core.ps1
```

```powershell
.\gradlew.bat :cores:fceumm:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

Famicom Disk System games (`.fds`) need the `disksys.rom` BIOS, which
AnyConsole never ships: if you want it, put the file dumped from your own
console in the plugin's `system` folder. Cartridges (`.nes`, `.unf`) need
nothing.

## Tested

Headless, through the `HeadlessRunner` (see [tools/headless](../../tools/headless)):

- [AccuracyCoin](https://github.com/100thCoin/AccuracyCoin) (MIT): runs all 22
  pages; FCEUmm passes 84 of 147 tests (the core's accuracy limit).
- [Nova the Squirrel](https://github.com/NovaSquirrel/NovaTheSquirrel) (GPL-3):
  title, level select, input.
- [240p Test Suite](https://github.com/pinobatch/240p-test-mini) (GPL-2): menu and input.
