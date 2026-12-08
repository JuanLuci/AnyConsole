# MAME (libretro plugin)

AnyConsole plugin for arcade, using the
[MAME](https://github.com/libretro/mame) libretro core through [`libretro-host`](../../libretro-host).

The game is the whole romset (`.zip` or `.7z`, with the name MAME expects, e.g.
`sf2.zip`): the shell does not extract arcade archives when this core is
installed (`Importer.keepsWhole`). Board-BIOS-only romsets (`neogeo.zip`,
`pgm.zip`, `naomi.zip`...) are installed in `mame/bios` in the system folder,
where the core looks, besides the game's folder. The romsets must match the
MAME version of the commit below.

Renders in software (MAME's Android build has no OpenGL) and uses MAME's own
ARM64 recompiler on the CPUs that have a DRC.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- MAME belongs to its authors, under the **GNU General Public License 2.0 or later** (GPL-2.0-or-later; parts BSD-3-Clause). The APK ships
  `libmame_libretro.so`, built without modifications from <https://github.com/libretro/mame> at commit `cbcc82810e126c0fdb6fbae4ecef66bf71ff3dde`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of MAME.

## Building

It is the largest build of all (hours, GENie + make): it runs on GitHub CI, on
Linux, and the `.so` comes out in the `core-mame` artifact of the Android workflow. Outside CI:
Linux, git, make, Python 3, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/mame/build-core.ps1 -Jobs 4
```
