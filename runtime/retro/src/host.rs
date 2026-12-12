// SPDX-License-Identifier: MPL-2.0
//! libretro session: loads the core, runs the emulation on its own thread and
//! handles the callbacks (video, audio, input, environment).
//!
//! libretro callbacks get no context pointer, so the state lives in statics.
//! A core process runs one game at a time (the shell starts one process per
//! core), so this doesn't limit anything.
//!
//! Locks: the emulation thread holds SESSION during retro_run(); the
//! callbacks, called from inside retro_run(), only touch IO. Callers from
//! outside (binder) take SESSION for save states, which waits one frame at most.
//!
//! Cores with hardware rendering (GLES or Vulkan): see `hw.rs`. The context
//! belongs to the emulation thread, which in that case also unloads the game
//! at the end.

use core::ffi::{CStr, c_int, c_uint, c_void};
use std::ffi::CString;
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyconsole_ipc::{Channel, PORTS, PadState};

use crate::android::*;
use crate::audio::Audio;
use crate::env::{self, Level, cstr_or, rom_id, sram_name, with_options};
use crate::hw::{self, Hw};
use crate::netplay::{AdvanceResult, Emulator, PadInput};
use crate::netsession::{Mailbox, NetSession};
use crate::options::*;
use crate::rewind::Rewind;
use crate::retro::*;
use crate::vfs;
use crate::video::Window;

struct Rom {
    fd: c_int,
    path: CString,
    data: Vec<u8>,
    size: usize,
    id: u64,
    /// Copies in real files (the ROM and the extras), for cores with
    /// need_fullpath and no VFS.
    copies: Vec<PathBuf>,
    /// Virtual path registered in the VFS (cores with need_fullpath and VFS).
    virtual_path: bool,
}

impl Drop for Rom {
    fn drop(&mut self) {
        // SAFETY: fd duplicated in Rom::open.
        unsafe { close(self.fd) };
        for copy in &self.copies {
            let _ = std::fs::remove_file(copy);
        }
        if self.virtual_path {
            vfs::clear_rom();
        }
    }
}

impl Rom {
    /// Duplicates the fd received from the shell. Cores without need_fullpath
    /// get the contents in memory. Those with need_fullpath want to open the
    /// file themselves, and /proc/self/fd/N doesn't work: the file belongs to
    /// another app and reopening it by path is denied. If the core asked for the
    /// libretro VFS, it gets a virtual path in the plugin's cache, served from
    /// the fd (vfs.rs); otherwise the ROM is copied to that path. Either way the
    /// name has the right extension (many cores pick the format by it).
    ///
    /// The extra files (tracks of a .cue, discs of a .m3u) go to the same
    /// folder, virtual or copied, with the name the shell gave. Cores without
    /// need_fullpath only get the ROM; the extras are dropped.
    fn open(
        fd: c_int,
        extras: Vec<(String, std::fs::File)>,
        need_fullpath: bool,
        use_vfs: bool,
        valid_extensions: &str,
        cache_dir: &CStr,
    ) -> Result<Rom, String> {
        // SAFETY: operations on our own fd; errors checked.
        let (own, size) = unsafe {
            let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
            if own < 0 {
                return Err("não foi possível duplicar o fd da ROM".into());
            }
            let size = lseek(own, 0, SEEK_END);
            if size < 0 {
                close(own);
                return Err("não foi possível medir a ROM".into());
            }
            (own, size as usize)
        };
        let mut rom = Rom {
            fd: own,
            path: CString::new(format!("/proc/self/fd/{own}")).unwrap(),
            data: Vec::new(),
            size,
            id: 0,
            copies: Vec::new(),
            virtual_path: false,
        };
        let name = with_options(|o| o.rom_name.clone());
        let file_name = copy_name(name.as_deref(), valid_extensions);
        let dir = PathBuf::from(cache_dir.to_string_lossy().as_ref());
        // One game per process: whatever is left from a previous session is junk.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("cache da ROM: {e}"))?;
        let target = dir.join(&file_name);
        let target_c = CString::new(target.to_string_lossy().as_bytes()).map_err(|_| "caminho inválido".to_string())?;

        if !need_fullpath {
            // SAFETY: our own fd, opened above.
            rom.data = unsafe { read_at(own, size, 0) }?;
            rom.id = rom_id(&rom.data, size);
            // Even with the bytes in hand, some cores look at the path's name:
            // Stella validates the extension, Gearsystem and SameBoy pick the
            // console by it. The path carries the game's name and is a link to
            // the ROM's fd, so whoever opens it reads the same file, no copy.
            match std::os::unix::fs::symlink(format!("/proc/self/fd/{own}"), &target) {
                Ok(()) => rom.path = target_c,
                Err(e) => log(LOG_WARN, &format!("link com o nome da ROM: {e}")),
            }
            return Ok(rom);
        }
        // The ROM's own name can't come again as an extra.
        let extras: Vec<_> = extras.into_iter().filter(|(n, _)| !n.eq_ignore_ascii_case(&file_name)).collect();

        if use_vfs {
            // SAFETY: our own fd.
            rom.id = rom_id(&unsafe { read_at(own, size.min(1 << 20), 0) }?, size);
            // The VFS keeps its own fd, closed when the core's last handle
            // closes: a handle left open by mistake never reads from an fd
            // already closed and reused for another file.
            // SAFETY: our own fd; the new fd becomes the File's.
            let file = unsafe {
                let vfs_fd = fcntl(own, F_DUPFD_CLOEXEC, 0);
                if vfs_fd < 0 {
                    return Err("não foi possível duplicar o fd da ROM".into());
                }
                std::fs::File::from_raw_fd(vfs_fd)
            };
            vfs::set_rom(target_c.clone(), file, size as u64);
            rom.virtual_path = true;
            rom.path = target_c;
            log(LOG_INFO, &format!("ROM pela VFS, sem cópia: {} ({size} bytes)", target.display()));
            for (name, file) in extras {
                let path = dir.join(&name);
                let len = file.metadata().map(|m| m.len()).map_err(|e| format!("{name}: {e}"))?;
                let c = CString::new(path.to_string_lossy().as_bytes()).map_err(|_| format!("{name}: nome inválido"))?;
                vfs::add_file(c, file, len);
                log(LOG_INFO, &format!("arquivo extra pela VFS: {name} ({len} bytes)"));
            }
            return Ok(rom);
        }

        // The copy is of the whole game (a PS2 ISO goes past 4 GB): without room,
        // warn up front instead of filling the storage and failing halfway.
        let needed = size as u64 + extras.iter().filter_map(|(_, f)| f.metadata().ok()).map(|m| m.len()).sum::<u64>();
        if let Some(free) = free_bytes(&dir)
            && needed > free
        {
            return Err(format!(
                "sem espaço pra copiar o jogo: este core precisa de uma cópia de {} e só há {} livres no aparelho",
                gigabytes(needed),
                gigabytes(free)
            ));
        }

        for (name, mut file) in extras {
            let path = dir.join(&name);
            rom.copies.push(path.clone());
            let mut out = std::fs::File::create(&path).map_err(|e| format!("cache de {name}: {e}"))?;
            let len = std::io::copy(&mut file, &mut out).map_err(|e| format!("cache de {name}: {e}"))?;
            log(LOG_INFO, &format!("arquivo extra copiado pro cache: {name} ({len} bytes)"));
        }
        rom.copies.push(target.clone());
        let mut out = std::fs::File::create(&target).map_err(|e| format!("cache da ROM: {e}"))?;
        let mut hash_head = Vec::new();
        let mut done = 0;
        while done < size {
            let len = (size - done).min(4 << 20);
            // SAFETY: our own fd.
            let chunk = unsafe { read_at(own, len, done) }?;
            if hash_head.len() < 1 << 20 {
                let take = (1 << 20) - hash_head.len();
                hash_head.extend_from_slice(&chunk[..chunk.len().min(take)]);
            }
            std::io::Write::write_all(&mut out, &chunk).map_err(|e| format!("cache da ROM: {e}"))?;
            done += len;
        }
        rom.id = rom_id(&hash_head, size);
        rom.path = target_c;
        log(LOG_INFO, &format!("ROM copiada pro cache (core sem VFS): {} ({size} bytes)", target.display()));
        Ok(rom)
    }
}

