// SPDX-License-Identifier: MIT
//! Transporte de frames de vídeo do core pro shell por shared memory.
//!
//! Independente de plataforma: as funções daqui só enxergam um ponteiro e um
//! tamanho. No Windows a região vem de [`SharedFrames`] (mapeamento anônimo);
//! no Android daria pra usar ashmem do mesmo jeito.
//!
//! # Layout (ABI estável; mudou, sobe [`FRAME_VERSION`])
//!
//! ```text
//! 0     FrameHeader   64 bytes  magic "ACF1", versão, tamanhos, estado do triple buffer
//! 64    FrameMeta[3]  64 bytes cada: largura, altura, pitch, formato, nº do frame...
//! 256   buffer 0      buffer_size bytes (max_width * max_height * 4, alinhado em 64)
//!       buffer 1
//!       buffer 2
//! ```
//!
//! # Triple buffer
//!
//! Três buffers: o escritor (core) é dono de `back`, o leitor (shell) é dono
//! de `front`, e `middle` é o frame pronto mais recente. Publicar = trocar
//! `back` com `middle` numa operação atômica, marcando [`FRESH`]. Ler = se
//! `middle` estiver marcado, trocar `front` com ele. Ninguém espera ninguém,
//! o leitor sempre pega o frame completo mais novo e nunca vê um frame pela
//! metade. Um escritor e um leitor por região.
//!
//! Os três índices ficam no cabeçalho (e não em variáveis de cada processo),
//! então quem reabrir a região continua de onde o outro parou.
//!
//! # Formatos de pixel
//!
//! 4 bytes por pixel, sempre. [`FORMAT_XRGB8888`] é o que o corehost do
//! Windows escreve: `u32` little-endian `0xXXRRGGBB`, ou seja, bytes B, G, R,
//! X na memória, o `DXGI_FORMAT_B8G8R8X8_UNORM` / `B8G8R8A8` do Direct3D e o
//! DIB de 32 bits do GDI (sobe pra GPU sem conversão). O byte X é gravado como
//! 0xFF, então serve também como BGRA opaco. [`FORMAT_RGBX8888`] (bytes R, G,
//! B, X) fica reservado pro Android (`AHardwareBuffer` / `WINDOW_FORMAT_RGBX_8888`).

use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::*, fence};

/// "ACF1" em little-endian.
pub const FRAME_MAGIC: u32 = u32::from_le_bytes(*b"ACF1");
pub const FRAME_VERSION: u32 = 1;
pub const FRAME_BUFFERS: usize = 3;
/// Onde começa o buffer 0.
pub const FRAME_DATA_OFFSET: usize = 256;

/// Bytes B, G, R, X (u32 LE 0xXXRRGGBB).
pub const FORMAT_XRGB8888: u32 = 1;
/// Bytes R, G, B, X.
pub const FORMAT_RGBX8888: u32 = 2;
pub const BYTES_PER_PIXEL: usize = 4;

/// Bit de `middle`: o buffer do meio tem um frame que o leitor ainda não pegou.
pub const FRESH: u32 = 1 << 31;
const INDEX_MASK: u32 = 0x3;

#[repr(C, align(64))]
#[derive(Default)]
pub struct FrameHeader {
    pub magic: AtomicU32,
    pub version: AtomicU32,
    /// Offset do buffer 0 ([`FRAME_DATA_OFFSET`]).
    pub data_offset: AtomicU32,
    pub buffer_count: AtomicU32,
    pub max_width: AtomicU32,
    pub max_height: AtomicU32,
    /// Bytes de cada buffer.
    pub buffer_size: AtomicU32,
    _reserved: AtomicU32,
    /// Índice do buffer do meio, mais [`FRESH`].
    middle: AtomicU32,
    /// Só o escritor altera.
    back: AtomicU32,
    /// Só o leitor altera.
    front: AtomicU32,
    _reserved2: AtomicU32,
    /// Quantos frames o escritor já publicou.
    published: AtomicU64,
}

