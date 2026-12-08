# RPCS3 (PS3 libretro plugin)

AnyConsole plugin for PS3, using the libretro port of [RPCS3](https://github.com/RPCS3/rpcs3)
through [`libretro-host`](../../libretro-host). The port is
<https://github.com/WizzardSK/rpcs3-libretro> (branch `libretro`), the one the libretro buildbot ships for
Android arm64.

- Needs `PS3UPDAT.PUP` (the PS3 system software) in the system folder; AnyConsole's Add puts it there. It is installed on the first game.
- Games: `.iso` (encrypted redump ISOs need a `.dkey`), a disc folder's `PS3_DISC.SFB`, an installed game's `PARAM.SFO`, or a `.pkg`.
- No save states. The fork's own notes say not to expect playable speeds on a phone: this is a test of how far it gets.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- The emulator belongs to its authors, under the **GNU General Public License 2.0** (GPL-2.0). The APK ships
  `librpcs3_libretro.so`, built without modifications from <https://github.com/WizzardSK/rpcs3-libretro> at commit
  `83d21847c63a14edabae0258ae0549b53be694a0` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the
  AIDL contract; the shell is not a derivative work of it.

## Building

Linux only, and long: it runs on GitHub CI and the `.so` comes out in the
`core-rpcs3` artifact of the Android workflow. Outside CI: Linux, git,
Android NDK 29.0.14206865, CMake, Ninja and PowerShell 7.

```powershell
pwsh -File cores/rpcs3/build-core.ps1 -Jobs 4
```