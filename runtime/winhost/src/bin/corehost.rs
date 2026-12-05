// SPDX-License-Identifier: MIT
//! `anyconsole-corehost.exe`: processo de core do AnyConsole no Windows.
//! Protocolo e argumentos: `anyconsole_winhost::protocol`.

#[cfg(not(windows))]
fn main() {
    eprintln!("anyconsole-corehost só roda no Windows");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match windows_main::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[corehost] erro: {e}");
            std::process::ExitCode::from(2)
        }
    }
}

#[cfg(windows)]
mod windows_main {
    use std::io::{BufRead, Write};
    use std::path::PathBuf;

    use anyconsole_winhost::protocol::{self, Command};
    use anyconsole_winhost::session::{self, Options};

    const USAGE: &str = "uso: anyconsole-corehost --core <dll> [--input-handle <n>] [--frame-handle <n>] \
                         [--save-dir <pasta>] [--system-dir <pasta>] [--no-audio]\n       \
                         anyconsole-corehost --audio-probe";

    pub fn run() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let mut opts = Options {
            core: PathBuf::new(),
            input_handle: None,
            frame_handle: None,
            save_dir: PathBuf::from("saves"),
            system_dir: PathBuf::from("system"),
            audio: true,
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} sem valor\n{USAGE}"));
            match arg.as_str() {
                "--core" => opts.core = PathBuf::from(value()?),
                "--input-handle" => opts.input_handle = Some(protocol::parse_handle(&value()?)?),
                "--frame-handle" => opts.frame_handle = Some(protocol::parse_handle(&value()?)?),
                "--save-dir" => opts.save_dir = PathBuf::from(value()?),
                "--system-dir" => opts.system_dir = PathBuf::from(value()?),
                "--no-audio" => opts.audio = false,
                "--audio-probe" => {
                    println!("{}", anyconsole_winhost::audio::probe()?);
                    return Ok(());
                }
                "-h" | "--help" => {
                    println!("{USAGE}");
                    return Ok(());
                }
                other => return Err(format!("argumento desconhecido: {other}\n{USAGE}")),
            }
        }
        if opts.core.as_os_str().is_empty() {
            return Err(format!("falta --core\n{USAGE}"));
        }

        // Timer do processo em 1 ms: o ritmo sem áudio e a espera da fila de
        // áudio usam sleep curto (o padrão do Windows é ~15,6 ms).
        // SAFETY: sem ponteiros; pareado com timeEndPeriod no fim.
        unsafe { anyconsole_winhost::win::timeBeginPeriod(1) };
        let result = serve(&opts);
        unsafe { anyconsole_winhost::win::timeEndPeriod(1) };
        result
    }

    fn serve(opts: &Options) -> Result<(), String> {
        let emu = session::start(opts)?;
        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        let mut quit = false;
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let reply = match protocol::parse(&line) {
                Ok(cmd) => {
                    quit = cmd == Command::Quit;
                    session::handle(cmd)
                }
                Err(e) => format!("err {e}"),
            };
            if writeln!(stdout, "{reply}").and_then(|_| stdout.flush()).is_err() {
                break; // shell sumiu
            }
            if quit {
                break;
            }
        }
        if !quit {
            // stdin fechou sem quit: o shell morreu ou desistiu. Salva e sai.
            session::shutdown();
        }
        let _ = emu.join();
        Ok(())
    }
}
