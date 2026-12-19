//! Input: keyboard (through the iced window) and XInput controllers (Xbox and
//! compatibles). A thread reads the controllers at 250 Hz from app start to end:
//! - with a game running, merges controller and keyboard into an
//!   `ICore.BUTTON_*` mask per port and writes it to the core's channel;
//! - always keeps player 1's mask in [`Shared::pad0`], which the
//!   UI uses to navigate (library, game menu).
//!
//! ICore layout (Android's): A at the bottom, B on the right, X on the left,
//! Y on top, same as the Xbox controller. Keyboard (by the key's physical
//! position, works with any layout), until the user changes it in Options
//! (see `crate::keymap`):
//!
//! | Key | Button |
//! |---|---|
//! | arrows | d-pad |
//! | Z / X / A / S | A / B / X / Y |
//! | Q / W | L1 / R1 |
//! | 1 / 3 | L2 / R2 |
//! | Enter / Backspace | Start / Select |
//! | Esc | game menu (always) |

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyconsole_ipc::{Channel, PadState, now_ns};
use anyconsole_winhost::buttons::bit;
use iced::keyboard::key::{Code, Physical};

use crate::keymap::Keymap;

/// The window's keys by their `keymap` name: every key a button can take
/// (`keymap::KEYS`), plus the ones Options needs to tell apart (the reserved keys
/// and the keypad's Enter).
const CODES: &[(Code, &str)] = &[
    (Code::KeyA, "KeyA"),
    (Code::KeyB, "KeyB"),
    (Code::KeyC, "KeyC"),
    (Code::KeyD, "KeyD"),
    (Code::KeyE, "KeyE"),
    (Code::KeyF, "KeyF"),
    (Code::KeyG, "KeyG"),
    (Code::KeyH, "KeyH"),
    (Code::KeyI, "KeyI"),
    (Code::KeyJ, "KeyJ"),
    (Code::KeyK, "KeyK"),
    (Code::KeyL, "KeyL"),
    (Code::KeyM, "KeyM"),
    (Code::KeyN, "KeyN"),
    (Code::KeyO, "KeyO"),
    (Code::KeyP, "KeyP"),
    (Code::KeyQ, "KeyQ"),
    (Code::KeyR, "KeyR"),
    (Code::KeyS, "KeyS"),
    (Code::KeyT, "KeyT"),
    (Code::KeyU, "KeyU"),
    (Code::KeyV, "KeyV"),
    (Code::KeyW, "KeyW"),
    (Code::KeyX, "KeyX"),
    (Code::KeyY, "KeyY"),
    (Code::KeyZ, "KeyZ"),
    (Code::Digit0, "Digit0"),
    (Code::Digit1, "Digit1"),
    (Code::Digit2, "Digit2"),
    (Code::Digit3, "Digit3"),
    (Code::Digit4, "Digit4"),
    (Code::Digit5, "Digit5"),
    (Code::Digit6, "Digit6"),
    (Code::Digit7, "Digit7"),
    (Code::Digit8, "Digit8"),
    (Code::Digit9, "Digit9"),
    (Code::ArrowUp, "ArrowUp"),
    (Code::ArrowDown, "ArrowDown"),
    (Code::ArrowLeft, "ArrowLeft"),
    (Code::ArrowRight, "ArrowRight"),
    (Code::Enter, "Enter"),
    (Code::NumpadEnter, "NumpadEnter"),
    (Code::Backspace, "Backspace"),
    (Code::Tab, "Tab"),
    (Code::ShiftLeft, "ShiftLeft"),
    (Code::ShiftRight, "ShiftRight"),
    (Code::ControlLeft, "ControlLeft"),
    (Code::ControlRight, "ControlRight"),
    (Code::Backquote, "Backquote"),
    (Code::Minus, "Minus"),
    (Code::Equal, "Equal"),
    (Code::BracketLeft, "BracketLeft"),
    (Code::BracketRight, "BracketRight"),
    (Code::Backslash, "Backslash"),
    (Code::Semicolon, "Semicolon"),
    (Code::Quote, "Quote"),
    (Code::Comma, "Comma"),
    (Code::Period, "Period"),
    (Code::Slash, "Slash"),
    (Code::IntlBackslash, "IntlBackslash"),
    (Code::IntlRo, "IntlRo"),
    (Code::Insert, "Insert"),
    (Code::Delete, "Delete"),
    (Code::Home, "Home"),
    (Code::End, "End"),
    (Code::PageUp, "PageUp"),
    (Code::PageDown, "PageDown"),
    (Code::Numpad0, "Numpad0"),
    (Code::Numpad1, "Numpad1"),
    (Code::Numpad2, "Numpad2"),
    (Code::Numpad3, "Numpad3"),
    (Code::Numpad4, "Numpad4"),
    (Code::Numpad5, "Numpad5"),
    (Code::Numpad6, "Numpad6"),
    (Code::Numpad7, "Numpad7"),
    (Code::Numpad8, "Numpad8"),
    (Code::Numpad9, "Numpad9"),
    (Code::NumpadAdd, "NumpadAdd"),
    (Code::NumpadSubtract, "NumpadSubtract"),
    (Code::NumpadMultiply, "NumpadMultiply"),
    (Code::NumpadDivide, "NumpadDivide"),
    (Code::NumpadDecimal, "NumpadDecimal"),
    (Code::F1, "F1"),
    (Code::F2, "F2"),
    (Code::F3, "F3"),
    (Code::F4, "F4"),
    (Code::F5, "F5"),
    (Code::F6, "F6"),
    (Code::F7, "F7"),
    (Code::F8, "F8"),
    (Code::F9, "F9"),
    (Code::F10, "F10"),
    (Code::F11, "F11"),
    (Code::F12, "F12"),
    (Code::Escape, "Escape"),
    (Code::Space, "Space"),
];

