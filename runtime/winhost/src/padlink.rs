// SPDX-License-Identifier: MPL-2.0
//! The pad lines of a game together, numbered so they can travel two ways at once (the
//! Windows end of `NetLines.kt`).
//!
//! Every line the core sends (`I` pads, `C` fingerprints) gets a sequence number. It goes
//! over the TCP connection ([`crate::netlink::Message::Lines`]), which always delivers it
//! but holds everything behind a lost packet until it is sent again (300 ms or more on
//! Windows), and in a UDP datagram on the same port number that repeats the newest lines,
//! so one lost datagram costs nothing: the next one carries the same lines. The other side
//! keeps whichever copy comes first ([`Inbox`]). Without UDP (a firewall) TCP alone still
//! carries the game.
//!
//! A datagram: `ACU1`, the game's token (i64, from `Begin`), the first line's number (i32),
//! all big-endian, then the lines as UTF-8 joined by `\n`.

use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, VecDeque};
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::net::{SocketAddr, UdpSocket};

const MAGIC: [u8; 4] = *b"ACU1";
const HEADER: usize = 16;
/// The most lines and text bytes one datagram repeats (well under a 1500-byte packet).
pub const MAX_LINES: usize = 32;
pub const MAX_TEXT: usize = 1100;
/// Lines that came early and wait for the ones before them.
const MAX_WAITING: usize = 8192;

/// Numbers the lines this side sends and keeps the newest for the next datagram.
#[derive(Default)]
pub struct Outbox {
    next: i32,
    recent: VecDeque<String>,
}

impl Outbox {
    /// Numbers `lines` (non-empty, without '\n'); returns the first number and the text for TCP.
    pub fn add(&mut self, lines: &[String]) -> (i32, String) {
        let first = self.next;
        let mut text = String::new();
        for line in lines {
            text.push_str(line);
            text.push('\n');
            self.recent.push_back(line.clone());
            if self.recent.len() > MAX_LINES {
                self.recent.pop_front();
            }
        }
        self.next += lines.len() as i32;
        (first, text)
    }

    /// The newest lines that fit in one datagram: the number of the first and the lines.
    pub fn newest(&self) -> (i32, Vec<String>) {
        let (mut bytes, mut take) = (0, 0);
        for line in self.recent.iter().rev() {
            let size = line.len() + 1;
            if take > 0 && bytes + size > MAX_TEXT {
                break;
            }
            bytes += size;
            take += 1;
        }
        let lines = self.recent.iter().skip(self.recent.len() - take).cloned().collect();
        (self.next - take as i32, lines)
    }
}

/// Lines from the other side, from TCP and UDP, put back in order: each one is handed on
/// once, after every line before it.
#[derive(Default)]
pub struct Inbox {
    expected: i64,
    waiting: BTreeMap<i64, String>,
}

impl Inbox {
    /// Lines numbered from `first`; returns the text that can go to the core now ("" if none).
    pub fn accept<S: AsRef<str>>(&mut self, first: i32, lines: &[S]) -> String {
        for (i, line) in lines.iter().enumerate() {
            let n = i64::from(first) + i as i64;
            let line = line.as_ref();
            if n >= self.expected && !line.is_empty() {
                self.waiting.entry(n).or_insert_with(|| line.to_owned());
            }
        }
        let mut out = String::new();
        while let Some(line) = self.waiting.remove(&self.expected) {
            out.push_str(&line);
            out.push('\n');
            self.expected += 1;
        }
        while self.waiting.len() > MAX_WAITING {
            self.waiting.pop_last();
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Datagram {
    pub token: i64,
    pub first: i32,
    pub lines: Vec<String>,
}

impl Datagram {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + MAX_TEXT);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&self.token.to_be_bytes());
        out.extend_from_slice(&self.first.to_be_bytes());
        out.extend_from_slice(self.lines.join("\n").as_bytes());
        out
    }

