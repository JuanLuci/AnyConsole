// SPDX-License-Identifier: MPL-2.0
//! The pace of a game running in real time: the game speed the shell asked for
//! (`anyconsole.speed`) turned into "is the frame heard" and "when may the next
//! one start". Plain functions, without Windows types, so they can be tested.
//!
//! The same as Android's `emu_loop` (`runtime/retro/src/host.rs`): away from
//! normal speed the sound is muted (at the wrong pace it would be hiss or echo)
//! and a timer sets the pace; at normal speed the audio queue sets it, if there
//! is sound. Online both devices run the same frames at the same pace, so the
//! speed stays at 1. `step` doesn't come here: it runs as fast as it can.

use std::time::{Duration, Instant};

/// How the next real-time frame runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// The speed actually used: 1 online.
    pub speed: f32,
    /// The frame makes no sound.
    pub mute: bool,
    /// A timer sets the pace. Otherwise waiting for the audio queue does.
    pub timer: bool,
}

/// The pace for `speed` (the shell's option), `online` (a netplay session is on)
/// and `audio` (the corehost has a sound device).
pub fn pace(speed: f32, online: bool, audio: bool) -> Pace {
    let speed = if online || !speed.is_finite() || speed <= 0.0 { 1.0 } else { speed };
    let normal = speed == 1.0;
    Pace { speed, mute: !normal, timer: !normal || !audio }
}

/// How far behind the timer may fall (a slow machine) before it stops trying to catch up.
const CATCH_UP: Duration = Duration::from_millis(100);

/// The timer's deadlines, frame after frame.
#[derive(Debug, Default)]
pub struct Clock {
    next: Option<Instant>,
    last: Option<Pace>,
}

impl Clock {
    /// Forgets the deadline (paused): the next frame counts from when it runs.
    pub fn reset(&mut self) {
        *self = Clock::default();
    }

    /// When the next frame may start, for a frame that ended at `now`; `None`
    /// when the audio queue sets the pace. `fps` is the core's.
    pub fn next(&mut self, pace: Pace, fps: f64, now: Instant) -> Option<Instant> {
        let changed = self.last.replace(pace) != Some(pace);
        if !pace.timer {
            self.next = None;
            return None;
        }
        let fps = if fps > 1.0 { fps } else { 60.0 };
        let interval = Duration::from_secs_f64(1.0 / (fps * f64::from(pace.speed)));
        let base = match self.next {
            // A new speed counts from now: frames owed at the old one aren't run in a burst.
            Some(n) if !changed && n + CATCH_UP >= now => n,
            _ => now,
        };
        let next = base + interval;
        self.next = Some(next);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FPS: f64 = 60.0;

    fn frame(speed: f32) -> Duration {
        Duration::from_secs_f64(1.0 / (FPS * f64::from(speed)))
    }

    #[test]
    fn normal_speed_is_heard_and_paced_by_the_audio() {
        assert_eq!(pace(1.0, false, true), Pace { speed: 1.0, mute: false, timer: false });
        // Without a sound device the timer keeps the core's rate.
        assert_eq!(pace(1.0, false, false), Pace { speed: 1.0, mute: false, timer: true });
        let t0 = Instant::now();
        let mut clock = Clock::default();
        assert_eq!(clock.next(pace(1.0, false, true), FPS, t0), None);
        assert_eq!(clock.next(pace(1.0, false, false), FPS, t0), Some(t0 + frame(1.0)));
        assert_eq!(clock.next(pace(1.0, false, false), FPS, t0 + frame(1.0)), Some(t0 + frame(1.0) * 2));
    }

    #[test]
    fn fast_forward_is_muted_and_timed() {
        let p = pace(4.0, false, true);
        assert_eq!(p, Pace { speed: 4.0, mute: true, timer: true });
        let t0 = Instant::now();
        let mut clock = Clock::default();
        assert_eq!(clock.next(p, FPS, t0), Some(t0 + frame(4.0)));
        // Deadlines follow each other, not the end of each frame: a fast frame doesn't slow the pace.
        assert_eq!(clock.next(p, FPS, t0 + Duration::from_millis(1)), Some(t0 + frame(4.0) * 2));
    }

    #[test]
    fn slow_motion_is_muted_and_timed() {
        let p = pace(0.5, false, true);
        assert_eq!(p, Pace { speed: 0.5, mute: true, timer: true });
        let t0 = Instant::now();
        let mut clock = Clock::default();
        assert_eq!(clock.next(p, FPS, t0), Some(t0 + frame(0.5)));
        assert_eq!(frame(0.5).as_micros(), 33_333, "twice a normal frame");
    }

    #[test]
    fn back_to_normal_does_not_catch_up() {
        let t0 = Instant::now();
        let mut clock = Clock::default();
        // At 4x on a machine that can't keep up: the deadline falls behind the clock.
        let fast = pace(4.0, false, false);
        clock.next(fast, FPS, t0);
        let late = t0 + Duration::from_millis(50);
        assert!(clock.next(fast, FPS, late).unwrap() < late);
        // Back at 1x: one frame from now, not a run of frames until the old deadline is met.
        let normal = pace(1.0, false, false);
        assert_eq!(clock.next(normal, FPS, late), Some(late + frame(1.0)));
        assert_eq!(clock.next(normal, FPS, late + frame(1.0)), Some(late + frame(1.0) * 2));

        // From slow motion, the same: the next frame doesn't wait for the slow deadline.
        let slow = pace(0.5, false, false);
        let t1 = late + Duration::from_secs(1);
        clock.next(slow, FPS, t1);
        assert_eq!(clock.next(normal, FPS, t1), Some(t1 + frame(1.0)));

        // With sound the audio takes the pace back, and a later timed stretch starts fresh.
        clock.next(pace(1.0, false, true), FPS, t1);
        let t2 = t1 + Duration::from_secs(5);
        assert_eq!(clock.next(fast, FPS, t2), Some(t2 + frame(4.0)));
    }

    #[test]
    fn online_ignores_the_speed() {
        for speed in [0.5, 2.0, 4.0] {
            assert_eq!(pace(speed, true, true), Pace { speed: 1.0, mute: false, timer: false });
            assert_eq!(pace(speed, true, false), Pace { speed: 1.0, mute: false, timer: true });
        }
        let t0 = Instant::now();
        let mut clock = Clock::default();
        assert_eq!(clock.next(pace(4.0, true, false), FPS, t0), Some(t0 + frame(1.0)));
    }

    #[test]
    fn a_slow_machine_stops_catching_up() {
        let p = pace(1.0, false, false);
        let t0 = Instant::now();
        let mut clock = Clock::default();
        clock.next(p, FPS, t0);
        let stuck = t0 + Duration::from_millis(500);
        assert_eq!(clock.next(p, FPS, stuck), Some(stuck + frame(1.0)));
    }

    #[test]
    fn reset_counts_from_the_next_frame() {
        let p = pace(1.0, false, false);
        let t0 = Instant::now();
        let mut clock = Clock::default();
        clock.next(p, FPS, t0);
        clock.reset();
        let later = t0 + Duration::from_millis(30);
        assert_eq!(clock.next(p, FPS, later), Some(later + frame(1.0)));
    }

    #[test]
    fn bad_speeds_are_normal() {
        for speed in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(pace(speed, false, true).speed, 1.0, "{speed}");
        }
    }
}
