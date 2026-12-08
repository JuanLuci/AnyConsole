# PokeMini (libretro plugin)

AnyConsole plugin for Pokémon mini, using the
[PokeMini](https://github.com/libretro/PokeMini) libretro core through [`libretro-host`](../../libretro-host).

The BIOS (`bios.min`) is optional: the core has a free one.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- PokeMini belongs to its authors, under the **GNU General Public License 3.0** (GPL-3.0). The APK ships
  `libpokemini_libretro.so`, built without modifications from <https://github.com/libretro/PokeMini> at commit `132111b76343559860532a1ccc094f93f1ed5650`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of PokeMini.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-pokemini` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/pokemini/build-core.ps1 -Jobs 4
```