/// Free space (for apps) on the file system of `dir`.
fn free_bytes(dir: &std::path::Path) -> Option<u64> {
    let path = CString::new(dir.to_string_lossy().as_bytes()).ok()?;
    // 64-bit bionic struct statvfs: f_bsize, f_frsize, f_blocks, f_bfree,
    // f_bavail, ... all 8 bytes (112 in total); the buffer has room to spare.
    let mut buf = [0u64; 32];
    // SAFETY: zero-terminated path; buffer larger than the struct.
    if unsafe { statvfs(path.as_ptr(), buf.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    Some(buf[1].saturating_mul(buf[4]))
}

/// "3,9 GB" / "850 MB".
fn gigabytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1.0 { format!("{gb:.1} GB").replace('.', ",") } else { format!("{:.0} MB", bytes as f64 / 1e6) }
}

unsafe fn read_at(fd: c_int, len: usize, offset: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    let mut done = 0;
    while done < len {
        // SAFETY: buf holds `len` bytes.
        let n = unsafe { pread(fd, buf.as_mut_ptr().add(done).cast(), len - done, (offset + done) as i64) };
        if n <= 0 {
            return Err(format!("leitura da ROM parou em {done} de {len} bytes"));
        }
        done += n as usize;
    }
    Ok(buf)
}

struct Session {
    lib: CoreLib,
    av: SystemAvInfo,
    _rom: Rom,
    sram_path: PathBuf,
    /// Accepted SET_HW_RENDER request: the emulation thread creates the context.
    hw: Option<HwRenderCallback>,
}

/// State touched by the callbacks (emulation thread) and by the binder.
struct Io {
    window: Mutex<Option<Window>>,
    input: Mutex<Option<Box<Channel>>>,
    pads: Mutex<[PadState; PORTS]>,
    audio: Mutex<Option<Audio>>,
    /// Samples from the single-sample callback, sent at the end of the frame.
    pending: Mutex<Vec<i16>>,
    pixel_format: AtomicU32,
}

const EMPTY_PAD: PadState = PadState { time_ns: 0, buttons: 0, axes: [0.0; 6], pointer: [0.0; 2], pointer_flags: 0 };

static IO: Io = Io {
    window: Mutex::new(None),
    input: Mutex::new(None),
    pads: Mutex::new([EMPTY_PAD; PORTS]),
    audio: Mutex::new(None),
    pending: Mutex::new(Vec::new()),
    pixel_format: AtomicU32::new(PIXEL_FORMAT_0RGB1555),
};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// Fast forward with sound this frame: the audio is queued without waiting.
static FAST_SOUND: AtomicBool = AtomicBool::new(false);
/// Extra files for the next game (`ICore.addFile`), consumed by the load.
static EXTRAS: Mutex<Vec<(String, std::fs::File)>> = Mutex::new(Vec::new());
static THREAD: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
// Session counters for getStats (the shell's FPS counter).
static RUNS: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// The console's native rate (f64 bits), updated every frame.
static TARGET_FPS: AtomicU64 = AtomicU64::new(0);
/// Work time of each frame (emulating and drawing, without the pacing wait),
/// in ns: the session total and the worst since the last read.
static WORK_NS: AtomicU64 = AtomicU64::new(0);
static WORK_MAX_NS: AtomicU64 = AtomicU64::new(0);
/// Waiting inside the frame that isn't work: the sound queue full and the
/// screen buffer busy (ANativeWindow_lock). Subtracted from [`WORK_NS`].
pub(crate) static WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// The part of [`WAIT_NS`] spent waiting for a screen buffer (logged for slow frames).
pub(crate) static SCREEN_WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// A frame longer than this is logged with where its time went.
const SLOW_FRAME: Duration = Duration::from_millis(50);
/// This frame doesn't go to the screen (fast forward: the screen showed one just now).
static SKIP_PRESENT: AtomicBool = AtomicBool::new(false);
/// In fast forward, at most one frame on screen every so often: the window buffer
/// waits for the display (60 Hz), and drawing them all would pin the game at that rate.
const FAST_PRESENT_EVERY: Duration = Duration::from_micros(16_000);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- API used by JNI ----

/// Keeps an extra file for the next [`load`]. The fd is duplicated.
pub fn add_file(name: &str, fd: c_int) -> Result<(), String> {
    let name = extra_name(name).ok_or_else(|| format!("nome de arquivo inválido: {name:?}"))?;
    // SAFETY: fd from the binder, valid during the call; the duplicate becomes the File's.
    let file = unsafe {
        let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
        if own < 0 {
            return Err(format!("não foi possível duplicar o fd de {name}"));
        }
        std::fs::File::from_raw_fd(own)
    };
    let mut extras = lock(&EXTRAS);
    extras.retain(|(n, _)| n != &name);
    extras.push((name, file));
    Ok(())
}

pub fn load(
    lib_name: &CStr,
    system_dir: &CStr,
    save_dir: &CStr,
    cache_dir: &CStr,
    rom_fd: c_int,
    java_vm: *mut c_void,
) -> Result<(), String> {
    // Game switch: ends the previous session but keeps the Surface and the
    // input channel, which the shell may have handed over before loadGame.
    stop_session();
    env::reset_session_interfaces();
    env::FRAME_HIDDEN.store(false, Relaxed);
    env::FRAME_QUIET.store(false, Relaxed);
    crate::video::forget_viewport();
    // The extras only apply to this load, whether it works or not.
    let extras = std::mem::take(&mut *lock(&EXTRAS));
    env::set_logger(core_log);
    env::set_hw_hook(Some(hw::hook()));
    let (system_dir, save_dir) = env::init_dirs(system_dir, save_dir);
    for dir in [system_dir, save_dir] {
        let _ = std::fs::create_dir_all(dir.to_string_lossy().as_ref());
    }

    let lib = CoreLib::open(lib_name)?;
    lib.give_java_vm(java_vm);
    // SAFETY: core functions, called in the order libretro.h requires.
    unsafe {
        let api = (lib.api_version)();
        if api != API_VERSION {
            return Err(format!("core usa a API libretro {api}, esperado {API_VERSION}"));
        }
        IO.pixel_format.store(PIXEL_FORMAT_0RGB1555, Relaxed);
        with_options(Options::reset_core);
        vfs::reset();
        env::set_memory_map_hook(Some(crate::cheevos::memory_map));
        crate::cheevos::forget_map();
        (lib.set_environment)(environment);
        (lib.set_video_refresh)(video_refresh);
        (lib.set_audio_sample)(audio_sample);
        (lib.set_audio_sample_batch)(audio_sample_batch);
        (lib.set_input_poll)(input_poll);
        (lib.set_input_state)(input_state);
        (lib.init)();

        let mut info: SystemInfo = core::mem::zeroed();
        (lib.get_system_info)(&mut info);
        let name = cstr_or(info.library_name, "core");
        let version = cstr_or(info.library_version, "?");

        let extensions = cstr_or(info.valid_extensions, "");
        // The core asks for the VFS in retro_set_environment or retro_init: by
        // now we know whether it opens the ROM through it.
        let use_vfs = vfs::requested() && !with_options(|o| o.copy_rom);
        let rom = match Rom::open(rom_fd, extras, info.need_fullpath, use_vfs, &extensions, cache_dir) {
            Ok(rom) => rom,
            Err(e) => {
                (lib.deinit)();
                return Err(e);
            }
        };
        hw::reset(); // only the request (and negotiation) made during this load counts
        let game = GameInfo {
            path: rom.path.as_ptr(),
            data: if rom.data.is_empty() { core::ptr::null() } else { rom.data.as_ptr().cast() },
            size: rom.size,
            meta: core::ptr::null(),
        };
        if !(lib.load_game)(&game) {
            hw::take_pending();
            (lib.deinit)();
            if rom.virtual_path && vfs::rom_opens() == 0 {
                // Asked for the VFS but opened the ROM outside it (plain fopen).
                return Err(format!("{name} recusou a ROM (não abriu o caminho virtual pela VFS)"));
            }
            return Err(format!("{name} recusou a ROM"));
        }

        let mut av: SystemAvInfo = core::mem::zeroed();
        (lib.get_system_av_info)(&mut av);
        crate::video::set_core_aspect(av.geometry.aspect_ratio);
        let (device, _) = port_setup();
        for port in 0..PORTS as c_uint {
            (lib.set_controller_port_device)(port, device);
        }

        let sram_path = PathBuf::from(save_dir.to_string_lossy().as_ref())
            .join(sram_name(&name, rom.id));
        let session = Session { lib, av, _rom: rom, sram_path, hw: hw::take_pending() };
        load_sram(&session);
        // Achievements (if the shell sent the account): the hash comes from the
        // ROM bytes (with the game's name, for the extension) or from the file.
        {
            let rom = &session._rom;
            let name = with_options(|o| o.rom_name.clone()).and_then(|n| CString::new(n).ok());
            let path = match (&name, rom.data.is_empty()) {
                (Some(n), false) => n.as_c_str(),
                _ => rom.path.as_c_str(),
            };
            crate::cheevos::start(path, &rom.data, session.lib.get_memory_data, session.lib.get_memory_size);
        }

        log(
            LOG_INFO,
            &format!(
                "{name} {version}: {}x{} a {:.2} fps, áudio {:.0} Hz, {}, save {}",
                av.geometry.base_width,
                av.geometry.base_height,
                av.timing.fps,
                av.timing.sample_rate,
                session.hw.as_ref().map_or("software", Hw::api),
                session.sram_path.display()
            ),
        );
        *lock(&SESSION) = Some(session);
    }

    RUNS.store(0, Relaxed);
    FRAMES.store(0, Relaxed);
    WORK_NS.store(0, Relaxed);
    WORK_MAX_NS.store(0, Relaxed);
    RUNNING.store(true, Release);
    *lock(&THREAD) = Some(
        std::thread::Builder::new()
            .name("retro-emu".into())
            .spawn(emu_loop)
            .map_err(|e| format!("thread de emulação: {e}"))?,
    );
    Ok(())
}

pub fn unload() {
    stop_session();
    env::reset_session_interfaces();
    lock(&IO.window).take();
    lock(&IO.input).take();
}

fn stop_session() {
    // An online game ends with the session it was played in.
    net_stop();
    RUNNING.store(false, Release);
    if let Some(t) = lock(&THREAD).take() {
        let _ = t.join();
    }
    crate::cheevos::stop();
    // With GLES the emulation thread already unloaded the game (it needs the context).
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: game loaded in load().
        unsafe {
            (s.lib.unload_game)();
            (s.lib.deinit)();
        }
        // The core lib stays loaded: the shell ends the core process at the end
        // of the session, which is the reliable way to reset a libretro core.
    }
    lock(&IO.audio).take();
}

