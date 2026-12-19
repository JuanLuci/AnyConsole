//! Cover generated while there's no game art, same as Android's
//! (`ui/components/CoverArt.kt`): a color fixed by the title and two circles
//! whose position also comes from the hash. Drawn in RGBA right here (with
//! antialiased edges), to become an iced `image::Handle`.

use crate::theme::{self, Rgb};

fn lerp_white(c: Rgb, t: f32) -> [f32; 3] {
    let ch = |v: u32| v as f32 + (255.0 - v as f32) * t;
    [ch((c >> 16) & 0xFF), ch((c >> 8) & 0xFF), ch(c & 0xFF)]
}

/// RGBA `w`×`h` of the cover for `seed` (the game title).
pub fn render(seed: &str, w: u32, h: u32) -> Vec<u8> {
    let base = theme::cover_color(seed);
    let hash = theme::java_hash(seed) as u32;
    let (wf, hf) = (w as f32, h as f32);
    let min_dim = wf.min(hf);
    let big = min_dim * (0.9 + ((hash >> 4) & 7) as f32 / 20.0);
    let cx = wf * (0.55 + ((hash >> 8) & 7) as f32 / 18.0);
    let cy = hf * (((hash >> 12) & 7) as f32 / 14.0 - 0.1);
    let small = big * 0.45;
    let (sx, sy) = (cx - big * 0.55, cy + big * 0.55);

    let bg = lerp_white(base, 0.0);
    let c1 = lerp_white(base, 0.10);
    let c2 = lerp_white(base, 0.20);
    // Coverage from 0 to 1 of a circle at the pixel's center (1 px edge).
    let cover = |px: f32, py: f32, x: f32, y: f32, r: f32| (r - ((px - x).powi(2) + (py - y).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0);

    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = bg;
            let a1 = cover(px, py, cx, cy, big);
            let a2 = cover(px, py, sx, sy, small);
            for i in 0..3 {
                c[i] += (c1[i] - c[i]) * a1;
                c[i] += (c2[i] - c[i]) * a2;
            }
            let o = ((y * w + x) * 4) as usize;
            out[o] = c[0].round() as u8;
            out[o + 1] = c[1].round() as u8;
            out[o + 2] = c[2].round() as u8;
            out[o + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_sized() {
        let a = render("Night Courier", 64, 36);
        assert_eq!(a.len(), 64 * 36 * 4);
        assert_eq!(a, render("Night Courier", 64, 36), "always the same cover");
        assert_ne!(a, render("Pixel Harbor", 64, 36));
        assert!(a.chunks(4).all(|p| p[3] == 255));
    }
}
