# Headless tests

They run real games on the cores, without opening anything on screen and with
no sound, and save frames as PNG. They're for automated testing (and for
testing without borrowing anyone's phone).

## Android

The shell's **debug** build ships an instrumentation, `HeadlessRunner`
(`shell/src/debug/.../HeadlessRunner.kt`). It plays the shell's role:
- finds the core by extension, like the library does;
- connects to the core, sets `anyconsole.audio=off` and `anyconsole.capture=on`;
- puts an `ImageReader` in place of the screen;
- applies a button script and saves the requested frames.

It works with the phone locked, and by default runs as fast as possible
(500 to 2000 fps with mGBA on a Snapdragon 8 Gen 2).

From the PC:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom C:\roms\game.gba -Frames 600 -Buttons "60:+A,120:-A" -Dump "59,119" -Out game
```

The PNGs go to `tools/headless/out/<Out>/`.

- `-Buttons`: button script using the `ICore` names (A, B, X, Y, UP, DOWN,
  LEFT, RIGHT, L1, R1, L2, R2, L3, R3, START, SELECT; Android layout, A at
  the bottom). On a libretro core, ICore's A becomes RetroPad's B.
- `-Ref`: compares the last frame with a PNG (tolerance of 8 per channel).
- `-Options "key=value|..."`: core options.
- `-Throttle`: runs at real speed.
- `-Files "a.bin,b.bin"`: other game files (the tracks of a `.cue`, the discs
  of a `.m3u`), from the ROM's folder, delivered through `ICore.addFile` (API 3).

Regression batch:

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\suite-android.ps1
```

Cases for cores that aren't installed on the device are skipped.

`contact-sheet.ps1` combines the last frame of several outputs into a single image.

Our input ROMs (`cores/*/testrom/build.ps1`, written by hand without an
assembler) paint the screen according to the buttons, to check each core's
mapping without looking: `snes-input.ps1` reads the bands of the SNES ROM and
`pixel-check.ps1 -Dir <output> -Expect "100=00AA55,..."` checks the color of
the center pixel of the frames of the others (PC Engine, Master System, Atari 2600,
Mega Drive).
Both accept either the Android output (`f00100.png`) or the Windows one
(`frame-000100.png`).

### Testing a core without installing the plugin

Installing a new package asks for confirmation on the device's screen. To test a
new core before that, you can load it inside a libretro plugin already
installed as a debug build (mGBA's, for example):

```powershell
adb push libretro.so /data/local/tmp/libnew.so
adb shell "run-as com.anyconsole.core.mgba mkdir -p files/cores && run-as com.anyconsole.core.mgba cp /data/local/tmp/libnew.so files/cores/"
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom game.nes -Core com.anyconsole.core.mgba -Options "anyconsole.debug.core=/data/user/0/com.anyconsole.core.mgba/files/cores/libnew.so"
```

The plugin only accepts `anyconsole.debug.core` if it's debuggable and the file
is inside its own files.

### GLES test core

`runtime/testgl` (our own core, asks for GLES 3 on Android) goes in the same way.
Frame 100 (the 101st) shows the triangle back at its starting position and no
button pressed, same as `runtime/testgl/teste/ref-001.png`:

```powershell
cargo ndk --target arm64-v8a --platform 29 build --release -p anyconsole-testgl --manifest-path runtime\Cargo.toml
adb push runtime\target\aarch64-linux-android\release\libanyconsole_testgl.so /data/local/tmp/libtestgl.so
adb shell "run-as com.anyconsole.core.mgba mkdir -p files/cores && run-as com.anyconsole.core.mgba cp /data/local/tmp/libtestgl.so files/cores/"
powershell -ExecutionPolicy Bypass -File tools\headless\run-android.ps1 -Rom runtime\testgl\teste\jogo.testgl -Core com.anyconsole.core.mgba -Frames 101 -Ref runtime\testgl\teste\ref-001.png -Options "anyconsole.debug.core=/data/user/0/com.anyconsole.core.mgba/files/cores/libtestgl.so" -Out testgl
```

## Windows

`anyconsole-headless.exe` (in `runtime/winhost`) does the same on the PC, with no
window and no sound. See the Windows section of the root README, which also has
the script for the OpenGL test core (`runtime/testgl/teste`).

## Test ROMs

No third-party ROM goes into the repository. The suite looks in
`..\AnyConsole-deps\roms`:

| Folder | Source | License |
|---|---|---|
| `gba-tests` | <https://github.com/jsmolka/gba-tests> (the `.gba` files at the root of each folder) | MIT |
| `acid2` | `dmg-acid2.gb` and `cgb-acid2.gbc` from the releases of <https://github.com/mattcurrie/dmg-acid2> and <https://github.com/mattcurrie/cgb-acid2>, plus `img/reference-dmg.png` / `img/reference.png` (renamed `reference-cgb.png`) | MIT |
| `ucity` | `ucity.gbc` from release v1.3 of <https://github.com/AntonioND/ucity> | GPL-3.0 |
| `nes` | `AccuracyCoin.nes` from <https://github.com/100thCoin/AccuracyCoin>; `nova.nes` (Nova the Squirrel) from <https://github.com/NovaSquirrel/NovaTheSquirrel>; `240pee.nes` from the release of <https://github.com/pinobatch/240p-test-mini> | MIT / GPL-3.0 / GPL-2.0 |
| `psx` | [PSn00bSDK](https://github.com/Lameguy64/PSn00bSDK) v0.24 examples built by us (`balls`, `billboard`, `gte`, `n00bdemo`, `pads`, `hello`): download the win32 release, run CMake (3.21+) in `share/psn00bsdk/examples` with the toolchain `lib/libpsn00b/cmake/sdk.cmake` | MPL-2.0 |
| `snes` | release 20210217 of <https://github.com/undisbeliever/snes-test-roms> | MIT |
| `nds` | `hbmenu/nds/argvTest.nds` from the zip of release v0.11.0 of <https://github.com/devkitPro/nds-hb-menu> (writes "No arguments!" on the bottom screen) | GPL-2.0 |
| `dos` | `fill.com`, ours: 21 bytes that put the VGA in mode 13h, fill the screen with color 0x28 (red in the default palette) and loop. Hex: `b8 13 00 cd 10 b8 00 a0 8e c0 31 ff b0 28 b9 00 fa f3 aa eb fe` | MIT |

`refs/gba-tests-passed.png` is the "All tests passed" screen captured by us.

Known results with mGBA (commit `1cf9aba`):
- `arm.gba` and `thumb.gba` fail tests 522 and 230 (STM with the base register in the list);
- `flash64.gba` fails test 001;
- `unsafe.gba` tests undefined behavior and fails 002.

Those are the core's, not the adapter's.