/// Metadados de um buffer, escritos pelo dono do buffer antes de publicar.
#[repr(C, align(64))]
#[derive(Default)]
pub struct FrameMeta {
    pub width: AtomicU32,
    pub height: AtomicU32,
    /// Bytes por linha.
    pub pitch: AtomicU32,
    pub format: AtomicU32,
    /// Número do frame da emulação (quantos `retro_run` já rodaram).
    pub frame: AtomicU64,
    /// Número de publicação (1, 2, 3...); 0 = buffer nunca usado.
    pub sequence: AtomicU64,
    /// [`crate::now_ns`] do momento da publicação.
    pub time_ns: AtomicU64,
}

const _: () = assert!(size_of::<FrameHeader>() == 64);
const _: () = assert!(size_of::<FrameMeta>() == 64);
const _: () = assert!(64 + FRAME_BUFFERS * size_of::<FrameMeta>() <= FRAME_DATA_OFFSET);

/// Bytes por buffer pra frames de até `max_width` x `max_height`.
pub fn buffer_size(max_width: u32, max_height: u32) -> usize {
    (max_width as usize * max_height as usize * BYTES_PER_PIXEL).next_multiple_of(64)
}

/// Tamanho total da região.
pub fn region_size(max_width: u32, max_height: u32) -> usize {
    FRAME_DATA_OFFSET + FRAME_BUFFERS * buffer_size(max_width, max_height)
}

/// Um frame publicado, visto pelo leitor.
#[derive(Debug)]
pub struct Frame<'a> {
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub format: u32,
    pub frame: u64,
    pub sequence: u64,
    pub time_ns: u64,
    /// `pitch * height` bytes.
    pub data: &'a [u8],
}

/// Visão de uma região de frames (ponteiro + tamanho), sem posse.
#[derive(Clone, Copy)]
struct Region {
    base: *mut u8,
    len: usize,
}

impl Region {
    fn header(&self) -> &FrameHeader {
        // SAFETY: base aponta pra pelo menos FRAME_DATA_OFFSET bytes alinhados
        // em 64 (checado em `check`), e todos os campos são atômicos.
        unsafe { &*(self.base as *const FrameHeader) }
    }

    fn meta(&self, index: usize) -> &FrameMeta {
        // SAFETY: idem; index < FRAME_BUFFERS.
        unsafe { &*(self.base.add(64 + index * size_of::<FrameMeta>()) as *const FrameMeta) }
    }

    /// Ponteiro e tamanho do buffer `index`, se o cabeçalho for coerente com
    /// o tamanho real da região (o outro processo pode ter escrito lixo).
    fn buffer(&self, index: usize) -> Option<(*mut u8, usize)> {
        let h = self.header();
        let offset = h.data_offset.load(Relaxed) as usize;
        let size = h.buffer_size.load(Relaxed) as usize;
        if index >= FRAME_BUFFERS || offset < FRAME_DATA_OFFSET {
            return None;
        }
        let start = offset.checked_add(index.checked_mul(size)?)?;
        let end = start.checked_add(size)?;
        // SAFETY: start + size <= len, dentro da região.
        (end <= self.len).then(|| (unsafe { self.base.add(start) }, size))
    }

    fn check(base: *mut u8, len: usize) -> Option<Region> {
        (!base.is_null() && (base as usize).is_multiple_of(64) && len >= FRAME_DATA_OFFSET).then_some(Region { base, len })
    }

    fn is_valid(&self) -> bool {
        fence(Acquire);
        let h = self.header();
        h.magic.load(Relaxed) == FRAME_MAGIC
            && h.version.load(Relaxed) == FRAME_VERSION
            && h.buffer_count.load(Relaxed) as usize == FRAME_BUFFERS
            && self.buffer(FRAME_BUFFERS - 1).is_some()
    }
}

