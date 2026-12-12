// SPDX-License-Identifier: MPL-2.0
//! Session options: the contract ones (`anyconsole.*`, sent by the shell through
//! `ICore.setOption`) and the libretro core's variables (SET_VARIABLES /
//! GET_VARIABLE).
//!
//! Modern cores declare options with SET_CORE_OPTIONS(_V2), but all the ones
//! using `libretro_core_options.h` fall back to SET_VARIABLES when the frontend
//! answers that it doesn't know GET_CORE_OPTIONS_VERSION. That's what we do.

use std::collections::HashMap;
use std::ffi::{CStr, CString};

/// How the image fills the screen (`anyconsole.scale`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scale {
    /// The largest size that fits, keeping the aspect ratio (bars on the leftover space).
    #[default]
    Fit,
    /// The largest integer multiple of the original size that fits.
    Integer,
    /// The whole screen, without keeping the aspect ratio.
    Stretch,
}

/// Aspect ratio of the image (`anyconsole.aspect`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Aspect {
    /// The one the core reports (4:3 on a 640x448 PS2); with no info, the pixels'.
    #[default]
    Core,
    /// Square pixels: the aspect ratio of the frame size.
    Square,
    /// Fixed width / height (4:3, 16:9...).
    Ratio(f32),
}

/// Where the image sits when there is vertical screen to spare (`anyconsole.align`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Center,
    /// Stuck to the top: in portrait, the controller sits below without covering the game.
    Top,
    Bottom,
}

/// Screen effect (`anyconsole.effect`): imitates the console's screen. Needs
/// enlarged pixels (no effect on a screen that's too small) and doesn't apply
/// with Vulkan, which only copies the image.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Effect {
    #[default]
    None,
    /// Dark lines between the game's lines, like on a CRT TV.
    Scanlines,
    /// Dark grid between the pixels, like on a handheld's LCD screen.
    Lcd,
}

/// Image presentation: size, filter (`anyconsole.filter`),
/// aspect ratio, zoom and alignment.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub scale: Scale,
    /// Sharp pixels (nearest neighbour) instead of smoothed ones.
    pub sharp: bool,
    pub aspect: Aspect,
    /// Zoom in % (`anyconsole.zoom`, 100 to 300): crops the frame's edges,
    /// centered, and enlarges the rest (removes old games' black border).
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

/// Variable declared by the core: "Description; value1|value2|...".
struct Variable {
    /// The text before the "; " (e.g. "Pular a BIOS").
    desc: String,
    default: String,
    values: Vec<String>,
}

pub struct Options {
    /// No sound output (tests, silent mode).
    pub audio: bool,
    /// Holds the emulation at real speed.
    pub throttle: bool,
    /// Capture Surface: no bars and always RGBX_8888.
    pub capture: bool,
    /// Name of the game file, to know the extension (the fd doesn't tell).
    pub rom_name: Option<String>,
    /// Copies the ROM to the cache even if the core asked for the VFS. Set by the
    /// plugin, not the shell: for cores that open the game folder outside the VFS
    /// (DOSBox Pure mounts the folder as drive C: with the normal file system).
    pub copy_rom: bool,
    /// Image size and filter; apply right away.
    pub view: View,
    /// Game speed (`anyconsole.speed`): 1 normal, 2 fast forward, 0.5
    /// slow motion. Other than 1, the sound is muted (but see [`Self::fast_audio`]).
    pub speed: f32,
    /// Sound in fast forward too (`anyconsole.fast_audio`): pieces of it, at
    /// their own pitch. Slow motion and rewind stay silent.
    pub fast_audio: bool,
    /// Rewind tape on (`anyconsole.rewind`): keeps the recent states.
    pub rewind: bool,
    /// Rewinding right now (`anyconsole.rewinding`, the button held down).
    pub rewinding: bool,
    /// Run-ahead frames (`anyconsole.runahead`, 0 to 4): less lag, more processing.
    pub runahead: u8,
    /// Controller type on every port (`anyconsole.device`): a libretro device
    /// id, the core's own subclasses included (Dolphin: 513 is the sideways Wii
    /// Remote). 0 is the plain joypad.
    pub device: u32,
    /// The phone's motion reaches the core (`anyconsole.motion`): the sensor
    /// interface says yes for player 1.
    pub motion: bool,
    /// Values the shell asked for core variables.
    overrides: HashMap<String, String>,
    declared: HashMap<String, Variable>,
    /// Order in which the core declared them (its menu order).
    order: Vec<String>,
    /// Value handed to the core through GET_VARIABLE. The pointer must stay
    /// valid after the call, so the CString lives here.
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
            fast_audio: false,
            rewind: false,
            rewinding: false,
            runahead: 0,
            device: 0,
            motion: false,
            overrides: HashMap::new(),
            declared: HashMap::new(),
            order: Vec::new(),
            answers: HashMap::new(),
            updated: false,
        }
    }
}

