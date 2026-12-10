// SPDX-License-Identifier: MIT
//! A netplay session on the core's side: the rollback engine plus the text the
//! shell and the core exchange through the binder (the core has no network, the
//! shell owns the socket and just forwards these lines to the other device).
//!
//! Lines going out of the core (`ICore.netplayPull`), one per line:
//! - `I <player> <frame> <buttons> <a0> .. <a5>`: this side's pad for `frame`
//!   (axes as the raw bits of the f32, so nothing is lost to text);
//! - `C <frame> <hash>`: fingerprint of a state that can no longer change;
//! - `D <frame>`: the sides disagree from `frame` on (said once).
//!
//! `I` and `C` lines go to the other device as they are and come back through
//! `ICore.netplayPush` there; `D` is only for the shell (to tell the user).

use std::time::{Duration, Instant};

use crate::netplay::{AXES, AdvanceResult, Emulator, PadInput, Rollback};

/// How often [`NetSession::report_due`] has something to say.
const REPORT_EVERY: Duration = Duration::from_secs(2);

pub struct NetSession {
    engine: Rollback,
    report_at: Instant,
    local: usize,
    out: Vec<String>,
    desync_told: bool,
    /// When the last `I` line came from the other device, and the longest wait between two of
    /// them since the last report: tells a slow link or a slow other side from a slow local game.
    last_remote: Option<Instant>,
    longest_remote_gap: Duration,
    /// The newest pad the shell's input channel gave for this device's player.
    pub local_pad: PadInput,
}

/// A pad as the text of an `I` line: `<buttons> <a0> .. <a5>`.
fn pad_text(pad: &PadInput) -> String {
    let mut s = pad.buttons.to_string();
    for a in pad.axes {
        s += &format!(" {}", a.to_bits());
    }
    s
}

fn parse_pad<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<PadInput> {
    let buttons = words.next()?.parse().ok()?;
    let mut axes = [0.0f32; AXES];
    for a in axes.iter_mut() {
        *a = f32::from_bits(words.next()?.parse().ok()?);
    }
    Some(PadInput { buttons, axes })
}

impl NetSession {
    pub fn new(players: usize, local: usize, input_delay: u32, window: u32) -> Self {
        NetSession {
            engine: Rollback::new(players, local, input_delay, window),
            report_at: Instant::now() + REPORT_EVERY,
            local,
            out: Vec::new(),
            desync_told: false,
            last_remote: None,
            longest_remote_gap: Duration::ZERO,
            local_pad: PadInput::default(),
        }
    }

