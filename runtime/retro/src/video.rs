// SPDX-License-Identifier: MPL-2.0
//! Presents the core's frames on an ANativeWindow (the shell's Surface).
//!
//! The window buffer gets the size of the core's frame plus black bars, in
//! the screen's aspect ratio; the compositor scales that buffer to the full
//! screen. That way the image keeps its aspect ratio without spending CPU on
//! scaling. With sharp pixels the frame goes into the buffer already upscaled
//! by an integer factor (nearest neighbour), and the compositor only covers
//! the remainder.

use crate::options::{Align, Aspect, Effect, Scale, View};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Where the image was last drawn, to translate the finger (which comes in
/// fractions of the Surface) into game coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Rectangle of the image on the Surface, in pixels (y from the top).
    pub rect: [f32; 4],
    /// Size of the Surface.
    pub surface: [f32; 2],
    /// Part of the frame that shows (zoom), in fractions: x0, y0, x1, y1.
    pub crop: [f32; 4],
}

static VIEWPORT: Mutex<Option<Viewport>> = Mutex::new(None);

/// Records where the image was drawn: `rect` from [`place`], the Surface, the
/// frame size and the [`crop`] rectangle.
pub fn note_viewport(rect: (i32, i32, i32, i32), surface: (u32, u32), frame: (u32, u32), crop: (u32, u32, u32, u32)) {
    let (fw, fh) = (frame.0.max(1) as f32, frame.1.max(1) as f32);
    let vp = Viewport {
        rect: [rect.0 as f32, rect.1 as f32, rect.2.max(1) as f32, rect.3.max(1) as f32],
        surface: [surface.0.max(1) as f32, surface.1.max(1) as f32],
        crop: [crop.0 as f32 / fw, crop.1 as f32 / fh, (crop.0 + crop.2) as f32 / fw, (crop.1 + crop.3) as f32 / fh],
    };
    *VIEWPORT.lock().unwrap_or_else(|e| e.into_inner()) = Some(vp);
}

pub fn viewport() -> Option<Viewport> {
    *VIEWPORT.lock().unwrap_or_else(|e| e.into_inner())
}

