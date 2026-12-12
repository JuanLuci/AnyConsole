// SPDX-License-Identifier: MPL-2.0
//! Rollback netplay engine: runs the game ahead on predicted remote inputs and,
//! when the real inputs arrive and differ, goes back to the last saved state
//! and re-simulates (silently) up to the present.
//!
//! It knows nothing about libretro or the network: the host feeds it the local
//! pad each frame, the remote pads as they arrive (in order, per player, no
//! gaps: TCP or a sequenced UDP channel) and calls [`Rollback::advance`] once
//! per frame. See `docs/netplay-rollback.md` for how to wire it in.

use std::collections::VecDeque;
use std::time::Instant;

/// Axes of one pad, the same as the shared input channel's.
pub const AXES: usize = anyconsole_ipc::AXES;

/// State of one player's pad for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadInput {
    pub buttons: u32,
    pub axes: [f32; AXES],
}

/// What the engine needs from the running game.
pub trait Emulator {
    /// Appends the full state to `buf` (empty when called). False if it can't.
    fn save(&mut self, buf: &mut Vec<u8>) -> bool;
    /// Restores a state made by [`Emulator::save`]. False if it can't.
    fn load(&mut self, buf: &[u8]) -> bool;
    /// Runs one frame with one pad per player (in player order).
    fn advance(&mut self, inputs: &[PadInput]);
    /// While true, [`Emulator::advance`] must not show video or play audio
    /// (the host maps this to the same flag run-ahead uses).
    fn set_quiet(&mut self, quiet: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdvanceResult {
    /// One new frame was simulated (and shown); the number is how many past
    /// frames were re-simulated first, silently, because a prediction was wrong.
    Advanced(u32),
    /// Nothing ran: the other side is too far behind (more than the window
    /// of predicted frames) or the local input for this frame isn't in yet.
    /// Call again later; the game just waits.
    Stall,
}

/// One player's input for one frame, with the frame it belongs to (the ring
/// is reused, so an old slot must never pass for a newer frame).
#[derive(Clone, Copy, Debug)]
struct Slot {
    frame: u32,
    input: PadInput,
    /// Real input, not a prediction.
    confirmed: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Slot { frame: u32::MAX, input: PadInput::default(), confirmed: false }
    }
}

/// The game's state just before `frame` ran.
struct Saved {
    frame: u32,
    data: Vec<u8>,
}

/// FNV-1a, 64 bits: a cheap fingerprint to compare states between the two sides.
pub fn fnv1a(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

const CHECKSUM_KEEP: usize = 64;

/// What happened since the last [`Rollback::take_stats`], to find out where a slow game loses
/// its time: waiting for the other side, replaying, or the frames themselves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub frames: u32,
    /// Calls that ran nothing (the other side was too far behind).
    pub stalls: u32,
    /// Frames that began by going back (a prediction was wrong).
    pub rollbacks: u32,
    /// Frames replayed by those rollbacks, in all.
    pub replayed: u32,
    pub deepest: u32,
    /// Longest `advance` call that ran a frame (replays included), in microseconds.
    pub slowest_us: u64,
    /// Longest time between two frames that ran, in microseconds: what a player feels as a hitch.
    pub longest_gap_us: u64,
    /// Gaps between frames over 50 ms.
    pub hitches: u32,
}

pub struct Rollback {
    players: usize,
    local_player: usize,
    input_delay: u32,
    /// Most frames the game may run on predictions for any player.
    max_window: u32,
    current_frame: u32,
    ring_mask: usize,
    ring_size: usize,
    /// The saved states' ring is smaller: it only reaches back, and a state can be large.
    state_mask: usize,
    /// `[player][frame % ring]`
    inputs: Vec<Vec<Slot>>,
    /// Last frame with a real input, per player (inputs arrive in order).
    last_confirmed: Vec<Option<u32>>,
    saved: Vec<Saved>,
    /// Earliest frame whose predicted input turned out wrong.
    first_divergent: Option<u32>,
    checksum_interval: u32,
    next_checksum: u32,
    /// Fingerprints of confirmed states not yet taken with [`Rollback::local_checksums`].
    unsent: VecDeque<(u32, u64)>,
    history: VecDeque<(u32, u64)>,
    /// The other side's, for frames this side hasn't confirmed yet.
    pending_remote: VecDeque<(u32, u64)>,
    desync: Option<u32>,
    stats: Stats,
    last_frame_at: Option<Instant>,
}

impl Rollback {
    /// `input_delay`: frames between pressing a button and it counting (both
    /// sides must use the same). `max_window`: most predicted frames before waiting.
    pub fn new(players: usize, local_player: usize, input_delay: u32, max_window: u32) -> Self {
        assert!((2..=4).contains(&players) && local_player < players);
        let max_window = max_window.max(1);
        // Remote frames can arrive up to window + both delays ahead of this side, while a
        // replay still reads the pads of the window behind it: the ring holds both, or a pad
        // that came early takes the slot of one a replay needs.
        let ring_size = (2 * max_window + 2 * input_delay + 4).next_power_of_two() as usize;
        let ring_mask = ring_size - 1;
        // A replay starts at most a window back.
        let states = (max_window + 2 * input_delay + 4).next_power_of_two() as usize;
        let mut inputs = vec![vec![Slot::default(); ring_size]; players];
        let mut last_confirmed = vec![None; players];
        // With a delay, nobody sends frames 0..delay (each side's first input
        // targets frame `delay`): they are empty pads on every side.
        if input_delay > 0 {
            for p in 0..players {
                for f in 0..input_delay {
                    inputs[p][f as usize & ring_mask] = Slot { frame: f, input: PadInput::default(), confirmed: true };
                }
                last_confirmed[p] = Some(input_delay - 1);
            }
        }
        Rollback {
            players,
            local_player,
            input_delay,
            max_window,
            current_frame: 0,
            ring_mask,
            ring_size,
            state_mask: states - 1,
            inputs,
            last_confirmed,
            saved: (0..states).map(|_| Saved { frame: u32::MAX, data: Vec::new() }).collect(),
            first_divergent: None,
            checksum_interval: 60,
            next_checksum: 60,
            unsent: VecDeque::new(),
            history: VecDeque::new(),
            pending_remote: VecDeque::new(),
            desync: None,
            stats: Stats::default(),
            last_frame_at: None,
        }
    }

