# Stella (libretro plugin)

AnyConsole plugin for Atari 2600, using the
[Stella](https://github.com/stella-emu/stella) libretro core through [`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, scripts, test ROM) is MIT, see [LICENSE](LICENSE).
- Stella belongs to its authors, under the **GNU General Public License 2.0**. The APK ships
  `libstella_libretro.so` unmodified, built from <https://github.com/stella-emu/stella> at
  commit `d55b1aec0d067a4c901a6dcdf81cb8f579685659` (version 7.0) (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and
  commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Stella.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\stella\build-core.ps1
```

```powershell
.\gradlew.bat :cores:stella:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

Builds with a single job by default (the code is large and the development
machine has little memory); pass `-Jobs 2` if you have memory to spare.

## Tested

[`testrom/build.ps1`](testrom/build.ps1) assembles a ROM of our own, written by hand
without an assembler, that paints the screen with a color encoding the buttons (the
table is in the script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
checks the color of the saved frames. Checked on Windows with the libretro
buildbot core (ICore A becomes the joystick button); on Android it is the `a26-input` case of the suite
(`tools/headless/suite-android.ps1`), which runs when the plugin is
installed.
