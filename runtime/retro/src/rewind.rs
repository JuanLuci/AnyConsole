// SPDX-License-Identifier: MPL-2.0
//! Rewind: a tape with the game's recent states.
//!
//! Storing the whole state every frame doesn't fit (300 KB of a SNES is 18
//! MB per second). Since almost all memory stays the same from one frame to
//! the next, the tape keeps the last state whole and, going back, only the
//! difference from each one to the next: the XOR of the two, with runs of zeros
//! counted instead of written. Stepping back applies the difference to the
//! current state and removes it from the tape. When the tape goes over budget,
//! the oldest differences are dropped. It's RetroArch's scheme.

use std::collections::VecDeque;

/// Every how many frames to store, by state size: a large state costs more
/// to serialize and compare. None: too large (PS2, GameCube), the tape stays
/// off.
pub fn interval_for(size: usize) -> Option<u32> {
    match size {
        0 => None,
        s if s <= 1 << 20 => Some(1),
        s if s <= 4 << 20 => Some(2),
        s if s <= 16 << 20 => Some(4),
        _ => None,
    }
}

pub struct Rewind {
    /// The last stored state, whole.
    current: Vec<u8>,
    /// Each one rebuilds the previous state from the next; the newest at the end.
    deltas: VecDeque<Vec<u8>>,
    bytes: usize,
    budget: usize,
}

impl Rewind {
    pub fn new(budget: usize) -> Rewind {
        Rewind { current: Vec::new(), deltas: VecDeque::new(), bytes: 0, budget }
    }

    /// Steps that can be rewound.
    pub fn len(&self) -> usize {
        self.deltas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.deltas.is_empty()
    }

    /// Bytes of the stored differences.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Empties the tape (new game).
    pub fn clear(&mut self) {
        self.current.clear();
        self.deltas.clear();
        self.bytes = 0;
    }

    /// Stores a new state (the one from the frame that just ran).
    pub fn push(&mut self, state: &[u8]) {
        if !self.current.is_empty() && self.current.len() == state.len() {
            let delta = encode(&self.current, state);
            self.bytes += delta.len();
            self.deltas.push_back(delta);
            while self.bytes > self.budget {
                match self.deltas.pop_front() {
                    Some(old) => self.bytes -= old.len(),
                    None => break,
                }
            }
        } else {
            // First state, or the core changed size: the tape starts over.
            self.deltas.clear();
            self.bytes = 0;
        }
        self.current.clear();
        self.current.extend_from_slice(state);
    }

    /// Steps back once: the previous state, to load into the core. None at the start of the tape.
    pub fn step_back(&mut self) -> Option<&[u8]> {
        let delta = self.deltas.pop_back()?;
        self.bytes -= delta.len();
        apply(&mut self.current, &delta);
        Some(&self.current)
    }
}

/// Difference from `a` to `b` (same size): a sequence of (zeros, n, n bytes
/// of XOR), with the numbers as varints. Applied to `b`, it gives `a`.
fn encode(a: &[u8], b: &[u8]) -> Vec<u8> {
    /// Consecutive equal bytes that still go into the literal: each token costs a few bytes.
    const GAP: usize = 8;
    let mut out = Vec::new();
    let n = a.len().min(b.len());
    let mut i = 0;
    loop {
        let start = i;
        while i < n && a[i] == b[i] {
            i += 1;
        }
        if i == n {
            break;
        }
        let lit = i;
        // End of the last differing byte (exclusive).
        let mut end = i;
        while i < n {
            if a[i] != b[i] {
                i += 1;
                end = i;
            } else if i - end >= GAP {
                break;
            } else {
                i += 1;
            }
        }
        i = end;
        varint(&mut out, lit - start);
        varint(&mut out, end - lit);
        out.extend(a[lit..end].iter().zip(&b[lit..end]).map(|(x, y)| x ^ y));
    }
    out
}