    /// The counters since the last call (and starts them again).
    pub fn take_stats(&mut self) -> Stats {
        std::mem::take(&mut self.stats)
    }

    /// Every `interval` frames a confirmed state's fingerprint is produced (60 by default).
    pub fn with_checksum_interval(mut self, interval: u32) -> Self {
        let interval = interval.max(1);
        self.checksum_interval = interval;
        self.next_checksum = interval;
        self
    }

    pub fn current_frame(&self) -> u32 {
        self.current_frame
    }

    /// The local pad for the current frame; it counts `input_delay` frames
    /// later. Returns that frame: send `(frame, input)` to the other side.
    /// None if this frame already has its input (a call repeated after a
    /// [`AdvanceResult::Stall`]): the first one was already sent, don't send again.
    pub fn add_local_input(&mut self, input: PadInput) -> Option<u32> {
        let frame = self.current_frame + self.input_delay;
        let idx = frame as usize & self.ring_mask;
        let slot = self.inputs[self.local_player][idx];
        if slot.frame == frame && slot.confirmed {
            return None;
        }
        self.inputs[self.local_player][idx] = Slot { frame, input, confirmed: true };
        self.last_confirmed[self.local_player] = Some(frame);
        Some(frame)
    }

    /// A pad received from `player` for `frame`. Must come in order per
    /// player, without gaps. A frame already played with another guess is
    /// replayed on the next [`Rollback::advance`].
    pub fn add_remote_input(&mut self, player: usize, frame: u32, input: PadInput) {
        if player >= self.players || player == self.local_player {
            return;
        }
        let idx = frame as usize & self.ring_mask;
        let slot = self.inputs[player][idx];
        if slot.frame == frame && slot.confirmed {
            // A repeat is harmless; a different pad for the same frame means the sides disagree.
            if slot.input != input {
                self.flag_desync(frame);
            }
            return;
        }
        // The window keeps a saved state for every frame this old; older than
        // that (or absurdly ahead) can't be repaired.
        // (`frame` comes off the network: no arithmetic that can overflow on a hostile value.)
        if self.current_frame > frame.saturating_add(self.max_window)
            || frame >= self.current_frame.saturating_sub(self.max_window).saturating_add(self.ring_size as u32)
        {
            self.flag_desync(frame);
            return;
        }
        let guessed_right = slot.frame == frame && slot.input == input;
        self.inputs[player][idx] = Slot { frame, input, confirmed: true };
        if self.last_confirmed[player].is_none_or(|c| frame > c) {
            self.last_confirmed[player] = Some(frame);
        }
        if frame < self.current_frame && !guessed_right {
            self.first_divergent = Some(self.first_divergent.map_or(frame, |d| d.min(frame)));
        }
    }

