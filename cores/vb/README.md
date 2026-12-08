# Beetle VB (libretro plugin)

AnyConsole plugin for Virtual Boy, using the
[Beetle VB](https://github.com/libretro/beetle-vb-libretro) libretro core through [`libretro-host`](../../libretro-host).

The Virtual Boy's 3D comes out as anaglyph (red and blue) or side by side, in the core options.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Beetle VB belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `libmednafen_vb_libretro.so`, built without modifications from <https://github.com/libretro/beetle-vb-libretro> at commit `3d8052cfee21bf3987545edc684c37f150155d4f`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle VB.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-vb` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores/vb/build-core.ps1 -Jobs 4
```
