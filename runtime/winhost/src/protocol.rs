// SPDX-License-Identifier: MPL-2.0
//! Control protocol between the shell and `anyconsole-corehost.exe`.
//!
//! # Process
//!
//! The shell creates the input channel ([`anyconsole_ipc::Channel`]) and the
//! frame region ([`anyconsole_ipc::frame::SharedFrames`]), duplicates the handles
//! as inheritable and starts the corehost:
//!
//! ```text
//! anyconsole-corehost.exe --core <dll> [--input-handle <n>] [--frame-handle <n>]
//!                         [--frame-event <n>] [--save-dir <dir>] [--system-dir <dir>]
//!                         [--no-audio]
//! anyconsole-corehost.exe --audio-probe     (opens WASAPI without playing anything and exits)
//! ```
//!
//! Handles are given in decimal (or hex with `0x`). Without `--input-handle`, the
//! core sees an idle controller; without `--frame-handle`, frames are discarded.
//! `--frame-event` is an auto-reset event
//! ([`anyconsole_ipc::shm::Event`], with `EVENT_MODIFY_STATE` only) that the core
//! signals for every frame published to the region: the shell waits on it instead
//! of polling the region. Several frames before the wait turn into a single signal,
//! so the shell always reads the most recent one.
//!
//! # Lines
//!
//! The shell writes one command per line to the corehost's stdin (UTF-8, `\n`);
//! the corehost answers each command with exactly one line on stdout, which
//! starts with `ok` or `err <message>`. Logs go to stderr. Closing stdin
//! (or the shell dying) is the same as `quit`. Path arguments run to the end
//! of the line (they can contain spaces).
//!
//! | Command | Reply | What it does |
//! |---|---|---|
//! | `option <key> <value>` | `ok` | Session option (Android's `ICore.setOption`): a core variable (e.g. `mgba_skip_bios ON`) or a contract one (`anyconsole.audio off`). Before `load` it already applies when the game loads; after that, the core sees the change on the next frame (GET_VARIABLE_UPDATE). A value not in the core's list: the core's default stays. |
//! | `load <rom>` | `ok core=<name> version=<v> width=<w> height=<h> max_width=<w> max_height=<h> fps=<f> rate=<hz> render=<software/opengl/vulkan>` | Loads the ROM. Emulation stays **paused**. `render=opengl`/`vulkan`: the core draws on the GPU (`hw.rs`) and the frame reaches the region already read back, in the same format. |
//! | `resume` | `ok` | Runs in real time (paced by audio or, with `--no-audio`, by a timer at the core's fps). |
//! | `pause` | `ok frame=<n>` | Pauses and writes the SRAM. |
//! | `step <n>` | `ok frame=<n>` | Paused only: runs `n` frames as fast as possible and replies with the total frames run. Frame `n` is already in the frame region when the reply arrives. |
//! | `save-state <file>` | `ok bytes=<n>` | Writes the save state (atomic write). |
//! | `load-state <file>` | `ok` | Loads a save state. |
//! | `save-sram` | `ok` or `ok sram=none` | Writes the battery save now. |
//! | `reset` | `ok` | `retro_reset`. |
//! | `status` | `ok frame=<n> running=<0/1> loaded=<0/1>` | |
//! | `net-start <players> <local> <delay> <window> <host/guest> <file>` | `ok` | Online play (rollback, see `netsession.rs`): the host writes its state to `<file>`, the guest loads the one the host sent from it; then every frame goes through the engine. Needs the game running (`resume`). |
//! | `net-stop` | `ok` | Back to ordinary frames. |
//! | `net-push <lines>` | `ok` | Lines from the other device (`;` stands for a line break). |
//! | `net-pull` | `ok <lines>` | What the core has to say to the other device since the last call (`;` between lines; `D <frame>` means a desync). |
//! | `quit` | `ok` | Writes the SRAM, unloads the game and exits with code 0. |
//!
//! Values of `core=` and `version=` have spaces replaced by `_`.
//!
//! The frame number counts the `retro_run` calls since `load`, starting at 1, and
//! goes along with each frame in the frame region ([`anyconsole_ipc::frame::FrameMeta`]).
//!
//! Input written to the channel between two `step`s applies from the next frame on.

