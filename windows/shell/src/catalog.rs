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
}

/// Cores conhecidos. Os mesmos do Android, compilados pro Windows (o mGBA
/// por `windows/cores/mgba`) ou a DLL do buildbot do libretro.
pub const CORES: &[CoreSpec] = &[
    CoreSpec { file: "mgba_libretro", name: "mGBA", exts: &[("gba", "gba"), ("gb", "gb"), ("gbc", "gbc")] },
    CoreSpec {
        file: "fceumm_libretro",
        name: "FCEUmm",
        exts: &[("nes", "nes"), ("fds", "nes"), ("unf", "nes"), ("unif", "nes")],
    },
    CoreSpec { file: "bsnes_libretro", name: "bsnes", exts: &[("sfc", "snes"), ("smc", "snes")] },
    CoreSpec {
        file: "pcsx_rearmed_libretro",
        name: "PCSX ReARMed",
        exts: &[("cue", "psx"), ("m3u", "psx"), ("chd", "psx"), ("pbp", "psx"), ("iso", "psx"), ("img", "psx"), ("exe", "psx")],
    },
    CoreSpec {
        file: "mednafen_pce_fast_libretro",
        name: "Beetle PCE Fast",
        exts: &[("pce", "pce"), ("sgx", "pce")],
    },
    CoreSpec {
        file: "gearsystem_libretro",
        name: "Gearsystem",
        exts: &[("sms", "sms"), ("gg", "gg"), ("sg", "sms")],
    },
    CoreSpec { file: "stella_libretro", name: "Stella", exts: &[("a26", "a2600")] },
    CoreSpec { file: "blastem_libretro", name: "BlastEm", exts: &[("md", "md"), ("gen", "md"), ("smd", "md")] },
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

fn spec(file: &str) -> Option<&'static CoreSpec> {
    CORES.iter().find(|s| s.file == file)
}

pub fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

/// Core e console pra abrir `path`, entre os instalados.
pub fn match_core<'a>(cores: &'a [Core], path: &Path) -> Option<(&'a Core, &'static str)> {
    let ext = extension(path);
    cores.iter().find_map(|c| {
        let spec = spec(c.file)?;
        spec.exts.iter().find(|(e, _)| *e == ext).map(|(_, console)| (c, *console))
    })
}

/// Todos os cores instalados que abrem `path` (pra escolher ou trocar).
pub fn candidates<'a>(cores: &'a [Core], path: &Path) -> Vec<&'a Core> {
    let ext = extension(path);
    cores.iter().filter(|c| spec(c.file).is_some_and(|s| s.exts.iter().any(|(e, _)| *e == ext))).collect()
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
    fn every_console_of_a_core_has_a_name() {
        for spec in CORES {
            for (_, id) in spec.exts {
                assert_ne!(console(id).short, "?", "{id}");
            }
        }
    }
}
