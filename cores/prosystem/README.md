# ProSystem (libretro plugin)

AnyConsole plugin for Atari 7800, using the
[ProSystem](https://github.com/libretro/prosystem-libretro) libretro core through [`libretro-host`](../../libretro-host).

The BIOS (`7800 BIOS (U).rom`) is optional.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- ProSystem belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libprosystem_libretro.so`, built without modifications from <https://github.com/libretro/prosystem-libretro> at commit `8a88014287c7a01cd568067e5a557d0a2b2a051f`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of ProSystem.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-prosystem` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/prosystem/build-core.ps1 -Jobs 4
```
