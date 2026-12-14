//! Which keyboard key plays which game button (player 1). The user changes it in
//! Options; the keys that move around the app don't go through here and never change.
//!
//! Keys are named by their physical position, with the W3C `code` names
//! (`KeyZ`, `ArrowUp`...), so a map works with any layout. `input` turns the
//! window's key into one of these names.

/// The game buttons, in the order Options lists them (`ICore.BUTTON_*` names).
pub const BUTTONS: [&str; 14] = ["UP", "DOWN", "LEFT", "RIGHT", "A", "B", "X", "Y", "L", "R", "L2", "R2", "START", "SELECT"];

/// The keys each button had before they could be changed, in [`BUTTONS`] order.
pub const DEFAULTS: [&str; 14] =
    ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "KeyZ", "KeyX", "KeyA", "KeyS", "KeyQ", "KeyW", "Digit1", "Digit3", "Enter", "Backspace"];

/// Keys the app keeps for itself in game: the menu, fast forward and full screen
/// (Alt+Enter is full screen too, see [`capture`]).
pub const RESERVED: [&str; 3] = ["Escape", "Space", "F11"];

/// Keys a button can take. Others (Alt, the Windows key, media keys...) are left
/// alone: Windows or the app already uses them.
pub const KEYS: &[&str] = &[
    "KeyA", "KeyB", "KeyC", "KeyD", "KeyE", "KeyF", "KeyG", "KeyH", "KeyI", "KeyJ", "KeyK", "KeyL", "KeyM", "KeyN", "KeyO", "KeyP", "KeyQ", "KeyR",
    "KeyS", "KeyT", "KeyU", "KeyV", "KeyW", "KeyX", "KeyY", "KeyZ", "Digit0", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7",
    "Digit8", "Digit9", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Enter", "Backspace", "Tab", "ShiftLeft", "ShiftRight", "ControlLeft",
    "ControlRight", "Backquote", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Comma", "Period", "Slash",
    "IntlBackslash", "IntlRo", "Insert", "Delete", "Home", "End", "PageUp", "PageDown", "Numpad0", "Numpad1", "Numpad2", "Numpad3", "Numpad4",
    "Numpad5", "Numpad6", "Numpad7", "Numpad8", "Numpad9", "NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal", "F1",
    "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F12",
];

/// The name a key is kept under: the two Enter keys count as one, as they always did.
fn same_key(name: &str) -> &str {
    if name == "NumpadEnter" { "Enter" } else { name }
}

/// `name` as a key a button can take (from [`KEYS`]), or `None` for a reserved or
/// unknown key.
pub fn bindable(name: &str) -> Option<&'static str> {
    let name = same_key(name);
    KEYS.iter().find(|k| **k == name).copied()
}

/// What a key does while Options waits for the new key of a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    /// Esc: stop waiting, nothing changes.
    Cancel,
    /// One of the app's keys: it can't be taken.
    Reserved,
    /// A key no button can take (Alt, Caps Lock...): keep waiting.
    Ignore,
    /// The new key.
    Key(&'static str),
}

/// The key `name` was pressed (`alt`: with Alt held) while waiting for a new key.
pub fn capture(name: &str, alt: bool) -> Capture {
    match name {
        "Escape" => Capture::Cancel,
        "Enter" if alt => Capture::Reserved,
        _ if RESERVED.contains(&name) => Capture::Reserved,
        _ => bindable(name).map_or(Capture::Ignore, Capture::Key),
    }
}

/// One key per button, never the same key on two buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keymap {
    keys: [&'static str; 14],
}

impl Default for Keymap {
    fn default() -> Keymap {
        Keymap { keys: DEFAULTS }
    }
}