/// "core", "square" or "W:H" (4:3, 16:9...). Anything else means the core's.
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

/// "2", "0.5"... from 0.1 to 16; anything else is 1.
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
    /// Option coming from the shell.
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
            "anyconsole.fast_audio" => self.fast_audio = on(value),
            "anyconsole.rewind" => self.rewind = on(value),
            "anyconsole.rewinding" => self.rewinding = on(value),
            "anyconsole.runahead" => self.runahead = value.trim().parse::<u8>().unwrap_or(0).min(4),
            "anyconsole.device" => self.device = value.trim().parse::<u32>().unwrap_or(0),
            "anyconsole.motion" => self.motion = on(value),
            "anyconsole.zoom" => self.view.zoom = value.trim().parse::<u16>().unwrap_or(100).clamp(100, 300),
            "anyconsole.align" => {
                self.view.align = match value.trim() {
                    "top" => Align::Top,
                    "bottom" => Align::Bottom,
                    _ => Align::Center,
                }
            }
            _ if key.starts_with("anyconsole.") => {} // future contract key
            _ => {
                self.overrides.insert(key.to_owned(), value.to_owned());
                self.updated = true;
            }
        }
    }

    /// SET_VARIABLES: the core declares a variable. Redeclaring replaces it.
    pub fn declare(&mut self, key: &str, spec: &str) {
        let (desc, values_part) = spec.split_once("; ").unwrap_or(("", spec));
        let values: Vec<String> = values_part.split('|').map(str::to_owned).collect();
        let default = values.first().cloned().unwrap_or_default();
        if !self.declared.contains_key(key) {
            self.order.push(key.to_owned());
        }
        self.declared.insert(key.to_owned(), Variable { desc: desc.to_owned(), default, values });
    }

    /// The variables the core declared, as JSON, for the shell's menu:
    /// `[{"key","desc","value","values":[...]}]`, in the core's order.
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

    /// GET_VARIABLE: the value the shell asked for, if it is one the core
    /// accepts; otherwise the core's default.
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

    /// GET_VARIABLE_UPDATE: did any variable change since the last query?
    pub fn take_updated(&mut self) -> bool {
        std::mem::take(&mut self.updated)
    }

    /// New session: forgets what the previous core declared.
    pub fn reset_core(&mut self) {
        self.declared.clear();
        self.order.clear();
        self.answers.clear();
        self.updated = false;
    }
}

/// Text as a JSON string (with the quotes).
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

/// Name of the ROM copy: the name given by the shell, if its extension is one
/// the core accepts; otherwise "rom." with the first accepted extension.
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

/// Name of an extra game file (`ICore.addFile`) inside the ROM folder.
/// Stays as the .cue/.m3u writes it (comma, accent, apostrophe), just without
/// folders: nothing leaves the game folder. None if no file name is left.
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
    fn sound_in_fast_forward() {
        let mut o = Options::default();
        assert!(!o.fast_audio);
        o.set("anyconsole.fast_audio", "on");
        assert!(o.fast_audio);
        o.set("anyconsole.fast_audio", "off");
        assert!(!o.fast_audio);
    }

    #[test]
    fn controller_type_and_motion() {
        let mut o = Options::default();
        assert_eq!((o.device, o.motion), (0, false));
        o.set("anyconsole.device", "513");
        o.set("anyconsole.motion", "on");
        assert_eq!((o.device, o.motion), (513, true));
        o.set("anyconsole.device", "nope");
        assert_eq!(o.device, 0);
        assert!(!o.take_updated(), "contract keys are not core variables");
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
