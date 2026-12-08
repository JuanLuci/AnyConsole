# ARMSX2 (libretro plugin)

AnyConsole plugin for PS2, using the
[ARMSX2](https://github.com/ARMSX2/ARMSX2) libretro core (`armsx2_libretro`, a fork of
PCSX2 made for ARM, with native arm64 recompilers and fixes for phone
GPUs) through [`libretro-host`](../../libretro-host).

- Vulkan only: the core uses the adapter's Vulkan (`runtime/retro/src/hwvk.rs`)
  through the libretro negotiation interface.
- Needs the user's PS2 BIOS in `pcsx2/bios` in the system folder.
- ARMSX2's `resources` folder (shaders, `GameIndex.yaml`, fonts) comes in the APK
  and is copied to `pcsx2/resources` before the first game.

**Not yet run on a device.** ARMSX2 itself marks the libretro core as experimental.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- ARMSX2 belongs to its authors (the PCSX2 and ARMSX2 teams), under the **GNU General Public License 3.0**
  (GPL-3.0). The APK ships `libarmsx2_libretro.so` and the `resources` folder, built without
  modifications from <https://github.com/ARMSX2/ARMSX2> at commit `7bca8f4e6487115fb4305c0cb93794537a909382`
  (pinned in `build-core.ps1`, with the Android recipe from ARMSX2's own `.gitlab-ci.yml`).
  Anyone distributing the APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of ARMSX2.

## Building

Large build (dependencies from scratch, then PCSX2): runs on GitHub CI, on
Linux, and the `.so` comes out in the `core-armsx2` artifact of the Android workflow. Outside
CI: Linux, git, CMake, Ninja, Android NDK 29.0 and PowerShell 7.

```powershell
pwsh -File cores/armsx2/build-core.ps1 -Jobs 4
```
