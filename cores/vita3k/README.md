# Vita3K (PS Vita libretro plugin)

AnyConsole plugin for PS Vita, using the libretro port of [Vita3K](https://github.com/Vita3K/Vita3K)
through [`libretro-host`](../../libretro-host). The port is
<https://github.com/WizzardSK/vita3k-libretro> (branch `libretro`), the one the libretro buildbot ships for
Android arm64.

- Needs Vulkan 1.1.
- Needs the Vita firmware (`PSP2UPDAT.PUP` from PlayStation's site) in `system/vita3k/firmware.pup`, plus `preinst.pup` (and optionally `font.pup`); AnyConsole's Add puts them there by name. The core installs them on the first game.
- Games: `.vpk` or `.pkg`. No save states.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- The emulator belongs to its authors, under the **GNU General Public License 2.0 or later** (GPL-2.0-or-later). The APK ships
  `libvita3k_libretro.so`, built without modifications from <https://github.com/WizzardSK/vita3k-libretro> at commit
  `4ff952424e3c905dcf8c161f211434d23cf61688` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the
  AIDL contract; the shell is not a derivative work of it.

## Building

Linux only, and long: it runs on GitHub CI and the `.so` comes out in the
`core-vita3k` artifact of the Android workflow. Outside CI: Linux, git,
Android NDK 29.0.14206865, CMake, Ninja and PowerShell 7.

```powershell
pwsh -File cores/vita3k/build-core.ps1 -Jobs 4
```