//! Jogos adicionados pelo usuário, guardados em JSON
//! (`%APPDATA%\AnyConsole\library.json`). No Windows o jogo é só um caminho:
//! o corehost abre o arquivo direto, e um `.cue` acha as trilhas na pasta.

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
}