    /// `None` for anything that isn't one of ours.
    pub fn decode(bytes: &[u8]) -> Option<Datagram> {
        if bytes.len() < HEADER || bytes.len() > HEADER + MAX_TEXT + 512 || bytes[..4] != MAGIC {
            return None;
        }
        let token = i64::from_be_bytes(bytes[4..12].try_into().ok()?);
        let first = i32::from_be_bytes(bytes[12..16].try_into().ok()?);
        if first < 0 {
            return None;
        }
        let text = String::from_utf8_lossy(&bytes[HEADER..]);
        let lines = if text.is_empty() { Vec::new() } else { text.split('\n').map(str::to_owned).collect() };
        Some(Datagram { token, first, lines })
    }
}

/// A new game's token: random, so datagrams of an earlier game don't count.
pub fn new_token() -> i64 {
    RandomState::new().build_hasher().finish() as i64
}

/// Both ways of one game's pads: the UDP socket (none if it couldn't open: TCP only),
/// the numbering and the reordering. Polled from the play loop, never blocks.
pub struct Pads {
    udp: Option<UdpSocket>,
    /// Where datagrams go: the host learns it from the guest's first one.
    peer: Option<SocketAddr>,
    hosting: bool,
    token: i64,
    outbox: Outbox,
    inbox: Inbox,
    /// Datagrams received (for the log).
    pub received: u32,
}

impl Pads {
    /// The listening side: UDP on the same port as its TCP.
    pub fn host(port: u16) -> Pads {
        Pads::new(UdpSocket::bind(("0.0.0.0", port)).ok(), None, true)
    }

    /// The connecting side: sends to the address it connected to by TCP.
    pub fn guest(tcp_peer: SocketAddr) -> Pads {
        let any: SocketAddr = if tcp_peer.is_ipv4() { ([0, 0, 0, 0], 0).into() } else { (std::net::Ipv6Addr::UNSPECIFIED, 0).into() };
        Pads::new(UdpSocket::bind(any).ok(), Some(tcp_peer), false)
    }

    /// TCP only (tests, or when UDP is not wanted).
    pub fn tcp_only() -> Pads {
        Pads::new(None, None, false)
    }

    fn new(udp: Option<UdpSocket>, peer: Option<SocketAddr>, hosting: bool) -> Pads {
        let udp = udp.filter(|s| s.set_nonblocking(true).is_ok());
        Pads { udp, peer, hosting, token: 0, outbox: Outbox::default(), inbox: Inbox::default(), received: 0 }
    }

    pub fn has_udp(&self) -> bool {
        self.udp.is_some()
    }

    /// A game starts: lines are numbered from 0 again. The guest's first (empty) datagram
    /// tells the host where to send its own.
    pub fn start(&mut self, token: i64) {
        self.token = token;
        self.outbox = Outbox::default();
        self.inbox = Inbox::default();
        self.send_datagram();
    }

    /// Numbers the core's lines and sends the newest by UDP; returns what goes by TCP.
    pub fn send(&mut self, lines: &[String]) -> (i32, String) {
        let out = self.outbox.add(lines);
        self.send_datagram();
        out
    }

    fn send_datagram(&self) {
        if let (Some(udp), Some(peer)) = (&self.udp, self.peer) {
            let (first, lines) = self.outbox.newest();
            let _ = udp.send_to(&Datagram { token: self.token, first, lines }.encode(), peer);
        }
    }

    /// Lines that came by TCP; returns what can go to the core now.
    pub fn from_tcp(&mut self, first: i32, text: &str) -> String {
        let lines: Vec<&str> = text.split('\n').filter(|l| !l.is_empty()).collect();
        self.inbox.accept(first, &lines)
    }

