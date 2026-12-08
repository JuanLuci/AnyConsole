// SPDX-License-Identifier: MIT
//! Transport of video frames from the core to the shell over shared memory.
//!
//! Platform independent: the functions here only see a pointer and a
//! size. On Windows the region comes from [`SharedFrames`] (anonymous mapping);
//! on Android ashmem could be used the same way.
//!
//! # Layout (stable ABI; if it changes, bump [`FRAME_VERSION`])
//!
//! ```text
//! 0     FrameHeader   64 bytes  magic "ACF1", version, sizes, triple buffer state
//! 64    FrameMeta[3]  64 bytes each: width, height, pitch, format, frame number...
//! 256   buffer 0      buffer_size bytes (max_width * max_height * 4, 64-aligned)
//!       buffer 1
//!       buffer 2
//! ```
//!
//! # Triple buffer
//!
//! Three buffers: the writer (core) owns `back`, the reader (shell) owns
//! `front`, and `middle` is the most recent ready frame. Publish = swap
//! `back` with `middle` in one atomic operation, setting [`FRESH`]. Read = if
//! `middle` is marked, swap `front` with it. Nobody waits for anybody,
//! the reader always gets the newest complete frame and never sees a
//! half-written frame. One writer and one reader per region.
//!
//! The three indices live in the header (not in per-process variables),
//! so whoever reopens the region picks up where the other one left off.
//!
//! # Pixel formats
//!
//! 4 bytes per pixel, always. [`FORMAT_XRGB8888`] is what the Windows
//! corehost writes: little-endian `u32` `0xXXRRGGBB`, i.e. bytes B, G, R,
//! X in memory, Direct3D's `DXGI_FORMAT_B8G8R8X8_UNORM` / `B8G8R8A8` and
//! GDI's 32-bit DIB (uploads to the GPU without conversion). The X byte is
//! written as 0xFF, so it also works as opaque BGRA. [`FORMAT_RGBX8888`] (bytes
//! R, G, B, X) is reserved for Android (`AHardwareBuffer` / `WINDOW_FORMAT_RGBX_8888`).

use core::marker::PhantomData;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::*, fence};

/// "ACF1" in little-endian.
pub const FRAME_MAGIC: u32 = u32::from_le_bytes(*b"ACF1");
pub const FRAME_VERSION: u32 = 1;
pub const FRAME_BUFFERS: usize = 3;
/// Where buffer 0 starts.
pub const FRAME_DATA_OFFSET: usize = 256;

/// Bytes B, G, R, X (u32 LE 0xXXRRGGBB).
pub const FORMAT_XRGB8888: u32 = 1;
/// Bytes R, G, B, X.
pub const FORMAT_RGBX8888: u32 = 2;
pub const BYTES_PER_PIXEL: usize = 4;

/// Bit of `middle`: the middle buffer holds a frame the reader hasn't taken yet.
pub const FRESH: u32 = 1 << 31;
const INDEX_MASK: u32 = 0x3;

#[repr(C, align(64))]
#[derive(Default)]
pub struct FrameHeader {
    pub magic: AtomicU32,
    pub version: AtomicU32,
    /// Offset of buffer 0 ([`FRAME_DATA_OFFSET`]).
    pub data_offset: AtomicU32,
    pub buffer_count: AtomicU32,
    pub max_width: AtomicU32,
    pub max_height: AtomicU32,
    /// Bytes per buffer.
    pub buffer_size: AtomicU32,
    _reserved: AtomicU32,
    /// Index of the middle buffer, plus [`FRESH`].
    middle: AtomicU32,
    /// Only the writer changes it.
    back: AtomicU32,
    /// Only the reader changes it.
    front: AtomicU32,
    _reserved2: AtomicU32,
    /// How many frames the writer has published so far.
    published: AtomicU64,
}

/// Metadata of a buffer, written by the buffer's owner before publishing.
#[repr(C, align(64))]
#[derive(Default)]
pub struct FrameMeta {
    pub width: AtomicU32,
    pub height: AtomicU32,
    /// Bytes per row.
    pub pitch: AtomicU32,
    pub format: AtomicU32,
    /// Emulation frame number (how many `retro_run` calls have run).
    pub frame: AtomicU64,
    /// Publication number (1, 2, 3...); 0 = buffer never used.
    pub sequence: AtomicU64,
    /// [`crate::now_ns`] at the moment of publication.
    pub time_ns: AtomicU64,
}

