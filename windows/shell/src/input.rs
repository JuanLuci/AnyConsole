//! Input: teclado (pela janela do iced) e controles XInput (Xbox e
//! compatíveis). Uma thread lê os controles a 250 Hz do início ao fim do app:
//! - com um jogo rodando, junta controle e teclado numa máscara
//!   `ICore.BUTTON_*` por porta e escreve no canal do core;
//! - sempre guarda a máscara do jogador 1 em [`Shared::pad0`], que a
//!   interface usa pra navegar (biblioteca, menu do jogo).
//!
//! Layout do ICore (o do Android): A embaixo, B na direita, X na esquerda,
//! Y em cima, igual ao controle do Xbox. Teclado (pela posição física da
//! tecla, vale em qualquer layout):
//!
//! | Tecla | Botão |
//! |---|---|
//! | setas | direcional |
//! | Z / X / A / S | A / B / X / Y |
//! | Q / W | L1 / R1 |
//! | 1 / 3 | L2 / R2 |
//! | Enter / Backspace | Start / Select |
//! | Esc | menu do jogo |

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyconsole_ipc::{Channel, PadState, now_ns};
use anyconsole_winhost::buttons::bit;
use iced::keyboard::key::{Code, Physical};

/// Botão do ICore pra uma tecla física.
pub fn key_button(key: &Physical) -> Option<u32> {
    let Physical::Code(code) = key else { return None };
    let name = match code {
        Code::ArrowUp => "UP",
        Code::ArrowDown => "DOWN",
        Code::ArrowLeft => "LEFT",
        Code::ArrowRight => "RIGHT",
        Code::KeyZ => "A",
        Code::KeyX => "B",
        Code::KeyA => "X",
        Code::KeyS => "Y",
        Code::KeyQ => "L",
        Code::KeyW => "R",
        Code::Digit1 => "L2",
        Code::Digit3 => "R2",
        Code::Enter | Code::NumpadEnter => "START",
        Code::Backspace => "SELECT",
        _ => return None,
    };
    bit(name)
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
/// Zona morta do analógico esquerdo pra virar direcional (~35%).
const STICK_THRESHOLD: i16 = 11_500;

/// Máscara do ICore a partir do estado de um controle XInput.
fn pad_mask(g: &XInputGamepad) -> u32 {
    let mut m = XINPUT_BUTTONS.iter().filter(|(x, _)| g.buttons & x != 0).fold(0, |m, (_, n)| m | button(n));
    if g.left_trigger > TRIGGER_THRESHOLD {
        m |= button("L2");
    }
    if g.right_trigger > TRIGGER_THRESHOLD {
        m |= button("R2");
    }
    // O analógico esquerdo também move o direcional (jogos 2D e menus).
    let dirs = [
        (g.thumb_ly > STICK_THRESHOLD, "UP"),
        (g.thumb_ly < -STICK_THRESHOLD, "DOWN"),
        (g.thumb_lx < -STICK_THRESHOLD, "LEFT"),
        (g.thumb_lx > STICK_THRESHOLD, "RIGHT"),
    ];
    dirs.iter().filter(|(on, _)| *on).fold(m, |m, (_, n)| m | button(n))
}

/// Estado compartilhado entre a interface e a thread dos controles.
#[derive(Default)]
pub struct Shared {
    /// Teclas do jogo apertadas na janela (jogador 1).
    pub keyboard: AtomicU32,
    /// Controle do jogador 1 (sem o teclado), pra navegar na interface.
    pub pad0: AtomicU32,
    /// Canal do jogo rodando. `None` fora do jogo.
    pub channel: Mutex<Option<Arc<Channel>>>,
    /// Menu do jogo aberto: o core recebe tudo solto.
    pub paused: AtomicBool,
    /// Select + Start no controle, ou Esc: abrir o menu do jogo.
    pub menu: AtomicBool,
    /// A interface está animando: mandar ticks a 60 Hz.
    pub tick: AtomicBool,
}

fn write(channel: &Channel, port: usize, buttons: u32) {
    channel.write(port, &PadState { time_ns: now_ns(), buttons, axes: [0.0; 6], ..Default::default() });
}

/// Laço da thread dos controles (roda até o fim do processo).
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
            // Porta vazia: consultar é lento, então só uma vez por segundo.
            if !connected[user] && tick % 250 != 0 {
                continue;
            }
            let mut st = XInputState::default();
            // SAFETY: `st` é um XINPUT_STATE válido; usuário 0..3.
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
                last = [u32::MAX; 4]; // jogo novo: escreve tudo de novo
            }
            masks[0] |= shared.keyboard.load(Ordering::Relaxed);
            let pressed = masks[0] & combo == combo;
            if pressed && !combo_held {
                shared.menu.store(true, Ordering::Relaxed);
            }
            combo_held = pressed;
            let paused = shared.paused.load(Ordering::Relaxed);
            for (port, &m) in masks.iter().enumerate() {
                // Menu aberto (ou o combo dele apertado): o jogo não vê nada.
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

/// Botões que acabaram de ser apertados, com repetição quando segurados (pra
/// navegar em listas com o direcional).
#[derive(Default)]
pub struct Repeat {
    prev: u32,
    held_ms: u32,
}

impl Repeat {
    const FIRST_MS: u32 = 400;
    const EVERY_MS: u32 = 120;

    /// `mask` atual, `dt_ms` desde a última chamada. Devolve os botões a tratar.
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
        assert_eq!(key_button(&Physical::Code(Code::KeyZ)), bit("A"));
        assert_eq!(key_button(&Physical::Code(Code::Enter)), bit("START"));
        assert_eq!(key_button(&Physical::Code(Code::KeyM)), None);

        let g = XInputGamepad { buttons: 0x1000 | 0x0008, right_trigger: 200, thumb_ly: 20_000, ..Default::default() };
        let want = ["A", "RIGHT", "R2", "UP"].iter().fold(0, |m, n| m | button(n));
        assert_eq!(pad_mask(&g), want);
        assert_eq!(pad_mask(&XInputGamepad { thumb_lx: -5000, left_trigger: 10, ..Default::default() }), 0);
    }

    #[test]
    fn repeat_fires_on_press_then_after_a_delay() {
        let (down, a) = (button("DOWN"), button("A"));
        let mut r = Repeat::default();
        assert_eq!(r.step(down, 16), down, "aperto");
        let fired: u32 = (0..40).map(|_| r.step(down, 16)).filter(|m| *m == down).count() as u32;
        // 640 ms segurando: dispara aos 400 e a cada 120 depois (400, 520, 640).
        assert_eq!(fired, 3);
        assert_eq!(r.step(0, 16), 0);
        assert_eq!(r.step(a, 16), a);
        assert_eq!(r.step(a, 1000), 0, "botão de ação não repete");
    }
}