    /// Reads every datagram waiting; returns what can go to the core now.
    pub fn poll(&mut self) -> io::Result<String> {
        let Some(udp) = &self.udp else { return Ok(String::new()) };
        let mut out = String::new();
        let mut buf = [0u8; 4096];
        loop {
            match udp.recv_from(&mut buf) {
                Ok((n, from)) => {
                    let Some(d) = Datagram::decode(&buf[..n]) else { continue };
                    if d.token != self.token {
                        continue;
                    }
                    if self.hosting {
                        self.peer = Some(from);
                    }
                    self.received += 1;
                    out.push_str(&self.inbox.accept(d.first, &d.lines));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(out),
                // Windows reports an ICMP "port unreachable" from an earlier send as a reset: not fatal.
                Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_datagram_is_the_bytes_the_phone_reads() {
        // The same bytes are checked in NetLinesTest.kt.
        let d = Datagram { token: 0x0102030405060708, first: 5, lines: vec!["I 1 2 3".into(), "C 60 9".into()] };
        let mut want = vec![0x41, 0x43, 0x55, 0x31, 1, 2, 3, 4, 5, 6, 7, 8, 0, 0, 0, 5];
        want.extend_from_slice(b"I 1 2 3\nC 60 9");
        assert_eq!(d.encode(), want);
        assert_eq!(Datagram::decode(&want), Some(d));
        let empty = Datagram { token: 9, first: 0, lines: vec![] };
        assert_eq!(Datagram::decode(&empty.encode()), Some(empty));
    }

    #[test]
    fn anything_else_is_not_a_datagram() {
        assert_eq!(Datagram::decode(&[0; 3]), None);
        assert_eq!(Datagram::decode(&[0; 20]), None);
        let mut bad = Datagram { token: 1, first: 0, lines: vec!["x".into()] }.encode();
        bad[0] = 0;
        assert_eq!(Datagram::decode(&bad), None);
    }

    #[test]
    fn the_inbox_hands_each_line_on_once_and_in_order() {
        let mut inbox = Inbox::default();
        assert_eq!(inbox.accept(2, &["c"]), "");
        assert_eq!(inbox.accept(0, &["a", "b"]), "a\nb\nc\n");
        assert_eq!(inbox.accept(0, &["a", "b", "c"]), "");
        assert_eq!(inbox.accept(1, &["b", "c", "d"]), "d\n");
    }

    #[test]
    fn the_outbox_repeats_the_newest_lines_that_fit() {
        let mut out = Outbox::default();
        assert_eq!(out.newest(), (0, vec![]));
        assert_eq!(out.add(&["a".into(), "b".into()]), (0, "a\nb\n".into()));
        assert_eq!(out.add(&["c".into()]), (2, "c\n".into()));
        assert_eq!(out.newest(), (0, vec!["a".into(), "b".into(), "c".into()]));
        for i in 0..100 {
            out.add(&[format!("I 1 {i} 0 0 0 0 0 0 0")]);
        }
        let (first, lines) = out.newest();
        assert_eq!(lines.len(), MAX_LINES);
        assert_eq!(lines.last().unwrap(), "I 1 99 0 0 0 0 0 0 0");
        assert_eq!(first, 103 - MAX_LINES as i32);
        assert!(Datagram { token: 0, first, lines }.encode().len() <= HEADER + MAX_TEXT);
    }

    /// Two ends on this machine: the host learns the guest's address from its first datagram,
    /// and a line goes each way by UDP alone.
    #[test]
    fn two_ends_trade_lines_by_udp() {
        let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = probe.local_addr().unwrap().port();
        drop(probe);
        let mut host = Pads::host(port);
        assert!(host.has_udp());
        let mut guest = Pads::guest(([127, 0, 0, 1], port).into());
        host.start(77);
        guest.start(77);
        let wait = |p: &mut Pads, want: &str| {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
            let mut got = String::new();
            while got != want {
                assert!(std::time::Instant::now() < end, "only got {got:?}");
                got.push_str(&p.poll().unwrap());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        // The host answers only once a datagram told it where the guest is.
        let (first, _) = guest.send(&["I 1 0 5 0 0 0 0 0 0".into()]);
        assert_eq!(first, 0);
        wait(&mut host, "I 1 0 5 0 0 0 0 0 0\n");
        host.send(&["I 0 0 7 0 0 0 0 0 0".into()]);
        wait(&mut guest, "I 0 0 7 0 0 0 0 0 0\n");
        // The same line by TCP later: already there.
        assert_eq!(guest.from_tcp(0, "I 0 0 7 0 0 0 0 0 0\n"), "");
        // Another game's datagrams don't count.
        let mut stranger = Pads::guest(([127, 0, 0, 1], port).into());
        stranger.start(5);
        stranger.send(&["I 1 1 9 0 0 0 0 0 0".into()]);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(host.poll().unwrap(), "");
    }
}