impl Keymap {
    /// The key of `BUTTONS[i]`.
    pub fn key(&self, i: usize) -> &'static str {
        self.keys[i]
    }

    /// The button (`ICore` name) the key `name` plays, if any.
    pub fn button(&self, name: &str) -> Option<&'static str> {
        let name = same_key(name);
        self.keys.iter().position(|k| *k == name).map(|i| BUTTONS[i])
    }

    /// Gives `key` to `BUTTONS[i]`. A button that had it takes `i`'s old key, so two
    /// buttons never share one; returns that button's index.
    pub fn assign(&mut self, i: usize, key: &'static str) -> Option<usize> {
        let old = self.keys[i];
        let other = self.keys.iter().position(|k| *k == key).filter(|&j| j != i);
        if let Some(j) = other {
            self.keys[j] = old;
        }
        self.keys[i] = key;
        other
    }

    /// Back to [`DEFAULTS`]. False if it already was.
    pub fn reset(&mut self) -> bool {
        let changed = self.keys != DEFAULTS;
        self.keys = DEFAULTS;
        changed
    }

    /// From what a file says, button name to key name. Starts from the defaults and
    /// gives each button its key in [`BUTTONS`] order, so a map saved by [`Keymap::pairs`]
    /// comes back the same. An unknown button, an unknown or reserved key or a value that
    /// isn't text is left out: that button keeps its default.
    pub fn from_pairs<'a>(get: impl Fn(&str) -> Option<&'a str>) -> Keymap {
        let mut map = Keymap::default();
        for (i, b) in BUTTONS.iter().enumerate() {
            if let Some(key) = get(b).and_then(bindable) {
                map.assign(i, key);
            }
        }
        map
    }

    /// Button name and key name, in [`BUTTONS`] order (what the file keeps).
    pub fn pairs(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        BUTTONS.iter().copied().zip(self.keys.iter().copied())
    }
}

/// Which of a pair of keys (Shift, Ctrl) it is, for the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    None,
    Left,
    Right,
}