pub fn set_window(window: Option<Window>) {
    let visible = window.is_some();
    *lock(&IO.window) = window;
    if let Some(audio) = lock(&IO.audio).as_mut() {
        if visible { audio.start() } else { audio.pause() }
    }
    if !visible {
        // App went to the background: make sure the battery save is on disk.
        if let Some(s) = lock(&SESSION).as_ref() {
            flush_sram(s);
        }
    }
}

pub fn set_option(key: &str, value: &str) {
    if !crate::cheevos::set_option(key, value) {
        env::set_option(key, value);
    }
}

/// Is the current Surface a capture one (ImageReader)? See options.rs.
pub fn capture() -> bool {
    with_options(|o| o.capture)
}

pub fn set_input(channel: Option<Box<Channel>>) {
    *lock(&IO.input) = channel;
}

pub fn save_state() -> Option<Vec<u8>> {
    let guard = lock(&SESSION);
    let s = guard.as_ref()?;
    // SAFETY: between frames (session lock); buffer of the size the core asked for.
    unsafe {
        let size = (s.lib.serialize_size)();
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size];
        (s.lib.serialize)(buf.as_mut_ptr().cast(), size).then_some(buf)
    }
}

/// The variables the core declared, as JSON (see `Options::describe`).
pub fn options_json() -> String {
    with_options(|o| o.describe())
}

