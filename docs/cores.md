# Cores: how they work, how to install them and how to make your own

A **core** is a console's emulator. In AnyConsole the core never runs
inside the app: on Android it runs in another process and talks to the app
(the *shell*) only through a small contract, [`ICore`](../core-api/src/main/aidl/com/anyconsole/core/ICore.aidl).
That's why cores can be swapped, added and written without touching the app.

## The two ways a core gets onto the device

| | Plugin APK | Core package (`.zip`) |
|---|---|---|
| What it is | An Android app with just the core (no icon in the app drawer) | A `.zip` with the core's `.so`, `core.json` and system files |
| Where it runs | In the plugin's own process | In the shell's `:core` process (`RuntimeCoreService`) |
| Play Store version | **Yes** | No |
| GitHub version | Yes | Yes (downloads from the catalog) |
| Who can make one | Anyone, with any signature | Only the official catalog for now |

### Why the Play Store version only accepts plugin APKs

Play policy forbids a store app from downloading or loading executable
code (`.so`, `.dex`) that didn't come from the store itself. The `.zip` package is
exactly that: the shell would load a `.so` from outside. The plugin APK isn't: it
is **another app**, installed by the Android installer, and the shell only talks
to it over binder, the way an app talks to a keyboard or an accessibility
service installed separately.

So, in the Play version:

- The shell finds every plugin installed on the device by itself, wherever it comes from
  (Play, GitHub, F-Droid, `adb install`), through the `com.anyconsole.CORE` action.
  It doesn't need to be signed by us: the check is on the core's side, which only
  serves the shell packages ([`CallerCheck`](../core-api/src/main/java/com/anyconsole/core/CallerCheck.kt)).
- The shell doesn't download or install any APK (that also requires the
  `REQUEST_INSTALL_PACKAGES` permission, which Play only grants to app stores). The
  user installs it, through the browser or a file manager.
- The shell can't tell the user to "download the full version outside the store".
  Linking the source code of a GPL core is allowed and required.

In Brazil, since 2026-09-30, Android requires that an APK installed outside the store
come from a verified developer (Android Developer Verification). Whoever distributes a
plugin needs to register the package under their verified account. `adb install`
is still allowed for testing.

### Licenses

- The contract (`core-api`) and the shared-memory channels (`runtime/ipc`) are
  **MIT**; the libretro adapter (`libretro-host`, `runtime/retro`) is **MPL 2.0**.
  All of them can be used in a plugin of any license, GPL included; whoever
  distributes a plugin with changes to the adapter's files has to publish those
  changes. The adapter includes rcheevos (RetroAchievements, MIT,
  in `runtime/retro/rcheevos`, version 12.5.0).
- The plugin inherits the license of the emulator it packages (GPL, for example).
  Since the core runs in another process and only talks through the contract, the shell
  doesn't become a derivative work of it.
- This does **not** get around non-commercial licenses (Snes9x, Genesis Plus GX,
  PicoDrive, FinalBurn Neo) or CC BY-NC-ND (DuckStation). Those apply to
  whoever distributes the core, and AnyConsole is a commercial product. That's why we don't
  publish those cores. A third party that publishes such a plugin is responsible
  for its license.

## Making a libretro core (the easy way)

