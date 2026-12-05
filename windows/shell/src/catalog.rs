//! Consoles e cores. No Android cada core é um app que declara console e
//! extensões no manifesto; no Windows o core é uma DLL libretro numa pasta, e
//! o shell sabe o que cada uma abre por esta tabela.

use std::path::{Path, PathBuf};

/// Nome de exibição de um console (o mesmo `Consoles.kt` do Android).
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
    ConsoleInfo { id: "dos", short: "DOS", full: "DOS" },
    ConsoleInfo { id: "psp", short: "PSP", full: "PSP" },
    ConsoleInfo { id: "dc", short: "DC", full: "Dreamcast" },
    ConsoleInfo { id: "n64", short: "N64", full: "Nintendo 64" },
];

pub fn console(id: &str) -> ConsoleInfo {
    CONSOLES
        .iter()
        .find(|c| c.id == id)
        .map(|c| ConsoleInfo { id: c.id, short: c.short, full: c.full })
        .unwrap_or(ConsoleInfo { id: "?", short: "?", full: "Outro" })
}

/// O que uma DLL de core abre. `exts` com o console de cada extensão (um
/// core pode emular mais de um console, como o mGBA).
pub struct CoreSpec {
    /// Nome do arquivo sem `.dll`.
    pub file: &'static str,
    pub name: &'static str,
    pub exts: &'static [(&'static str, &'static str)],
    /// Opções libretro que mandamos antes do `load` (as mesmas do
    /// `defaultOptions` do plugin Android). Ex.: o filtro NTSC do Nestopia,
    /// que vem ligado no core e borra a imagem.
    pub options: &'static [(&'static str, &'static str)],
}

const NONE: &[(&str, &str)] = &[];

/// Cores conhecidos. Os mesmos do Android, compilados pro Windows (o mGBA
/// por `windows/cores/mgba`) ou a DLL do buildbot do libretro. Na ordem de
/// preferência: com dois cores pro mesmo console, o primeiro instalado abre o
/// jogo (o usuário troca nos detalhes ou no menu do jogo).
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
        exts: &[("sms", "sms"), ("gg", "gg"), ("sg", "sms")],
        options: NONE,
    },
    CoreSpec { file: "stella_libretro", name: "Stella", exts: &[("a26", "a2600")], options: NONE },
    CoreSpec { file: "blastem_libretro", name: "BlastEm", exts: &[("md", "md"), ("gen", "md"), ("smd", "md")], options: NONE },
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
    // Com OpenGL: no Windows o corehost cria o contexto (WGL).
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
];

/// Um core instalado (a DLL existe).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    pub file: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
}

/// Procura as DLLs conhecidas nas pastas, na ordem (a primeira ganha).
pub fn scan(dirs: &[PathBuf]) -> Vec<Core> {
    CORES
        .iter()
        .filter_map(|spec| {
            dirs.iter()
                .map(|d| d.join(format!("{}.dll", spec.file)))
                .find(|p| p.is_file())
                .map(|path| Core { file: spec.file, name: spec.name, path })
        })
        .collect()
}

pub fn spec(file: &str) -> Option<&'static CoreSpec> {
    CORES.iter().find(|s| s.file == file)
}

pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Console de um arquivo cuja extensão serve a mais de um console, pelo
/// conteúdo (ver [`sniff_with`]). Outras extensões dão `None`.
fn sniff(path: &Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let ext = extension(path);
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

/// Extensões que mais de um console usa.
const AMBIGUOUS: &[&str] = &["exe", "iso", "pbp"];

/// O mesmo `CoreMatch.sniff` do Android, com `read(offset, n)` lendo o
/// arquivo:
/// - `.exe`: "PS-X EXE" é PlayStation, "MZ" é DOS;
/// - `.iso`: o identificador de sistema do volume ISO 9660 (byte 0x8008) é
///   "PSP GAME" no PSP e "PLAYSTATION" no PS1;
/// - `.pbp` (EBOOT): o `DATA.PSAR` de um jogo de PS1 convertido começa com
///   "PSISOIMG" ou "PSTITLEIMG"; sem isso é de PSP.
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
        "iso" => {
            let id = read(0x8008, 11)?;
            if id.starts_with(b"PSP GAME") {
                Some("psp")
            } else if id == b"PLAYSTATION" {
                Some("psx")
            } else {
                None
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

/// Se o core abre `path`, com qual console.
fn opens(spec: &CoreSpec, ext: &str, sniffed: Option<&str>) -> Option<&'static str> {
    spec.exts.iter().find(|(e, c)| *e == ext && sniffed.is_none_or(|s| s == *c)).map(|(_, c)| *c)
}

/// Core e console pra abrir `path`, entre os instalados.
pub fn match_core<'a>(cores: &'a [Core], path: &Path) -> Option<(&'a Core, &'static str)> {
    let ext = extension(path);
    let sniffed = sniff(path);
    cores.iter().find_map(|c| opens(spec(c.file)?, &ext, sniffed).map(|console| (c, console)))
}

/// Todos os cores instalados que abrem `path` (pra escolher ou trocar).
pub fn candidates<'a>(cores: &'a [Core], path: &Path) -> Vec<&'a Core> {
    let ext = extension(path);
    let sniffed = sniff(path);
    cores.iter().filter(|c| spec(c.file).is_some_and(|s| opens(s, &ext, sniffed).is_some())).collect()
}

/// Extensões que os cores instalados abrem (pro estado vazio e o seletor).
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
        let cores = scan(&[dir.join("nao-existe"), dir.clone()]);
        assert_eq!(cores.iter().map(|c| c.name).collect::<Vec<_>>(), ["mGBA", "Stella"]);

        let (core, console) = match_core(&cores, Path::new(r"C:\jogos\Pokémon.GBC")).unwrap();
        assert_eq!((core.name, console), ("mGBA", "gbc"));
        assert_eq!(match_core(&cores, Path::new("pitfall.a26")).unwrap().1, "a2600");
        assert!(match_core(&cores, Path::new("sonic.md")).is_none(), "BlastEm não está instalado");
        assert_eq!(extensions(&cores), ["a26", "gb", "gba", "gbc"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn exe_goes_by_header() {
        let dir = std::env::temp_dir().join(format!("anyconsole-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pcsx_rearmed_libretro.dll"), b"").unwrap();
        std::fs::write(dir.join("dosbox_pure_libretro.dll"), b"").unwrap();
        let cores = scan(std::slice::from_ref(&dir));
        let (psx, dos) = (dir.join("demo.exe"), dir.join("JOGO.EXE"));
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

    #[test]
    fn every_console_of_a_core_has_a_name() {
        for spec in CORES {
            for (_, id) in spec.exts {
                assert_ne!(console(id).short, "?", "{id}");
            }
        }
    }
}
