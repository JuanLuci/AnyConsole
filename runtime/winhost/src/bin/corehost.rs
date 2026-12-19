// SPDX-License-Identifier: MPL-2.0
//! `anyconsole-corehost.exe`: AnyConsole's core process on Windows.
//! Protocol and arguments: `anyconsole_winhost::protocol`.

#[cfg(not(windows))]
fn main() {
    eprintln!("anyconsole-corehost only runs on Windows");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match windows_main::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[corehost] error: {e}");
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

    const USAGE: &str = "usage: anyconsole-corehost --core <dll> [--input-handle <n>] [--frame-handle <n>] \
                         [--frame-event <n>] [--save-dir <folder>] [--system-dir <folder>] [--no-audio]\n       \
                         anyconsole-corehost --audio-probe";

    pub fn run() -> Result<(), String> {
        let mut args = std::env::args().skip(1);
        let mut opts = Options {
            core: PathBuf::new(),
            input_handle: None,
            frame_handle: None,
            frame_event: None,
            save_dir: PathBuf::from("saves"),
            system_dir: PathBuf::from("system"),
            audio: true,
        };
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} without a value\n{USAGE}"));
            match arg.as_str() {
                "--core" => opts.core = PathBuf::from(value()?),
                "--input-handle" => opts.input_handle = Some(protocol::parse_handle(&value()?)?),
                "--frame-handle" => opts.frame_handle = Some(protocol::parse_handle(&value()?)?),
                "--frame-event" => opts.frame_event = Some(protocol::parse_handle(&value()?)?),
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
                other => return Err(format!("unknown argument: {other}\n{USAGE}")),
            }
        }
        if opts.core.as_os_str().is_empty() {
            return Err(format!("missing --core\n{USAGE}"));
        }

        // Process timer at 1 ms: pacing without audio and the audio queue wait
        // use short sleeps (the Windows default is ~15.6 ms).
        // SAFETY: no pointers; paired with timeEndPeriod at the end.
        unsafe { anyconsole_winhost::win::timeBeginPeriod(1) };
        let result = serve(&opts);
        unsafe { anyconsole_winhost::win::timeEndPeriod(1) };
        result
    }

    /// stdout is the control channel, but some cores write to it (Stella
    /// prints "File open/read error" with printf), and one such line in the
    /// middle scrambles the protocol. Keeps the original handle just for the
    /// replies and points the process's stdout at stderr before loading
    /// the core: Rust std's (which queries GetStdHandle on every write) and
    /// fd 1 of the CRTs already loaded (the ucrt, which is ours and that of
    /// cores built with MSVC, and msvcrt.dll for those built with
    /// MinGW). A CRT loaded later, along with the core, starts out with
    /// stdout already swapped.
    fn take_protocol_stdout() -> std::fs::File {
        use std::os::windows::io::{AsRawHandle, FromRawHandle};
        type Handle = *mut core::ffi::c_void;
        unsafe extern "system" {
            fn GetCurrentProcess() -> Handle;
            fn DuplicateHandle(sp: Handle, s: Handle, tp: Handle, t: *mut Handle, access: u32, inherit: i32, opts: u32) -> i32;
            fn SetStdHandle(which: u32, handle: *mut core::ffi::c_void) -> i32;
            fn GetModuleHandleA(name: *const u8) -> *mut core::ffi::c_void;
            fn GetProcAddress(module: *mut core::ffi::c_void, name: *const u8) -> *mut core::ffi::c_void;
        }
        unsafe extern "C" {
            fn _dup2(from: i32, to: i32) -> i32;
        }
        const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
        const DUPLICATE_SAME_ACCESS: u32 = 2;
        let original = std::io::stdout().as_raw_handle();
        let stderr = std::io::stderr().as_raw_handle();
        // SAFETY: the process's own handles. The File keeps a copy: the
        // _dup2 below closes the handle that was on fd 1, which is the original.
        unsafe {
            let process = GetCurrentProcess();
            let mut own: Handle = core::ptr::null_mut();
            if DuplicateHandle(process, original, process, &mut own, 0, 0, DUPLICATE_SAME_ACCESS) == 0 {
                // Without a copy, stdout can't be swapped without losing the channel.
                return std::fs::File::from_raw_handle(original);
            }
            SetStdHandle(STD_OUTPUT_HANDLE, stderr);
            _dup2(2, 1);
            let msvcrt = GetModuleHandleA(c"msvcrt.dll".as_ptr().cast());
            if !msvcrt.is_null() {
                let dup2 = GetProcAddress(msvcrt, c"_dup2".as_ptr().cast());
                if !dup2.is_null() {
                    let dup2: unsafe extern "C" fn(i32, i32) -> i32 = core::mem::transmute(dup2);
                    dup2(2, 1);
                }
            }
            std::fs::File::from_raw_handle(own)
        }
    }

    fn serve(opts: &Options) -> Result<(), String> {
        let mut stdout = std::io::LineWriter::new(take_protocol_stdout());
        let emu = session::start(opts)?;
        let stdin = std::io::stdin();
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
                Err(e) => protocol::Error::other(e).reply(),
            };
            if writeln!(stdout, "{reply}").and_then(|_| stdout.flush()).is_err() {
                break; // shell is gone
            }
            if quit {
                break;
            }
        }
        if !quit {
            // stdin closed without quit: the shell died or gave up. Save and exit.
            session::shutdown();
        }
        let _ = emu.join();
        Ok(())
    }
}
