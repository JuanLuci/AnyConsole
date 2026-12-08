# Handy (libretro plugin)

AnyConsole plugin for Atari Lynx, using the
[Handy](https://github.com/libretro/libretro-handy) libretro core through [`libretro-host`](../../libretro-host).

Needs the Atari Lynx BIOS (lynxboot.img) in the system folder: AnyConsole installs it when you add the file.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Handy belongs to its authors, under the **zlib license** (Zlib). The APK ships
  `libhandy_libretro.so`, built without modifications from <https://github.com/libretro/libretro-handy> at commit `bc55d462f0b2d6b073ea93dc552ebd73cec60fd1`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Handy.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-handy` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/handy/build-core.ps1 -Jobs 4
```
