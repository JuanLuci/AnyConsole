//! Palettes and color tokens, the same as Android's (`ui/theme/Palette.kt`):
//! the user picks four colors and the rest comes from them in [`derive`].

use iced::Color;

use crate::i18n::Strings;

/// Color 0xRRGGBB.
pub type Rgb = u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub id: String,
    /// Empty for the presets: their name comes from [`preset_name`].
    pub name: String,
    pub background: Rgb,
    pub surface: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
}

pub const PRESET_PREFIX: &str = "preset:";
pub const CUSTOM_PREFIX: &str = "custom:";

/// The four colors the user picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Background,
    Surface,
    Accent,
    Text,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Background, Slot::Surface, Slot::Accent, Slot::Text];

    pub fn label(self, t: &Strings) -> &'static str {
        match self {
            Slot::Background => t.slot_background,
            Slot::Surface => t.slot_surface,
            Slot::Accent => t.slot_accent,
            Slot::Text => t.slot_text,
        }
    }
}

impl Palette {
    pub fn is_preset(&self) -> bool {
        self.id.starts_with(PRESET_PREFIX)
    }

    /// Name for the screen: the presets' comes from [`preset_name`].
    pub fn display_name(&self, t: &Strings) -> String {
        if self.is_preset() { preset_name(t, &self.id).to_string() } else { self.name.clone() }
    }

    pub fn get(&self, slot: Slot) -> Rgb {
        match slot {
            Slot::Background => self.background,
            Slot::Surface => self.surface,
            Slot::Accent => self.accent,
            Slot::Text => self.text,
        }
    }

    pub fn with(mut self, slot: Slot, c: Rgb) -> Palette {
        let c = c & 0xFFFFFF;
        match slot {
            Slot::Background => self.background = c,
            Slot::Surface => self.surface = c,
            Slot::Accent => self.accent = c,
            Slot::Text => self.text = c,
        }
        self
    }
}

/// Readability problems of a palette. The ones where [`Issue::blocks_save`]
/// prevent saving: the UI would be unusable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    /// Text nearly invisible on the background or the cards (< 3:1).
    TextUnreadable,
    /// Readable, but below 4.5:1.
    TextLowContrast,
    /// Focus outline (accent) nearly vanishes on the background (< 2:1).
    FocusHardToSee,
}

impl Issue {
    pub fn blocks_save(self) -> bool {
        self == Issue::TextUnreadable
    }

    pub fn message(self, t: &Strings) -> &'static str {
        match self {
            Issue::TextUnreadable => t.issue_text_unreadable,
            Issue::TextLowContrast => t.issue_text_low,
            Issue::FocusHardToSee => t.issue_focus,
        }
    }
}

pub fn issues(p: &Palette) -> Vec<Issue> {
    let text = contrast(p.text, p.background).min(contrast(p.text, p.surface));
    let mut v = Vec::new();
    if text < 3.0 {
        v.push(Issue::TextUnreadable);
    } else if text < 4.5 {
        v.push(Issue::TextLowContrast);
    }
    if contrast(p.accent, p.background) < 2.0 {
        v.push(Issue::FocusHardToSee);
    }
    v
}

