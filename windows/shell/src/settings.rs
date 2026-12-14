//! What the Options screen keeps: the interface language and the game keys, in
//! `%APPDATA%\AnyConsole\settings.json`. A missing or broken file means the defaults
//! (the language Windows shows, the keys of [`keymap::DEFAULTS`]).

use std::path::Path;

use serde_json::{Map, Value};

use crate::i18n::Lang;
use crate::keymap::Keymap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// `None`: the language Windows shows.
    pub language: Option<Lang>,
    pub keys: Keymap,
}

impl Settings {
    /// From the file's text. A broken file, or a broken part of it, is ignored: that
    /// part keeps its default.
    pub fn parse(text: &str) -> Settings {
        let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
            return Settings::default();
        };
        let language = root.get("language").and_then(Value::as_str).and_then(Lang::parse);
        let keys = match root.get("keys") {
            Some(Value::Object(keys)) => Keymap::from_pairs(|b| keys.get(b).and_then(Value::as_str)),
            _ => Keymap::default(),
        };
        Settings { language, keys }
    }

    pub fn to_json(&self) -> String {
        let mut root = Map::new();
        // "auto" is the same as no value: it only makes the file easier to read.
        root.insert("language".into(), Value::from(self.language.map_or("auto", Lang::tag)));
        let keys: Map<String, Value> = self.keys.pairs().map(|(b, k)| (b.to_string(), Value::from(k))).collect();
        root.insert("keys".into(), Value::Object(keys));
        serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_| "{}".into())
    }

    /// A missing or unreadable file: the defaults.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    /// Writes atomically (temporary file + rename), like the library.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::BUTTONS;

    fn index(button: &str) -> usize {
        BUTTONS.iter().position(|b| *b == button).unwrap()
    }

    #[test]
    fn round_trip() {
        let mut s = Settings { language: Some(Lang::En), ..Settings::default() };
        s.keys.assign(index("A"), "KeyK");
        s.keys.assign(index("B"), "KeyK");
        assert_eq!(Settings::parse(&s.to_json()), s);
        s.language = None;
        assert_eq!(Settings::parse(&s.to_json()), s, "automatic");
        s.language = Some(Lang::Pt);
        assert_eq!(Settings::parse(&s.to_json()).language, Some(Lang::Pt));
    }

    #[test]
    fn a_broken_file_means_the_defaults() {
        for bad in ["", "{ not json", "[1, 2]", "null", "\"keys\"", "{}"] {
            assert_eq!(Settings::parse(bad), Settings::default(), "{bad:?}");
        }
        // Each broken part keeps its default; the rest still counts.
        let s = Settings::parse(r#"{"language": 3, "keys": {"A": "Escape", "B": 7, "UP": "KeyI", "NOPE": "KeyO"}}"#);
        assert_eq!(s.language, None);
        assert_eq!(s.keys.button("KeyI"), Some("UP"));
        assert_eq!(s.keys.button("KeyZ"), Some("A"), "a reserved key isn't taken");
        assert_eq!(s.keys.button("KeyX"), Some("B"));
        assert_eq!(s.keys.button("KeyO"), None);
        let s = Settings::parse(r#"{"language": "fr", "keys": "oops"}"#);
        assert_eq!(s, Settings::default(), "an unknown language is automatic");
        assert_eq!(Settings::parse(r#"{"language": "pt-BR"}"#).language, Some(Lang::Pt));
    }

    #[test]
    fn saves_and_loads_the_file() {
        let dir = std::env::temp_dir().join(format!("anyconsole-settings-{}", std::process::id()));
        let file = dir.join("settings.json");
        assert_eq!(Settings::load(&file), Settings::default(), "no file yet");
        let mut s = Settings { language: Some(Lang::Pt), ..Settings::default() };
        s.keys.assign(index("START"), "KeyP");
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file), s);
        assert!(!file.with_extension("json.tmp").exists());
        std::fs::write(&file, "{ broken").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
