// SPDX-License-Identifier: MIT
//! Conversão dos formatos de pixel do libretro pro formato da shared memory
//! de frames: XRGB8888 (`u32` LE `0xFFRRGGBB`, bytes B, G, R, 0xFF).

use anyconsole_retro::retro::{PIXEL_FORMAT_0RGB1555, PIXEL_FORMAT_RGB565, PIXEL_FORMAT_XRGB8888};

#[inline]
fn expand5(v: u32) -> u32 {
    (v << 3) | (v >> 2)
}

#[inline]
fn expand6(v: u32) -> u32 {
    (v << 2) | (v >> 4)
}

#[inline]
pub fn rgb565_to_xrgb(p: u16) -> u32 {
    let p = p as u32;
    0xFF00_0000 | expand5(p >> 11) << 16 | expand6((p >> 5) & 0x3F) << 8 | expand5(p & 0x1F)
}

#[inline]
pub fn rgb1555_to_xrgb(p: u16) -> u32 {
    let p = p as u32;
    0xFF00_0000 | expand5((p >> 10) & 0x1F) << 16 | expand5((p >> 5) & 0x1F) << 8 | expand5(p & 0x1F)
}

/// Copia um frame do core (`src`, `pitch` bytes por linha, no formato
/// libretro `format`) pra `dst` em XRGB8888 com pitch `dst_pitch`.
///
/// # Safety
/// `src` aponta pra `height` linhas de `pitch` bytes, cada uma com pelo menos
/// `width` pixels do formato dado.
pub unsafe fn convert(
    src: *const u8,
    width: usize,
    height: usize,
    pitch: usize,
    format: u32,
    dst: &mut [u8],
    dst_pitch: usize,
) {
    for y in 0..height {
        let line = &mut dst[y * dst_pitch..y * dst_pitch + width * 4];
        // SAFETY: linha `y` do frame do core, garantida pelo chamador.
        let s = unsafe { src.add(y * pitch) };
        for (x, out) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // SAFETY: idem; leituras desalinhadas porque o pitch é livre.
            let px = unsafe {
                match format {
                    PIXEL_FORMAT_XRGB8888 => (s as *const u32).add(x).read_unaligned() | 0xFF00_0000,
                    PIXEL_FORMAT_RGB565 => rgb565_to_xrgb((s as *const u16).add(x).read_unaligned()),
                    PIXEL_FORMAT_0RGB1555 => rgb1555_to_xrgb((s as *const u16).add(x).read_unaligned()),
                    _ => 0xFF00_0000,
                }
            };
            out.copy_from_slice(&px.to_le_bytes());
        }
    }
}

/// XRGB8888 (bytes B, G, R, X) pra RGB de 8 bits, pro PNG.
pub fn xrgb_to_rgb(data: &[u8], width: usize, height: usize, pitch: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for px in data[y * pitch..y * pitch + width * 4].as_chunks::<4>().0 {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
        }
    }
    out
}

/// Copia o frame lido do FBO de um core com renderização por hardware
/// (`glReadPixels` em BGRA: `width * 4` bytes por linha, sem folga) pra
/// XRGB8888 em `dst`. Com `flip` (bottom_left_origin, o padrão do GL) a
/// primeira linha lida é a de baixo da imagem. O alfa vira 0xFF: o do core é
/// qualquer coisa.
pub fn copy_bgra(src: &[u8], width: usize, height: usize, flip: bool, dst: &mut [u8], dst_pitch: usize) {
    let row = width * 4;
    for y in 0..height {
        let s = if flip { height - 1 - y } else { y };
        let line = &src[s * row..s * row + row];
        let out = &mut dst[y * dst_pitch..y * dst_pitch + row];
        for (o, i) in out.as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0) {
            *o = [i[0], i[1], i[2], 0xFF];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_to_full_range() {
        assert_eq!(rgb565_to_xrgb(0xFFFF), 0xFFFF_FFFF);
        assert_eq!(rgb565_to_xrgb(0x0000), 0xFF00_0000);
        assert_eq!(rgb565_to_xrgb(0xF800), 0xFFFF_0000);
        assert_eq!(rgb565_to_xrgb(0x07E0), 0xFF00_FF00);
        assert_eq!(rgb1555_to_xrgb(0x7FFF), 0xFFFF_FFFF);
        assert_eq!(rgb1555_to_xrgb(0x001F), 0xFF00_00FF);
    }

    #[test]
    fn convert_respects_pitches_and_formats() {
        // 2x2 em RGB565 com pitch de 6 bytes (um pixel de sobra por linha).
        let src: [u16; 6] = [0xF800, 0x07E0, 0xAAAA, 0x001F, 0xFFFF, 0xAAAA];
        let mut dst = vec![0u8; 2 * 12];
        unsafe { convert(src.as_ptr().cast(), 2, 2, 6, PIXEL_FORMAT_RGB565, &mut dst, 12) };
        assert_eq!(&dst[0..8], &[0, 0, 255, 255, 0, 255, 0, 255]);
        assert_eq!(&dst[12..20], &[255, 0, 0, 255, 255, 255, 255, 255]);
        assert_eq!(xrgb_to_rgb(&dst, 2, 2, 12), vec![255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);

        let src: [u32; 1] = [0x0012_3456];
        let mut dst = vec![0u8; 4];
        unsafe { convert(src.as_ptr().cast(), 1, 1, 4, PIXEL_FORMAT_XRGB8888, &mut dst, 4) };
        assert_eq!(dst, [0x56, 0x34, 0x12, 0xFF]);
    }

    #[test]
    fn copy_bgra_flips_and_forces_alpha() {
        // 1x2: linha 0 do FBO (embaixo) azul, linha 1 (em cima) vermelha, alfa 0.
        let src = [255u8, 0, 0, 0, 0, 0, 255, 0];
        let mut dst = vec![0u8; 2 * 8];
        copy_bgra(&src, 1, 2, true, &mut dst, 8);
        assert_eq!(&dst[0..4], &[0, 0, 255, 255], "em cima: vermelho");
        assert_eq!(&dst[8..12], &[255, 0, 0, 255], "embaixo: azul");
        copy_bgra(&src, 1, 2, false, &mut dst, 8);
        assert_eq!(&dst[0..4], &[255, 0, 0, 255]);
    }
}
