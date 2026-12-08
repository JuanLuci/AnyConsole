# Virtual Jaguar (libretro plugin)

AnyConsole plugin for Atari Jaguar, using the
[Virtual Jaguar](https://github.com/libretro/virtualjaguar-libretro) libretro core through [`libretro-host`](../../libretro-host).

Cartridges only (not the Jaguar CD). The BIOS (`jagboot.rom`) is optional.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Virtual Jaguar belongs to its authors, under the **GNU General Public License 3.0** (GPL-3.0). The APK ships
  `libvirtualjaguar_libretro.so`, built without modifications from <https://github.com/libretro/virtualjaguar-libretro> at commit `941e0e3f3247544f1b769847f26e87fd86755d5b`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Virtual Jaguar.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-virtualjaguar` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/virtualjaguar/build-core.ps1 -Jobs 4
```