/// New game: until the first frame it's unknown where the image sits.
pub fn forget_viewport() {
    *VIEWPORT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// From the finger (fractions of the Surface, y downwards) to the game frame
/// (fractions), and whether it landed inside the image.
pub fn to_frame(vp: &Viewport, px: f32, py: f32) -> (f32, f32, bool) {
    let u = (px * vp.surface[0] - vp.rect[0]) / vp.rect[2];
    let v = (py * vp.surface[1] - vp.rect[1]) / vp.rect[3];
    let inside = (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v);
    let fx = vp.crop[0] + u * (vp.crop[2] - vp.crop[0]);
    let fy = vp.crop[1] + v * (vp.crop[3] - vp.crop[1]);
    (fx, fy, inside)
}

/// Aspect ratio the core reported (f32 bits; 0 = not reported). Comes from
/// av_info at load and from SET_GEOMETRY / SET_SYSTEM_AV_INFO afterwards.
static CORE_ASPECT: AtomicU32 = AtomicU32::new(0);

pub fn set_core_aspect(aspect: f32) {
    let a = if aspect.is_finite() && aspect > 0.0 { aspect } else { 0.0 };
    CORE_ASPECT.store(a.to_bits(), Relaxed);
}

fn core_aspect() -> f32 {
    f32::from_bits(CORE_ASPECT.load(Relaxed))
}

/// Aspect ratio (width / height) at which the `w`x`h` image is shown.
pub fn display_aspect(view: View, w: u32, h: u32, core: f32) -> f64 {
    let pixels = w as f64 / h.max(1) as f64;
    match view.aspect {
        Aspect::Core if core > 0.0 => core as f64,
        Aspect::Ratio(r) => r as f64,
        _ => pixels,
    }
}

/// Part of the frame that shows with zoom: (x, y, width, height), centred.
pub fn crop(w: u32, h: u32, zoom: u16) -> (u32, u32, u32, u32) {
    if zoom <= 100 || w == 0 || h == 0 {
        return (0, 0, w, h);
    }
    let z = zoom as f64 / 100.0;
    let cw = ((w as f64 / z).round() as u32).clamp(1, w);
    let ch = ((h as f64 / z).round() as u32).clamp(1, h);
    ((w - cw) / 2, (h - ch) / 2, cw, ch)
}

#[cfg(target_os = "android")]
use core::ffi::c_void;

#[cfg(target_os = "android")]
use crate::android::*;
#[cfg(target_os = "android")]
use crate::retro::{PIXEL_FORMAT_0RGB1555, PIXEL_FORMAT_RGB565, PIXEL_FORMAT_XRGB8888};

#[cfg(target_os = "android")]
pub struct Window {
    ptr: *mut ANativeWindow,
    /// Real size of the Surface, read before changing the buffer geometry.
    surface_w: u32,
    surface_h: u32,
    /// Current buffer geometry (width, height, window format).
    geometry: (i32, i32, i32),
    /// Capture Surface (ImageReader RGBX_8888): no bars and always RGBX.
    capture: bool,
}

// SAFETY: ANativeWindow is thread-safe; access is serialized by the host's Mutex.
#[cfg(target_os = "android")]
unsafe impl Send for Window {}

#[cfg(target_os = "android")]
impl Window {
    /// SAFETY: `env` and `surface` come from a JNI call in progress.
    pub unsafe fn from_surface(env: *mut jni_sys::JNIEnv, surface: jni_sys::jobject, capture: bool) -> Option<Window> {
        let ptr = unsafe { ANativeWindow_fromSurface(env, surface) };
        if ptr.is_null() {
            return None;
        }
        let (w, h) = unsafe { (ANativeWindow_getWidth(ptr), ANativeWindow_getHeight(ptr)) };
        Some(Window { ptr, surface_w: w.max(1) as u32, surface_h: h.max(1) as u32, geometry: (0, 0, 0), capture })
    }

    /// The native window, for the hardware rendering EGL surface (`hw.rs`).
    /// In such a session [`present`](Self::present) is never called: CPU
    /// locking and EGL don't mix on the same window.
    pub fn native(&self) -> *mut ANativeWindow {
        self.ptr
    }

    pub fn capture(&self) -> bool {
        self.capture
    }

    /// Draws a frame. `pitch` is in bytes, as in libretro.
    pub fn present(&mut self, data: *const c_void, width: u32, height: u32, pitch: usize, pixel_format: u32, view: View) {
        if data.is_null() || width == 0 || height == 0 {
            return;
        }
        let (full_w, full_h) = (width, height);
        // Zoom: only the middle part of the frame (the capture gets the whole frame).
        let (cx, cy, width, height) = if self.capture { (0, 0, width, height) } else { crop(width, height, view.zoom) };
        let src_bpp = if pixel_format == PIXEL_FORMAT_XRGB8888 { 4 } else { 2 };
        // SAFETY: the crop stays inside the core's frame.
        let data = unsafe { (data as *const u8).add(cy as usize * pitch + cx as usize * src_bpp) } as *const c_void;
        let l = if self.capture {
            Layout { buf_w: width, buf_h: height, x0: 0, y0: 0, m: 1 }
        } else {
            note_viewport(
                place(width, height, self.surface_w, self.surface_h, view),
                (self.surface_w, self.surface_h),
                (full_w, full_h),
                (cx, cy, width, height),
            );
            cpu_layout(width, height, self.surface_w, self.surface_h, view)
        };
        // Screen effect: only with the frame upscaled (spare rows and columns to darken).
        let effect = if l.m >= 2 { view.effect } else { Effect::None };
        let grid = effect == Effect::Lcd;
        let window_format = if self.capture || pixel_format == PIXEL_FORMAT_XRGB8888 {
            WINDOW_FORMAT_RGBX_8888
        } else {
            WINDOW_FORMAT_RGB_565
        };
        let geometry = (l.buf_w as i32, l.buf_h as i32, window_format);
        let (fw, fh, m) = ((width * l.m) as usize, (height * l.m) as usize, l.m as usize);

        // SAFETY: ptr is a valid window until Drop; buffer accesses respect
        // the width/height/stride returned by ANativeWindow_lock.
        unsafe {
            if geometry != self.geometry {
                ANativeWindow_setBuffersGeometry(self.ptr, geometry.0, geometry.1, geometry.2);
                self.geometry = geometry;
            }
            let mut buffer: ANativeWindow_Buffer = core::mem::zeroed();
            // The lock waits for a free buffer (the display releasing one): not frame work.
            let wait = std::time::Instant::now();
            let locked = ANativeWindow_lock(self.ptr, &mut buffer, core::ptr::null_mut());
            let waited = u64::try_from(wait.elapsed().as_nanos()).unwrap_or(0);
            crate::host::WAIT_NS.fetch_add(waited, std::sync::atomic::Ordering::Relaxed);
            crate::host::SCREEN_WAIT_NS.fetch_add(waited, std::sync::atomic::Ordering::Relaxed);
            if locked != 0 {
                return;
            }
            let (bw, bh) = (buffer.width as usize, buffer.height as usize);
            let (x0, y0) = (l.x0 as usize, l.y0 as usize);
            if bw < x0 + fw || bh < y0 + fh {
                ANativeWindow_unlockAndPost(self.ptr);
                return;
            }

            let bpp = if window_format == WINDOW_FORMAT_RGBX_8888 { 4 } else { 2 };
            let wide = bpp == 4; // RGBX destination: 16-bit formats are expanded
            let dst_stride = buffer.stride as usize * bpp;
            let dst = buffer.bits as *mut u8;
            // Bars: only what lies outside the frame.
            core::ptr::write_bytes(dst, 0, dst_stride * y0);
            core::ptr::write_bytes(dst.add((y0 + fh) * dst_stride), 0, dst_stride * (bh - y0 - fh));
            for y in y0..y0 + fh {
                let row = dst.add(y * dst_stride);
                core::ptr::write_bytes(row, 0, x0 * bpp);
                core::ptr::write_bytes(row.add((x0 + fw) * bpp), 0, (bw - x0 - fw) * bpp);
            }

            let src = data as *const u8;
            for y in 0..height as usize {
                let s = src.add(y * pitch);
                let d = dst.add((y0 + y * m) * dst_stride + x0 * bpp);
                match pixel_format {
                    PIXEL_FORMAT_RGB565 if !wide && m == 1 => core::ptr::copy_nonoverlapping(s, d, width as usize * 2),
                    PIXEL_FORMAT_RGB565 | PIXEL_FORMAT_0RGB1555 if wide => {
                        let s = s as *const u16;
                        let is565 = pixel_format == PIXEL_FORMAT_RGB565;
                        write_row32(d as *mut u32, width as usize, m, grid, |x| {
                            let p = s.add(x).read_unaligned();
                            rgb565_to_rgbx(if is565 { p } else { rgb1555_to_565(p) })
                        });
                    }
                    PIXEL_FORMAT_XRGB8888 => {
                        let s = s as *const u32;
                        write_row32(d as *mut u32, width as usize, m, grid, |x| xrgb8888_to_rgbx(s.add(x).read_unaligned()));
                    }
                    PIXEL_FORMAT_RGB565 | PIXEL_FORMAT_0RGB1555 => {
                        let s = s as *const u16;
                        let is565 = pixel_format == PIXEL_FORMAT_RGB565;
                        write_row16(d as *mut u16, width as usize, m, grid, |x| {
                            let p = s.add(x).read_unaligned();
                            if is565 { p } else { rgb1555_to_565(p) }
                        });
                    }
                    _ => {}
                }
                // Upscaled: the other m-1 rows are copies of the first.
                for k in 1..m {
                    core::ptr::copy_nonoverlapping(d, d.add(k * dst_stride), fw * bpp);
                }
                // Scanline / LCD: the last row of each game row is darker.
                if effect != Effect::None {
                    let last = d.add((m - 1) * dst_stride);
                    if wide {
                        let row = last as *mut u32;
                        for x in 0..fw {
                            row.add(x).write_unaligned(dim32(row.add(x).read_unaligned()));
                        }
                    } else {
                        let row = last as *mut u16;
                        for x in 0..fw {
                            row.add(x).write_unaligned(dim16(row.add(x).read_unaligned()));
                        }
                    }
                }
            }
            ANativeWindow_unlockAndPost(self.ptr);
        }
    }
}

/// 3/4 of the brightness, in each channel of a 32-bit RGBX pixel.
#[inline]
pub fn dim32(p: u32) -> u32 {
    p - ((p >> 2) & 0x3F3F_3F3F)
}

/// 3/4 of the brightness, in each channel of an RGB565 pixel.
#[inline]
pub fn dim16(p: u16) -> u16 {
    p - ((p >> 2) & 0x39E7)
}

/// A row of 32-bit pixels, each repeated `m` times. With `grid` (LCD
/// effect), the last copy of each pixel comes out darker.
///
/// # Safety
/// `d` points to `width * m` writable pixels.
#[cfg(target_os = "android")]
#[inline]
unsafe fn write_row32(d: *mut u32, width: usize, m: usize, grid: bool, mut pixel: impl FnMut(usize) -> u32) {
    for x in 0..width {
        let p = pixel(x);
        for k in 0..m {
            let v = if grid && k == m - 1 { dim32(p) } else { p };
            // SAFETY: within the row, per the function's contract.
            unsafe { d.add(x * m + k).write_unaligned(v) };
        }
    }
}

/// Like [`write_row32`], for 16-bit pixels.
///
/// # Safety
/// `d` points to `width * m` writable pixels.
#[cfg(target_os = "android")]
#[inline]
unsafe fn write_row16(d: *mut u16, width: usize, m: usize, grid: bool, mut pixel: impl FnMut(usize) -> u16) {
    for x in 0..width {
        let p = pixel(x);
        for k in 0..m {
            let v = if grid && k == m - 1 { dim16(p) } else { p };
            // SAFETY: same as above.
            unsafe { d.add(x * m + k).write_unaligned(v) };
        }
    }
}

#[cfg(target_os = "android")]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: reference obtained in from_surface.
        unsafe { ANativeWindow_release(self.ptr) };
    }
}

