# Yaba Sanshiro (libretro plugin)

AnyConsole plugin for saturn, using the
[Yaba Sanshiro 2](https://github.com/libretro/yabause/tree/yabasanshiro) libretro core through [`libretro-host`](../../libretro-host).

Made with Android in mind: it has an ARM64 SH-2 dynarec (devMiyax's) and
renders in GLES3, through the adapter's hardware path
(`runtime/retro/src/hw.rs`). It is the alternative to Beetle Saturn
([`cores/saturn`](../saturn)), which has no dynarec and is too heavy on a phone.

Needs the user's Saturn BIOS (`sega_101.bin`, `mpr-17933.bin` or
`saturn_bios.bin`) in the system folder: the core refuses to open without it (its
emulated BIOS is for debugging only).

**Not yet run on a device.**

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Yaba Sanshiro (Yabause) belongs to its authors, under the **GNU General Public License 2.0 or later** (GPL-2.0-or-later). The APK ships
  `libyabasanshiro_libretro.so`, built without modifications from <https://github.com/libretro/yabause> (branch `yabasanshiro`) at commit `10f50efbbfed745757ce20d34ced7c80f06c68dd`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The repository also carries an `EULA.txt` from devMiyax, which applies to the binaries
  he distributes (the Yaba Sanshiro app); this plugin is built from the
  source code under the GPL, which allows no extra restrictions.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Yaba Sanshiro.

## Building

Runs on GitHub CI, one job per core, and the `.so` comes out in the
`core-yabasanshiro` artifact of the Android workflow. To run it outside CI: git, Android
NDK 28.2 and PowerShell 7.

```powershell
pwsh -File cores\yabasanshiro\build-core.ps1 -Jobs 4
```
