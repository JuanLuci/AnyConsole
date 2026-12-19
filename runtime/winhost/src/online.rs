// SPDX-License-Identifier: MPL-2.0
//! Online play for a shell: plays with another AnyConsole (a phone, or another PC) over TCP,
//! the Windows end of `NetLink.kt`. The corehost does the rollback (`net-*` commands, see
//! [`crate::protocol`]); this side only carries the pad lines between the two and makes
//! sure both run the same game (and warns when they run the core with different options, see
//! [`differing_options`]). Runs on its own thread: [`Online::start`] returns at once
//! and [`Online::status`] says what is going on.
//!
//! Who does what (same as the phone): whoever listens is player 1 and starts the game
//! for both (its state goes to the other side); whoever connects is player 2.
//!
//! Who speaks first: a phone, as soon as it is connected. A PC answers it. With a PC on each
//! end the one that connects speaks first, once [`PHONE_HELLO_WAIT`] passes with nothing heard.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::net::{Shutdown, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::netlink::{self, Message};
use crate::padlink::{self, Pads};
use crate::protocol::Error as CoreError;

/// The port the phone's app uses (`LocalAddresses.DEFAULT_PORT`).
pub const DEFAULT_PORT: u16 = 55435;
/// Frames between pressing a button and it counting when the ping isn't known yet.
pub const DEFAULT_DELAY: i32 = 1;
/// The most the delay is raised to for a slow link (more than this is left to the rollback).
const MAX_AUTO_DELAY: i32 = 3;

/// Input delay for a link with this round trip: the frames one way takes (at 60 fps), rounded
/// down. Every frame of delay is lag the player feels on every button; the rollback hides what
/// the delay doesn't cover. On a home network (under ~33 ms) it is none.
pub fn delay_for(rtt_ms: i64) -> i32 {
    let one_way_frames = rtt_ms.max(0) * 60 / 2000;
    i32::try_from(one_way_frames).unwrap_or(MAX_AUTO_DELAY).min(MAX_AUTO_DELAY)
}
/// Most frames the game may run on guesses before waiting for the other side.
pub const DEFAULT_WINDOW: i32 = 8;

/// How long a PC that connects waits for the other side's Hello before it speaks first. A phone
/// speaks as soon as it is connected (`NetLink.talk`), and a PC that listens never speaks first.
const PHONE_HELLO_WAIT: Duration = Duration::from_secs(3);

/// The start of the core in a PC's Hello to another PC. It marks the Hello as a PC's, so the
/// core after it is compared as it is: two PCs run the same builds. A phone's core never starts
/// with it (`<runtime id>@<version>` or `<package>/<service>@<version>`), and a phone is answered
/// with its own core instead, since it runs another build with another name.
pub const PC_CORE: &str = "pc:";

/// A way to send a command to the corehost and get its reply (`ok ...`; `err ...` is an Err).
pub trait Commands: Send + Sync + 'static {
    fn cmd(&self, line: &str) -> Result<String, CoreError>;
}

pub enum Mode {
    /// Listen on this port and wait for the other side.
    Host { port: u16 },
    /// Connect to `host` or `host:port` (the default port when there is none).
    Join { addr: String },
}

pub struct Link {
    pub mode: Mode,
    /// [`fingerprint`] of the game: the other side must have the same.
    pub game: String,
    /// What the other side calls this one.
    pub name: String,
    /// This side's core and its version (`<name>@<version>`), compared with another PC's.
    /// Never sent to a phone (see [`PC_CORE`]).
    pub core: String,
    /// Where the starting state is exchanged with the corehost (an absolute path).
    pub state_file: PathBuf,
    /// Input delay in frames; `None`: from the ping, measured before the game starts (see [`delay_for`]).
    /// Only the host decides (the guest uses what it is told).
    pub delay: Option<i32>,
    pub window: i32,
    /// The key and current value of every option the core declared (`get-options`), sent to the
    /// other side so both can see which ones differ. Empty: nothing to compare.
    pub options: Vec<(String, String)>,
}

/// An option of the core with a different value on each side. Some change the emulation and
/// the games then drift apart (a desync), so the players are warned; nothing is refused, since
/// a phone and a PC differ in some options by nature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionDiff {
    pub key: String,
    /// The value on this device.
    pub here: String,
    /// The value on the other one.
    pub there: String,
}

/// Option keys that never change the emulation (a renderer, say), so a difference in them is no
/// warning. Each entry needs a link, in a comment, to the core's code that shows it; none has
/// been read yet, so the list starts empty. Keep it the same as `OptionDiff.IGNORED` on Android.
pub const IGNORED_OPTIONS: &[&str] = &[];

/// The options set on both sides with different values, in this side's order. A key only one
/// side has is left out (another build of the core, or no options at all), and so are the
/// `ignored` ones. If the other side repeats a key, its last value counts.
pub fn differing_options(here: &[(String, String)], there: &[(String, String)], ignored: &[&str]) -> Vec<OptionDiff> {
    let there: std::collections::HashMap<&str, &str> = there.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    here.iter()
        .filter(|(k, _)| !ignored.contains(&k.as_str()))
        .filter_map(|(k, v)| {
            let other = *there.get(k.as_str())?;
            (other != v).then(|| OptionDiff { key: k.clone(), here: v.clone(), there: other.to_string() })
        })
        .collect()
}