/// Applies a difference from [encode] (XOR in place).
fn apply(state: &mut [u8], delta: &[u8]) {
    let (mut pos, mut d) = (0usize, 0usize);
    while d < delta.len() {
        let (zeros, used) = read_varint(&delta[d..]);
        d += used;
        let (len, used) = read_varint(&delta[d..]);
        d += used;
        pos = pos.saturating_add(zeros);
        let lit = &delta[d.min(delta.len())..d.saturating_add(len).min(delta.len())];
        let end = pos.saturating_add(lit.len()).min(state.len());
        for (s, x) in state[pos.min(end)..end].iter_mut().zip(lit) {
            *s ^= x;
        }
        d = d.saturating_add(len);
        pos = pos.saturating_add(len);
    }
}

fn varint(out: &mut Vec<u8>, mut v: usize) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn read_varint(b: &[u8]) -> (usize, usize) {
    let mut v = 0usize;
    for (i, &byte) in b.iter().enumerate().take(10) {
        v |= ((byte & 0x7F) as usize) << (7 * i);
        if byte & 0x80 == 0 {
            return (v, i + 1);
        }
    }
    (v, b.len().min(10))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(seed: u8, len: usize) -> Vec<u8> {
        (0..len).map(|i| if i % 97 == 0 { seed.wrapping_add(i as u8) } else { (i / 7) as u8 }).collect()
    }

    #[test]
    fn diferenca_refaz_o_anterior() {
        let a = state(1, 5000);
        let mut b = a.clone();
        b[0] ^= 1;
        b[10] = 99;
        b[11] = 98;
        b[4999] = 7;
        let d = encode(&a, &b);
        assert!(d.len() < 40, "pouca mudança, diferença pequena: {}", d.len());
        let mut x = b.clone();
        apply(&mut x, &d);
        assert_eq!(x, a);
        // Equal: empty difference.
        assert!(encode(&a, &a).is_empty());
    }

    #[test]
    fn diferenca_de_estados_todos_diferentes() {
        let a: Vec<u8> = (0..300).map(|i| i as u8).collect();
        let b: Vec<u8> = (0..300).map(|i| !(i as u8)).collect();
        let mut x = b.clone();
        apply(&mut x, &encode(&a, &b));
        assert_eq!(x, a);
    }

    #[test]
    fn fita_volta_na_ordem() {
        let mut r = Rewind::new(1 << 20);
        let states: Vec<Vec<u8>> = (0..10).map(|k| state(k, 2000)).collect();
        for s in &states {
            r.push(s);
        }
        assert_eq!(r.len(), 9);
        for k in (0..9).rev() {
            assert_eq!(r.step_back().unwrap(), &states[k][..], "passo {k}");
        }
        assert!(r.step_back().is_none());
        assert_eq!(r.bytes(), 0);
    }

    #[test]
    fn orcamento_tira_as_mais_antigas() {
        let mut r = Rewind::new(200);
        for k in 0..100u8 {
            r.push(&state(k, 4000));
        }
        assert!(r.bytes() <= 200);
        assert!(r.len() > 0 && r.len() < 99);
        let kept = r.len();
        let mut steps = 0;
        let mut last = Vec::new();
        while let Some(s) = r.step_back() {
            last = s.to_vec();
            steps += 1;
        }
        assert_eq!(steps, kept);
        assert_eq!(last, state(99 - kept as u8, 4000));
    }

    #[test]
    fn tamanho_novo_recomeca() {
        let mut r = Rewind::new(1 << 20);
        r.push(&state(0, 100));
        r.push(&state(1, 100));
        r.push(&state(2, 200));
        assert_eq!(r.len(), 0);
        r.push(&state(3, 200));
        assert_eq!(r.step_back().unwrap(), &state(2, 200)[..]);
    }

    #[test]
    fn intervalo_pelo_tamanho() {
        assert_eq!(interval_for(0), None);
        assert_eq!(interval_for(300 << 10), Some(1));
        assert_eq!(interval_for(3 << 20), Some(2));
        assert_eq!(interval_for(10 << 20), Some(4));
        assert_eq!(interval_for(40 << 20), None);
    }
}
