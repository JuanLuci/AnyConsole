# DOSBox Pure (libretro plugin)

AnyConsole plugin for DOS games, using the
[DOSBox Pure](https://github.com/libretro/dosbox-pure) libretro core through [`libretro-host`](../../libretro-host).
It opens the zipped game (`.zip`/`.dosz`) or a loose `.exe`/`.com`/`.bat`. DOSBox
Pure maps the controller to the keyboard on its own in many games and has an
on-screen keyboard (L3 by default, on the RetroPad).

An `.exe` can be for DOS or for PlayStation: the shell looks at the header ("MZ"
or "PS-X EXE") and only offers the core for the right console
(`CoreMatch.sniff` on Android, `catalog::sniff` on Windows).

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- DOSBox Pure is by Bernhard Schelling and the DOSBox team, under the **GNU General
  Public License 2.0 or later**. The APK ships `libdosbox_pure_libretro.so`
  unmodified, built from <https://github.com/libretro/dosbox-pure> at commit
  `e39497e7c2a32c67c26e6598dd14f6d58c384bfd` (1.0-preview8, pinned in
  `build-core.ps1`). Anyone distributing the APK must offer the corresponding
  source code (that address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of DOSBox Pure.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\dosbox\build-core.ps1
```

```powershell
.\gradlew.bat :cores:dosbox:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## Tested

On Windows, with the libretro buildbot DLL (same version): a 21-byte `.COM` of our own
(mode 13h, fills the screen with color 0x28 and loops) comes out
red (FF0000) at frame 300. The bytes are in the ROM table in
`tools/headless/README.md`.
