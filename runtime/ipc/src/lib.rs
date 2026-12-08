// SPDX-License-Identifier: MIT
//! Shared-memory input channel between the AnyConsole shell and its cores.
//!
//! The shell creates a region of [`REGION_SIZE`] bytes, writes each
//! controller's state with [`Slot::write`] and passes the region to the core,
//! which maps it read-only and queries it with [`Slot::read`] once per frame.
//!
//! - Android: ashmem region; the fd goes over AIDL (`ICore.setInputChannel`).
//! - Windows: anonymous file mapping; the HANDLE is inherited via the core
//!   process's command line (see [`shm`]).
//!
//! The [`frame`] module has the video frame transport in the opposite
//! direction (core -> shell), also over shared memory.
//!
//! Each port is protected by a seqlock: the writer never waits, and the reader
//! never sees a half-written state. There is one writer per port (the shell).
//!
//! The layout is a stable ABI: it is mirrored in `core-api/include/anyconsole_ipc.h`.
//! If the layout changes, bump [`VERSION`].

#![allow(clippy::missing_safety_doc)]

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::*, fence};

#[cfg(target_os = "android")]
mod channel;
#[cfg(windows)]
#[path = "channel_windows.rs"]
mod channel;
#[cfg(all(any(target_os = "android", windows), feature = "exports"))]
mod ffi;
pub mod frame;
#[cfg(all(target_os = "android", feature = "exports"))]
mod jni;
#[cfg(windows)]
#[path = "shm_windows.rs"]
pub mod shm;
mod sys;

#[cfg(any(target_os = "android", windows))]
pub use channel::Channel;
pub use sys::now_ns;

/// "ACI1" in little-endian.
pub const MAGIC: u32 = u32::from_le_bytes(*b"ACI1");
pub const VERSION: u32 = 1;
pub const PORTS: usize = 4;
/// lx, ly, rx, ry, l2, r2.
pub const AXES: usize = 6;
pub const REGION_SIZE: usize = 4096;

/// How many times the reader tries before giving up for a frame. Only runs out
/// if the writer dies in the middle of a write (seq stuck at an odd value).
const MAX_READ_RETRIES: u32 = 64;

#[repr(C, align(64))]
#[derive(Default)]
pub struct Header {
    pub magic: AtomicU32,
    pub version: AtomicU32,
    pub ports: AtomicU32,
    pub slot_size: AtomicU32,
}

/// State of one port. 64 aligned bytes: each port on its own cache line,
/// so a write to one doesn't invalidate reads of another.
#[repr(C, align(64))]
#[derive(Default)]
pub struct Slot {
    seq: AtomicU32,
    buttons: AtomicU32,
    time_ns: AtomicU64,
    axes: [AtomicU32; AXES],
    /// Finger pointing at the screen: x, y (f32 bits) and [`PadState::pointer_flags`].
    /// Fits in the spare room of the 64 bytes: an old core ignores it, an old shell leaves it zero.
    pointer: [AtomicU32; 3],
}

/// Motion of one port's controller (for player 1, the phone itself), with its
/// own seqlock: the shell writes it at the sensors' pace, apart from the
/// buttons. It sits after the slots, so the layout of the slots and
/// [`VERSION`] stay the same: an old core never reads it, and an old shell
/// leaves it zeroed.
#[repr(C, align(64))]
#[derive(Default)]
pub struct MotionSlot {
    seq: AtomicU32,
    /// Reserved (0).
    _reserved: AtomicU32,
    accel: [AtomicU32; 3],
    gyro: [AtomicU32; 3],
}

#[repr(C)]
#[derive(Default)]
pub struct InputBlock {
    pub header: Header,
    pub slots: [Slot; PORTS],
    pub motion: [MotionSlot; PORTS],
}

const _: () = assert!(size_of::<Header>() == 64);
const _: () = assert!(size_of::<Slot>() == 64);
const _: () = assert!(size_of::<MotionSlot>() == 64);
const _: () = assert!(size_of::<InputBlock>() <= REGION_SIZE);

/// What the libretro sensor interface hands the core: accelerometer in g and
/// gyroscope in rad/s, already on the axes the core expects (the shell turns
/// the phone's axes into the console controller's, e.g. the Wii Remote's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionState {
    pub accel: [f32; 3],
    pub gyro: [f32; 3],
}

impl MotionSlot {
    /// Only one writer per port.
    pub fn write(&self, state: &MotionState) {
        let seq = self.seq.load(Relaxed);
        self.seq.store(seq.wrapping_add(1), Relaxed);
        fence(Release);
        for (slot, value) in self.accel.iter().zip(state.accel) {
            slot.store(value.to_bits(), Relaxed);
        }
        for (slot, value) in self.gyro.iter().zip(state.gyro) {
            slot.store(value.to_bits(), Relaxed);
        }
        self.seq.store(seq.wrapping_add(2), Release);
    }

    /// A consistent reading, or `None` if the writer is stuck midway.
    pub fn read(&self) -> Option<MotionState> {
        for _ in 0..MAX_READ_RETRIES {
            let before = self.seq.load(Acquire);
            if before & 1 == 0 {
                let mut state = MotionState::default();
                for (out, slot) in state.accel.iter_mut().zip(&self.accel) {
                    *out = f32::from_bits(slot.load(Relaxed));
                }
                for (out, slot) in state.gyro.iter_mut().zip(&self.gyro) {
                    *out = f32::from_bits(slot.load(Relaxed));
                }
                fence(Acquire);
                if self.seq.load(Relaxed) == before {
                    return Some(state);
                }
            }
            core::hint::spin_loop();
        }
        None
    }
}

