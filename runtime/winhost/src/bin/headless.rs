// SPDX-License-Identifier: MPL-2.0
//! `anyconsole-headless.exe`: plays the shell's role with no screen and no sound,
//! to test cores on Windows.
//!
//! Creates the input channel and the frame region, starts the corehost with
//! `--no-audio` and no window, loads the ROM and runs frame by frame (`step`),
//! applying an input script; saves frames as PNG and compares them with
//! references pixel by pixel.
//!
//! ```text
//! anyconsole-headless --core mgba_libretro.dll --rom test.gba --frames 300
//!     --press 120:RIGHT,150:-RIGHT,200:B,230:-B --dump 1,120,150,220 --out output
//! anyconsole-headless --core ... --rom ... --script script.txt
//! anyconsole-headless --core ... --rom ... --option mgba_skip_bios=ON --frames 60
//! ```
//!
//! Script (`--script`), one action per line, `#` starts a comment:
//!
//! ```text
//! 120 press RIGHT UP      # press (adds to the ones already pressed)
//! 150 release RIGHT       # release
//! 160 release-all
//! 150 dump                # <output>/frame-000150.png
//! 150 dump right.png      # <output>/right.png
//! 150 expect ref.png      # compare with the reference (relative to the script)
//! 150 expect out:a.png    # ... or with an earlier dump (relative to the output)
//! 100 save-state s.state  # relative to the output folder
//! 200 load-state s.state
//! 250 save-sram
//! 0   option mgba_skip_bios=ON  # session option (the corehost's `option` command)
//! 300 end                 # run until frame 300 (or --frames)
//! ```
//!
//! An action's frame F means "after F frames have run": `dump 120` saves the
//! 120th frame; `press` at frame 120 applies from the 121st on. Actions on the
//! same frame run in the order they appear. `option` at frame 0 (and `--option`)
//! goes before `load`, so it already applies when the game loads; at any other
//! frame, the core sees the change on the following frame.
//!
//! Buttons: AnyConsole names (Android layout, see `buttons.rs`). On a GBA, the
//! console's A is `B` here and the console's B is `A`.
//!
//! Exit code: 0 all good, 1 some comparison failed, 2 error.

#[cfg(not(windows))]
fn main() {
    eprintln!("anyconsole-headless só roda no Windows");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match harness::run() {
        Ok(0) => std::process::ExitCode::SUCCESS,
        Ok(_) => std::process::ExitCode::from(1),
        Err(e) => {
            eprintln!("[headless] erro: {e}");
            std::process::ExitCode::from(2)
        }
    }
}

#[cfg(windows)]
mod harness {
    use std::ffi::OsStr;
    use std::fs::File;
    use std::io::{BufRead, BufReader, Write};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use anyconsole_ipc::frame::{FORMAT_XRGB8888, SharedFrames};
    use anyconsole_ipc::shm::{Event as FrameEvent, close_handle};
    use anyconsole_ipc::{Channel, PadState, now_ns};
    use anyconsole_winhost::spawn::CoreProcess;
    use anyconsole_winhost::{buttons, pixels, png, protocol};

    const USAGE: &str = "\
uso: anyconsole-headless --core <dll> --rom <arquivo> [opções]
  --corehost <exe>      corehost a usar (padrão: ao lado deste .exe)
  --frames <n>          total de frames (padrão: última ação, ou 60)
  --press <lista>       ex.: 120:A,180:-A,200:A+RIGHT,300:-*  (-* solta tudo)
  --dump <lista>        frames a salvar em PNG, ex.: 1,60,120
  --dump-every <k>      salva um frame a cada k
  --expect <f>:<png>    compara o frame f com a referência (repetível)
  --save-state <f>:<arquivo>, --load-state <f>:<arquivo>  (repetíveis)
  --option <chave>=<valor>  opção da sessão antes do load, ex.: mgba_skip_bios=ON (repetível)
  --script <arquivo>    roteiro de ações (ver o cabeçalho de headless.rs)
  --out <pasta>         onde gravar os PNGs (padrão: headless-out)
  --save-dir <pasta>    saves de bateria (padrão: <out>/saves)
  --system-dir <pasta>  BIOS (padrão: <out>/system)
  --max-size <LxA>      tamanho máximo do frame na shared memory (padrão: 1024x1024)
  --port <n>            porta do controle (padrão: 0)
  --timeout <s>         tempo máximo por comando (padrão: 60)
  -q                    menos log
online (rollback com outro aparelho; o jogo roda em tempo real, ignora --frames e o roteiro):
  --net-host <porta>    espera o outro aparelho nessa porta e começa a jogar (é o jogador 1)
  --net-join <end:porta>  conecta no host (é o jogador 2; ele começa o jogo)
  --net-game <id>       impressão digital do jogo (a mesma dos dois lados)
  --net-core <id>       identidade do core (padrão: a do outro lado)
  --net-seconds <n>     quanto tempo jogar (padrão: 30)
  --net-delay <n>, --net-window <n>   atraso de entrada e janela do rollback (padrão: 2 e 8)
  --net-tcp-only        pads só por TCP, como antes do protocolo 3 (pra comparar)
  O botão apertado muda sozinho a cada 0,3 s; o PNG do último frame vai em <out>/net-final.png.";

