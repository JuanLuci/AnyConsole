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
//! starts with `ok` or `err <code> <message>` (see [Errors](#errors)). Logs go to stderr. Closing stdin
//! (or the shell dying) is the same as `quit`. Path arguments run to the end
//! of the line (they can contain spaces).
//!
//! | Command | Reply | What it does |
//! |---|---|---|
//! | `option <key> <value>` | `ok` | Session option (Android's `ICore.setOption`): a core variable (e.g. `mgba_skip_bios ON`) or a contract one (`anyconsole.audio off`). Before `load` it already applies when the game loads; after that, the core sees the change on the next frame (GET_VARIABLE_UPDATE). A value not in the core's list: the core's default stays. |
//! | `get-options` | `ok <json>` | The options the core declared, for the app's menu (see [Core options](#core-options)). |
//! | `load <rom>` | `ok core=<name> version=<v> width=<w> height=<h> max_width=<w> max_height=<h> fps=<f> rate=<hz> render=<software/opengl/vulkan>` | Loads the ROM. Emulation stays **paused**. `render=opengl`/`vulkan`: the core draws on the GPU (`hw.rs`) and the frame reaches the region already read back, in the same format. |
//! | `resume` | `ok` | Runs in real time (paced by audio or, with `--no-audio`, by a timer at the core's fps), at the game speed (see [Game speed](#game-speed)). |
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
//!
//! # Game speed
//!
//! `option anyconsole.speed <x>` (Android's `ICore.OPTION_SPEED`) sets how fast the game runs
//! in real time: `1` normal, `2` fast forward, `0.5` slow motion (from `0.1` to `16`; anything
//! else is `1`). It applies from the next frame, also while running. Away from `1` the sound is
//! muted and a timer sets the pace; back at `1` the pace counts from that frame, so the game
//! doesn't run a burst of frames to catch up. It has no effect online (`net-start`) or on `step`.
//! The corehost starts at `1`; see `pace.rs`.
//!
//! # Core options
//!
//! `get-options` answers with the same JSON as Android's `ICore.getOptions` (API 5), on the
//! reply's line after `ok `: `[{"key","desc","value","values":["a","b"]}]`, in the core's order,
//! with `value` the current one (what `option` asked for, if the core accepts it; otherwise the
//! core's default). Line breaks inside the texts are escaped, so the reply stays one line. It's
//! `[]` before `load` and for a core without options. Changing one is `option <key> <value>`:
//! some cores apply it right away, others only on the next game.
//!
//! # Errors
//!
//! `err <code> <message>`: the code says what went wrong, so the shell can tell the user in
//! their language; the message is a technical detail in English, possibly empty. Line breaks
//! in it become spaces (still one line per reply).
//!
//! | Code | Meaning | Commands |
//! |---|---|---|
//! | `rom` | The core refused the game. | `load` |
//! | `no-states` | The core can't make save states (nor play online, which needs them). | `save-state`, `net-start` |
//! | `state` | The core refused a save state. | `load-state`, `net-start` |
//! | `no-reset` | The core can't restart the game. | `reset` |
//! | `other` | Anything else: the message says what. | any |
//!
//! A code the shell doesn't know counts as `other`, with the whole text as the message.

/// Words that mark the core's warnings and errors in the corehost's log (stderr). When a game
/// doesn't open, the shell shows the last log line with one of them.
pub const LOG_WARNING: &str = "warning";
pub const LOG_ERROR: &str = "error";

/// What went wrong, the `<code>` of an `err` reply. Each one the user can run into has its own;
/// the rest share [`ErrorCode::Other`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    /// The core refused the game.
    Rom,
    /// The core can't make save states.
    NoStates,
    /// The core refused a save state.
    State,
    /// The core can't restart the game.
    NoReset,
    /// Anything else; the message is all there is.
    Other,
}

impl ErrorCode {
    pub const ALL: [ErrorCode; 5] = [ErrorCode::Rom, ErrorCode::NoStates, ErrorCode::State, ErrorCode::NoReset, ErrorCode::Other];

    /// The word on the wire.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::Rom => "rom",
            ErrorCode::NoStates => "no-states",
            ErrorCode::State => "state",
            ErrorCode::NoReset => "no-reset",
            ErrorCode::Other => "other",
        }
    }

    pub fn from_word(word: &str) -> Option<ErrorCode> {
        ErrorCode::ALL.into_iter().find(|c| c.as_str() == word)
    }
}

/// A failed command: the code and a technical detail in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: ErrorCode,
    pub detail: String,
}

impl Error {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Error {
        Error { code, detail: detail.into() }
    }

    pub fn other(detail: impl Into<String>) -> Error {
        Error::new(ErrorCode::Other, detail)
    }

    /// The reply line: `err <code> <message>`, always one line.
    pub fn reply(&self) -> String {
        let detail = self.detail.replace(['\r', '\n'], " ");
        let detail = detail.trim();
        if detail.is_empty() { format!("err {}", self.code.as_str()) } else { format!("err {} {detail}", self.code.as_str()) }
    }

