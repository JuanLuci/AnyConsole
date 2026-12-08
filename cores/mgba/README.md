# mGBA (libretro plugin)

AnyConsole plugin for Game Boy Advance, Game Boy and Game Boy Color, using
the [mGBA](https://mgba.io) libretro core through
[`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, script) is MIT, see [LICENSE](LICENSE).
- mGBA is by Jeffrey Pfau and contributors, under the **Mozilla Public License 2.0**.
  The APK ships `libmgba_libretro.so` unmodified, built from
  <https://github.com/libretro/mgba> at commit
  `1cf9aba08f86ce07e855cb255bfc254c56e24cd8` (pinned in `build-core.ps1`).
  The corresponding source code is at that address; anyone distributing the APK
  must keep this notice and the link.

## Building

Downloads and builds mGBA (about 2 minutes):

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\build-core.ps1
```

```powershell
.\gradlew.bat :cores:mgba:installDebug
```

Test ROM (our own homebrew, MIT, in [`testrom`](testrom)): animated background,
a square that moves with the D-pad, A lights up red and plays 440 Hz, B
lights up green, L/R change the size and Start centers it.

```powershell
powershell -ExecutionPolicy Bypass -File cores\mgba\testrom\build.ps1
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

Without `gba_bios.bin` mGBA uses the built-in high-level BIOS, which runs the vast
majority of games. AnyConsole never ships BIOS files: if you want the original,
put the file dumped from your own console in the plugin's `system` folder.