const _: () = assert!(size_of::<FrameHeader>() == 64);
const _: () = assert!(size_of::<FrameMeta>() == 64);
const _: () = assert!(64 + FRAME_BUFFERS * size_of::<FrameMeta>() <= FRAME_DATA_OFFSET);

/// Bytes per buffer for frames up to `max_width` x `max_height`.
pub fn buffer_size(max_width: u32, max_height: u32) -> usize {
    (max_width as usize * max_height as usize * BYTES_PER_PIXEL).next_multiple_of(64)
}

/// Total size of the region.
pub fn region_size(max_width: u32, max_height: u32) -> usize {
    FRAME_DATA_OFFSET + FRAME_BUFFERS * buffer_size(max_width, max_height)
}

/// A published frame, as seen by the reader.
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

/// View of a frame region (pointer + size), non-owning.
#[derive(Clone, Copy)]
struct Region {
    base: *mut u8,
    len: usize,
}

impl Region {
    fn header(&self) -> &FrameHeader {
        // SAFETY: base points to at least FRAME_DATA_OFFSET bytes, 64-aligned
        // (checked in `check`), and all fields are atomic.
        unsafe { &*(self.base as *const FrameHeader) }
    }

    fn meta(&self, index: usize) -> &FrameMeta {
        // SAFETY: same as above; index < FRAME_BUFFERS.
        unsafe { &*(self.base.add(64 + index * size_of::<FrameMeta>()) as *const FrameMeta) }
    }

    /// Pointer and size of buffer `index`, if the header is consistent with
    /// the region's real size (the other process may have written garbage).
    fn buffer(&self, index: usize) -> Option<(*mut u8, usize)> {
        let h = self.header();
        let offset = h.data_offset.load(Relaxed) as usize;
        let size = h.buffer_size.load(Relaxed) as usize;
        if index >= FRAME_BUFFERS || offset < FRAME_DATA_OFFSET {
            return None;
        }
        let start = offset.checked_add(index.checked_mul(size)?)?;
        let end = start.checked_add(size)?;
        // SAFETY: start + size <= len, inside the region.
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

/// Fills in the header of a new region (the creator's side, the shell).
/// Returns false if the region is too small for the requested maximum size.
///
/// # Safety
/// `base` points to `len` writable bytes, 64-aligned, that nobody else
/// is using during the call.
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

/// Core side: writes and publishes frames.
pub struct FrameWriter<'a> {
    region: Region,
    _life: PhantomData<&'a mut [u8]>,
}

// SAFETY: only pointers to shared memory, accessed with atomics and
// through the triple buffer protocol.
unsafe impl Send for FrameWriter<'_> {}

impl<'a> FrameWriter<'a> {
    /// # Safety
    /// `base` points to `len` writable bytes, 64-aligned, alive for
    /// `'a`, and there is no other `FrameWriter` on the same region.
    pub unsafe fn new(base: *mut u8, len: usize) -> Option<FrameWriter<'a>> {
        let region = Region::check(base, len)?;
        region.is_valid().then_some(FrameWriter { region, _life: PhantomData })
    }

    pub fn max_size(&self) -> (u32, u32) {
        let h = self.region.header();
        (h.max_width.load(Relaxed), h.max_height.load(Relaxed))
    }

    /// Writes a frame into the back buffer and publishes it. `fill` gets the buffer
    /// (`pitch * height` bytes) and the pitch (`width * 4`). Returns false if the
    /// frame doesn't fit in the region.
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
        // SAFETY: the back buffer belongs to the writer alone until the swap below.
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

        // AcqRel: publishes the buffer's contents and takes the old `middle`,
        // which the reader may have just handed back.
        let old = h.middle.swap(back as u32 | FRESH, AcqRel);
        let mut next = old & INDEX_MASK;
        if next as usize >= FRAME_BUFFERS || next as usize == back {
            // Header corrupted by the other side: pick an index that is neither
            // the back nor the front one, to keep working.
            let front = h.front.load(Relaxed) & INDEX_MASK;
            next = (0..FRAME_BUFFERS as u32).find(|&i| i != back as u32 && i != front).unwrap_or(0);
        }
        h.back.store(next, Relaxed);
        h.published.store(sequence, Release);
        true
    }
}

/// Shell side: takes the most recent frame.
pub struct FrameReader<'a> {
    region: Region,
    _life: PhantomData<&'a mut [u8]>,
}

