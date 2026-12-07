// SPDX-License-Identifier: MIT
//! Opções da sessão: as do contrato (`anyconsole.*`, vindas do shell por
//! `ICore.setOption`) e as variáveis do core libretro (SET_VARIABLES /
//! GET_VARIABLE).
//!
//! Cores modernos declaram opções com SET_CORE_OPTIONS(_V2), mas todos os que
//! usam o `libretro_core_options.h` caem pra SET_VARIABLES quando o frontend
//! responde que não conhece GET_CORE_OPTIONS_VERSION. É o que fazemos.

use std::collections::HashMap;
use std::ffi::{CStr, CString};

/// Como a imagem ocupa a tela (`anyconsole.scale`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scale {
    /// O maior tamanho que cabe, mantendo a proporção (tarjas nas sobras).
    #[default]
    Fit,
    /// O maior múltiplo inteiro do tamanho original que cabe.
    Integer,
    /// A tela inteira, sem manter a proporção.
    Stretch,
}

/// Proporção da imagem (`anyconsole.aspect`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Aspect {
    /// A que o core informa (4:3 num PS2 de 640x448); sem informação, a dos pixels.
    #[default]
    Core,
    /// Pixels quadrados: a proporção do tamanho do frame.
    Square,
    /// Largura / altura fixas (4:3, 16:9...).
    Ratio(f32),
}

/// Onde a imagem fica quando sobra tela na vertical (`anyconsole.align`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Center,
    /// Colada em cima: no retrato, o controle fica embaixo sem cobrir o jogo.
    Top,
    Bottom,
}

/// Efeito de tela (`anyconsole.effect`): imita a tela do console. Precisa de
/// pixels ampliados (fica sem efeito em tela pequena demais) e não vale com
/// Vulkan, que só copia a imagem.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Effect {
    #[default]
    None,
    /// Linhas escuras entre as linhas do jogo, como na TV de tubo.
    Scanlines,
    /// Grade escura entre os pixels, como na tela de LCD do portátil.
    Lcd,
}

/// Apresentação da imagem: tamanho, filtro (`anyconsole.filter`),
/// proporção, zoom e alinhamento.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub scale: Scale,
    /// Pixels nítidos (vizinho mais próximo) em vez de suavizados.
    pub sharp: bool,
    pub aspect: Aspect,
    /// Zoom em % (`anyconsole.zoom`, 100 a 300): corta as bordas do frame,
    /// centralizado, e amplia o resto (tira a borda preta de jogo antigo).
    pub zoom: u16,
    pub align: Align,
    pub effect: Effect,
}

impl Default for View {
    fn default() -> View {
        View {
            scale: Scale::Fit,
            sharp: false,
            aspect: Aspect::Core,
            zoom: 100,
            align: Align::Center,
            effect: Effect::None,
        }
    }
}

/// Variável declarada pelo core: "Descrição; valor1|valor2|...".
struct Variable {
    /// O texto antes do "; " (ex.: "Pular a BIOS").
    desc: String,
    default: String,
    values: Vec<String>,
}

pub struct Options {
    /// Sem saída de som (testes, modo silencioso).
    pub audio: bool,
    /// Segura a emulação na velocidade real.
    pub throttle: bool,
    /// Surface de captura: sem tarjas e sempre RGBX_8888.
    pub capture: bool,
    /// Nome do arquivo do jogo, pra saber a extensão (o fd não diz).
    pub rom_name: Option<String>,
    /// Copia a ROM pro cache mesmo se o core pediu a VFS. Do plugin, não do
    /// shell: pra cores que abrem a pasta do jogo por fora da VFS (o DOSBox
    /// Pure monta a pasta como drive C: com o sistema de arquivos normal).
    pub copy_rom: bool,
    /// Tamanho e filtro da imagem; valem na hora.
    pub view: View,
    /// Velocidade do jogo (`anyconsole.speed`): 1 normal, 2 acelerado, 0,5
    /// câmera lenta. Fora de 1 o som fica mudo.
    pub speed: f32,
    /// Fita de voltar no tempo ligada (`anyconsole.rewind`): guarda os estados recentes.
    pub rewind: bool,
    /// Voltando no tempo agora (`anyconsole.rewinding`, o botão apertado).
    pub rewinding: bool,
    /// Frames de run-ahead (`anyconsole.runahead`, 0 a 4): menos atraso, mais processamento.
    pub runahead: u8,
    /// Valores pedidos pelo shell pra variáveis do core.
    overrides: HashMap<String, String>,
    declared: HashMap<String, Variable>,
    /// Ordem em que o core declarou (a do menu dele).
    order: Vec<String>,
    /// Valor entregue ao core por GET_VARIABLE. O ponteiro precisa
    /// continuar válido depois da chamada, então a CString mora aqui.
    answers: HashMap<String, CString>,
    updated: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            audio: true,
            throttle: true,
            capture: false,
            rom_name: None,
            copy_rom: false,
            view: View::default(),
            speed: 1.0,
            rewind: false,
            rewinding: false,
            runahead: 0,
            overrides: HashMap::new(),
            declared: HashMap::new(),
            order: Vec::new(),
            answers: HashMap::new(),
            updated: false,
        }
    }
}