/// What the screen shows for a key: the letter or symbol on a US keyboard, and its
/// side. Words that change with the language (left, right) come from `i18n`.
pub fn label(name: &str) -> (String, Side) {
    let side = if name.ends_with("Left") && !name.starts_with("Arrow") && !name.starts_with("Bracket") {
        Side::Left
    } else if name.ends_with("Right") && !name.starts_with("Arrow") && !name.starts_with("Bracket") {
        Side::Right
    } else {
        Side::None
    };
    let text = match name {
        "ArrowUp" => "↑".into(),
        "ArrowDown" => "↓".into(),
        "ArrowLeft" => "←".into(),
        "ArrowRight" => "→".into(),
        "ShiftLeft" | "ShiftRight" => "Shift".into(),
        "ControlLeft" | "ControlRight" => "Ctrl".into(),
        "Backquote" => "`".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "BracketLeft" => "[".into(),
        "BracketRight" => "]".into(),
        "Backslash" | "IntlBackslash" => "\\".into(),
        "IntlRo" => "/".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        "PageUp" => "Page Up".into(),
        "PageDown" => "Page Down".into(),
        "NumpadAdd" => "Num +".into(),
        "NumpadSubtract" => "Num -".into(),
        "NumpadMultiply" => "Num *".into(),
        "NumpadDivide" => "Num /".into(),
        "NumpadDecimal" => "Num .".into(),
        _ => {
            if let Some(n) = name.strip_prefix("Numpad") {
                format!("Num {n}")
            } else {
                name.strip_prefix("Key").or_else(|| name.strip_prefix("Digit")).unwrap_or(name).to_string()
            }
        }
    };
    (text, side)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(button: &str) -> usize {
        BUTTONS.iter().position(|b| *b == button).unwrap()
    }

    #[test]
    fn the_defaults_are_the_old_fixed_keys() {
        let map = Keymap::default();
        let want = [
            ("ArrowUp", "UP"),
            ("ArrowDown", "DOWN"),
            ("ArrowLeft", "LEFT"),
            ("ArrowRight", "RIGHT"),
            ("KeyZ", "A"),
            ("KeyX", "B"),
            ("KeyA", "X"),
            ("KeyS", "Y"),
            ("KeyQ", "L"),
            ("KeyW", "R"),
            ("Digit1", "L2"),
            ("Digit3", "R2"),
            ("Enter", "START"),
            ("NumpadEnter", "START"),
            ("Backspace", "SELECT"),
        ];
        for (key, button) in want {
            assert_eq!(map.button(key), Some(button), "{key}");
        }
        assert_eq!(map.button("KeyM"), None);
        assert_eq!(map.button("Space"), None);
        for k in DEFAULTS {
            assert!(bindable(k).is_some(), "{k} can be given back");
        }
    }

    #[test]
    fn remapping_moves_the_button_to_the_new_key() {
        let mut map = Keymap::default();
        assert_eq!(map.assign(index("A"), "KeyJ"), None, "a free key: nothing else moves");
        assert_eq!(map.button("KeyJ"), Some("A"));
        assert_eq!(map.button("KeyZ"), None, "the old key plays nothing now");
        assert_eq!(map.key(index("A")), "KeyJ");
        // The same key again changes nothing.
        let before = map;
        assert_eq!(map.assign(index("A"), "KeyJ"), None);
        assert_eq!(map, before);
    }

    #[test]
    fn a_key_in_use_swaps_with_the_old_one() {
        let mut map = Keymap::default();
        // B gets A's key (Z): A takes B's old key (X).
        assert_eq!(map.assign(index("B"), "KeyZ"), Some(index("A")));
        assert_eq!(map.button("KeyZ"), Some("B"));
        assert_eq!(map.button("KeyX"), Some("A"));
        // Still one key per button.
        let mut keys: Vec<_> = map.pairs().map(|(_, k)| k).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), BUTTONS.len());
        // The numeric keypad's Enter is the same key as Enter.
        assert_eq!(map.assign(index("A"), bindable("NumpadEnter").unwrap()), Some(index("START")));
        assert_eq!(map.button("NumpadEnter"), Some("A"));
        assert_eq!(map.key(index("START")), "KeyX");
    }

    #[test]
    fn reserved_keys_cant_be_taken() {
        assert_eq!(capture("Escape", false), Capture::Cancel);
        assert_eq!(capture("F11", false), Capture::Reserved);
        assert_eq!(capture("Space", false), Capture::Reserved);
        assert_eq!(capture("Enter", true), Capture::Reserved, "Alt+Enter");
        assert_eq!(capture("Enter", false), Capture::Key("Enter"));
        assert_eq!(capture("NumpadEnter", false), Capture::Key("Enter"));
        assert_eq!(capture("KeyK", true), Capture::Key("KeyK"));
        assert_eq!(capture("AltLeft", false), Capture::Ignore);
        assert_eq!(capture("CapsLock", false), Capture::Ignore);
        for k in RESERVED {
            assert!(bindable(k).is_none(), "{k}");
            assert!(!KEYS.contains(&k), "{k}");
        }
        assert!(bindable("Escape").is_none());
    }

    #[test]
    fn reset_brings_the_defaults_back() {
        let mut map = Keymap::default();
        assert!(!map.reset(), "already the defaults");
        map.assign(index("START"), "KeyP");
        map.assign(index("UP"), "KeyI");
        assert!(map.reset());
        assert_eq!(map, Keymap::default());
    }

    #[test]
    fn pairs_round_trip() {
        let mut map = Keymap::default();
        map.assign(index("A"), "KeyX");
        map.assign(index("UP"), "KeyI");
        map.assign(index("SELECT"), "ShiftRight");
        map.assign(index("L2"), "Enter");
        let saved: Vec<_> = map.pairs().collect();
        let back = Keymap::from_pairs(|b| saved.iter().find(|(x, _)| *x == b).map(|(_, k)| *k));
        assert_eq!(back, map);
    }

    #[test]
    fn broken_pairs_keep_the_defaults() {
        assert_eq!(Keymap::from_pairs(|_| None), Keymap::default());
        let bad = |b: &str| match b {
            "A" => Some("Escape"),
            "B" => Some("Space"),
            "X" => Some("NotAKey"),
            "Y" => Some(""),
            "UP" => Some("KeyI"),
            _ => None,
        };
        let map = Keymap::from_pairs(bad);
        let mut want = Keymap::default();
        want.assign(index("UP"), "KeyI");
        assert_eq!(map, want, "only the usable entry counts");
        // Two buttons on one key: the later one keeps it, the earlier one takes its key.
        let twice = Keymap::from_pairs(|b| matches!(b, "A" | "B").then_some("KeyK"));
        assert_eq!(twice.button("KeyK"), Some("B"));
        assert_eq!(twice.button("KeyX"), Some("A"));
    }

    #[test]
    fn labels() {
        assert_eq!(label("KeyZ"), ("Z".into(), Side::None));
        assert_eq!(label("Digit1"), ("1".into(), Side::None));
        assert_eq!(label("ArrowLeft"), ("←".into(), Side::None));
        assert_eq!(label("BracketLeft"), ("[".into(), Side::None));
        assert_eq!(label("ShiftLeft"), ("Shift".into(), Side::Left));
        assert_eq!(label("ControlRight"), ("Ctrl".into(), Side::Right));
        assert_eq!(label("Numpad4"), ("Num 4".into(), Side::None));
        assert_eq!(label("Enter"), ("Enter".into(), Side::None));
        assert_eq!(label("F5"), ("F5".into(), Side::None));
        // Every key has a label that isn't its code name.
        for k in KEYS {
            let (text, _) = label(k);
            assert!(!text.is_empty() && !text.starts_with("Key") && !text.starts_with("Digit"), "{k}");
        }
    }
}
