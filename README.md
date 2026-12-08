# AnyConsole

**One app for all your emulators, on Android and Windows.**

AnyConsole is a frontend that brings open-source emulators together under one
library, one set of controls and one look. Every emulator ("core") runs in its
own process (its own APK on Android, its own `.exe` host on Windows) and talks
to the app through a small, stable contract. A core that crashes never takes
the app down, and cores can be added, swapped or written by anyone without
touching the app.

> AnyConsole ships no BIOS, firmware, keys or games. Bring dumps of what you own.

## Features

**Library**
- Every game in one place, grouped by console, with recently played,
  favorites, search and renaming.
- Automatic covers from [libretro-thumbnails](https://github.com/libretro-thumbnails/libretro-thumbnails),
  or pick your own image.
- Add files, whole folders, `.zip` and `.7z`. Discs are told apart by their
  content (`.cue`, `.iso`, `.bin`...), not just by the extension.
- Home screen shortcuts for single games.
- A BIOS vault: drop a BIOS once and every core that needs it gets a copy.

**In game**
- Four save-state slots with thumbnails, plus undo for the last save and the
  last load. Resume where you left off.
- Rewind, fast-forward, slow motion and run-ahead (input lag reduction).
- Cheats.
- [RetroAchievements](https://retroachievements.org), including hardcore mode.
- Per-game video settings: scaling, smooth or sharp pixels, aspect ratio, zoom,
  position, and CRT/LCD effects.
- FPS counter with frame time, battery temperature and charge.
- Screenshots and rumble.

**Controls**
- Touch controls laid out per console, with a layout editor. Layouts can be
  saved per game, with turbo, toggle and aim modes per button, combo buttons
  and auto-hide.
- Physical controllers, with remapping and hotkeys.

**Everything else**
- Save backup: one tap to a `.zip`, or automatic to a folder (for example a
  cloud-synced one).
- Themes: built-in palettes or your own, checked for contrast.
- Remote play over the internet *(planned)*.

## Supported systems

| Family | Systems (core) |
|---|---|
| Nintendo | NES (FCEUmm, Nestopia), SNES (bsnes), Game Boy / Color (SameBoy, mGBA), GBA (mGBA), DS (melonDS), N64 (Mupen64Plus-Next), GameCube / Wii (Dolphin), Virtual Boy (Beetle VB), Pokémon mini (PokeMini) |
| Sega | Master System / Game Gear (Gearsystem), Mega Drive (BlastEm, clownmdemu), Mega CD (clownmdemu), Saturn (Beetle Saturn, Yaba Sanshiro), Dreamcast (Flycast) |
| Sony | PlayStation (PCSX-ReARMed, SwanStation), PlayStation 2 (LRPS2, Play!, ARMSX2), PSP (PPSSPP) |
| NEC / SNK / Bandai | PC Engine (Beetle PCE Fast), PC-FX (Beetle PC-FX), Neo Geo CD (NeoCD), Neo Geo Pocket (Beetle NGP), WonderSwan (Beetle Cygne) |
| Atari & others | Atari 2600 (Stella), 7800 (ProSystem), Lynx (Handy), Jaguar (Virtual Jaguar), ColecoVision (Gearcoleco), Arcade (MAME), DOS (DOSBox Pure) |

On Windows, Wii U, PS3, PS4, PS Vita, Xbox and Xbox 360 games open in the
project's own emulator (Cemu, RPCS3, shadPS4, Vita3K, xemu, Xenia), which you
place in an `emulators` folder. What is still missing, and the plan for it, is
in [docs/cores-plano.md](docs/cores-plano.md).

## How it works

```
┌──────────── AnyConsole (shell) ────────────┐        ┌──── core plugin (own process) ────┐
│ library · menus · touch controls · themes  │ Binder │ ICore service                     │
│                                            │◄──────►│  libretro core or standalone port │
│ Surface ───────────────────────────────────┼───────►│  draws straight into the Surface  │
│ controller state ── shared memory ─────────┼───────►│  reads input every frame          │
└────────────────────────────────────────────┘        └───────────────────────────────────┘
```

- **[`core-api`](core-api)**: the contract. An AIDL interface (`ICore`), the
  shared-memory input channel, and a C header for native cores.
- **[`runtime/retro`](runtime/retro)**: a Rust adapter that turns any libretro
  core into an AnyConsole core. It handles video (software, GLES and Vulkan),
  audio, save states, rewind, run-ahead and RetroAchievements.
- **[`libretro-host`](libretro-host)**: the Android library that wraps that
  adapter in a plugin service. Most cores are a few lines of Kotlin on top of it.
- On Windows the same adapter runs in `anyconsole-corehost.exe`, and frames come
  back to the shell through shared memory.

Emulator source code is not kept in this repository. Cores are built from their
upstream repositories by scripts (`cores/*/build-core.ps1`). The large ones are
built on GitHub Actions.

Want to write a core? See [docs/cores.md](docs/cores.md).

## Getting AnyConsole

There are no public releases yet. Builds come out of the
[Android workflow](.github/workflows/android.yml) as the `apks` artifact.

There are two Android builds:

| Build | Package | Cores |
|---|---|---|
| `play` | `com.anyconsole` | Plugin APKs only (Google Play rules) |
| `github` | `com.anyconsole.github` | Plugin APKs, plus core packages downloaded from inside the app |

## Building

Short version (Android): JDK 17+, Android SDK 36 with NDK 28.2, Rust with
`aarch64-linux-android` and `cargo-ndk`, then:

```powershell
.\gradlew.bat :shell:assemblePlayDebug :cores:testpattern:assembleDebug
```

Everything else is in [docs/development.md](docs/development.md):
- building single cores;
- the Windows shell and core host;
- the headless test harness;
- test ROMs.

## Repository layout

| Path | What it is | License |
|---|---|---|
| `shell` | The Android app | PolyForm Shield |
| `windows/shell` | The Windows app (Rust + [iced](https://github.com/iced-rs/iced)) | PolyForm Shield |
| `core-api` | Shell ⇄ core contract (AIDL, input channel, C header) | MIT |
| `runtime/ipc` | Shared-memory input and frame channels (Rust) | MIT |
| `runtime/retro` | libretro adapter (Rust) | MIT |
| `runtime/winhost` | Windows core host and headless test harness | MIT |
| `runtime/testgl` | Our own OpenGL test core | MIT |
| `libretro-host` | Android plugin wrapper for libretro cores | MIT |
| `cores/*` | One plugin per core, with its build script and license notes | MIT (each emulator keeps its own license) |
| `docs` | Design notes, decisions and plans | |

## License

- The app (`shell`, `windows/shell`): [PolyForm Shield 1.0.0](https://polyformproject.org/licenses/shield/1.0.0/).
- The contract, runtime, plugin wrappers and core modules: MIT, so anyone can
  build cores for AnyConsole.
- Each emulator keeps its own license, listed in its `cores/<name>/README.md`.

AnyConsole is not affiliated with any console maker. All trademarks belong to
their owners.
