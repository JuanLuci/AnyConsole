# Beetle NGP (libretro plugin)

AnyConsole plugin for Neo Geo Pocket and Pocket Color, using the
[Beetle NGP](https://github.com/libretro/beetle-ngp-libretro) libretro core through [`libretro-host`](../../libretro-host).

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Beetle NGP belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libmednafen_ngp_libretro.so`, built without modifications from <https://github.com/libretro/beetle-ngp-libretro> at commit `a50d5ac288a81f2104ddf43195a4efdd15c72227`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle NGP.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-ngp` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/ngp/build-core.ps1 -Jobs 4
```
