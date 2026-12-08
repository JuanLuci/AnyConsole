# Beetle Saturn (libretro plugin)

AnyConsole plugin for saturn, using the
[Beetle Saturn](https://github.com/libretro/beetle-saturn-libretro) libretro core through [`libretro-host`](../../libretro-host).

Needs the user's Saturn BIOS (`sega_101.bin` or `mpr-17933.bin`) in the system folder. Renders in software: heavy, it needs a fast device.

**Not yet run on a device.** It renders in software, through the same path as the other cores.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Beetle Saturn belongs to its authors, under the **GNU General Public License 2.0 or later** (GPL-2.0-or-later). The APK ships
  `libmednafen_saturn_libretro.so`, built without modifications from <https://github.com/libretro/beetle-saturn-libretro> at commit `7126d65b83b65b4316736434ecca2f5ff4f1a3dd`
  (pinned in `build-core.ps1`, with the same libretro buildbot recipe). Anyone distributing the APK
  must offer the corresponding source code (that address and commit) and
  keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle Saturn.

## Building

It is a large build (submodules, heavy C++): it runs on GitHub CI, one job
per core, and the `.so` comes out in the `core-saturn` artifact of the Android workflow. To run it
outside CI: git, Android NDK 28.2, CMake and Ninja (or just the NDK, for the
ndk-build cores), and PowerShell 7.

```powershell
pwsh -File cores\saturn\build-core.ps1 -Jobs 4
```

```powershell
.\gradlew.bat :cores:saturn:installDebug
```
