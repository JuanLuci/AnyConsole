//! The core's own options (region, resolution, renderer...): the list the corehost
//! gives with `get-options` (the JSON of Android's `ICore.getOptions`), and the values
//! the user picked, kept per core in `%APPDATA%\AnyConsole\core_options.json` and sent
//! before `load` the next time.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

/// An option the core declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreOption {
    pub key: String,
    /// The core's name for it; the key when it gave none.
    pub desc: String,
    /// The value in use now.
    pub value: String,
    /// What it accepts, in the core's order. The first one is the core's default.
    pub values: Vec<String>,
}

impl CoreOption {
    /// The value `d` steps away from the current one, wrapping at both ends.
    /// A current value not in the list counts as the first.
    pub fn step(&self, d: i32) -> &str {
        let n = self.values.len() as i32;
        if n == 0 {
            return &self.value;
        }
        let i = self.values.iter().position(|v| *v == self.value).unwrap_or(0) as i32;
        &self.values[(i + d).rem_euclid(n) as usize]
    }

    /// The value it goes back to on "Restore defaults": the catalog's, if the core
    /// accepts it, otherwise the core's own (the first one).
    pub fn default_value<'a>(&'a self, catalog: &'a [(&'a str, &'a str)]) -> &'a str {
        match catalog.iter().find(|(k, _)| *k == self.key) {
            Some((_, v)) if self.values.iter().any(|x| x == v) => v,
            _ => self.values.first().map_or(self.value.as_str(), String::as_str),
        }
    }
}

/// The `get-options` reply (`ok [...]`) as a list. Anything that isn't the expected
/// JSON becomes an empty list, and an entry without a key or values is left out.
pub fn parse(reply: &str) -> Vec<CoreOption> {
    let json = reply.strip_prefix("ok").unwrap_or(reply).trim();
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|o| {
            let key = o.get("key")?.as_str().filter(|k| sendable(k) && !k.contains(' '))?;
            let values: Vec<String> =
                o.get("values")?.as_array()?.iter().filter_map(Value::as_str).filter(|v| sendable(v)).map(str::to_string).collect();
            let first = values.first()?.clone();
            let desc = o.get("desc").and_then(Value::as_str).map(str::trim).filter(|d| !d.is_empty()).unwrap_or(key);
            let value = o.get("value").and_then(Value::as_str).filter(|v| values.iter().any(|x| x == v)).map_or(first, str::to_string);
            Some(CoreOption { key: key.to_string(), desc: desc.to_string(), value, values })
        })
        .collect()
}

/// A key or value that fits in an `option <key> <value>` line: not blank, no line
/// breaks, no spaces at the ends (the corehost trims them away).
fn sendable(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.contains(['\n', '\r'])
}

/// What the user picked, per core file (`mgba_libretro`): key to value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    by_core: BTreeMap<String, BTreeMap<String, String>>,
}

impl Choices {
    /// From the file's text. A broken file, or a broken part of it, is ignored:
    /// the cores just start with their defaults.
    pub fn parse(text: &str) -> Choices {
        let Ok(Value::Object(cores)) = serde_json::from_str::<Value>(text) else {
            return Choices::default();
        };
        let by_core = cores
            .iter()
            .filter_map(|(core, picks)| {
                let picks: BTreeMap<String, String> = picks
                    .as_object()?
                    .iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .filter(|(k, v)| sendable(k) && !k.contains(' ') && sendable(v))
                    .collect();
                (!picks.is_empty()).then(|| (core.clone(), picks))
            })
            .collect();
        Choices { by_core }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.by_core).unwrap_or_else(|_| "{}".into())
    }

    /// A missing or unreadable file: no choices.
    pub fn load(path: &Path) -> Choices {
        std::fs::read_to_string(path).map(|t| Choices::parse(&t)).unwrap_or_default()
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

    pub fn of(&self, core: &str) -> Option<&BTreeMap<String, String>> {
        self.by_core.get(core)
    }

    pub fn set(&mut self, core: &str, key: &str, value: &str) {
        self.by_core.entry(core.to_string()).or_default().insert(key.to_string(), value.to_string());
    }

    /// "Restore defaults": forgets everything picked for the core. False if there was nothing.
    pub fn clear(&mut self, core: &str) -> bool {
        self.by_core.remove(core).is_some()
    }
}