    #[derive(Debug)]
    enum Action {
        Press(u32),
        Release(u32),
        ReleaseAll,
        Dump(Option<PathBuf>),
        Expect(PathBuf),
        SaveState(PathBuf),
        LoadState(PathBuf),
        SaveSram,
        Option(String, String),
        End,
    }

    struct Event {
        frame: u64,
        action: Action,
    }

    struct Config {
        core: PathBuf,
        rom: PathBuf,
        corehost: PathBuf,
        frames: Option<u64>,
        events: Vec<Event>,
        out: PathBuf,
        save_dir: Option<PathBuf>,
        system_dir: Option<PathBuf>,
        max_size: (u32, u32),
        port: usize,
        timeout: Duration,
        quiet: bool,
        net_host: Option<u16>,
        net_join: Option<String>,
        net_core: Option<String>,
        net_game: String,
        net_seconds: u64,
        net_delay: u32,
        net_window: u32,
        net_tcp_only: bool,
    }

    fn parse_frame(s: &str) -> Result<u64, String> {
        s.trim().parse().map_err(|_| format!("frame inválido: {s}"))
    }

    /// `f:value`
    fn split_frame(s: &str) -> Result<(u64, &str), String> {
        let (f, v) = s.split_once(':').ok_or_else(|| format!("esperado <frame>:<valor>, veio {s}"))?;
        Ok((parse_frame(f)?, v))
    }

    fn parse_press_list(list: &str, events: &mut Vec<Event>) -> Result<(), String> {
        for item in list.split(',').filter(|s| !s.trim().is_empty()) {
            let (frame, what) = split_frame(item.trim())?;
            let action = match what.trim() {
                "-*" | "NONE" | "none" => Action::ReleaseAll,
                w => match w.strip_prefix('-') {
                    Some(names) => Action::Release(buttons::mask(names)?),
                    None => Action::Press(buttons::mask(w)?),
                },
            };
            events.push(Event { frame, action });
        }
        Ok(())
    }

    /// `key=value` of an option.
    fn parse_option(s: &str) -> Result<Action, String> {
        match s.split_once('=') {
            Some((k, v)) if !k.trim().is_empty() && !v.trim().is_empty() && !k.trim().contains(' ') => {
                Ok(Action::Option(k.trim().to_owned(), v.trim().to_owned()))
            }
            _ => Err(format!("opção inválida (esperado chave=valor): {s}")),
        }
    }

    fn resolve(base: &Path, p: &str) -> PathBuf {
        let p = Path::new(p);
        if p.is_absolute() { p.to_path_buf() } else { base.join(p) }
    }

