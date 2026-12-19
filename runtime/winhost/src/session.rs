// SPDX-License-Identifier: MPL-2.0
//! The corehost's libretro session: loads the core, runs emulation on its own
//! thread and serves the callbacks (video, audio, input, environment).
//!
//! The `environment` (core options, log, folders) and the SRAM file names
//! come from `anyconsole_retro::env`, the same as on Android. OpenGL cores:
//! see `hw.rs`; every call into the core runs inside an `hw::bind()`.
//!
//! TODO: the rest is still similar to `runtime/retro/src/host.rs` (video/audio/input
//! callbacks, SRAM, save state, pacing); what differs is the video output
//! (Surface vs shared memory), the audio (AAudio vs WASAPI) and where the
//! commands come from (JNI vs lines on stdin).
//!
//! libretro callbacks don't get a context pointer, so the state lives in
//! statics. A corehost runs one game and exits (like the core process on
//! Android), so this doesn't limit anything.
//!
//! Locks: the emulation thread holds SESSION during retro_run(); the
//! callbacks, called from inside retro_run(), only touch IO. Shell commands
//! take SESSION between frames (they wait one frame at most).

use core::ffi::{c_uint, c_void};
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyconsole_ipc::frame::{FORMAT_XRGB8888, SharedFrames};
use anyconsole_ipc::shm::Event;
use anyconsole_ipc::{Channel, PORTS, PadState};
use anyconsole_retro::env::{self, Level, cstr_or, rom_id, sram_name};
use anyconsole_retro::netplay::{AdvanceResult, Emulator, PadInput};
use anyconsole_retro::netsession::NetSession;
use anyconsole_retro::options::Options as CoreOptions;
use anyconsole_retro::retro::*;

use crate::audio::Audio;
use crate::hw;
use crate::pace::{self, Clock};
use crate::protocol::{self, Command, Error, ErrorCode};

pub struct Options {
    pub core: PathBuf,
    pub input_handle: Option<isize>,
    pub frame_handle: Option<isize>,
    /// Event the core signals for every published frame (`--frame-event`).
    pub frame_event: Option<isize>,
    pub save_dir: PathBuf,
    pub system_dir: PathBuf,
    pub audio: bool,
}

struct Session {
    lib: CoreLib,
    av: SystemAvInfo,
    sram_path: PathBuf,
    reset: Option<unsafe extern "C" fn()>,
    /// The core may keep pointers to the ROM's contents and path.
    _rom: Vec<u8>,
    _rom_path: CString,
}

/// State touched by the callbacks (emulation thread) and by the commands.
struct Io {
    frames: Mutex<Option<SharedFrames>>,
    input: Mutex<Option<Box<Channel>>>,
    pads: Mutex<[PadState; PORTS]>,
    audio: Mutex<Option<Audio>>,
    /// Samples from the single-sample callback, sent at the end of the frame.
    pending: Mutex<Vec<i16>>,
    pixel_format: AtomicU32,
    /// Already warned that the frame doesn't fit in the region?
    warned_size: AtomicBool,
}

const EMPTY_PAD: PadState = PadState { time_ns: 0, buttons: 0, axes: [0.0; 6], pointer: [0.0; 2], pointer_flags: 0 };

static IO: Io = Io {
    frames: Mutex::new(None),
    input: Mutex::new(None),
    pads: Mutex::new([EMPTY_PAD; PORTS]),
    audio: Mutex::new(None),
    pending: Mutex::new(Vec::new()),
    pixel_format: AtomicU32::new(PIXEL_FORMAT_0RGB1555),
    warned_size: AtomicBool::new(false),
};

/// New-frame notice for the shell, if it sent an event.
static FRAME_EVENT: std::sync::OnceLock<Event> = std::sync::OnceLock::new();

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
/// The DLL, loaded at startup; moves into the Session on `load`.
static LIB: Mutex<Option<CoreLib>> = Mutex::new(None);
static RUNNING: AtomicBool = AtomicBool::new(false);
static QUIT: AtomicBool = AtomicBool::new(false);
/// Frames run since load.
static FRAME: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn log(msg: &str) {
    eprintln!("[corehost] {msg}");
}

/// Messages from the core (see `anyconsole_retro::env`).
fn core_log(level: Level, msg: &str) {
    match level {
        Level::Info => log(msg),
        Level::Warn => log(&format!("{}: {msg}", protocol::LOG_WARNING)),
        Level::Error => log(&format!("{}: {msg}", protocol::LOG_ERROR)),
    }
}