/// "core", "square" ou "L:A" (4:3, 16:9...). Qualquer outra coisa é a do core.
fn parse_aspect(value: &str) -> Aspect {
    let v = value.trim();
    if v == "square" || v == "1:1" {
        return Aspect::Square;
    }
    let ratio = v.split_once(':').and_then(|(a, b)| Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?));
    match ratio {
        Some(r) if r.is_finite() && r > 0.0 => Aspect::Ratio(r),
        _ => Aspect::Core,
    }
}

/// "2", "0.5"... de 0,1 a 16; qualquer outra coisa é 1.
fn parse_speed(value: &str) -> f32 {
    match value.trim().parse::<f32>() {
        Ok(s) if s.is_finite() && s > 0.0 => s.clamp(0.1, 16.0),
        _ => 1.0,
    }
}

fn on(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes")
}

impl Options {
    /// Opção vinda do shell.
    pub fn set(&mut self, key: &str, value: &str) {
        match key {
            "anyconsole.audio" => self.audio = on(value),
            "anyconsole.throttle" => self.throttle = on(value),
            "anyconsole.capture" => self.capture = on(value),
            "anyconsole.rom_name" => self.rom_name = Some(value.to_owned()).filter(|v| !v.is_empty()),
            "anyconsole.copy_rom" => self.copy_rom = on(value),
            "anyconsole.scale" => {
                self.view.scale = match value.trim() {
                    "integer" => Scale::Integer,
                    "stretch" => Scale::Stretch,
                    _ => Scale::Fit,
                }
            }
            "anyconsole.filter" => self.view.sharp = value.trim() == "sharp",
            "anyconsole.aspect" => self.view.aspect = parse_aspect(value),
            "anyconsole.effect" => {
                self.view.effect = match value.trim() {
                    "scanlines" => Effect::Scanlines,
                    "lcd" => Effect::Lcd,
                    _ => Effect::None,
                }
            }
            "anyconsole.speed" => self.speed = parse_speed(value),
            "anyconsole.rewind" => self.rewind = on(value),
            "anyconsole.rewinding" => self.rewinding = on(value),
            "anyconsole.runahead" => self.runahead = value.trim().parse::<u8>().unwrap_or(0).min(4),
            "anyconsole.zoom" => self.view.zoom = value.trim().parse::<u16>().unwrap_or(100).clamp(100, 300),
            "anyconsole.align" => {
                self.view.align = match value.trim() {
                    "top" => Align::Top,
                    "bottom" => Align::Bottom,
                    _ => Align::Center,
                }
            }
            _ if key.starts_with("anyconsole.") => {} // chave futura do contrato
            _ => {
                self.overrides.insert(key.to_owned(), value.to_owned());
                self.updated = true;
            }
        }
    }

    /// SET_VARIABLES: o core declara uma variável. Redeclarar substitui.
    pub fn declare(&mut self, key: &str, spec: &str) {
        let (desc, values_part) = spec.split_once("; ").unwrap_or(("", spec));
        let values: Vec<String> = values_part.split('|').map(str::to_owned).collect();
        let default = values.first().cloned().unwrap_or_default();
        if !self.declared.contains_key(key) {
            self.order.push(key.to_owned());
        }
        self.declared.insert(key.to_owned(), Variable { desc: desc.to_owned(), default, values });
    }

