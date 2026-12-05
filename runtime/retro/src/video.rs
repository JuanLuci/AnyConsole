// SPDX-License-Identifier: MIT
//! Apresenta os frames do core numa ANativeWindow (a Surface do shell).
//!
//! O buffer da janela recebe o tamanho do frame do core acrescido de tarjas
//! pretas, na proporção da tela; o compositor escala esse buffer pra tela
//! inteira. Assim a imagem mantém a proporção sem gastar CPU com escala.

#[cfg(target_os = "android")]
use core::ffi::c_void;

#[cfg(target_os = "android")]
use crate::android::*;
#[cfg(target_os = "android")]
use crate::retro::{PIXEL_FORMAT_0RGB1555, PIXEL_FORMAT_RGB565, PIXEL_FORMAT_XRGB8888};

#[cfg(target_os = "android")]
pub struct Window {
    ptr: *mut ANativeWindow,
    /// Tamanho real da Surface, lido antes de mudar a geometria do buffer.
    surface_w: u32,
    surface_h: u32,
    /// Geometria atual do buffer (largura, altura, formato da janela).
    geometry: (i32, i32, i32),
    /// Surface de captura (ImageReader RGBX_8888): sem tarjas e sempre RGBX.
    capture: bool,
}

// SAFETY: ANativeWindow é thread-safe; o acesso é serializado pelo Mutex do host.
#[cfg(target_os = "android")]
unsafe impl Send for Window {}

#[cfg(target_os = "android")]
impl Window {
    /// SAFETY: `env` e `surface` vêm de uma chamada JNI em andamento.
    pub unsafe fn from_surface(env: *mut jni_sys::JNIEnv, surface: jni_sys::jobject, capture: bool) -> Option<Window> {
        let ptr = unsafe { ANativeWindow_fromSurface(env, surface) };
        if ptr.is_null() {
            return None;
        }
        let (w, h) = unsafe { (ANativeWindow_getWidth(ptr), ANativeWindow_getHeight(ptr)) };
        Some(Window { ptr, surface_w: w.max(1) as u32, surface_h: h.max(1) as u32, geometry: (0, 0, 0), capture })
    }

    /// A janela nativa, pra superfície EGL da renderização por hardware
    /// (`hw.rs`). Numa sessão assim o [`present`](Self::present) nunca é
    /// chamado: o lock da CPU e o EGL não se misturam na mesma janela.
    pub fn native(&self) -> *mut ANativeWindow {
        self.ptr
    }

    pub fn capture(&self) -> bool {
        self.capture
    }

