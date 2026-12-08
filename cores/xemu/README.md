# xemu (original Xbox libretro plugin)

AnyConsole plugin for Xbox, using the libretro port of [xemu](https://github.com/xemu-project/xemu)
through [`libretro-host`](../../libretro-host). The port is
<https://github.com/WizzardSK/xemu-libretro> (branch `libretro`), which lists Android arm64 among its targets (the
libretro buildbot does not ship it for Android yet).

- Needs `mcpx_1.0.bin` (MCPX boot ROM) and `Complex_4627v1.03.bin` (flash BIOS) from the user's own Xbox, in `system/xemu/`; AnyConsole's Add puts them there by name. The hard disk image is created when missing.
- Games: XISO (`.iso`/`.xiso`). Game saves live inside the hard disk image.
- Vulkan on Android. No save states.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- The emulator belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0, as QEMU). The APK ships
  `libxemu_libretro.so`, built without modifications from <https://github.com/WizzardSK/xemu-libretro> at commit
  `755f4165ec6ac214301d7470438771be6b7dd5b3` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the
  AIDL contract; the shell is not a derivative work of it.

## Building

Linux only, and long: it runs on GitHub CI and the `.so` comes out in the
`core-xemu` artifact of the Android workflow. Outside CI: Linux, git,
Android NDK 29.0.14206865, CMake, Ninja and PowerShell 7.

```powershell
pwsh -File cores/xemu/build-core.ps1 -Jobs 4
```