/// Session counters, as JSON (see ICore.getStats). No lock: atomics only.
/// Rumble of port 0..3 for the shell (ICore.getRumble): (strong << 8) | weak,
/// 0 to 255 each, or -1 if the core doesn't rumble.
pub fn rumble(port: usize) -> i32 {
    match env::rumble(port) {
        // Top byte of each motor (the core sends 0 to 65535).
        Some(v) if RUNNING.load(Acquire) => ((v >> 24 & 0xFF) << 8 | (v >> 8 & 0xFF)) as i32,
        Some(_) => 0,
        None => -1,
    }
}

pub fn stats_json() -> String {
    if !RUNNING.load(Acquire) {
        return "{}".into();
    }
    let fps = f64::from_bits(TARGET_FPS.load(Relaxed));
    let mut out = format!(r#"{{"runs":{},"frames":{}"#, RUNS.load(Relaxed), FRAMES.load(Relaxed));
    if fps.is_finite() && fps > 0.0 {
        out += &format!(r#","fps":{fps:.4}"#);
    }
    // The worst frame counts since the previous read: reset on read.
    out += &format!(r#","work_ns":{},"work_max_ns":{}"#, WORK_NS.load(Relaxed), WORK_MAX_NS.swap(0, Relaxed));
    out + "}"
}

/// Resets the game (the console's reset button). Between frames, with the session lock.
pub fn reset() -> bool {
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    let Some(reset) = s.lib.reset_fn() else { return false };
    // SAFETY: game loaded; between frames.
    unsafe { reset() };
    crate::cheevos::reset();
    true
}

/// The game's discs as JSON (ICore.getDiscs): `{"index","count","labels"}`,
/// or "{}" if the core doesn't swap discs.
pub fn discs_json() -> String {
    let guard = lock(&SESSION);
    let disk = guard.as_ref().and(env::disk_control());
    let Some((d, count, index)) = disk.and_then(|d| Some((d, d.get_num_images?, d.get_image_index?))) else {
        return "{}".into();
    };
    // SAFETY: between frames (session lock); functions of the core's interface.
    unsafe {
        let n = count();
        let labels: Vec<String> = (0..n).map(|k| disc_label(&d, k).map_or("null".into(), |l| json(&l))).collect();
        format!(r#"{{"index":{},"count":{n},"labels":[{}]}}"#, index(), labels.join(","))
    }
}

/// Disc name: the label the core gives or the file name without extension.
unsafe fn disc_label(d: &DiskControl, k: c_uint) -> Option<String> {
    let mut buf = [0 as core::ffi::c_char; 512];
    // SAFETY: buffer of the stated size; the core writes a C string.
    unsafe {
        if let Some(f) = d.get_image_label {
            if f(k, buf.as_mut_ptr(), buf.len()) && buf[0] != 0 {
                return Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned());
            }
        }
        if let Some(f) = d.get_image_path {
            if f(k, buf.as_mut_ptr(), buf.len()) && buf[0] != 0 {
                let path = CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned();
                let name = std::path::Path::new(&path).file_stem()?.to_string_lossy().into_owned();
                return Some(name);
            }
        }
    }
    None
}

/// Switches to disc `index`: opens the tray, swaps and closes it.
pub fn set_disc(index: u32) -> bool {
    let guard = lock(&SESSION);
    if guard.is_none() {
        return false;
    }
    let Some(d) = env::disk_control() else { return false };
    let (Some(eject), Some(set)) = (d.set_eject_state, d.set_image_index) else { return false };
    // SAFETY: between frames (session lock).
    unsafe {
        eject(true);
        let ok = set(index);
        eject(false) && ok
    }
}

/// Cheats (ICore.setCheats): one per line, all enabled; replaces the
/// previous ones. False if the core has no cheats.
pub fn set_cheats(codes: &str) -> bool {
    // Achievements in hardcore: no cheats.
    if crate::cheevos::hardcore() && !codes.trim().is_empty() {
        return false;
    }
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    let Some((reset, set)) = s.lib.cheat_fns() else { return false };
    // SAFETY: between frames (session lock); zero-terminated codes.
    unsafe {
        reset();
        for (i, code) in codes.lines().map(str::trim).filter(|c| !c.is_empty()).enumerate() {
            let Ok(c) = CString::new(code) else { continue };
            set(i as c_uint, true, c.as_ptr());
        }
    }
    true
}

/// A file of its own over the binder's fd (the caller keeps and closes its own).
fn dup_file(fd: c_int) -> Option<std::fs::File> {
    // SAFETY: fd from the binder, valid during the call; the duplicate becomes the File's.
    unsafe {
        let own = fcntl(fd, F_DUPFD_CLOEXEC, 0);
        (own >= 0).then(|| std::fs::File::from_raw_fd(own))
    }
}

/// [`save_state`] straight into a file: a Wii or PS2 state is hundreds of MB,
/// more than the Java heap of the core's process takes.
pub fn save_state_to(fd: c_int) -> bool {
    use std::io::Write;
    let Some(state) = save_state() else { return false };
    let Some(mut file) = dup_file(fd) else { return false };
    file.write_all(&state).and_then(|()| file.flush()).is_ok()
}

/// [`load_state`] straight from a file (see [`save_state_to`]).
pub fn load_state_from(fd: c_int) -> bool {
    use std::io::Read;
    let Some(mut file) = dup_file(fd) else { return false };
    let mut state = Vec::new();
    if let Err(e) = file.read_to_end(&mut state) {
        log(LOG_ERROR, &format!("estado ilegível: {e}"));
        return false;
    }
    load_state(&state)
}

// ---- Online play (rollback), see netplay.rs / netsession.rs ----

static NET: Mutex<Option<NetSession>> = Mutex::new(None);
/// What the binder threads touch instead of `NET`, which the emulation thread holds for a whole
/// frame step (see [`Mailbox`]).
static MAIL: Mailbox = Mailbox::new();
/// A netplay session is on: the emulation thread runs frames through the engine.
static NET_ON: AtomicBool = AtomicBool::new(false);
/// Most frames the game may run on guessed pads before waiting for the other side.
const NET_MAX_WINDOW: u32 = 12;
/// The game (the same on both devices) must be on the same state when the session
/// starts: [`net_start`] writes this device's state to `fd` (`send_state`) or
/// loads the one the other device sent from it.
pub fn net_start(players: usize, local: usize, input_delay: u32, window: u32, fd: c_int, send_state: bool) -> bool {
    if !(2..=PORTS).contains(&players) || local >= players || input_delay > 8 {
        return false;
    }
    // Achievements in hardcore forbid loading states and would be cheated by the rollback.
    if crate::cheevos::hardcore() {
        return false;
    }
    // The session lock: the emulation thread is between frames while this runs.
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    let Some(mut file) = dup_file(fd) else { return false };
    // SAFETY: between frames (session lock); the core validates the contents.
    let synced = unsafe {
        if send_state {
            use std::io::Write;
            let mut state = Vec::new();
            // The host loads its own state back: a core rebases some counters when it loads one
            // (mGBA's cycle counts), and the guest's fingerprints would never match the host's raw ones.
            serialize_into(s, &mut state)
                && file.write_all(&state).and_then(|()| file.flush()).is_ok()
                && (s.lib.unserialize)(state.as_ptr().cast(), state.len())
        } else {
            use std::io::Read;
            let mut state = Vec::new();
            file.read_to_end(&mut state).is_ok() && (s.lib.unserialize)(state.as_ptr().cast(), state.len())
        }
    };
    if !synced {
        return false;
    }
    let mut net = NetSession::new(players, local, input_delay, window.clamp(1, NET_MAX_WINDOW));
    // The pad the shell last wrote for this device, until the next frame reads a newer one.
    net.local_pad = lock(&IO.pads)[0].into_input();
    MAIL.clear();
    *lock(&NET) = Some(net);
    NET_ON.store(true, Release);
    true
}

pub fn net_stop() {
    NET_ON.store(false, Release);
    *lock(&NET) = None;
    MAIL.clear();
    env::FRAME_QUIET.store(false, Relaxed);
    env::FRAME_HIDDEN.store(false, Relaxed);
}

/// Lines from the other device (see netsession.rs).
pub fn net_push(text: &str) {
    if NET_ON.load(Acquire) {
        MAIL.push(text);
    }
}

/// What the core has to tell the other device and the shell since the last call.
pub fn net_pull() -> String {
    MAIL.pull()
}

trait IntoInput {
    fn into_input(self) -> PadInput;
}

impl IntoInput for PadState {
    fn into_input(self) -> PadInput {
        PadInput { buttons: self.buttons, axes: self.axes }
    }
}

/// The running game as the rollback engine sees it.
struct NetEmu<'a> {
    s: &'a Session,
}

impl Emulator for NetEmu<'_> {
    fn save(&mut self, buf: &mut Vec<u8>) -> bool {
        // SAFETY: on the emulation thread, between frames, with the session lock.
        unsafe {
            // A core rebases some counters when it loads a state (mGBA's cycle counts), so a game that
            // was rolled back holds other bytes than one that wasn't, though both play the same.
            // Loading every state back before keeping it makes the fingerprints depend on the game only.
            serialize_into(self.s, buf)
                && (self.s.lib.unserialize)(buf.as_ptr().cast(), buf.len())
                && serialize_into(self.s, buf)
        }
    }

    fn load(&mut self, buf: &[u8]) -> bool {
        // SAFETY: same as above; the state was made by `save` of this very game.
        unsafe { (self.s.lib.unserialize)(buf.as_ptr().cast(), buf.len()) }
    }

    fn advance(&mut self, inputs: &[PadInput]) {
        {
            let mut pads = lock(&IO.pads);
            for (pad, input) in pads.iter_mut().zip(inputs) {
                *pad = PadState { buttons: input.buttons, axes: input.axes, ..EMPTY_PAD };
            }
        }
        // SAFETY: same as above.
        unsafe { (self.s.lib.run)() };
    }

    fn set_quiet(&mut self, quiet: bool) {
        // A replayed frame is neither shown nor heard (same as run-ahead's).
        env::FRAME_QUIET.store(quiet, Relaxed);
        env::FRAME_HIDDEN.store(quiet, Relaxed);
    }
}

/// One frame of an online game. False if it didn't run (the other side is too
/// far behind): the loop waits a moment and tries again.
fn net_frame(s: &Session) -> bool {
    let mut guard = lock(&NET);
    let Some(net) = guard.as_mut() else {
        // Ended between the check and here: an ordinary frame.
        // SAFETY: game loaded; only this thread calls retro_run.
        unsafe { (s.lib.run)() };
        return true;
    };
    // This device's pad is the shell's port 0, whatever player it is in the game.
    if let Some(channel) = lock(&IO.input).as_mut() {
        if channel.poll(0) {
            net.local_pad = (*channel.last()).into_input();
        }
    }
    let incoming = MAIL.take_incoming();
    if !incoming.is_empty() {
        net.push(&incoming);
    }
    let advanced = matches!(net.step(&mut NetEmu { s }), AdvanceResult::Advanced(_));
    if let Some(line) = net.report_due() {
        log(LOG_INFO, &line);
    }
    MAIL.give_outgoing(&net.pull());
    advanced
}

pub fn load_state(state: &[u8]) -> bool {
    // Achievements in hardcore: no loading states.
    if crate::cheevos::hardcore() {
        return false;
    }
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return false };
    // SAFETY: between frames; the core validates the contents.
    let ok = unsafe { (s.lib.unserialize)(state.as_ptr().cast(), state.len()) };
    if ok {
        crate::cheevos::state_loaded();
    }
    ok
}