/// Preenche o cabeçalho de uma região nova (lado de quem cria, o shell).
/// Devolve false se a região for pequena demais pro tamanho máximo pedido.
///
/// # Safety
/// `base` aponta pra `len` bytes graváveis, alinhados em 64, que ninguém
/// mais está usando durante a chamada.
pub unsafe fn init_region(base: *mut u8, len: usize, max_width: u32, max_height: u32) -> bool {
    let Some(region) = Region::check(base, len) else { return false };
    if max_width == 0 || max_height == 0 || region_size(max_width, max_height) > len {
        return false;
    }
    let size = buffer_size(max_width, max_height);
    if size > u32::MAX as usize {
        return false;
    }
    let h = region.header();
    h.data_offset.store(FRAME_DATA_OFFSET as u32, Relaxed);
    h.buffer_count.store(FRAME_BUFFERS as u32, Relaxed);
    h.max_width.store(max_width, Relaxed);
    h.max_height.store(max_height, Relaxed);
    h.buffer_size.store(size as u32, Relaxed);
    h.back.store(0, Relaxed);
    h.middle.store(1, Relaxed);
    h.front.store(2, Relaxed);
    h.published.store(0, Relaxed);
    for i in 0..FRAME_BUFFERS {
        region.meta(i).sequence.store(0, Relaxed);
    }
    h.version.store(FRAME_VERSION, Relaxed);
    h.magic.store(FRAME_MAGIC, Relaxed);
    fence(Release);
    true
}

/// Lado do core: escreve e publica frames.
pub struct FrameWriter<'a> {
    region: Region,
    _life: PhantomData<&'a mut [u8]>,
}

// SAFETY: só ponteiros pra memória compartilhada, acessada com atômicos e
// pelo protocolo do triple buffer.
unsafe impl Send for FrameWriter<'_> {}

impl<'a> FrameWriter<'a> {
    /// # Safety
    /// `base` aponta pra `len` bytes graváveis, alinhados em 64, vivos por
    /// `'a`, e não existe outro `FrameWriter` na mesma região.
    pub unsafe fn new(base: *mut u8, len: usize) -> Option<FrameWriter<'a>> {
        let region = Region::check(base, len)?;
        region.is_valid().then_some(FrameWriter { region, _life: PhantomData })
    }

    pub fn max_size(&self) -> (u32, u32) {
        let h = self.region.header();
        (h.max_width.load(Relaxed), h.max_height.load(Relaxed))
    }

    /// Escreve um frame no buffer de trás e publica. `fill` recebe o buffer
    /// (`pitch * height` bytes) e o pitch (`width * 4`). Devolve false se o
    /// frame não couber na região.
    pub fn write(&mut self, width: u32, height: u32, format: u32, frame: u64, fill: impl FnOnce(&mut [u8], usize)) -> bool {
        let (max_w, max_h) = self.max_size();
        if width == 0 || height == 0 || width > max_w || height > max_h {
            return false;
        }
        let h = self.region.header();
        let back = (h.back.load(Relaxed) & INDEX_MASK) as usize;
        let Some((ptr, size)) = self.region.buffer(back) else { return false };
        let pitch = width as usize * BYTES_PER_PIXEL;
        let len = pitch * height as usize;
        if len > size {
            return false;
        }
        // SAFETY: o buffer de trás é só do escritor até a troca abaixo.
        fill(unsafe { core::slice::from_raw_parts_mut(ptr, len) }, pitch);

        let sequence = h.published.load(Relaxed) + 1;
        let meta = self.region.meta(back);
        meta.width.store(width, Relaxed);
        meta.height.store(height, Relaxed);
        meta.pitch.store(pitch as u32, Relaxed);
        meta.format.store(format, Relaxed);
        meta.frame.store(frame, Relaxed);
        meta.time_ns.store(crate::now_ns(), Relaxed);
        meta.sequence.store(sequence, Relaxed);

        // AcqRel: publica o conteúdo do buffer e pega o antigo `middle`, que
        // o leitor pode ter acabado de devolver.
        let old = h.middle.swap(back as u32 | FRESH, AcqRel);
        let mut next = old & INDEX_MASK;
        if next as usize >= FRAME_BUFFERS || next as usize == back {
            // Cabeçalho corrompido pelo outro lado: escolhe um índice que não
            // seja o de trás nem o da frente, pra continuar funcionando.
            let front = h.front.load(Relaxed) & INDEX_MASK;
            next = (0..FRAME_BUFFERS as u32).find(|&i| i != back as u32 && i != front).unwrap_or(0);
        }
        h.back.store(next, Relaxed);
        h.published.store(sequence, Release);
        true
    }
}

