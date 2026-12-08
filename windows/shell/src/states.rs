//! Save states in slots, each with a thumbnail of the frame at the time of
//! saving: `%APPDATA%\AnyConsole\states\<game>-<id>\slot<N>.state` and
//! `slot<N>.png`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use iced::widget::image;

use crate::library::{self, Game};
use crate::paths;

pub const SLOTS: usize = 4;

/// Maximum width of the saved thumbnail, in pixels.
const THUMB_MAX_W: u32 = 320;

#[derive(Clone, Debug)]
pub struct Slot {
    pub state: PathBuf,
    pub thumb: PathBuf,
    /// Seconds since 1970 of when it was saved; `None` if empty.
    pub saved_at: Option<u64>,
    pub image: Option<image::Handle>,
}

impl Slot {
    pub fn is_empty(&self) -> bool {
        self.saved_at.is_none()
    }
}

pub fn dir(game: &Game) -> PathBuf {
    let name: String = game.title.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    paths::states_dir().join(format!("{name}-{}", library::path_id(&game.path)))
}

/// Reads the slots from disk (state, time and thumbnail).
pub fn slots(game: &Game) -> Vec<Slot> {
    let dir = dir(game);
    (0..SLOTS)
        .map(|i| {
            let state = dir.join(format!("slot{}.state", i + 1));
            let thumb = dir.join(format!("slot{}.png", i + 1));
            let saved_at = std::fs::metadata(&state)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            // Read now (not by path) so it changes when the slot is overwritten.
            let image = saved_at.and_then(|_| std::fs::read(&thumb).ok()).map(image::Handle::from_bytes);
            Slot { state, thumb, saved_at, image }
        })
        .collect()
}

/// Writes the thumbnail of a frame (the RGBA image on screen).
pub fn write_thumb(path: &Path, frame: &image::Handle) -> std::io::Result<()> {
    let image::Handle::Rgba { width, height, pixels, .. } = frame else {
        return Err(std::io::Error::other("frame sem pixels"));
    };
    let (w, h, rgba) = downscale(*width, *height, pixels, THUMB_MAX_W);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(std::io::Error::other)?;
    writer.write_image_data(&rgba).map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)
}

/// Downscales by nearest neighbor to `max_w` (pixel art stays sharp).
fn downscale(w: u32, h: u32, rgba: &[u8], max_w: u32) -> (u32, u32, Vec<u8>) {
    if w <= max_w {
        return (w, h, rgba.to_vec());
    }
    let nw = max_w;
    let nh = ((h as u64 * nw as u64) / w as u64).max(1) as u32;
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        let sy = (y as u64 * h as u64 / nh as u64) as usize;
        for x in 0..nw {
            let sx = (x as u64 * w as u64 / nw as u64) as usize;
            let i = (sy * w as usize + sx) * 4;
            out.extend_from_slice(&rgba[i..i + 4]);
        }
    }
    (nw, nh, out)
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// "agora", "há 5 min", "ontem"... ("now", "5 min ago", "yesterday"...)
pub fn ago(t: u64, now: u64) -> String {
    let s = now.saturating_sub(t);
    match s {
        0..60 => "agora".into(),
        60..3600 => format!("há {} min", s / 60),
        3600..86_400 => format!("há {} h", s / 3600),
        86_400..172_800 => "ontem".into(),
        _ => format!("há {} dias", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_keeps_aspect() {
        let px: Vec<u8> = (0..640 * 480).flat_map(|i| [(i % 256) as u8, 0, 0, 255]).collect();
        let (w, h, out) = downscale(640, 480, &px, 320);
        assert_eq!((w, h), (320, 240));
        assert_eq!(out.len(), 320 * 240 * 4);
        let (w, _, out2) = downscale(240, 160, &px[..240 * 160 * 4], 320);
        assert_eq!(w, 240);
        assert_eq!(out2.len(), 240 * 160 * 4);
    }

    #[test]
    fn thumb_round_trip() {
        let file = std::env::temp_dir().join(format!("anyconsole-thumb-{}.png", std::process::id()));
        let px: Vec<u8> = (0..400 * 300).flat_map(|_| [10, 20, 30, 255]).collect();
        write_thumb(&file, &image::Handle::from_rgba(400, 300, px)).unwrap();
        let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&file).unwrap()));
        let info = dec.read_info().unwrap().info().clone();
        assert_eq!((info.width, info.height), (320, 240));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(ago(100, 100), "agora");
        assert_eq!(ago(0, 7200), "há 2 h");
    }
}