// ---- Emulation thread ----

fn emu_loop() {
    // Audio opens here and not in load(): load() runs on a binder thread,
    // serving the shell, and AAudio opened there identifies itself with the
    // shell's package and the plugin's uid. The audioserver refuses that mix.
    let (audio_on, throttle) = with_options(|o| (o.audio, o.throttle));
    let timing = lock(&SESSION).as_ref().map(|s| (s.av.timing.sample_rate, s.av.timing.fps));
    if let (Some((rate, fps)), true, true) = (timing, audio_on, throttle) {
        *lock(&IO.audio) = Audio::open(rate, fps);
    }

    let mut hw = match start_hw() {
        Ok(hw) => hw,
        Err(e) => {
            log(LOG_ERROR, &format!("renderização por hardware: {e}"));
            return;
        }
    };

    // Rewind: the tape, how many frames until the next state and the
    // serialize buffer (reused, the state can be up to 16 MB).
    let mut tape = Rewind::new(REWIND_BUDGET);
    let mut tape_wait = 0u32;
    let mut scratch = Vec::new();
    let mut next = Instant::now();
    let mut last_shown = Instant::now();
    let mut ports = port_setup();
    while RUNNING.load(Acquire) {
        if lock(&IO.window).is_none() {
            // No screen (app in the background): pause the emulation and drop the EGL surface.
            if let Some(hw) = hw.as_mut() {
                hw.drop_window();
            }
            crate::cheevos::idle();
            std::thread::sleep(Duration::from_millis(20));
            next = Instant::now();
            continue;
        }
        let (view, mut speed, mut rewind_on, rewinding, runahead, fast_audio) =
            with_options(|o| (o.view, o.speed, o.rewind, o.rewinding, o.runahead, o.fast_audio));
        // Achievements in hardcore: no rewind or slow motion.
        if crate::cheevos::hardcore() {
            rewind_on = false;
            speed = speed.max(1.0);
        }
        // Online: both devices run the same frames at the same pace. No rewind,
        // slow motion, fast forward or run-ahead (the engine already hides the lag).
        let net = NET_ON.load(Acquire);
        let runahead = if net { 0 } else { runahead };
        if net {
            rewind_on = false;
            speed = 1.0;
        }
        let rewinding = rewind_on && rewinding;
        // In fast forward, slow motion or rewind the sound is muted (as in
        // RetroArch): played at the right pace it would be just hiss or echo.
        let normal = speed == 1.0 && !rewinding;
        // Unless the shell asked for sound in fast forward: what fits plays
        // (Audio::write_now), and the pace stays on the clock.
        let fast_sound = fast_audio && speed > 1.0 && !rewinding;
        FAST_SOUND.store(fast_sound, Relaxed);
        env::FRAME_QUIET.store(!normal && !fast_sound, Relaxed);
        let skip = speed > 1.0 && last_shown.elapsed() < FAST_PRESENT_EVERY;
        SKIP_PRESENT.store(skip, Relaxed);
        if !skip {
            last_shown = Instant::now();
        }
        WAIT_NS.store(0, Relaxed);
        SCREEN_WAIT_NS.store(0, Relaxed);
        let work = Instant::now();
        let setup = port_setup();
        let mut stalled = false;
        let fps = {
            let guard = lock(&SESSION);
            let Some(s) = guard.as_ref() else { break };
            // SAFETY: game loaded; only this thread calls retro_run.
            unsafe {
                if setup != ports {
                    // Controller type or motion changed in the menu: the core
                    // sets the ports up again (Dolphin rebinds the sensors then).
                    ports = setup;
                    for port in 0..PORTS as c_uint {
                        (s.lib.set_controller_port_device)(port, setup.0);
                    }
                }
                if rewinding {
                    // One step back per frame; at the start of the tape, stays put.
                    if let Some(state) = tape.step_back() {
                        if (s.lib.unserialize)(state.as_ptr().cast(), state.len()) {
                            (s.lib.run)();
                        }
                    }
                } else if net {
                    stalled = !net_frame(s);
                } else {
                    if runahead > 0 {
                        run_ahead(s, runahead, &mut scratch);
                    } else {
                        (s.lib.run)();
                    }
                    if rewind_on {
                        record(s, &mut tape, &mut tape_wait, &mut scratch);
                    }
                }
            }
            // Achievements: only frames that move forward count.
            if rewinding || stalled { crate::cheevos::idle() } else { crate::cheevos::frame() }
            s.av.timing.fps
        };
        if stalled {
            // The other side is more than the window behind: the game waits for its pad.
            std::thread::sleep(Duration::from_millis(1));
            next = Instant::now();
            continue;
        }
        if !rewind_on && !tape.is_empty() {
            tape.clear();
        }
        RUNS.fetch_add(1, Relaxed);
        TARGET_FPS.store(fps.to_bits(), Relaxed);
        if let Some(hw) = hw.as_mut().filter(|_| !skip) {
            // With the window lock: the shell doesn't swap the Surface mid-draw.
            hw.present(lock(&IO.window).as_ref(), view);
        }
        let total = work.elapsed();
        let waited = WAIT_NS.load(Relaxed);
        let spent = u64::try_from(total.as_nanos()).unwrap_or(u64::MAX).saturating_sub(waited);
        if total > SLOW_FRAME {
            let screen = SCREEN_WAIT_NS.load(Relaxed);
            let ms = |ns: u64| ns as f64 / 1e6;
            log(
                LOG_INFO,
                &format!(
                    "quadro lento: {:.1} ms (trabalho {:.1}, espera do áudio {:.1}, da tela {:.1}){}",
                    total.as_secs_f64() * 1000.0,
                    ms(spent),
                    ms(waited.saturating_sub(screen)),
                    ms(screen),
                    if net { ", online" } else { "" },
                ),
            );
        }
        WORK_NS.fetch_add(spent, Relaxed);
        WORK_MAX_NS.fetch_max(spent, Relaxed);
        flush_pending_audio();

        // With audio, waiting on the queue already sets the pace. Without audio,
        // with a stream that isn't taking samples yet (see Audio::flowing),
        // or off normal speed, sleep (unless the shell asked for maximum speed).
        if throttle && (!normal || !lock(&IO.audio).as_ref().is_some_and(Audio::flowing)) {
            let fps = if fps > 1.0 { fps } else { 60.0 };
            next += Duration::from_secs_f64(1.0 / (fps * f64::from(speed)));
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
    }
    if let Some(hw) = hw {
        stop_hw(hw);
    }
}

/// The ports' controller type (the shell's `anyconsole.device`, else the joypad)
/// and whether the phone's motion is on.
fn port_setup() -> (c_uint, bool) {
    with_options(|o| (if o.device == 0 { DEVICE_JOYPAD } else { o.device }, o.motion))
}

/// Memory for the rewind tape (the deltas; the current state is not counted).
const REWIND_BUDGET: usize = 48 << 20;

/// Serializes the game into `buf` (resized to the core's size).
///
/// # Safety
/// On the emulation thread, between frames.
unsafe fn serialize_into(s: &Session, buf: &mut Vec<u8>) -> bool {
    // SAFETY: guaranteed by the caller; buffer of the size the core asked for.
    unsafe {
        let size = (s.lib.serialize_size)();
        if size == 0 {
            return false;
        }
        buf.resize(size, 0);
        (s.lib.serialize)(buf.as_mut_ptr().cast(), size)
    }
}

/// Stores the state on the rewind tape, every so many frames
/// (by the state's size; see `rewind::interval_for`).
///
/// # Safety
/// On the emulation thread, between frames.
unsafe fn record(s: &Session, tape: &mut Rewind, wait: &mut u32, buf: &mut Vec<u8>) {
    if *wait > 0 {
        *wait -= 1;
        return;
    }
    // SAFETY: guaranteed by the caller.
    let size = unsafe { (s.lib.serialize_size)() };
    let Some(interval) = crate::rewind::interval_for(size) else {
        // State too large: try again in a few seconds (the size may change).
        *wait = 600;
        return;
    };
    // SAFETY: same as above.
    if unsafe { serialize_into(s, buf) } {
        tape.push(buf);
    }
    *wait = interval - 1;
}

/// Run-ahead: runs the real frame without showing it, saves the state, runs
/// `frames` ahead (only the last one is shown, with no sound) and goes back to
/// the saved state. The game responds `frames` frames earlier, at the cost of
/// running `frames + 1` per frame. If the core can't serialize, the normal frame stays.
///
/// # Safety
/// On the emulation thread, between frames.
unsafe fn run_ahead(s: &Session, frames: u8, buf: &mut Vec<u8>) {
    let quiet = env::FRAME_QUIET.load(Relaxed);
    // SAFETY: guaranteed by the caller.
    unsafe {
        env::FRAME_HIDDEN.store(true, Relaxed);
        (s.lib.run)();
        if !serialize_into(s, buf) {
            env::FRAME_HIDDEN.store(false, Relaxed);
            return;
        }
        env::FRAME_QUIET.store(true, Relaxed);
        for i in 0..frames {
            env::FRAME_HIDDEN.store(i + 1 < frames, Relaxed);
            (s.lib.run)();
        }
        env::FRAME_HIDDEN.store(false, Relaxed);
        env::FRAME_QUIET.store(quiet, Relaxed);
        (s.lib.unserialize)(buf.as_ptr().cast(), buf.len());
    }
}

/// The session's EGL context, if the core asked for GLES. Calls the core's
/// context_reset, so it holds the session (the binder can't save state midway).
fn start_hw() -> Result<Option<Hw>, String> {
    let guard = lock(&SESSION);
    let Some(s) = guard.as_ref() else { return Ok(None) };
    let Some(cb) = s.hw else { return Ok(None) };
    let g = s.av.geometry;
    Hw::new(cb, g.max_width.max(g.base_width), g.max_height.max(g.base_height)).map(Some)
}

/// End of a GLES session, on the emulation thread: tells the core the
/// context is going away (it deletes its GL objects), unloads the game and
/// tears down EGL.
fn stop_hw(hw: Hw) {
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: game loaded in load(); context current on this thread.
        unsafe {
            // Same order as RetroArch: the context goes before the game.
            hw.context_destroy();
            (s.lib.unload_game)();
            (s.lib.deinit)();
        }
    }
    hw.destroy();
}

