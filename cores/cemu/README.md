# Cemu (Wii U libretro plugin)

AnyConsole plugin for Wii U, using the libretro port of [Cemu](https://github.com/cemu-project/Cemu)
through [`libretro-host`](../../libretro-host). The port is
<https://github.com/WizzardSK/cemu-libretro> (branch `libretro`), the one the libretro buildbot ships for
Android arm64.

- Vulkan only on Android (Cemu has no GLES renderer).
- Encrypted titles need `keys.txt` in `system/Cemu/`; `.wua` and decrypted `.rpx` titles do not.
- No save states (Cemu has no state serialization).
- Experimental on Android.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- The emulator belongs to its authors, under the **Mozilla Public License 2.0** (MPL-2.0). The APK ships
  `libcemu_libretro.so`, built without modifications from <https://github.com/WizzardSK/cemu-libretro> at commit
  `290dd22993e5c0fac82346c05b8a8392aacac960` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the
  AIDL contract; the shell is not a derivative work of it.

## Building

Linux only, and long: it runs on GitHub CI and the `.so` comes out in the
`core-cemu` artifact of the Android workflow. Outside CI: Linux, git,
Android NDK 29.0.14206865, CMake, Ninja and PowerShell 7.

```powershell
pwsh -File cores/cemu/build-core.ps1 -Jobs 4
```