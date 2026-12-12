// SPDX-License-Identifier: MPL-2.0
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

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::netplay::{AXES, AdvanceResult, Emulator, PadInput, Rollback};

/// How often [`NetSession::report_due`] has something to say.
const REPORT_EVERY: Duration = Duration::from_secs(2);

/// The binder threads' side of a session: lines from the other device waiting for the next frame
/// ([`Mailbox::push`]) and lines for it waiting to be fetched ([`Mailbox::pull`]).
///
/// The emulation thread holds the [`NetSession`] for a whole frame step (the audio write inside
/// paces it), and a mutex is not fair: the loop took it again before a binder thread woke up, so a
/// push or pull waited 100 to 400 ms on a phone and the pads, and the shell's pings behind them,
/// went late. The binder threads only ever touch these two small queues; the loop moves the lines
/// between them and the session once per frame ([`Mailbox::take_incoming`], [`Mailbox::give_outgoing`]).
pub struct Mailbox {
    incoming: Mutex<String>,
    outgoing: Mutex<String>,
}

fn locked(m: &Mutex<String>) -> MutexGuard<'_, String> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Most text a [`Mailbox`] queue holds (about 4096 lines, the cap [`NetSession`] keeps on its own
/// queue). A side nobody drains (the shell gone, a game paused while the other device keeps
/// sending) must not grow without limit: the oldest whole lines go first.
const MAILBOX_MAX: usize = 320 * 1024;

fn append_capped(queue: &mut String, text: &str) {
    queue.push_str(text);
    if !text.ends_with('\n') {
        queue.push('\n');
    }
    if queue.len() > MAILBOX_MAX {
        let excess = queue.len() - MAILBOX_MAX;
        // By bytes: the other device's text may not be ASCII, and a cut right after a '\n' is
        // always on a character boundary.
        let cut = queue.as_bytes()[excess..].iter().position(|&b| b == b'\n').map_or(queue.len(), |i| excess + i + 1);
        queue.drain(..cut);
    }
}

impl Mailbox {
    pub const fn new() -> Self {
        Mailbox { incoming: Mutex::new(String::new()), outgoing: Mutex::new(String::new()) }
    }

    /// Binder thread: lines from the other device.
    pub fn push(&self, text: &str) {
        if !text.is_empty() {
            append_capped(&mut locked(&self.incoming), text);
        }
    }

    /// Binder thread: what the core has to tell the other device and the shell since the last call.
    pub fn pull(&self) -> String {
        std::mem::take(&mut *locked(&self.outgoing))
    }

    /// Emulation thread: what [`Mailbox::push`] collected since the last frame.
    pub fn take_incoming(&self) -> String {
        std::mem::take(&mut *locked(&self.incoming))
    }

    /// Emulation thread: lines for [`Mailbox::pull`].
    pub fn give_outgoing(&self, text: &str) {
        if !text.is_empty() {
            append_capped(&mut locked(&self.outgoing), text);
        }
    }

    /// A session starts or ends: nothing from the last one may reach the next.
    pub fn clear(&self) {
        locked(&self.incoming).clear();
        locked(&self.outgoing).clear();
    }
}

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
    fn the_mailbox_carries_lines_both_ways_in_order() {
        let mail = Mailbox::new();
        mail.push("I 1 0 a");
        mail.push("C 4 9\n");
        assert_eq!(mail.take_incoming(), "I 1 0 a\nC 4 9\n");
        assert_eq!(mail.take_incoming(), "");
        mail.give_outgoing("I 0 0 b\n");
        mail.give_outgoing("");
        mail.give_outgoing("D 7\n");
        assert_eq!(mail.pull(), "I 0 0 b\nD 7\n");
        assert_eq!(mail.pull(), "");
        mail.push("x");
        mail.give_outgoing("y\n");
        mail.clear();
        assert_eq!((mail.take_incoming(), mail.pull()), (String::new(), String::new()));
    }

    #[test]
    fn a_mailbox_nobody_drains_keeps_only_the_newest_whole_lines() {
        let mail = Mailbox::new();
        let line = "I 1 12345 0 0 0 0 0 0 0é\n";
        let lines = MAILBOX_MAX / line.len() + 100;
        for n in 0..lines {
            mail.give_outgoing(&line.replace("12345", &format!("{n:05}")));
            mail.push(line);
        }
        let out = mail.pull();
        assert!(out.len() <= MAILBOX_MAX, "{} bytes kept", out.len());
        assert!(out.starts_with("I 1 "), "a line was cut in the middle: {:?}", &out[..20]);
        assert!(out.ends_with(&format!("I 1 {:05} 0 0 0 0 0 0 0é\n", lines - 1)), "the newest line is gone");
        assert!(mail.take_incoming().len() <= MAILBOX_MAX);
    }

    /// The phone's problem: the emulation thread holds the session for a whole frame and takes it
    /// again at once, and the binder threads must not wait for it. This checks the pattern with
    /// the [`Mailbox`] (the loop here copies `host.rs`'s `net_frame`, which only builds for
    /// Android); it says nothing about the speed on a phone.
    #[test]
    fn binder_calls_do_not_wait_for_the_frame_step() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        let session = Arc::new(Mutex::new(NetSession::new(2, 0, 2, 8)));
        let mail = Arc::new(Mailbox::new());
        let stop = Arc::new(AtomicBool::new(false));
        let frames = {
            let (session, mail, stop) = (session.clone(), mail.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut emu = Dummy(0);
                let mut n = 0u32;
                while !stop.load(Ordering::Relaxed) {
                    let mut net = session.lock().unwrap();
                    let incoming = mail.take_incoming();
                    if !incoming.is_empty() {
                        net.push(&incoming);
                    }
                    net.local_pad = pad(n % 5 + 1);
                    net.step(&mut emu);
                    // The audio write that paces the real loop.
                    std::thread::sleep(Duration::from_millis(60));
                    mail.give_outgoing(&net.pull());
                    n += 1;
                    // No gap between releasing and taking the lock again, as in the loop.
                }
            })
        };
        let mut slowest = Duration::ZERO;
        let mut got = String::new();
        let started = Instant::now();
        while started.elapsed() < Duration::from_millis(600) {
            let t = Instant::now();
            mail.push("I 1 0 0 0 0 0 0 0 0\n");
            got += &mail.pull();
            slowest = slowest.max(t.elapsed());
            std::thread::sleep(Duration::from_millis(2));
        }
        stop.store(true, Ordering::Relaxed);
        frames.join().unwrap();
        got += &mail.pull();
        // Each frame step holds the session 60 ms; a call that waited for one would show it. The
        // margin is wide so a busy CI machine doesn't fail it by scheduling alone.
        assert!(slowest < Duration::from_millis(30), "a binder call waited {slowest:?}");
        assert!(got.contains("I 0 "), "the frames' own pads never came out: {got}");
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
