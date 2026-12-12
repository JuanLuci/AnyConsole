//! Games added by the user, stored as JSON
//! (`%APPDATA%\AnyConsole\library.json`). On Windows a game is just a path:
//! the corehost opens the file directly, and a `.cue` finds its tracks in the folder.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::i18n::{Ago, Strings};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    pub path: PathBuf,
    pub title: String,
    pub console: String,
    /// Core file (without `.dll`) chosen when the game was added.
    pub core: String,
    pub added_at: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    /// Written only when set, so files from before favorites stay as they were.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Title from the file name: without the extension and without the tags in
/// parentheses/brackets that dumps usually have ("(USA)", "[!]").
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

/// Result of trying to add a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    New,
    AlreadyThere,
    /// No installed core opens this extension.
    NoCore(String),
}

impl Library {
    pub fn load(path: &Path) -> Library {
        std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Writes atomically (temporary file + rename).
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
            favorite: false,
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

    pub fn set_favorite(&mut self, path: &Path, on: bool) {
        if let Some(g) = self.games.iter_mut().find(|g| g.path == path) {
            g.favorite = on;
        }
    }

    /// Favorites by title, accents aside ("Água" with the A's, not after Z).
    pub fn favorites(&self) -> Vec<&Game> {
        let mut v: Vec<&Game> = self.games.iter().filter(|g| g.favorite).collect();
        v.sort_by_cached_key(|g| search_key(&g.title));
        v
    }

    /// Games with every word of `query` (see [`search_matches`]) in their
    /// title, file name or console's short name, as on Android ("gba night"),
    /// by title like [`Library::favorites`].
    pub fn search(&self, query: &str) -> Vec<&Game> {
        let mut v: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| {
                let file = g.path.file_name().map(|f| f.to_string_lossy()).unwrap_or_default();
                search_matches(query, &format!("{} {file} {}", g.title, catalog::console(&g.console).short))
            })
            .collect();
        v.sort_by_cached_key(|g| search_key(&g.title));
        v
    }

    /// Most recently played first (only the ones already played).
    pub fn recent(&self, max: usize) -> Vec<&Game> {
        let mut v: Vec<&Game> = self.games.iter().filter(|g| g.last_played.is_some()).collect();
        v.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        v.truncate(max);
        v
    }

    /// One row per console, in alphabetical order of name (consoles the
    /// catalog doesn't know, "Other", at the end); games by title.
    pub fn by_console(&self) -> Vec<(String, Vec<&Game>)> {
        let mut rows: Vec<(String, Vec<&Game>)> = Vec::new();
        for g in &self.games {
            match rows.iter_mut().find(|(c, _)| *c == g.console) {
                Some((_, v)) => v.push(g),
                None => rows.push((g.console.clone(), vec![g])),
            }
        }
        rows.sort_by_key(|(c, _)| {
            let info = catalog::console(c);
            (info.id == catalog::UNKNOWN_CONSOLE, info.full.to_lowercase())
        });
        for (_, v) in &mut rows {
            v.sort_by_cached_key(|g| search_key(&g.title));
        }
        rows
    }

    /// The hero game when nothing is focused: the last one played, or the
    /// last one added.
    pub fn featured(&self) -> Option<&Game> {
        self.recent(1).first().copied().or_else(|| self.games.iter().max_by_key(|g| g.added_at))
    }
}

/// Lowercase and without accents, for search: "Pokémon" and "POKEMON" both
/// become "pokemon".
pub fn search_key(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(unaccent).collect()
}

/// `text` has every word of `query`, ignoring case and accents. A blank query
/// matches nothing: the screen shows the usual rows then.
pub fn search_matches(query: &str, text: &str) -> bool {
    let (query, text) = (search_key(query), search_key(text));
    let mut words = query.split_whitespace().peekable();
    words.peek().is_some() && words.all(|w| text.contains(w))
}

/// The base letter of a lowercase Latin letter with a diacritic (Latin-1 and
/// Latin Extended-A); any other character as it is. Combining marks (a title
/// written decomposed) are dropped before, in [`search_key`].
fn unaccent(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        c => c,
    }
}

/// Short, stable id of a path (FNV-1a in hex), for file names.
pub fn path_id(path: &Path) -> String {
    let h = path.to_string_lossy().to_lowercase().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{:08x}", h as u32)
}

/// "played 5 min ago", "never played"... for the hero's overline.
pub fn played_ago(t: &Strings, last: Option<u64>, now: u64) -> String {
    match last {
        Some(at) => (t.played)(Ago::between(at, now)),
        None => t.never_played.into(),
    }
}

