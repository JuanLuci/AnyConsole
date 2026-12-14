# Development

How to build AnyConsole, its cores and the Windows app, and how to test them
without a phone.

## Android

Requirements:
- JDK 17+;
- Android SDK 36 with NDK 28.2 (`local.properties` points to the SDK);
- Rust with the `aarch64-linux-android` target and `cargo-ndk`.

```powershell
rustup target add aarch64-linux-android
```

```powershell
cargo install cargo-ndk
```

Gradle runs `cargo ndk` by itself before building `core-api`. Tests for the
Rust crates on the PC:

```powershell
cargo test --manifest-path runtime\Cargo.toml
```

Build everything:

```powershell
.\gradlew.bat assembleDebug
```

Install on a device (USB debugging on):

```powershell
.\gradlew.bat :shell:installPlayDebug :cores:testpattern:installDebug
```

Open AnyConsole and add a file whose name ends in `.testpattern` (any content,
even an empty file): the "AnyConsole Test Pattern" core opens it and draws a test
pattern. It opens no other files.

The emulator cores live in their own repository,
[emucore-works/cores](https://github.com/emucore-works/cores), which builds them
from source on GitHub Actions and publishes them as packages for the GitHub
build (see [cores.md](cores.md)). The GitHub build downloads them from the Cores
screen.

### Our test ROMs

Our own homebrew, one per console, in `tools/testroms` (used by the headless
tests below and by `tools/headless/suite-android.ps1`):

```powershell
powershell -ExecutionPolicy Bypass -File tools\testroms\gba\build.ps1
```

Without the file picker (debug builds only), with a ROM in the app's internal
storage:

```powershell
adb push test.rom /data/local/tmp/test.rom; adb shell "run-as com.anyconsole mkdir -p files && run-as com.anyconsole cp /data/local/tmp/test.rom files/"
```

```powershell
adb shell am start -n com.anyconsole/com.anyconsole.shell.GameActivity -d file:///data/user/0/com.anyconsole/files/test.rom -e com.anyconsole.extra.CORE_PACKAGE com.anyconsole.core.testpattern -e com.anyconsole.extra.CORE_SERVICE com.anyconsole.core.testpattern.TestPatternService
```

### Languages

The app follows the phone's language, or the one chosen in Settings, General,
Language. On Android 13+ that choice is the system's own (`LocaleManager`), and
the same list shows in the system's "App languages".

To add a language:
1. Copy `shell/src/main/res/values-pt-rBR` to the new folder (`values-es`,
   `values-fr-rCA`...) and translate every file in it.
2. Add its tag (`es`, `fr-CA`) to `AppLanguage.TAGS` in
   `shell/src/main/java/com/anyconsole/shell/settings/AppLanguage.kt`.

Android 13's list (`android:localeConfig`) is generated from the folders.
`TranslationsTest` fails when a folder is missing a text or a placeholder, or
when the folders and `AppLanguage.TAGS` disagree.

Errors follow the language too. Code says what failed with a type
(`errors/Failure.kt` turns an exception into a `FailureKind`), and the app picks
the sentence. Exception messages written in our code are in English: the app
shows them only as the technical detail under a general sentence.

## Windows

The Windows app (`windows/shell`, `anyconsole.exe`) is Rust +
[iced](https://github.com/iced-rs/iced) and follows the Android design:
- a rail with Games, Cores, Theme and Options;
- the selected game on top, one row per console below.

How it runs games:
- Each game runs in its own `anyconsole-corehost.exe`, inside a Job Object,
  so no core outlives the app.
- Frames arrive through shared memory, with a "new frame" event, and are drawn
  in the app's own window.

Keyboard and XInput controllers:

| Key | Action |
|---|---|
| Arrows | Move; the first direction after using the mouse lands on the main button |
| Enter / Z | Confirm |
| Esc / X / Backspace | Back |
| S | Open game details, or edit a palette |
| Q / W | Switch screens |
| F11 or Alt+Enter | Full screen |
| Space (held, in game) | Fast forward |

In game, Esc or Select + Start opens the menu:
- four save-state slots with thumbnails (`%APPDATA%\AnyConsole\states`);
- switching core, when more than one core opens the game;
- game speed: ×0.5, normal, ×2 or ×4 (back to normal when the game closes).
  Away from normal the sound is muted and a small label in the corner shows
  the speed; online the game always runs at normal speed;
- the core's own options (region, resolution, renderer...): Enter or left and
  right change one, and "Restore defaults" undoes them. The choices are saved
  per core and sent before the next game opens;
- reset and quit.

Other screens:
- **Game details:** file, console, core and date added. You can change the
  core or remove the game.
- **Theme:** build your own palettes, with the same contrast check and the same
  `theme.json` format as on Android.
- **Options:** the language (same as Windows, English or Portuguese) and the
  game keys, which can be changed. Pick a button, then press its new key; a key
  another button already uses swaps with it. Esc cancels, and Esc, F11,
  Alt+Enter and Space stay with the app. "Restore defaults" brings back the keys
  below. The keys only apply in the game: the keys in the table above, which
  move around the app, never change.

Game keys by default (player 1, by the key's physical position):

| Key | Button |
|---|---|
| Arrows | D-pad |
| Z / X / A / S | A / B / X / Y |
| Q / W | L1 / R1 |
| 1 / 3 | L2 / R2 |
| Enter / Backspace | Start / Select |

Adding games:
- the Add button;
- the Folder button, which scans every subfolder;
- dragging a file or folder onto the window.

Files and folders:
- The library lives in `%APPDATA%\AnyConsole\library.json`.
- The core options you picked live in `%APPDATA%\AnyConsole\core_options.json`.
- The language and the game keys live in `%APPDATA%\AnyConsole\settings.json`.
  A missing or broken file means the defaults.
- Core DLLs go in a `cores` folder next to `anyconsole.exe`, or in
  `%APPDATA%\AnyConsole\cores`.

### External emulators

Wii U, PS3, PS4, PS Vita, Xbox and Xbox 360 games run in the project's own
emulator: Cemu, RPCS3, shadPS4, Vita3K, xemu, Xenia Canary.

- **Setup:** put the emulator in an `emulators` folder, next to
  `anyconsole.exe` or in `%APPDATA%\AnyConsole\emulators`, loose or in its own
  subfolder.
- **Launch:** the app finds the `.exe`, opens the game full screen with that
  emulator's command line (`LAUNCH` in `windows/shell/src/catalog.rs`), and
  comes back when it closes.
- **What stays in the emulator:** firmware, BIOS and settings.
- **Shared extensions:** `.iso`, `.bin`, `.cue`, `.exe`, `.zip` and others
  that more than one console uses are told apart by the file's content.

### Building

Requirements:
- Rust (target `x86_64-pc-windows-msvc`, the default);
- for mGBA, Visual Studio 2019+ Build Tools with the C++ workload. The script
  finds MSVC, CMake and Ninja by itself.

Ready-to-run folder: `anyconsole.exe`, `anyconsole-corehost.exe`, `cores\` with
the DLLs found on this machine, and a readme. It also produces a zip in
`windows\shell\target\dist`.

```powershell
powershell -ExecutionPolicy Bypass -File windows\package.ps1
```

Just the app:

```powershell
cargo build --release -j 2 --manifest-path windows\shell\Cargo.toml
```

The app shows English or Portuguese: the one picked in Options, or else the
language Windows shows; `--lang en` or `--lang pt` on the command line overrides
both.

Screens can be checked without opening a window:
- `cargo test --manifest-path windows\shell\Cargo.toml -- --ignored snapshots`
  writes PNGs to `windows\shell\target\snapshots`, each screen in Portuguese and again
  in English (`en-` prefix). CI does it too: the `screens` artifact of the Rust workflow;
- `-- --ignored real_core` runs a real game (Stella and a test ROM) through the
  same path the app uses.

Core host and mGBA:

```powershell
cargo build --release -j 2 --manifest-path runtime\Cargo.toml -p anyconsole-winhost
```

```powershell
powershell -ExecutionPolicy Bypass -File windows\cores\mgba\build-core.ps1
```

```powershell
powershell -ExecutionPolicy Bypass -File tools\testroms\gba\build.ps1
```

The mGBA script builds from a copy of the source in
`AnyConsole-deps\mgba-src-win64`:
- **Why a copy:** MSVC rejects an `#ifdef` inside a macro argument in
  `src/gba/dma.c`. The copy patches that without touching the checkout the
  Android build uses.
- **Output:** the DLL ends up in `windows\cores\mgba\bin\mgba_libretro.dll`
  and is not committed.
- **Dependency:** it needs the Visual C++ runtime (`vcruntime140.dll`), which
  most Windows installs already have.

## Headless testing

Under the hood:
- `anyconsole-corehost.exe` loads a libretro DLL in its own process. It
  receives input through the same shared-memory channel as Android, and sends
  frames back through another shared-memory region (`runtime/ipc/src/frame.rs`).
- `anyconsole-headless.exe` plays the app's part without opening a window or
  playing sound, so cores can be tested without taking over anyone's screen.
- The control protocol is in `runtime/winhost/src/protocol.rs`.

Run the test ROM with the input script in
`tools/testroms/gba/roteiro-headless.txt`. It moves the square, changes the
colors, does a save-state round trip and compares frames:

```powershell
runtime\target\release\anyconsole-headless.exe --core windows\cores\mgba\bin\mgba_libretro.dll --rom tools\testroms\gba\build\anyconsole-test.gba --script tools\testroms\gba\roteiro-headless.txt --out headless-out
```

Or straight from the command line. This presses B (the GBA's A) from frame 120
to 180, saves frames 1, 60 and 150 as PNG, and compares frame 150 with a
reference:

```powershell
runtime\target\release\anyconsole-headless.exe --core windows\cores\mgba\bin\mgba_libretro.dll --rom test.gba --frames 200 --press 120:B,180:-B --dump 1,60,150 --expect 150:reference.png --out headless-out
```

Exit codes:
- **0:** everything matched;
- **1:** a comparison failed, and the mismatching frame is written as
  `mismatch-<frame>.png`;
- **2:** an error.

Buttons use AnyConsole's names, in the Android layout: on a GBA, the console's
A is `B` in the script and B is `A`. The full script format is at the top of
`runtime/winhost/src/bin/headless.rs`.

Core options (libretro variables, `ICore.setOption` on Android) go as
`--option key=value` (repeatable, before the load) or as `option key=value` in
the script, e.g. `--option mgba_color_correction=GBA`. The core's log shows up
on stderr as `[corehost] [core] ...`.

Other cores can be tested with the libretro buildbot DLL
(`https://buildbot.libretro.com/nightly/windows/x86_64/latest/<core>_libretro.dll.zip`,
kept out of the repository) and our input ROMs. For example, Atari 2600 with
Stella, checking the center pixel's color:

```powershell
runtime\target\release\anyconsole-headless.exe --core stella_libretro.dll --rom tools\testroms\a26\build\anyconsole-input.a26 --press 60:A+RIGHT,120:-* --dump 100 --frames 130 --out headless-out
```

```powershell
powershell -ExecutionPolicy Bypass -File tools\headless\pixel-check.ps1 -Dir headless-out -Expect 100=7986FB -Tolerance 24
```

A core that writes to stdout (Stella uses `printf`) does no harm: the core host
keeps the original stdout for the protocol and sends everything else to stderr.

### Cores with OpenGL

A core that asks for hardware rendering (`SET_HW_RENDER` with OpenGL or
OpenGL core profile) draws into a WGL context of a hidden window that never
shows up. The core host reads the frame back into the same frame region, so to
the app it looks like a software core. `load` answers `render=opengl`. Details
in `runtime/winhost/src/hw.rs`.

A core that asks for Vulkan (Vita3K, Xenia, paraLLEl-RDP in Mupen64Plus-Next)
needs no window: the device comes from the core's negotiation and each frame's
image is copied into memory (`runtime/retro/src/vkread.rs`). `load` answers
`render=vulkan`. To try it without a commercial game, Mupen64Plus-Next with
`--option mupen64plus-rdp-plugin=parallel` and a PeterLemon/N64 test ROM.

The test uses our own test core (`runtime/testgl`). It draws a stripe per
button, an orientation square and a moving triangle, and compares against the
references in `runtime/testgl/teste`. Any file works as the game; the core
ignores its content.

```powershell
cargo build --release -j 2 --manifest-path runtime\Cargo.toml -p anyconsole-winhost -p anyconsole-testgl
```

```powershell
runtime\target\release\anyconsole-headless.exe --core runtime\target\release\anyconsole_testgl.dll --rom runtime\testgl\teste\jogo.testgl --script runtime\testgl\teste\roteiro-headless.txt --out headless-out\testgl
```

The triangle's vertices sit on whole pixels and no edge crosses a pixel
center, so the references should not depend on the GPU. They have only been
checked on an integrated AMD Radeon.

The core host also runs on its own, speaking the line protocol on
stdin/stdout:
- commands: `option`, `load`, `resume`, `pause`, `step`, `save-state`,
  `load-state`, `save-sram`, `reset`, `status`, `quit`;
- with audio, it plays through WASAPI and the audio sets the pace;
- with `--no-audio`, a timer at the core's frame rate sets the pace;
- `anyconsole-corehost.exe --audio-probe` checks that WASAPI starts, without
  playing anything.
