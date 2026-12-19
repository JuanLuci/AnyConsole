//! Consoles and cores. On Android each core is an app that declares console and
//! extensions in its manifest; on Windows the core is a libretro DLL in a folder,
//! and the shell knows what each one opens through this table.

use std::path::{Path, PathBuf};

/// Display name of a console (the same as Android's `Consoles.kt`).
pub struct ConsoleInfo {
    pub id: &'static str,
    pub short: &'static str,
    pub full: &'static str,
}

const CONSOLES: &[ConsoleInfo] = &[
    ConsoleInfo { id: "nes", short: "NES", full: "NES" },
    ConsoleInfo { id: "snes", short: "SNES", full: "Super NES" },
    ConsoleInfo { id: "gb", short: "GB", full: "Game Boy" },
    ConsoleInfo { id: "gbc", short: "GBC", full: "Game Boy Color" },
    ConsoleInfo { id: "gba", short: "GBA", full: "Game Boy Advance" },
    ConsoleInfo { id: "md", short: "MD", full: "Mega Drive" },
    ConsoleInfo { id: "sms", short: "SMS", full: "Master System" },
    ConsoleInfo { id: "gg", short: "GG", full: "Game Gear" },
    ConsoleInfo { id: "psx", short: "PS1", full: "PlayStation" },
    ConsoleInfo { id: "pce", short: "PCE", full: "PC Engine" },
    ConsoleInfo { id: "a2600", short: "2600", full: "Atari 2600" },
    ConsoleInfo { id: "nds", short: "NDS", full: "Nintendo DS" },
    ConsoleInfo { id: "3ds", short: "3DS", full: "Nintendo 3DS" },
    ConsoleInfo { id: "dos", short: "DOS", full: "DOS" },
    ConsoleInfo { id: "psp", short: "PSP", full: "PSP" },
    ConsoleInfo { id: "dc", short: "DC", full: "Dreamcast" },
    ConsoleInfo { id: "n64", short: "N64", full: "Nintendo 64" },
    ConsoleInfo { id: "gc", short: "GC", full: "GameCube" },
    ConsoleInfo { id: "wii", short: "Wii", full: "Wii" },
    ConsoleInfo { id: "ps2", short: "PS2", full: "PlayStation 2" },
    ConsoleInfo { id: "arcade", short: "ARC", full: "Arcade" },
    ConsoleInfo { id: "saturn", short: "SAT", full: "Saturn" },
    ConsoleInfo { id: "wiiu", short: "WiiU", full: "Wii U" },
    ConsoleInfo { id: "ps3", short: "PS3", full: "PlayStation 3" },
    ConsoleInfo { id: "ps4", short: "PS4", full: "PlayStation 4" },
    ConsoleInfo { id: "vita", short: "Vita", full: "PS Vita" },
    ConsoleInfo { id: "xbox", short: "XBOX", full: "Xbox" },
    ConsoleInfo { id: "x360", short: "360", full: "Xbox 360" },
];

/// Id of a console the table doesn't have (its full name is translated: `App::console_full`).
pub const UNKNOWN_CONSOLE: &str = "?";

pub fn console(id: &str) -> ConsoleInfo {
    CONSOLES
        .iter()
        .find(|c| c.id == id)
        .map(|c| ConsoleInfo { id: c.id, short: c.short, full: c.full })
        .unwrap_or(ConsoleInfo { id: UNKNOWN_CONSOLE, short: "?", full: "?" })
}

/// What a core DLL opens. `exts` with the console of each extension (a
/// core can emulate more than one console, like mGBA).
pub struct CoreSpec {
    /// File name without `.dll`.
    pub file: &'static str,
    pub name: &'static str,
    pub exts: &'static [(&'static str, &'static str)],
    /// Libretro options we send before `load` (the same as the Android
    /// plugin's `defaultOptions`). E.g. Nestopia's NTSC filter, which is on
    /// by default in the core and blurs the image.
    pub options: &'static [(&'static str, &'static str)],
}

const NONE: &[(&str, &str)] = &[];

