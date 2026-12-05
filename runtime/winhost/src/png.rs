// SPDX-License-Identifier: MIT
//! PNG mínimo, sem dependências.
//!
//! - [`encode_rgb`]: RGB de 8 bits, deflate com blocos "stored" (sem
//!   compressão; um frame de GBA dá ~115 KB, e o encoder fica trivial).
//! - [`decode`]: lê PNGs de 8 bits sem entrelaçamento (cinza, RGB, paleta,
//!   cinza+alfa, RGBA), com inflate completo (blocos stored, Huffman fixo e
//!   dinâmico), pra comparar com referências geradas por qualquer programa.

/// Imagem RGB de 8 bits, linhas sem sobra.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
};

pub fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for part in parts {
        for &b in *part {
            c = CRC_TABLE[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xFFFF_FFFF
}

pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
}

/// Codifica RGB de 8 bits (`rgb.len() == width * height * 3`).
pub fn encode_rgb(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    assert_eq!(rgb.len(), width as usize * height as usize * 3, "tamanho do RGB não bate");
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgb.chunks_exact(row.max(1)).take(height as usize) {
        raw.push(0); // filtro None
        raw.extend_from_slice(line);
    }

    // zlib: cabeçalho (deflate, janela 32K, sem dicionário), blocos stored, Adler-32.
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = if raw.is_empty() { vec![&[][..]] } else { raw.chunks(65535).collect() };
    for (i, block) in blocks.iter().enumerate() {
        z.push((i + 1 == blocks.len()) as u8); // BFINAL, BTYPE=00
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = SIGNATURE.to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bits, RGB, deflate, filtro 0, sem entrelaçar
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Decodifica um PNG pra RGB de 8 bits (alfa é descartado).
pub fn decode(png: &[u8]) -> Result<Image, String> {
    if png.len() < 8 || png[..8] != SIGNATURE {
        return Err("não é PNG".into());
    }
    let mut pos = 8;
    let (mut width, mut height, mut color) = (0u32, 0u32, 0u8);
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut idat = Vec::new();
    let mut seen_ihdr = false;
    loop {
        let header = png.get(pos..pos + 8).ok_or("PNG truncado")?;
        let len = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
        let kind: [u8; 4] = header[4..8].try_into().unwrap();
        let data = png.get(pos + 8..pos + 8 + len).ok_or("chunk truncado")?;
        let crc = png.get(pos + 8 + len..pos + 12 + len).ok_or("CRC truncado")?;
        if crc32(&[&kind, data]) != u32::from_be_bytes(crc.try_into().unwrap()) {
            return Err(format!("CRC errado no chunk {}", String::from_utf8_lossy(&kind)));
        }
        pos += 12 + len;
        match &kind {
            b"IHDR" => {
                if data.len() != 13 {
                    return Err("IHDR inválido".into());
                }
                width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                let depth = data[8];
                color = data[9];
                if depth != 8 || data[10] != 0 || data[11] != 0 {
                    return Err(format!("só PNG de 8 bits, sem entrelaçar (profundidade {depth})"));
                }
                if data[12] != 0 {
                    return Err("PNG entrelaçado não é suportado".into());
                }
                if width == 0 || height == 0 || width as u64 * height as u64 > 1 << 28 {
                    return Err("dimensões inválidas".into());
                }
                seen_ihdr = true;
            }
            b"PLTE" => palette = data.as_chunks::<3>().0.to_vec(),
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }
    if !seen_ihdr {
        return Err("sem IHDR".into());
    }
    let channels = match color {
        0 => 1,
        2 => 3,
        3 => 1,
        4 => 2,
        6 => 4,
        c => return Err(format!("tipo de cor {c} não suportado")),
    };
    if idat.len() < 6 || idat[0] & 0x0F != 8 || (u16::from_be_bytes([idat[0], idat[1]]) % 31) != 0 || idat[1] & 0x20 != 0 {
        return Err("stream zlib inválido".into());
    }
    let raw = inflate(&idat[2..])?;
    let stride = width as usize * channels;
    let rows = height as usize;
    if raw.len() < (stride + 1) * rows {
        return Err(format!("dados de imagem curtos: {} de {}", raw.len(), (stride + 1) * rows));
    }

    // Desfaz os filtros linha a linha.
    let mut pixels = vec![0u8; stride * rows];
    for y in 0..rows {
        let filter = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        let (before, cur) = pixels.split_at_mut(y * stride);
        let prev = if y > 0 { &before[(y - 1) * stride..] } else { &[][..] };
        let cur = &mut cur[..stride];
        for x in 0..stride {
            let a = if x >= channels { cur[x - channels] as i16 } else { 0 };
            let b = if y > 0 { prev[x] as i16 } else { 0 };
            let c = if y > 0 && x >= channels { prev[x - channels] as i16 } else { 0 };
            let predictor = match filter {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                f => return Err(format!("filtro {f} inválido")),
            };
            cur[x] = src[x].wrapping_add(predictor as u8);
        }
    }

    let mut rgb = Vec::with_capacity(width as usize * rows * 3);
    for px in pixels.chunks_exact(channels) {
        match color {
            0 | 4 => rgb.extend_from_slice(&[px[0]; 3]),
            2 | 6 => rgb.extend_from_slice(&px[..3]),
            3 => rgb.extend_from_slice(palette.get(px[0] as usize).ok_or("índice fora da paleta")?),
            _ => unreachable!(),
        }
    }
    Ok(Image { width, height, rgb })
}

// ---- inflate (RFC 1951), no estilo do puff.c do zlib ----

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    count: u32,
}

impl Bits<'_> {
    fn bits(&mut self, need: u32) -> Result<u32, String> {
        while self.count < need {
            let byte = *self.data.get(self.pos).ok_or("deflate truncado")?;
            self.pos += 1;
            self.buf |= (byte as u32) << self.count;
            self.count += 8;
        }
        let v = self.buf & ((1u64 << need) - 1) as u32;
        self.buf = if need >= 32 { 0 } else { self.buf >> need };
        self.count -= need;
        Ok(v)
    }

    fn align(&mut self) {
        self.buf = 0;
        self.count = 0;
    }
}

struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Huffman, String> {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[l as usize] += 1;
        }
        // Código com comprimentos demais pra árvore = inválido.
        let mut left = 1i32;
        for &c in &count[1..] {
            left = (left << 1) - c as i32;
            if left < 0 {
                return Err("tabela Huffman inválida".into());
            }
        }
        let mut offs = [0u16; 16];
        for len in 1..15 {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huffman { count, symbol })
    }

    fn decode(&self, bits: &mut Bits) -> Result<u16, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.bits(1)? as i32;
            let count = self.count[len] as i32;
            if code - count < first {
                return Ok(self.symbol[(index + code - first) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("código Huffman inválido".into())
    }
}

const LEN_BASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Descomprime um stream deflate cru (sem o cabeçalho zlib).
pub fn inflate(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut bits = Bits { data, pos: 0, buf: 0, count: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.bits(1)?;
        match bits.bits(2)? {
            0 => {
                bits.align();
                let p = bits.pos;
                let header = data.get(p..p + 4).ok_or("bloco stored truncado")?;
                let len = u16::from_le_bytes([header[0], header[1]]);
                if len != !u16::from_le_bytes([header[2], header[3]]) {
                    return Err("bloco stored com tamanho inválido".into());
                }
                out.extend_from_slice(data.get(p + 4..p + 4 + len as usize).ok_or("bloco stored truncado")?);
                bits.pos = p + 4 + len as usize;
            }
            1 => {
                let mut lengths = [0u8; 288];
                lengths[..144].fill(8);
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                lengths[280..].fill(8);
                let lit = Huffman::new(&lengths)?;
                let dist = Huffman::new(&[5u8; 30])?;
                codes(&mut bits, &mut out, &lit, &dist)?;
            }
            2 => {
                let nlen = bits.bits(5)? as usize + 257;
                let ndist = bits.bits(5)? as usize + 1;
                let ncode = bits.bits(4)? as usize + 4;
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for &i in &ORDER[..ncode] {
                    cl[i] = bits.bits(3)? as u8;
                }
                let clh = Huffman::new(&cl)?;
                let mut lengths = vec![0u8; nlen + ndist];
                let mut i = 0;
                while i < nlen + ndist {
                    let sym = clh.decode(&mut bits)?;
                    let (value, repeat) = match sym {
                        0..=15 => (sym as u8, 1),
                        16 => (*lengths.get(i.wrapping_sub(1)).ok_or("repetição sem comprimento anterior")?, 3 + bits.bits(2)?),
                        17 => (0, 3 + bits.bits(3)?),
                        18 => (0, 11 + bits.bits(7)?),
                        _ => return Err("símbolo de comprimento inválido".into()),
                    };
                    if i + repeat as usize > nlen + ndist {
                        return Err("comprimentos demais".into());
                    }
                    lengths[i..i + repeat as usize].fill(value);
                    i += repeat as usize;
                }
                if lengths[256] == 0 {
                    return Err("sem código de fim de bloco".into());
                }
                let lit = Huffman::new(&lengths[..nlen])?;
                let dist = Huffman::new(&lengths[nlen..])?;
                codes(&mut bits, &mut out, &lit, &dist)?;
            }
            _ => return Err("tipo de bloco inválido".into()),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

fn codes(bits: &mut Bits, out: &mut Vec<u8>, lit: &Huffman, dist: &Huffman) -> Result<(), String> {
    loop {
        let sym = lit.decode(bits)? as usize;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            257..=285 => {
                let i = sym - 257;
                let len = LEN_BASE[i] as usize + bits.bits(LEN_EXTRA[i] as u32)? as usize;
                let d = dist.decode(bits)? as usize;
                if d >= 30 {
                    return Err("distância inválida".into());
                }
                let back = DIST_BASE[d] as usize + bits.bits(DIST_EXTRA[d] as u32)? as usize;
                if back > out.len() {
                    return Err("distância antes do começo".into());
                }
                let start = out.len() - back;
                for k in 0..len {
                    out.push(out[start + k]);
                }
            }
            _ => return Err("símbolo literal inválido".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        assert_eq!(crc32(&[b"123456789"]), 0xCBF4_3926);
        assert_eq!(crc32(&[b"1234", b"56789"]), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn roundtrip() {
        let (w, h) = (300u32, 250u32); // > 65535 bytes: vários blocos stored
        let rgb: Vec<u8> = (0..w * h * 3).map(|i| (i * 7 % 251) as u8).collect();
        let png = encode_rgb(w, h, &rgb);
        assert_eq!(decode(&png).unwrap(), Image { width: w, height: h, rgb });
    }

    #[test]
    fn inflate_fixed_huffman() {
        // zlib.compress(b"hello") = 78 9c | cb 48 cd c9 c9 07 00 | 06 2c 02 15
        let z = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
        assert_eq!(inflate(&z).unwrap(), b"hello");
    }

    #[test]
    fn inflate_dynamic_huffman_with_back_references() {
        // Deflate cru (zlib do Python, nível 9, wbits -15) de
        // "".join(f"{i * i % 97}:abcabcxyz;" for i in range(17)): um bloco
        // dinâmico (BTYPE 2) com cópias.
        let z = [
            0x4d, 0x8d, 0xc9, 0x11, 0x00, 0x20, 0x08, 0x03, 0x5b, 0x52, 0x41, 0xf0, 0xa8, 0x46, 0x6d, 0x42, 0xad, 0x5e,
            0x9f, 0x3b, 0xc3, 0x23, 0x99, 0x24, 0x4b, 0x68, 0x63, 0xae, 0x7f, 0xfb, 0xdc, 0x1e, 0xa1, 0x15, 0xba, 0xb2,
            0x63, 0x30, 0x29, 0xc3, 0x08, 0x13, 0xe5, 0xc6, 0x08, 0x2b, 0xfc, 0x22, 0x84, 0xb1, 0xa5, 0x0e, 0xe3, 0x89,
            0x35, 0xce, 0xc9, 0x32, 0x26, 0x0f,
        ];
        assert_eq!((z[0] >> 1) & 3, 2, "o vetor precisa ser um bloco dinâmico");
        let expected: String = (0..17).map(|i| format!("{}:abcabcxyz;", i * i % 97)).collect();
        assert_eq!(inflate(&z).unwrap(), expected.as_bytes());
    }

    #[test]
    fn rejects_corruption() {
        let mut png = encode_rgb(2, 2, &[0; 12]);
        png[20] ^= 1; // dentro do IHDR: CRC não bate
        assert!(decode(&png).is_err());
        assert!(decode(b"nope").is_err());
    }
}