/// Loads the DLL and opens the input and frame regions. The emulation
/// thread starts here and stays idle until `resume`.
pub fn start(opts: &Options) -> Result<std::thread::JoinHandle<()>, String> {
    for dir in [&opts.save_dir, &opts.system_dir] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    // A folder with accents (e.g. C:\Users\João) goes by its short name: see `win::ascii_path`.
    let to_c = |p: &Path| {
        CString::new(crate::win::ascii_path(p).to_string_lossy().as_bytes()).map_err(|_| "path with a NUL".to_string())
    };
    env::init_dirs(&to_c(&opts.system_dir)?, &to_c(&opts.save_dir)?);
    env::set_logger(core_log);
    env::set_hw_hook(Some(crate::hw::hook()));
    // `--no-audio` is the same contract option the shell can send with `option`.
    if !opts.audio {
        env::set_option("anyconsole.audio", "off");
    }

    if let Some(h) = opts.input_handle {
        let channel = Channel::open(h).ok_or_else(|| format!("invalid input channel (handle {h})"))?;
        *lock(&IO.input) = Some(channel);
    }
    if let Some(h) = opts.frame_handle {
        let frames = SharedFrames::open(h).ok_or_else(|| format!("invalid frame region (handle {h})"))?;
        *lock(&IO.frames) = Some(frames);
    }
    if let Some(h) = opts.frame_event {
        let event = Event::open(h).ok_or_else(|| format!("invalid frame event (handle {h})"))?;
        let _ = FRAME_EVENT.set(event);
    }
    *lock(&LIB) = Some(CoreLib::open(&opts.core)?);

    std::thread::Builder::new().name("retro-emu".into()).spawn(emu_loop).map_err(|e| format!("emulation thread: {e}"))
}

/// Handles a shell command and returns the reply line.
pub fn handle(cmd: Command) -> String {
    let result = match cmd {
        Command::Load(path) => load(Path::new(path)),
        Command::Option(key, value) => {
            env::set_option(key, value);
            Ok(String::new())
        }
        Command::Resume => resume(),
        Command::Pause => {
            pause();
            Ok(format!("frame={}", FRAME.load(Acquire)))
        }
        Command::Step(n) => step(n),
        Command::SaveState(path) => save_state(Path::new(path)),
        Command::LoadState(path) => load_state(Path::new(path)),
        Command::SaveSram => with_session(|s| Ok(if flush_sram(s) { String::new() } else { "sram=none".into() })),
        Command::Reset => with_session(|s| match s.reset {
            // SAFETY: between frames, holding the session lock.
            Some(reset) => unsafe {
                let _gl = hw::bind();
                reset();
                Ok(String::new())
            },
            None => Err(Error::new(ErrorCode::NoReset, "the core has no retro_reset")),
        }),
        Command::Status => Ok(format!(
            "frame={} running={} loaded={}",
            FRAME.load(Acquire),
            RUNNING.load(Acquire) as u8,
            lock(&SESSION).is_some() as u8
        )),
        Command::GetOptions => Ok(env::with_options(|o| o.describe())),
        Command::NetStart { players, local, delay, window, host, file } => {
            net_start(players, local, delay, window, host, Path::new(file))
        }
        Command::NetStop => {
            net_stop();
            Ok(String::new())
        }
        Command::NetPush(text) => {
            if let Some(net) = lock(&NET).as_mut() {
                net.push(&text.replace(';', "\n"));
            }
            Ok(String::new())
        }
        Command::NetPull => Ok(lock(&NET).as_mut().map(NetSession::pull).unwrap_or_default().trim_end().replace('\n', ";")),
        Command::Quit => {
            shutdown();
            Ok(String::new())
        }
    };
    match result {
        Ok(s) if s.is_empty() => "ok".into(),
        Ok(s) => format!("ok {s}"),
        Err(e) => e.reply(),
    }
}

fn with_session<T>(f: impl FnOnce(&Session) -> Result<T, Error>) -> Result<T, Error> {
    let guard = lock(&SESSION);
    f(guard.as_ref().ok_or(NO_GAME)?)
}

const NO_GAME: &str = "no game loaded";