Every libretro core already works through the shared adapter. A new plugin is a
module with four files. The easiest way is to copy a small plugin,
such as [`cores/mgba`](https://github.com/emucore-works/cores/tree/main/cores/mgba)
in the [cores repository](https://github.com/emucore-works/cores), where the
emulator cores live.

### 1. The service

```kotlin
// cores/mycore/src/main/java/com/anyconsole/core/mycore/MyCoreService.kt
package com.anyconsole.core.mycore

import com.anyconsole.retro.LibretroCoreService

class MyCoreService : LibretroCoreService() {
    override val coreLibrary = "libmycore_libretro.so"
}
```

`LibretroCoreService` does the rest: it loads the `.so`, creates the Vulkan or
GLES context the core asks for, draws on the screen, plays the audio, reads the controller, saves
state and SRAM, and passes the core options to the app menu. Things that can be
overridden:

- `hasSystemAssets = true`: copies `src/main/assets/system/` to the core's system
  folder before the first game (the emulator's shaders, tables,
  fonts; **never BIOS**).
- `prepareSystem()`: check something before the game, such as a required BIOS,
  and fail with a message the user understands (see
  [`Lrps2CoreService`](https://github.com/emucore-works/cores/blob/main/cores/lrps2/src/main/java/works/emucore/lrps2/Lrps2CoreService.kt)).
- `defaultOptions` and `environment`: core options and environment variables
  with our own values (or through the manifest, below).

### 2. The manifest

```xml
<application android:label="AnyConsole My Core">
    <service
        android:name=".MyCoreService"
        android:exported="true"
        tools:ignore="ExportedService">
        <intent-filter>
            <action android:name="com.anyconsole.CORE" />
        </intent-filter>
        <!-- Console, with the same id as the other cores (gba, snes, ps2, arcade...). -->
        <meta-data android:name="com.anyconsole.core.CONSOLE" android:value="gba" />
        <!-- Extensions the core opens, without the dot. -->
        <meta-data android:name="com.anyconsole.core.EXTENSIONS" android:value="gba,agb" />
        <!-- Optional: libretro options with our own values, "key=value;key=value". -->
        <meta-data android:name="com.anyconsole.core.OPTIONS" android:value="mycore_turbo=enabled" />
        <!-- Optional: environment variables; $saves and $system become the core's folders. -->
        <meta-data android:name="com.anyconsole.core.ENV" android:value="MYCORE_HOME=$system" />
    </service>
</application>
```

No LAUNCHER `<activity>`: the plugin doesn't show up in the app drawer, only inside
AnyConsole.

### 3. Gradle

The `build.gradle.kts` is the same as any plugin's (copy the one from `cores/mgba` in the cores repository):
its own `applicationId`, `abiFilters += "arm64-v8a"` and
`implementation(project(":libretro-host"))`. Include the module in
`settings.gradle.kts`.

`libretro-host` compiles the Rust adapter (`runtime/retro`) with
`cargo-ndk`. To build outside our CI: stable Rust with the
`aarch64-linux-android` target, `cargo install cargo-ndk` and NDK 28.2.

### 4. The core's `.so`

It lives in `src/main/jniLibs/arm64-v8a/` and doesn't go into git: it comes out of the plugin's
`build-core.ps1`, which builds the core from source at a pinned
commit and copies the result. Ours follow two models:

- Core with CMake or plain ndk-build: calls
  [`cores/source-core.ps1`](https://github.com/emucore-works/cores/blob/main/cores/source-core.ps1) (see
  [`cores/ppsspp/build-core.ps1`](https://github.com/emucore-works/cores/blob/main/cores/ppsspp/build-core.ps1)).
- Core with its own build: a full script, like
  [`cores/mame/build-core.ps1`](https://github.com/emucore-works/cores/blob/main/cores/mame/build-core.ps1) and
  [`cores/armsx2/build-core.ps1`](https://github.com/emucore-works/cores/blob/main/cores/armsx2/build-core.ps1).

The cores repository builds them on GitHub CI (its `cores.yml` workflow, one
line per core in the `core` matrix), not on the PC.

To test a new `.so` without installing another APK, a debuggable plugin accepts
the `anyconsole.debug.core` option with the path of another `.so` in its
files (see [`tools/headless/README.md`](../tools/headless/README.md)).
`tools/headless` runs the core without a screen and saves frames as PNG.

### What the libretro core needs to support

- `arm64-v8a`, Android 10 (API 29) or newer.
- Software video (any pixel format), GLES 2/3 or Vulkan through the
  context negotiation interface (`SET_HW_RENDER_CONTEXT_NEGOTIATION_INTERFACE`).
  Desktop OpenGL doesn't exist on Android.
- Games the core opens by path (`need_fullpath`) work: the adapter
  hands over a path to the file the shell opened. The game's extra files
  (`.cue` tracks, `.m3u`) arrive in the same folder.

### Package for the GitHub version

The cores repository turns the same plugin into a `.zip` package with its
`tools/package-cores.ps1 -Only mycore`: it reads console, extensions,
`OPTIONS` and `ENV` from the manifest and bundles the `.so`, `system/` and the README.
Its `cores.yml` workflow publishes the packages and `catalog.json` on its latest
release, which the GitHub version reads (`CORE_CATALOG_URL` in
`shell/build.gradle.kts`). Today
the GitHub version only installs packages from the official catalog; importing a
third-party package doesn't exist yet.

## Making a core that isn't libretro

An emulator that only exists as its own Android app (the ARMSX2 app...)
needs a service that implements `ICore` directly. The contract is
commented method by method in
[`ICore.aidl`](../core-api/src/main/aidl/com/anyconsole/core/ICore.aidl). What
the shell does in a session, in order:

1. `bindService` on the plugin's service. One process per session: when the
   shell releases the service, the core should end the process
   (`LibretroCoreService` calls `Process.killProcess` in `onDestroy`).
2. `getApiVersion()`. The shell refuses a version higher than its own.
3. `setOption(key, value)` several times: `anyconsole.rom_name`, the
   `anyconsole.*` ones for audio, scaling and filter, and the core options saved by the
   user. An unknown key is ignored. Then, from API 8, `setGpuDriver(id, zip)`:
   the GPU driver the user picked in Settings (a libadrenotools `.zip`, or
   `null` for the phone's own). A core that loads custom drivers unpacks it in
   its own files, since Android only loads a library from the app's own
   storage; any other core closes the descriptor and answers `false`.
4. `addFile(name, fd)` for each extra file of the game.
5. `loadGame(fd)`. The descriptor belongs to the core, which must close it.
6. `setInputChannel(fd)`: read-only shared memory with the state
   of the controllers, with no binder call per event. Kotlin:
   [`InputChannel.open`](../core-api/src/main/java/com/anyconsole/core/InputChannel.kt),
   `poll(port)` once per frame, then `buttons` (mask
   `ICore.BUTTON_*`) and `axis(i)`. C: [`anyconsole_ipc.h`](../core-api/include/anyconsole_ipc.h).
7. `setSurface(surface)`: the core draws straight onto it (EGL, Vulkan or
   `ANativeWindow`). `null` arrives when the screen goes away (app in the background,
   menu); the core stops drawing and releases the previous one.
8. During the game: `saveStateTo`/`loadStateFrom` (through a file, with no size
   limit), `reset()`, `getOptions()` (JSON for the app menu), plus
   `setOption` and, every second with the FPS counter on, `getStats()`
   (emulated frames, new frames on screen, the console's native rate and, if the
   core measures it, `work_ns`/`work_max_ns`: the time to emulate and draw, without the
   pacing wait, summed and the worst since the previous read). With
   vibration on, the shell asks `getRumble(0)` about 25 times per
   second; a core that doesn't vibrate answers -1 and the shell stops asking.
   `setOption(OPTION_SPEED, "2")` speeds up, `"0.5"` puts it in slow motion.
   When the menu opens the shell reads `getDiscs()` (disc swap through `setDisc`) and,
   after `loadGame`, sends the game's enabled cheats through `setCheats`.
9. RetroAchievements, with the account signed in to the app: before `loadGame` come
   `OPTION_CHEEVOS_USER`, `_TOKEN`, `_HARDCORE` and `_CONSOLE` (the console's id
   on RetroAchievements). The core has no network: the shell calls
   `pollCheevos()` about 4 times per second, makes the HTTP requests in the queue and
   returns each response through `answerCheevos(id, status, body)`; the notifications
   (achievement unlocked, leaderboard, game identified) come in the same JSON. The
   menu lists the achievements with `getCheevos()`. A core without achievements
   answers `"{}"`. The libretro adapter already does all of this with rcheevos
   (game hash, the core's memory map and the hardcore rules).

Audio belongs to the core (AAudio, Oboe, `AudioTrack`); the shell doesn't touch it.

Start each binder method with `CallerCheck(this).enforce()`: the service is
exported and, without it, any installed app could connect.

In practice, most of these emulators already have a JNI layer for
their own UI (a `NativeLibrary` class with "open game", "the
Surface changed", "button pressed"). The adapter is a service that receives the
`ICore` calls and forwards them to that layer. Since JNI functions have the
Java class name in the symbol, the class with the `native` methods needs to
exist in the plugin with the same package and name as in the original app.