/// What is going on. The shell turns it into text in the user's language; `detail`s are
/// technical (an I/O error, in English or the system's language).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Starting,
    /// Hosting: waiting for the other device to connect.
    Waiting { port: u16 },
    Connecting { addr: String },
    /// Connected; the two sides are introducing themselves.
    Introducing,
    /// Connected to `peer`; the game hasn't started yet.
    Connected { peer: String },
    Playing { peer: String, ping_ms: Option<i64> },
    Stopped,
    /// The other side stopped playing.
    PeerLeft { peer: String },
    /// The other side opened another game (or another version of the ROM).
    OtherGame { peer: String },
    /// The other side speaks another version of the protocol (`netlink::PROTOCOL` is this one's).
    OtherProtocol { protocol: i32 },
    /// The other side is a PC with another core, or another version of it (`<name>@<version>`).
    OtherCore { peer: String, theirs: String, ours: String },
    /// The other side didn't introduce itself in time.
    NoHello,
    /// The other side sent something else before introducing itself.
    Unexpected { detail: String },
    /// The connection dropped.
    Lost { detail: String },
    CantListen { port: u16, detail: String },
    /// The address doesn't resolve to anything to connect to.
    BadAddress { addr: String, detail: String },
    CantConnect { addr: String, detail: String },
    /// The corehost couldn't join the other side's game.
    JoinFailed(CoreError),
    /// The corehost couldn't start the game for both.
    StartFailed(CoreError),
    /// The corehost failed during the game.
    CoreFailed(CoreError),
    /// Anything else (a local I/O error): the detail says what.
    Failed { detail: String },
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    /// What to show the user.
    pub state: State,
    /// Both sides are running the game together.
    pub playing: bool,
    /// Nothing more will happen (stopped, the other side left, or an error: `state` says which).
    pub ended: bool,
    /// The first frame where the two games were found to differ.
    pub desync: Option<u32>,
    /// The core options that differ between the two devices now (known once they have
    /// introduced themselves, compared again whenever either side changes one): a warning.
    pub options: Vec<OptionDiff>,
    /// The keys of every option that differed at some point in this session, even if it was
    /// changed back since (the games may have drifted apart meanwhile): the likely reason for a
    /// desync. In the order they first differed.
    pub differed: Vec<String>,
}

pub struct Online {
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    /// This side's options after a change, until the session's thread sends them.
    new_options: Arc<NewOptions>,
    thread: Option<JoinHandle<()>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Online {
    pub fn start(link: Link, corehost: Arc<dyn Commands>) -> Online {
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(Status::default()));
        let new_options = Arc::new(Mutex::new(None));
        let thread = {
            let (stop, status, new_options) = (stop.clone(), status.clone(), new_options.clone());
            std::thread::Builder::new()
                .name("online".into())
                .spawn(move || {
                    let outcome = session(&link, &*corehost, &stop, &status, &new_options);
                    let mut s = lock(&status);
                    s.playing = false;
                    s.ended = true;
                    match outcome {
                        Ok(()) if stop.load(Ordering::Relaxed) => s.state = State::Stopped,
                        Ok(()) => {}
                        Err(e) => s.state = e,
                    }
                })
        };
        if let Err(e) = &thread {
            let mut s = lock(&status);
            s.state = State::Failed { detail: e.to_string() };
            s.ended = true;
        }
        let thread = thread.ok();
        Online { stop, status, new_options, thread }
    }

    pub fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    /// This side's core options changed: `options` is every key and value as the core reports
    /// them now. The other side is told and both compare again. Returns at once: the session's
    /// thread does the sending (before the two have met, the introductions carry the newest).
    pub fn set_options(&self, options: Vec<(String, String)>) {
        *lock(&self.new_options) = Some(options);
    }

    /// Stops and waits for the thread (it leaves the corehost's game as it was, running alone).
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Online {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn say(status: &Mutex<Status>, state: State) {
    lock(status).state = state;
}

/// A local I/O error.
fn failed(e: impl std::fmt::Display) -> State {
    State::Failed { detail: e.to_string() }
}

fn lost(e: impl std::fmt::Display) -> State {
    State::Lost { detail: e.to_string() }
}

fn connect(addr: &str) -> Result<TcpStream, State> {
    let addr = addr.trim();
    let full = if addr.contains(':') { addr.to_string() } else { format!("{addr}:{DEFAULT_PORT}") };
    let bad = |detail: String| State::BadAddress { addr: addr.to_string(), detail };
    let found: Vec<_> = full.to_socket_addrs().map_err(|e| bad(e.to_string()))?.collect();
    let mut last = bad("no address".into());
    for a in found {
        match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
            Ok(s) => return Ok(s),
            Err(e) => last = State::CantConnect { addr: addr.to_string(), detail: format!("{a}: {e}") },
        }
    }
    Err(last)
}

/// This side's options after a change ([`Online::set_options`]), until the session's thread sends them.
type NewOptions = Mutex<Option<Vec<(String, String)>>>;

/// Both sides' core options, as last sent and heard.
struct Options {
    mine: Vec<(String, String)>,
    theirs: Vec<(String, String)>,
}

impl Options {
    /// Compares them again: the status gets the options that differ now, and keeps the keys
    /// of every one that differed in this session.
    fn compare(&self, status: &Mutex<Status>) {
        let diffs = differing_options(&self.mine, &self.theirs, IGNORED_OPTIONS);
        let mut s = lock(status);
        for d in &diffs {
            if !s.differed.contains(&d.key) {
                s.differed.push(d.key.clone());
            }
        }
        s.options = diffs;
    }
}

/// The connection and everything that happens on it. `Ok` when stopped or the other side left.
fn session(
    link: &Link,
    corehost: &dyn Commands,
    stop: &AtomicBool,
    status: &Mutex<Status>,
    new_options: &NewOptions,
) -> Result<(), State> {
    let (stream, mut pads) = match &link.mode {
        Mode::Host { port } => {
            let listener = TcpListener::bind(("0.0.0.0", *port)).map_err(|e| State::CantListen { port: *port, detail: e.to_string() })?;
            listener.set_nonblocking(true).map_err(failed)?;
            let pads = Pads::host(listener.local_addr().map_err(failed)?.port());
            say(status, State::Waiting { port: *port });
            loop {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                match listener.accept() {
                    Ok((s, _)) => break (s, pads),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
                    Err(e) => return Err(failed(e)),
                }
            }
        }
        Mode::Join { addr } => {
            say(status, State::Connecting { addr: addr.trim().to_string() });
            let s = connect(addr)?;
            let pads = s.peer_addr().map(Pads::guest).unwrap_or_else(|_| Pads::tcp_only());
            (s, pads)
        }
    };
    // A socket accepted from a non-blocking listener can come non-blocking too.
    stream.set_nonblocking(false).map_err(failed)?;
    stream.set_nodelay(true).map_err(failed)?;
    let mut writer = stream.try_clone().map_err(failed)?;
    let closer = stream.try_clone().map_err(failed)?;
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

    let mut playing = false;
    let outcome = handshake(link, &mut writer, &rx, stop, status, new_options).and_then(|(peer, options)| {
        options.compare(status);
        let mut talk = Talk { writer: &mut writer, rx: &rx, pads: &mut pads, options, new_options };
        play(link, corehost, stop, status, &mut talk, &peer, &mut playing)
    });
    if playing {
        let _ = corehost.cmd("net-stop");
    }
    let _ = netlink::write(&mut writer, &Message::End);
    let _ = closer.shutdown(Shutdown::Both);
    outcome
}

/// The next message of the introductions, `None` if stopped meanwhile. Gives up at `deadline`.
fn next_hello(
    rx: &mpsc::Receiver<Result<Message, String>>,
    stop: &AtomicBool,
    deadline: Instant,
) -> Result<Option<Message>, State> {
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(m)) => return Ok(Some(m)),
            Ok(Err(e)) => return Err(lost(e)),
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
            Err(mpsc::RecvTimeoutError::Timeout) => return Err(State::NoHello),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(lost("")),
        }
    }
}

