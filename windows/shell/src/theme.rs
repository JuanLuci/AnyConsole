//! Paletas e tokens de cor, iguais aos do Android (`ui/theme/Palette.kt`):
//! o usuário escolhe quatro cores e o resto sai delas em [`derive`].

use iced::Color;

/// Cor 0xRRGGBB.
pub type Rgb = u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub id: String,
    /// Vazio nas prontas: o nome delas vem de [`preset_name`].
    pub name: String,
    pub background: Rgb,
    pub surface: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
}

pub const PRESET_PREFIX: &str = "preset:";

fn preset(key: &str, background: Rgb, surface: Rgb, accent: Rgb, text: Rgb) -> Palette {
    Palette { id: format!("{PRESET_PREFIX}{key}"), name: String::new(), background, surface, accent, text }
}

/// As paletas que vêm com o app. A primeira (Grafite) é o padrão.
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

pub fn preset_name(id: &str) -> &'static str {
    match id.strip_prefix(PRESET_PREFIX).unwrap_or(id) {
        "graphite" => "Grafite",
        "midnight" => "Meia-noite",
        "ember" => "Brasa",
        "moss" => "Musgo",
        "arcade" => "Fliperama",
        "paper" => "Papel",
        _ => "Paleta",
    }
}

/// Todos os tokens de cor, já derivados.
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
    #[allow(dead_code)]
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

/// Mistura linear, arredondando cada canal como o Kotlin (`roundToInt`).
pub fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let (a, b) = (channels(a), channels(b));
    let mix = |i: usize| {
        let v = a[i] as f32 + (b[i] as f32 - a[i] as f32) * t;
        (v.round() as i32).clamp(0, 255) as u32
    };
    (mix(0) << 16) | (mix(1) << 8) | mix(2)
}

/// Luminância relativa (WCAG 2), de 0 a 1.
pub fn luminance(c: Rgb) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    let [r, g, b] = channels(c);
    0.2126 * ch(r) + 0.7152 * ch(g) + 0.0722 * ch(b)
}

/// Razão de contraste WCAG, de 1 a 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Texto sobre o destaque: fundo ou texto da paleta, o de mais contraste;
/// preto ou branco se nenhum chegar a 4,5:1.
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
#[allow(dead_code)] // editor de paleta (próximo passo)
pub fn to_hex(c: Rgb) -> String {
    format!("#{:06X}", c & 0xFFFFFF)
}

/// Aceita "RGB" ou "RRGGBB", com ou sem "#".
#[allow(dead_code)] // editor de paleta (próximo passo)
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

/// `String.hashCode()` do Java (UTF-16, i32 com estouro): a capa gerada de um
/// jogo sai igual no Android e no Windows.
pub fn java_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// Tons das capas geradas (não mudam com o tema).
pub const COVERS: [Rgb; 8] = [0x33466B, 0x3A2C22, 0x21392F, 0x3B2338, 0x2E3B44, 0x443A1E, 0x2B2A45, 0x402626];

pub fn cover_color(seed: &str) -> Rgb {
    COVERS[(java_hash(seed).unsigned_abs() % COVERS.len() as u32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(c: Color) -> Rgb {
        let [r, g, b, _] = c.into_rgba8();
        ((r as u32) << 16) | ((g as u32) << 8) | b as u32
    }

    #[test]
    fn graphite_gives_the_design_tokens() {
        let c = derive(&presets()[0]);
        // Valores da tabela de tokens em docs/design.md.
        assert_eq!(to_hex(rgb(c.surface_raised)), "#1F2127");
        assert_eq!(to_hex(rgb(c.line)), "#2A2D33");
        assert_eq!(to_hex(rgb(c.text_secondary)), "#A5A7AB");
        assert_eq!(to_hex(rgb(c.text_muted)), "#6D6F73");
        assert_eq!(to_hex(rgb(c.on_accent)), "#101216");
        assert!(c.is_dark);
        assert!(!derive(&presets()[5]).is_dark, "Papel é a clara");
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
        // "hello".hashCode() == 99162322; "Night Courier" fica negativo e usa o módulo do absoluto.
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
