// SPDX-License-Identifier: MPL-2.0
//! A whole online game over a bad network, simulated: two `NetSession`s, each with a game whose
//! state depends on every pad, talking through `padlink`'s `Outbox` and `Inbox` over a "TCP" path
//! and a "UDP" path (protocol 3, see `docs/netplay-rollback.md`).
//!
//! No sockets, threads or sleeps: the clock counts frames and a seeded generator decides what the
//! network does, so a failure comes back the same with the same seed.

use std::collections::{BTreeMap, VecDeque};

use anyconsole_retro::netplay::{AXES, AdvanceResult, Emulator, PadInput};
use anyconsole_retro::netsession::NetSession;
use anyconsole_winhost::padlink::{Datagram, Inbox, Outbox};

/// What the Windows and Android hosts use.
const DELAY: u32 = 2;
const WINDOW: u32 = 8;
/// Ten seconds of play.
const TICKS: u32 = 600;
/// Frames a lost TCP segment holds everything behind it (300 ms or more on Windows).
const RETRANSMIT: u32 = 20;
const TOKEN: i64 = 0x0A11_C0DE;
const SEEDS: [u64; 5] = [1, 2, 3, 0xDEAD_BEEF, 20_261_212];

/// SplitMix64: small, and the same numbers on every machine.
struct Rng(u64);

impl Rng {
    fn new(seed: u64, stream: u64) -> Rng {
        Rng(seed ^ stream.wrapping_mul(0xA076_1D64_78BD_642F))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn percent(&mut self, chance: u32) -> bool {
        self.next() % 100 < u64::from(chance)
    }

    /// 0..=max.
    fn upto(&mut self, max: u32) -> u32 {
        (self.next() % (u64::from(max) + 1)) as u32
    }
}

/// How bad the network is. Loss counts for both paths.
#[derive(Clone, Copy, Debug)]
struct Network {
    /// Frames each way.
    latency: u32,
    /// Up to this many frames more, per packet (datagrams overtake each other).
    jitter: u32,
    loss: u32,
    /// Datagrams that arrive twice.
    duplicate: u32,
    /// A firewall: every datagram is lost.
    udp_blocked: bool,
    /// Frames `[from, to)` when nothing gets through.
    outage: Option<(u32, u32)>,
}

impl Network {
    fn down(&self, at: u32) -> bool {
        self.outage.is_some_and(|(from, to)| (from..to).contains(&at))
    }

    /// What the network turns into for the end of a run, so both sides can catch up.
    fn clean(&self) -> Network {
        Network { latency: 1, jitter: 0, loss: 0, duplicate: 0, udp_blocked: self.udp_blocked, outage: None }
    }
}

/// Never loses, but a lost segment is sent again later and everything behind it waits.
struct Tcp {
    rng: Rng,
    last: u32,
    /// (arrives on frame, first line's number, text)
    flight: VecDeque<(u32, i32, String)>,
}

impl Tcp {
    fn send(&mut self, net: &Network, now: u32, first: i32, text: String) {
        let mut at = now + net.latency + self.rng.upto(net.jitter);
        if self.rng.percent(net.loss) {
            at += RETRANSMIT;
        }
        // On the wire during the outage: lost, and sent again once the link is back.
        if let Some((from, to)) = net.outage
            && now < to
            && at >= from
        {
            at = at.max(to + net.latency);
        }
        at = at.max(self.last);
        self.last = at;
        self.flight.push_back((at, first, text));
    }

    fn arrived(&mut self, now: u32) -> Vec<(i32, String)> {
        let mut out = Vec::new();
        while self.flight.front().is_some_and(|&(at, _, _)| at <= now) {
            let (_, first, text) = self.flight.pop_front().unwrap();
            out.push((first, text));
        }
        out
    }
}

/// Loses, delays, reorders and duplicates.
struct Udp {
    rng: Rng,
    /// (arrives on frame, bytes)
    flight: Vec<(u32, Vec<u8>)>,
}

impl Udp {
    fn send(&mut self, net: &Network, now: u32, bytes: Vec<u8>) {
        let copies = if self.rng.percent(net.duplicate) { 2 } else { 1 };
        for _ in 0..copies {
            if net.udp_blocked || self.rng.percent(net.loss) {
                continue;
            }
            let at = now + net.latency + self.rng.upto(net.jitter);
            if net.down(now) || net.down(at) {
                continue;
            }
            self.flight.push((at, bytes.clone()));
        }
    }

