# Beetle PCE Fast (libretro plugin)

AnyConsole plugin for PC Engine and TurboGrafx-16, using the
[Beetle PCE Fast](https://github.com/libretro/beetle-pce-fast-libretro) libretro core through [`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, scripts, test ROM) is MIT, see [LICENSE](LICENSE).
- Beetle PCE Fast belongs to its authors, under the **GNU General Public License 2.0**. The APK ships
  `libmednafen_pce_fast_libretro.so` unmodified, built from <https://github.com/libretro/beetle-pce-fast-libretro> at
  commit `2e08e70fdb558ad865b738d48ffab5b03c4716e7` (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and
  commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Beetle PCE Fast.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\pcefast\build-core.ps1
```

```powershell
.\gradlew.bat :cores:pcefast:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## BIOS

HuCards run without a BIOS. PC Engine CD needs the System Card (`syscard3.pce`)
dumped from your own hardware, in the plugin's `system` folder; AnyConsole never
ships BIOS files. CD games come in as `.cue` + tracks (API 3 contract).

## Tested

[`testrom/build.ps1`](testrom/build.ps1) assembles a ROM of our own, written by hand
without an assembler, that paints the screen with a color encoding the buttons (the
table is in the script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
checks the color of the saved frames. Checked on Windows with the libretro
buildbot core (positional: ICore A becomes II, B becomes I, START becomes Run, SELECT becomes Select); on Android it is the `pce-input` case of the suite
(`tools/headless/suite-android.ps1`), which runs when the plugin is
installed.
