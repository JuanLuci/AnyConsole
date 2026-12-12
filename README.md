<p align="center"><img src="docs/media/banner.svg" width="100%" alt="AnyConsole: every console, one app. A pixel-art desk with a TV, consoles and a controller"></p>

# AnyConsole

AnyConsole is one app for all your emulators, on Android and Windows: one
library, one set of controls and one look, whatever the console.

Each emulator ("core") runs in its own process (its own APK on Android, its
own host process on Windows) and talks to the app through a small, stable
contract. A core that crashes never takes the app down, and anyone can add,
swap or write a core without touching the app.

AnyConsole is not affiliated with, endorsed by or connected to any console
maker. All trademarks belong to their owners.

## What this repository contains

Only code and documentation written for AnyConsole.

- **No emulators.** The cores live in their own repository,
  [emucore-works/cores](https://github.com/emucore-works/cores), built from
  their upstream repositories by scripts pinned to a commit. Each core keeps
  its own license, listed in its folder there.
- **No BIOS, firmware, keys or games**, here or in builds. Bring dumps of what
  you own. A BIOS added once in the app is shared with every core that needs it.

## What it does

- **Library:** every game in one place, grouped by console, with recently
  played, favorites, search, covers from
  [libretro-thumbnails](https://github.com/libretro-thumbnails/libretro-thumbnails)
  and home screen shortcuts. Files, folders, `.zip`, `.7z` and `.rar`; discs are told
  apart by their content, not only by the extension.
- **In game:** four save-state slots with thumbnails and undo, resume where you
  left off, rewind, fast-forward, slow motion, run-ahead, cheats,
  [RetroAchievements](https://retroachievements.org) (hardcore too), per-game
  video settings with CRT and LCD effects, an FPS counter, screenshots and rumble.
- **Controls:** touch controls laid out per console, with a layout editor
  (per game, turbo, toggle, combos, auto-hide), and physical controllers with
  remapping and hotkeys.
- **Everything else:** save backup to a `.zip` or automatically to a folder,
  and themes with built-in or custom palettes checked for contrast.

## Supported systems

The cores come from the [cores repository](https://github.com/emucore-works/cores).

| Family | Systems (core) |
|---|---|
| Nintendo | NES (FCEUmm, Nestopia), SNES (bsnes), Game Boy / Color (SameBoy, mGBA), GBA (mGBA), DS (melonDS), N64 (Mupen64Plus-Next), GameCube / Wii (Dolphin), Wii U (Cemu), Virtual Boy (Beetle VB), Pokémon mini (PokeMini) |
| Sega | Master System / Game Gear (Gearsystem), Mega Drive (BlastEm, clownmdemu), Mega CD (clownmdemu), Saturn (Beetle Saturn, Yaba Sanshiro), Dreamcast (Flycast) |
| Sony | PlayStation (PCSX-ReARMed, SwanStation), PlayStation 2 (LRPS2, Play!, ARMSX2), PlayStation 3 (RPCS3), PSP (PPSSPP), PS Vita (Vita3K) |
| NEC / SNK / Bandai | PC Engine (Beetle PCE Fast), PC-FX (Beetle PC-FX), Neo Geo CD (NeoCD), Neo Geo Pocket (Beetle NGP), WonderSwan (Beetle Cygne) |
| Microsoft | Xbox (xemu), Xbox 360 (Xenia) |
| Atari & others | Atari 2600 (Stella), 7800 (ProSystem), Lynx (Handy), Jaguar (Virtual Jaguar), ColecoVision (Gearcoleco), Arcade (MAME), DOS (DOSBox Pure) |

Wii U, PS3, PS Vita, Xbox and Xbox 360 run as libretro cores built from the
WizzardSK forks; they are new and experimental, and heavy for a phone. On
Windows the same cores run in the core host, and PS4 games open in shadPS4,
placed in an `emulators` folder (as do the other consoles' own emulators,
if no core is installed).

## How it works

```
┌──────────── AnyConsole (shell) ────────────┐        ┌──── core plugin (own process) ────┐
│ library · menus · touch controls · themes  │ Binder │ ICore service                     │
│                                            │◄──────►│  libretro core or standalone port │
│ Surface ───────────────────────────────────┼───────►│  draws straight into the Surface  │
│ controller state ── shared memory ─────────┼───────►│  reads input every frame          │
└────────────────────────────────────────────┘        └───────────────────────────────────┘
```

- [`core-api`](core-api) is the contract: an AIDL interface (`ICore`), the
  shared-memory input channel and a C header for native cores.
- [`runtime/retro`](runtime/retro) turns any libretro core into an AnyConsole
  core (video in software, GLES or Vulkan, audio, save states, rewind,
  run-ahead, RetroAchievements). [`libretro-host`](libretro-host) wraps it in
  a plugin service, so most cores are a few lines of Kotlin.
- On Windows the same adapter runs in `anyconsole-corehost.exe`, and frames
  come back to the app through shared memory.

Want to write a core? See [docs/cores.md](docs/cores.md).

## Builds

| Build | Package | Cores |
|---|---|---|
| `play` | `com.anyconsole` | Plugin APKs only (Google Play rules) |
| `github` | `com.anyconsole.github` | Core packages downloaded in the app, and plugin APKs |

Every push builds both in the [Android workflow](.github/workflows/android.yml)
(artifacts kept 14 days). Test builds are published by hand with the
[Release workflow](.github/workflows/release.yml): it takes a finished Android
run and publishes its `github` APK as a pre-release. The core packages that
build downloads come from the cores repository's catalog.

### Testing a build

1. Install `AnyConsole-<version>.apk` from the newest pre-release on an
   Android 10+ phone (arm64). Later test builds install over it.
2. Get cores in the app (Cores screen), then add your own games and, where a
   console needs one, its BIOS.
3. Something wrong? **Settings > Report a problem** makes a text file with the
   app and phone versions, the installed cores and the app's recent log, and
   opens the share sheet. Nothing is sent by itself; game names, file paths and,
   after online play, the other device's address can show up in the log.

## Building

Android needs JDK 17+, Android SDK 36 with NDK 28.2, and Rust with the
`aarch64-linux-android` target and `cargo-ndk`:

```powershell
.\gradlew.bat :shell:assemblePlayDebug :cores:testpattern:assembleDebug
```

The cores are built in their own repository. The Windows app, the headless test
harness and the test ROMs are in [docs/development.md](docs/development.md).

## Layout

| Path | What | License |
|---|---|---|
| `shell` | The Android app | PolyForm Shield |
| `windows/shell` | The Windows app (Rust + [iced](https://github.com/iced-rs/iced)) | PolyForm Shield |
| `core-api` | Shell ⇄ core contract (AIDL, input channel, C header) | MIT |
| `runtime/ipc` | Shared-memory input and frame channels (Rust) | MIT |
| `runtime/retro` | libretro adapter (Rust) | MPL 2.0 |
| `runtime/winhost` | Windows core host and headless test harness | MPL 2.0 |
| `libretro-host` | Android plugin wrapper for libretro cores | MPL 2.0 |
| `cores/testpattern` | Example plugin with no emulator (draws a test pattern) | MIT |
| `tools` | Headless test scripts and our own test ROMs | MIT |
| `docs` | Design notes, decisions and plans | |

## Status

Most retro cores run on a phone. Not checked on a device yet: the 11 newest
retro cores, save backup restore and RetroAchievements with a real account.
Among the heavy consoles, Dolphin runs Mario Party 8 (Wii) on a Snapdragon
phone, and for PS2 start with ARMSX2: in the one game compared, it held a
steadier frame rate than LRPS2.

Online play connects by IP address: the same Wi-Fi, or
[Tailscale](https://tailscale.com) on both devices to play over the internet.

## License

AnyConsole is **source-available** (full texts in [LICENSE.md](LICENSE.md)):

- **The app** (`shell`, `windows/shell`) is under
  [PolyForm Shield 1.0.0](https://polyformproject.org/licenses/shield/1.0.0/).
  In plain words: you may read, build, use and change it, and use it for
  anything except making a product that competes with AnyConsole.
- **The libretro adapter, the Windows core host and the plugin wrapper**
  (`runtime/retro`, `runtime/winhost`, `libretro-host`) are under
  [MPL 2.0](https://mozilla.org/MPL/2.0/): use them anywhere, next to GPL or
  closed code, but if you distribute changes to these files, publish them.
- **The contract, the shared-memory channels and the example plugin** are MIT,
  so anyone can build cores for AnyConsole, open or closed.
- Each emulator keeps its own license, listed in the cores repository.