    /// Lines that came from the other device (see the module doc). A bad line is dropped.
    pub fn push(&mut self, text: &str) {
        if text.lines().any(|l| l.starts_with("I ")) {
            let now = Instant::now();
            if let Some(last) = self.last_remote {
                self.longest_remote_gap = self.longest_remote_gap.max(now - last);
            }
            self.last_remote = Some(now);
        }
        for line in text.lines() {
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("I") => {
                    let (Some(player), Some(frame)) = (
                        words.next().and_then(|w| w.parse::<usize>().ok()),
                        words.next().and_then(|w| w.parse::<u32>().ok()),
                    ) else {
                        continue;
                    };
                    if let Some(pad) = parse_pad(&mut words) {
                        self.engine.add_remote_input(player, frame, pad);
                    }
                }
                Some("C") => {
                    if let (Some(frame), Some(hash)) = (
                        words.next().and_then(|w| w.parse::<u32>().ok()),
                        words.next().and_then(|w| w.parse::<u64>().ok()),
                    ) {
                        self.engine.remote_checksum(frame, hash);
                    }
                }
                _ => {}
            }
        }
    }

    /// Everything the core has to say since the last call (empty if nothing).
    pub fn pull(&mut self) -> String {
        let mut text = String::new();
        for line in self.out.drain(..) {
            text += &line;
            text.push('\n');
        }
        text
    }

    /// Every couple of seconds: a line for the log with the counters since the last one
    /// (frames, waits, rollbacks and the longest hitch), to find where a slow game loses its time.
    pub fn report_due(&mut self) -> Option<String> {
        if Instant::now() < self.report_at {
            return None;
        }
        self.report_at = Instant::now() + REPORT_EVERY;
        let s = self.engine.take_stats();
        let remote_gap = std::mem::take(&mut self.longest_remote_gap);
        Some(format!(
            "net: {} quadros, {} esperas, {} rollbacks ({} quadros refeitos, no máx. {}), quadro mais lento {:.1} ms, maior intervalo {:.1} ms, {} travadas >50 ms, maior intervalo entre inputs do outro lado {:.1} ms",
            s.frames,
            s.stalls,
            s.rollbacks,
            s.replayed,
            s.deepest,
            s.slowest_us as f64 / 1000.0,
            s.longest_gap_us as f64 / 1000.0,
            s.hitches,
            remote_gap.as_secs_f64() * 1000.0
        ))
    }

    /// One frame: takes this side's pad, then runs the engine on `emu`.
    pub fn step(&mut self, emu: &mut dyn Emulator) -> AdvanceResult {
        if let Some(frame) = self.engine.add_local_input(self.local_pad) {
            self.out.push(format!("I {} {frame} {}", self.local, pad_text(&self.local_pad)));
        }
        let result = self.engine.advance(emu);
        for (frame, hash) in self.engine.local_checksums() {
            self.out.push(format!("C {frame} {hash}"));
        }
        if let (Some(frame), false) = (self.engine.desync(), self.desync_told) {
            self.desync_told = true;
            self.out.push(format!("D {frame}"));
        }
        // The shell may be gone: don't grow without limit.
        if self.out.len() > 4096 {
            self.out.drain(..self.out.len() - 4096);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A game whose state depends on every pad of every frame, in order.
    struct Dummy(u64);

    impl Emulator for Dummy {
        fn save(&mut self, buf: &mut Vec<u8>) -> bool {
            buf.extend_from_slice(&self.0.to_le_bytes());
            true
        }
        fn load(&mut self, buf: &[u8]) -> bool {
            match <[u8; 8]>::try_from(buf) {
                Ok(b) => {
                    self.0 = u64::from_le_bytes(b);
                    true
                }
                Err(_) => false,
            }
        }
        fn advance(&mut self, inputs: &[PadInput]) {
            for (i, p) in inputs.iter().enumerate() {
                self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(p.buttons) + 1 + i as u64);
            }
        }
        fn set_quiet(&mut self, _: bool) {}
    }

    fn pad(buttons: u32) -> PadInput {
        PadInput { buttons, axes: [0.5, -0.25, 0.0, 1.0, 0.125, -1.0] }
    }

    #[test]
    fn a_pad_survives_the_text() {
        let original = pad(0xABCD);
        let text = pad_text(&original);
        assert_eq!(parse_pad(&mut text.split_ascii_whitespace()), Some(original));
    }

    #[test]
    fn bad_lines_are_dropped_without_harm() {
        let mut net = NetSession::new(2, 0, 0, 8);
        net.push("I\nI x y\nI 1 0 5\nC 1\nZ 1 2 3\n\nC a b");
        assert_eq!(net.pull(), "");
    }

    #[test]
    fn two_sessions_talking_through_text_stay_in_step() {
        const TICKS: u32 = 120;
        const LINK: u32 = 2;
        let mut sides = [(NetSession::new(2, 0, 2, 8), Dummy(0)), (NetSession::new(2, 1, 2, 8), Dummy(0))];
        // (arrives on tick, lines)
        let mut wire: [Vec<(u32, String)>; 2] = [Vec::new(), Vec::new()];
        for tick in 0..TICKS {
            for s in 0..2 {
                let from_other: Vec<String> = {
                    let (due, later): (Vec<_>, Vec<_>) = wire[1 - s].drain(..).partition(|(at, _)| *at <= tick);
                    wire[1 - s] = later;
                    due.into_iter().map(|(_, text)| text).collect()
                };
                let (net, emu) = &mut sides[s];
                for text in from_other {
                    net.push(&text);
                }
                net.local_pad = pad((tick * 7 + s as u32 * 3) % 5 + 1);
                assert!(matches!(net.step(emu), AdvanceResult::Advanced(_)), "side {s} stalled on tick {tick}");
                let said = net.pull();
                assert!(!said.contains('D'), "side {s} reported a desync on tick {tick}: {said}");
                if !said.is_empty() {
                    wire[s].push((tick + LINK, said));
                }
            }
        }
        // Everything both sides ran up to the last frame whose pads are real is the same.
        for s in 0..2 {
            assert_eq!(sides[s].0.engine.current_frame(), TICKS);
            assert_eq!(sides[s].0.engine.desync(), None);
        }
    }

    #[test]
    fn a_desync_is_told_once() {
        let mut net = NetSession::new(2, 0, 0, 8);
        // A pad for frame 0, then a different one for the same frame.
        net.push(&format!("I 1 0 {}", pad_text(&pad(1))));
        net.push(&format!("I 1 0 {}", pad_text(&pad(2))));
        let mut emu = Dummy(0);
        net.local_pad = pad(0);
        net.step(&mut emu);
        net.local_pad = pad(0);
        net.step(&mut emu);
        let said = net.pull();
        assert_eq!(said.lines().filter(|l| l.starts_with('D')).count(), 1, "{said}");
        assert!(said.contains("D 0"));
    }
}