/// Known cores. The same as on Android, built for Windows (mGBA through
/// `windows/cores/mgba`) or the DLL from the libretro buildbot. In order of
/// preference: with two cores for the same console, the first installed one
/// opens the game (the user switches in the details or in the game menu).
pub const CORES: &[CoreSpec] = &[
    CoreSpec { file: "mgba_libretro", name: "mGBA", exts: &[("gba", "gba"), ("gb", "gb"), ("gbc", "gbc")], options: NONE },
    CoreSpec {
        file: "fceumm_libretro",
        name: "FCEUmm",
        exts: &[("nes", "nes"), ("fds", "nes"), ("unf", "nes"), ("unif", "nes")],
        options: NONE,
    },
    CoreSpec { file: "bsnes_libretro", name: "bsnes", exts: &[("sfc", "snes"), ("smc", "snes")], options: NONE },
    CoreSpec {
        file: "pcsx_rearmed_libretro",
        name: "PCSX ReARMed",
        exts: &[("cue", "psx"), ("m3u", "psx"), ("chd", "psx"), ("pbp", "psx"), ("iso", "psx"), ("img", "psx"), ("exe", "psx")],
        options: NONE,
    },
    CoreSpec {
        file: "mednafen_pce_fast_libretro",
        name: "Beetle PCE Fast",
        exts: &[("pce", "pce"), ("sgx", "pce")],
        options: NONE,
    },
    CoreSpec {
        file: "gearsystem_libretro",
        name: "Gearsystem",
        exts: &[("sms", "sms"), ("gg", "gg"), ("sg", "sms"), ("bin", "sms"), ("bin", "gg")],
        options: NONE,
    },
    CoreSpec { file: "stella_libretro", name: "Stella", exts: &[("a26", "a2600")], options: NONE },
    CoreSpec {
        file: "blastem_libretro",
        name: "BlastEm",
        exts: &[("md", "md"), ("gen", "md"), ("smd", "md"), ("bin", "md")],
        options: NONE,
    },
    CoreSpec { file: "sameboy_libretro", name: "SameBoy", exts: &[("gb", "gb"), ("gbc", "gbc")], options: NONE },
    CoreSpec {
        file: "nestopia_libretro",
        name: "Nestopia UE",
        exts: &[("nes", "nes"), ("fds", "nes"), ("unf", "nes"), ("unif", "nes")],
        options: &[("nestopia_blargg_ntsc_filter", "disabled")],
    },
    CoreSpec { file: "melonds_libretro", name: "melonDS", exts: &[("nds", "nds")], options: NONE },
    CoreSpec {
        file: "swanstation_libretro",
        name: "SwanStation",
        exts: &[("cue", "psx"), ("m3u", "psx"), ("chd", "psx"), ("pbp", "psx"), ("iso", "psx"), ("img", "psx"), ("exe", "psx")],
        options: NONE,
    },
    CoreSpec {
        file: "dosbox_pure_libretro",
        name: "DOSBox Pure",
        exts: &[("zip", "dos"), ("dosz", "dos"), ("exe", "dos"), ("com", "dos"), ("bat", "dos"), ("conf", "dos")],
        options: NONE,
    },
    // With OpenGL: on Windows the corehost creates the context (WGL).
    CoreSpec {
        file: "ppsspp_libretro",
        name: "PPSSPP",
        exts: &[("iso", "psp"), ("cso", "psp"), ("pbp", "psp"), ("elf", "psp"), ("prx", "psp")],
        options: NONE,
    },
    CoreSpec { file: "flycast_libretro", name: "Flycast", exts: &[("cdi", "dc"), ("gdi", "dc")], options: NONE },
    CoreSpec {
        file: "mupen64plus_next_libretro",
        name: "Mupen64Plus-Next",
        exts: &[("z64", "n64"), ("n64", "n64"), ("v64", "n64")],
        options: NONE,
    },
    // Dolphin needs the project's Sys folder (codehandler.bin, fonts...)
    // in <system>/dolphin-emu/Sys.
    CoreSpec {
        file: "dolphin_libretro",
        name: "Dolphin",
        exts: &[
            ("iso", "gc"),
            ("iso", "wii"),
            ("gcm", "gc"),
            ("gcz", "gc"),
            ("gcz", "wii"),
            ("rvz", "gc"),
            ("rvz", "wii"),
            ("wia", "gc"),
            ("wia", "wii"),
            ("ciso", "gc"),
            ("ciso", "wii"),
            ("wbfs", "wii"),
            ("wad", "wii"),
            ("dol", "gc"),
            ("elf", "gc"),
        ],
        options: NONE,
    },
    // Needs the PS2 BIOS in <system>/pcsx2/bios.
    CoreSpec { file: "pcsx2_libretro", name: "ParaLLEl PS2", exts: &[("iso", "ps2")], options: NONE },
    // Current MAME romsets (the zip name is the system's name).
    CoreSpec { file: "mame_libretro", name: "MAME", exts: &[("zip", "arcade"), ("7z", "arcade"), ("chd", "arcade")], options: NONE },
    // Needs the Saturn BIOS (mpr-17933.bin and the like) in the system folder.
    CoreSpec {
        file: "mednafen_saturn_libretro",
        name: "Beetle Saturn",
        exts: &[("cue", "saturn"), ("ccd", "saturn"), ("chd", "saturn"), ("m3u", "saturn")],
        options: NONE,
    },
    // Libretro ports of the newer consoles, the same cores as the Android
    // plugins (xemu, xenia, vita3k, cemu, rpcs3). They come before the
    // external emulators below: with both installed, the core runs the game
    // inside AnyConsole.
    // Needs mcpx_1.0.bin and Complex_4627v1.03.bin in <system>/xemu.
    CoreSpec { file: "xemu_libretro", name: "xemu", exts: &[("iso", "xbox"), ("xiso", "xbox")], options: NONE },
    // Vulkan (or Direct3D 12); no BIOS.
    CoreSpec {
        file: "xenia_edge_libretro",
        name: "Xenia Edge",
        exts: &[("iso", "x360"), ("xex", "x360"), ("zar", "x360"), ("xcp", "x360")],
        options: NONE,
    },
    // Vulkan; the Vita firmware in <system>/vita3k (firmware.pup, preinst.pup).
    CoreSpec { file: "vita3k_libretro", name: "Vita3K", exts: &[("vpk", "vita"), ("pkg", "vita")], options: NONE },
    // Vulkan or OpenGL 4.5; keys.txt in <system>/Cemu for encrypted titles.
    CoreSpec {
        file: "cemu_libretro",
        name: "Cemu",
        exts: &[("wua", "wiiu"), ("wud", "wiiu"), ("wux", "wiiu"), ("rpx", "wiiu"), ("tmd", "wiiu")],
        options: NONE,
    },
    // PS3UPDAT.PUP in <system>; its Vulkan renderer hands frames over in memory.
    CoreSpec {
        file: "rpcs3_libretro",
        name: "RPCS3",
        exts: &[("iso", "ps3"), ("pkg", "ps3"), ("sfo", "ps3"), ("sfb", "ps3"), ("bin", "ps3"), ("self", "ps3")],
        options: NONE,
    },
    // External emulators (see `LAUNCH`): `file` is the .exe name. Each one
    // has its own menu, BIOS/firmware and configuration; the shell only opens
    // the game in it and waits for it to close.
    CoreSpec { file: "Cemu", name: "Cemu", exts: &[("wua", "wiiu"), ("wud", "wiiu"), ("wux", "wiiu"), ("rpx", "wiiu")], options: NONE },
    CoreSpec { file: "rpcs3", name: "RPCS3", exts: &[("bin", "ps3"), ("self", "ps3"), ("iso", "ps3")], options: NONE },
    CoreSpec { file: "shadPS4", name: "shadPS4", exts: &[("bin", "ps4")], options: NONE },
    CoreSpec { file: "Vita3K", name: "Vita3K", exts: &[("vpk", "vita")], options: NONE },
    CoreSpec { file: "xemu", name: "xemu", exts: &[("iso", "xbox"), ("xiso", "xbox")], options: NONE },
    CoreSpec { file: "xenia_canary", name: "Xenia Canary", exts: &[("iso", "x360"), ("xex", "x360"), ("zar", "x360")], options: NONE },
];