/// Rectangle (x, y, width, height; y from the top) of the `w`x`h` image
/// (already cropped by [`crop`]) on a `screen_w`x`screen_h` screen, according
/// to the [`View`]'s [`Scale`], aspect ratio and alignment.
pub fn place(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View) -> (i32, i32, i32, i32) {
    place_with(w, h, screen_w, screen_h, view, core_aspect())
}

/// [`place`] with the core's aspect ratio given (for the tests).
pub fn place_with(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View, core: f32) -> (i32, i32, i32, i32) {
    if w == 0 || h == 0 || screen_w == 0 || screen_h == 0 || view.scale == Scale::Stretch {
        return (0, 0, screen_w as i32, screen_h as i32);
    }
    let dar = display_aspect(view, w, h, core);
    let (sw, sh) = (screen_w as f64, screen_h as f64);
    // Integer: the height is a multiple of the original and the width follows the aspect ratio.
    let k = (sh / h as f64).min(sw / (h as f64 * dar)).floor();
    let (vw, vh) = if view.scale == Scale::Integer && k >= 1.0 {
        let vh = h as f64 * k;
        (vh * dar, vh)
    } else if sw / sh > dar {
        // The screen doesn't fit an integer multiple, or it's fit mode: the largest that fits.
        (sh * dar, sh)
    } else {
        (sw, sw / dar)
    };
    let (vw, vh) = ((vw.round() as i32).min(screen_w as i32), (vh.round() as i32).min(screen_h as i32));
    let x = (screen_w as i32 - vw) / 2;
    let y = match view.align {
        Align::Center => (screen_h as i32 - vh) / 2,
        Align::Top => 0,
        Align::Bottom => screen_h as i32 - vh,
    };
    (x, y, vw, vh)
}

