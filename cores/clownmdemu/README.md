# ClownMDEmu (libretro plugin)

AnyConsole plugin for Mega CD, using the
[ClownMDEmu](https://github.com/Clownacy/clownmdemu-libretro) libretro core through [`libretro-host`](../../libretro-host).

Runs Mega CD without a BIOS (ClownMDEmu has its own). Here it only opens discs: Mega Drive cartridges stay on BlastEm.

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- ClownMDEmu belongs to its authors, under the **GNU Affero General Public License 3.0 or later** (AGPL-3.0-or-later). The APK ships
  `libclownmdemu_libretro.so`, built without modifications from <https://github.com/Clownacy/clownmdemu-libretro> at commit `a4e557c73258e890fd94542d88c6249d8d98ed75`
  (pinned in `build-core.ps1`, with the libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of ClownMDEmu.

## Building

Runs on GitHub CI (the `.so` comes out in the `core-clownmdemu` artifact of the
Android workflow) or on the PC, with git, Android NDK 28.2, CMake and Ninja and PowerShell 7.

```powershell
pwsh -File cores/clownmdemu/build-core.ps1 -Jobs 4
```