    /// In English, for developer tools (`anyconsole-headless`). The app has its own texts.
    pub fn english(&self) -> String {
        let what = match self.code {
            ErrorCode::Rom => "the core refused the game",
            ErrorCode::NoStates => "the core can't make save states",
            ErrorCode::State => "the core refused the save state",
            ErrorCode::NoReset => "the core can't restart the game",
            ErrorCode::Other => "the core failed",
        };
        if self.detail.is_empty() { what.to_string() } else { format!("{what}: {}", self.detail) }
    }
}

/// Plain text is a general error: what most failures inside the corehost are.
impl From<String> for Error {
    fn from(detail: String) -> Error {
        Error::other(detail)
    }
}

impl From<&str> for Error {
    fn from(detail: &str) -> Error {
        Error::other(detail)
    }
}

/// Splits a reply line: `ok ...` is `Ok` with the whole line, `err ...` an [`Error`].
pub fn parse_reply(line: &str) -> Result<&str, Error> {
    let line = line.trim_end_matches(['\r', '\n']);
    let Some(rest) = line.strip_prefix("err").filter(|r| r.is_empty() || r.starts_with(' ')) else {
        return Ok(line);
    };
    let rest = rest.trim();
    let (word, message) = rest.split_once(' ').unwrap_or((rest, ""));
    Err(match ErrorCode::from_word(word) {
        Some(code) => Error::new(code, message.trim()),
        // An older or newer corehost: keep everything it said.
        None => Error::other(rest),
    })
}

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
    GetOptions,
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
    let need = |what: &str| if arg.is_empty() { Err(format!("{name}: missing {what}")) } else { Ok(arg) };
    Ok(match name {
        "option" => match need("the key and the value")?.split_once(' ') {
            Some((key, value)) if !value.trim().is_empty() => Command::Option(key, value.trim()),
            _ => return Err(format!("option: missing the value of {arg}")),
        },
        "load" => Command::Load(need("the ROM path")?),
        "resume" => Command::Resume,
        "pause" => Command::Pause,
        "step" => Command::Step(match arg {
            "" => 1,
            n => n.parse().map_err(|_| format!("step: not a number: {n}"))?,
        }),
        "save-state" => Command::SaveState(need("the file")?),
        "load-state" => Command::LoadState(need("the file")?),
        "save-sram" => Command::SaveSram,
        "reset" => Command::Reset,
        "status" => Command::Status,
        "get-options" => Command::GetOptions,
        "net-start" => {
            let bad = || format!("net-start: use <players> <local> <delay> <window> <host/guest> <file>, got '{arg}'");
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
        "" => return Err("empty line".into()),
        other => return Err(format!("unknown command: {other}")),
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
    v.map_err(|_| format!("invalid handle: {s}"))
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
        assert_eq!(parse("get-options\r\n"), Ok(Command::GetOptions));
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
    fn parses_replies() {
        assert_eq!(parse_reply("ok frame=3\r\n"), Ok("ok frame=3"));
        assert_eq!(parse_reply("ok"), Ok("ok"));
        assert_eq!(parse_reply("err rom mGBA refused the game"), Err(Error::new(ErrorCode::Rom, "mGBA refused the game")));
        assert_eq!(parse_reply("err no-states"), Err(Error::new(ErrorCode::NoStates, "")));
        assert_eq!(parse_reply("err state  \r\n"), Err(Error::new(ErrorCode::State, "")));
        assert_eq!(parse_reply("err other C:\\a b.state: access denied"), Err(Error::other("C:\\a b.state: access denied")));
        // A code this shell doesn't know: the general error, nothing lost.
        assert_eq!(parse_reply("err shiny the core is shiny"), Err(Error::other("shiny the core is shiny")));
        assert_eq!(parse_reply("err"), Err(Error::other("")));
        assert_eq!(parse_reply("err "), Err(Error::other("")));
        assert_eq!(parse_reply("errand"), Ok("errand"), "only the word err");
    }

    #[test]
    fn replies_round_trip_on_one_line() {
        for code in ErrorCode::ALL {
            assert_eq!(ErrorCode::from_word(code.as_str()), Some(code));
            for detail in ["", "x", "two\nlines\r\nhere"] {
                let reply = Error::new(code, detail).reply();
                assert!(!reply.contains(['\n', '\r']), "{reply:?}");
                let back = parse_reply(&reply).unwrap_err();
                assert_eq!(back.code, code, "{reply:?}");
                assert_eq!(back.detail, detail.replace(['\r', '\n'], " ").trim(), "{reply:?}");
            }
        }
        assert_eq!(Error::new(ErrorCode::NoReset, "").reply(), "err no-reset");
        assert_eq!(Error::other("bad").reply(), "err other bad");
    }

    #[test]
    fn english_text() {
        assert_eq!(Error::new(ErrorCode::State, "").english(), "the core refused the save state");
        assert_eq!(Error::other("x.state: denied").english(), "the core failed: x.state: denied");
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
