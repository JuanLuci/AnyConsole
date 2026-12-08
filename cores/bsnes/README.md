# bsnes (libretro plugin)

AnyConsole plugin for Super Nintendo, using the
[bsnes](https://github.com/libretro/bsnes) libretro core through
[`libretro-host`](../../libretro-host). bsnes prioritizes accuracy; Snes9x,
lighter, has a non-commercial license and is left out.

## Licenses

- The code in this module (Kotlin, manifest, script) is MIT, see [LICENSE](LICENSE).
- bsnes is by byuu and contributors, under the **GNU General Public License 3.0**
  (version 3 only). It includes SameBoy (MIT) for the Super Game Boy. The APK
  ships `libbsnes_libretro.so` unmodified, built from
  <https://github.com/libretro/bsnes> at commit
  `63ee22f7af8f5d1ada295c2c98fd7bf261fa62a7` (pinned in `build-core.ps1`).
  Anyone distributing the APK must offer the corresponding source code (that
  address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of bsnes.

## Building

About 10 minutes with a single job (`-Jobs 2` if you have memory to spare):

```powershell
powershell -ExecutionPolicy Bypass -File cores\bsnes\build-core.ps1
```

```powershell
.\gradlew.bat :cores:bsnes:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

Games with DSP/Cx4/ST010 chips run through high-level emulation; the firmware
files for those chips never come with AnyConsole.

## Tested

Headless, through the `HeadlessRunner` (see [tools/headless](../../tools/headless)),
with the ROMs from [undisbeliever/snes-test-roms](https://github.com/undisbeliever/snes-test-roms)
(MIT): correct rendering, 380 to 470 fps unthrottled on a Snapdragon 8
Gen 2.

Input: [`testrom/build.ps1`](testrom/build.ps1) assembles a 32 KB ROM of our own
(65816 written by hand, without an assembler) that paints a white stripe per pressed
button; [`tools/headless/snes-input.ps1`](../../tools/headless/snes-input.ps1)
reads the frames and tells which buttons the game saw. Checked on Windows with the
libretro buildbot bsnes: the mapping is positional (ICore A becomes SNES B,
B becomes A, X becomes Y, Y becomes X; L1/R1 become L/R). It is the `snes-input`
case of the Android suite.