    /// Runs one frame. Before it, if real inputs showed a wrong guess, goes
    /// back to the state before that frame and re-simulates quietly up to now.
    pub fn advance(&mut self, emu: &mut dyn Emulator) -> AdvanceResult {
        let current = self.current_frame;
        for p in 0..self.players {
            if p == self.local_player {
                continue;
            }
            let first_unknown = self.last_confirmed[p].map_or(0, |c| c + 1);
            if current >= first_unknown + self.max_window {
                self.stats.stalls += 1;
                return AdvanceResult::Stall;
            }
        }
        let local = self.inputs[self.local_player][current as usize & self.ring_mask];
        if local.frame != current || !local.confirmed {
            self.stats.stalls += 1;
            return AdvanceResult::Stall;
        }
        let began = Instant::now();

        let mut resimulated = 0;
        let mut saved_current = false;
        if let Some(from) = self.first_divergent.take() {
            let at = from as usize & self.state_mask;
            if self.saved[at].frame == from && emu.load(&self.saved[at].data) {
                emu.set_quiet(true);
                for f in from..current {
                    let inputs = self.gather(f);
                    emu.advance(&inputs);
                    resimulated += 1;
                    // The state before the next frame (the last one is the present's).
                    if !self.save_state(emu, f + 1) {
                        break;
                    }
                }
                emu.set_quiet(false);
                saved_current = self.saved[current as usize & self.state_mask].frame == current;
            } else {
                self.flag_desync(from);
            }
        }
        if !saved_current {
            self.save_state(emu, current);
        }

        let inputs = self.gather(current);
        emu.set_quiet(false);
        emu.advance(&inputs);
        self.current_frame += 1;
        self.update_checksums();

        let done = Instant::now();
        self.stats.frames += 1;
        if resimulated > 0 {
            self.stats.rollbacks += 1;
            self.stats.replayed += resimulated;
            self.stats.deepest = self.stats.deepest.max(resimulated);
        }
        let micros = |d: std::time::Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
        self.stats.slowest_us = self.stats.slowest_us.max(micros(done - began));
        if let Some(prev) = self.last_frame_at {
            let gap = micros(done - prev);
            self.stats.longest_gap_us = self.stats.longest_gap_us.max(gap);
            if gap > 50_000 {
                self.stats.hitches += 1;
            }
        }
        self.last_frame_at = Some(done);
        AdvanceResult::Advanced(resimulated)
    }

