//! A running game: the corehost (in a Job Object, see
//! `anyconsole_winhost::spawn`), the input channel, the frame region and the
//! new-frame event. Frames arrive through a thread that sleeps on the event
//! and sends each one ready to become an image.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyconsole_ipc::frame::{FORMAT_XRGB8888, SharedFrames};
use anyconsole_ipc::shm::{Event, close_handle};
use anyconsole_ipc::Channel;
use anyconsole_winhost::online::Commands;
use anyconsole_winhost::protocol;
use anyconsole_winhost::spawn::CoreProcess;

use crate::core_options::{self, CoreOption};
use crate::i18n::Strings;

/// Maximum frame size of the region. Covers the 2D consoles and the PS1
/// (up to 1024x512); a core with a bigger frame loses the frame today (to do:
/// recreate the region with the size the core asks for).
pub const MAX_FRAME: (u32, u32) = (1024, 1024);

/// A frame already in RGBA, ready for `image::Handle`.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// What `load` replied.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)] // what the corehost replied; goes to the log and to the details screen
pub struct LoadInfo {
    pub core: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub render: String,
}

/// The corehost's command line (stdin and the replies from stdout). Shared: the UI and the
/// online-play thread both send commands, one at a time (the reply goes to whoever asked).
pub struct Pipe {
    io: Mutex<PipeIo>,
    t: &'static Strings,
}

struct PipeIo {
    stdin: File,
    replies: Receiver<String>,
}

/// Why a command failed.
enum Failure {
    /// The corehost replied `err <code> <message>`.
    Core(protocol::Error),
    /// It closed or didn't answer: already a text in the user's language.
    Pipe(String),
}

impl Pipe {
    /// Sends a command and waits for the reply. `err ...` becomes Err.
    fn run(&self, line: &str, timeout: Duration) -> Result<String, Failure> {
        let mut io = self.io.lock().unwrap_or_else(|e| e.into_inner());
        writeln!(io.stdin, "{line}").and_then(|_| io.stdin.flush()).map_err(|_| Failure::Pipe(self.t.err_core_closed.to_string()))?;
        let reply = io.replies.recv_timeout(timeout).map_err(|_| Failure::Pipe((self.t.err_core_no_reply)(line)))?;
        match protocol::parse_reply(&reply) {
            Ok(_) => Ok(reply),
            Err(e) => Err(Failure::Core(e)),
        }
    }

    /// The same, with the error as text for the user.
    fn run_text(&self, line: &str, timeout: Duration) -> Result<String, String> {
        self.run(line, timeout).map_err(|f| match f {
            Failure::Core(e) => self.t.core_error(&e),
            Failure::Pipe(text) => text,
        })
    }
}

impl Commands for Pipe {
    /// For the online thread, which reports errors as data: a closed pipe becomes the general
    /// error, with the text as its detail.
    fn cmd(&self, line: &str) -> Result<String, protocol::Error> {
        self.run(line, Duration::from_secs(5)).map_err(|f| match f {
            Failure::Core(e) => e,
            Failure::Pipe(text) => protocol::Error::other(text),
        })
    }
}

pub struct Session {
    process: CoreProcess,
    pipe: Arc<Pipe>,
    channel: Arc<Channel>,
    /// The region and the event are kept for the frame thread until [`Session::take_feed`].
    feed: Option<Feed>,
    /// Last log lines from the core (stderr), to show on an error.
    pub log: Arc<Mutex<Vec<String>>>,
    pub info: LoadInfo,
}

/// Frame region + event, handed to the thread that reads the frames.
pub struct Feed {
    frames: SharedFrames,
    event: Event,
}

// SAFETY: the region is mapped in the process and only read by whoever holds
// the Feed; the event is a handle, usable from any thread.
unsafe impl Send for Feed {}

pub struct Paths<'a> {
    pub corehost: &'a Path,
    pub core: &'a Path,
    pub save_dir: &'a Path,
    pub system_dir: &'a Path,
    /// Libretro options sent before `load`, in order: the catalog's, then the user's
    /// (`core_options::startup`).
    pub options: &'a [(String, String)],
}

const LOG_LINES: usize = 200;