    /// Desenha um frame. `pitch` é em bytes, como em libretro.
    pub fn present(&mut self, data: *const c_void, width: u32, height: u32, pitch: usize, pixel_format: u32) {
        if data.is_null() || width == 0 || height == 0 {
            return;
        }
        let (buf_w, buf_h) =
            if self.capture { (width, height) } else { letterbox(width, height, self.surface_w, self.surface_h) };
        let window_format = if self.capture || pixel_format == PIXEL_FORMAT_XRGB8888 {
            WINDOW_FORMAT_RGBX_8888
        } else {
            WINDOW_FORMAT_RGB_565
        };
        let geometry = (buf_w as i32, buf_h as i32, window_format);

        // SAFETY: ptr é uma janela válida até Drop; os acessos ao buffer
        // respeitam largura/altura/stride devolvidos por ANativeWindow_lock.
        unsafe {
            if geometry != self.geometry {
                ANativeWindow_setBuffersGeometry(self.ptr, geometry.0, geometry.1, geometry.2);
                self.geometry = geometry;
            }
            let mut buffer: ANativeWindow_Buffer = core::mem::zeroed();
            if ANativeWindow_lock(self.ptr, &mut buffer, core::ptr::null_mut()) != 0 {
                return;
            }
            if buffer.width < width as i32 || buffer.height < height as i32 {
                ANativeWindow_unlockAndPost(self.ptr);
                return;
            }

            let bpp = if window_format == WINDOW_FORMAT_RGBX_8888 { 4 } else { 2 };
            let wide = bpp == 4; // destino RGBX: formatos de 16 bits são expandidos
            let dst_stride = buffer.stride as usize * bpp;
            let dst = buffer.bits as *mut u8;
            // Tarjas: zera o buffer inteiro (é pequeno: tamanho do frame do core).
            core::ptr::write_bytes(dst, 0, dst_stride * buffer.height as usize);

            let x0 = (buffer.width as usize - width as usize) / 2;
            let y0 = (buffer.height as usize - height as usize) / 2;
            let src = data as *const u8;
            for y in 0..height as usize {
                let s = src.add(y * pitch);
                let d = dst.add((y0 + y) * dst_stride + x0 * bpp);
                match pixel_format {
                    PIXEL_FORMAT_RGB565 if !wide => core::ptr::copy_nonoverlapping(s, d, width as usize * 2),
                    PIXEL_FORMAT_RGB565 | PIXEL_FORMAT_0RGB1555 if wide => {
                        let s = s as *const u16;
                        let d = d as *mut u32;
                        let is565 = pixel_format == PIXEL_FORMAT_RGB565;
                        for x in 0..width as usize {
                            let p = s.add(x).read_unaligned();
                            let p = if is565 { p } else { rgb1555_to_565(p) };
                            d.add(x).write_unaligned(rgb565_to_rgbx(p));
                        }
                    }
                    PIXEL_FORMAT_XRGB8888 => {
                        let s = s as *const u32;
                        let d = d as *mut u32;
                        for x in 0..width as usize {
                            d.add(x).write_unaligned(xrgb8888_to_rgbx(s.add(x).read_unaligned()));
                        }
                    }
                    PIXEL_FORMAT_0RGB1555 => {
                        let s = s as *const u16;
                        let d = d as *mut u16;
                        for x in 0..width as usize {
                            d.add(x).write_unaligned(rgb1555_to_565(s.add(x).read_unaligned()));
                        }
                    }
                    _ => {}
                }
            }
            ANativeWindow_unlockAndPost(self.ptr);
        }
    }
}

#[cfg(target_os = "android")]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: referência obtida em from_surface.
        unsafe { ANativeWindow_release(self.ptr) };
    }
}

/// Tamanho do buffer (frame + tarjas) com a proporção da tela.
pub fn letterbox(w: u32, h: u32, screen_w: u32, screen_h: u32) -> (u32, u32) {
    let screen = screen_w as f64 / screen_h as f64;
    let image = w as f64 / h as f64;
    if screen >= image {
        (((h as f64 * screen).round() as u32).max(w), h)
    } else {
        (w, ((w as f64 / screen).round() as u32).max(h))
    }
}

/// XRGB8888 de libretro (0x00RRGGBB) pra RGBX_8888 da janela (bytes R,G,B,X).
#[inline]
pub fn xrgb8888_to_rgbx(p: u32) -> u32 {
    0xFF00_0000 | ((p & 0xFF) << 16) | (p & 0xFF00) | ((p >> 16) & 0xFF)
}

/// RGB565 pra RGBX_8888 (bytes R,G,B,X), replicando os bits altos nos baixos.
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
        // 240x160 (3:2) numa tela 2400x1080 (20:9): tarjas nas laterais.
        assert_eq!(letterbox(240, 160, 2400, 1080), (356, 160));
    }

    #[test]
    fn letterbox_on_tall_screen() {
        // Tela em retrato: tarjas em cima e embaixo.
        assert_eq!(letterbox(240, 160, 1080, 2400), (240, 533));
    }

    #[test]
    fn letterbox_same_aspect_has_no_bars() {
        assert_eq!(letterbox(320, 240, 1600, 1200), (320, 240));
    }

    #[test]
    fn pixel_conversions() {
        assert_eq!(xrgb8888_to_rgbx(0x00112233), 0xFF332211);
        assert_eq!(rgb1555_to_565(0x7FFF), 0xFFFF);
        assert_eq!(rgb1555_to_565(0x0000), 0x0000);
        assert_eq!(rgb1555_to_565(0x7C00), 0xF800); // vermelho puro
        assert_eq!(rgb565_to_rgbx(0xF800), 0xFF0000FF); // vermelho: byte R primeiro
        assert_eq!(rgb565_to_rgbx(0xFFFF), 0xFFFFFFFF);
        assert_eq!(rgb565_to_rgbx(0x0000), 0xFF000000);
    }
}