fn load(path: &Path) -> Result<String, Error> {
    let rom = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // A core without VFS opens the ROM with fopen (ANSI code page): with accents, the short name goes.
    let core_path = crate::win::ascii_path(path);
    if core_path.to_str().is_none_or(|s| !s.is_ascii()) {
        log(&format!("{}: {} has no ASCII-only short name; a core without VFS may not open it", protocol::LOG_WARNING, path.display()));
    }
    let rom_path = CString::new(core_path.to_string_lossy().as_bytes()).map_err(|_| "path with a NUL")?;
    let (_, save_dir) = env::dirs().ok_or("folders not set")?;
    // libretro cores aren't reliable at restarting in the same process: one game per corehost.
    let Some(lib) = lock(&LIB).take() else {
        return Err("this corehost already loaded a game; start another process to change games".into());
    };

    // SAFETY: core functions, called in the order libretro.h requires.
    unsafe {
        let api = (lib.api_version)();
        if api != API_VERSION {
            return Err(format!("the core uses libretro API {api}, expected {API_VERSION}").into());
        }
        IO.pixel_format.store(PIXEL_FORMAT_0RGB1555, Relaxed);
        env::with_options(CoreOptions::reset_core);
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

        hw::take_pending(); // only the request made during this load counts
        let game = GameInfo {
            path: rom_path.as_ptr(),
            // With need_fullpath the core reads the file itself from the path.
            data: if info.need_fullpath { core::ptr::null() } else { rom.as_ptr().cast() },
            size: rom.len(),
            meta: core::ptr::null(),
        };
        if !(lib.load_game)(&game) {
            hw::take_pending();
            (lib.deinit)();
            return Err(Error::new(ErrorCode::Rom, format!("{name} refused the ROM")));
        }

        let mut av: SystemAvInfo = core::mem::zeroed();
        (lib.get_system_av_info)(&mut av);
        // The context is created after retro_load_game, as libretro.h asks.
        let render = match hw::take_pending() {
            None => "software",
            Some(cb) => {
                let g = av.geometry;
                match hw::start(cb, g.max_width.max(g.base_width), g.max_height.max(g.base_height)) {
                    Ok(desc) => {
                        log(&desc);
                        if cb.context_type == HW_CONTEXT_VULKAN { "vulkan" } else { "opengl" }
                    }
                    Err(e) => {
                        (lib.unload_game)();
                        (lib.deinit)();
                        return Err(format!("{name}: {e}").into());
                    }
                }
            }
        };
        let _gl = hw::bind();
        for port in 0..PORTS as c_uint {
            (lib.set_controller_port_device)(port, DEVICE_JOYPAD);
        }

        // Same file name as on Android: a save from one works on the other.
        let sram_path =
            PathBuf::from(save_dir.to_string_lossy().as_ref()).join(sram_name(&name, rom_id(&rom, rom.len())));
        let reset = {
            let p = crate::win::GetProcAddress(lib.handle(), c"retro_reset".as_ptr());
            (!p.is_null()).then(|| core::mem::transmute::<*mut c_void, unsafe extern "C" fn()>(p))
        };
        let session = Session { lib, av, sram_path, reset, _rom: rom, _rom_path: rom_path };
        load_sram(&session);
        log(&format!(
            "{name} {version}: {}x{} at {:.2} fps, audio {:.0} Hz, save {}",
            av.geometry.base_width,
            av.geometry.base_height,
            av.timing.fps,
            av.timing.sample_rate,
            session.sram_path.display()
        ));

        if env::with_options(|o| o.audio) {
            match Audio::open(av.timing.sample_rate, av.timing.fps) {
                Ok(audio) => *lock(&IO.audio) = Some(audio),
                Err(e) => log(&format!("no audio ({e}); pacing by the timer")),
            }
        }
        FRAME.store(0, Release);
        *lock(&SESSION) = Some(session);

        let g = av.geometry;
        Ok(format!(
            "core={} version={} width={} height={} max_width={} max_height={} fps={} rate={} render={render}",
            name.replace(' ', "_"),
            version.replace(' ', "_"),
            g.base_width,
            g.base_height,
            g.max_width,
            g.max_height,
            av.timing.fps,
            av.timing.sample_rate
        ))
    }
}

fn resume() -> Result<String, Error> {
    if lock(&SESSION).is_none() {
        return Err(NO_GAME.into());
    }
    if let Some(audio) = lock(&IO.audio).as_ref() {
        audio.set_playing(true);
    }
    RUNNING.store(true, Release);
    Ok(String::new())
}