/// The log line to show below an error that stopped a game: the core's last warning or
/// error, marked by the corehost with [`protocol::LOG_WARNING`] or [`protocol::LOG_ERROR`].
fn last_problem(log: &[String]) -> Option<&str> {
    log.iter().rev().map(String::as_str).find(|l| l.contains(protocol::LOG_ERROR) || l.contains(protocol::LOG_WARNING))
}

impl Session {
    /// Starts the corehost, loads the ROM and sets it running. Blocks until
    /// `load` replies (run it off the UI thread). Errors come in `t`'s language.
    pub fn start(paths: Paths, rom: &Path, t: &'static Strings) -> Result<Session, String> {
        let channel = Channel::create().ok_or(t.err_input_channel)?;
        let frames = SharedFrames::create(MAX_FRAME.0, MAX_FRAME.1).ok_or(t.err_frame_region)?;
        let event = Event::create().ok_or(t.err_frame_event)?;

        let input = channel.share_read_only(true).ok_or(t.err_input_share)?;
        let frame = frames.share(true);
        let ev = event.share(true);
        let (Some(frame), Some(ev)) = (frame, ev) else {
            close_handle(input);
            frame.into_iter().chain(ev).for_each(close_handle);
            return Err(t.err_handles.into());
        };
        let (input_s, frame_s, ev_s) = (input.to_string(), frame.to_string(), ev.to_string());
        let args: [&OsStr; 12] = [
            "--core".as_ref(),
            paths.core.as_os_str(),
            "--input-handle".as_ref(),
            input_s.as_ref(),
            "--frame-handle".as_ref(),
            frame_s.as_ref(),
            "--frame-event".as_ref(),
            ev_s.as_ref(),
            "--save-dir".as_ref(),
            paths.save_dir.as_os_str(),
            "--system-dir".as_ref(),
            paths.system_dir.as_os_str(),
        ];
        let spawned = CoreProcess::spawn(paths.corehost, &args, &[input, frame, ev]);
        [input, frame, ev].into_iter().for_each(close_handle);
        let mut process = spawned.map_err(|e| format!("{}: {e}", paths.corehost.display()))?;

        let stdin = process.stdin.take().ok_or_else(|| (t.err_no_pipe)("stdin"))?;
        let stdout = process.stdout.take().ok_or_else(|| (t.err_no_pipe)("stdout"))?;
        let stderr = process.stderr.take().ok_or_else(|| (t.err_no_pipe)("stderr"))?;
        let (tx, replies) = mpsc::channel();
        std::thread::Builder::new()
            .name("corehost-stdout".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let log = Arc::new(Mutex::new(Vec::new()));
        let log2 = log.clone();
        std::thread::Builder::new()
            .name("corehost-stderr".into())
            .spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if cfg!(debug_assertions) {
                        eprintln!("{line}");
                    }
                    let mut l = log2.lock().unwrap_or_else(|e| e.into_inner());
                    if l.len() == LOG_LINES {
                        l.remove(0);
                    }
                    l.push(line);
                }
            })
            .map_err(|e| e.to_string())?;

        let mut s = Session {
            process,
            pipe: Arc::new(Pipe { io: Mutex::new(PipeIo { stdin, replies }), t }),
            channel: Arc::from(channel),
            feed: Some(Feed { frames, event }),
            log,
            info: LoadInfo::default(),
        };
        for (k, v) in paths.options {
            s.cmd(&format!("option {k} {v}"), Duration::from_secs(5)).map_err(|e| s.with_log(e))?;
        }
        let reply = s.cmd(&format!("load {}", rom.display()), Duration::from_secs(30)).map_err(|e| s.with_log(e))?;
        let num = |k: &str| protocol::field(&reply, k).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        s.info = LoadInfo {
            core: protocol::field(&reply, "core").unwrap_or("core").to_string(),
            width: num("width") as u32,
            height: num("height") as u32,
            fps: num("fps"),
            render: protocol::field(&reply, "render").unwrap_or("software").to_string(),
        };
        s.cmd("resume", Duration::from_secs(5))?;
        Ok(s)
    }

    fn with_log(&self, e: String) -> String {
        let log = self.log.lock().unwrap_or_else(|e| e.into_inner());
        match last_problem(&log) {
            Some(l) => format!("{e}\n{l}"),
            None => e,
        }
    }

    fn cmd(&mut self, line: &str, timeout: Duration) -> Result<String, String> {
        self.pipe.run_text(line, timeout)
    }

    /// The command line, for the online-play thread.
    pub fn pipe(&self) -> Arc<Pipe> {
        self.pipe.clone()
    }

    /// Hands the region and the event to the frame thread (only once).
    pub fn take_feed(&mut self) -> Option<Feed> {
        self.feed.take()
    }

    /// The input channel, for the controller thread (`input::run`).
    pub fn channel(&self) -> Arc<Channel> {
        self.channel.clone()
    }

    pub fn pause(&mut self) -> Result<(), String> {
        self.cmd("pause", Duration::from_secs(5)).map(|_| ())
    }

    pub fn resume(&mut self) -> Result<(), String> {
        self.cmd("resume", Duration::from_secs(5)).map(|_| ())
    }

    pub fn save_state(&mut self, path: &Path) -> Result<(), String> {
        self.cmd(&format!("save-state {}", path.display()), Duration::from_secs(10)).map(|_| ())
    }

    pub fn load_state(&mut self, path: &Path) -> Result<(), String> {
        self.cmd(&format!("load-state {}", path.display()), Duration::from_secs(10)).map(|_| ())
    }

    /// The options the core declared (`get-options`). A reply that can't be read is an empty list.
    pub fn get_options(&mut self) -> Result<Vec<CoreOption>, String> {
        self.cmd("get-options", Duration::from_secs(5)).map(|r| core_options::parse(&r))
    }

    /// Changes one of the core's options (some cores only apply it on the next game).
    pub fn set_option(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.cmd(&format!("option {key} {value}"), Duration::from_secs(5)).map(|_| ())
    }

    /// Game speed: 1 normal, 2 fast forward, 0.5 slow motion (see `crate::speed`).
    pub fn set_speed(&mut self, speed: f32) -> Result<(), String> {
        self.cmd(&format!("option anyconsole.speed {}", crate::speed::option_value(speed)), Duration::from_secs(5)).map(|_| ())
    }

    pub fn reset(&mut self) -> Result<(), String> {
        self.cmd("reset", Duration::from_secs(5)).map(|_| ())
    }

    /// Did the core die?
    pub fn exited(&self) -> bool {
        matches!(self.process.try_wait(), Ok(Some(_)))
    }

    /// Clean shutdown: `quit` writes the SRAM; if the core doesn't exit within
    /// 3 s, the Drop (job closed) kills it.
    pub fn quit(mut self) {
        if self.cmd("quit", Duration::from_secs(3)).is_ok() {
            let _ = self.process.wait();
        }
    }
}

