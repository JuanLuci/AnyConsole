# BlastEm (libretro plugin)

AnyConsole plugin for Mega Drive / Genesis, using the
[BlastEm](https://www.retrodev.com/blastem/) libretro core through [`libretro-host`](../../libretro-host).

## Licenses

- The code in this module (Kotlin, manifest, scripts, test ROM) is MIT, see [LICENSE](LICENSE).
- BlastEm is by Michael Pavone and contributors, under the **GNU General Public License 3.0**. The APK
  ships `libblastem_libretro.so` unmodified, built from
  <https://github.com/libretro/blastem> at commit `1935a96634f89ff43ee43bcdbeb1d7257c70afdb`
  (pinned in `build-core.ps1`). Anyone distributing the APK must offer the corresponding
  source code (that address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of BlastEm.

Chosen over Genesis Plus GX and PicoDrive, which have non-commercial licenses.

## Building

Needs Python 3 (it generates the 68000 and Z80 cores in C; BlastEm's JIT is x86 only).

```powershell
powershell -ExecutionPolicy Bypass -File cores\blastem\build-core.ps1
```

```powershell
.\gradlew.bat :cores:blastem:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## Controller

BlastEm maps the Mega Drive's A, B and C to the RetroPad's B, A and R. In ICore (Android
layout): **A → A, B → B, R1 → C**, X and Y become the 6-button controller's Y and X,
L1 is Z and SELECT is Mode.

## Tested

[`testrom/build.ps1`](testrom/build.ps1) assembles a ROM of our own (68000, written by
hand without an assembler) that paints the background with a color encoding the 3-button
controller (the table is in the script). Checked on Windows with the libretro buildbot
core and [`tools/headless/pixel-check.ps1`](../../tools/headless/pixel-check.ps1);
on Android it is the `md-input` case of the suite (`tools/headless/suite-android.ps1`),
which runs when the plugin is installed.