fn flush_pending_audio() {
    let samples = std::mem::take(&mut *lock(&IO.pending));
    if !samples.is_empty() {
        write_audio(&samples);
    }
}

// ---- The game's sound for a stream (ICore.streamAudio*) ----

/// A stream is on: the sound is also copied into [`STREAM_AUDIO`].
static STREAM_AUDIO_ON: AtomicBool = AtomicBool::new(false);
/// Samples (interleaved stereo i16) not yet taken by the shell.
static STREAM_AUDIO: Mutex<Vec<i16>> = Mutex::new(Vec::new());
/// The most it keeps if the shell stops taking them: a second of sound at 48 kHz.
const STREAM_AUDIO_MAX: usize = 48_000 * 2;

/// Starts copying the sound; returns its sample rate (0 if there is no game).
pub fn stream_audio_start() -> i32 {
    let rate = lock(&SESSION).as_ref().map_or(0.0, |s| s.av.timing.sample_rate);
    lock(&STREAM_AUDIO).clear();
    STREAM_AUDIO_ON.store(rate > 0.0, Release);
    rate.round() as i32
}

pub fn stream_audio_stop() {
    STREAM_AUDIO_ON.store(false, Release);
    lock(&STREAM_AUDIO).clear();
}

/// The sound since the last call, as little-endian i16 bytes (stereo, interleaved).
pub fn stream_audio_pull() -> Vec<u8> {
    let samples = std::mem::take(&mut *lock(&STREAM_AUDIO));
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

fn write_audio(samples: &[i16]) {
    if env::FRAME_QUIET.load(Relaxed) {
        return;
    }
    if STREAM_AUDIO_ON.load(Acquire) {
        let mut buf = lock(&STREAM_AUDIO);
        buf.extend_from_slice(samples);
        if buf.len() > STREAM_AUDIO_MAX {
            let extra = buf.len() - STREAM_AUDIO_MAX;
            buf.drain(..extra);
        }
    }
    if let Some(audio) = lock(&IO.audio).as_mut() {
        if FAST_SOUND.load(Relaxed) {
            audio.write_now(samples);
            return;
        }
        let t = Instant::now();
        audio.write(samples);
        WAIT_NS.fetch_add(u64::try_from(t.elapsed().as_nanos()).unwrap_or(0), Relaxed);
    }
}

// ---- SRAM (battery save) ----

fn load_sram(s: &Session) {
    let Ok(bytes) = std::fs::read(&s.sram_path) else { return };
    // SAFETY: the core's memory region, of the size it reports.
    unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *mut u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if !data.is_null() && size > 0 {
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), data, size.min(bytes.len()));
        }
    }
}

