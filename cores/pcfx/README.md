# Beetle PC-FX (libretro plugin)

AnyConsole plugin for PC-FX, using the
[Beetle PC-FX](https://github.com/libretro/beetle-pcfx-libretro) libretro core through [`libretro-host`](../../libretro-host).

Needs the PC-FX BIOS (pcfx.rom) in the system folder: AnyConsole installs it when you add the file.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Beetle PC-FX belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libmednafen_pcfx_libretro.so`, built without modifications from <https://github.com/libretro/beetle-pcfx-libretro> at commit `c1650bad5fbdcc3c3ccd45e29e3983e1ccf16cff`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle PC-FX.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-pcfx` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/pcfx/build-core.ps1 -Jobs 4
```
