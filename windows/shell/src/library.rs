//! Jogos adicionados pelo usuário, guardados em JSON
//! (`%APPDATA%\AnyConsole\library.json`). No Windows o jogo é só um caminho:
//! o corehost abre o arquivo direto, e um `.cue` acha as trilhas na pasta.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub path: PathBuf,
    pub title: String,
    pub console: String,
    /// Arquivo do core (sem `.dll`) escolhido quando o jogo entrou.
    pub core: String,
    pub added_at: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Título a partir do nome do arquivo: sem extensão e sem as marcações entre
/// parênteses/colchetes que os dumps costumam ter ("(USA)", "[!]").
pub fn title_of(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = String::new();
    let mut depth = 0i32;
    for c in stem.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(if c == '_' { ' ' } else { c }),
            _ => {}
        }
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { stem } else { t }
}

/// Resultado de tentar adicionar um arquivo.
#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    New,
    AlreadyThere,
    /// Nenhum core instalado abre essa extensão.
    NoCore(String),
}

impl Library {
    pub fn load(path: &Path) -> Library {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Grava de forma atômica (arquivo temporário + rename).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    pub fn add(&mut self, cores: &[catalog::Core], file: &Path) -> Added {
        if self.games.iter().any(|g| g.path == file) {
            return Added::AlreadyThere;
        }
        let Some((core, console)) = catalog::match_core(cores, file) else {
            return Added::NoCore(catalog::extension(file));
        };
        self.games.push(Game {
            path: file.to_path_buf(),
            title: title_of(file),
            console: console.to_string(),
            core: core.file.to_string(),
            added_at: now(),
            last_played: None,
        });
        Added::New
    }

    pub fn remove(&mut self, path: &Path) {
        self.games.retain(|g| g.path != path);
    }

    pub fn played(&mut self, path: &Path) {
        if let Some(g) = self.games.iter_mut().find(|g| g.path == path) {
            g.last_played = Some(now());
        }
    }

    /// Jogados por último primeiro (só os que já foram jogados).
    pub fn recent(&self, max: usize) -> Vec<&Game> {
        let mut v: Vec<&Game> = self.games.iter().filter(|g| g.last_played.is_some()).collect();
        v.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        v.truncate(max);
        v
    }

    /// Uma fileira por console, em ordem alfabética do nome; jogos por título.
    pub fn by_console(&self) -> Vec<(String, Vec<&Game>)> {
        let mut rows: Vec<(String, Vec<&Game>)> = Vec::new();
        for g in &self.games {
            match rows.iter_mut().find(|(c, _)| *c == g.console) {
                Some((_, v)) => v.push(g),
                None => rows.push((g.console.clone(), vec![g])),
            }
        }
        rows.sort_by_key(|(c, _)| catalog::console(c).full.to_lowercase());
        for (_, v) in &mut rows {
            v.sort_by_key(|g| g.title.to_lowercase());
        }
        rows
    }

    /// O jogo do destaque quando nada está em foco: o último jogado, ou o
    /// último adicionado.
    pub fn featured(&self) -> Option<&Game> {
        self.recent(1).first().copied().or_else(|| self.games.iter().max_by_key(|g| g.added_at))
    }
}

/// Id curto e estável de um caminho (FNV-1a em hex), pra nomes de arquivo.
pub fn path_id(path: &Path) -> String {
    let h = path.to_string_lossy().to_lowercase().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{:08x}", h as u32)
}

/// "agora", "há 5 min", "ontem"... pro overline do destaque.
pub fn played_ago(last: Option<u64>, now: u64) -> String {
    let Some(t) = last else { return "nunca jogado".into() };
    let s = now.saturating_sub(t);
    match s {
        0..60 => "jogado agora".into(),
        60..3600 => format!("jogado há {} min", s / 60),
        3600..86_400 => format!("jogado há {} h", s / 3600),
        86_400..172_800 => "jogado ontem".into(),
        _ => format!("jogado há {} dias", s / 86_400),
    }
}

/// Extensões que uma pasta não traz como jogo: programas de DOS (uma pasta
/// de jogo de DOS tem vários .exe, e o jogo é um deles) e executáveis
/// internos de PSP/PS3. Esses entram um por um, pelo seletor de arquivo.
const NOT_FROM_FOLDERS: &[&str] = &["exe", "com", "bat", "conf", "elf", "prx", "self"];
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 50_000;

/// Jogos em `dir` e nas subpastas que algum core instalado abre. Fica de fora
/// o que outro arquivo já traz: as trilhas de um `.cue` ou `.gdi`, os discos
/// de um `.m3u`, o `.img`/`.sub` de um `.ccd`. Pastas ocultas (".") e links
/// não são seguidos.
pub fn games_in(dir: &Path, cores: &[catalog::Core]) -> Vec<PathBuf> {
    let exts = catalog::extensions(cores);
    let mut walk = Walk { exts, cores, budget: MAX_ENTRIES, inside: HashSet::new(), found: Vec::new() };
    walk.dir(dir, 0);
    let Walk { inside, mut found, .. } = walk;
    // Um .m3u pode vir depois dos discos na mesma pasta: filtra de novo no fim.
    found.retain(|f| !inside.contains(&key(f)));
    found.sort();
    found
}

struct Walk<'a> {
    exts: Vec<&'static str>,
    cores: &'a [catalog::Core],
    budget: usize,
    /// Arquivos que outro arquivo traz (chave de [`key`]).
    inside: HashSet<String>,
    found: Vec<PathBuf>,
}