fn pause() {
    RUNNING.store(false, Release);
    // Taking the lock waits for the frame in progress to finish.
    if let Some(s) = lock(&SESSION).as_ref() {
        flush_sram(s);
    }
    if let Some(audio) = lock(&IO.audio).as_ref() {
        audio.set_playing(false);
    }
}

fn step(n: u64) -> Result<String, Error> {
    if RUNNING.load(Acquire) {
        return Err("the emulation is running; send pause before step".into());
    }
    if lock(&SESSION).is_none() {
        return Err(NO_GAME.into());
    }
    for _ in 0..n {
        run_frame(false);
    }
    Ok(format!("frame={}", FRAME.load(Acquire)))
}

fn save_state(path: &Path) -> Result<String, Error> {
    let bytes = with_session(|s| {
        // SAFETY: between frames (session lock); buffer of the size the core asked for.
        unsafe {
            let _gl = hw::bind();
            let size = (s.lib.serialize_size)();
            if size == 0 {
                return Err(Error::new(ErrorCode::NoStates, "retro_serialize_size is 0"));
            }
            let mut buf = vec![0u8; size];
            if !(s.lib.serialize)(buf.as_mut_ptr().cast(), size) {
                return Err("retro_serialize failed".into());
            }
            Ok(buf)
        }
    })?;
    write_atomic(path, &bytes)?;
    Ok(format!("bytes={}", bytes.len()))
}

fn load_state(path: &Path) -> Result<String, Error> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    with_session(|s| {
        let _gl = hw::bind();
        // SAFETY: between frames; the core validates the contents.
        if unsafe { (s.lib.unserialize)(bytes.as_ptr().cast(), bytes.len()) } {
            Ok(String::new())
        } else {
            Err(Error::new(ErrorCode::State, "retro_unserialize failed"))
        }
    })
}

// ---- Online play (rollback), see netplay.rs / netsession.rs ----

static NET: Mutex<Option<NetSession>> = Mutex::new(None);
/// A netplay session is on: the emulation thread runs frames through the engine.
static NET_ON: AtomicBool = AtomicBool::new(false);
/// Most frames the game may run on guessed pads before waiting for the other side.
const NET_MAX_WINDOW: u32 = 12;

fn to_input(p: &PadState) -> PadInput {
    PadInput { buttons: p.buttons, axes: p.axes }
}

/// The game (the same on both devices) must be on the same state when the session
/// starts: the host writes its state to `file`, the guest loads the one the host sent.
fn net_start(players: usize, local: usize, delay: u32, window: u32, host: bool, file: &Path) -> Result<String, Error> {
    if !(2..=PORTS).contains(&players) || local >= players || delay > 8 {
        return Err("net-start: players, local or delay out of range".into());
    }
    let guard = lock(&SESSION);
    let s = guard.as_ref().ok_or(NO_GAME)?;
    {
        let _gl = hw::bind();
        if host {
            let mut state = Vec::new();
            // SAFETY: between frames (session lock), with the context current.
            if !unsafe { serialize_into(s, &mut state) } {
                return Err(Error::new(ErrorCode::NoStates, "retro_serialize failed (no rollback)"));
            }
            write_atomic(file, &state)?;
            // The host loads its own state back: a core rebases some counters when it loads one
            // (mGBA's cycle counts), and the guest's fingerprints would never match the host's raw ones.
            // SAFETY: same as above.
            if !unsafe { (s.lib.unserialize)(state.as_ptr().cast(), state.len()) } {
                return Err(Error::new(ErrorCode::State, "the core refused its own state"));
            }
        } else {
            let state = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
            // SAFETY: same as above; the core validates the contents.
            if !unsafe { (s.lib.unserialize)(state.as_ptr().cast(), state.len()) } {
                return Err(Error::new(ErrorCode::State, "the core refused the host's state"));
            }
        }
    }
    let mut net = NetSession::new(players, local, delay, window.clamp(1, NET_MAX_WINDOW));
    // The pad the shell last wrote, until the next frame reads a newer one.
    net.local_pad = to_input(&lock(&IO.pads)[0]);
    *lock(&NET) = Some(net);
    NET_ON.store(true, Release);
    Ok(String::new())
}

fn net_stop() {
    NET_ON.store(false, Release);
    *lock(&NET) = None;
    env::FRAME_QUIET.store(false, Relaxed);
    env::FRAME_HIDDEN.store(false, Relaxed);
}

/// The core's state into `buf`.
///
/// # Safety
/// Between frames, with the session lock and the GL context current.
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