    /// As variáveis que o core declarou, em JSON, pro menu do shell:
    /// `[{"key","desc","value","values":[...]}]`, na ordem do core.
    pub fn describe(&self) -> String {
        let mut items = Vec::new();
        for key in &self.order {
            let Some(var) = self.declared.get(key) else { continue };
            let value = match self.overrides.get(key) {
                Some(v) if var.values.iter().any(|x| x == v) => v,
                _ => &var.default,
            };
            let values: Vec<String> = var.values.iter().map(|v| json(v)).collect();
            items.push(format!(
                "{{\"key\":{},\"desc\":{},\"value\":{},\"values\":[{}]}}",
                json(key),
                json(&var.desc),
                json(value),
                values.join(",")
            ));
        }
        format!("[{}]", items.join(","))
    }

    /// GET_VARIABLE: o valor pedido pelo shell, se for um dos aceitos pelo
    /// core; senão o padrão do core.
    pub fn get(&mut self, key: &str) -> Option<&CStr> {
        let value = match (self.overrides.get(key), self.declared.get(key)) {
            (Some(v), Some(var)) if var.values.iter().any(|x| x == v) => v.clone(),
            (Some(v), None) => v.clone(),
            (_, Some(var)) => var.default.clone(),
            (None, None) => return None,
        };
        let c = CString::new(value).ok()?;
        self.answers.insert(key.to_owned(), c);
        self.answers.get(key).map(|c| c.as_c_str())
    }

    /// GET_VARIABLE_UPDATE: mudou alguma variável desde a última consulta?
    pub fn take_updated(&mut self) -> bool {
        std::mem::take(&mut self.updated)
    }

    /// Nova sessão: esquece o que o core anterior declarou.
    pub fn reset_core(&mut self) {
        self.declared.clear();
        self.order.clear();
        self.answers.clear();
        self.updated = false;
    }
}

/// Texto como string JSON (com as aspas).
pub(crate) fn json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Nome da cópia da ROM: o nome dado pelo shell, se a extensão for uma das
/// aceitas pelo core; senão "rom." com a primeira extensão aceita.
pub fn copy_name(rom_name: Option<&str>, valid_extensions: &str) -> String {
    let exts: Vec<String> =
        valid_extensions.split('|').map(|e| e.trim().to_ascii_lowercase()).filter(|e| !e.is_empty()).collect();
    if let Some(name) = rom_name {
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        let clean: String =
            base.chars().map(|c| if c.is_alphanumeric() || " ._-()[]".contains(c) { c } else { '_' }).collect();
        let ext = clean.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        if !clean.starts_with('.') && ext.is_some_and(|e| exts.is_empty() || exts.contains(&e)) {
            return clean;
        }
    }
    match exts.first() {
        Some(ext) => format!("rom.{ext}"),
        None => "rom.bin".into(),
    }
}