/// Arguments of each external emulator; `{game}` becomes the game path.
/// Checked against each one's code (the command-line parser), except
/// xemu, which reads the disc through `-dvd_path` QEMU-style.
const LAUNCH: &[(&str, &[&str])] = &[
    ("Cemu", &["-f", "-g", "{game}"]),
    // `--fullscreen` only works together with `--no-gui`.
    ("rpcs3", &["--no-gui", "--fullscreen", "{game}"]),
    ("shadPS4", &["-f", "true", "-g", "{game}"]),
    // Uppercase `-F`: `-f` is `--load-config`.
    ("Vita3K", &["-F", "{game}"]),
    ("xemu", &["-full-screen", "-dvd_path", "{game}"]),
    ("xenia_canary", &["--fullscreen=true", "{game}"]),
];

/// Arguments to open a game in the external emulator `file`; `None` if `file`
/// is a libretro core.
pub fn launch_args(file: &str) -> Option<&'static [&'static str]> {
    LAUNCH.iter().find(|(f, _)| *f == file).map(|(_, a)| *a)
}

/// Command that opens `game` in the emulator `exe`, with the arguments from
/// [`launch_args`].
pub fn external_command(exe: &Path, args: &[&str], game: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    for a in args {
        if *a == "{game}" {
            cmd.arg(game);
        } else {
            cmd.arg(a);
        }
    }
    // The emulators look for config and firmware next to the .exe.
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd
}

/// An installed core (the DLL exists) or an external emulator (the .exe exists).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    pub file: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
}

/// Looks for the known DLLs in `dirs` and the external emulators in
/// `emu_dirs` (directly in the folder or in a subfolder, like `emulators\Cemu\Cemu.exe`),
/// in order (the first one wins).
pub fn scan(dirs: &[PathBuf], emu_dirs: &[PathBuf]) -> Vec<Core> {
    CORES
        .iter()
        .filter_map(|spec| {
            let path = if launch_args(spec.file).is_some() {
                find_exe(emu_dirs, spec.file)
            } else {
                dirs.iter().map(|d| d.join(format!("{}.dll", spec.file))).find(|p| p.is_file())
            };
            path.map(|path| Core { file: spec.file, name: spec.name, path })
        })
        .collect()
}

fn find_exe(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let file = format!("{name}.exe");
    dirs.iter().find_map(|d| {
        let direct = d.join(&file);
        if direct.is_file() {
            return Some(direct);
        }
        let mut subs: Vec<PathBuf> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        subs.sort();
        subs.into_iter().map(|s| s.join(&file)).find(|p| p.is_file())
    })
}

pub fn spec(file: &str) -> Option<&'static CoreSpec> {
    CORES.iter().find(|s| s.file == file)
}

pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Console of a file whose extension serves more than one console, by its
/// content (see [`sniff_with`]). Other extensions give `None`.
pub fn sniff(path: &Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let ext = extension(path);
    if ext == "cue" {
        return cue_console(path);
    }
    if !AMBIGUOUS.contains(&ext.as_str()) {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    sniff_with(&ext, |off, n| {
        let mut buf = vec![0u8; n];
        f.seek(SeekFrom::Start(off)).ok()?;
        f.read_exact(&mut buf).ok()?;
        Some(buf)
    })
}

/// Console of a `.cue` from its first track: sector 0 of a Saturn disc
/// starts with "SEGA SEGASATURN" (after the 16 header bytes, if the image
/// has raw 2352-byte sectors). Without that, it goes to the first core
/// that opens `.cue` (the PS1 one).
fn cue_console(cue: &Path) -> Option<&'static str> {
    use std::io::Read;
    let text = std::fs::read_to_string(cue).ok()?;
    let line = text.lines().map(str::trim).find(|l| l.len() > 5 && l[..5].eq_ignore_ascii_case("FILE "))?;
    let name = line[5..].trim();
    let name = match name.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => name.split_whitespace().next()?,
    };
    let mut head = [0u8; 32];
    std::fs::File::open(cue.parent()?.join(name)).and_then(|mut f| f.read_exact(&mut head)).ok()?;
    (head.starts_with(b"SEGA SEGASATURN") || head[16..].starts_with(b"SEGA SEGASATURN")).then_some("saturn")
}

const XBOX_MEDIA: &[u8] = b"MICROSOFT*XBOX*MEDIA";

/// Extensions that more than one console uses.
const AMBIGUOUS: &[&str] = &["exe", "iso", "pbp", "elf", "zip", "bin", "pkg", "rvz", "wia", "gcz", "ciso"];

/// GameCube or Wii by the magic number of a disc header at `at` (Wii at 0x18, GameCube at 0x1C).
fn nintendo_disc(read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>, at: u64) -> Option<&'static str> {
    let h = read(at + 0x18, 8)?;
    if h.get(4..8) == Some(&[0xC2, 0x33, 0x9F, 0x3D][..]) {
        Some("gc")
    } else if h.get(..4) == Some(&[0x5D, 0x1C, 0x9E, 0xA3][..]) {
        Some("wii")
    } else {
        None
    }
}

