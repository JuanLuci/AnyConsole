// SPDX-License-Identifier: MPL-2.0
//! Copy of `runtime/retro/src/resample.rs`, which another workstream is changing right now.
//! TODO: unify when the Android and Windows adapters share the libretro
//! session (probably in a common crate).
//!
//! Sample rate conversion, stereo, 16 bits.
//!
//! Cores use rates the hardware doesn't have (the GBA, for example, outputs 32768 or
//! 65536 Hz), and the audio output works at the device rate (WASAPI's mix
//! format). Linear interpolation: cheap and with no delay, good enough
//! for 8/16/32-bit console sound. It can be swapped for sinc if needed.

pub struct Resampler {
    /// How many input frames we advance per output frame.
    step: f64,
    /// Position of the next output frame, counted from `prev` (index 0).
    pos: f64,
    /// Last frame of the previous call, to interpolate across the seam.
    prev: [i16; 2],
    out: Vec<i16>,
}

impl Resampler {
    pub fn new(in_rate: f64, out_rate: f64) -> Resampler {
        Resampler { step: in_rate / out_rate, pos: 1.0, prev: [0; 2], out: Vec::new() }
    }

    /// Converts interleaved samples (L, R, L, R...). The result is valid until
    /// the next call.
    pub fn process(&mut self, input: &[i16]) -> &[i16] {
        self.out.clear();
        let n = input.len() / 2;
        if n == 0 {
            return &self.out;
        }
        // Frame i of the sequence [prev, input...].
        let frame = |i: usize| if i == 0 { self.prev } else { [input[2 * i - 2], input[2 * i - 1]] };
        self.out.reserve(((n as f64 / self.step) as usize + 2) * 2);
        while self.pos < n as f64 {
            let i = self.pos as usize;
            let t = self.pos - i as f64;
            let (a, b) = (frame(i), frame(i + 1));
            for c in 0..2 {
                self.out.push((a[c] as f64 + (b[c] as f64 - a[c] as f64) * t).round() as i16);
            }
            self.pos += self.step;
        }
        self.pos -= n as f64;
        self.prev = frame(n);
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_rate_passes_samples_through() {
        // The last frame of each block only comes out on the next call (it needs
        // its neighbour to interpolate), so the output lags by one frame.
        let mut r = Resampler::new(48000.0, 48000.0);
        let all: Vec<i16> = (0..40).collect();
        let mut out = r.process(&all[..20]).to_vec();
        out.extend_from_slice(r.process(&all[20..]));
        assert_eq!(out, &all[..38]);
    }

    #[test]
    fn output_length_follows_the_ratio_across_calls() {
        // 65536 -> 48000 in blocks the size of one GBA video frame.
        let mut r = Resampler::new(65536.0, 48000.0);
        let block = vec![0i16; 1097 * 2];
        let total: usize = (0..600).map(|_| r.process(&block).len() / 2).sum();
        let expected = 600.0 * 1097.0 * 48000.0 / 65536.0;
        assert!((total as f64 - expected).abs() <= 1.0, "{total} vs {expected}");
    }

    #[test]
    fn interpolates_between_frames() {
        // Doubling the rate inserts the midpoint between neighbouring frames.
        let mut r = Resampler::new(1.0, 2.0);
        r.process(&[0, 0]);
        assert_eq!(r.process(&[100, -100]), &[0, 0, 50, -50]);
        assert_eq!(r.process(&[100, -100]), &[100, -100, 100, -100]);
    }
}
