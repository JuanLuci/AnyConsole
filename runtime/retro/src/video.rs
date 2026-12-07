// SPDX-License-Identifier: MIT
//! Apresenta os frames do core numa ANativeWindow (a Surface do shell).
//!
//! O buffer da janela recebe o tamanho do frame do core acrescido de tarjas
//! pretas, na proporção da tela; o compositor escala esse buffer pra tela
//! inteira. Assim a imagem mantém a proporção sem gastar CPU com escala.
//! Com pixels nítidos o frame entra no buffer já ampliado por um fator
//! inteiro (vizinho mais próximo), e o compositor só cobre a sobra.

use crate::options::{Align, Aspect, Effect, Scale, View};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Onde a imagem foi desenhada da última vez, pra traduzir o dedo (que vem
/// em frações da Surface) pra coordenada do jogo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Retângulo da imagem na Surface, em pixels (y de cima).
    pub rect: [f32; 4],
    /// Tamanho da Surface.
    pub surface: [f32; 2],
    /// Parte do frame que aparece (zoom), em frações: x0, y0, x1, y1.
    pub crop: [f32; 4],
}

static VIEWPORT: Mutex<Option<Viewport>> = Mutex::new(None);

/// Guarda onde a imagem foi desenhada: `rect` de [`place`], a Surface, o
/// tamanho do frame e o recorte de [`crop`].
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

