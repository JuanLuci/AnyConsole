# License

AnyConsole is source-available: the apps are under PolyForm Shield, and the parts
that run next to the emulators are under open source licenses (MPL 2.0 and MIT).
Each folder carries the full text of its own license.

| Folder | License |
|---|---|
| [`shell`](shell/LICENSE.md) (the Android app) | PolyForm Shield 1.0.0 |
| [`windows/shell`](windows/shell/LICENSE.md) (the Windows app) | PolyForm Shield 1.0.0 |
| [`core-api`](core-api/LICENSE) | MIT |
| [`runtime/retro`](runtime/retro/LICENSE), [`runtime/winhost`](runtime/winhost/LICENSE) | MPL 2.0 |
| [`libretro-host`](libretro-host/LICENSE) | MPL 2.0 |
| [`runtime/ipc`](runtime/ipc/LICENSE), [`runtime/testgl`](runtime/testgl/LICENSE) | MIT |
| [`cores/testpattern`](cores/testpattern/LICENSE) | MIT |
| [`tools`](tools/LICENSE) | MIT |

Third-party code and fonts keep their own licenses, next to them: for example
[rcheevos](runtime/retro/rcheevos/LICENSE) (MIT) and
[Manrope](shell/src/main/assets/licenses/OFL-Manrope.txt) (SIL OFL).

The Android app reads .rar files with [junrar](shell/src/main/assets/licenses/UnRAR-junrar.txt),
which is under the UnRAR license. That code may not be used to develop a RAR (WinRAR)
compatible archiver. The UnRAR license is not GPL compatible, so junrar is used only in
`shell`, never in `core-api`, `runtime` or `libretro-host`.

The emulators are not in this repository. Each one keeps its own license, listed
in the [cores repository](https://github.com/emucore-works/cores).

Required Notice: Copyright (c) 2026 Juan Luci (https://github.com/JuanLuci/AnyConsole)
