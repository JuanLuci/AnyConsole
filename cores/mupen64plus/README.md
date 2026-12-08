# Mupen64Plus-Next (libretro plugin)

AnyConsole plugin for n64, using the
[Mupen64Plus-Next](https://github.com/libretro/mupen64plus-libretro-nx) libretro core through [`libretro-host`](../../libretro-host).

No BIOS needed. The buildbot's `gles3` build (GLideN64 on GLES 3).

**Not yet run on a device.** It uses the adapter's GLES path (`runtime/retro/src/hw.rs`), which has already run on a device with PPSSPP.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Mupen64Plus-Next belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0; parts such as GLideN64 are also GPLv2, and parallel-rdp is MIT). The APK ships
  `libmupen64plus_next_gles3_libretro.so`, built without modifications from <https://github.com/libretro/mupen64plus-libretro-nx> at commit `8623e490a8773fcb6c10f424cebbdb0ac44e88ea`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Mupen64Plus-Next.

## Building

It is a large build (submodules, heavy C++): it runs on GitHub CI, one job
per core, and the `.so` comes out in the `core-mupen64plus` artifact of the Android workflow. To run it
outside CI: git, Android NDK 28.2, CMake and Ninja (or just the NDK, for the
ndk-build cores), and PowerShell 7.

```powershell
pwsh -File cores\mupen64plus\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:mupen64plus:installDebug
```