    /// Fingerprints `(frame, hash)` of states that can no longer change (all
    /// inputs before them are real), oldest first. Send them to the other
    /// side; each is returned once.
    pub fn local_checksums(&mut self) -> Vec<(u32, u64)> {
        self.unsent.drain(..).collect()
    }

    /// The other side's fingerprint for `frame`. A mismatch sets [`Rollback::desync`].
    pub fn remote_checksum(&mut self, frame: u32, hash: u64) {
        let known = self.history.iter().find(|&&(f, _)| f == frame).map(|&(_, mine)| mine);
        match known {
            Some(mine) => {
                if mine != hash {
                    self.flag_desync(frame);
                }
            }
            None => {
                // Ahead of this side: compare when it gets there.
                self.pending_remote.push_back((frame, hash));
                if self.pending_remote.len() > CHECKSUM_KEEP {
                    self.pending_remote.pop_front();
                }
            }
        }
    }

    /// The earliest frame where the two sides were found to disagree (or
    /// where this side couldn't repair a prediction), if any.
    pub fn desync(&self) -> Option<u32> {
        self.desync
    }

    fn flag_desync(&mut self, frame: u32) {
        self.desync = Some(self.desync.map_or(frame, |d| d.min(frame)));
    }

    /// The pads for `frame`; empty slots are guessed (the previous frame's pad
    /// held) and the guess is recorded so a later real input can be compared.
    fn gather(&mut self, frame: u32) -> Vec<PadInput> {
        let idx = frame as usize & self.ring_mask;
        let mut out = Vec::with_capacity(self.players);
        for p in 0..self.players {
            let slot = self.inputs[p][idx];
            if slot.frame == frame && slot.confirmed {
                out.push(slot.input);
            } else {
                let guess = self.predict(p, frame);
                self.inputs[p][idx] = Slot { frame, input: guess, confirmed: false };
                out.push(guess);
            }
        }
        out
    }

    fn predict(&self, player: usize, frame: u32) -> PadInput {
        if frame == 0 {
            return PadInput::default();
        }
        let prev = self.inputs[player][(frame - 1) as usize & self.ring_mask];
        if prev.frame == frame - 1 { prev.input } else { PadInput::default() }
    }

    /// Saves the state "before `frame`" into its ring slot, reusing the buffer.
    fn save_state(&mut self, emu: &mut dyn Emulator, frame: u32) -> bool {
        let slot = &mut self.saved[frame as usize & self.state_mask];
        let mut data = std::mem::take(&mut slot.data);
        data.clear();
        if emu.save(&mut data) {
            *slot = Saved { frame, data };
            true
        } else {
            *slot = Saved { frame: u32::MAX, data };
            // A frame without a state can't be rolled back to.
            self.flag_desync(frame);
            false
        }
    }

