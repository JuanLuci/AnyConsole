# Xenia Edge (Xbox 360 libretro plugin)

AnyConsole plugin for Xbox 360, using the libretro port of [Xenia Edge](https://github.com/has207/xenia-edge)
through [`libretro-host`](../../libretro-host). The port is
<https://github.com/WizzardSK/xenia-libretro> (branch `libretro`), the one the libretro buildbot ships for
Android arm64.

- Needs Vulkan 1.1; no BIOS or firmware.
- Everything the core keeps (saves, title updates, DLC, caches) is in `system/Xenia-Edge/`.
- No save states (Xenia has no state serialization).
- Experimental: expect many games not to boot or to run slowly on a phone.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- The emulator belongs to its authors, under the **BSD 3-Clause License**. The APK ships
  `libxenia_edge_libretro.so`, built without modifications from <https://github.com/WizzardSK/xenia-libretro> at commit
  `49a4d6bc31df7952ff6c0a149b32bc465679c005` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the
  AIDL contract; the shell is not a derivative work of it.

## Building

Linux only, and long: it runs on GitHub CI and the `.so` comes out in the
`core-xenia` artifact of the Android workflow. Outside CI: Linux, git,
Android NDK 29.0.14206865, CMake, Ninja and PowerShell 7.

```powershell
pwsh -File cores/xenia/build-core.ps1 -Jobs 4
```