    fn arrived(&mut self, now: u32) -> Vec<Vec<u8>> {
        let (mut due, later): (Vec<_>, Vec<_>) = self.flight.drain(..).partition(|(at, _)| *at <= now);
        self.flight = later;
        due.sort_by_key(|(at, _)| *at);
        due.into_iter().map(|(_, bytes)| bytes).collect()
    }
}

/// A game whose state depends on every pad of every frame, in order (axes too).
#[derive(Default)]
struct Game(u64);

impl Emulator for Game {
    fn save(&mut self, buf: &mut Vec<u8>) -> bool {
        buf.extend_from_slice(&self.0.to_le_bytes());
        true
    }
    fn load(&mut self, buf: &[u8]) -> bool {
        match <[u8; 8]>::try_from(buf) {
            Ok(b) => {
                self.0 = u64::from_le_bytes(b);
                true
            }
            Err(_) => false,
        }
    }
    fn advance(&mut self, inputs: &[PadInput]) {
        for (i, p) in inputs.iter().enumerate() {
            self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(p.buttons) + 1 + i as u64);
            for a in p.axes {
                self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(a.to_bits()));
            }
        }
    }
    fn set_quiet(&mut self, _: bool) {}
}

/// One device: the core's session and game, and the shell's numbering of the pad lines.
struct Side {
    net: NetSession,
    game: Game,
    outbox: Outbox,
    inbox: Inbox,
    pad: PadInput,
    frames: u32,
    /// This side's pads by frame, read from its own `I` lines.
    sent: BTreeMap<u32, PadInput>,
    fingerprints: u32,
    desyncs: Vec<String>,
}

impl Side {
    fn new(player: usize) -> Side {
        Side {
            net: NetSession::new(2, player, DELAY, WINDOW),
            game: Game::default(),
            outbox: Outbox::default(),
            inbox: Inbox::default(),
            pad: PadInput::default(),
            frames: 0,
            sent: BTreeMap::new(),
            fingerprints: 0,
            desyncs: Vec::new(),
        }
    }

    /// What the shell gives the core, as `Pads::from_tcp` and `Pads::poll` do.
    fn receive(&mut self, tcp: Vec<(i32, String)>, udp: Vec<Vec<u8>>) {
        let mut text = String::new();
        for (first, lines) in tcp {
            let lines: Vec<&str> = lines.split('\n').filter(|l| !l.is_empty()).collect();
            text += &self.inbox.accept(first, &lines);
        }
        for bytes in udp {
            let d = Datagram::decode(&bytes).expect("only our own datagrams are on this wire");
            if d.token == TOKEN {
                text += &self.inbox.accept(d.first, &d.lines);
            }
        }
        if !text.is_empty() {
            self.net.push(&text);
        }
    }

    /// One frame of the core. A stall is a frame the player sees frozen.
    fn step(&mut self, rng: &mut Rng) -> bool {
        if rng.percent(30) {
            let mut axes = [0.0; AXES];
            for a in axes.iter_mut() {
                *a = rng.upto(8) as f32 / 4.0 - 1.0;
            }
            self.pad = PadInput { buttons: rng.upto(0xFFF), axes };
        }
        self.net.local_pad = self.pad;
        let advanced = matches!(self.net.step(&mut self.game), AdvanceResult::Advanced(_));
        self.frames += u32::from(advanced);
        advanced
    }

    /// What the core said, as `online.rs` sends it: `D` stays here, the rest is numbered and goes
    /// by TCP, and the newest lines by UDP.
    fn send(&mut self, net: &Network, now: u32, tcp: &mut Tcp, udp: &mut Udp) {
        let said = self.net.pull();
        let mut wire = Vec::new();
        for line in said.lines() {
            if line.starts_with("D ") {
                self.desyncs.push(line.to_owned());
                continue;
            }
            if line.starts_with("C ") {
                self.fingerprints += 1;
            }
            if let Some((frame, pad)) = parse_i(line) {
                assert!(self.sent.insert(frame, pad).is_none(), "frame {frame} sent twice");
            }
            wire.push(line.to_owned());
        }
        if wire.is_empty() {
            return;
        }
        let (first, text) = self.outbox.add(&wire);
        tcp.send(net, now, first, text);
        let (first, lines) = self.outbox.newest();
        udp.send(net, now, Datagram { token: TOKEN, first, lines }.encode());
    }
}

/// `I <player> <frame> <buttons> <a0> .. <a5>`.
fn parse_i(line: &str) -> Option<(u32, PadInput)> {
    let mut words = line.strip_prefix("I ")?.split_ascii_whitespace().skip(1);
    let frame = words.next()?.parse().ok()?;
    let buttons = words.next()?.parse().ok()?;
    let mut axes = [0.0; AXES];
    for a in axes.iter_mut() {
        *a = f32::from_bits(words.next()?.parse().ok()?);
    }
    Some((frame, PadInput { buttons, axes }))
}

struct Outcome {
    /// Frames either side saw frozen during the bad part.
    stalls: u32,
    frames: [u32; 2],
}

