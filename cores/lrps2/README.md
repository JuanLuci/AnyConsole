# LRPS2 (libretro plugin)

AnyConsole plugin for ps2, using the
[LRPS2](https://github.com/libretro/ps2) libretro core through [`libretro-host`](../../libretro-host).

Needs the user's PS2 BIOS in `pcsx2/bios` in the system folder.

**Not yet run on a device.** It uses the adapter's GLES path (`runtime/retro/src/hw.rs`), which has already run on a device with PPSSPP.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- LRPS2 belongs to its authors, under the **GNU General Public License 3.0** (GPL-3.0; PCSX2 is GPLv3 or later). The APK ships
  `libpcsx2_libretro.so`, built from <https://github.com/libretro/ps2> at commit `528014fc3fc4e462856777ba9ea2aa033cf82abc`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe), with one modification of ours: the patch
  inside `build-core.ps1` (the core reads the game serial from the disc after loading a save state). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of LRPS2.

## Building

It is a large build (submodules, heavy C++): it runs on GitHub CI, one job
per core, and the `.so` comes out in the `core-lrps2` artifact of the Android workflow. To run it
outside CI: git, Android NDK 28.2, CMake and Ninja (or just the NDK, for the
ndk-build cores), and PowerShell 7.

```powershell
pwsh -File cores\lrps2\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:lrps2:installDebug
```
