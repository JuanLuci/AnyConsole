# SameBoy (libretro plugin)

AnyConsole plugin for Game Boy and Game Boy Color, using the
[SameBoy](https://github.com/LIJI32/SameBoy) libretro core through [`libretro-host`](../../libretro-host).
It is the most accurate GB/GBC core we have; mGBA also opens `.gb` and `.gbc`,
and the user picks which one to use in the game details.

## Licenses

- The code in this module (Kotlin, manifest, scripts) is MIT, see [LICENSE](LICENSE).
- SameBoy is by Lior Halphon and contributors, under the **Expat License (MIT)**, including
  its own boot ROMs (`BootROMs/prebuilt`), which are embedded in the core: no
  Nintendo boot ROM is used. The APK ships `libsameboy_libretro.so`
  unmodified, built from <https://github.com/LIJI32/SameBoy> at commit
  `90e2899574b7b63c59dce8a7276783426d52a068` (v1.0.5, libretro branch), pinned in
  `build-core.ps1`. Keep this notice and SameBoy's license notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\sameboy\build-core.ps1
```

```powershell
.\gradlew.bat :cores:sameboy:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in. SameBoy's
Makefile turns the boot ROMs into C with `hexdump`, which Windows does not have; the
script generates those files before `ndk-build`.

## Tested

On Windows, with the libretro buildbot DLL (same commit): `dmg-acid2` and
`cgb-acid2` match the references pixel for pixel (same colors in the same
positions) at frame 500. On Android, the `sameboy-acid2-dmg` and
`sameboy-acid2-cgb` cases of the suite (`tools/headless/suite-android.ps1`) run when
the plugin is installed.