/// The options to send before `load`, in order: the catalog's (`CoreSpec::options`) as
/// defaults, then the user's. A key the user picked isn't sent from the catalog too, so
/// the user's value is the only one the core sees.
pub fn startup(catalog: &[(&str, &str)], picked: Option<&BTreeMap<String, String>>) -> Vec<(String, String)> {
    let picked = picked.into_iter().flatten();
    let mut out: Vec<(String, String)> =
        catalog.iter().filter(|(k, _)| !picked.clone().any(|(p, _)| p.as_str() == *k)).map(|(k, v)| (k.to_string(), v.to_string())).collect();
    out.extend(picked.map(|(k, v)| (k.clone(), v.clone())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn option(key: &str, value: &str, values: &[&str]) -> CoreOption {
        CoreOption { key: key.into(), desc: key.into(), value: value.into(), values: values.iter().map(|v| v.to_string()).collect() }
    }

    #[test]
    fn parses_the_get_options_reply() {
        let reply = r#"ok [{"key":"region","desc":"Region","value":"PAL","values":["Auto","NTSC","PAL"]},{"key":"bios","desc":"","value":"x","values":["off","on"]}]"#;
        assert_eq!(
            parse(reply),
            [
                CoreOption { key: "region".into(), desc: "Region".into(), value: "PAL".into(), values: vec!["Auto".into(), "NTSC".into(), "PAL".into()] },
                // No name: the key. A value not in the list: the first one.
                CoreOption { key: "bios".into(), desc: "bios".into(), value: "off".into(), values: vec!["off".into(), "on".into()] },
            ]
        );
        assert_eq!(parse("ok []"), []);
        // A name with an escaped quote and a line break stays whole.
        assert_eq!(parse(r#"ok [{"key":"k","desc":"A \"b\"\nc","value":"1","values":["1"]}]"#)[0].desc, "A \"b\"\nc");
    }

    #[test]
    fn broken_json_is_an_empty_list() {
        for bad in ["", "ok", "ok [", "ok {}", "ok null", "garbage", "ok [1, \"x\", null]", "err other unknown command: get-options"] {
            assert_eq!(parse(bad), [], "{bad:?}");
        }
        // Entries that can't be used are left out, the rest stay.
        let reply = r#"ok [{"desc":"no key","values":["a"]},{"key":"empty","values":[]},{"key":"two words","values":["a"]},{"key":"ok","values":["a","","b\nc","b"]}]"#;
        assert_eq!(parse(reply), [option("ok", "a", &["a", "b"])]);
    }

    #[test]
    fn steps_through_the_values() {
        let o = option("k", "b", &["a", "b", "c"]);
        assert_eq!(o.step(1), "c");
        assert_eq!(o.step(-1), "a");
        assert_eq!(option("k", "c", &["a", "b", "c"]).step(1), "a", "wraps at the end");
        assert_eq!(option("k", "a", &["a", "b", "c"]).step(-1), "c", "and at the start");
        assert_eq!(option("k", "?", &["a", "b"]).step(1), "b", "unknown counts as the first");
    }

    #[test]
    fn default_is_the_catalogs_when_the_core_accepts_it() {
        let o = option("nestopia_nospritelimit", "enabled", &["disabled", "enabled"]);
        assert_eq!(o.default_value(&[]), "disabled");
        assert_eq!(o.default_value(&[("nestopia_nospritelimit", "enabled")]), "enabled");
        assert_eq!(o.default_value(&[("nestopia_nospritelimit", "sometimes")]), "disabled");
        assert_eq!(o.default_value(&[("other", "enabled")]), "disabled");
    }

    #[test]
    fn choices_round_trip_and_reset() {
        let mut c = Choices::default();
        c.set("mgba_libretro", "mgba_skip_bios", "ON");
        c.set("mgba_libretro", "mgba_color_correction", "Auto");
        c.set("fceumm_libretro", "fceumm_region", "PAL");
        c.set("mgba_libretro", "mgba_skip_bios", "OFF");
        let back = Choices::parse(&c.to_json());
        assert_eq!(back, c);
        assert_eq!(back.of("mgba_libretro").unwrap().get("mgba_skip_bios").map(String::as_str), Some("OFF"));
        assert!(c.clear("mgba_libretro"));
        assert!(!c.clear("mgba_libretro"));
        assert!(c.of("mgba_libretro").is_none());
        assert!(c.of("fceumm_libretro").is_some(), "only that core");
    }

    #[test]
    fn a_broken_file_loses_only_what_is_broken() {
        assert_eq!(Choices::parse(""), Choices::default());
        assert_eq!(Choices::parse("{ not json"), Choices::default());
        assert_eq!(Choices::parse("[1, 2]"), Choices::default());
        let c = Choices::parse(r#"{"a_libretro": {"k": "v", "n": 3, "e": "", "x y": "z"}, "b_libretro": "oops", "c_libretro": {}}"#);
        let mut want = Choices::default();
        want.set("a_libretro", "k", "v");
        assert_eq!(c, want);
    }

    #[test]
    fn saves_and_loads_the_file() {
        let dir = std::env::temp_dir().join(format!("anyconsole-core-options-{}", std::process::id()));
        let file = dir.join("core_options.json");
        assert_eq!(Choices::load(&file), Choices::default(), "no file yet");
        let mut c = Choices::default();
        c.set("stella_libretro", "stella_filter", "composite");
        c.save(&file).unwrap();
        assert_eq!(Choices::load(&file), c);
        assert!(!file.with_extension("json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_users_choice_wins_over_the_catalog() {
        let catalog = [("nestopia_blargg_ntsc_filter", "disabled"), ("nestopia_overscan_v", "enabled")];
        assert_eq!(
            startup(&catalog, None),
            [("nestopia_blargg_ntsc_filter".to_string(), "disabled".to_string()), ("nestopia_overscan_v".into(), "enabled".into())]
        );
        let mut c = Choices::default();
        c.set("nestopia_libretro", "nestopia_overscan_v", "disabled");
        c.set("nestopia_libretro", "nestopia_region", "PAL");
        assert_eq!(
            startup(&catalog, c.of("nestopia_libretro")),
            [
                ("nestopia_blargg_ntsc_filter".to_string(), "disabled".to_string()),
                ("nestopia_overscan_v".into(), "disabled".into()),
                ("nestopia_region".into(), "PAL".into()),
            ],
            "catalog first, the user's after it, each key once"
        );
        assert_eq!(startup(&[], c.of("nestopia_libretro")).len(), 2);
    }
}