/// The same `CoreMatch.sniff` as on Android, with `read(offset, n)` reading the
/// file:
/// - `.exe`: "PS-X EXE" is PlayStation, "MZ" is DOS;
/// - `.iso`: the system identifier of the ISO 9660 volume (byte 0x8008) is
///   "PSP GAME" on PSP and "PLAYSTATION" on PS1;
/// - `.pbp` (EBOOT): the `DATA.PSAR` of a converted PS1 game starts with
///   "PSISOIMG" or "PSTITLEIMG"; otherwise it's PSP.
///
/// - Xbox and Xbox 360 `.iso`: the XDVDFS volume ("MICROSOFT*XBOX*MEDIA" in
///   its sector 32) at the start of an XISO or after the video partition of
///   a full dump; default.xbe in its root is Xbox, default.xex Xbox 360;
/// - PS3 `.iso`: "PlayStation3" in sector 1, or PS3_DISC.SFB at the root;
/// - `.pkg`: the header's type, 1 on PS3 and 2 on PSP/Vita;
/// - `.bin`: a Mega Drive or Master System/Game Gear cartridge by its header
///   (see [`sega_cartridge`]).
///
/// Windows only (shadPS4, the external emulator):
/// - `.bin` (EBOOT.BIN): "SCE\0" is a PS3 SELF; ELF x86-64, or the signed
///   PS4 SELF, is PS4.
pub fn sniff_with(ext: &str, mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<&'static str> {
    match ext {
        "exe" => {
            let h = read(0, 8)?;
            if h == b"PS-X EXE" {
                Some("psx")
            } else if h.starts_with(b"MZ") {
                Some("dos")
            } else {
                None
            }
        }
        // Dolphin's compressed formats. WIA and RVZ keep a copy of the disc
        // header at 0x58; GCZ says it in its header (sub type 0 GameCube, 1
        // Wii); CISO has a 0x8000-byte block map, then the disc.
        "rvz" | "wia" => nintendo_disc(&mut read, 0x58),
        "gcz" => {
            let h = read(0, 8)?;
            if h[..4] != [0x01, 0xC0, 0x0B, 0xB1] {
                return None;
            }
            match h[4..] {
                [0, 0, 0, 0] => Some("gc"),
                [1, 0, 0, 0] => Some("wii"),
                _ => None,
            }
        }
        "ciso" => nintendo_disc(&mut read, 0x8000),
        "iso" => {
            // A GameCube/Wii disc isn't ISO 9660: magic number in the header.
            if let Some(console) = nintendo_disc(&mut read, 0) {
                return Some(console);
            }
            if let Some(console) = xbox_disc(&mut read) {
                return Some(console);
            }
            if read(0x800, 12).is_some_and(|h| h == b"PlayStation3") || iso_file(&mut read, b"PS3_DISC.SFB").is_some() {
                return Some("ps3");
            }
            let id = read(0x8008, 11)?;
            if id.starts_with(b"PSP GAME") {
                Some("psp")
            } else if id == b"PLAYSTATION" {
                // PS1 and PS2 use the same identifier; the PS2's SYSTEM.CNF
                // points to the executable with "BOOT2".
                Some(if iso_file(&mut read, b"SYSTEM.CNF").is_some_and(|c| c.windows(5).any(|w| w == b"BOOT2")) { "ps2" } else { "psx" })
            } else {
                None
            }
        }
        "elf" => {
            // e_machine: 0x14 is PowerPC (GameCube/Wii), 8 is MIPS: PS2 if
            // e_flags says R5900 (machine 0x92), otherwise PSP.
            let h = read(0, 0x28)?;
            if &h[..4] != b"\x7fELF" {
                return None;
            }
            let machine = if h[5] == 2 { u16::from_be_bytes([h[0x12], h[0x13]]) } else { u16::from_le_bytes([h[0x12], h[0x13]]) };
            match machine {
                0x14 => Some("gc"),
                8 if h[5] != 2 && h[0x26] == 0x92 => Some("ps2"),
                8 => Some("psp"),
                _ => None,
            }
        }
        "zip" => zip_console(&mut read),
        "bin" => {
            if let Some(h) = read(0, 0x14) {
                if h.starts_with(b"SCE\0") {
                    return Some("ps3");
                }
                if h.starts_with(&[0x4F, 0x15, 0x3D, 0x1D]) || (h.starts_with(b"\x7fELF") && h[0x12..0x14] == [0x3E, 0]) {
                    return Some("ps4");
                }
            }
            sega_cartridge(&mut read)
        }
        "pkg" => {
            let h = read(0, 8)?;
            if &h[..4] != b"\x7fPKG" {
                return None;
            }
            match u16::from_be_bytes([h[6], h[7]]) {
                1 => Some("ps3"),
                2 => Some("vita"),
                _ => None,
            }
        }
        "pbp" => {
            let h = read(0, 0x28)?;
            if &h[..4] != b"\0PBP" {
                return None;
            }
            let psar = u32::from_le_bytes([h[0x24], h[0x25], h[0x26], h[0x27]]) as u64;
            match read(psar, 10) {
                Some(d) if d.starts_with(b"PSISOIMG") || d.starts_with(b"PSTITLEIMG") => Some("psx"),
                _ => Some("psp"),
            }
        }
        _ => None,
    }
}

/// System names at 0x100 of a Mega Drive ROM header (first 15 characters).
const MEGA_DRIVE_NAMES: &[&[u8]] = &[b"SEGA MEGA DRIVE", b"SEGA GENESIS", b"SEGA_MEGA_DRIVE", b" SEGA MEGA DRIV"];

/// Where a Master System/Game Gear BIOS looks for "TMR SEGA".
const TMR_SEGA_OFFSETS: [u64; 3] = [0x7FF0, 0x3FF0, 0x1FF0];