impl Feed {
    /// Sleeps on the event and calls `send` with each new frame, until `stop`
    /// or `send` returns false. Runs on its own thread.
    pub fn run(mut self, stop: Arc<AtomicBool>, mut send: impl FnMut(Frame) -> bool) {
        while !stop.load(Ordering::Relaxed) {
            if !self.event.wait(100) {
                continue;
            }
            let Some(mut reader) = self.frames.reader() else { return };
            let Some(f) = reader.latest() else { continue };
            if f.format != FORMAT_XRGB8888 {
                continue;
            }
            let frame = Frame { width: f.width, height: f.height, rgba: xrgb_to_rgba(f.data, f.width as usize, f.height as usize, f.pitch) };
            if !send(frame) {
                return;
            }
        }
    }
}

/// XRGB8888 (BGRA in memory) to opaque RGBA.
pub fn xrgb_to_rgba(src: &[u8], w: usize, h: usize, pitch: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 4);
    for row in src.chunks(pitch).take(h) {
        for px in row[..w * 4].chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real game, without a window: corehost + Stella + the repo's test
    /// ROM. Needs the release corehost and the buildbot DLL
    /// (`cargo test -- --ignored real_core`).
    #[test]
    #[ignore = "needs the corehost and the Stella DLL"]
    fn real_core() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let corehost = repo.join("runtime/target/release/anyconsole-corehost.exe");
        let core = repo.join("../AnyConsole-deps/downloads/buildbot-win64/stella_libretro.dll");
        let rom = repo.join("tools/testroms/a26/build/anyconsole-input.a26");
        let tmp = std::env::temp_dir().join(format!("anyconsole-shell-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();

        let mut s = Session::start(Paths { corehost: &corehost, core: &core, save_dir: &tmp, system_dir: &tmp, options: &[] }, &rom, &crate::i18n::PT)
            .unwrap_or_else(|e| panic!("start: {e}"));
        assert!(s.info.fps > 50.0, "{:?}", s.info.fps);
        let feed = s.take_feed().unwrap();
        assert!(s.take_feed().is_none(), "the feed comes out only once");

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn({
            let stop = stop.clone();
            move || feed.run(stop, |f| tx.send(f).is_ok())
        });
        let first = rx.recv_timeout(Duration::from_secs(5)).expect("frame");
        assert!(first.width > 100 && first.height > 100);
        assert_eq!(first.rgba.len(), (first.width * first.height * 4) as usize);
        assert!(first.rgba.chunks_exact(4).all(|p| p[3] == 255));
        for _ in 0..30 {
            rx.recv_timeout(Duration::from_secs(1)).expect("frames in a row");
        }

        let state = tmp.join("slot.state");
        s.pause().unwrap();
        s.save_state(&state).unwrap();
        assert!(std::fs::metadata(&state).unwrap().len() > 0);
        s.load_state(&state).unwrap();
        s.reset().unwrap();
        s.resume().unwrap();
        while rx.try_recv().is_ok() {}
        rx.recv_timeout(Duration::from_secs(2)).expect("runs again");
        assert!(!s.exited());

        let pid = s.process.pid;
        s.quit();
        stop.store(true, Ordering::Relaxed);
        t.join().unwrap();
        // The core process wasn't left behind.
        let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap();
        assert!(!String::from_utf8_lossy(&out.stdout).contains("anyconsole-corehost"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The catalog options arrive before `load`: Nestopia turns the NTSC
    /// filter on by default (602 wide); with our option it comes out at 256.
    #[test]
    #[ignore = "needs the corehost, the Nestopia DLL and the 240p ROM"]
    fn catalog_options_reach_the_core() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let corehost = repo.join("runtime/target/release/anyconsole-corehost.exe");
        let core = repo.join("../AnyConsole-deps/downloads/buildbot-win64/nestopia_libretro.dll");
        let rom = repo.join("../AnyConsole-deps/roms/nes/240pee.nes");
        let tmp = std::env::temp_dir().join(format!("anyconsole-opt-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let options = core_options::startup(crate::catalog::spec("nestopia_libretro").unwrap().options, None);
        let s = Session::start(Paths { corehost: &corehost, core: &core, save_dir: &tmp, system_dir: &tmp, options: &options }, &rom, &crate::i18n::PT)
            .unwrap_or_else(|e| panic!("start: {e}"));
        assert_eq!(s.info.width, 256);
        s.quit();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// The corehost's log as it comes when a game doesn't open: the line shown is the
    /// core's last warning or error, whatever came after it.
    #[test]
    fn shows_the_last_warning_or_error_of_the_log() {
        let log: Vec<String> = [
            "[corehost] SET_HW_RENDER: Vulkan".to_string(),
            format!("[corehost] {}: [core] missing BIOS", protocol::LOG_ERROR),
            format!("[corehost] {}: [core] no disc in the drive", protocol::LOG_WARNING),
            "[corehost] SRAM loaded: 8192 bytes".to_string(),
        ]
        .into();
        assert_eq!(last_problem(&log), Some("[corehost] warning: [core] no disc in the drive"));
        assert_eq!(last_problem(&log[..2]), Some("[corehost] error: [core] missing BIOS"));
        assert_eq!(last_problem(&log[..1]), None);
        assert_eq!(last_problem(&[]), None);
    }

    #[test]
    fn converts_bgra_rows_with_pitch() {
        // 2x2, pitch of 12 (4 spare bytes per line).
        let src = [
            0x01, 0x02, 0x03, 0x00, 0x04, 0x05, 0x06, 0x00, 9, 9, 9, 9, //
            0x07, 0x08, 0x09, 0x00, 0x0A, 0x0B, 0x0C, 0x00, 9, 9, 9, 9,
        ];
        assert_eq!(
            xrgb_to_rgba(&src, 2, 2, 12),
            [3, 2, 1, 255, 6, 5, 4, 255, 9, 8, 7, 255, 12, 11, 10, 255]
        );
    }
}
