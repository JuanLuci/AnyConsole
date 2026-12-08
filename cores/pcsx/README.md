# PCSX ReARMed (libretro plugin)

AnyConsole plugin for PlayStation, using the
[PCSX ReARMed](https://github.com/libretro/pcsx_rearmed) libretro core through
[`libretro-host`](../../libretro-host). It has a dynamic recompiler for ARM64.

## Licenses

- The code in this module (Kotlin, manifest, script) is MIT, see [LICENSE](LICENSE).
- PCSX ReARMed belongs to its authors, under the **GNU General Public License 2.0**
  (or later). The APK ships `libpcsx_rearmed_libretro.so`
  unmodified, built from <https://github.com/libretro/pcsx_rearmed> at
  commit `921faa093e588c892d702b96419af2196f3d08dc` (pinned in
  `build-core.ps1`). Anyone distributing the APK must offer the corresponding
  source code (that address and commit) and keep this notice.
- The core runs in a separate process and talks to the shell only through the AIDL contract; the
  shell is not a derivative work of PCSX ReARMed.

## Building

```powershell
powershell -ExecutionPolicy Bypass -File cores\pcsx\build-core.ps1
```

```powershell
.\gradlew.bat :cores:pcsx:installDebug
```

The `.so` goes to `src/main/jniLibs/arm64-v8a/` and is not checked in.

## BIOS

Without a BIOS the core uses the built-in high-level BIOS (HLE), which runs a good share
of games and every homebrew we tested. AnyConsole never ships BIOS files:
if you want the original (`scph5501.bin` and the like), put the file dumped from
your own console in the plugin's `system` folder.

## Formats

`.cue` (with its tracks), `.m3u` (multi-disc games), `.chd`, `.pbp`,
`.iso`, `.bin`/`.img` and `.exe` executables. In the picker, choose the `.cue` (or
the `.m3u`) together with the files it references; the shell hands each one to the
core through `ICore.addFile` (API 3), and the adapter puts them all in the same virtual
folder.

PCSX opens the file itself (`need_fullpath`), but it asks for the libretro file
interface (`GET_VFS_INTERFACE`, built with `USE_LIBRETRO_VFS`,
the default in `jni/Android.mk`). The adapter hands over a virtual path with the
right extension (`cache/rom/<name>`, which does not exist on disk) and serves the
reads straight from the fd received from the shell (`runtime/retro/src/vfs.rs`): nothing is
copied, and a CD image of hundreds of MB loads in the same time as an
`.exe`. Logcat shows `ROM pela VFS, sem cópia`. BIOS and memory cards
stay on disk, through the same VFS.

## Tested

Headless, through the `HeadlessRunner` (see [tools/headless](../../tools/headless)),
with examples from [PSn00bSDK](https://github.com/Lameguy64/PSn00bSDK) (MPL-2.0)
built by us: `balls`, `billboard`, `gte` (textured 3D cube),
`n00bdemo` and `pads` (input checked: ICore A becomes Cross). CD image:
`cdbrowse.bin` (the `cdrom/cdbrowse` example, a single-track `.bin` without the `.cue`)
lists the disc's files through the VFS, even when padded with zeros up to 285 MB.
