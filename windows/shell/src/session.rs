//! Um jogo rodando: o corehost (num Job Object, ver
//! `anyconsole_winhost::spawn`), o canal de input, a região de frames e o
//! evento de frame novo. Os frames chegam por uma thread que dorme no evento
//! e manda cada um pronto pra virar imagem.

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
use anyconsole_winhost::protocol;
use anyconsole_winhost::spawn::CoreProcess;

/// Tamanho máximo de frame da região. Cobre os consoles 2D e o PS1
/// (até 1024x512); core com frame maior hoje perde o frame (pendência:
/// recriar a região com o tamanho que o core pede).
pub const MAX_FRAME: (u32, u32) = (1024, 1024);

/// Um frame já em RGBA, pronto pro `image::Handle`.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// O que o `load` respondeu.
#[derive(Clone, Debug, Default)]
#[allow(dead_code)] // o que o corehost respondeu; vai pro log e pra tela de detalhes
pub struct LoadInfo {
    pub core: String,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub render: String,
}

pub struct Session {
    process: CoreProcess,
    stdin: File,
    replies: Receiver<String>,
    channel: Arc<Channel>,
    /// A região e o evento ficam com a thread dos frames até [`Session::take_feed`].
    feed: Option<Feed>,
    /// Últimas linhas de log do core (stderr), pra mostrar num erro.
    pub log: Arc<Mutex<Vec<String>>>,
    pub info: LoadInfo,
}

/// Região de frames + evento, entregues à thread que lê os frames.
pub struct Feed {
    frames: SharedFrames,
    event: Event,
}

// SAFETY: a região é mapeada no processo e só é lida por quem tem o Feed;
// o evento é um handle, utilizável de qualquer thread.
unsafe impl Send for Feed {}

pub struct Paths<'a> {
    pub corehost: &'a Path,
    pub core: &'a Path,
    pub save_dir: &'a Path,
    pub system_dir: &'a Path,
    /// Opções libretro mandadas antes do `load` (`catalog::CoreSpec::options`).
    pub options: &'a [(&'a str, &'a str)],
}

const LOG_LINES: usize = 200;

impl Session {
    /// Sobe o corehost, carrega a ROM e põe pra rodar. Bloqueia até o `load`
    /// responder (rode fora da thread da interface).
    pub fn start(paths: Paths, rom: &Path) -> Result<Session, String> {
        let channel = Channel::create().ok_or("não consegui criar o canal de input")?;
        let frames = SharedFrames::create(MAX_FRAME.0, MAX_FRAME.1).ok_or("não consegui criar a região de frames")?;
        let event = Event::create().ok_or("não consegui criar o evento de frame")?;

        let input = channel.share_read_only(true).ok_or("não consegui duplicar o canal de input")?;
        let frame = frames.share(true);
        let ev = event.share(true);
        let (Some(frame), Some(ev)) = (frame, ev) else {
            close_handle(input);
            frame.into_iter().chain(ev).for_each(close_handle);
            return Err("não consegui duplicar os handles do core".into());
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

        let stdin = process.stdin.take().ok_or("sem stdin do corehost")?;
        let stdout = process.stdout.take().ok_or("sem stdout do corehost")?;
        let stderr = process.stderr.take().ok_or("sem stderr do corehost")?;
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
            stdin,
            replies,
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
        match log.iter().rev().find(|l| l.contains("erro") || l.contains("aviso")) {
            Some(l) => format!("{e}\n{l}"),
            None => e,
        }
    }

    fn cmd(&mut self, line: &str, timeout: Duration) -> Result<String, String> {
        writeln!(self.stdin, "{line}").and_then(|_| self.stdin.flush()).map_err(|_| "o core fechou".to_string())?;
        let reply = self.replies.recv_timeout(timeout).map_err(|_| format!("o core não respondeu a '{line}'"))?;
        match reply.strip_prefix("err") {
            Some(msg) => Err(msg.trim().to_string()),
            None => Ok(reply),
        }
    }

    /// Entrega a região e o evento pra thread dos frames (uma vez só).
    pub fn take_feed(&mut self) -> Option<Feed> {
        self.feed.take()
    }

    /// O canal de input, pra thread dos controles (`input::run`).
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

    pub fn reset(&mut self) -> Result<(), String> {
        self.cmd("reset", Duration::from_secs(5)).map(|_| ())
    }

    /// O core morreu?
    pub fn exited(&self) -> bool {
        matches!(self.process.try_wait(), Ok(Some(_)))
    }

    /// Fim limpo: `quit` grava o SRAM; se o core não sair em 3 s, o Drop
    /// (job fechado) mata.
    pub fn quit(mut self) {
        if self.cmd("quit", Duration::from_secs(3)).is_ok() {
            let _ = self.process.wait();
        }
    }
}

impl Feed {
    /// Dorme no evento e chama `send` com cada frame novo, até `stop` ou o
    /// `send` devolver falso. Roda numa thread própria.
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

/// XRGB8888 (BGRA na memória) pra RGBA opaco.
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