/// A Sega cartridge dumped as `.bin`, the same as Android's
/// `CoreMatch.segaCartridge`. Other consoles' `.bin` files (an Atari 2600
/// dump, a disc track) have no header to go by: `None`.
///
/// Mega Drive: the ROM header at 0x100 starts with the system name, as Sega
/// Retro's "ROM header" page describes. Besides "SEGA MEGA DRIVE" and "SEGA
/// GENESIS", "SEGA_MEGA_DRIVE" and " SEGA MEGA DRIVE" (one byte late) show up
/// in released games: both are in GNOME Games' list of system names and in
/// file(1)'s magic ("SEGA" at 0x101). Only the first 15 characters count, as
/// GNOME Games does: the 16th is sometimes junk. Not a Mega Drive game, though
/// it starts with "SEGA":
/// - a 32X game: "SEGA 32X" there, or the 32X's "MARS CHECK MODE" at 0x3C0
///   (file(1)'s magic);
/// - a boot ROM, such as the Mega CD BIOS, which has a Mega Drive header too:
///   "BR" as the software type at 0x180 (file(1)'s magic: "Sega Mega CD Boot
///   ROM image"), or "BOOT ROM" in one of the titles (0x120 and 0x150).
///
/// Master System and Game Gear: "TMR SEGA" at 0x7FF0, 0x3FF0 or 0x1FF0, where
/// the console's BIOS looks for it, and the region code in the high 4 bits of
/// the header's last byte: 3 and 4 are Master System, 5 to 7 Game Gear (SMS
/// Power's "ROM header" page).
fn sega_cartridge(read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<&'static str> {
    if let Some(h) = read(0x100, 0x100) {
        if h.starts_with(b"SEGA") || h.starts_with(b" SEGA") {
            let system = &h[..15];
            if !MEGA_DRIVE_NAMES.iter().any(|n| system.starts_with(n)) {
                return None;
            }
            if read(0x3C0, 15).is_some_and(|m| m == b"MARS CHECK MODE") {
                return None;
            }
            let titles = h[0x20..0x80].to_ascii_uppercase();
            if &h[0x80..0x82] == b"BR" || titles.windows(8).any(|w| w == b"BOOT ROM") {
                return None;
            }
            return Some("md");
        }
    }
    for at in TMR_SEGA_OFFSETS {
        let Some(t) = read(at, 16) else { continue };
        if &t[..8] != b"TMR SEGA" {
            continue;
        }
        return match t[15] >> 4 {
            3 | 4 => Some("sms"),
            5..=7 => Some("gg"),
            _ => None,
        };
    }
    None
}

/// Xbox or Xbox 360 by the XDVDFS volume: at 0 (XISO), or after the video
/// partition of a full dump (XGD1, XGD2, XGD3). The game's executable in the
/// root folder tells them apart; without it, a full XGD1 dump is Xbox and
/// XGD2/XGD3 are Xbox 360.
fn xbox_disc(read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<&'static str> {
    for base in [0u64, 0x1830_0000, 0xFD9_0000, 0x208_0000] {
        let Some(h) = read(base + 0x10000, 28) else { continue };
        if &h[..20] != XBOX_MEDIA {
            continue;
        }
        let sector = u32::from_le_bytes(h[20..24].try_into().ok()?) as u64;
        let size = (u32::from_le_bytes(h[24..28].try_into().ok()?) as usize).min(16 * 1024);
        let names = read(base + sector * 2048, size).map(|d| d.to_ascii_lowercase()).unwrap_or_default();
        let has = |n: &[u8]| names.windows(n.len()).any(|w| w == n);
        return if has(b"default.xex") {
            Some("x360")
        } else if has(b"default.xbe") {
            Some("xbox")
        } else if base == 0x1830_0000 {
            Some("xbox")
        } else if base != 0 {
            Some("x360")
        } else {
            None
        };
    }
    None
}

/// Content of a file in the root of an ISO 9660 volume (up to 4 KB), by its name
/// without the version (";1").
fn iso_file(read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>, name: &[u8]) -> Option<Vec<u8>> {
    const SECTOR: u64 = 2048;
    let root = read(16 * SECTOR + 156, 34)?;
    let lba = u32::from_le_bytes(root[2..6].try_into().ok()?) as u64;
    let len = (u32::from_le_bytes(root[10..14].try_into().ok()?) as usize).min(8 * SECTOR as usize);
    let dir = read(lba * SECTOR, len)?;
    let mut i = 0;
    while i + 33 < dir.len() {
        let rec = dir[i] as usize;
        if rec == 0 {
            // Records don't cross sectors: skip to the next one.
            i = (i / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let n = dir[i + 32] as usize;
        let id = dir.get(i + 33..i + 33 + n)?;
        let id = id.split(|&b| b == b';').next().unwrap_or(id);
        if id.eq_ignore_ascii_case(name) {
            let at = u32::from_le_bytes(dir[i + 2..i + 6].try_into().ok()?) as u64;
            let size = (u32::from_le_bytes(dir[i + 10..i + 14].try_into().ok()?) as usize).min(4096);
            return read(at * SECTOR, size);
        }
        i += rec;
    }
    None
}

/// DOS zip (has .exe/.com/.bat) or arcade romset (chips only). Walks the
/// local headers; with sizes in the data descriptor (bit 3), it gives up.
fn zip_console(read: &mut impl FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<&'static str> {
    let mut off = 0u64;
    for _ in 0..256 {
        let h = read(off, 30)?;
        if &h[..4] != b"PK\x03\x04" {
            // End of the files (central directory): no DOS executable.
            return (off > 0 && &h[..4] == b"PK\x01\x02").then_some("arcade");
        }
        let flags = u16::from_le_bytes([h[6], h[7]]);
        let size = u32::from_le_bytes(h[18..22].try_into().ok()?) as u64;
        let name_len = u16::from_le_bytes([h[26], h[27]]) as u64;
        let extra = u16::from_le_bytes([h[28], h[29]]) as u64;
        let name = read(off + 30, name_len as usize)?.to_ascii_lowercase();
        if [&b".exe"[..], b".com", b".bat"].iter().any(|e| name.ends_with(e)) {
            return Some("dos");
        }
        if flags & 8 != 0 {
            return None;
        }
        off += 30 + name_len + extra + size;
    }
    None
}

/// Extensions a core opens only when the content names its console: a
/// `.bin` with no Sega header is not a Mega Drive or Master System game.
const BY_CONTENT: &[(&str, &str)] = &[("bin", "md"), ("bin", "sms"), ("bin", "gg")];

/// Whether the core opens `path`, and with which console.
fn opens(spec: &CoreSpec, ext: &str, sniffed: Option<&str>) -> Option<&'static str> {
    spec.exts
        .iter()
        .find(|&&(e, c)| e == ext && sniffed.map_or(!BY_CONTENT.contains(&(e, c)), |s| s == c))
        .map(|(_, c)| *c)
}

/// Core and console to open `path`, among the installed ones.
pub fn match_core<'a>(cores: &'a [Core], path: &Path) -> Option<(&'a Core, &'static str)> {
    let ext = extension(path);
    let sniffed = sniff(path);
    cores.iter().find_map(|c| opens(spec(c.file)?, &ext, sniffed).map(|console| (c, console)))
}