/// Window buffer for the software path: total size, where the frame sits
/// and its upscale factor `m` (1 without sharp pixels).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub buf_w: u32,
    pub buf_h: u32,
    pub x0: u32,
    pub y0: u32,
    pub m: u32,
}

/// Longest side of the upscaled frame: beyond that the CPU cost isn't worth it.
const MAX_SHARP: u32 = 2048;

/// The whole buffer covers the screen; the frame (upscaled `m` times) covers the
/// [`place`] rectangle. The compositor scales the buffer to the screen.
pub fn cpu_layout(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View) -> Layout {
    let (x, y, vw, vh) = place(w, h, screen_w, screen_h, view);
    let (vw, vh) = (vw.max(1) as u32, vh.max(1) as u32);
    // A screen effect also upscales: it needs rows and columns to darken.
    let mut m = if view.sharp || view.effect != Effect::None { (vw / w).min(vh / h).clamp(1, 8) } else { 1 };
    while m > 1 && (w * m > MAX_SHARP || h * m > MAX_SHARP) {
        m -= 1;
    }
    let (fw, fh) = (w * m, h * m);
    // Buffer pixels per screen pixel, on each axis.
    let (kx, ky) = (fw as f64 / vw as f64, fh as f64 / vh as f64);
    let buf_w = ((screen_w as f64 * kx).round() as u32).max(fw);
    let buf_h = ((screen_h as f64 * ky).round() as u32).max(fh);
    let x0 = ((x as f64 * kx).round() as u32).min(buf_w - fw);
    let y0 = ((y as f64 * ky).round() as u32).min(buf_h - fh);
    Layout { buf_w, buf_h, x0, y0, m }
}