/// The `keymap` name of a physical key. `None`: a key Options doesn't know.
pub fn key_name(key: &Physical) -> Option<&'static str> {
    let Physical::Code(code) = key else { return None };
    CODES.iter().find(|(c, _)| c == code).map(|(_, n)| *n)
}

/// ICore button for a physical key, with the user's keys.
pub fn key_button(keys: &Keymap, key: &Physical) -> Option<u32> {
    key_name(key).and_then(|n| keys.button(n)).and_then(bit)
}

pub fn button(name: &str) -> u32 {
    bit(name).unwrap_or(0)
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct XInputState {
    packet: u32,
    gamepad: XInputGamepad,
}

#[link(name = "xinput")]
unsafe extern "system" {
    fn XInputGetState(user: u32, state: *mut XInputState) -> u32;
}

const XINPUT_BUTTONS: [(u16, &str); 14] = [
    (0x0001, "UP"),
    (0x0002, "DOWN"),
    (0x0004, "LEFT"),
    (0x0008, "RIGHT"),
    (0x0010, "START"),
    (0x0020, "SELECT"),
    (0x0040, "L3"),
    (0x0080, "R3"),
    (0x0100, "L"),
    (0x0200, "R"),
    (0x1000, "A"),
    (0x2000, "B"),
    (0x4000, "X"),
    (0x8000, "Y"),
];
const TRIGGER_THRESHOLD: u8 = 30;
/// Left stick dead zone before it turns into d-pad (~35%).
const STICK_THRESHOLD: i16 = 11_500;

/// ICore mask from the state of an XInput controller.
fn pad_mask(g: &XInputGamepad) -> u32 {
    let mut m = XINPUT_BUTTONS.iter().filter(|(x, _)| g.buttons & x != 0).fold(0, |m, (_, n)| m | button(n));
    if g.left_trigger > TRIGGER_THRESHOLD {
        m |= button("L2");
    }
    if g.right_trigger > TRIGGER_THRESHOLD {
        m |= button("R2");
    }
    // The left stick also drives the d-pad (2D games and menus).
    let dirs = [
        (g.thumb_ly > STICK_THRESHOLD, "UP"),
        (g.thumb_ly < -STICK_THRESHOLD, "DOWN"),
        (g.thumb_lx < -STICK_THRESHOLD, "LEFT"),
        (g.thumb_lx > STICK_THRESHOLD, "RIGHT"),
    ];
    dirs.iter().filter(|(on, _)| *on).fold(m, |m, (_, n)| m | button(n))
}

/// State shared between the UI and the controller thread.
#[derive(Default)]
pub struct Shared {
    /// Game keys pressed in the window (player 1).
    pub keyboard: AtomicU32,
    /// Player 1's controller (without the keyboard), to navigate the UI.
    pub pad0: AtomicU32,
    /// Channel of the running game. `None` outside a game.
    pub channel: Mutex<Option<Arc<Channel>>>,
    /// Game menu open: the core gets everything released.
    pub paused: AtomicBool,
    /// Select + Start on the controller, or Esc: open the game menu.
    pub menu: AtomicBool,
    /// The UI is animating: send ticks at 60 Hz.
    pub tick: AtomicBool,
}

fn write(channel: &Channel, port: usize, buttons: u32) {
    channel.write(port, &PadState { time_ns: now_ns(), buttons, axes: [0.0; 6], ..Default::default() });
}

/// Loop of the controller thread (runs until the process ends).
pub fn run(shared: Arc<Shared>) {
    let combo = button("SELECT") | button("START");
    let mut combo_held = false;
    let mut connected = [true; 4];
    let mut tick = 0u32;
    let mut last = [u32::MAX; 4];
    let mut last_channel: Option<Arc<Channel>> = None;
    loop {
        let mut masks = [0u32; 4];
        for (user, m) in masks.iter_mut().enumerate() {
            // Empty port: polling is slow, so only once per second.
            if !connected[user] && tick % 250 != 0 {
                continue;
            }
            let mut st = XInputState::default();
            // SAFETY: `st` is a valid XINPUT_STATE; user 0..3.
            connected[user] = unsafe { XInputGetState(user as u32, &mut st) } == 0;
            if connected[user] {
                *m = pad_mask(&st.gamepad);
            }
        }
        tick = tick.wrapping_add(1);
        shared.pad0.store(masks[0], Ordering::Relaxed);

        let channel = shared.channel.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(ch) = &channel {
            if last_channel.as_ref().is_none_or(|l| !Arc::ptr_eq(l, ch)) {
                last = [u32::MAX; 4]; // new game: write everything again
            }
            masks[0] |= shared.keyboard.load(Ordering::Relaxed);
            let pressed = masks[0] & combo == combo;
            if pressed && !combo_held {
                shared.menu.store(true, Ordering::Relaxed);
            }
            combo_held = pressed;
            let paused = shared.paused.load(Ordering::Relaxed);
            for (port, &m) in masks.iter().enumerate() {
                // Menu open (or its combo pressed): the game sees nothing.
                let m = if paused || (port == 0 && pressed) { 0 } else { m };
                if m != last[port] {
                    write(ch, port, m);
                    last[port] = m;
                }
            }
        }
        last_channel = channel;
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Buttons that were just pressed, with repeat while held (to navigate
/// lists with the d-pad).
#[derive(Default)]
pub struct Repeat {
    prev: u32,
    held_ms: u32,
}

impl Repeat {
    const FIRST_MS: u32 = 400;
    const EVERY_MS: u32 = 120;

    /// Current `mask`, `dt_ms` since the last call. Returns the buttons to handle.
    pub fn step(&mut self, mask: u32, dt_ms: u32) -> u32 {
        let fresh = mask & !self.prev;
        let dirs = button("UP") | button("DOWN") | button("LEFT") | button("RIGHT");
        let held = mask & self.prev & dirs;
        let mut out = fresh;
        if held != 0 && fresh == 0 {
            let before = self.held_ms;
            self.held_ms += dt_ms;
            let n = |t: u32| if t < Self::FIRST_MS { 0 } else { 1 + (t - Self::FIRST_MS) / Self::EVERY_MS };
            if n(self.held_ms) > n(before) {
                out |= held;
            }
        } else {
            self.held_ms = 0;
        }
        self.prev = mask;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_pad_map_to_icore() {
        let keys = Keymap::default();
        assert_eq!(key_button(&keys, &Physical::Code(Code::KeyZ)), bit("A"));
        assert_eq!(key_button(&keys, &Physical::Code(Code::Enter)), bit("START"));
        assert_eq!(key_button(&keys, &Physical::Code(Code::NumpadEnter)), bit("START"));
        assert_eq!(key_button(&keys, &Physical::Code(Code::KeyM)), None);

        let g = XInputGamepad { buttons: 0x1000 | 0x0008, right_trigger: 200, thumb_ly: 20_000, ..Default::default() };
        let want = ["A", "RIGHT", "R2", "UP"].iter().fold(0, |m, n| m | button(n));
        assert_eq!(pad_mask(&g), want);
        assert_eq!(pad_mask(&XInputGamepad { thumb_lx: -5000, left_trigger: 10, ..Default::default() }), 0);
    }

    #[test]
    fn the_users_keys_reach_the_game() {
        let mut keys = Keymap::default();
        let b = crate::keymap::BUTTONS.iter().position(|b| *b == "B").unwrap();
        keys.assign(b, "KeyZ");
        assert_eq!(key_button(&keys, &Physical::Code(Code::KeyZ)), bit("B"));
        assert_eq!(key_button(&keys, &Physical::Code(Code::KeyX)), bit("A"), "swapped");
    }

    #[test]
    fn every_key_a_button_takes_has_a_code() {
        for k in crate::keymap::KEYS {
            assert_eq!(CODES.iter().filter(|(_, n)| n == k).count(), 1, "{k}");
        }
        for (_, n) in CODES {
            assert!(
                crate::keymap::KEYS.contains(n) || crate::keymap::RESERVED.contains(n) || *n == "NumpadEnter",
                "{n}: a name Options doesn't know"
            );
        }
        assert_eq!(key_name(&Physical::Code(Code::CapsLock)), None);
    }

    #[test]
    fn repeat_fires_on_press_then_after_a_delay() {
        let (down, a) = (button("DOWN"), button("A"));
        let mut r = Repeat::default();
        assert_eq!(r.step(down, 16), down, "aperto");
        let fired: u32 = (0..40).map(|_| r.step(down, 16)).filter(|m| *m == down).count() as u32;
        // Held for 640 ms: fires at 400 and every 120 after that (400, 520, 640).
        assert_eq!(fired, 3);
        assert_eq!(r.step(0, 16), 0);
        assert_eq!(r.step(a, 16), a);
        assert_eq!(r.step(a, 1000), 0, "an action button does not repeat");
    }
}