/// Lado do shell: pega o frame mais recente.
pub struct FrameReader<'a> {
    region: Region,
    _life: PhantomData<&'a mut [u8]>,
}

// SAFETY: idem FrameWriter.
unsafe impl Send for FrameReader<'_> {}

impl<'a> FrameReader<'a> {
    /// # Safety
    /// `base` aponta pra `len` bytes graváveis, alinhados em 64, vivos por
    /// `'a`, e não existe outro `FrameReader` na mesma região.
    pub unsafe fn new(base: *mut u8, len: usize) -> Option<FrameReader<'a>> {
        let region = Region::check(base, len)?;
        region.is_valid().then_some(FrameReader { region, _life: PhantomData })
    }

    pub fn max_size(&self) -> (u32, u32) {
        let h = self.region.header();
        (h.max_width.load(Relaxed), h.max_height.load(Relaxed))
    }

    /// Quantos frames o escritor já publicou (pra saber se vale chamar `latest`).
    pub fn published(&self) -> u64 {
        self.region.header().published.load(Acquire)
    }

    /// Tem frame novo desde o último `latest`?
    pub fn has_new(&self) -> bool {
        self.region.header().middle.load(Acquire) & FRESH != 0
    }

    /// O frame publicado mais recente, ou `None` se ainda não houve nenhum
    /// (ou se os metadados vierem incoerentes). Sem frame novo, devolve de
    /// novo o último pego.
    pub fn latest(&mut self) -> Option<Frame<'_>> {
        let h = self.region.header();
        if h.middle.load(Relaxed) & FRESH != 0 {
            let front = h.front.load(Relaxed) & INDEX_MASK;
            let old = h.middle.swap(front, AcqRel);
            h.front.store(old & INDEX_MASK, Relaxed);
        }
        let front = (h.front.load(Relaxed) & INDEX_MASK) as usize;
        let (ptr, size) = self.region.buffer(front)?;
        let meta = self.region.meta(front);
        let sequence = meta.sequence.load(Relaxed);
        if sequence == 0 {
            return None;
        }
        let (width, height) = (meta.width.load(Relaxed), meta.height.load(Relaxed));
        let pitch = meta.pitch.load(Relaxed) as usize;
        let len = pitch.checked_mul(height as usize)?;
        if width == 0 || pitch < width as usize * BYTES_PER_PIXEL || len > size {
            return None;
        }
        Some(Frame {
            width,
            height,
            pitch,
            format: meta.format.load(Relaxed),
            frame: meta.frame.load(Relaxed),
            sequence,
            time_ns: meta.time_ns.load(Relaxed),
            // SAFETY: o buffer da frente é só do leitor até a próxima troca,
            // que exige &mut self (e portanto o fim deste empréstimo).
            data: unsafe { core::slice::from_raw_parts(ptr, len) },
        })
    }
}

/// Região de frames num mapeamento de arquivo do Windows. O shell cria com
/// [`SharedFrames::create`] e entrega [`SharedFrames::share`] ao core, que
/// abre com [`SharedFrames::open`]. Os dois lados mapeiam pra escrita (o
/// leitor também mexe nos índices do triple buffer).
#[cfg(windows)]
pub struct SharedFrames {
    shm: crate::shm::SharedMemory,
}

#[cfg(windows)]
impl SharedFrames {
    pub fn create(max_width: u32, max_height: u32) -> Option<SharedFrames> {
        let shm = crate::shm::SharedMemory::create(region_size(max_width, max_height))?;
        // SAFETY: região nova, só nossa, do tamanho pedido; views começam em
        // fronteira de página (alinhadas em 64).
        unsafe { init_region(shm.as_ptr(), shm.len(), max_width, max_height) }.then_some(SharedFrames { shm })
    }