// SAFETY: same as FrameWriter.
unsafe impl Send for FrameReader<'_> {}

impl<'a> FrameReader<'a> {
    /// # Safety
    /// `base` points to `len` writable bytes, 64-aligned, alive for
    /// `'a`, and there is no other `FrameReader` on the same region.
    pub unsafe fn new(base: *mut u8, len: usize) -> Option<FrameReader<'a>> {
        let region = Region::check(base, len)?;
        region.is_valid().then_some(FrameReader { region, _life: PhantomData })
    }

    pub fn max_size(&self) -> (u32, u32) {
        let h = self.region.header();
        (h.max_width.load(Relaxed), h.max_height.load(Relaxed))
    }

    /// How many frames the writer has published (to know whether calling `latest` is worth it).
    pub fn published(&self) -> u64 {
        self.region.header().published.load(Acquire)
    }

    /// Is there a new frame since the last `latest`?
    pub fn has_new(&self) -> bool {
        self.region.header().middle.load(Acquire) & FRESH != 0
    }

    /// The most recent published frame, or `None` if there hasn't been one yet
    /// (or if the metadata is inconsistent). With no new frame, returns the
    /// last one taken again.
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
            // SAFETY: the front buffer belongs to the reader alone until the next
            // swap, which requires &mut self (and therefore the end of this borrow).
            data: unsafe { core::slice::from_raw_parts(ptr, len) },
        })
    }
}

/// Frame region in a Windows file mapping. The shell creates it with
/// [`SharedFrames::create`] and hands [`SharedFrames::share`] to the core, which
/// opens it with [`SharedFrames::open`]. Both sides map it writable (the
/// reader also touches the triple buffer indices).
#[cfg(windows)]
pub struct SharedFrames {
    shm: crate::shm::SharedMemory,
}

#[cfg(windows)]
impl SharedFrames {
    pub fn create(max_width: u32, max_height: u32) -> Option<SharedFrames> {
        let shm = crate::shm::SharedMemory::create(region_size(max_width, max_height))?;
        // SAFETY: new region, ours alone, of the requested size; views start on
        // a page boundary (64-aligned).
        unsafe { init_region(shm.as_ptr(), shm.len(), max_width, max_height) }.then_some(SharedFrames { shm })
    }

    pub fn open(handle: crate::shm::HANDLE) -> Option<SharedFrames> {
        let shm = crate::shm::SharedMemory::open(handle, FRAME_DATA_OFFSET, true)?;
        let region = Region::check(shm.as_ptr(), shm.len())?;
        region.is_valid().then_some(SharedFrames { shm })
    }

    /// Read-write handle to hand to the core. Close it with
    /// [`crate::shm::close_handle`] after `CreateProcess`.
    pub fn share(&self, inheritable: bool) -> Option<crate::shm::HANDLE> {
        use crate::shm::{FILE_MAP_READ, FILE_MAP_WRITE};
        self.shm.share(FILE_MAP_READ | FILE_MAP_WRITE, inheritable)
    }

    pub fn writer(&mut self) -> Option<FrameWriter<'_>> {
        // SAFETY: the view lives as long as self; &mut ensures one writer at a time in this process.
        unsafe { FrameWriter::new(self.shm.as_ptr(), self.shm.len()) }
    }

    pub fn reader(&mut self) -> Option<FrameReader<'_>> {
        // SAFETY: same as above.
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

    /// 64-aligned memory on the heap, standing in for the shared memory.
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

    // SAFETY: the tests access the memory only through the region protocol.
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
        // Without init, nobody opens it.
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
        // With no new frame, the same one repeats.
        assert_eq!(r.latest().unwrap().sequence, 3);

        // Frame smaller than the maximum; larger than the maximum is refused.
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

    /// The writer fills each frame with a byte derived from the frame number
    /// and stores the same number in the metadata. If the reader saw a half-written
    /// frame, or one from a buffer being written, the bytes would disagree.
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
        // Another process wrote garbage into the published buffer's meta.
        let h = Region { base: mem.ptr(), len: mem.len() };
        let middle = (h.header().middle.load(Relaxed) & INDEX_MASK) as usize;
        h.meta(middle).height.store(1 << 30, Relaxed);
        let mut r = unsafe { FrameReader::new(mem.ptr(), mem.len()) }.unwrap();
        assert!(r.latest().is_none());
    }
}