impl Walk<'_> {
    fn dir(&mut self, dir: &Path, depth: usize) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let (mut files, mut subdirs) = (Vec::new(), Vec::new());
        for e in entries.flatten() {
            if self.budget == 0 {
                return;
            }
            self.budget -= 1;
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => subdirs.push(e.path()),
                Ok(t) if t.is_file() => files.push(e.path()),
                _ => {}
            }
        }
        files.sort();
        for f in &files {
            self.inside.extend(referenced(f).into_iter().map(|p| key(&p)));
        }
        for f in files {
            let ext = catalog::extension(&f);
            if !self.exts.contains(&ext.as_str()) || NOT_FROM_FOLDERS.contains(&ext.as_str()) || self.inside.contains(&key(&f)) {
                continue;
            }
            // .bin solto só se o conteúdo disser o console (EBOOT.BIN de PS3 ou
            // PS4); senão é trilha sem .cue ou BIOS.
            if ext == "bin" && catalog::sniff(&f).is_none() {
                continue;
            }
            if catalog::match_core(self.cores, &f).is_some() {
                self.found.push(f);
            }
        }
        if depth < MAX_DEPTH {
            subdirs.sort();
            for d in subdirs {
                self.dir(&d, depth + 1);
            }
        }
    }
}

/// Caminho comparável: o Windows não diferencia maiúsculas nem barras.
fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('/', "\\")
}

/// Arquivos que `f` traz junto (trilhas, discos), já com a pasta de `f`.
fn referenced(f: &Path) -> Vec<PathBuf> {
    let ext = catalog::extension(f);
    let Some(dir) = f.parent() else { return Vec::new() };
    if ext == "ccd" {
        let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        return vec![dir.join(format!("{stem}.img")), dir.join(format!("{stem}.sub"))];
    }
    if !matches!(ext.as_str(), "cue" | "gdi" | "m3u") || std::fs::metadata(f).map_or(true, |m| m.len() > 1 << 20) {
        return Vec::new();
    }
    let Ok(text) = std::fs::read(f) else { return Vec::new() };
    String::from_utf8_lossy(&text).lines().filter_map(|l| referenced_name(&ext, l.trim())).map(|n| dir.join(n)).collect()
}

/// O arquivo citado numa linha de `.cue` (`FILE "x.bin" BINARY`), `.gdi`
/// (`1 0 4 2352 "x.bin" 0`, o 5º campo) ou `.m3u` (a linha toda).
fn referenced_name(ext: &str, line: &str) -> Option<String> {
    let name = match ext {
        "cue" => {
            if !line.get(..5)?.eq_ignore_ascii_case("FILE ") {
                return None;
            }
            fields(&line[5..]).into_iter().next()?
        }
        "gdi" => fields(line).into_iter().nth(4)?,
        _ if line.is_empty() || line.starts_with('#') => return None,
        _ => line.to_string(),
    };
    (!name.is_empty() && !name.split(['/', '\\']).any(|p| p == "..")).then_some(name)
}