fn flush_sram(s: &Session) {
    // SAFETY: same as above.
    let bytes = unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *const u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if data.is_null() || size == 0 {
            return;
        }
        std::slice::from_raw_parts(data, size).to_vec()
    };
    // Write to a temp file and rename: never leaves a half-written save.
    let tmp = s.sram_path.with_extension("srm.tmp");
    if std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &s.sram_path)).is_err() {
        log(LOG_WARN, &format!("não consegui gravar {}", s.sram_path.display()));
    }
}

// ---- libretro callbacks ----

unsafe extern "C" fn environment(cmd: c_uint, data: *mut c_void) -> bool {
    // SAFETY: called by the core, with `data` of the type `cmd` asks for. See env.rs.
    unsafe { env::environment(cmd, data, &IO.pixel_format) }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    // data == NULL: repeated frame (GET_CAN_DUPE); the window already shows the previous one.
    // Hidden frame (run-ahead): neither shown nor counted.
    if data.is_null() || env::FRAME_HIDDEN.load(Relaxed) {
        return;
    }
    FRAMES.fetch_add(1, Relaxed);
    if data == HW_FRAME_BUFFER_VALID {
        // Frame in the FBO: the emulation thread draws it after retro_run.
        hw::frame_ready(width, height);
        return;
    }
    if SKIP_PRESENT.load(Relaxed) {
        return;
    }
    let view = with_options(|o| o.view);
    if let Some(window) = lock(&IO.window).as_mut() {
        window.present(data, width, height, pitch, IO.pixel_format.load(Relaxed), view);
    }
}