/// A command already split into name and argument.
#[derive(Debug, PartialEq)]
pub enum Command<'a> {
    /// Key and value (the value runs to the end of the line).
    Option(&'a str, &'a str),
    Load(&'a str),
    Resume,
    Pause,
    Step(u64),
    SaveState(&'a str),
    LoadState(&'a str),
    SaveSram,
    Reset,
    Status,
    NetStart { players: usize, local: usize, delay: u32, window: u32, host: bool, file: &'a str },
    NetStop,
    NetPush(&'a str),
    NetPull,
    Quit,
}

pub fn parse(line: &str) -> Result<Command<'_>, String> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (name, arg) = match line.split_once(' ') {
        Some((n, a)) => (n, a.trim()),
        None => (line, ""),
    };
    let need = |what: &str| if arg.is_empty() { Err(format!("{name}: falta {what}")) } else { Ok(arg) };
    Ok(match name {
        "option" => match need("a chave e o valor")?.split_once(' ') {
            Some((key, value)) if !value.trim().is_empty() => Command::Option(key, value.trim()),
            _ => return Err(format!("option: falta o valor de {arg}")),
        },
        "load" => Command::Load(need("o caminho da ROM")?),
        "resume" => Command::Resume,
        "pause" => Command::Pause,
        "step" => Command::Step(match arg {
            "" => 1,
            n => n.parse().map_err(|_| format!("step: número inválido: {n}"))?,
        }),
        "save-state" => Command::SaveState(need("o arquivo")?),
        "load-state" => Command::LoadState(need("o arquivo")?),
        "save-sram" => Command::SaveSram,
        "reset" => Command::Reset,
        "status" => Command::Status,
        "net-start" => {
            let bad = || format!("net-start: use <jogadores> <local> <atraso> <janela> <host/guest> <arquivo>, recebi '{arg}'");
            let mut words = arg.splitn(6, ' ');
            let mut number = || words.next().and_then(|w| w.parse::<u32>().ok()).ok_or_else(bad);
            let (players, local, delay, window) = (number()? as usize, number()? as usize, number()?, number()?);
            let host = match words.next() {
                Some("host") => true,
                Some("guest") => false,
                _ => return Err(bad()),
            };
            match words.next().map(str::trim).filter(|f| !f.is_empty()) {
                Some(file) => Command::NetStart { players, local, delay, window, host, file },
                None => return Err(bad()),
            }
        }
        "net-stop" => Command::NetStop,
        "net-push" => Command::NetPush(arg),
        "net-pull" => Command::NetPull,
        "quit" | "exit" => Command::Quit,
        "" => return Err("linha vazia".into()),
        other => return Err(format!("comando desconhecido: {other}")),
    })
}

/// Reads `key=value` from an `ok ...` reply.
pub fn field<'a>(reply: &'a str, key: &str) -> Option<&'a str> {
    reply.split(' ').skip(1).find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// Handle number from the command line: decimal or hex with `0x`.
pub fn parse_handle(s: &str) -> Result<isize, String> {
    let v = match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => isize::from_str_radix(hex, 16),
        None => s.parse(),
    };
    v.map_err(|_| format!("handle inválido: {s}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(parse("load C:\\roms\\meu jogo.gba\r\n"), Ok(Command::Load("C:\\roms\\meu jogo.gba")));
        assert_eq!(parse("step 120"), Ok(Command::Step(120)));
        assert_eq!(parse("step"), Ok(Command::Step(1)));
        assert_eq!(parse("quit"), Ok(Command::Quit));
        assert_eq!(parse("option mgba_skip_bios ON\r\n"), Ok(Command::Option("mgba_skip_bios", "ON")));
        assert_eq!(parse("option fceumm_palette  real time  "), Ok(Command::Option("fceumm_palette", "real time")));
        assert!(parse("option").is_err());
        assert!(parse("option mgba_skip_bios").is_err());
        assert!(parse("load").is_err());
        assert!(parse("step x").is_err());
        assert!(parse("dance").is_err());
    }

    #[test]
    fn parses_net_commands() {
        assert_eq!(
            parse("net-start 2 1 2 8 guest C:\\tmp\\a b.state"),
            Ok(Command::NetStart { players: 2, local: 1, delay: 2, window: 8, host: false, file: "C:\\tmp\\a b.state" })
        );
        assert_eq!(
            parse("net-start 2 0 2 8 host s.state"),
            Ok(Command::NetStart { players: 2, local: 0, delay: 2, window: 8, host: true, file: "s.state" })
        );
        assert!(parse("net-start 2 0 2 8 maybe s.state").is_err());
        assert!(parse("net-start 2 0 2 8 host").is_err());
        assert_eq!(parse("net-push I 1 0 5;C 3 9"), Ok(Command::NetPush("I 1 0 5;C 3 9")));
        assert_eq!(parse("net-pull"), Ok(Command::NetPull));
        assert_eq!(parse("net-stop"), Ok(Command::NetStop));
    }

    #[test]
    fn reads_fields_and_handles() {
        let reply = "ok core=mGBA width=240 frame=12";
        assert_eq!(field(reply, "width"), Some("240"));
        assert_eq!(field(reply, "frame"), Some("12"));
        assert_eq!(field(reply, "fram"), None);
        assert_eq!(parse_handle("0x1F4"), Ok(500));
        assert_eq!(parse_handle("500"), Ok(500));
        assert!(parse_handle("x").is_err());
    }
}