/// Trades the introductions. A phone speaks first, so this side answers with the same core
/// (the two run different builds of one core; the phone's name for it is the one that counts).
/// Another PC never speaks first when it listens, so this side speaks first when it connects
/// and hears nothing for [`PHONE_HELLO_WAIT`]; between PCs the cores must be the same.
/// Each side's core options follow its Hello. Returns the other side's name (`""` if stopped
/// meanwhile) and both sides' options.
fn handshake(
    link: &Link,
    writer: &mut TcpStream,
    rx: &mpsc::Receiver<Result<Message, String>>,
    stop: &AtomicBool,
    status: &Mutex<Status>,
    new_options: &NewOptions,
) -> Result<(String, Options), State> {
    say(status, State::Introducing);
    let deadline = Instant::now() + Duration::from_secs(10);
    let nothing = || (String::new(), Options { mine: Vec::new(), theirs: Vec::new() });
    let my_core = format!("{PC_CORE}{}", link.core);
    let hello = |core: &str| Message::Hello { protocol: netlink::PROTOCOL, core: core.to_string(), game: link.game.clone(), name: link.name.clone() };
    let joining = matches!(link.mode, Mode::Join { .. });
    let wait = if joining { (Instant::now() + PHONE_HELLO_WAIT).min(deadline) } else { deadline };
    let (heard, spoke) = match next_hello(rx, stop, wait) {
        // Nobody spoke: the other side is a PC that listens.
        Err(State::NoHello) if joining => {
            netlink::write(writer, &hello(&my_core)).map_err(lost)?;
            (next_hello(rx, stop, deadline)?, true)
        }
        heard => (heard?, false),
    };
    let (protocol, core, game, name) = match heard {
        None => return Ok(nothing()),
        Some(Message::Hello { protocol, core, game, name }) => (protocol, core, game, name),
        Some(other) => return Err(State::Unexpected { detail: format!("{other:?}") }),
    };
    let from_pc = core.starts_with(PC_CORE);
    if !spoke {
        // Our Hello goes first, whatever the other side's says: with another version, it then
        // sees the versions differ too, instead of a connection that just ends.
        netlink::write(writer, &hello(if from_pc { &my_core } else { &core })).map_err(lost)?;
    }
    // Before anything else is sent or read: an older version expects no options.
    if protocol != netlink::PROTOCOL {
        return Err(State::OtherProtocol { protocol });
    }
    // A phone that spoke after this side stopped waiting: it got a PC's core, which it can't
    // tell from another core, and refuses it.
    if spoke && !from_pc {
        return Err(State::NoHello);
    }
    // Changed while waiting for the other side: the newest go.
    let mine = lock(new_options).take().unwrap_or_else(|| link.options.clone());
    netlink::write(writer, &Message::Options { options: mine.clone() }).map_err(lost)?;
    if game != link.game {
        return Err(State::OtherGame { peer: name });
    }
    if from_pc && core != my_core {
        return Err(State::OtherCore { peer: name, theirs: core[PC_CORE.len()..].to_string(), ours: link.core.clone() });
    }
    let theirs = match next_hello(rx, stop, deadline)? {
        None => return Ok(nothing()),
        Some(Message::Options { options }) => options,
        Some(other) => return Err(State::Unexpected { detail: format!("{other:?}") }),
    };
    Ok((name, Options { mine, theirs }))
}

/// The connection once the two have met: where to write, what was read, the pads, and the
/// core options of both sides.
struct Talk<'a> {
    writer: &'a mut TcpStream,
    rx: &'a mpsc::Receiver<Result<Message, String>>,
    pads: &'a mut Pads,
    options: Options,
    new_options: &'a NewOptions,
}