unsafe extern "C" fn audio_sample(left: i16, right: i16) {
    lock(&IO.pending).extend_from_slice(&[left, right]);
}

unsafe extern "C" fn audio_sample_batch(data: *const i16, frames: usize) -> usize {
    if !data.is_null() && frames > 0 {
        // SAFETY: the core hands over `frames` stereo pairs.
        write_audio(unsafe { std::slice::from_raw_parts(data, frames * 2) });
    }
    frames
}

unsafe extern "C" fn input_poll() {
    // Online: the engine put every player's pad in `IO.pads` for this frame
    // (and read this device's one from the channel itself): leave them alone.
    if NET_ON.load(Acquire) {
        return;
    }
    let mut input = lock(&IO.input);
    let Some(channel) = input.as_mut() else { return };
    let mut pads = lock(&IO.pads);
    for (port, pad) in pads.iter_mut().enumerate() {
        if channel.poll(port) {
            *pad = *channel.last();
        }
        if let Some(m) = channel.read_motion(port) {
            env::set_motion(port, m.accel, m.gyro);
        }
    }
}

unsafe extern "C" fn input_state(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16 {
    let pads = lock(&IO.pads);
    let Some(pad) = pads.get(port as usize) else { return 0 };
    let base = device & 0xFF;
    if base == DEVICE_POINTER || base == DEVICE_LIGHTGUN {
        let aim = crate::video::viewport().map(|vp| {
            let (x, y, inside) = crate::video::to_frame(&vp, pad.pointer[0], pad.pointer[1]);
            Aim { x, y, inside, down: pad.pointer_flags & anyconsole_ipc::POINTER_DOWN != 0 }
        });
        return pointer_value(pad.buttons, aim, device, index, id);
    }
    input_value(pad.buttons, &pad.axes, device, index, id)
}

/// Core messages (see env.rs) to logcat.
fn core_log(level: Level, msg: &str) {
    let prio = match level {
        Level::Info => LOG_INFO,
        Level::Warn => LOG_WARN,
        Level::Error => LOG_ERROR,
    };
    log(prio, msg);
}