/// Nome de um arquivo extra do jogo (`ICore.addFile`) dentro da pasta da ROM.
/// Fica igual ao que o .cue/.m3u escreve (vírgula, acento, apóstrofo), só sem
/// pastas: nada sai da pasta do jogo. None se não sobrar um nome de arquivo.
pub fn extra_name(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim_end();
    if base.is_empty() || base == "." || base == ".." || base.contains('\0') {
        return None;
    }
    Some(base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_name_keeps_the_name_without_folders() {
        assert_eq!(extra_name("Jogo, The (USA) (Track 2).bin").as_deref(), Some("Jogo, The (USA) (Track 2).bin"));
        assert_eq!(extra_name("CD1/Jogo.cue").as_deref(), Some("Jogo.cue"));
        assert_eq!(extra_name("..\\..\\x.bin").as_deref(), Some("x.bin"));
        assert_eq!(extra_name(".."), None);
        assert_eq!(extra_name("pasta/"), None);
        assert_eq!(extra_name("a\0b"), None);
    }

    #[test]
    fn contract_options_toggle_flags() {
        let mut o = Options::default();
        assert!(o.audio && o.throttle && !o.capture);
        o.set("anyconsole.audio", "off");
        o.set("anyconsole.throttle", "OFF");
        o.set("anyconsole.capture", "on");
        assert!(!o.audio && !o.throttle && o.capture);
        o.set("anyconsole.futuro", "x");
        assert!(!o.take_updated(), "chave do contrato não é variável do core");
        assert!(!o.copy_rom);
        o.set("anyconsole.copy_rom", "on");
        assert!(o.copy_rom && !o.take_updated());
        assert_eq!(o.view, View::default());
        o.set("anyconsole.aspect", "16:9");
        assert_eq!(o.view.aspect, Aspect::Ratio(16.0 / 9.0));
        o.set("anyconsole.aspect", "square");
        assert_eq!(o.view.aspect, Aspect::Square);
        o.set("anyconsole.aspect", "x");
        assert_eq!(o.view.aspect, Aspect::Core);
        o.set("anyconsole.zoom", "500");
        assert_eq!(o.view.zoom, 300);
        o.set("anyconsole.align", "top");
        assert_eq!(o.view.align, Align::Top);
        o.set("anyconsole.scale", "integer");
        o.set("anyconsole.filter", "sharp");
        assert_eq!((o.view.scale, o.view.sharp), (Scale::Integer, true));
        o.set("anyconsole.scale", "?");
        assert_eq!(o.view.scale, Scale::Fit);
        assert!(!o.take_updated());
    }

    #[test]
    fn core_variables_use_default_until_overridden() {
        let mut o = Options::default();
        o.declare("mgba_skip_bios", "Pular a BIOS; OFF|ON");
        assert_eq!(o.get("mgba_skip_bios").unwrap().to_str().unwrap(), "OFF");
        o.set("mgba_skip_bios", "ON");
        assert!(o.take_updated());
        assert!(!o.take_updated());
        assert_eq!(o.get("mgba_skip_bios").unwrap().to_str().unwrap(), "ON");
    }

    #[test]
    fn describe_lists_variables_in_order_with_current_value() {
        let mut o = Options::default();
        o.declare("b_opt", "Segunda \"aspas\"; x|y");
        o.declare("a_opt", "Primeira; 1|2|3");
        o.declare("b_opt", "Segunda \"aspas\"; x|y");
        o.set("a_opt", "3");
        o.set("b_opt", "inválido");
        assert_eq!(
            o.describe(),
            r#"[{"key":"b_opt","desc":"Segunda \"aspas\"","value":"x","values":["x","y"]},{"key":"a_opt","desc":"Primeira","value":"3","values":["1","2","3"]}]"#
        );
        o.reset_core();
        assert_eq!(o.describe(), "[]");
    }

    #[test]
    fn invalid_override_falls_back_to_default() {
        let mut o = Options::default();
        o.declare("x", "X; a|b");
        o.set("x", "c");
        assert_eq!(o.get("x").unwrap().to_str().unwrap(), "a");
        assert!(o.get("nao_declarada").is_none());
    }

    #[test]
    fn speed_parses_and_clamps() {
        let mut o = Options::default();
        assert_eq!(o.speed, 1.0);
        o.set("anyconsole.speed", "2");
        assert_eq!(o.speed, 2.0);
        o.set("anyconsole.speed", " 0.5 ");
        assert_eq!(o.speed, 0.5);
        o.set("anyconsole.speed", "100");
        assert_eq!(o.speed, 16.0);
        for bad in ["0", "-1", "NaN", "rápido"] {
            o.set("anyconsole.speed", bad);
            assert_eq!(o.speed, 1.0, "{bad}");
        }
    }

    #[test]
    fn copy_name_keeps_valid_name() {
        assert_eq!(copy_name(Some("Jogo (BR).nes"), "fds|nes|unf"), "Jogo (BR).nes");
        assert_eq!(copy_name(Some("/x/y/Jogo.NES"), "fds|nes"), "Jogo.NES");
    }

    #[test]
    fn copy_name_falls_back_to_core_extension() {
        assert_eq!(copy_name(Some("jogo.zip"), "fds|nes"), "rom.fds");
        assert_eq!(copy_name(None, "nes"), "rom.nes");
        assert_eq!(copy_name(Some(".nes"), "nes"), "rom.nes");
        assert_eq!(copy_name(None, ""), "rom.bin");
        assert_eq!(copy_name(Some("a/../b?.gb"), ""), "b_.gb");
    }
}