    fn parse_script(path: &Path, events: &mut Vec<Event>) -> Result<(), String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let path = std::path::absolute(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let base = path.parent().unwrap_or(Path::new("."));
        for (n, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |m: String| format!("{}:{}: {m}", path.display(), n + 1);
            let (frame, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let frame = parse_frame(frame).map_err(err)?;
            let rest = rest.trim_start();
            let (verb, arg) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let arg = arg.trim();
            let need = |what: &str| if arg.is_empty() { Err(err(format!("{verb}: falta {what}"))) } else { Ok(arg) };
            let action = match verb {
                "press" => Action::Press(buttons::mask(need("botões")?).map_err(err)?),
                "release" => Action::Release(buttons::mask(need("botões")?).map_err(err)?),
                "release-all" => Action::ReleaseAll,
                "dump" => Action::Dump((!arg.is_empty()).then(|| PathBuf::from(arg))),
                // A relative path left over here is resolved against the output folder in run().
                "expect" => Action::Expect(match need("a referência")?.strip_prefix("out:") {
                    Some(p) => PathBuf::from(p),
                    None => resolve(base, arg),
                }),
                "save-state" => Action::SaveState(PathBuf::from(need("o arquivo")?)),
                "load-state" => Action::LoadState(PathBuf::from(need("o arquivo")?)),
                "save-sram" => Action::SaveSram,
                "option" => parse_option(need("chave=valor")?).map_err(err)?,
                "end" => Action::End,
                v => return Err(err(format!("ação desconhecida: {v}"))),
            };
            events.push(Event { frame, action });
        }
        Ok(())
    }

    fn parse_args() -> Result<Config, String> {
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
        let mut cfg = Config {
            core: PathBuf::new(),
            rom: PathBuf::new(),
            corehost: exe_dir.join("anyconsole-corehost.exe"),
            frames: None,
            events: Vec::new(),
            out: PathBuf::from("headless-out"),
            save_dir: None,
            system_dir: None,
            max_size: (1024, 1024),
            port: 0,
            timeout: Duration::from_secs(60),
            quiet: false,
            net_host: None,
            net_join: None,
            net_core: None,
            net_game: String::new(),
            net_seconds: 30,
            net_delay: 2,
            net_window: 8,
            net_tcp_only: false,
        };
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} sem valor\n{USAGE}"));
            match arg.as_str() {
                "--core" => cfg.core = PathBuf::from(value()?),
                "--rom" => cfg.rom = PathBuf::from(value()?),
                "--corehost" => cfg.corehost = PathBuf::from(value()?),
                "--frames" => cfg.frames = Some(parse_frame(&value()?)?),
                "--press" => parse_press_list(&value()?, &mut cfg.events)?,
                "--dump" => {
                    for f in value()?.split(',').filter(|s| !s.trim().is_empty()) {
                        cfg.events.push(Event { frame: parse_frame(f)?, action: Action::Dump(None) });
                    }
                }
                "--dump-every" => {
                    let k = parse_frame(&value()?)?.max(1);
                    // Expanded later, once the total number of frames is known.
                    cfg.events.push(Event { frame: k, action: Action::Dump(Some(PathBuf::from(format!("*every*{k}")))) });
                }
                "--expect" => {
                    let v = value()?;
                    let (f, p) = split_frame(&v)?;
                    cfg.events.push(Event { frame: f, action: Action::Expect(resolve(&cwd, p)) });
                }
                "--save-state" | "--load-state" => {
                    let v = value()?;
                    let (f, p) = split_frame(&v)?;
                    let p = resolve(&cwd, p);
                    let action = if arg == "--save-state" { Action::SaveState(p) } else { Action::LoadState(p) };
                    cfg.events.push(Event { frame: f, action });
                }
                "--option" => cfg.events.push(Event { frame: 0, action: parse_option(&value()?)? }),
                "--script" => parse_script(Path::new(&value()?), &mut cfg.events)?,
                "--out" => cfg.out = PathBuf::from(value()?),
                "--save-dir" => cfg.save_dir = Some(PathBuf::from(value()?)),
                "--system-dir" => cfg.system_dir = Some(PathBuf::from(value()?)),
                "--max-size" => {
                    let v = value()?;
                    let (w, h) = v.split_once(['x', 'X']).ok_or_else(|| format!("--max-size inválido: {v}"))?;
                    cfg.max_size = (
                        w.parse().map_err(|_| format!("--max-size inválido: {v}"))?,
                        h.parse().map_err(|_| format!("--max-size inválido: {v}"))?,
                    );
                }
                "--port" => cfg.port = value()?.parse().map_err(|_| "--port inválido".to_string())?,
                "--timeout" => {
                    cfg.timeout = Duration::from_secs(value()?.parse().map_err(|_| "--timeout inválido".to_string())?)
                }
                "-q" | "--quiet" => cfg.quiet = true,
                "--net-host" => cfg.net_host = Some(value()?.parse().map_err(|_| "--net-host inválido".to_string())?),
                "--net-join" => cfg.net_join = Some(value()?),
                "--net-core" => cfg.net_core = Some(value()?),
                "--net-game" => cfg.net_game = value()?,
                "--net-seconds" => cfg.net_seconds = value()?.parse().map_err(|_| "--net-seconds inválido".to_string())?,
                "--net-delay" => cfg.net_delay = value()?.parse().map_err(|_| "--net-delay inválido".to_string())?,
                "--net-window" => cfg.net_window = value()?.parse().map_err(|_| "--net-window inválido".to_string())?,
                "--net-tcp-only" => cfg.net_tcp_only = true,
                "-h" | "--help" => return Err(USAGE.into()),
                other => return Err(format!("argumento desconhecido: {other}\n{USAGE}")),
            }
        }
        if cfg.core.as_os_str().is_empty() || cfg.rom.as_os_str().is_empty() {
            return Err(format!("faltam --core e/ou --rom\n{USAGE}"));
        }
        if cfg.port >= anyconsole_ipc::PORTS {
            return Err(format!("--port vai de 0 a {}", anyconsole_ipc::PORTS - 1));
        }
        if cfg.net_host.is_some() && cfg.net_join.is_some() {
            return Err("--net-host e --net-join são alternativos".into());
        }
        if (cfg.net_host.is_some() || cfg.net_join.is_some()) && cfg.net_game.is_empty() {
            return Err(format!("online precisa de --net-game\n{USAGE}"));
        }
        Ok(cfg)
    }

    /// The running corehost, with its stdin and the lines from its stdout.
    struct Core {
        /// In the Job Object: if the harness crashes, the corehost goes down with it.
        process: CoreProcess,
        stdin: File,
        lines: Receiver<String>,
        timeout: Duration,
        quiet: bool,
        /// Signaled by the core for every published frame (`--frame-event`).
        frame_event: FrameEvent,
    }

    impl Core {
        /// Sends a command and waits for the reply. `err ...` becomes Err.
        fn cmd(&mut self, line: &str) -> Result<String, String> {
            if !self.quiet {
                eprintln!("[headless] > {line}");
            }
            writeln!(self.stdin, "{line}").and_then(|_| self.stdin.flush()).map_err(|e| format!("corehost fechou o stdin: {e}"))?;
            let reply = match self.lines.recv_timeout(self.timeout) {
                Ok(r) => r,
                Err(mpsc::RecvTimeoutError::Timeout) => return Err(format!("corehost não respondeu a '{line}' em {:?}", self.timeout)),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(format!("corehost morreu durante '{line}'")),
            };
            if !self.quiet {
                eprintln!("[headless] < {reply}");
            }
            match protocol::parse_reply(&reply) {
                Ok(_) => Ok(reply),
                Err(e) => Err(format!("'{line}': {}", e.english())),
            }
        }
    }

    fn spawn(cfg: &Config, channel: &Channel, frames: &SharedFrames, save_dir: &Path, system_dir: &Path) -> Result<Core, String> {
        // Handles are inheritable only during the spawn: the child inherits them,
        // and the shell closes its copies right after.
        let input = channel.share_read_only(true).ok_or("não consegui duplicar o handle do input")?;
        let Some(frame) = frames.share(true) else {
            close_handle(input);
            return Err("não consegui duplicar o handle dos frames".into());
        };
        let frame_event = FrameEvent::create().ok_or("não consegui criar o evento de frame")?;
        let Some(event) = frame_event.share(true) else {
            close_handle(input);
            close_handle(frame);
            return Err("não consegui duplicar o evento de frame".into());
        };
        // The corehost inherits only these three handles (and the pipes): see `spawn.rs`.
        let (input_s, frame_s, event_s) = (input.to_string(), frame.to_string(), event.to_string());
        let args: [&OsStr; 13] = [
            "--core".as_ref(),
            cfg.core.as_os_str(),
            "--input-handle".as_ref(),
            input_s.as_ref(),
            "--frame-handle".as_ref(),
            frame_s.as_ref(),
            "--frame-event".as_ref(),
            event_s.as_ref(),
            "--save-dir".as_ref(),
            save_dir.as_os_str(),
            "--system-dir".as_ref(),
            system_dir.as_os_str(),
            "--no-audio".as_ref(),
        ];
        let spawned = CoreProcess::spawn(&cfg.corehost, &args, &[input, frame, event]);
        close_handle(input);
        close_handle(frame);
        close_handle(event);
        let mut process = spawned.map_err(|e| format!("{}: {e}", cfg.corehost.display()))?;
        let stdin = process.stdin.take().ok_or("sem stdin do corehost")?;
        let stdout = process.stdout.take().ok_or("sem stdout do corehost")?;
        // The core's log (stderr) has to be read, otherwise the pipe fills up and the core blocks.
        let stderr = process.stderr.take().ok_or("sem stderr do corehost")?;
        let quiet = cfg.quiet;
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if !quiet {
                    eprintln!("{line}");
                }
            }
        });
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Core { process, stdin, lines, timeout: cfg.timeout, quiet: cfg.quiet, frame_event })
    }

    /// `step <n>`, checking the new-frame notice: if the region got a frame,
    /// the event must be signaled (the real shell sleeps on it).
    fn step(core: &mut Core, frames: &mut SharedFrames, n: u64) -> Result<String, String> {
        let published = |frames: &mut SharedFrames| frames.reader().map_or(0, |r| r.published());
        let before = published(frames);
        let reply = core.cmd(&format!("step {n}"))?;
        let signaled = core.frame_event.wait(0);
        if published(frames) > before && !signaled {
            return Err(format!("o core publicou frames no 'step {n}' sem sinalizar o evento de frame"));
        }
        Ok(reply)
    }

    /// The region's current frame, as RGB, checking that it is the expected frame.
    fn grab(frames: &mut SharedFrames, expected: u64) -> Result<png::Image, String> {
        let mut reader = frames.reader().ok_or("região de frames inválida")?;
        let f = reader.latest().ok_or("o core ainda não publicou nenhum frame")?;
        if f.format != FORMAT_XRGB8888 {
            return Err(format!("formato de pixel inesperado: {}", f.format));
        }
        if f.frame != expected {
            eprintln!("[headless] aviso: pedi o frame {expected}, a região tem o {} (o core repetiu frame?)", f.frame);
        }
        Ok(png::Image {
            width: f.width,
            height: f.height,
            rgb: pixels::xrgb_to_rgb(f.data, f.width as usize, f.height as usize, f.pitch),
        })
    }

    /// Compares pixel by pixel. Returns a description of the difference, if any.
    fn compare(actual: &png::Image, reference: &png::Image) -> Option<String> {
        if (actual.width, actual.height) != (reference.width, reference.height) {
            return Some(format!(
                "tamanho {}x{}, referência {}x{}",
                actual.width, actual.height, reference.width, reference.height
            ));
        }
        let w = actual.width as usize;
        let diffs: Vec<usize> = actual
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .zip(reference.rgb.as_chunks::<3>().0)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect();
        let first = *diffs.first()?;
        let (x, y) = (first % w, first / w);
        let a = &actual.rgb[first * 3..first * 3 + 3];
        let b = &reference.rgb[first * 3..first * 3 + 3];
        Some(format!("{} pixels diferentes; primeiro em ({x},{y}): {a:?} vs {b:?} na referência", diffs.len()))
    }

    fn write_png(path: &Path, img: &png::Image) -> Result<(), String> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, png::encode_rgb(img.width, img.height, &img.rgb)).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn run() -> Result<u32, String> {
        let mut cfg = parse_args()?;

        // Total number of frames and expansion of --dump-every.
        let last = cfg.events.iter().map(|e| e.frame).max().unwrap_or(0);
        let total = cfg.frames.unwrap_or(if last > 0 { last } else { 60 });
        let mut events = Vec::new();
        for ev in std::mem::take(&mut cfg.events) {
            match &ev.action {
                Action::Dump(Some(p)) if p.to_string_lossy().starts_with("*every*") => {
                    let k = ev.frame;
                    events.extend((1..=total / k).map(|i| Event { frame: i * k, action: Action::Dump(None) }));
                }
                _ => events.push(ev),
            }
        }
        events.sort_by_key(|e| e.frame); // stable: same order within the frame
        if let Some(e) = events.iter().find(|e| e.frame > total) {
            return Err(format!("ação no frame {} passa do total ({total})", e.frame));
        }

        std::fs::create_dir_all(&cfg.out).map_err(|e| format!("{}: {e}", cfg.out.display()))?;
        let save_dir = cfg.save_dir.clone().unwrap_or_else(|| cfg.out.join("saves"));
        let system_dir = cfg.system_dir.clone().unwrap_or_else(|| cfg.out.join("system"));
        let rom = std::path::absolute(&cfg.rom).map_err(|e| e.to_string())?;

        let channel = Channel::create().ok_or("não consegui criar o canal de input")?;
        let mut frames =
            SharedFrames::create(cfg.max_size.0, cfg.max_size.1).ok_or("não consegui criar a região de frames")?;
        let mut core = spawn(&cfg, &channel, &frames, &save_dir, &system_dir)?;

        // Frame 0 options go before load: they already apply when the game loads.
        let (early, events): (Vec<Event>, Vec<Event>) =
            events.into_iter().partition(|e| e.frame == 0 && matches!(e.action, Action::Option(..)));
        for ev in &early {
            if let Action::Option(key, value) = &ev.action {
                core.cmd(&format!("option {key} {value}"))?;
                println!("option: {key}={value}");
            }
        }
        let info = core.cmd(&format!("load {}", rom.display()))?;
        let (max_w, max_h) = (
            protocol::field(&info, "max_width").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0),
            protocol::field(&info, "max_height").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0),
        );
        if max_w > cfg.max_size.0 || max_h > cfg.max_size.1 {
            eprintln!("[headless] aviso: o core pode mandar frames de até {max_w}x{max_h}; aumente --max-size");
        }

        let mut held = 0u32;
        let mut current = 0u64;
        let mut failures = 0u32;
        let write_pad = |held: u32| {
            channel.write(cfg.port, &PadState { time_ns: now_ns(), buttons: held, axes: [0.0; 6], ..Default::default() });
        };
        write_pad(0);

        if cfg.net_host.is_some() || cfg.net_join.is_some() {
            return netplay(&cfg, &mut core, &mut frames, &channel);
        }

        for ev in &events {
            if ev.frame > current {
                let reply = step(&mut core, &mut frames, ev.frame - current)?;
                current = ev.frame;
                if protocol::field(&reply, "frame") != Some(&current.to_string()) {
                    return Err(format!("o corehost respondeu '{reply}', esperado frame={current}"));
                }
            }
            match &ev.action {
                Action::Press(m) => {
                    held |= m;
                    write_pad(held);
                    log(&cfg, &format!("frame {current}: botões {}", buttons::names(held)));
                }
                Action::Release(m) => {
                    held &= !m;
                    write_pad(held);
                    log(&cfg, &format!("frame {current}: botões {}", buttons::names(held)));
                }
                Action::ReleaseAll => {
                    held = 0;
                    write_pad(held);
                    log(&cfg, &format!("frame {current}: botões -"));
                }
                Action::Dump(name) => {
                    let img = grab(&mut frames, current)?;
                    let path = cfg.out.join(name.clone().unwrap_or_else(|| PathBuf::from(format!("frame-{current:06}.png"))));
                    write_png(&path, &img)?;
                    println!("dump frame {current}: {} ({}x{})", path.display(), img.width, img.height);
                }
                Action::Expect(reference) => {
                    let reference = &cfg.out.join(reference);
                    let img = grab(&mut frames, current)?;
                    let bytes = std::fs::read(reference).map_err(|e| format!("{}: {e}", reference.display()))?;
                    let want = png::decode(&bytes).map_err(|e| format!("{}: {e}", reference.display()))?;
                    match compare(&img, &want) {
                        None => println!("expect frame {current}: ok ({})", reference.display()),
                        Some(diff) => {
                            failures += 1;
                            let actual = cfg.out.join(format!("mismatch-{current:06}.png"));
                            write_png(&actual, &img)?;
                            println!(
                                "expect frame {current}: FALHOU ({}): {diff}; frame salvo em {}",
                                reference.display(),
                                actual.display()
                            );
                        }
                    }
                }
                Action::SaveState(path) => {
                    let path = &std::path::absolute(cfg.out.join(path)).map_err(|e| e.to_string())?;
                    let reply = core.cmd(&format!("save-state {}", path.display()))?;
                    println!("save-state frame {current}: {} ({})", path.display(), reply.trim_start_matches("ok").trim());
                }
                Action::LoadState(path) => {
                    let path = &std::path::absolute(cfg.out.join(path)).map_err(|e| e.to_string())?;
                    core.cmd(&format!("load-state {}", path.display()))?;
                    println!("load-state frame {current}: {}", path.display());
                }
                Action::SaveSram => {
                    let reply = core.cmd("save-sram")?;
                    println!("save-sram frame {current}: {reply}");
                }
                Action::Option(key, value) => {
                    core.cmd(&format!("option {key} {value}"))?;
                    println!("option frame {current}: {key}={value}");
                }
                Action::End => {}
            }
        }
        if total > current {
            step(&mut core, &mut frames, total - current)?;
        }
        core.cmd("quit")?;
        let code = core.process.wait().map_err(|e| e.to_string())?;
        if code != 0 {
            return Err(format!("corehost saiu com o código {code}"));
        }
        println!("{total} frames rodados; {failures} comparação(ões) falharam");
        Ok(failures)
    }

    /// Plays online with another AnyConsole (a phone, or another PC): the game runs in real
    /// time, the cores trade pads through the corehost's `net-*` commands and this side
    /// carries them over TCP (`netlink.rs`). The button pressed changes by itself.
    fn netplay(cfg: &Config, core: &mut Core, frames: &mut SharedFrames, channel: &Channel) -> Result<u32, String> {
        use anyconsole_winhost::netlink::{self, Message};
        use anyconsole_winhost::padlink::{self, Pads};
        use std::net::{TcpListener, TcpStream};
        use std::time::Instant;

        core.cmd("resume")?;
        core.quiet = true; // a command every few milliseconds from here on

        let (stream, mut pads) = if let Some(port) = cfg.net_host {
            let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("porta {port}: {e}"))?;
            let pads = if cfg.net_tcp_only { Pads::tcp_only() } else { Pads::host(port) };
            println!("esperando o outro aparelho na porta {port}...");
            (listener.accept().map_err(|e| e.to_string())?.0, pads)
        } else {
            let addr = cfg.net_join.as_deref().unwrap_or_default();
            println!("conectando em {addr}...");
            let s = TcpStream::connect(addr).map_err(|e| format!("{addr}: {e}"))?;
            let pads = match s.peer_addr() {
                Ok(peer) if !cfg.net_tcp_only => Pads::guest(peer),
                _ => Pads::tcp_only(),
            };
            (s, pads)
        };
        println!("pads por {}", if pads.has_udp() { "UDP e TCP" } else { "TCP só" });
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel::<Result<Message, String>>();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            loop {
                let m = netlink::read(&mut reader).map_err(|e| e.to_string());
                let failed = m.is_err();
                if tx.send(m).is_err() || failed {
                    break;
                }
            }
        });
        let send = |writer: &mut TcpStream, m: &Message| netlink::write(writer, m).map_err(|e| format!("conexão: {e}"));

        // Who is on the other side. A phone sends first and then reads; with `--net-core` this
        // side can do the same (two harnesses on one PC: one of them has to speak first).
        let mut sent_hello = false;
        if let Some(core_id) = &cfg.net_core {
            send(&mut writer, &Message::Hello { protocol: netlink::PROTOCOL, core: core_id.clone(), game: cfg.net_game.clone(), name: "PC".into() })?;
            // Each Hello is followed by the core's options; the harness sends none (nothing to compare).
            send(&mut writer, &Message::Options { options: Vec::new() })?;
            sent_hello = true;
        }
        let hello = match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(m @ Message::Hello { .. })) => m,
            Ok(Ok(other)) => return Err(format!("esperava o Hello, veio {other:?}")),
            Ok(Err(e)) => return Err(format!("o outro lado fechou: {e}")),
            Err(_) => return Err("o outro lado não se apresentou em 10 s".into()),
        };
        let Message::Hello { protocol, core: peer_core, game: peer_game, name } = hello else { unreachable!() };
        println!("outro aparelho: {name} (protocolo {protocol}, core {peer_core}, jogo {peer_game})");
        if peer_game != cfg.net_game {
            println!("aviso: o jogo do outro lado é outro; ele deve recusar");
        }
        if !sent_hello {
            send(&mut writer, &Message::Hello { protocol: netlink::PROTOCOL, core: peer_core, game: cfg.net_game.clone(), name: "PC".into() })?;
            send(&mut writer, &Message::Options { options: Vec::new() })?;
        }

        let state_file = std::path::absolute(cfg.out.join("net-state.bin")).map_err(|e| e.to_string())?;
        let buttons_cycle: Vec<u32> = ["RIGHT", "B", "LEFT", "A", "UP", "DOWN"].iter().map(|n| buttons::mask(n).unwrap_or(0)).collect();
        let write_pad = |held: u32| {
            channel.write(0, &PadState { time_ns: now_ns(), buttons: held, axes: [0.0; 6], ..Default::default() });
        };

        let start = Instant::now();
        let mut playing = false;
        let mut started = false;
        let (mut lines_in, mut lines_out, mut pings) = (0u32, 0u32, 0i32);
        // Pushes to the core that came first by UDP, and by TCP (UDP lost or blocked).
        let (mut by_udp, mut by_tcp) = (0u32, 0u32);
        let mut desync: Option<String> = None;
        let mut rtt_ms = None;
        let mut next_ping = Instant::now();
        let mut next_report = Instant::now() + Duration::from_secs(5);
        let mut last_button = usize::MAX;
        let mut closed = false;

        'play: while start.elapsed() < Duration::from_secs(cfg.net_seconds) {
            // What came from the other side.
            loop {
                match rx.try_recv() {
                    Ok(Ok(Message::Ping { n, t })) => send(&mut writer, &Message::Pong { n, t })?,
                    Ok(Ok(Message::Pong { t, .. })) => {
                        rtt_ms = Some(((start.elapsed().as_nanos() as i64 - t) / 1_000_000).max(0));
                    }
                    Ok(Ok(Message::Hello { .. })) => {}
                    Ok(Ok(Message::Options { options })) => println!("o outro lado mandou {} opções do core", options.len()),
                    Ok(Ok(Message::Begin { players, input_delay, window, token, state })) => {
                        if playing {
                            continue;
                        }
                        std::fs::write(&state_file, &state).map_err(|e| format!("{}: {e}", state_file.display()))?;
                        let reply = core.cmd(&format!(
                            "net-start {players} 1 {input_delay} {window} guest {}",
                            state_file.display()
                        ));
                        match reply {
                            Ok(_) => {
                                pads.start(token);
                                playing = true;
                                println!("jogando como jogador 2 (estado de {} bytes, atraso {input_delay}, janela {window})", state.len());
                            }
                            Err(e) => {
                                println!("não consegui entrar: {e}");
                                send(&mut writer, &Message::End)?;
                            }
                        }
                    }
                    Ok(Ok(Message::Lines { first, text })) => {
                        if playing {
                            lines_in += 1;
                            let fresh = pads.from_tcp(first, &text);
                            if !fresh.is_empty() {
                                by_tcp += 1;
                                core.cmd(&format!("net-push {}", fresh.trim_end().replace('\n', ";")))?;
                            }
                        }
                    }
                    Ok(Ok(Message::End)) => {
                        if playing {
                            core.cmd("net-stop")?;
                            playing = false;
                            println!("o outro lado parou de jogar");
                        }
                    }
                    Ok(Err(e)) => {
                        println!("conexão encerrada: {e}");
                        closed = true;
                        break 'play;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        closed = true;
                        break 'play;
                    }
                }
            }

            // Listening side: starts the game together once the other one has introduced itself.
            if cfg.net_host.is_some() && !playing && !started {
                started = true;
                core.cmd(&format!("net-start 2 0 {} {} host {}", cfg.net_delay, cfg.net_window, state_file.display()))?;
                let state = std::fs::read(&state_file).map_err(|e| format!("{}: {e}", state_file.display()))?;
                println!("começando como jogador 1 (estado de {} bytes)", state.len());
                let token = padlink::new_token();
                pads.start(token);
                playing = true;
                send(
                    &mut writer,
                    &Message::Begin { players: 2, input_delay: cfg.net_delay as i32, window: cfg.net_window as i32, token, state },
                )?;
            }

            if playing {
                // What UDP brought ahead of TCP.
                let fresh = pads.poll().unwrap_or_default();
                if !fresh.is_empty() {
                    by_udp += 1;
                    core.cmd(&format!("net-push {}", fresh.trim_end().replace('\n', ";")))?;
                }
                let reply = core.cmd("net-pull")?;
                let text = reply.strip_prefix("ok").unwrap_or("").trim();
                if !text.is_empty() {
                    let mut wire = Vec::new();
                    for line in text.split(';').filter(|l| !l.is_empty()) {
                        if line.starts_with("D ") {
                            if desync.is_none() {
                                println!("DESSINCRONIA: {line}");
                            }
                            desync.get_or_insert_with(|| line.to_owned());
                        } else {
                            wire.push(line.to_owned());
                        }
                    }
                    if !wire.is_empty() {
                        lines_out += 1;
                        let (first, text) = pads.send(&wire);
                        send(&mut writer, &Message::Lines { first, text })?;
                    }
                }
            }

            let slot = (start.elapsed().as_millis() / 300) as usize % buttons_cycle.len();
            if slot != last_button {
                last_button = slot;
                write_pad(buttons_cycle[slot]);
            }
            if Instant::now() >= next_ping {
                next_ping += Duration::from_secs(1);
                pings += 1;
                send(&mut writer, &Message::Ping { n: pings, t: start.elapsed().as_nanos() as i64 })?;
            }
            if Instant::now() >= next_report {
                next_report += Duration::from_secs(5);
                let status = core.cmd("status")?;
                println!(
                    "{:>3} s: {status}; pads enviados {lines_out}, recebidos {lines_in} (chegaram antes por UDP {by_udp}, por TCP {by_tcp}; datagramas {}), ping {} ms",
                    start.elapsed().as_secs(),
                    pads.received,
                    rtt_ms.map_or("?".to_string(), |v| v.to_string())
                );
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        write_pad(0);
        let status = core.cmd("status")?;
        let frame = protocol::field(&status, "frame").and_then(|f| f.parse::<u64>().ok()).unwrap_or(0);
        if let Ok(img) = grab(frames, frame) {
            let path = cfg.out.join("net-final.png");
            write_png(&path, &img)?;
            println!("último frame ({frame}): {}", path.display());
        }
        if playing && !closed {
            let _ = send(&mut writer, &Message::End);
        }
        core.cmd("quit")?;
        let code = core.process.wait().map_err(|e| e.to_string())?;
        if code != 0 {
            return Err(format!("corehost saiu com o código {code}"));
        }
        println!(
            "{frame} frames; pads enviados {lines_out}, recebidos {lines_in} (antes por UDP {by_udp}, por TCP {by_tcp}); {}",
            desync.as_deref().unwrap_or("sem dessincronia")
        );
        Ok(u32::from(desync.is_some()))
    }

    fn log(cfg: &Config, msg: &str) {
        if !cfg.quiet {
            eprintln!("[headless] {msg}");
        }
    }
}