    /// Jogo de verdade, sem janela: corehost + Stella + a ROM de teste do
    /// repo. Precisa do corehost em release e da DLL do buildbot
    /// (`cargo test -- --ignored real_core`).
    #[test]
    #[ignore = "precisa do corehost e da DLL do Stella"]
    fn real_core() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let corehost = repo.join("runtime/target/release/anyconsole-corehost.exe");
        let core = repo.join("../AnyConsole-deps/downloads/buildbot-win64/stella_libretro.dll");
        let rom = repo.join("cores/stella/testrom/build/anyconsole-input.a26");
        let tmp = std::env::temp_dir().join(format!("anyconsole-shell-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();

        let mut s = Session::start(Paths { corehost: &corehost, core: &core, save_dir: &tmp, system_dir: &tmp, options: &[] }, &rom)
            .unwrap_or_else(|e| panic!("start: {e}"));
        assert!(s.info.fps > 50.0, "{:?}", s.info.fps);
        let feed = s.take_feed().unwrap();
        assert!(s.take_feed().is_none(), "o feed sai uma vez só");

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
            rx.recv_timeout(Duration::from_secs(1)).expect("frames seguidos");
        }

        let state = tmp.join("slot.state");
        s.pause().unwrap();
        s.save_state(&state).unwrap();
        assert!(std::fs::metadata(&state).unwrap().len() > 0);
        s.load_state(&state).unwrap();
        s.reset().unwrap();
        s.resume().unwrap();
        while rx.try_recv().is_ok() {}
        rx.recv_timeout(Duration::from_secs(2)).expect("volta a rodar");
        assert!(!s.exited());

        let pid = s.process.pid;
        s.quit();
        stop.store(true, Ordering::Relaxed);
        t.join().unwrap();
        // Processo do core não ficou pra trás.
        let out = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH"]).output().unwrap();
        assert!(!String::from_utf8_lossy(&out.stdout).contains("anyconsole-corehost"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// As opções do catálogo chegam antes do `load`: o Nestopia liga o filtro
    /// NTSC por padrão (602 de largura); com a nossa opção sai em 256.
    #[test]
    #[ignore = "precisa do corehost, da DLL do Nestopia e da ROM 240p"]
    fn catalog_options_reach_the_core() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let corehost = repo.join("runtime/target/release/anyconsole-corehost.exe");
        let core = repo.join("../AnyConsole-deps/downloads/buildbot-win64/nestopia_libretro.dll");
        let rom = repo.join("../AnyConsole-deps/roms/nes/240pee.nes");
        let tmp = std::env::temp_dir().join(format!("anyconsole-opt-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let options = crate::catalog::spec("nestopia_libretro").unwrap().options;
        let s = Session::start(Paths { corehost: &corehost, core: &core, save_dir: &tmp, system_dir: &tmp, options }, &rom)
            .unwrap_or_else(|e| panic!("start: {e}"));
        assert_eq!(s.info.width, 256);
        s.quit();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn converts_bgra_rows_with_pitch() {
        // 2x2, pitch de 12 (4 bytes de sobra por linha).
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
