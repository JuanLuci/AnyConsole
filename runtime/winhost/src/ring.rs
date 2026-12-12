// SPDX-License-Identifier: MPL-2.0
//! Copy of `runtime/retro/src/ring.rs`, which another workstream is changing right now.
//! TODO: unify when the Android and Windows adapters share the libretro
//! session (probably in a common crate).
//!
//! Circular sample queue with one producer (emulation thread) and one
//! consumer (real-time audio thread). No locks or allocation on the
//! consumer side, which must not block.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering::*};

pub struct Ring {
    buf: Box<[UnsafeCell<i16>]>,
    mask: usize,
    /// Total samples written so far (only the producer changes it).
    head: AtomicUsize,
    /// Total samples read so far (only the consumer changes it).
    tail: AtomicUsize,
}

// SAFETY: producer and consumer touch disjoint positions of the buffer;
// ownership of each position passes from one to the other via the atomic counters.
unsafe impl Sync for Ring {}

impl Ring {
    /// `capacity` in samples, rounded up to a power of 2.
    pub fn new(capacity: usize) -> Ring {
        let size = capacity.next_power_of_two().max(2);
        Ring {
            buf: (0..size).map(|_| UnsafeCell::new(0)).collect(),
            mask: size - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.mask + 1
    }

    /// Samples waiting to be played.
    pub fn len(&self) -> usize {
        self.head.load(Acquire).wrapping_sub(self.tail.load(Acquire))
    }

    /// Producer: writes whatever fits and returns how many samples went in.
    pub fn push(&self, data: &[i16]) -> usize {
        let head = self.head.load(Relaxed);
        let free = self.capacity() - head.wrapping_sub(self.tail.load(Acquire));
        let n = data.len().min(free);
        for (i, &s) in data[..n].iter().enumerate() {
            // SAFETY: free position: the consumer doesn't read past `head`.
            unsafe { *self.buf[(head + i) & self.mask].get() = s };
        }
        self.head.store(head.wrapping_add(n), Release);
        n
    }

    /// Consumer: reads whatever is there and returns how many samples came out.
    pub fn pop(&self, out: &mut [i16]) -> usize {
        let tail = self.tail.load(Relaxed);
        let n = out.len().min(self.head.load(Acquire).wrapping_sub(tail));
        for (i, o) in out[..n].iter_mut().enumerate() {
            // SAFETY: position published by the producer and not yet released.
            *o = unsafe { *self.buf[(tail + i) & self.mask].get() };
        }
        self.tail.store(tail.wrapping_add(n), Release);
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn push_pop_wraps_around() {
        let r = Ring::new(8);
        let mut out = [0i16; 8];
        for round in 0..10i16 {
            assert_eq!(r.push(&[round, round + 1, round + 2, round + 3, round + 4]), 5);
            assert_eq!(r.pop(&mut out[..5]), 5);
            assert_eq!(&out[..5], &[round, round + 1, round + 2, round + 3, round + 4]);
        }
        assert_eq!(r.len(), 0);
    }

    #[test]
    fn push_stops_when_full_and_pop_when_empty() {
        let r = Ring::new(4);
        assert_eq!(r.push(&[1, 2, 3, 4, 5, 6]), 4);
        let mut out = [0i16; 6];
        assert_eq!(r.pop(&mut out), 4);
        assert_eq!(&out[..4], &[1, 2, 3, 4]);
        assert_eq!(r.pop(&mut out), 0);
    }

    #[test]
    fn concurrent_stream_arrives_in_order() {
        let r = Arc::new(Ring::new(64));
        let producer = {
            let r = r.clone();
            std::thread::spawn(move || {
                let mut next = 0i32;
                while next < 100_000 {
                    let chunk: Vec<i16> = (next..(next + 37).min(100_000)).map(|v| v as i16).collect();
                    let mut sent = 0;
                    while sent < chunk.len() {
                        sent += r.push(&chunk[sent..]);
                    }
                    next += chunk.len() as i32;
                }
            })
        };
        let mut expected = 0i32;
        let mut out = [0i16; 29];
        while expected < 100_000 {
            let n = r.pop(&mut out);
            for &v in &out[..n] {
                assert_eq!(v, expected as i16);
                expected += 1;
            }
        }
        producer.join().unwrap();
    }
}