/// Extensions a folder doesn't bring in as games: DOS programs (a DOS game
/// folder has several .exe files, and the game is one of them) and internal
/// PSP/PS3 executables. Those are added one by one, through the file picker.
const NOT_FROM_FOLDERS: &[&str] = &["exe", "com", "bat", "conf", "elf", "prx", "self"];
const MAX_DEPTH: usize = 8;
const MAX_ENTRIES: usize = 50_000;

/// Games in `dir` and its subfolders that some installed core opens. Left out
/// is whatever another file already brings in: the tracks of a `.cue` or `.gdi`,
/// the discs of a `.m3u`, the `.img`/`.sub` of a `.ccd`. Hidden folders (".")
/// and links are not followed.
pub fn games_in(dir: &Path, cores: &[catalog::Core]) -> Vec<PathBuf> {
    let exts = catalog::extensions(cores);
    let mut walk = Walk { exts, cores, budget: MAX_ENTRIES, inside: HashSet::new(), found: Vec::new() };
    walk.dir(dir, 0);
    let Walk { inside, mut found, .. } = walk;
    // A .m3u can come after the discs in the same folder: filter again at the end.
    found.retain(|f| !inside.contains(&key(f)));
    found.sort();
    found
}

struct Walk<'a> {
    exts: Vec<&'static str>,
    cores: &'a [catalog::Core],
    budget: usize,
    /// Files that another file brings in (key from [`key`]).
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
            // A loose .bin only if its content tells the console (PS3 or PS4
            // EBOOT.BIN, a Sega cartridge); otherwise it's a track without a
            // .cue, or a BIOS.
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

/// Comparable path: Windows doesn't distinguish case or slash direction.
fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().replace('/', "\\")
}

/// Files that `f` brings along (tracks, discs), already with `f`'s folder.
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

/// The file named in a line of a `.cue` (`FILE "x.bin" BINARY`), `.gdi`
/// (`1 0 4 2352 "x.bin" 0`, the 5th field) or `.m3u` (the whole line).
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

