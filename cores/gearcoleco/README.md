# Gearcoleco (libretro plugin)

AnyConsole plugin for ColecoVision, using the
[Gearcoleco](https://github.com/drhelius/Gearcoleco) libretro core through [`libretro-host`](../../libretro-host).

Needs the ColecoVision BIOS (colecovision.rom) in the system folder: AnyConsole installs it when you add the file.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Gearcoleco belongs to its authors, under the **GNU General Public License 3.0** (GPL-3.0). The APK ships
  `libgearcoleco_libretro.so`, built without modifications from <https://github.com/drhelius/Gearcoleco> at commit `bfe7d3109ca23b0f677362d45331985a67f5cad5`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Gearcoleco.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-gearcoleco` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/gearcoleco/build-core.ps1 -Jobs 4
```
