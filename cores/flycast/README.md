# Flycast (libretro plugin)

AnyConsole plugin for dc, using the
[Flycast](https://github.com/flyinghead/flycast) libretro core through [`libretro-host`](../../libretro-host).

Runs without a BIOS (HLE). With the user's `dc_boot.bin` and `dc_flash.bin` in `system/dc`, it uses the real BIOS.

**Not yet run on a device.** It uses the adapter's GLES path (`runtime/retro/src/hw.rs`), which has already run on a device with PPSSPP.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Flycast belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libflycast_libretro.so`, built without modifications from <https://github.com/flyinghead/flycast> at commit `9f4baa92a4fb9c9390e0e04f786a4a46284847aa`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Flycast.

## Building

It is a large build (submodules, heavy C++): it runs on GitHub CI, one job
per core, and the `.so` comes out in the `core-flycast` artifact of the Android workflow. To run it
outside CI: git, Android NDK 28.2, CMake and Ninja (or just the NDK, for the
ndk-build cores), and PowerShell 7.

```powershell
pwsh -File cores\flycast\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:flycast:installDebug
```