/// Jogo novo: até o primeiro frame não se sabe onde a imagem fica.
pub fn forget_viewport() {
    *VIEWPORT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Do dedo (frações da Surface, y pra baixo) pro frame do jogo (frações),
/// e se caiu dentro da imagem.
pub fn to_frame(vp: &Viewport, px: f32, py: f32) -> (f32, f32, bool) {
    let u = (px * vp.surface[0] - vp.rect[0]) / vp.rect[2];
    let v = (py * vp.surface[1] - vp.rect[1]) / vp.rect[3];
    let inside = (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v);
    let fx = vp.crop[0] + u * (vp.crop[2] - vp.crop[0]);
    let fy = vp.crop[1] + v * (vp.crop[3] - vp.crop[1]);
    (fx, fy, inside)
}

/// Proporção que o core informou (bits de f32; 0 = não informou). Vem do
/// av_info no load e de SET_GEOMETRY / SET_SYSTEM_AV_INFO depois.
static CORE_ASPECT: AtomicU32 = AtomicU32::new(0);

pub fn set_core_aspect(aspect: f32) {
    let a = if aspect.is_finite() && aspect > 0.0 { aspect } else { 0.0 };
    CORE_ASPECT.store(a.to_bits(), Relaxed);
}

fn core_aspect() -> f32 {
    f32::from_bits(CORE_ASPECT.load(Relaxed))
}

/// Proporção (largura / altura) em que a imagem `w`x`h` aparece.
pub fn display_aspect(view: View, w: u32, h: u32, core: f32) -> f64 {
    let pixels = w as f64 / h.max(1) as f64;
    match view.aspect {
        Aspect::Core if core > 0.0 => core as f64,
        Aspect::Ratio(r) => r as f64,
        _ => pixels,
    }
}

/// Parte do frame que aparece com o zoom: (x, y, largura, altura), centralizada.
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
    pub fn present(&mut self, data: *const c_void, width: u32, height: u32, pitch: usize, pixel_format: u32, view: View) {
        if data.is_null() || width == 0 || height == 0 {
            return;
        }
        let (full_w, full_h) = (width, height);
        // Zoom: só a parte do meio do frame (a captura recebe o frame inteiro).
        let (cx, cy, width, height) = if self.capture { (0, 0, width, height) } else { crop(width, height, view.zoom) };
        let src_bpp = if pixel_format == PIXEL_FORMAT_XRGB8888 { 4 } else { 2 };
        // SAFETY: o recorte fica dentro do frame do core.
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
        // Efeito de tela: só com o frame ampliado (sobra linha e coluna pra escurecer).
        let effect = if l.m >= 2 { view.effect } else { Effect::None };
        let grid = effect == Effect::Lcd;
        let window_format = if self.capture || pixel_format == PIXEL_FORMAT_XRGB8888 {
            WINDOW_FORMAT_RGBX_8888
        } else {
            WINDOW_FORMAT_RGB_565
        };
        let geometry = (l.buf_w as i32, l.buf_h as i32, window_format);
        let (fw, fh, m) = ((width * l.m) as usize, (height * l.m) as usize, l.m as usize);

        // SAFETY: ptr é uma janela válida até Drop; os acessos ao buffer
        // respeitam largura/altura/stride devolvidos por ANativeWindow_lock.
        unsafe {
            if geometry != self.geometry {
                ANativeWindow_setBuffersGeometry(self.ptr, geometry.0, geometry.1, geometry.2);
                self.geometry = geometry;
            }
            let mut buffer: ANativeWindow_Buffer = core::mem::zeroed();
            // O lock espera um buffer livre (a tela soltar um): não é trabalho do frame.
            let wait = std::time::Instant::now();
            let locked = ANativeWindow_lock(self.ptr, &mut buffer, core::ptr::null_mut());
            crate::host::WAIT_NS.fetch_add(
                u64::try_from(wait.elapsed().as_nanos()).unwrap_or(0),
                std::sync::atomic::Ordering::Relaxed,
            );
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
            let wide = bpp == 4; // destino RGBX: formatos de 16 bits são expandidos
            let dst_stride = buffer.stride as usize * bpp;
            let dst = buffer.bits as *mut u8;
            // Tarjas: só o que fica fora do frame.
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
                // Ampliado: as outras m-1 linhas são cópia da primeira.
                for k in 1..m {
                    core::ptr::copy_nonoverlapping(d, d.add(k * dst_stride), fw * bpp);
                }
                // Scanline / LCD: a última linha de cada linha do jogo mais escura.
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

/// 3/4 do brilho, em cada canal de um pixel RGBX de 32 bits.
#[inline]
pub fn dim32(p: u32) -> u32 {
    p - ((p >> 2) & 0x3F3F_3F3F)
}

/// 3/4 do brilho, em cada canal de um pixel RGB565.
#[inline]
pub fn dim16(p: u16) -> u16 {
    p - ((p >> 2) & 0x39E7)
}

/// Uma linha de pixels de 32 bits, cada um repetido `m` vezes. Com `grid`
/// (efeito LCD), a última cópia de cada pixel sai mais escura.
///
/// # Safety
/// `d` aponta pra `width * m` pixels graváveis.
#[cfg(target_os = "android")]
#[inline]
unsafe fn write_row32(d: *mut u32, width: usize, m: usize, grid: bool, mut pixel: impl FnMut(usize) -> u32) {
    for x in 0..width {
        let p = pixel(x);
        for k in 0..m {
            let v = if grid && k == m - 1 { dim32(p) } else { p };
            // SAFETY: dentro da linha, pelo contrato da função.
            unsafe { d.add(x * m + k).write_unaligned(v) };
        }
    }
}

/// Como [`write_row32`], pra pixels de 16 bits.
///
/// # Safety
/// `d` aponta pra `width * m` pixels graváveis.
#[cfg(target_os = "android")]
#[inline]
unsafe fn write_row16(d: *mut u16, width: usize, m: usize, grid: bool, mut pixel: impl FnMut(usize) -> u16) {
    for x in 0..width {
        let p = pixel(x);
        for k in 0..m {
            let v = if grid && k == m - 1 { dim16(p) } else { p };
            // SAFETY: idem.
            unsafe { d.add(x * m + k).write_unaligned(v) };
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

/// Retângulo (x, y, largura, altura; y a partir de cima) da imagem `w`x`h`
/// (já recortada por [`crop`]) numa tela `screen_w`x`screen_h`, conforme o
/// [`Scale`], a proporção e o alinhamento da [`View`].
pub fn place(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View) -> (i32, i32, i32, i32) {
    place_with(w, h, screen_w, screen_h, view, core_aspect())
}

/// [`place`] com a proporção do core dada (pros testes).
pub fn place_with(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View, core: f32) -> (i32, i32, i32, i32) {
    if w == 0 || h == 0 || screen_w == 0 || screen_h == 0 || view.scale == Scale::Stretch {
        return (0, 0, screen_w as i32, screen_h as i32);
    }
    let dar = display_aspect(view, w, h, core);
    let (sw, sh) = (screen_w as f64, screen_h as f64);
    // Inteiro: a altura é múltiplo da original e a largura segue a proporção.
    let k = (sh / h as f64).min(sw / (h as f64 * dar)).floor();
    let (vw, vh) = if view.scale == Scale::Integer && k >= 1.0 {
        let vh = h as f64 * k;
        (vh * dar, vh)
    } else if sw / sh > dar {
        // Tela inteira não cabe no inteiro, ou é ajustar: o maior que cabe.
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

/// Buffer da janela pro caminho por software: tamanho total, onde o frame
/// fica e o fator `m` de ampliação dele (1 sem pixels nítidos).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub buf_w: u32,
    pub buf_h: u32,
    pub x0: u32,
    pub y0: u32,
    pub m: u32,
}

/// Maior lado do frame ampliado: acima disso o custo de CPU não compensa.
const MAX_SHARP: u32 = 2048;

/// O buffer inteiro cobre a tela; o frame (ampliado `m` vezes) cobre o
/// retângulo de [`place`]. O compositor escala o buffer pra tela.
pub fn cpu_layout(w: u32, h: u32, screen_w: u32, screen_h: u32, view: View) -> Layout {
    let (x, y, vw, vh) = place(w, h, screen_w, screen_h, view);
    let (vw, vh) = (vw.max(1) as u32, vh.max(1) as u32);
    // Efeito de tela também amplia: precisa de linhas e colunas pra escurecer.
    let mut m = if view.sharp || view.effect != Effect::None { (vw / w).min(vh / h).clamp(1, 8) } else { 1 };
    while m > 1 && (w * m > MAX_SHARP || h * m > MAX_SHARP) {
        m -= 1;
    }
    let (fw, fh) = (w * m, h * m);
    // Pixels do buffer por pixel da tela, em cada eixo.
    let (kx, ky) = (fw as f64 / vw as f64, fh as f64 / vh as f64);
    let buf_w = ((screen_w as f64 * kx).round() as u32).max(fw);
    let buf_h = ((screen_h as f64 * ky).round() as u32).max(fh);
    let x0 = ((x as f64 * kx).round() as u32).min(buf_w - fw);
    let y0 = ((y as f64 * ky).round() as u32).min(buf_h - fh);
    Layout { buf_w, buf_h, x0, y0, m }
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
    fn fit_layout_matches_letterbox() {
        // GBA numa tela 2400x1080, sem nitidez: o mesmo buffer de antes.
        let l = cpu_layout(240, 160, 2400, 1080, View::default());
        assert_eq!((l.buf_w, l.buf_h, l.m), (356, 160, 1));
        assert_eq!((l.x0, l.y0), (58, 0));
    }

    #[test]
    fn integer_and_stretch_places() {
        // 240x160 cabe 6x em 2400x1080 (1440x960), centralizado.
        let v = |scale| View { scale, ..View::default() };
        assert_eq!(place_with(240, 160, 2400, 1080, v(Scale::Integer), 0.0), (480, 60, 1440, 960));
        assert_eq!(place_with(240, 160, 2400, 1080, v(Scale::Stretch), 0.0), (0, 0, 2400, 1080));
        // Tela menor que a imagem: inteiro vira ajustar.
        assert_eq!(place_with(640, 480, 320, 240, v(Scale::Integer), 0.0), (0, 0, 320, 240));
    }

    #[test]
    fn aspect_of_the_core_and_fixed() {
        // PS2 a 640x448 com 4:3 do core: 1440x1080 numa tela 2400x1080.
        let fit = View::default();
        assert_eq!(place_with(640, 448, 2400, 1080, fit, 4.0 / 3.0), (480, 0, 1440, 1080));
        // Sem proporção do core: a dos pixels.
        assert_eq!(place_with(640, 448, 2400, 1080, fit, 0.0), (428, 0, 1543, 1080));
        // 16:9 forçado.
        let wide = View { aspect: Aspect::Ratio(16.0 / 9.0), ..fit };
        assert_eq!(place_with(640, 448, 2400, 1080, wide, 4.0 / 3.0), (240, 0, 1920, 1080));
        // Pixels quadrados ignoram o core.
        let square = View { aspect: Aspect::Square, ..fit };
        assert_eq!(place_with(256, 224, 2400, 1080, square, 4.0 / 3.0), place_with(256, 224, 2400, 1080, fit, 0.0));
        // Inteiro com 4:3: altura múltipla (224 x 4 = 896), largura pela proporção.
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
        // Imagem 1440x1080 no meio de uma tela 2400x1080, frame 320x240 inteiro.
        note_viewport((480, 0, 1440, 1080), (2400, 1080), (320, 240), (0, 0, 320, 240));
        let vp = viewport().unwrap();
        assert_eq!(to_frame(&vp, 0.5, 0.5), (0.5, 0.5, true));
        let (x, _, inside) = to_frame(&vp, 0.1, 0.5);
        assert!(!inside && x < 0.0, "na tarja");
        // Zoom 200%: a imagem mostra o meio do frame.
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
        // 565 branco: R 31->24, G 63->48, B 31->24.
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
        // Fator 6 cobre a área inteira: o buffer vira a tela, 1:1.
        assert_eq!(l, Layout { buf_w: 2400, buf_h: 1080, x0: 480, y0: 60, m: 6 });
        let l = cpu_layout(240, 160, 2400, 1080, View { scale: Scale::Fit, sharp: true, ..View::default() });
        assert_eq!(l.m, 6);
        assert!(l.x0 + 240 * 6 <= l.buf_w && l.y0 + 160 * 6 <= l.buf_h);
        // Frame grande não passa do limite.
        let l = cpu_layout(1024, 768, 3200, 1440, View { scale: Scale::Fit, sharp: true, ..View::default() });
        assert!(1024 * l.m <= MAX_SHARP && l.m >= 1);
        // Esticar: o frame é o buffer todo.
        let l = cpu_layout(256, 224, 2400, 1080, View { scale: Scale::Stretch, sharp: false, ..View::default() });
        assert_eq!(l, Layout { buf_w: 256, buf_h: 224, x0: 0, y0: 0, m: 1 });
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