/// All installed cores that open `path` (to pick or switch).
pub fn candidates<'a>(cores: &'a [Core], path: &Path) -> Vec<&'a Core> {
    let ext = extension(path);
    let sniffed = sniff(path);
    cores.iter().filter(|c| spec(c.file).is_some_and(|s| opens(s, &ext, sniffed).is_some())).collect()
}

/// Extensions the installed cores open (for the empty state and the picker).
pub fn extensions(cores: &[Core]) -> Vec<&'static str> {
    let mut v: Vec<&str> = cores.iter().filter_map(|c| spec(c.file)).flat_map(|s| s.exts.iter().map(|(e, _)| *e)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_and_match() {
        let dir = std::env::temp_dir().join(format!("anyconsole-cores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mgba_libretro.dll"), b"").unwrap();
        std::fs::write(dir.join("stella_libretro.dll"), b"").unwrap();
        let cores = scan(&[dir.join("nao-existe"), dir.clone()], &[]);
        assert_eq!(cores.iter().map(|c| c.name).collect::<Vec<_>>(), ["mGBA", "Stella"]);

        let (core, console) = match_core(&cores, Path::new(r"C:\jogos\Pokémon.GBC")).unwrap();
        assert_eq!((core.name, console), ("mGBA", "gbc"));
        assert_eq!(match_core(&cores, Path::new("pitfall.a26")).unwrap().1, "a2600");
        assert!(match_core(&cores, Path::new("sonic.md")).is_none(), "BlastEm is not installed");
        assert_eq!(extensions(&cores), ["a26", "gb", "gba", "gbc"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn external_emulators_are_found_and_sniffed() {
        let dir = std::env::temp_dir().join(format!("anyconsole-emus-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Cemu 2.6")).unwrap();
        std::fs::create_dir_all(dir.join("rpcs3")).unwrap();
        std::fs::write(dir.join("Cemu 2.6").join("Cemu.exe"), b"").unwrap();
        std::fs::write(dir.join("rpcs3").join("rpcs3.exe"), b"").unwrap();
        std::fs::write(dir.join("shadPS4.exe"), b"").unwrap();
        // A DLL with an emulator's name doesn't count: the emulator is the .exe.
        std::fs::write(dir.join("xemu.dll"), b"").unwrap();
        let cores = scan(&[dir.clone()], &[dir.clone()]);
        assert_eq!(cores.iter().map(|c| c.name).collect::<Vec<_>>(), ["Cemu", "RPCS3", "shadPS4"]);
        assert_eq!(cores[0].path, dir.join("Cemu 2.6").join("Cemu.exe"));
        assert_eq!(match_core(&cores, Path::new("zelda.wua")).map(|(c, k)| (c.name, k)), Some(("Cemu", "wiiu")));

        let (ps3, ps4) = (dir.join("EBOOT.BIN"), dir.join("eboot.bin"));
        let mut elf = vec![0u8; 0x40];
        elf[..4].copy_from_slice(b"\x7fELF");
        elf[0x12] = 0x3E;
        std::fs::create_dir_all(dir.join("ps4")).unwrap();
        let ps4 = dir.join("ps4").join(ps4.file_name().unwrap());
        std::fs::write(&ps3, b"SCE\0\0\0\0\x03\0\0\0\0\0\0\0\0\0\0\0\0").unwrap();
        std::fs::write(&ps4, &elf).unwrap();
        assert_eq!(match_core(&cores, &ps3).map(|(c, k)| (c.name, k)), Some(("RPCS3", "ps3")));
        assert_eq!(match_core(&cores, &ps4).map(|(c, k)| (c.name, k)), Some(("shadPS4", "ps4")));
        std::fs::remove_dir_all(&dir).unwrap();

        for spec in CORES.iter().filter(|s| launch_args(s.file).is_some()) {
            assert!(launch_args(spec.file).unwrap().contains(&"{game}"), "{} without {{game}}", spec.name);
        }
    }

    #[test]
    fn external_command_puts_the_game_in_place() {
        // `cmd /c exit <game>`: the "game" becomes the exit code.
        let cmd = std::path::PathBuf::from(std::env::var_os("ComSpec").unwrap());
        let status = external_command(&cmd, &["/c", "exit", "{game}"], Path::new("7")).status().unwrap();
        assert_eq!(status.code(), Some(7));
    }

    /// XDVDFS volume at `base`: the header in sector 32, the root folder in
    /// sector 0x22 naming `exe`.
    fn xdvdfs(base: usize, exe: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; base + 0x12000];
        d[base + 0x10000..base + 0x10014].copy_from_slice(XBOX_MEDIA);
        d[base + 0x10014..base + 0x10018].copy_from_slice(&0x22u32.to_le_bytes());
        d[base + 0x10018..base + 0x1001C].copy_from_slice(&2048u32.to_le_bytes());
        d[base + 0x11000 + 14..base + 0x11000 + 14 + exe.len()].copy_from_slice(exe);
        d
    }

    #[test]
    fn xbox_and_ps3_isos_go_by_content() {
        assert_eq!(sniff_with("iso", mem(xdvdfs(0, b"default.xbe"))), Some("xbox"));
        assert_eq!(sniff_with("iso", mem(xdvdfs(0, b"default.xex"))), Some("x360"));
        assert_eq!(sniff_with("iso", mem(xdvdfs(0x208_0000, b"other.bin"))), Some("x360"));
        assert_eq!(sniff_with("iso", mem(xdvdfs(0, b"readme.txt"))), None);
        assert_eq!(sniff_with("pkg", mem(b"\x7fPKG\x80\0\0\x01".to_vec())), Some("ps3"));
        assert_eq!(sniff_with("pkg", mem(b"\x7fPKG\x80\0\0\x02".to_vec())), Some("vita"));
        let mut ps3 = vec![0u8; 0x9000];
        ps3[0x800..0x80C].copy_from_slice(b"PlayStation3");
        assert_eq!(sniff_with("iso", mem(ps3)), Some("ps3"));
        assert_eq!(sniff_with("bin", mem(vec![0u8; 0x40])), None);
    }

    #[test]
    fn exe_goes_by_header() {
        let dir = std::env::temp_dir().join(format!("anyconsole-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pcsx_rearmed_libretro.dll"), b"").unwrap();
        std::fs::write(dir.join("dosbox_pure_libretro.dll"), b"").unwrap();
        let cores = scan(std::slice::from_ref(&dir), &[]);
        let (psx, dos)= (dir.join("demo.exe"), dir.join("JOGO.EXE"));
        std::fs::write(&psx, b"PS-X EXE\0\0\0\0").unwrap();
        std::fs::write(&dos, b"MZ\x90\0\x03\0\0\0").unwrap();
        assert_eq!(match_core(&cores, &psx).map(|(c, k)| (c.name, k)), Some(("PCSX ReARMed", "psx")));
        assert_eq!(match_core(&cores, &dos).map(|(c, k)| (c.name, k)), Some(("DOSBox Pure", "dos")));
        assert_eq!(candidates(&cores, &dos).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn iso_and_pbp_go_by_content() {
        let at = |data: Vec<(u64, &'static [u8])>| {
            move |off: u64, n: usize| {
                data.iter().find(|(o, _)| *o == off).map(|(_, b)| {
                    let mut v = b.to_vec();
                    v.resize(n, 0);
                    v
                })
            }
        };
        assert_eq!(sniff_with("iso", at(vec![(0x8008, b"PSP GAME   ")])), Some("psp"));
        assert_eq!(sniff_with("iso", at(vec![(0x8008, b"PLAYSTATION")])), Some("psx"));
        assert_eq!(sniff_with("iso", at(vec![(0x8008, b"WIN32      ")])), None);
        let mut pbp = [0u8; 0x28];
        pbp[..4].copy_from_slice(b"\0PBP");
        pbp[0x24..].copy_from_slice(&0x1000u32.to_le_bytes());
        let pbp: &'static [u8] = Box::leak(Box::new(pbp));
        assert_eq!(sniff_with("pbp", at(vec![(0, pbp), (0x1000, b"PSISOIMG0000")])), Some("psx"));
        assert_eq!(sniff_with("pbp", at(vec![(0, pbp), (0x1000, b"\0\0\0\0")])), Some("psp"));
        assert_eq!(sniff_with("pbp", at(vec![(0, b"nada")])), None);
    }

    /// Reader of an in-memory file, like `sniff` does with the disk.
    fn mem(data: Vec<u8>) -> impl FnMut(u64, usize) -> Option<Vec<u8>> {
        move |off, n| data.get(off as usize..off as usize + n).map(<[u8]>::to_vec)
    }

    /// Minimal ISO 9660: "PLAYSTATION" and a SYSTEM.CNF in the root.
    fn ps_iso(cnf: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 22 * 2048];
        d[0x8008..0x8013].copy_from_slice(b"PLAYSTATION");
        let root = 0x8000 + 156;
        d[root + 2..root + 6].copy_from_slice(&20u32.to_le_bytes());
        d[root + 10..root + 14].copy_from_slice(&2048u32.to_le_bytes());
        let rec = 20 * 2048;
        d[rec] = 33 + 12;
        d[rec + 2..rec + 6].copy_from_slice(&21u32.to_le_bytes());
        d[rec + 10..rec + 14].copy_from_slice(&(cnf.len() as u32).to_le_bytes());
        d[rec + 32] = 12;
        d[rec + 33..rec + 45].copy_from_slice(b"SYSTEM.CNF;1");
        d[21 * 2048..21 * 2048 + cnf.len()].copy_from_slice(cnf);
        d
    }

    fn zip(names: &[&str]) -> Vec<u8> {
        let mut d = Vec::new();
        for n in names {
            let mut h = vec![0u8; 30];
            h[..4].copy_from_slice(b"PK\x03\x04");
            h[18..22].copy_from_slice(&3u32.to_le_bytes());
            h[26..28].copy_from_slice(&(n.len() as u16).to_le_bytes());
            d.extend(h);
            d.extend(n.as_bytes());
            d.extend(b"abc");
        }
        d.extend(b"PK\x01\x02");
        d.extend([0u8; 26]);
        d
    }

    #[test]
    fn disc_elf_and_zip_go_by_content() {
        assert_eq!(sniff_with("iso", mem(ps_iso(br"BOOT2 = cdrom0:\SLUS_200.62;1"))), Some("ps2"));
        assert_eq!(sniff_with("iso", mem(ps_iso(br"BOOT = cdrom:\SCUS_944.26;1"))), Some("psx"));
        let mut gc = vec![0u8; 0x9000];
        gc[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        assert_eq!(sniff_with("iso", mem(gc)), Some("gc"));
        let mut wii = vec![0u8; 0x9000];
        wii[0x18..0x1C].copy_from_slice(&[0x5D, 0x1C, 0x9E, 0xA3]);
        assert_eq!(sniff_with("iso", mem(wii)), Some("wii"));

        let mut elf = vec![0u8; 0x28];
        elf[..4].copy_from_slice(b"\x7fELF");
        elf[5] = 2;
        elf[0x13] = 0x14;
        assert_eq!(sniff_with("elf", mem(elf.clone())), Some("gc"));
        elf[5] = 1;
        elf[0x12] = 8;
        elf[0x13] = 0;
        assert_eq!(sniff_with("elf", mem(elf.clone())), Some("psp"));
        elf[0x26] = 0x92;
        assert_eq!(sniff_with("elf", mem(elf)), Some("ps2"));

        assert_eq!(sniff_with("zip", mem(zip(&["KEEN/", "KEEN/KEEN4E.EXE"]))), Some("dos"));
        assert_eq!(sniff_with("zip", mem(zip(&["136034.101", "136034.102"]))), Some("arcade"));
        assert_eq!(sniff_with("zip", mem(b"nada de zip aqui, so texto pra completar trinta".to_vec())), None);
    }

    #[test]
    fn saturn_cue_goes_by_first_track() {
        let dir = std::env::temp_dir().join(format!("anyconsole-cue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut raw = vec![0u8; 64];
        raw[16..31].copy_from_slice(b"SEGA SEGASATURN");
        std::fs::write(dir.join("Jogo (Track 1).bin"), &raw).unwrap();
        std::fs::write(dir.join("jogo.cue"), "FILE \"Jogo (Track 1).bin\" BINARY\r\n  TRACK 01 MODE1/2352\r\n").unwrap();
        std::fs::write(dir.join("ps1.bin"), [0u8; 64]).unwrap();
        std::fs::write(dir.join("ps1.cue"), "FILE ps1.bin BINARY\n").unwrap();
        assert_eq!(sniff(&dir.join("jogo.cue")), Some("saturn"));
        assert_eq!(sniff(&dir.join("ps1.cue")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A Mega Drive cartridge: `system` at 0x100, `title` at 0x120 and 0x150, `kind` at 0x180.
    fn mega_drive(system: &[u8], title: &[u8], kind: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x400];
        d[0x100..0x100 + system.len()].copy_from_slice(system);
        d[0x120..0x120 + title.len()].copy_from_slice(title);
        d[0x150..0x150 + title.len()].copy_from_slice(title);
        d[0x180..0x180 + kind.len()].copy_from_slice(kind);
        d
    }

    /// A Master System/Game Gear cartridge: "TMR SEGA" at `at`, `region` in the last byte's high 4 bits.
    fn tmr_sega(region: u8, at: usize, size: usize) -> Vec<u8> {
        let mut d = vec![0u8; size];
        d[at..at + 8].copy_from_slice(b"TMR SEGA");
        d[at + 15] = (region << 4) | 0x0C;
        d
    }

    #[test]
    fn sega_bins_go_by_header() {
        for system in [&b"SEGA MEGA DRIVE "[..], b"SEGA GENESIS    ", b"SEGA_MEGA_DRIVE ", b" SEGA MEGA DRIVE"] {
            assert_eq!(sniff_with("bin", mem(mega_drive(system, b"SONIC", b"GM"))), Some("md"), "{system:?}");
        }
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA PICO       ", b"PICO", b"GM"))), None);
        // Boot ROMs: the Mega CD BIOS has a Mega Drive header too.
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA GENESIS    ", b"BOOT ROM VERSION 1.10", b"BR"))), None);
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA MEGA DRIVE ", b"CD2 BIOS", b"BR"))), None);
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA MEGA DRIVE ", b"CD2 Boot Rom", b"  "))), None);
        // 32X games.
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA 32X        ", b"KNUCKLES", b"GM"))), None);
        let mut mars = mega_drive(b"SEGA GENESIS    ", b"DOOM", b"GM");
        mars[0x3C0..0x3CF].copy_from_slice(b"MARS CHECK MODE");
        assert_eq!(sniff_with("bin", mem(mars)), None);

        assert_eq!(sniff_with("bin", mem(tmr_sega(4, 0x7FF0, 0x8000))), Some("sms"));
        assert_eq!(sniff_with("bin", mem(tmr_sega(3, 0x1FF0, 0x2000))), Some("sms"));
        assert_eq!(sniff_with("bin", mem(tmr_sega(6, 0x7FF0, 0x8000))), Some("gg"));
        assert_eq!(sniff_with("bin", mem(tmr_sega(7, 0x3FF0, 0x4000))), Some("gg"));
        assert_eq!(sniff_with("bin", mem(tmr_sega(0, 0x7FF0, 0x8000))), None);

        // No header (an Atari 2600 dump), or too short for one.
        assert_eq!(sniff_with("bin", mem(vec![0x4C; 4096])), None);
        assert_eq!(sniff_with("bin", mem(mega_drive(b"SEGA MEGA DRIVE ", b"SONIC", b"GM")[..0x180].to_vec())), None);
        assert_eq!(sniff_with("bin", mem(tmr_sega(4, 0x7FF0, 0x8000)[..0x7FF8].to_vec())), None);
        assert_eq!(sniff_with("bin", mem(Vec::new())), None);
    }

    #[test]
    fn a_bin_goes_to_the_mega_drive_core_only_by_content() {
        let dir = std::env::temp_dir().join(format!("anyconsole-sega-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("blastem_libretro.dll"), b"").unwrap();
        std::fs::write(dir.join("gearsystem_libretro.dll"), b"").unwrap();
        let cores = scan(std::slice::from_ref(&dir), &[]);
        let (sonic, alex, pitfall) = (dir.join("Sonic.bin"), dir.join("Alex Kidd.bin"), dir.join("pitfall.bin"));
        std::fs::write(&sonic, mega_drive(b"SEGA GENESIS    ", b"SONIC", b"GM")).unwrap();
        std::fs::write(&alex, tmr_sega(4, 0x7FF0, 0x8000)).unwrap();
        std::fs::write(&pitfall, [0u8; 4096]).unwrap();
        assert_eq!(match_core(&cores, &sonic).map(|(c, k)| (c.name, k)), Some(("BlastEm", "md")));
        assert_eq!(match_core(&cores, &alex).map(|(c, k)| (c.name, k)), Some(("Gearsystem", "sms")));
        assert!(match_core(&cores, &pitfall).is_none());
        assert_eq!(candidates(&cores, &sonic).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_console_of_a_core_has_a_name() {
        for spec in CORES {
            for (_, id) in spec.exts {
                assert_ne!(console(id).short, "?", "{id}");
            }
        }
    }
}
