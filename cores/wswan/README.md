# Beetle Cygne (libretro plugin)

AnyConsole plugin for WonderSwan and WonderSwan Color, using the
[Beetle Cygne](https://github.com/libretro/beetle-wswan-libretro) libretro core through [`libretro-host`](../../libretro-host).

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Beetle Cygne belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libmednafen_wswan_libretro.so`, built without modifications from <https://github.com/libretro/beetle-wswan-libretro> at commit `4b01295838ea89e3f1355bbe4cb5cf98aa6108cd`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle Cygne.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-wswan` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/wswan/build-core.ps1 -Jobs 4
```