/// The running game as the rollback engine sees it.
struct NetEmu<'a> {
    s: &'a Session,
}

impl Emulator for NetEmu<'_> {
    fn save(&mut self, buf: &mut Vec<u8>) -> bool {
        // SAFETY: on the emulation thread, between frames, with the session lock and the context.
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
        // A replayed frame is neither shown nor heard.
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
        // SAFETY: game loaded; only the emulation thread calls retro_run.
        unsafe { (s.lib.run)() };
        return true;
    };
    // This device's pad is the shell's port 0, whatever player it is in the game.
    if let Some(channel) = lock(&IO.input).as_mut() {
        if channel.poll(0) {
            net.local_pad = to_input(channel.last());
        }
    }
    let advanced = matches!(net.step(&mut NetEmu { s }), AdvanceResult::Advanced(_));
    if let Some(line) = net.report_due() {
        log(&line);
        // The shell doesn't keep the core's log: this one stays on disk for whoever hunts a slow game.
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("anyconsole-net.log")) {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
    }
    advanced
}

/// End of the process: stops emulation, writes the SRAM and unloads the game.
pub fn shutdown() {
    RUNNING.store(false, Release);
    QUIT.store(true, Release);
    if let Some(s) = lock(&SESSION).take() {
        flush_sram(&s);
        // SAFETY: game loaded in load().
        unsafe {
            let gl = hw::bind();
            // Same order as RetroArch: the context goes away before the game.
            hw::context_destroy();
            (s.lib.unload_game)();
            (s.lib.deinit)();
            drop(gl);
        }
        hw::teardown();
        // The DLL stays loaded until the process exits.
    }
    lock(&IO.audio).take();
}

/// Writes to `path.tmp` and renames over the target: never leaves a half-written file.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)
        .and_then(|_| std::fs::rename(&tmp, path)) // MoveFileEx with REPLACE_EXISTING
        .map_err(|e| format!("{}: {e}", path.display()))
}

// ---- Emulation thread ----

/// Runs one frame (if there is a game). Returns the core's fps. `mute`: the
/// frame makes no sound (fast forward or slow motion, see `pace`).
fn run_frame(mute: bool) -> Option<f64> {
    let mut stalled = false;
    let fps = {
        let guard = lock(&SESSION);
        let s = guard.as_ref()?;
        let _gl = hw::bind();
        if NET_ON.load(Acquire) {
            stalled = !net_frame(s);
        } else {
            // Set for every frame, so a `step` after fast forward is heard again.
            env::FRAME_QUIET.store(mute, Relaxed);
            // SAFETY: game loaded; the session lock serializes retro_run.
            unsafe { (s.lib.run)() };
        }
        hw::end_frame();
        if !stalled {
            FRAME.fetch_add(1, AcqRel);
        }
        s.av.timing.fps
    };
    let samples = std::mem::take(&mut *lock(&IO.pending));
    if !samples.is_empty() {
        write_audio(&samples);
    }
    if stalled {
        // Online and ahead of the other side: wait a moment for its pads.
        std::thread::sleep(Duration::from_millis(1));
    } else if NET_ON.load(Acquire) {
        // The pace of an online game, with no lock held (see `write_audio`).
        if let Some(audio) = lock(&IO.audio).as_ref() {
            audio.pace();
        }
    }
    Some(fps)
}

fn emu_loop() {
    let mut clock = Clock::default();
    while !QUIT.load(Acquire) {
        if !RUNNING.load(Acquire) {
            std::thread::sleep(Duration::from_millis(5));
            clock.reset();
            continue;
        }
        let speed = env::with_options(|o| o.speed);
        let pace = pace::pace(speed, NET_ON.load(Acquire), lock(&IO.audio).is_some());
        let Some(fps) = run_frame(pace.mute) else {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        };
        // With audio at normal speed, writing to the queue already sets the pace. Otherwise, a timer.
        if let Some(next) = clock.next(pace, fps, Instant::now()) {
            sleep_until(next);
        }
    }
}

/// Sleeps until `deadline` with ~0.1 ms precision: `sleep` until close (the
/// corehost asks for a 1 ms timer with timeBeginPeriod) and the rest in yield.
fn sleep_until(deadline: Instant) {
    loop {
        let now = Instant::now();
        if now >= deadline {
            return;
        }
        let left = deadline - now;
        if left > Duration::from_millis(2) {
            std::thread::sleep(left - Duration::from_millis(2));
        } else {
            std::thread::yield_now();
        }
    }
}