/// Buffer size (frame + bars) with the screen's aspect ratio.
pub fn letterbox(w: u32, h: u32, screen_w: u32, screen_h: u32) -> (u32, u32) {
    let screen = screen_w as f64 / screen_h as f64;
    let image = w as f64 / h as f64;
    if screen >= image {
        (((h as f64 * screen).round() as u32).max(w), h)
    } else {
        (w, ((w as f64 / screen).round() as u32).max(h))
    }
}

/// libretro XRGB8888 (0x00RRGGBB) to the window's RGBX_8888 (bytes R,G,B,X).
#[inline]
pub fn xrgb8888_to_rgbx(p: u32) -> u32 {
    0xFF00_0000 | ((p & 0xFF) << 16) | (p & 0xFF00) | ((p >> 16) & 0xFF)
}

/// RGB565 to RGBX_8888 (bytes R,G,B,X), replicating the high bits into the low ones.
#[inline]
pub fn rgb565_to_rgbx(p: u16) -> u32 {
    let r = ((p >> 11) & 0x1F) as u32;
    let g = ((p >> 5) & 0x3F) as u32;
    let b = (p & 0x1F) as u32;
    let (r, g, b) = ((r << 3) | (r >> 2), (g << 2) | (g >> 4), (b << 3) | (b >> 2));
    0xFF00_0000 | (b << 16) | (g << 8) | r
}