fn play(
    link: &Link,
    corehost: &dyn Commands,
    stop: &AtomicBool,
    status: &Mutex<Status>,
    talk: &mut Talk,
    peer: &str,
    playing: &mut bool,
) -> Result<(), State> {
    let Talk { writer, rx, pads, options, new_options } = talk;
    let send = |w: &mut TcpStream, m: &Message| netlink::write(w, m).map_err(lost);
    let start = Instant::now();
    let mut rtt: Option<i64> = None;
    let mut desync: Option<u32> = None;
    let mut pings = 0i32;
    let mut next_ping = Instant::now();
    let mut next_status = Instant::now();
    let mut started = false;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        // What came from the other side.
        loop {
            match rx.try_recv() {
                Ok(Ok(Message::Ping { n, t })) => send(writer, &Message::Pong { n, t })?,
                Ok(Ok(Message::Pong { t, .. })) => rtt = Some(((start.elapsed().as_nanos() as i64 - t) / 1_000_000).max(0)),
                Ok(Ok(Message::Hello { .. })) => {}
                // The other side changed an option: compare again (matching again clears the warning).
                Ok(Ok(Message::Options { options: theirs })) => {
                    options.theirs = theirs;
                    options.compare(status);
                }
                Ok(Ok(Message::Begin { players, input_delay, window, token, state })) => {
                    if *playing {
                        continue;
                    }
                    std::fs::write(&link.state_file, &state).map_err(|e| failed(format!("{}: {e}", link.state_file.display())))?;
                    corehost
                        .cmd(&format!("net-start {players} 1 {input_delay} {window} guest {}", link.state_file.display()))
                        .map_err(State::JoinFailed)?;
                    pads.start(token);
                    *playing = true;
                }
                Ok(Ok(Message::Lines { first, text })) => {
                    if *playing {
                        push(corehost, &pads.from_tcp(first, &text))?;
                    }
                }
                Ok(Ok(Message::End)) => {
                    if *playing {
                        corehost.cmd("net-stop").map_err(State::CoreFailed)?;
                        *playing = false;
                    }
                    say(status, State::PeerLeft { peer: peer.to_string() });
                    return Ok(());
                }
                Ok(Err(e)) => return Err(lost(e)),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return Err(lost("")),
            }
        }

        // This side changed an option: the other side is told, and both compare again.
        let changed = lock(new_options).take();
        if let Some(mine) = changed {
            send(writer, &Message::Options { options: mine.clone() })?;
            options.mine = mine;
            options.compare(status);
        }

        // The listening side starts the game for both once the other one has introduced itself.
        // With the delay left to the ping, it waits for the first answer (a second and a half at most).
        let delay = link.delay.or_else(|| rtt.map(delay_for)).or_else(|| (start.elapsed() > Duration::from_millis(1500)).then_some(DEFAULT_DELAY));
        if matches!(link.mode, Mode::Host { .. }) && !*playing && !started && delay.is_some() {
            let delay = delay.unwrap_or(DEFAULT_DELAY);
            started = true;
            corehost
                .cmd(&format!("net-start 2 0 {delay} {} host {}", link.window, link.state_file.display()))
                .map_err(State::StartFailed)?;
            let state = std::fs::read(&link.state_file).map_err(|e| failed(format!("{}: {e}", link.state_file.display())))?;
            let token = padlink::new_token();
            pads.start(token);
            *playing = true;
            send(writer, &Message::Begin { players: 2, input_delay: delay, window: link.window, token, state })?;
        }

        if *playing {
            // Pads that came by UDP (a datagram socket that fails only loses the shortcut: TCP still carries them).
            if let Ok(text) = pads.poll() {
                push(corehost, &text)?;
            }
            // Pads the core produced, to the other side. `D <frame>`: the games stopped matching.
            let reply = corehost.cmd("net-pull").map_err(State::CoreFailed)?;
            let text = reply.strip_prefix("ok").unwrap_or("").trim();
            let mut wire = Vec::new();
            for line in text.split(';').filter(|l| !l.is_empty()) {
                if let Some(frame) = line.strip_prefix("D ") {
                    if desync.is_none() {
                        desync = Some(frame.trim().parse().unwrap_or(0));
                        lock(status).desync = desync;
                    }
                } else {
                    wire.push(line.to_owned());
                }
            }
            if !wire.is_empty() {
                let (first, text) = pads.send(&wire);
                send(writer, &Message::Lines { first, text })?;
            }
        }

        if Instant::now() >= next_ping {
            next_ping += Duration::from_secs(1);
            pings += 1;
            send(writer, &Message::Ping { n: pings, t: start.elapsed().as_nanos() as i64 })?;
        }
        if Instant::now() >= next_status {
            next_status += Duration::from_millis(500);
            let mut s = lock(status);
            s.playing = *playing;
            s.state = if *playing {
                State::Playing { peer: peer.to_string(), ping_ms: rtt }
            } else {
                State::Connected { peer: peer.to_string() }
            };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Lines from the other side to the corehost (`net-push`, `;` between lines); nothing for "".
fn push(corehost: &dyn Commands, text: &str) -> Result<(), State> {
    if text.is_empty() {
        return Ok(());
    }
    corehost.cmd(&format!("net-push {}", text.trim_end().replace('\n', ";"))).map(|_| ()).map_err(State::CoreFailed)
}

/// SHA-256, for [`fingerprint`] (the phone's app computes the same).
pub struct Sha256 {
    h: [u32; 8],
    block: [u8; 64],
    filled: usize,
    total: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, //
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, //
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, //
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, //
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, //
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, //
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, //
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256 {
            h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19],
            block: [0; 64],
            filled: 0,
            total: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        while !data.is_empty() {
            let take = (64 - self.filled).min(data.len());
            self.block[self.filled..self.filled + take].copy_from_slice(&data[..take]);
            self.filled += take;
            data = &data[take..];
            if self.filled == 64 {
                let block = self.block;
                self.compress(&block);
                self.filled = 0;
            }
        }
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.total * 8;
        let mut pad = vec![0x80u8];
        // Room for the 8 length bytes at the end of a block.
        let zeros = (119 - self.filled % 64) % 64;
        pad.extend(std::iter::repeat_n(0u8, zeros));
        pad.extend_from_slice(&bits.to_be_bytes());
        self.update(&pad);
        debug_assert_eq!(self.filled, 0);
        let mut out = [0u8; 32];
        for (chunk, word) in out.chunks_exact_mut(4).zip(self.h) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in self.h.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(v);
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Which game this is, as the phone's app computes it: SHA-256 of the size (as text) followed by
/// the first and the last MiB of the file. Both sides must have the same ROM.
pub fn fingerprint(path: &Path) -> io::Result<String> {
    const EDGE: u64 = 1 << 20;
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut sha = Sha256::new();
    sha.update(size.to_string().as_bytes());
    let mut head = vec![0u8; size.min(EDGE) as usize];
    file.read_exact(&mut head)?;
    sha.update(&head);
    if size > EDGE {
        let tail_len = (size - EDGE).min(EDGE);
        file.seek(SeekFrom::Start(size - tail_len))?;
        let mut tail = vec![0u8; tail_len as usize];
        file.read_exact(&mut tail)?;
        sha.update(&tail);
    }
    Ok(hex(&sha.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha_hex(data: &[u8]) -> String {
        let mut s = Sha256::new();
        s.update(data);
        hex(&s.finish())
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(sha_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // 55, 56 and 64 bytes: the padding changes how many blocks it needs.
        assert_eq!(sha_hex(&[b'a'; 55]), "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318");
        assert_eq!(sha_hex(&[b'a'; 56]), "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a");
        assert_eq!(sha_hex(&[b'a'; 64]), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
    }

    #[test]
    fn delay_follows_the_ping() {
        assert_eq!(delay_for(0), 0);
        assert_eq!(delay_for(18), 0, "rede local: nenhum");
        assert_eq!(delay_for(40), 1);
        assert_eq!(delay_for(80), 2);
        assert_eq!(delay_for(400), MAX_AUTO_DELAY, "enlace ruim: o rollback cobre o resto");
        assert_eq!(delay_for(-5), 0);
    }

    #[test]
    fn sha256_in_pieces_equals_in_one() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 31 % 251) as u8).collect();
        let mut s = Sha256::new();
        for chunk in data.chunks(77) {
            s.update(chunk);
        }
        assert_eq!(hex(&s.finish()), sha_hex(&data));
    }

    /// Values computed with the phone's recipe (see `docs/netplay-rollback.md`) in Python.
    #[test]
    fn fingerprint_matches_the_phone() {
        let dir = std::env::temp_dir().join(format!("anyconsole-fp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cases = [
            (100usize, "8261b01e0ea8d0f698de9b510114440779c9bd9964c8eec26ed2fffdaddad694"),
            (3 << 19, "3e78001ca8ab2eaa5f6b1c0bb29cd73d43b36801bc723613140c799b008cea37"),
            ((3 << 20) + 5, "2363e0befb841d82cc6229d7cc92700960eaa4b02824ad70c0262aa054b8ecfc"),
        ];
        for (n, want) in cases {
            let data: Vec<u8> = (0..n).map(|i| ((i * 7 + i / 251) & 255) as u8).collect();
            let path = dir.join(format!("rom{n}.bin"));
            std::fs::write(&path, &data).unwrap();
            assert_eq!(fingerprint(&path).unwrap(), want, "{n} bytes");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn opts(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn equal_options_differ_in_nothing() {
        let a = opts(&[("region", "NTSC"), ("bios", "on")]);
        assert_eq!(differing_options(&a, &a, IGNORED_OPTIONS), vec![]);
        assert_eq!(differing_options(&[], &a, IGNORED_OPTIONS), vec![], "no options on one side: nothing to compare");
    }

    #[test]
    fn different_values_are_listed_with_both_sides() {
        let here = opts(&[("region", "NTSC"), ("bios", "on"), ("speed", "1x")]);
        let there = opts(&[("speed", "2x"), ("region", "PAL"), ("bios", "on")]);
        assert_eq!(
            differing_options(&here, &there, IGNORED_OPTIONS),
            vec![
                OptionDiff { key: "region".into(), here: "NTSC".into(), there: "PAL".into() },
                OptionDiff { key: "speed".into(), here: "1x".into(), there: "2x".into() },
            ],
            "in this side's order"
        );
    }

    #[test]
    fn a_key_only_one_side_has_is_no_warning() {
        let here = opts(&[("region", "NTSC"), ("pc_only", "a")]);
        let there = opts(&[("region", "NTSC"), ("phone_only", "b")]);
        assert_eq!(differing_options(&here, &there, IGNORED_OPTIONS), vec![]);
    }

    #[test]
    fn an_ignored_key_is_no_warning() {
        let here = opts(&[("renderer", "gl"), ("region", "NTSC")]);
        let there = opts(&[("renderer", "vulkan"), ("region", "PAL")]);
        assert_eq!(
            differing_options(&here, &there, &["renderer"]),
            vec![OptionDiff { key: "region".into(), here: "NTSC".into(), there: "PAL".into() }]
        );
        assert!(IGNORED_OPTIONS.is_empty(), "each key needs a link to the core's code that shows it");
    }

    #[derive(Default)]
    struct Fake {
        log: Mutex<Vec<String>>,
        state_file: PathBuf,
        /// What `net-start` replies with instead of `ok`.
        refuse: Option<CoreError>,
    }

    impl Commands for Fake {
        fn cmd(&self, line: &str) -> Result<String, CoreError> {
            lock(&self.log).push(line.to_string());
            if line.starts_with("net-start") {
                if let Some(e) = &self.refuse {
                    return Err(e.clone());
                }
                if line.contains(" host ") {
                    std::fs::write(&self.state_file, [1u8, 2, 3]).map_err(|e| CoreError::other(e.to_string()))?;
                }
            }
            Ok("ok".into())
        }
    }

    /// The tests listen on a port found free a moment before: one at a time, so two of them
    /// never end up with the same port (a hung test took the CI for half an hour once).
    static SERIAL: Mutex<()> = Mutex::new(());

    fn free_port() -> u16 {
        let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.local_addr().unwrap().port()
    }

    /// Connects to the hosting side, which takes a moment to start listening. Gives up after 10 s.
    fn connect_to(port: u16) -> TcpStream {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => {
                    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
                    return s;
                }
                Err(e) => {
                    assert!(Instant::now() < end, "não conectou na porta {port}: {e}");
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }

    fn wait(what: &str, mut ok: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !ok() {
            assert!(Instant::now() < end, "tempo esgotado: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Hosting with a hand-made "phone" on the other end of the socket.
    #[test]
    fn hosts_a_phone() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let dir = std::env::temp_dir().join(format!("anyconsole-online-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let state_file = dir.join("state.bin");
        let fake = Arc::new(Fake { state_file: state_file.clone(), ..Fake::default() });
        let pc_options = opts(&[("region", "NTSC"), ("bios", "on")]);
        let link = Link {
            mode: Mode::Host { port },
            game: "G".into(),
            name: "PC".into(),
            core: "c@1".into(),
            state_file,
            delay: Some(2),
            window: 8,
            options: pc_options.clone(),
        };
        let online = Online::start(link, fake.clone());

        let mut phone = connect_to(port);
        phone.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        netlink::write(&mut phone, &Message::Hello { protocol: netlink::PROTOCOL, core: "core@1".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        let phone_options = opts(&[("region", "PAL"), ("bios", "on"), ("phone_only", "x")]);
        netlink::write(&mut phone, &Message::Options { options: phone_options }).unwrap();
        let mut reader = BufReader::new(phone.try_clone().unwrap());
        match netlink::read(&mut reader).unwrap() {
            Message::Hello { core, game, name, .. } => assert_eq!((core.as_str(), game.as_str(), name.as_str()), ("core@1", "G", "PC")),
            other => panic!("esperava o Hello, veio {other:?}"),
        }
        assert_eq!(netlink::read(&mut reader).unwrap(), Message::Options { options: pc_options });
        loop {
            match netlink::read(&mut reader).unwrap() {
                Message::Begin { players, input_delay, window, state, .. } => {
                    assert_eq!((players, input_delay, window, state), (2, 2, 8, vec![1, 2, 3]));
                    break;
                }
                Message::Ping { .. } => {}
                other => panic!("esperava o Begin, veio {other:?}"),
            }
        }
        netlink::write(&mut phone, &Message::Lines { first: 0, text: "I 1 5 0 0 0 0 0 0\nC 60 abc\n".into() }).unwrap();
        wait("net-push", || lock(&fake.log).iter().any(|l| l == "net-push I 1 5 0 0 0 0 0 0;C 60 abc"));
        // The same lines again (as if UDP had brought them first): not pushed twice.
        netlink::write(&mut phone, &Message::Lines { first: 0, text: "I 1 5 0 0 0 0 0 0\n".into() }).unwrap();
        netlink::write(&mut phone, &Message::Lines { first: 2, text: "I 1 6 0 0 0 0 0 0\n".into() }).unwrap();
        wait("net-push 2", || lock(&fake.log).iter().any(|l| l == "net-push I 1 6 0 0 0 0 0 0"));
        assert_eq!(lock(&fake.log).iter().filter(|l| l.starts_with("net-push")).count(), 2);
        assert!(lock(&fake.log).iter().any(|l| l.starts_with("net-start 2 0 2 8 host ")));
        wait("jogando", || matches!(online.status().state, State::Playing { ref peer, .. } if peer == "Phone"));
        assert!(online.status().playing);
        // Different options are a warning: the game started all the same.
        assert_eq!(online.status().options, vec![OptionDiff { key: "region".into(), here: "NTSC".into(), there: "PAL".into() }]);

        netlink::write(&mut phone, &Message::End).unwrap();
        wait("fim", || online.status().ended);
        assert_eq!(online.status().state, State::PeerLeft { peer: "Phone".into() });
        assert!(lock(&fake.log).iter().any(|l| l == "net-stop"));
        online.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_another_game() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let fake = Arc::new(Fake::default());
        let link = Link { mode: Mode::Host { port }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: Some(2), window: 8, options: Vec::new() };
        let online = Online::start(link, fake.clone());
        let mut phone = connect_to(port);
        netlink::write(&mut phone, &Message::Hello { protocol: netlink::PROTOCOL, core: "c".into(), game: "OTHER".into(), name: "Phone".into() }).unwrap();
        wait("recusa", || online.status().ended);
        assert_eq!(online.status().state, State::OtherGame { peer: "Phone".into() });
        assert!(lock(&fake.log).is_empty(), "nada de começar o jogo: {:?}", lock(&fake.log));
        online.stop();
    }

    /// A phone that introduces itself with `protocol` and then waits.
    fn host_with(protocol: i32, fake: Arc<Fake>) -> (Online, TcpStream) {
        let port = free_port();
        let link = Link { mode: Mode::Host { port }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: Some(2), window: 8, options: Vec::new() };
        let online = Online::start(link, fake);
        let mut phone = connect_to(port);
        netlink::write(&mut phone, &Message::Hello { protocol, core: "c".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        netlink::write(&mut phone, &Message::Options { options: Vec::new() }).unwrap();
        (online, phone)
    }

    #[test]
    fn refuses_another_protocol() {
        let _serial = lock(&SERIAL);
        let (online, _phone) = host_with(netlink::PROTOCOL + 1, Arc::new(Fake::default()));
        wait("recusa", || online.status().ended);
        assert_eq!(online.status().state, State::OtherProtocol { protocol: netlink::PROTOCOL + 1 });
        online.stop();
    }

    /// Another version still gets this side's Hello, so it can say the versions differ
    /// (before, it only saw the connection end), and nothing after it but the End.
    #[test]
    fn the_phone_hears_our_version_when_it_differs() {
        let _serial = lock(&SERIAL);
        let (online, phone) = host_with(netlink::PROTOCOL - 1, Arc::new(Fake::default()));
        let mut reader = BufReader::new(phone);
        match netlink::read(&mut reader).unwrap() {
            Message::Hello { protocol, name, .. } => assert_eq!((protocol, name.as_str()), (netlink::PROTOCOL, "PC")),
            other => panic!("esperava o Hello, veio {other:?}"),
        }
        assert_eq!(netlink::read(&mut reader).unwrap(), Message::End, "no options for an older version");
        wait("recusa", || online.status().ended);
        assert_eq!(online.status().state, State::OtherProtocol { protocol: netlink::PROTOCOL - 1 });
        online.stop();
    }

    /// An option changed on either side during the game: both compare again, and the keys that
    /// differed stay for the desync message.
    #[test]
    fn options_changed_during_the_game_are_compared_again() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let dir = std::env::temp_dir().join(format!("anyconsole-online-opts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let state_file = dir.join("state.bin");
        let fake = Arc::new(Fake { state_file: state_file.clone(), ..Fake::default() });
        let link = Link {
            mode: Mode::Host { port },
            game: "G".into(),
            name: "PC".into(),
            core: "c@1".into(),
            state_file,
            delay: Some(2),
            window: 8,
            options: opts(&[("region", "NTSC"), ("bios", "on")]),
        };
        let online = Online::start(link, fake);
        let mut phone = connect_to(port);
        netlink::write(&mut phone, &Message::Hello { protocol: netlink::PROTOCOL, core: "c".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        netlink::write(&mut phone, &Message::Options { options: opts(&[("region", "NTSC"), ("bios", "on")]) }).unwrap();
        let mut reader = BufReader::new(phone.try_clone().unwrap());
        wait("jogando", || online.status().playing);
        assert_eq!(online.status().options, vec![], "the same options: no warning");

        // The phone changes one: a second Options during the game.
        netlink::write(&mut phone, &Message::Options { options: opts(&[("region", "PAL"), ("bios", "on")]) }).unwrap();
        let region = OptionDiff { key: "region".into(), here: "NTSC".into(), there: "PAL".into() };
        wait("diferença", || online.status().options == vec![region.clone()]);
        // And back: the warning goes, the key stays for a desync.
        netlink::write(&mut phone, &Message::Options { options: opts(&[("region", "NTSC"), ("bios", "on")]) }).unwrap();
        wait("igual de novo", || online.status().options.is_empty());
        assert_eq!(online.status().differed, vec!["region".to_string()]);

        // This side changes one: the phone gets the whole list again.
        online.set_options(opts(&[("region", "NTSC"), ("bios", "off")]));
        let sent = loop {
            match netlink::read(&mut reader).unwrap() {
                Message::Options { options } if options.len() == 2 && options[1].1 == "off" => break options,
                _ => {}
            }
        };
        assert_eq!(sent, opts(&[("region", "NTSC"), ("bios", "off")]));
        let bios = OptionDiff { key: "bios".into(), here: "off".into(), there: "on".into() };
        wait("diferença daqui", || online.status().options == vec![bios.clone()]);
        assert_eq!(online.status().differed, vec!["region".to_string(), "bios".to_string()]);
        assert!(online.status().playing, "a warning, never a stop");

        online.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The corehost's error reaches the status with its code (the shell has a text for it).
    #[test]
    fn corehost_refusal_keeps_the_code() {
        let _serial = lock(&SERIAL);
        let refuse = CoreError::new(crate::protocol::ErrorCode::NoStates, "retro_serialize failed");
        let (online, _phone) = host_with(netlink::PROTOCOL, Arc::new(Fake { refuse: Some(refuse.clone()), ..Fake::default() }));
        wait("falha", || online.status().ended);
        assert_eq!(online.status().state, State::StartFailed(refuse));
        assert!(!online.status().playing);
        online.stop();
    }

    #[test]
    fn the_other_side_leaving_is_a_lost_connection() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let link = Link { mode: Mode::Host { port }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: Some(2), window: 8, options: Vec::new() };
        let online = Online::start(link, Arc::new(Fake::default()));
        wait("esperando", || online.status().state == State::Waiting { port });
        drop(connect_to(port));
        wait("queda", || online.status().ended);
        assert!(matches!(online.status().state, State::Lost { .. }), "{:?}", online.status());
        online.stop();
    }

    #[test]
    fn stopping_says_stopped() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let link = Link { mode: Mode::Host { port }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: Some(2), window: 8, options: Vec::new() };
        let online = Online::start(link, Arc::new(Fake::default()));
        wait("esperando", || online.status().state == State::Waiting { port });
        let status = Arc::clone(&online.status);
        online.stop();
        let s = lock(&status).clone();
        assert!(s.ended);
        assert_eq!(s.state, State::Stopped);
    }

    /// One PC hosting and one joining, each with its own fake corehost and state file.
    fn two_pcs(name: &str, host_core: &str, join_core: &str) -> (Online, Arc<Fake>, Online, Arc<Fake>, PathBuf) {
        let port = free_port();
        let dir = std::env::temp_dir().join(format!("anyconsole-online-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pc = |mode: Mode, who: &str, core: &str, fake: &Arc<Fake>| Link {
            mode,
            game: "G".into(),
            name: who.into(),
            core: core.into(),
            state_file: fake.state_file.clone(),
            delay: None,
            window: 8,
            options: opts(&[("region", "NTSC")]),
        };
        let host_fake = Arc::new(Fake { state_file: dir.join("host.bin"), ..Fake::default() });
        let join_fake = Arc::new(Fake { state_file: dir.join("join.bin"), ..Fake::default() });
        let host = Online::start(pc(Mode::Host { port }, "PC A", host_core, &host_fake), host_fake.clone());
        wait("esperando", || host.status().state == State::Waiting { port });
        let join = Online::start(pc(Mode::Join { addr: format!("127.0.0.1:{port}") }, "PC B", join_core, &join_fake), join_fake.clone());
        (host, host_fake, join, join_fake, dir)
    }

    /// Neither PC speaks first by itself when it listens: the one that joins does, and both play.
    #[test]
    fn two_pcs_play_together() {
        let _serial = lock(&SERIAL);
        let (host, host_fake, join, join_fake, dir) = two_pcs("pcs", "mgba@0.10.3", "mgba@0.10.3");
        let end = Instant::now() + Duration::from_secs(20);
        while !(host.status().playing && join.status().playing) {
            assert!(Instant::now() < end, "{:?} / {:?}", host.status(), join.status());
            assert!(!host.status().ended && !join.status().ended, "{:?} / {:?}", host.status(), join.status());
            std::thread::sleep(Duration::from_millis(10));
        }
        wait("jogando", || matches!(host.status().state, State::Playing { ref peer, .. } if peer == "PC B"));
        wait("jogando", || matches!(join.status().state, State::Playing { ref peer, .. } if peer == "PC A"));
        assert!(lock(&host_fake.log).iter().any(|l| l.starts_with("net-start 2 0 ") && l.contains(" host ")));
        assert!(lock(&join_fake.log).iter().any(|l| l.starts_with("net-start 2 1 ") && l.contains(" guest ")));
        assert_eq!(std::fs::read(&join_fake.state_file).unwrap(), [1, 2, 3], "the host's state reached the guest");
        assert_eq!(host.status().options, vec![]);
        join.stop();
        wait("fim", || host.status().ended);
        assert_eq!(host.status().state, State::PeerLeft { peer: "PC B".into() });
        host.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two PCs run the same builds, so the core and its version must match; each side says why.
    #[test]
    fn two_pcs_with_other_cores_are_refused() {
        let _serial = lock(&SERIAL);
        let (host, host_fake, join, join_fake, dir) = two_pcs("cores", "mgba@0.10.3", "mgba@0.9.0");
        wait("recusa", || host.status().ended && join.status().ended);
        assert_eq!(host.status().state, State::OtherCore { peer: "PC B".into(), theirs: "mgba@0.9.0".into(), ours: "mgba@0.10.3".into() });
        assert_eq!(join.status().state, State::OtherCore { peer: "PC A".into(), theirs: "mgba@0.10.3".into(), ours: "mgba@0.9.0".into() });
        assert!(lock(&host_fake.log).is_empty(), "nada de começar o jogo: {:?}", lock(&host_fake.log));
        assert!(lock(&join_fake.log).is_empty(), "nada de começar o jogo: {:?}", lock(&join_fake.log));
        host.stop();
        join.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A hand-made phone that listens and speaks at once, as `NetLink.talk` does.
    fn phone_host() -> (TcpListener, Online, Arc<Fake>, PathBuf) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let dir = std::env::temp_dir().join(format!("anyconsole-online-phone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = Arc::new(Fake { state_file: dir.join("state.bin"), ..Fake::default() });
        let link = Link {
            mode: Mode::Join { addr: format!("127.0.0.1:{port}") },
            game: "G".into(),
            name: "PC".into(),
            core: "mgba@0.10.3".into(),
            state_file: fake.state_file.clone(),
            delay: None,
            window: 8,
            options: Vec::new(),
        };
        let online = Online::start(link, fake.clone());
        (listener, online, fake, dir)
    }

    /// Joining a phone: it speaks first and gets its own core back, as before.
    #[test]
    fn joins_a_phone() {
        let _serial = lock(&SERIAL);
        let (listener, online, fake, dir) = phone_host();
        let (mut phone, _) = listener.accept().unwrap();
        phone.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        netlink::write(&mut phone, &Message::Hello { protocol: netlink::PROTOCOL, core: "mgba@1".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        netlink::write(&mut phone, &Message::Options { options: Vec::new() }).unwrap();
        let mut reader = BufReader::new(phone.try_clone().unwrap());
        match netlink::read(&mut reader).unwrap() {
            Message::Hello { core, name, .. } => assert_eq!((core.as_str(), name.as_str()), ("mgba@1", "PC"), "the phone's own core"),
            other => panic!("esperava o Hello, veio {other:?}"),
        }
        assert_eq!(netlink::read(&mut reader).unwrap(), Message::Options { options: Vec::new() });
        netlink::write(&mut phone, &Message::Begin { players: 2, input_delay: 1, window: 8, token: 5, state: vec![9] }).unwrap();
        wait("jogando", || matches!(online.status().state, State::Playing { ref peer, .. } if peer == "Phone"));
        assert!(lock(&fake.log).iter().any(|l| l.starts_with("net-start 2 1 1 8 guest ")));
        online.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone that speaks only after the PC stopped waiting has already refused the PC's core.
    #[test]
    fn a_phone_heard_after_speaking_first_is_too_late() {
        let _serial = lock(&SERIAL);
        let (listener, online, fake, dir) = phone_host();
        let (mut phone, _) = listener.accept().unwrap();
        phone.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let mut reader = BufReader::new(phone.try_clone().unwrap());
        match netlink::read(&mut reader).unwrap() {
            Message::Hello { core, .. } => assert_eq!(core, "pc:mgba@0.10.3", "nothing heard: this side speaks first"),
            other => panic!("esperava o Hello, veio {other:?}"),
        }
        netlink::write(&mut phone, &Message::Hello { protocol: netlink::PROTOCOL, core: "mgba@1".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        wait("recusa", || online.status().ended);
        assert_eq!(online.status().state, State::NoHello);
        assert!(lock(&fake.log).is_empty(), "nada de começar o jogo: {:?}", lock(&fake.log));
        online.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_address_says_so() {
        let link = Link { mode: Mode::Join { addr: " 192.168.1.13:port ".into() }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: None, window: 8, options: Vec::new() };
        let online = Online::start(link, Arc::new(Fake::default()));
        wait("endereço", || online.status().ended);
        assert!(matches!(online.status().state, State::BadAddress { ref addr, .. } if addr == "192.168.1.13:port"), "{:?}", online.status());
        online.stop();
    }

    #[test]
    fn nobody_listening_is_cant_connect() {
        let _serial = lock(&SERIAL);
        let port = free_port();
        let addr = format!("127.0.0.1:{port}");
        let link = Link { mode: Mode::Join { addr: addr.clone() }, game: "G".into(), name: "PC".into(), core: "c@1".into(), state_file: PathBuf::new(), delay: None, window: 8, options: Vec::new() };
        let online = Online::start(link, Arc::new(Fake::default()));
        wait("conexão recusada", || online.status().ended);
        assert!(matches!(online.status().state, State::CantConnect { addr: ref a, .. } if *a == addr), "{:?}", online.status());
        online.stop();
    }
}