/// Plays `TICKS` frames over `bad`, then lets both sides catch up over a clean link to the same
/// frame, and checks they end with the same state as one game that always knew every pad.
fn play(seed: u64, bad: Network) -> Outcome {
    let label = format!("seed {seed}, {bad:?}");
    let mut sides = [Side::new(0), Side::new(1)];
    let mut tcp = [Tcp { rng: Rng::new(seed, 1), last: 0, flight: VecDeque::new() }, Tcp { rng: Rng::new(seed, 2), last: 0, flight: VecDeque::new() }];
    let mut udp = [Udp { rng: Rng::new(seed, 3), flight: Vec::new() }, Udp { rng: Rng::new(seed, 4), flight: Vec::new() }];
    let mut pads = [Rng::new(seed, 5), Rng::new(seed, 6)];

    let mut stalls = 0;
    let mut target = None;
    let mut now = 0;
    loop {
        if now == TICKS {
            target = Some(sides[0].frames.max(sides[1].frames));
        }
        let net = if now < TICKS { bad } else { bad.clean() };
        if let Some(target) = target {
            let quiet = tcp.iter().all(|t| t.flight.is_empty()) && udp.iter().all(|u| u.flight.is_empty());
            if quiet && sides.iter().all(|s| s.frames == target) {
                break;
            }
            assert!(now < TICKS + 300, "{label}: the sides never caught up ({} and {} of {target})", sides[0].frames, sides[1].frames);
        }
        for s in 0..2 {
            let other = 1 - s;
            let side = &mut sides[s];
            side.receive(tcp[other].arrived(now), udp[other].arrived(now));
            if target.is_none_or(|t| side.frames < t) && !side.step(&mut pads[s]) && now < TICKS {
                stalls += 1;
            }
            side.send(&net, now, &mut tcp[s], &mut udp[s]);
        }
        now += 1;
    }
    let target = target.unwrap();

    // Every pad of both sides is in: one more frame replays any wrong guess and runs on real pads.
    for s in 0..2 {
        assert!(sides[s].step(&mut pads[s]), "{label}: side {s} stalled with every pad in");
        sides[s].send(&bad.clean(), now, &mut tcp[s], &mut udp[s]);
    }

    let mut reference = Game::default();
    for frame in 0..=target {
        let pad = |s: usize| {
            if frame < DELAY {
                PadInput::default()
            } else {
                *sides[s].sent.get(&frame).unwrap_or_else(|| panic!("{label}: side {s} never sent frame {frame}"))
            }
        };
        reference.advance(&[pad(0), pad(1)]);
    }
    for (s, side) in sides.iter().enumerate() {
        assert_eq!(side.desyncs, Vec::<String>::new(), "{label}: side {s} reported a desync");
        // Without fingerprints a desync could not have been seen.
        assert!(side.fingerprints >= 2, "{label}: side {s} sent {} fingerprints", side.fingerprints);
        assert_eq!(side.game.0, reference.0, "{label}: side {s} ended on another state than the game with every pad");
    }
    Outcome { stalls, frames: [sides[0].frames, sides[1].frames] }
}

const CLEAN: Network = Network { latency: 3, jitter: 0, loss: 0, duplicate: 0, udp_blocked: false, outage: None };
const LOSSY: Network = Network { latency: 3, jitter: 1, loss: 2, ..CLEAN };
const AWFUL: Network = Network { latency: 3, jitter: 6, loss: 20, duplicate: 5, ..CLEAN };

#[test]
fn a_clean_link_never_waits() {
    for seed in SEEDS {
        let out = play(seed, CLEAN);
        assert_eq!(out.stalls, 0, "seed {seed}");
        assert_eq!(out.frames, [TICKS + 1; 2], "seed {seed}");
    }
}

#[test]
fn two_percent_loss_stays_in_step() {
    for seed in SEEDS {
        play(seed, LOSSY);
    }
}

#[test]
fn twenty_percent_loss_with_jitter_and_reordering_stays_in_step() {
    for seed in SEEDS {
        play(seed, AWFUL);
    }
}

#[test]
fn with_udp_blocked_tcp_alone_carries_the_game() {
    for seed in SEEDS {
        play(seed, Network { udp_blocked: true, ..LOSSY });
    }
}

#[test]
fn a_one_second_outage_recovers() {
    let outage = Network { outage: Some((300, 360)), ..LOSSY };
    for seed in SEEDS {
        let out = play(seed, outage);
        // Both sides froze through most of it: the outage did happen.
        assert!(out.stalls >= 80, "seed {seed}: only {} frames waited", out.stalls);
    }
}

/// Why the pads also go by UDP: a lost TCP segment holds every line behind it, a lost datagram
/// costs nothing because the next one repeats the same lines.
#[test]
fn with_twenty_percent_loss_udp_waits_less_than_tcp_alone() {
    for seed in SEEDS {
        let both = play(seed, AWFUL);
        let tcp = play(seed, Network { udp_blocked: true, ..AWFUL });
        assert!(tcp.stalls > 0, "seed {seed}: TCP alone never waited");
        assert!(both.stalls < tcp.stalls, "seed {seed}: {} frames waited with UDP, {} with TCP alone", both.stalls, tcp.stalls);
    }
}
