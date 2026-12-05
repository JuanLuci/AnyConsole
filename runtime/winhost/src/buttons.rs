// SPDX-License-Identifier: MIT
//! Nomes dos botões do AnyConsole (ICore.BUTTON_*), pro roteiro de input do
//! harness.
//!
//! O layout é o do Android: A embaixo, B na direita, X na esquerda, Y em
//! cima. O adaptador libretro converte por posição física (ver
//! `anyconsole_retro::retro::joypad_bit`), então num GBA o botão A do console
//! (direita) é o `B` daqui, e o B do console (embaixo/esquerda) é o `A`.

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

/// Bit de um botão pelo nome (sem diferenciar maiúsculas). Aceita `L1`/`R1`
/// como sinônimos de `L`/`R`.
pub fn bit(name: &str) -> Option<u32> {
    let name = name.trim().to_ascii_uppercase();
    let name = match name.as_str() {
        "L1" => "L",
        "R1" => "R",
        n => n,
    };
    BUTTONS.iter().find(|(n, _)| *n == name).map(|&(_, b)| b)
}

/// Máscara de uma lista tipo `A+RIGHT` ou `A RIGHT`.
pub fn mask(list: &str) -> Result<u32, String> {
    list.split(['+', ' '])
        .filter(|s| !s.is_empty())
        .try_fold(0, |m, name| bit(name).map(|b| m | b).ok_or_else(|| format!("botão desconhecido: {name}")))
}

/// Nomes dos botões apertados numa máscara, pra log.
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
        // Todo bit daqui é algum botão do RetroPad, e vice-versa.
        let all: u32 = BUTTONS.iter().map(|(_, b)| b).sum();
        let retro: u32 = (0..16).map(anyconsole_retro::retro::joypad_bit).sum();
        assert_eq!(all, retro);
        assert_eq!(all, 0xFFFF);
    }
}