    pub fn open(handle: crate::shm::HANDLE) -> Option<SharedFrames> {
        let shm = crate::shm::SharedMemory::open(handle, FRAME_DATA_OFFSET, true)?;
        let region = Region::check(shm.as_ptr(), shm.len())?;
        region.is_valid().then_some(SharedFrames { shm })
    }

    /// Handle de leitura e escrita pra entregar ao core. Fechar com
    /// [`crate::shm::close_handle`] depois do `CreateProcess`.
    pub fn share(&self, inheritable: bool) -> Option<crate::shm::HANDLE> {
        use crate::shm::{FILE_MAP_READ, FILE_MAP_WRITE};
        self.shm.share(FILE_MAP_READ | FILE_MAP_WRITE, inheritable)
    }

    pub fn writer(&mut self) -> Option<FrameWriter<'_>> {
        // SAFETY: a view vive enquanto self; &mut garante um escritor por vez neste processo.
        unsafe { FrameWriter::new(self.shm.as_ptr(), self.shm.len()) }
    }

    pub fn reader(&mut self) -> Option<FrameReader<'_>> {
        // SAFETY: idem.
        unsafe { FrameReader::new(self.shm.as_ptr(), self.shm.len()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[repr(C, align(64))]
    #[derive(Clone, Copy)]
    struct Line([u8; 64]);

    /// Memória alinhada em 64 no heap, fazendo o papel da shared memory.
    struct Mem(Vec<Line>);

    impl Mem {
        fn new(len: usize) -> Mem {
            Mem(vec![Line([0; 64]); len.div_ceil(64)])
        }
        fn ptr(&self) -> *mut u8 {
            self.0.as_ptr() as *mut u8
        }
        fn len(&self) -> usize {
            self.0.len() * 64
        }
    }

    // SAFETY: os testes acessam a memória só pelo protocolo da região.
    unsafe impl Send for Mem {}
    unsafe impl Sync for Mem {}

    fn region(w: u32, h: u32) -> Mem {
        let mem = Mem::new(region_size(w, h));
        assert!(unsafe { init_region(mem.ptr(), mem.len(), w, h) });
        mem
    }

    #[test]
    fn layout_sizes() {
        assert_eq!(buffer_size(240, 160), 240 * 160 * 4);
        assert_eq!(buffer_size(3, 3), 64);
        assert_eq!(region_size(240, 160), 256 + 3 * 240 * 160 * 4);
    }

    #[test]
    fn init_rejects_bad_regions() {
        let mem = Mem::new(region_size(16, 16));
        assert!(!unsafe { init_region(mem.ptr(), mem.len(), 32, 32) });
        assert!(!unsafe { init_region(mem.ptr(), mem.len(), 0, 16) });
        assert!(!unsafe { init_region(mem.ptr().wrapping_add(4), mem.len() - 64, 4, 4) });
        // Sem init, ninguém abre.
        assert!(unsafe { FrameReader::new(mem.ptr(), mem.len()) }.is_none());
        assert!(unsafe { FrameWriter::new(mem.ptr(), mem.len()) }.is_none());
    }

    #[test]
    fn reader_gets_latest_frame() {
        let mem = region(8, 4);
        let mut w = unsafe { FrameWriter::new(mem.ptr(), mem.len()) }.unwrap();
        let mut r = unsafe { FrameReader::new(mem.ptr(), mem.len()) }.unwrap();
        assert!(r.latest().is_none());
        assert!(!r.has_new());

        for n in 1..=3u8 {
            assert!(w.write(8, 4, FORMAT_XRGB8888, n as u64 * 10, |buf, pitch| {
                assert_eq!(pitch, 32);
                buf.fill(n);
            }));
        }
        assert_eq!(r.published(), 3);
        assert!(r.has_new());
        let f = r.latest().unwrap();
        assert_eq!((f.width, f.height, f.pitch, f.format, f.frame, f.sequence), (8, 4, 32, FORMAT_XRGB8888, 30, 3));
        assert!(f.data.iter().all(|&b| b == 3));
        assert!(!r.has_new());
        // Sem frame novo, repete o mesmo.
        assert_eq!(r.latest().unwrap().sequence, 3);

        // Frame menor que o máximo; maior que o máximo é recusado.
        assert!(w.write(2, 2, FORMAT_XRGB8888, 40, |buf, _| buf.fill(9)));
        assert!(!w.write(9, 4, FORMAT_XRGB8888, 50, |_, _| unreachable!()));
        let f = r.latest().unwrap();
        assert_eq!((f.width, f.height, f.data.len(), f.frame), (2, 2, 16, 40));
        assert!(f.data.iter().all(|&b| b == 9));
    }

    #[test]
    fn writer_and_reader_never_share_a_buffer() {
        let mem = region(4, 4);
        let mut w = unsafe { FrameWriter::new(mem.ptr(), mem.len()) }.unwrap();
        let mut r = unsafe { FrameReader::new(mem.ptr(), mem.len()) }.unwrap();
        for n in 0..50u64 {
            w.write(4, 4, FORMAT_XRGB8888, n, |buf, _| buf.fill(n as u8));
            if n % 3 == 0 {
                r.latest();
            }
            let h = Region { base: mem.ptr(), len: mem.len() };
            let (back, front) = (h.header().back.load(Relaxed), h.header().front.load(Relaxed));
            let middle = h.header().middle.load(Relaxed) & INDEX_MASK;
            let mut idx = [back, front, middle];
            idx.sort();
            assert_eq!(idx, [0, 1, 2], "índices repetidos: back {back} front {front} middle {middle}");
        }
    }

    /// O escritor preenche cada frame com um byte derivado do número do frame
    /// e grava o mesmo número nos metadados. Se o leitor visse um frame pela
    /// metade, ou de um buffer que está sendo escrito, os bytes discordariam.
    #[test]
    fn no_torn_frames_under_contention() {
        let mem = Arc::new(region(64, 64));
        let done = Arc::new(AtomicBool::new(false));
        let writer = {
            let (mem, done) = (Arc::clone(&mem), Arc::clone(&done));
            std::thread::spawn(move || {
                let mut w = unsafe { FrameWriter::new(mem.ptr(), mem.len()) }.unwrap();
                let mut n = 0u64;
                while !done.load(Relaxed) {
                    n += 1;
                    let size = 1 + (n % 64) as u32;
                    w.write(size, size, FORMAT_XRGB8888, n, |buf, _| buf.fill(n as u8));
                }
            })
        };
        let mut r = unsafe { FrameReader::new(mem.ptr(), mem.len()) }.unwrap();
        let mut last = 0;
        let mut seen = 0;
        for _ in 0..20_000 {
            if let Some(f) = r.latest() {
                assert_eq!(f.width, 1 + (f.frame % 64) as u32);
                assert!(f.data.iter().all(|&b| b == f.frame as u8), "frame rasgado: {}", f.frame);
                assert!(f.sequence >= last, "voltou no tempo");
                last = f.sequence;
                seen += 1;
            }
        }
        done.store(true, Relaxed);
        writer.join().unwrap();
        assert!(seen > 0);
    }

    #[test]
    fn reader_survives_garbage_indices() {
        let mem = region(4, 4);
        let mut w = unsafe { FrameWriter::new(mem.ptr(), mem.len()) }.unwrap();
        w.write(4, 4, FORMAT_XRGB8888, 1, |buf, _| buf.fill(1));
        // Outro processo escreveu lixo no meta do buffer publicado.
        let h = Region { base: mem.ptr(), len: mem.len() };
        let middle = (h.header().middle.load(Relaxed) & INDEX_MASK) as usize;
        h.meta(middle).height.store(1 << 30, Relaxed);
        let mut r = unsafe { FrameReader::new(mem.ptr(), mem.len()) }.unwrap();
        assert!(r.latest().is_none());
    }
}