/// Campos separados por espaço, com aspas juntando um campo com espaços.
fn fields(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    for c in s.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cores() -> Vec<catalog::Core> {
        vec![
            catalog::Core { file: "mgba_libretro", name: "mGBA", path: "mgba_libretro.dll".into() },
            catalog::Core { file: "stella_libretro", name: "Stella", path: "stella_libretro.dll".into() },
        ]
    }

    #[test]
    fn titles_drop_dump_tags() {
        assert_eq!(title_of(Path::new(r"C:\r\Pitfall! (USA) [!].a26")), "Pitfall!");
        assert_eq!(title_of(Path::new("night_courier.gba")), "night courier");
        assert_eq!(title_of(Path::new("(só tag).gba")), "(só tag)");
    }

    #[test]
    fn add_rows_recent_and_round_trip() {
        let mut lib = Library::default();
        assert_eq!(lib.add(&cores(), Path::new("b.gba")), Added::New);
        assert_eq!(lib.add(&cores(), Path::new("a.gb")), Added::New);
        assert_eq!(lib.add(&cores(), Path::new("z.a26")), Added::New);
        assert_eq!(lib.add(&cores(), Path::new("a.gb")), Added::AlreadyThere);
        assert_eq!(lib.add(&cores(), Path::new("s.md")), Added::NoCore("md".into()));

        let rows: Vec<_> = lib.by_console().into_iter().map(|(c, g)| (c, g.len())).collect();
        // Atari 2600, Game Boy, Game Boy Advance.
        assert_eq!(rows, [("a2600".into(), 1), ("gb".into(), 1), ("gba".into(), 1)]);

        assert!(lib.recent(5).is_empty());
        lib.games[2].last_played = Some(10);
        lib.games[0].last_played = Some(20);
        assert_eq!(lib.recent(5).iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["b", "z"]);
        assert_eq!(lib.featured().unwrap().title, "b");

        let file = std::env::temp_dir().join(format!("anyconsole-lib-{}.json", std::process::id()));
        lib.save(&file).unwrap();
        let back = Library::load(&file);
        assert_eq!(back.games, lib.games);
        std::fs::remove_file(&file).unwrap();
        assert!(Library::load(&file).games.is_empty(), "sem arquivo: biblioteca vazia");
    }

    #[test]
    fn ago() {
        assert_eq!(played_ago(Some(100), 130), "jogado agora");
        assert_eq!(played_ago(Some(0), 7200), "jogado há 2 h");
        assert_eq!(played_ago(Some(0), 90_000), "jogado ontem");
        assert_eq!(played_ago(None, 5), "nunca jogado");
    }

    #[test]
    fn folder_scan_skips_tracks_and_junk() {
        let dir = std::env::temp_dir().join(format!("anyconsole-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["GBA", "PS1/Jogo", "PS1/Duplo", ".oculta", "DOS"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let put = |name: &str, data: &[u8]| std::fs::write(dir.join(name), data).unwrap();
        put("GBA/a.gba", b"");
        put("GBA/leia.txt", b"");
        put(".oculta/b.gba", b"");
        put("solta.a26", b"");
        put("bios.bin", b"nada");
        put("DOS/JOGO.EXE", b"MZ");
        put("PS1/Jogo/Jogo.cue", b"FILE \"Jogo (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\nfile Jogo2.img binary\r\n");
        put("PS1/Jogo/Jogo (Track 1).bin", b"");
        put("PS1/Jogo/Jogo2.img", b"");
        put("PS1/Duplo/Duplo.m3u", b"#EXTM3U\nDuplo (Disc 1).cue\nDuplo (Disc 2).cue\n");
        put("PS1/Duplo/Duplo (Disc 1).cue", b"");
        put("PS1/Duplo/Duplo (Disc 2).cue", b"");
        put("PS1/Duplo/Outro.ccd", b"");
        put("PS1/Duplo/Outro.img", b"");

        let mut cs = cores();
        cs.push(catalog::Core { file: "swanstation_libretro", name: "SwanStation", path: "swanstation_libretro.dll".into() });
        cs.push(catalog::Core { file: "dosbox_pure_libretro", name: "DOSBox Pure", path: "dosbox_pure_libretro.dll".into() });
        cs.push(catalog::Core { file: "rpcs3", name: "RPCS3", path: "rpcs3.exe".into() });
        let found: Vec<String> = games_in(&dir, &cs)
            .iter()
            .map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(found, ["GBA/a.gba", "PS1/Duplo/Duplo.m3u", "PS1/Jogo/Jogo.cue", "solta.a26"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn referenced_names() {
        assert_eq!(referenced_name("cue", "FILE \"A B.bin\" BINARY").as_deref(), Some("A B.bin"));
        assert_eq!(referenced_name("cue", "TRACK 01 AUDIO"), None);
        assert_eq!(referenced_name("gdi", "3"), None);
        assert_eq!(referenced_name("gdi", "2 600 0 2352 \"track 02.raw\" 0").as_deref(), Some("track 02.raw"));
        assert_eq!(referenced_name("m3u", "#EXTM3U"), None);
        assert_eq!(referenced_name("m3u", "../fora.cue"), None);
        assert_eq!(referenced_name("cue", "FILÉ"), None);
    }
}