/// State of one controller. `time_ns` is [`now_ns`] at the moment of the write
/// (CLOCK_MONOTONIC on Android, QueryPerformanceCounter on Windows), the same
/// clock in both processes: the core computes latency with it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadState {
    pub time_ns: u64,
    pub buttons: u32,
    pub axes: [f32; AXES],
    /// Where the finger points, 0 to 1 across the whole screen (the core's Surface),
    /// x to the right and y down. Valid with [`POINTER_DOWN`] in `pointer_flags`.
    pub pointer: [f32; 2],
    pub pointer_flags: u32,
}

/// `pointer_flags`: a finger pointing (Wii, light gun, DS touch screen).
pub const POINTER_DOWN: u32 = 1;

impl InputBlock {
    /// Fills in the header. The region (ashmem or mapping) starts out zeroed.
    pub fn init(&self) {
        self.header.magic.store(MAGIC, Relaxed);
        self.header.version.store(VERSION, Relaxed);
        self.header.ports.store(PORTS as u32, Relaxed);
        self.header.slot_size.store(size_of::<Slot>() as u32, Relaxed);
        fence(Release);
    }

    /// Checks that the region was created by a compatible version of the shell.
    pub fn is_valid(&self) -> bool {
        fence(Acquire);
        self.header.magic.load(Relaxed) == MAGIC
            && self.header.version.load(Relaxed) == VERSION
            && self.header.ports.load(Relaxed) as usize == PORTS
            && self.header.slot_size.load(Relaxed) as usize == size_of::<Slot>()
    }
}

impl Slot {
    /// Only one writer per port.
    pub fn write(&self, state: &PadState) {
        let seq = self.seq.load(Relaxed);
        self.seq.store(seq.wrapping_add(1), Relaxed);
        fence(Release);
        self.time_ns.store(state.time_ns, Relaxed);
        self.buttons.store(state.buttons, Relaxed);
        for (slot, value) in self.axes.iter().zip(state.axes) {
            slot.store(value.to_bits(), Relaxed);
        }
        self.pointer[0].store(state.pointer[0].to_bits(), Relaxed);
        self.pointer[1].store(state.pointer[1].to_bits(), Relaxed);
        self.pointer[2].store(state.pointer_flags, Relaxed);
        self.seq.store(seq.wrapping_add(2), Release);
    }

    /// Reads a consistent state, or `None` if the writer is stuck in the
    /// middle of a write.
    pub fn read(&self) -> Option<PadState> {
        for _ in 0..MAX_READ_RETRIES {
            let before = self.seq.load(Acquire);
            if before & 1 == 0 {
                let mut state = PadState {
                    time_ns: self.time_ns.load(Relaxed),
                    buttons: self.buttons.load(Relaxed),
                    axes: [0.0; AXES],
                    pointer: [f32::from_bits(self.pointer[0].load(Relaxed)), f32::from_bits(self.pointer[1].load(Relaxed))],
                    pointer_flags: self.pointer[2].load(Relaxed),
                };
                for (out, slot) in state.axes.iter_mut().zip(&self.axes) {
                    *out = f32::from_bits(slot.load(Relaxed));
                }
                fence(Acquire);
                if self.seq.load(Relaxed) == before {
                    return Some(state);
                }
            }
            core::hint::spin_loop();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn header_roundtrip() {
        let block = InputBlock::default();
        assert!(!block.is_valid());
        block.init();
        assert!(block.is_valid());
    }

    #[test]
    fn write_then_read() {
        let block = InputBlock::default();
        let state = PadState {
            time_ns: 42,
            buttons: 0b1010,
            axes: [0.5, -0.25, 1.0, -1.0, 0.0, 0.75],
            pointer: [0.25, 0.75],
            pointer_flags: POINTER_DOWN,
        };
        block.slots[2].write(&state);
        assert_eq!(block.slots[2].read(), Some(state));
        assert_eq!(block.slots[0].read(), Some(PadState::default()));
    }

    #[test]
    fn motion_write_then_read() {
        let block = InputBlock::default();
        let state = MotionState { accel: [0.0, -0.5, 1.0], gyro: [0.1, 0.2, -3.0] };
        block.motion[1].write(&state);
        assert_eq!(block.motion[1].read(), Some(state));
        assert_eq!(block.motion[0].read(), Some(MotionState::default()));
        // The slots don't move: an old core still finds the buttons where they were.
        assert_eq!(core::mem::offset_of!(InputBlock, motion), 64 + 64 * PORTS);
    }

    #[test]
    fn stuck_writer_gives_none() {
        let block = InputBlock::default();
        block.slots[0].seq.store(1, Relaxed); // writer "died" midway
        assert_eq!(block.slots[0].read(), None);
    }

    /// The writer stores states where every field derives from the same number.
    /// If the reader saw a half-done write, the fields would disagree.
    #[test]
    fn no_torn_reads_under_contention() {
        let block = Arc::new(InputBlock::default());
        let done = Arc::new(AtomicBool::new(false));

        let writer = {
            let block = Arc::clone(&block);
            let done = Arc::clone(&done);
            std::thread::spawn(move || {
                let mut n: u32 = 0;
                while !done.load(Relaxed) {
                    n = n.wrapping_add(1);
                    let f = n as f32;
                    block.slots[0].write(&PadState { time_ns: n as u64, buttons: n, axes: [f; AXES], ..Default::default() });
                }
            })
        };

        let mut consistent = 0u32;
        for _ in 0..200_000 {
            if let Some(s) = block.slots[0].read() {
                assert_eq!(s.time_ns, s.buttons as u64, "leitura rasgada: {s:?}");
                assert!(s.axes.iter().all(|&a| a == s.buttons as f32), "leitura rasgada: {s:?}");
                consistent += 1;
            }
        }
        done.store(true, Relaxed);
        writer.join().unwrap();
        assert!(consistent > 0);
    }
}
