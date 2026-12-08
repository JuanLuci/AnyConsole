# Gearsystem (libretro plugin)

AnyConsole plugin for Master System, Game Gear and SG-1000, using the
[Gearsystem](https://github.com/drhelius/Gearsystem) libretro core through [`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, scripts, test ROM) is MIT, see [LICENSE](LICENSE).
- Gearsystem belongs to its authors, under the **GNU General Public License 3.0**. The APK ships
  `libgearsystem_libretro.so` unmodified, built from <https://github.com/drhelius/Gearsystem> at
  commit `7babc530c30b5bfd06f300a899e44074f8cadcbc` (version 3.9.27) (pinned in `build-core.ps1`). Anyone distributing the
  APK must offer the corresponding source code (that address and
  commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of Gearsystem.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\gearsystem\build-core.ps1
```

```powershell
.\gradlew.bat :cores:gearsystem:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## Tested

[`testrom/build.ps1`](testrom/build.ps1) assembles a ROM of our own, written by hand
without an assembler, that paints the screen with a color encoding the buttons (the
table is in the script). [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1)
checks the color of the saved frames. Checked on Windows with the libretro
buildbot core (positional: ICore A becomes button 1, B button 2); on Android it is the `sms-input` case of the suite
(`tools/headless/suite-android.ps1`), which runs when the plugin is
installed.