/// Hue 0..360, saturation and brightness 0..1.
pub fn to_hsv(c: Rgb) -> [f32; 3] {
    let [r, g, b] = channels(c).map(|v| v as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    [if h < 0.0 { h + 360.0 } else { h }, if mx == 0.0 { 0.0 } else { d / mx }, mx]
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    let hh = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((hh / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match hh {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let ch = |v: f32| (((v + m) * 255.0).round() as i32).clamp(0, 255) as u32;
    (ch(r) << 16) | (ch(g) << 8) | ch(b)
}

fn preset(key: &str, background: Rgb, surface: Rgb, accent: Rgb, text: Rgb) -> Palette {
    Palette { id: format!("{PRESET_PREFIX}{key}"), name: String::new(), background, surface, accent, text }
}

/// The palettes that ship with the app. The first one (Grafite) is the default.
pub fn presets() -> Vec<Palette> {
    vec![
        preset("graphite", 0x101216, 0x171A20, 0xEEF0F4, 0xEEF0F4),
        preset("midnight", 0x0D111C, 0x151B2A, 0x8EA6FF, 0xE9EDF7),
        preset("ember", 0x15100E, 0x1F1815, 0xFF8F57, 0xF5EDE8),
        preset("moss", 0x0E1411, 0x161E1A, 0x62D6A0, 0xE8F2EC),
        preset("arcade", 0x130F17, 0x1D1823, 0xFF6A93, 0xF3EDF5),
        preset("paper", 0xF1EFEA, 0xFFFFFF, 0x2D57C8, 0x1A1C21),
    ]
}

pub fn preset_name(t: &Strings, id: &str) -> &'static str {
    match id.strip_prefix(PRESET_PREFIX).unwrap_or(id) {
        "graphite" => t.preset_graphite,
        "midnight" => t.preset_midnight,
        "ember" => t.preset_ember,
        "moss" => t.preset_moss,
        "arcade" => t.preset_arcade,
        "paper" => t.preset_paper,
        _ => t.preset_unknown,
    }
}

/// All color tokens, already derived.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub background: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub line: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    pub success: Color,
    pub ghost: Color,
    pub ghost_pressed: Color,
    pub is_dark: bool,
}

fn channels(c: Rgb) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

pub fn color(c: Rgb) -> Color {
    let [r, g, b] = channels(c);
    Color::from_rgb8(r, g, b)
}

fn with_alpha(c: Rgb, alpha: f32) -> Color {
    Color { a: alpha, ..color(c) }
}

/// Linear mix, rounding each channel like Kotlin does (`roundToInt`).
pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let (a, b) = (channels(a), channels(b));
    let mix = |i: usize| {
        let v = a[i] as f32 + (b[i] as f32 - a[i] as f32) * t;
        (v.round() as i32).clamp(0, 255) as u32
    };
    (mix(0) << 16) | (mix(1) << 8) | mix(2)
}

/// Relative luminance (WCAG 2), from 0 to 1.
pub fn luminance(c: Rgb) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    let [r, g, b] = channels(c);
    0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

/// WCAG contrast ratio, from 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Text on the accent: the palette's background or text, whichever has more
/// contrast; black or white if neither reaches 4.5:1.
pub fn on_color(accent: Rgb, background: Rgb, text: Rgb) -> Rgb {
    let own = if contrast(background, accent) >= contrast(text, accent) { background } else { text };
    if contrast(own, accent) >= 4.5 {
        return own;
    }
    if contrast(0x000000, accent) >= contrast(0xFFFFFF, accent) { 0x000000 } else { 0xFFFFFF }
}

pub fn derive(p: &Palette) -> Colors {
    let dark = luminance(p.background) < 0.2;
    Colors {
        background: color(p.background),
        surface: color(p.surface),
        surface_raised: color(lerp(p.surface, p.text, 0.035)),
        line: color(lerp(p.surface, p.text, 0.09)),
        text: color(p.text),
        text_secondary: color(lerp(p.text, p.background, 0.33)),
        text_muted: color(lerp(p.text, p.background, 0.58)),
        accent: color(p.accent),
        on_accent: color(on_color(p.accent, p.background, p.text)),
        danger: color(if dark { 0xFF6B6B } else { 0xC93838 }),
        success: color(if dark { 0x4FD18B } else { 0x1E8F55 }),
        ghost: with_alpha(p.text, 0x1F as f32 / 255.0),
        ghost_pressed: with_alpha(p.text, 0x33 as f32 / 255.0),
        is_dark: dark,
    }
}

/// "#RRGGBB".
pub fn to_hex(c: Rgb) -> String {
    format!("#{:06X}", c & 0xFFFFFF)
}

/// Accepts "RGB" or "RRGGBB", with or without "#".
pub fn parse_hex(input: &str) -> Option<Rgb> {
    let s = input.trim().trim_start_matches('#');
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let six: String = match s.len() {
        3 => s.chars().flat_map(|c| [c, c]).collect(),
        6 => s.to_string(),
        _ => return None,
    };
    u32::from_str_radix(&six, 16).ok()
}

/// Java's `String.hashCode()` (UTF-16, i32 with overflow): a game's generated
/// cover comes out the same on Android and on Windows.
pub fn java_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// Shades of the generated covers (they don't change with the theme).
pub const COVERS: [Rgb; 8] = [0x33466B, 0x3A2C22, 0x21392F, 0x3B2338, 0x2E3B44, 0x443A1E, 0x2B2A45, 0x402626];

pub fn cover_color(seed: &str) -> Rgb {
    COVERS[(java_hash(seed).unsigned_abs() % COVERS.len() as u32) as usize]
}

/// Palette in use and the user's ones, in `theme.json` (same format as
/// Android's `ThemeStore`: id of the one in use and the user's with hex colors).
#[derive(Clone, Debug)]
pub struct Store {
    pub active: Palette,
    pub custom: Vec<Palette>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct StoreFile {
    active: String,
    #[serde(default)]
    custom: Vec<PaletteFile>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PaletteFile {
    id: String,
    name: String,
    background: String,
    surface: String,
    accent: String,
    text: String,
}

impl Store {
    pub fn load(path: &std::path::Path) -> Store {
        let raw = std::fs::read_to_string(path).unwrap_or_default();
        let (active, custom) = match serde_json::from_str::<StoreFile>(&raw) {
            Ok(f) => {
                let custom: Vec<Palette> = f
                    .custom
                    .into_iter()
                    .filter_map(|p| {
                        Some(Palette {
                            id: p.id.starts_with(CUSTOM_PREFIX).then_some(p.id)?,
                            name: p.name,
                            background: parse_hex(&p.background)?,
                            surface: parse_hex(&p.surface)?,
                            accent: parse_hex(&p.accent)?,
                            text: parse_hex(&p.text)?,
                        })
                    })
                    .collect();
                (f.active, custom)
            }
            // Old version: only the preset's id, as text.
            Err(_) => (raw.trim().to_string(), Vec::new()),
        };
        let active = Self::find(&custom, &active).unwrap_or_else(|| presets().remove(0));
        Store { active, custom }
    }

    fn find(custom: &[Palette], id: &str) -> Option<Palette> {
        presets().into_iter().chain(custom.iter().cloned()).find(|p| p.id == id)
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let file = StoreFile {
            active: self.active.id.clone(),
            custom: self
                .custom
                .iter()
                .map(|p| PaletteFile {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    background: to_hex(p.background),
                    surface: to_hex(p.surface),
                    accent: to_hex(p.accent),
                    text: to_hex(p.text),
                })
                .collect(),
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&file).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    pub fn apply(&mut self, id: &str) -> bool {
        match Self::find(&self.custom, id) {
            Some(p) => {
                self.active = p;
                true
            }
            None => false,
        }
    }

    /// Creates (empty id) or updates a user palette and switches to it.
    pub fn put(&mut self, mut p: Palette) -> Palette {
        if p.id.is_empty() {
            let mut n = crate::library::now();
            while self.custom.iter().any(|c| c.id == format!("{CUSTOM_PREFIX}{n:x}")) {
                n += 1;
            }
            p.id = format!("{CUSTOM_PREFIX}{n:x}");
        }
        match self.custom.iter_mut().find(|c| c.id == p.id) {
            Some(c) => *c = p.clone(),
            None => self.custom.push(p.clone()),
        }
        self.active = p.clone();
        p
    }

    /// Deletes a user palette; if it was in use, goes back to Grafite.
    pub fn delete(&mut self, id: &str) {
        self.custom.retain(|p| p.id != id);
        if self.active.id == id {
            self.active = presets().remove(0);
        }
    }

    /// "My palette N" with the lowest free N.
    pub fn default_name(&self, t: &Strings) -> String {
        (1..).map(t.theme_default_name).find(|name| self.custom.iter().all(|p| &p.name != name)).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{EN, PT};

    #[test]
    fn hsv_round_trip_and_issues() {
        for c in [0x2D57C8, 0x101216, 0xFF8F57, 0xFFFFFF, 0x000000, 0x62D6A0] {
            let [h, s, v] = to_hsv(c);
            assert_eq!(from_hsv(h, s, v), c, "{c:06X}");
        }
        assert!(presets().iter().all(|p| !issues(p).iter().any(|i| i.blocks_save())));
        let bad = presets()[0].clone().with(Slot::Text, 0x15171B);
        assert_eq!(issues(&bad)[0], Issue::TextUnreadable);
        let dim = presets()[0].clone().with(Slot::Accent, 0x202228);
        assert!(issues(&dim).contains(&Issue::FocusHardToSee));
    }

    #[test]
    fn store_round_trip() {
        let file = std::env::temp_dir().join(format!("anyconsole-theme-{}.json", std::process::id()));
        std::fs::write(&file, "preset:ember").unwrap();
        let mut st = Store::load(&file);
        assert_eq!(st.active.id, "preset:ember", "old format");
        assert_eq!(st.default_name(&PT), "Minha paleta 1");
        assert_eq!(st.default_name(&EN), "My palette 1");
        let mine = st.put(Palette { id: String::new(), name: st.default_name(&PT), ..presets()[1].clone() });
        assert!(mine.id.starts_with(CUSTOM_PREFIX));
        st.save(&file).unwrap();
        let back = Store::load(&file);
        assert_eq!(back.active, mine);
        assert_eq!(back.custom, vec![mine.clone()]);
        assert_eq!(back.default_name(&PT), "Minha paleta 2");
        let mut back = back;
        back.delete(&mine.id);
        assert_eq!(back.active.id, "preset:graphite");
        std::fs::remove_file(&file).unwrap();
    }

    fn rgb(c: Color) -> Rgb {
        let [r, g, b, _] = c.into_rgba8();
        ((r as u32) << 16) | ((g as u32) << 8) | b as u32
    }

    #[test]
    fn graphite_gives_the_design_tokens() {
        let c = derive(&presets()[0]);
        // Values from the token table in docs/design.md.
        assert_eq!(to_hex(rgb(c.surface_raised)), "#1F2127");
        assert_eq!(to_hex(rgb(c.line)), "#2A2D33");
        assert_eq!(to_hex(rgb(c.text_secondary)), "#A5A7AB");
        assert_eq!(to_hex(rgb(c.text_muted)), "#6D6F73");
        assert_eq!(to_hex(rgb(c.on_accent)), "#101216");
        assert!(c.is_dark);
        assert!(!derive(&presets()[5]).is_dark, "Paper is the light one");
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(parse_hex("#abc"), Some(0xAABBCC));
        assert_eq!(parse_hex("101216"), Some(0x101216));
        assert_eq!(parse_hex("12345"), None);
        assert_eq!(parse_hex("zzzzzz"), None);
        assert_eq!(to_hex(0x2D57C8), "#2D57C8");
    }

    #[test]
    fn hash_matches_java() {
        // "hello".hashCode() == 99162322; "Night Courier" goes negative and uses the absolute value's modulo.
        assert_eq!(java_hash("hello"), 99162322);
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("ação"), {
            let mut h = 0i32;
            for c in "ação".encode_utf16() {
                h = h.wrapping_mul(31).wrapping_add(c as i32);
            }
            h
        });
        assert!(COVERS.contains(&cover_color("Night Courier")));
    }

    #[test]
    fn contrast_is_wcag() {
        assert!((contrast(0x000000, 0xFFFFFF) - 21.0).abs() < 1e-9);
        assert!((contrast(0x777777, 0x777777) - 1.0).abs() < 1e-9);
    }
}
