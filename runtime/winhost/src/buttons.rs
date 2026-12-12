// SPDX-License-Identifier: MPL-2.0
//! AnyConsole button names (ICore.BUTTON_*), for the harness's input
//! script.
//!
//! The layout is Android's: A at the bottom, B on the right, X on the left, Y
//! at the top. The libretro adapter converts by physical position (see
//! `anyconsole_retro::retro::joypad_bit`), so on a GBA the console's A button
//! (right) is `B` here, and the console's B (bottom/left) is `A`.

pub const BUTTONS: [(&str, u32); 16] = [
    ("UP", 1),
    ("DOWN", 2),
    ("LEFT", 4),
    ("RIGHT", 8),
    ("A", 16),
    ("B", 32),
    ("X", 64),
    ("Y", 128),
    ("L", 256),
    ("R", 512),
    ("L2", 1024),
    ("R2", 2048),
    ("L3", 4096),
    ("R3", 8192),
    ("START", 16384),
    ("SELECT", 32768),
];

/// Bit of a button by name (case-insensitive). Accepts `L1`/`R1`
/// as synonyms for `L`/`R`.
pub fn bit(name: &str) -> Option<u32> {
    let name = name.trim().to_ascii_uppercase();
    let name = match name.as_str() {
        "L1" => "L",
        "R1" => "R",
        n => n,
    };
    BUTTONS.iter().find(|(n, _)| *n == name).map(|&(_, b)| b)
}

/// Mask from a list like `A+RIGHT` or `A RIGHT`.
pub fn mask(list: &str) -> Result<u32, String> {
    list.split(['+', ' '])
        .filter(|s| !s.is_empty())
        .try_fold(0, |m, name| bit(name).map(|b| m | b).ok_or_else(|| format!("botão desconhecido: {name}")))
}

/// Names of the buttons pressed in a mask, for logging.
pub fn names(mask: u32) -> String {
    let v: Vec<&str> = BUTTONS.iter().filter(|(_, b)| mask & b != 0).map(|(n, _)| *n).collect();
    if v.is_empty() { "-".into() } else { v.join("+") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_masks() {
        assert_eq!(bit("a"), Some(16));
        assert_eq!(bit("R1"), Some(512));
        assert_eq!(bit("Z"), None);
        assert_eq!(mask("A+RIGHT"), Ok(16 | 8));
        assert_eq!(mask("start select"), Ok(16384 | 32768));
        assert!(mask("A+Q").is_err());
        assert_eq!(names(16 | 8), "RIGHT+A");
        assert_eq!(names(0), "-");
    }

    #[test]
    fn matches_the_retro_mapping() {
        // Every bit here is some RetroPad button, and vice versa.
        let all: u32 = BUTTONS.iter().map(|(_, b)| b).sum();
        let retro: u32 = (0..16).map(anyconsole_retro::retro::joypad_bit).sum();
        assert_eq!(all, retro);
        assert_eq!(all, 0xFFFF);
    }
}
