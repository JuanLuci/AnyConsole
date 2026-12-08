# SwanStation (libretro plugin)

AnyConsole plugin for PlayStation, using the
[SwanStation](https://github.com/libretro/swanstation) libretro core through [`libretro-host`](../../libretro-host).
PCSX ReARMed also opens PS1 games and has its own BIOS (HLE);
SwanStation is more accurate, but needs the console BIOS (`scph5501.bin` and
the like, which the user provides in the system folder) for disc games.
Executables (`.exe` from PSn00bSDK and the like) open without a BIOS.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- SwanStation (a fork of DuckStation from when it was GPL) belongs to its authors,
  under the **GNU General Public License 3.0**. The APK ships
  `libswanstation_libretro.so` unmodified, built from
  <https://github.com/libretro/swanstation> at commit
  `631f0fb31b809e0f889d7c551fe695788e39c1d3` (pinned in `build-core.ps1`). Anyone
  distributing the APK must offer the corresponding source code (that address
  and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of SwanStation.

## Options

On Android the plugin starts the core with `swanstation_GPU_Renderer=Software`
(`defaultOptions`): the adapter's GLES path has not run on a device yet.
On Windows it uses OpenGL (the first real core to run through our
hardware rendering path).

## Building

Requirements: git, the Android NDK, CMake (the script uses the one in
`AnyConsole-deps\downloads\cmake` if there is none on the PATH) and Ninja (it finds the
one from Visual Studio Build Tools).

```powershell
powershell -ExecutionPolicy Bypass -File cores\swanstation\build-core.ps1
```

```powershell
.\gradlew.bat :cores:swanstation:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in. It is built without LTO
(the link with LTO does not fit in the development machine's memory).

## Tested

On Windows, with the libretro buildbot DLL (same commit), without a BIOS: the
PSn00bSDK `hello`, `balls` and `n00bdemo` examples run with OpenGL and with the
software renderer. Closing the session with OpenGL used to crash the core
process until the adapter started calling `context_destroy` before
`retro_unload_game`, like RetroArch does.