#[inline]
pub fn rgb1555_to_565(p: u16) -> u16 {
    let r = (p >> 10) & 0x1F;
    let g = (p >> 5) & 0x1F;
    let b = p & 0x1F;
    (r << 11) | (((g << 1) | (g >> 4)) << 5) | b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letterbox_gba_on_wide_phone() {
        // 240x160 (3:2) on a 2400x1080 (20:9) screen: bars on the sides.
        assert_eq!(letterbox(240, 160, 2400, 1080), (356, 160));
    }

    #[test]
    fn letterbox_on_tall_screen() {
        // Portrait screen: bars at the top and bottom.
        assert_eq!(letterbox(240, 160, 1080, 2400), (240, 533));
    }

    #[test]
    fn letterbox_same_aspect_has_no_bars() {
        assert_eq!(letterbox(320, 240, 1600, 1200), (320, 240));
    }

    #[test]
    fn fit_layout_matches_letterbox() {
        // GBA on a 2400x1080 screen, without sharpness: the same buffer as before.
        let l = cpu_layout(240, 160, 2400, 1080, View::default());
        assert_eq!((l.buf_w, l.buf_h, l.m), (356, 160, 1));
        assert_eq!((l.x0, l.y0), (58, 0));
    }

    #[test]
    fn integer_and_stretch_places() {
        // 240x160 fits 6x in 2400x1080 (1440x960), centred.
        let v = |scale| View { scale, ..View::default() };
        assert_eq!(place_with(240, 160, 2400, 1080, v(Scale::Integer), 0.0), (480, 60, 1440, 960));
        assert_eq!(place_with(240, 160, 2400, 1080, v(Scale::Stretch), 0.0), (0, 0, 2400, 1080));
        // Screen smaller than the image: integer becomes fit.
        assert_eq!(place_with(640, 480, 320, 240, v(Scale::Integer), 0.0), (0, 0, 320, 240));
    }

    #[test]
    fn aspect_of_the_core_and_fixed() {
        // PS2 at 640x448 with the core's 4:3: 1440x1080 on a 2400x1080 screen.
        let fit = View::default();
        assert_eq!(place_with(640, 448, 2400, 1080, fit, 4.0 / 3.0), (480, 0, 1440, 1080));
        // No core aspect ratio: the pixels' one.
        assert_eq!(place_with(640, 448, 2400, 1080, fit, 0.0), (428, 0, 1543, 1080));
        // Forced 16:9.
        let wide = View { aspect: Aspect::Ratio(16.0 / 9.0), ..fit };
        assert_eq!(place_with(640, 448, 2400, 1080, wide, 4.0 / 3.0), (240, 0, 1920, 1080));
        // Square pixels ignore the core.
        let square = View { aspect: Aspect::Square, ..fit };
        assert_eq!(place_with(256, 224, 2400, 1080, square, 4.0 / 3.0), place_with(256, 224, 2400, 1080, fit, 0.0));
        // Integer with 4:3: height is a multiple (224 x 4 = 896), width from the aspect ratio.
        let int = View { scale: Scale::Integer, ..fit };
        assert_eq!(place_with(256, 224, 2400, 1080, int, 4.0 / 3.0), (602, 92, 1195, 896));
    }

    #[test]
    fn align_on_portrait() {
        let top = View { align: Align::Top, ..View::default() };
        assert_eq!(place_with(320, 240, 1080, 2400, top, 0.0), (0, 0, 1080, 810));
        let bottom = View { align: Align::Bottom, ..View::default() };
        assert_eq!(place_with(320, 240, 1080, 2400, bottom, 0.0), (0, 1590, 1080, 810));
    }

    #[test]
    fn dedo_no_frame_com_tarja_e_zoom() {
        // 1440x1080 image in the middle of a 2400x1080 screen, whole 320x240 frame.
        note_viewport((480, 0, 1440, 1080), (2400, 1080), (320, 240), (0, 0, 320, 240));
        let vp = viewport().unwrap();
        assert_eq!(to_frame(&vp, 0.5, 0.5), (0.5, 0.5, true));
        let (x, _, inside) = to_frame(&vp, 0.1, 0.5);
        assert!(!inside && x < 0.0, "on the bar");
        // 200% zoom: the image shows the middle of the frame.
        note_viewport((480, 0, 1440, 1080), (2400, 1080), (320, 240), (80, 60, 160, 120));
        let vp = viewport().unwrap();
        let (x, y, inside) = to_frame(&vp, 480.0 / 2400.0, 0.0);
        assert!(inside && (x - 0.25).abs() < 1e-6 && (y - 0.25).abs() < 1e-6);
        forget_viewport();
        assert!(viewport().is_none());
    }

    #[test]
    fn escurece_um_quarto() {
        assert_eq!(dim32(0xFFFF_FFFF), 0xC0C0_C0C0);
        assert_eq!(dim32(0), 0);
        // 565 white: R 31->24, G 63->48, B 31->24.
        assert_eq!(dim16(0xFFFF), (24 << 11) | (48 << 5) | 24);
    }

    #[test]
    fn zoom_crops_the_middle() {
        assert_eq!(crop(320, 240, 100), (0, 0, 320, 240));
        assert_eq!(crop(320, 240, 200), (80, 60, 160, 120));
        assert_eq!(crop(256, 224, 125), (25, 22, 205, 179));
    }

    #[test]
    fn sharp_layout_upscales_the_frame() {
        let l = cpu_layout(240, 160, 2400, 1080, View { scale: Scale::Integer, sharp: true, ..View::default() });
        // Factor 6 covers the whole area: the buffer becomes the screen, 1:1.
        assert_eq!(l, Layout { buf_w: 2400, buf_h: 1080, x0: 480, y0: 60, m: 6 });
        let l = cpu_layout(240, 160, 2400, 1080, View { scale: Scale::Fit, sharp: true, ..View::default() });
        assert_eq!(l.m, 6);
        assert!(l.x0 + 240 * 6 <= l.buf_w && l.y0 + 160 * 6 <= l.buf_h);
        // A large frame doesn't go past the limit.
        let l = cpu_layout(1024, 768, 3200, 1440, View { scale: Scale::Fit, sharp: true, ..View::default() });
        assert!(1024 * l.m <= MAX_SHARP && l.m >= 1);
        // Stretch: the frame is the whole buffer.
        let l = cpu_layout(256, 224, 2400, 1080, View { scale: Scale::Stretch, sharp: false, ..View::default() });
        assert_eq!(l, Layout { buf_w: 256, buf_h: 224, x0: 0, y0: 0, m: 1 });
    }

    #[test]
    fn pixel_conversions() {
        assert_eq!(xrgb8888_to_rgbx(0x00112233), 0xFF332211);
        assert_eq!(rgb1555_to_565(0x7FFF), 0xFFFF);
        assert_eq!(rgb1555_to_565(0x0000), 0x0000);
        assert_eq!(rgb1555_to_565(0x7C00), 0xF800); // pure red
        assert_eq!(rgb565_to_rgbx(0xF800), 0xFF0000FF); // red: R byte first
        assert_eq!(rgb565_to_rgbx(0xFFFF), 0xFFFFFFFF);
        assert_eq!(rgb565_to_rgbx(0x0000), 0xFF000000);
    }
}