/// Space-separated fields, with quotes grouping a field that has spaces.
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
        // A console the catalog doesn't know goes last (after PlayStation),
        // whatever "Other" is called in the interface's language.
        let with = |console: &str, path: &str| Game { console: console.into(), path: path.into(), ..lib.games[0].clone() };
        let odd = Library { games: vec![with("unknown", "odd.bin"), with("psx", "p.cue"), with("gba", "g.gba")] };
        let order: Vec<_> = odd.by_console().into_iter().map(|(c, _)| c).collect();
        assert_eq!(order, ["gba", "psx", "unknown"]);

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
    fn search_ignores_case_and_accents() {
        assert_eq!(search_key("Pokémon ÉDITION Ação"), "pokemon edition acao");
        // Decomposed (e + combining acute) like composed.
        assert_eq!(search_key("Poke\u{301}mon"), "pokemon");
        assert!(search_matches("pokemon", "Pokémon Crystal"));
        assert!(search_matches("POKÉMON", "pokemon crystal"));
        assert!(search_matches("cry  poke", "Pokémon Crystal"), "every word, in any order");
        assert!(!search_matches("pokemon gold", "Pokémon Crystal"));
        assert!(!search_matches("", "Pokémon Crystal"));
        assert!(!search_matches("   ", "Pokémon Crystal"));
        assert!(search_matches("são", "Sao Paulo Racer"));
        assert!(search_matches("lodz", "Łódź Drift"));
    }

    #[test]
    fn search_and_favorites_by_title() {
        let mut lib = Library::default();
        for f in ["Zelda Dreams.gba", "Água Viva.gb", "agua fresca.a26", "Outro.gba"] {
            assert_eq!(lib.add(&cores(), Path::new(f)), Added::New);
        }
        let titles = |v: Vec<&Game>| v.into_iter().map(|g| g.title.clone()).collect::<Vec<_>>();
        assert_eq!(titles(lib.search("AGUA")), ["agua fresca", "Água Viva"]);
        assert_eq!(titles(lib.search("viva água")), ["Água Viva"]);
        assert!(lib.search("").is_empty());
        // The file name and the console's short name count too.
        lib.games[3].title = "Something Else".into();
        assert_eq!(titles(lib.search("outro")), ["Something Else"], "nome do arquivo");
        assert_eq!(titles(lib.search("gba zelda")), ["Zelda Dreams"], "sigla do console");
        assert_eq!(titles(lib.search("gba")), ["Something Else", "Zelda Dreams"]);

        assert!(lib.favorites().is_empty());
        lib.set_favorite(Path::new("Zelda Dreams.gba"), true);
        lib.set_favorite(Path::new("Água Viva.gb"), true);
        assert_eq!(titles(lib.favorites()), ["Água Viva", "Zelda Dreams"]);
        lib.set_favorite(Path::new("Zelda Dreams.gba"), false);
        assert_eq!(titles(lib.favorites()), ["Água Viva"]);
    }

    #[test]
    fn old_library_files_load_with_every_game() {
        // A library.json from before favorites: no "favorite" field anywhere.
        let old = br#"{"games":[
            {"path":"C:\\jogos\\a.gba","title":"A","console":"gba","core":"mgba_libretro","added_at":1,"last_played":5},
            {"path":"C:\\jogos\\b.gb","title":"B","console":"gb","core":"mgba_libretro","added_at":2}
        ]}"#;
        let file = std::env::temp_dir().join(format!("anyconsole-old-lib-{}.json", std::process::id()));
        std::fs::write(&file, old).unwrap();
        let mut lib = Library::load(&file);
        assert_eq!(lib.games.len(), 2, "every game kept");
        assert!(lib.games.iter().all(|g| !g.favorite));
        assert_eq!(lib.games[0].last_played, Some(5));

        // Not a favorite: the field isn't written. A favorite: it is, and comes back.
        lib.save(&file).unwrap();
        assert!(!std::fs::read_to_string(&file).unwrap().contains("favorite"));
        let b = lib.games[1].path.clone();
        lib.set_favorite(&b, true);
        lib.save(&file).unwrap();
        let back = Library::load(&file);
        assert_eq!(back.games, lib.games);
        assert!(back.games[1].favorite);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn ago() {
        use crate::i18n::{EN, PT};
        assert_eq!(played_ago(&PT, Some(100), 130), "jogado agora");
        assert_eq!(played_ago(&PT, Some(0), 7200), "jogado há 2 h");
        assert_eq!(played_ago(&PT, Some(0), 90_000), "jogado ontem");
        assert_eq!(played_ago(&PT, None, 5), "nunca jogado");
        assert_eq!(played_ago(&EN, Some(0), 7200), "played 2 h ago");
        assert_eq!(played_ago(&EN, None, 5), "not played yet");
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

    #[test]
    fn folder_scan_takes_sega_bins_by_content() {
        let dir = std::env::temp_dir().join(format!("anyconsole-scan-sega-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let header = |system: &[u8], kind: &[u8], title: &[u8]| {
            let mut d = vec![0u8; 0x400];
            d[0x100..0x100 + system.len()].copy_from_slice(system);
            d[0x120..0x120 + title.len()].copy_from_slice(title);
            d[0x180..0x180 + kind.len()].copy_from_slice(kind);
            d
        };
        let mut game_gear = vec![0u8; 0x8000];
        game_gear[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
        game_gear[0x7FFF] = 0x6C;
        let put = |name: &str, data: &[u8]| std::fs::write(dir.join(name), data).unwrap();
        put("Sonic.bin", &header(b"SEGA GENESIS    ", b"GM", b"SONIC"));
        put("Shinobi.bin", &game_gear);
        // A track that the sheet lists stays with the sheet, even with a Mega Drive header.
        put("Disc.cue", b"FILE \"Disc (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n");
        put("Disc (Track 1).bin", &header(b"SEGA MEGA DRIVE ", b"GM", b"DISC"));
        put("bios_CD_U.bin", &header(b"SEGA GENESIS    ", b"BR", b"BOOT ROM"));
        put("Knuckles.bin", &header(b"SEGA 32X        ", b"GM", b"KNUCKLES"));
        put("pitfall.bin", &[0u8; 4096]);

        let cs = vec![
            catalog::Core { file: "gearsystem_libretro", name: "Gearsystem", path: "gearsystem_libretro.dll".into() },
            catalog::Core { file: "stella_libretro", name: "Stella", path: "stella_libretro.dll".into() },
            catalog::Core { file: "blastem_libretro", name: "BlastEm", path: "blastem_libretro.dll".into() },
            catalog::Core { file: "swanstation_libretro", name: "SwanStation", path: "swanstation_libretro.dll".into() },
        ];
        let found: Vec<String> = games_in(&dir, &cs).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(found, ["Disc.cue", "Shinobi.bin", "Sonic.bin"]);
        let console = |name: &str| catalog::match_core(&cs, &dir.join(name)).map(|(c, k)| (c.name, k));
        assert_eq!(console("Sonic.bin"), Some(("BlastEm", "md")));
        assert_eq!(console("Shinobi.bin"), Some(("Gearsystem", "gg")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
