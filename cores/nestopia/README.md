# Nestopia UE (libretro plugin)

AnyConsole plugin for NES and Famicom Disk System, using the
[Nestopia UE](https://github.com/libretro/nestopia) libretro core through [`libretro-host`](../../libretro-host).
FCEUmm also opens `.nes`; the user picks which one to use in the game details.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- Nestopia UE belongs to its authors, under the **GNU General Public License 2.0 or later**.
  The APK ships `libnestopia_libretro.so` unmodified, built from
  <https://github.com/libretro/nestopia> at commit `d613c2c38f6d30aea69394f62d26a45a8a0932dc`
  (pinned in `build-core.ps1`). Anyone distributing the APK must offer the
  corresponding source code (that address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Nestopia.

## Options

The plugin starts the core with `nestopia_blargg_ntsc_filter=disabled`
(`defaultOptions`): the core's default is the "composite" NTSC filter, which comes out
602 pixels wide, blurs the pixels and is heavy on a phone. The shell can send another
value with `setOption`.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\nestopia\build-core.ps1
```

```powershell
.\gradlew.bat :cores:nestopia:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## Tested

On Windows, with the libretro buildbot DLL (same commit): the 240p Test
Suite opens, and with the option above the frame comes out at 256x224
(`cargo test -- --ignored catalog_options` in `windows/shell`).