fn write_audio(samples: &[i16]) {
    // A replayed frame (rollback) makes no sound.
    if env::FRAME_QUIET.load(Relaxed) {
        return;
    }
    if let Some(audio) = lock(&IO.audio).as_mut() {
        if NET_ON.load(Acquire) {
            // Online, the frame runs with the net session locked: the wait for the queue
            // happens after it (`run_frame`), so the other side's pads get through meanwhile.
            audio.queue(samples);
        } else {
            audio.write(samples);
        }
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
            log(&format!("SRAM loaded: {} bytes", size.min(bytes.len())));
        }
    }
}

/// Writes the SRAM. Returns false if the game has no battery save.
fn flush_sram(s: &Session) -> bool {
    // SAFETY: same as above.
    let bytes = unsafe {
        let data = (s.lib.get_memory_data)(MEMORY_SAVE_RAM) as *const u8;
        let size = (s.lib.get_memory_size)(MEMORY_SAVE_RAM);
        if data.is_null() || size == 0 {
            return false;
        }
        std::slice::from_raw_parts(data, size).to_vec()
    };
    if let Err(e) = write_atomic(&s.sram_path, &bytes) {
        log(&format!("could not write the SRAM: {e}"));
    }
    true
}

// ---- libretro callbacks ----

unsafe extern "C" fn environment(cmd: c_uint, data: *mut c_void) -> bool {
    // SAFETY: called by the core, with `data` of the type `cmd` requires.
    unsafe { env::environment(cmd, data, &IO.pixel_format) }
}

unsafe extern "C" fn video_refresh(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    // data == NULL: repeated frame (GET_CAN_DUPE); the region already holds the previous one.
    if data.is_null() || width == 0 || height == 0 || env::FRAME_HIDDEN.load(Relaxed) {
        return;
    }
    let mut frames = lock(&IO.frames);
    let Some(mut writer) = frames.as_mut().and_then(|f| f.writer()) else { return };
    let frame = FRAME.load(Acquire) + 1;
    let (w, h, ok) = if data == HW_FRAME_BUFFER_VALID {
        // The frame is in the FBO: read it back (the context is current, see run_frame).
        let (w, h) = hw::clamp(width, height);
        if w == 0 || h == 0 {
            return;
        }
        (w, h, writer.write(w, h, FORMAT_XRGB8888, frame, |dst, dst_pitch| hw::read_frame(w, h, dst, dst_pitch)))
    } else {
        let format = IO.pixel_format.load(Relaxed);
        let ok = writer.write(width, height, FORMAT_XRGB8888, frame, |dst, dst_pitch| {
            // SAFETY: the core guarantees `height` rows of `pitch` bytes in `data`.
            unsafe { crate::pixels::convert(data.cast(), width as usize, height as usize, pitch, format, dst, dst_pitch) }
        });
        (width, height, ok)
    };
    if ok {
        if let Some(event) = FRAME_EVENT.get() {
            event.signal();
        }
    } else if !IO.warned_size.swap(true, Relaxed) {
        let (mw, mh) = writer.max_size();
        log(&format!("frame {w}x{h} does not fit in the frame region ({mw}x{mh}); dropping it"));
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
    }
}

unsafe extern "C" fn input_state(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16 {
    let pads = lock(&IO.pads);
    let Some(pad) = pads.get(port as usize) else { return 0 };
    input_value(pad.buttons, &pad.axes, device, index, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `get-options` answers with `Options::describe` on the reply's line: `[]` while no core
    /// declared anything, then the variables with the value `option` asked for.
    #[test]
    fn get_options_answers_with_the_declared_variables() {
        assert_eq!(handle(Command::GetOptions), "ok []");
        env::with_options(|o| {
            o.declare("test_region", "Region; Auto|NTSC|PAL");
            o.declare("test_name", "A \"long\"\nname; on|off");
        });
        env::set_option("test_region", "PAL");
        assert_eq!(
            handle(Command::GetOptions),
            r#"ok [{"key":"test_region","desc":"Region","value":"PAL","values":["Auto","NTSC","PAL"]},{"key":"test_name","desc":"A \"long\"\nname","value":"on","values":["on","off"]}]"#
        );
        assert!(!handle(Command::GetOptions).contains('\n'), "one line per reply");
        env::with_options(CoreOptions::reset_core);
        assert_eq!(handle(Command::GetOptions), "ok []");
    }
}
