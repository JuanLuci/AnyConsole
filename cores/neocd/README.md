# NeoCD (libretro plugin)

AnyConsole plugin for Neo Geo CD, using the
[NeoCD](https://github.com/libretro/neocd_libretro) libretro core through [`libretro-host`](../../libretro-host).

Needs the Neo Geo CD BIOS (front-sp1.bin, top-sp1.bin or neocd.bin, plus 000-lo.lo) in the system folder (`neocd/`): AnyConsole installs it when you add the file.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- NeoCD belongs to its authors, under the **GNU Lesser General Public License 3.0** (LGPL-3.0). The APK ships
  `libneocd_libretro.so`, built without modifications from <https://github.com/libretro/neocd_libretro> at commit `b1e04c738cb48a1dae0574b8877f6a116d270ca1`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of NeoCD.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-neocd` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/neocd/build-core.ps1 -Jobs 4
```