    /// Takes the fingerprint of every state that is final by now: all pads
    /// before it are real (predicted-and-wrong ones were replayed already).
    fn update_checksums(&mut self) {
        let Some(confirmed) = (0..self.players)
            .map(|p| self.last_confirmed[p])
            .collect::<Option<Vec<u32>>>()
            .and_then(|v| v.into_iter().min())
        else {
            return;
        };
        // The state before frame F depends on pads < F; the newest saved is before `current - 1`.
        let newest = (confirmed + 1).min(self.current_frame.saturating_sub(1));
        while self.next_checksum <= newest {
            let f = self.next_checksum;
            self.next_checksum += self.checksum_interval;
            let at = f as usize & self.state_mask;
            if self.saved[at].frame != f {
                continue;
            }
            let hash = fnv1a(&self.saved[at].data);
            self.unsent.push_back((f, hash));
            if self.unsent.len() > 4 * CHECKSUM_KEEP {
                self.unsent.pop_front();
            }
            self.history.push_back((f, hash));
            if self.history.len() > CHECKSUM_KEEP {
                self.history.pop_front();
            }
            if let Some(pos) = self.pending_remote.iter().position(|&(pf, _)| pf == f) {
                let (_, theirs) = self.pending_remote.remove(pos).unwrap();
                if theirs != hash {
                    self.flag_desync(f);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A deterministic "game" whose state depends on every pad of every frame, in order.
    struct Dummy {
        state: u64,
        quiet: bool,
        advances: u32,
        quiet_advances: u32,
    }

    impl Dummy {
        fn new() -> Self {
            Dummy { state: 0, quiet: false, advances: 0, quiet_advances: 0 }
        }
    }

    impl Emulator for Dummy {
        fn save(&mut self, buf: &mut Vec<u8>) -> bool {
            buf.extend_from_slice(&self.state.to_le_bytes());
            true
        }
        fn load(&mut self, buf: &[u8]) -> bool {
            match <[u8; 8]>::try_from(buf) {
                Ok(b) => {
                    self.state = u64::from_le_bytes(b);
                    true
                }
                Err(_) => false,
            }
        }
        fn advance(&mut self, inputs: &[PadInput]) {
            for (i, p) in inputs.iter().enumerate() {
                self.state = self.state.wrapping_mul(31).wrapping_add(p.buttons as u64 + 1 + i as u64);
            }
            self.advances += 1;
            if self.quiet {
                self.quiet_advances += 1;
            }
        }
        fn set_quiet(&mut self, quiet: bool) {
            self.quiet = quiet;
        }
    }

    fn pad(buttons: u32) -> PadInput {
        PadInput { buttons, ..Default::default() }
    }

    #[test]
    fn waits_when_the_other_side_is_too_far_behind() {
        let mut rb = Rollback::new(2, 0, 0, 2);
        let mut emu = Dummy::new();
        for f in 0..2 {
            assert_eq!(rb.add_local_input(pad(f)), Some(f));
            assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        }
        // Frame 2 would be a third predicted frame (window 2).
        assert_eq!(rb.add_local_input(pad(2)), Some(2));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Stall);
        // The repeated call doesn't replace the pad that may already have been sent.
        assert_eq!(rb.add_local_input(pad(99)), None);
        // One real input (a right guess) lets it go on.
        rb.add_remote_input(1, 0, pad(0));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        assert_eq!(emu.advances, 3);
    }

    #[test]
    fn the_local_pad_is_needed_to_run() {
        let mut rb = Rollback::new(2, 0, 0, 8);
        let mut emu = Dummy::new();
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Stall);
        assert_eq!(emu.advances, 0);
    }

    #[test]
    fn a_right_guess_costs_nothing() {
        let mut rb = Rollback::new(2, 0, 0, 8);
        let mut emu = Dummy::new();
        for f in 0..4 {
            rb.add_local_input(pad(f));
            assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        }
        // The other side did hold "nothing" the whole time, as guessed.
        for f in 0..4 {
            rb.add_remote_input(1, f, pad(0));
        }
        rb.add_local_input(pad(4));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        assert_eq!(emu.advances, 5);
        assert_eq!(rb.desync(), None);
    }

    #[test]
    fn a_wrong_guess_is_replayed_quietly_and_ends_exact() {
        let mut rb = Rollback::new(2, 0, 0, 8);
        let mut emu = Dummy::new();
        for f in 0..3 {
            rb.add_local_input(pad(10 + f));
            assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        }
        // Really the other side pressed 99 on frame 0; frames 1, 2 are guessed as 99 again.
        rb.add_remote_input(1, 0, pad(99));
        rb.add_local_input(pad(13));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(3));

        let mut reference = Dummy::new();
        for f in 0..4 {
            reference.advance(&[pad(10 + f), pad(99)]);
        }
        assert_eq!(emu.state, reference.state);
        // Three frames replayed quietly, the new one shown.
        assert_eq!(emu.quiet_advances, 3);
        assert_eq!(emu.advances, 3 + 3 + 1);
        assert!(!emu.quiet);
        // The guesses for frames 1, 2 were right: the real ones change nothing.
        rb.add_remote_input(1, 1, pad(99));
        rb.add_remote_input(1, 2, pad(99));
        rb.add_local_input(pad(14));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
    }

    #[test]
    fn input_delay_needs_no_input_for_the_first_frames() {
        let mut rb = Rollback::new(2, 0, 2, 8);
        let mut emu = Dummy::new();
        // The first pad pressed counts on frame 2; frames 0 and 1 are empty on both sides.
        assert_eq!(rb.add_local_input(pad(5)), Some(2));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        assert_eq!(rb.add_local_input(pad(6)), Some(3));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        assert_eq!(rb.add_local_input(pad(7)), Some(4));
        assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        // Frame 2 used the pad pressed on tick 0.
        let mut reference = Dummy::new();
        reference.advance(&[pad(0), pad(0)]);
        reference.advance(&[pad(0), pad(0)]);
        reference.advance(&[pad(5), pad(0)]);
        assert_eq!(emu.state, reference.state);
    }

    #[test]
    fn a_different_pad_for_a_confirmed_frame_is_a_desync() {
        let mut rb = Rollback::new(2, 0, 0, 8);
        rb.add_remote_input(1, 0, pad(5));
        rb.add_remote_input(1, 0, pad(5));
        assert_eq!(rb.desync(), None);
        rb.add_remote_input(1, 0, pad(6));
        assert_eq!(rb.desync(), Some(0));
    }

    #[test]
    fn a_frame_number_off_the_wire_cannot_overflow_anything() {
        let mut rb = Rollback::new(2, 0, 0, 8);
        rb.add_remote_input(1, u32::MAX, pad(1));
        assert_eq!(rb.desync(), Some(u32::MAX));
    }

    #[test]
    fn a_fingerprint_that_differs_is_a_desync() {
        let mut rb = Rollback::new(2, 0, 0, 8).with_checksum_interval(2);
        let mut emu = Dummy::new();
        for f in 0..4 {
            rb.add_local_input(pad(f));
            rb.add_remote_input(1, f, pad(0));
            assert_eq!(rb.advance(&mut emu), AdvanceResult::Advanced(0));
        }
        let mine = rb.local_checksums();
        assert_eq!(mine.iter().map(|c| c.0).collect::<Vec<_>>(), vec![2]);
        assert!(rb.local_checksums().is_empty());
        rb.remote_checksum(2, mine[0].1);
        assert_eq!(rb.desync(), None);
        rb.remote_checksum(2, mine[0].1 ^ 1);
        assert_eq!(rb.desync(), Some(2));
    }

    /// The other side ran ahead while this one heard nothing from it (TCP holding everything behind
    /// a lost segment), then all its pads came at once: the newest must not take the ring slots of
    /// the old ones the replay still needs.
    #[test]
    fn pads_that_come_far_ahead_do_not_overwrite_the_ones_a_replay_needs() {
        const DELAY: u32 = 2;
        let mut here = (Rollback::new(2, 0, DELAY, 8), Dummy::new());
        let mut there = (Rollback::new(2, 1, DELAY, 8), Dummy::new());
        let mine = |f: u32| pad(f % 3 + 1);
        let theirs = |f: u32| pad(f * 7 % 5 + 10);
        let mut held = Vec::new();
        for tick in 0..40 {
            // This side's pads always get there; the other side's are held after the first few.
            if let Some(f) = here.0.add_local_input(mine(tick)) {
                there.0.add_remote_input(0, f, mine(tick));
            }
            here.0.advance(&mut here.1);
            if let Some(f) = there.0.add_local_input(theirs(tick)) {
                if tick < 5 {
                    here.0.add_remote_input(1, f, theirs(tick));
                } else {
                    held.push(f);
                }
            }
            there.0.advance(&mut there.1);
        }
        assert!(held.len() > 16, "the other side should be far ahead: {held:?}");
        for &f in &held {
            here.0.add_remote_input(1, f, theirs(f - DELAY));
        }
        here.0.add_local_input(mine(40));
        assert!(matches!(here.0.advance(&mut here.1), AdvanceResult::Advanced(n) if n > 0));

        let mut reference = Dummy::new();
        for f in 0..here.0.current_frame() {
            if f < DELAY {
                reference.advance(&[pad(0), pad(0)]);
            } else {
                reference.advance(&[mine(f - DELAY), theirs(f - DELAY)]);
            }
        }
        assert_eq!(here.1.state, reference.state);
        assert_eq!(here.0.desync(), None);
    }

    fn irregular(player: usize, tick: u32) -> PadInput {
        pad((tick * 7 + player as u32 * 3) % 5 + 1)
    }

    /// Two sides over a link with a delay, pads changing all the time (so many
    /// guesses are wrong): both must end up with the same states as a single
    /// game that always knew every pad, and agree on every fingerprint.
    #[test]
    fn two_sides_over_a_slow_link_stay_exact() {
        const TICKS: u32 = 300;
        const LINK: u32 = 3;
        const DELAY: u32 = 2;
        let mut sides = [
            (Rollback::new(2, 0, DELAY, 8).with_checksum_interval(8), Dummy::new()),
            (Rollback::new(2, 1, DELAY, 8).with_checksum_interval(8), Dummy::new()),
        ];
        // What each side sent: (arrives on tick, frame, pad).
        let mut in_flight: [VecDeque<(u32, u32, PadInput)>; 2] = [VecDeque::new(), VecDeque::new()];
        let mut replays = 0;
        let mut sent_checksums: [Vec<(u32, u64)>; 2] = [Vec::new(), Vec::new()];

        // The reference game and the fingerprint of the state before each checked frame.
        let actual = |player: usize, frame: u32| if frame < DELAY { PadInput::default() } else { irregular(player, frame - DELAY) };
        let mut reference = Dummy::new();
        let mut reference_sums: HashMap<u32, u64> = HashMap::new();
        for f in 0..TICKS {
            if f > 0 && f % 8 == 0 {
                let mut b = Vec::new();
                reference.save(&mut b);
                reference_sums.insert(f, fnv1a(&b));
            }
            reference.advance(&[actual(0, f), actual(1, f)]);
        }

        for tick in 0..TICKS {
            for s in 0..2 {
                let other = 1 - s;
                while in_flight[other].front().is_some_and(|&(at, _, _)| at <= tick) {
                    let (_, frame, input) = in_flight[other].pop_front().unwrap();
                    sides[s].0.add_remote_input(other, frame, input);
                }
                let input = irregular(s, tick);
                let frame = sides[s].0.add_local_input(input).expect("one local pad per tick");
                in_flight[s].push_back((tick + LINK, frame, input));
                let (rb, emu) = &mut sides[s];
                match rb.advance(emu) {
                    AdvanceResult::Advanced(n) => {
                        if n > 0 {
                            replays += 1;
                        }
                    }
                    AdvanceResult::Stall => panic!("side {s} waited on tick {tick}"),
                }
                sent_checksums[s].extend(rb.local_checksums());
            }
        }
        assert!(replays >= 10, "guesses should have been wrong often, replays: {replays}");

        // Same fingerprints as the reference, and the sides agree with each other.
        for s in 0..2 {
            assert!(sent_checksums[s].len() >= 20, "side {s}: {} fingerprints", sent_checksums[s].len());
            for &(frame, hash) in &sent_checksums[s] {
                assert_eq!(reference_sums.get(&frame), Some(&hash), "side {s}, state before frame {frame}");
            }
            for &(frame, hash) in &sent_checksums[1 - s] {
                sides[s].0.remote_checksum(frame, hash);
            }
            assert_eq!(sides[s].0.desync(), None, "side {s}");
        }
    }
}
