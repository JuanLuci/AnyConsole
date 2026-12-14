// SPDX-License-Identifier: MPL-2.0
//! What two AnyConsoles say to each other over TCP: the same messages as
//! `NetMessage.kt` on Android (Java's `DataOutputStream`: big-endian, strings
//! as `writeUTF`), so a PC can play with a phone.
//!
//! A tag byte, then the fields. Who each side is ([`Message::Hello`]), the core
//! options it runs with ([`Message::Options`], right after the Hello) and the
//! round trip ([`Message::Ping`], [`Message::Pong`]); then, playing together,
//! the host's starting state ([`Message::Begin`]), the pads and fingerprints the
//! cores trade ([`Message::Lines`]; they also go by UDP, see [`crate::padlink`]) and the
//! end ([`Message::End`]).

use std::io::{self, Read, Write};

/// Bumped whenever the messages change (`NetMessage.PROTOCOL`).
pub const PROTOCOL: i32 = 4;
/// The biggest state `Begin` carries.
pub const MAX_STATE: usize = 48 << 20;
const MAX_LINES: usize = 256 << 10;
/// The most bytes an [`Message::Options`] carries after its size: what doesn't fit is left out
/// when writing, and a bigger one is refused when reading (before anything is allocated).
pub const MAX_OPTIONS: usize = 64 << 10;

const HELLO: u8 = 1;
const PING: u8 = 2;
const PONG: u8 = 3;
const BEGIN: u8 = 4;
const LINES: u8 = 5;
const END: u8 = 6;
const OPTIONS: u8 = 7;

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Hello { protocol: i32, core: String, game: String, name: String },
    Ping { n: i32, t: i64 },
    Pong { n: i32, t: i64 },
    /// `token` marks this game's UDP datagrams.
    Begin { players: i32, input_delay: i32, window: i32, token: i64, state: Vec<u8> },
    /// `first` is the number of the first line ([`crate::padlink::Outbox`]).
    Lines { first: i32, text: String },
    End,
    /// The key and the current value of every option the core declared (`get-options`), in the
    /// core's order. Sent right after the [`Message::Hello`]; see [`crate::online::differing_options`].
    Options { options: Vec<(String, String)> },
}

/// Java's modified UTF-8 (`DataOutputStream.writeUTF`): a length of two bytes, then
/// the text with NUL as `C0 80` and characters outside the BMP as two 3-byte surrogates.
fn write_utf(out: &mut impl Write, s: &str) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(s.len());
    for unit in s.encode_utf16() {
        match unit {
            0x0001..=0x007F => bytes.push(unit as u8),
            0x0000 | 0x0080..=0x07FF => {
                bytes.push(0xC0 | (unit >> 6) as u8);
                bytes.push(0x80 | (unit & 0x3F) as u8);
            }
            _ => {
                bytes.push(0xE0 | (unit >> 12) as u8);
                bytes.push(0x80 | ((unit >> 6) & 0x3F) as u8);
                bytes.push(0x80 | (unit & 0x3F) as u8);
            }
        }
    }
    let len = u16::try_from(bytes.len()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "string too long"))?;
    out.write_all(&len.to_be_bytes())?;
    out.write_all(&bytes)
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

fn read_utf(input: &mut impl Read) -> io::Result<String> {
    let mut len = [0u8; 2];
    input.read_exact(&mut len)?;
    let mut bytes = vec![0u8; u16::from_be_bytes(len) as usize];
    input.read_exact(&mut bytes)?;
    let mut units = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let cont = |k: usize| bytes.get(i + k).filter(|c| *c & 0xC0 == 0x80).map(|c| u16::from(*c & 0x3F));
        match b {
            0x00..=0x7F => {
                units.push(u16::from(b));
                i += 1;
            }
            0xC0..=0xDF => {
                units.push((u16::from(b & 0x1F) << 6) | cont(1).ok_or_else(|| bad("bad UTF"))?);
                i += 2;
            }
            0xE0..=0xEF => {
                units.push(
                    (u16::from(b & 0x0F) << 12) | (cont(1).ok_or_else(|| bad("bad UTF"))? << 6) | cont(2).ok_or_else(|| bad("bad UTF"))?,
                );
                i += 3;
            }
            _ => return Err(bad("bad UTF")),
        }
    }
    Ok(String::from_utf16_lossy(&units))
}

fn read_i32(input: &mut impl Read) -> io::Result<i32> {
    let mut b = [0u8; 4];
    input.read_exact(&mut b)?;
    Ok(i32::from_be_bytes(b))
}

fn read_i64(input: &mut impl Read) -> io::Result<i64> {
    let mut b = [0u8; 8];
    input.read_exact(&mut b)?;
    Ok(i64::from_be_bytes(b))
}

/// What follows an [`Message::Options`]'s size: the count, then each key and value as `writeUTF`.
/// An option that would take the body past [`MAX_OPTIONS`] is left out (and so is one too long
/// for `writeUTF`): the other side then has nothing to compare it with, which is no warning.
fn options_body(options: &[(String, String)]) -> Vec<u8> {
    let mut pairs = Vec::new();
    let mut count = 0i32;
    for (key, value) in options {
        let mut pair = Vec::new();
        if write_utf(&mut pair, key).is_err() || write_utf(&mut pair, value).is_err() || 4 + pairs.len() + pair.len() > MAX_OPTIONS {
            continue;
        }
        pairs.extend_from_slice(&pair);
        count += 1;
    }
    let mut body = count.to_be_bytes().to_vec();
    body.extend_from_slice(&pairs);
    body
}

fn read_options(input: &mut impl Read) -> io::Result<Vec<(String, String)>> {
    let size = usize::try_from(read_i32(input)?).ok().filter(|s| *s <= MAX_OPTIONS).ok_or_else(|| bad("options size"))?;
    let mut body = vec![0u8; size];
    input.read_exact(&mut body)?;
    let mut body = body.as_slice();
    let count = read_i32(&mut body)?;
    if count < 0 {
        return Err(bad("options count"));
    }
    let mut options = Vec::new();
    for _ in 0..count {
        // A count bigger than the body runs out of bytes here: an error, not a big allocation.
        options.push((read_utf(&mut body)?, read_utf(&mut body)?));
    }
    if !body.is_empty() {
        return Err(bad("options size"));
    }
    Ok(options)
}

/// Writes the message and flushes.
pub fn write(out: &mut impl Write, m: &Message) -> io::Result<()> {
    // One buffer, one write: the message never goes out in pieces.
    let mut buf = Vec::new();
    match m {
        Message::Hello { protocol, core, game, name } => {
            buf.push(HELLO);
            buf.extend_from_slice(&protocol.to_be_bytes());
            write_utf(&mut buf, core)?;
            write_utf(&mut buf, game)?;
            // The other side shows only 64 characters of it.
            write_utf(&mut buf, &name.chars().take(64).collect::<String>())?;
        }
        Message::Ping { n, t } | Message::Pong { n, t } => {
            buf.push(if matches!(m, Message::Ping { .. }) { PING } else { PONG });
            buf.extend_from_slice(&n.to_be_bytes());
            buf.extend_from_slice(&t.to_be_bytes());
        }
        Message::Begin { players, input_delay, window, token, state } => {
            buf.push(BEGIN);
            for v in [players, input_delay, window] {
                buf.extend_from_slice(&v.to_be_bytes());
            }
            buf.extend_from_slice(&token.to_be_bytes());
            buf.extend_from_slice(&(state.len() as i32).to_be_bytes());
            buf.extend_from_slice(state);
        }
        Message::Lines { first, text } => {
            buf.push(LINES);
            buf.extend_from_slice(&first.to_be_bytes());
            buf.extend_from_slice(&(text.len() as i32).to_be_bytes());
            buf.extend_from_slice(text.as_bytes());
        }
        Message::End => buf.push(END),
        Message::Options { options } => {
            buf.push(OPTIONS);
            let body = options_body(options);
            buf.extend_from_slice(&(body.len() as i32).to_be_bytes());
            buf.extend_from_slice(&body);
        }
    }
    out.write_all(&buf)?;
    out.flush()
}

/// The next message; `UnexpectedEof` when the other side closed.
pub fn read(input: &mut impl Read) -> io::Result<Message> {
    let mut tag = [0u8; 1];
    input.read_exact(&mut tag)?;
    Ok(match tag[0] {
        HELLO => Message::Hello {
            protocol: read_i32(input)?,
            core: read_utf(input)?,
            game: read_utf(input)?,
            name: read_utf(input)?,
        },
        PING => Message::Ping { n: read_i32(input)?, t: read_i64(input)? },
        PONG => Message::Pong { n: read_i32(input)?, t: read_i64(input)? },
        BEGIN => {
            let players = read_i32(input)?;
            let input_delay = read_i32(input)?;
            let window = read_i32(input)?;
            let token = read_i64(input)?;
            let size = usize::try_from(read_i32(input)?).ok().filter(|s| *s <= MAX_STATE).ok_or_else(|| bad("state size"))?;
            let mut state = vec![0u8; size];
            input.read_exact(&mut state)?;
            Message::Begin { players, input_delay, window, token, state }
        }
        LINES => {
            let first = read_i32(input)?;
            if first < 0 {
                return Err(bad("line number"));
            }
            let size = usize::try_from(read_i32(input)?).ok().filter(|s| *s <= MAX_LINES).ok_or_else(|| bad("lines size"))?;
            let mut text = vec![0u8; size];
            input.read_exact(&mut text)?;
            Message::Lines { first, text: String::from_utf8_lossy(&text).into_owned() }
        }
        END => Message::End,
        OPTIONS => Message::Options { options: read_options(input)? },
        other => return Err(bad(&format!("unknown message {other}"))),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(m: Message) {
        let mut wire = Vec::new();
        write(&mut wire, &m).unwrap();
        let mut slice = wire.as_slice();
        assert_eq!(read(&mut slice).unwrap(), m);
        assert!(slice.is_empty(), "left over bytes");
    }

    #[test]
    fn every_message_survives_the_wire() {
        round_trip(Message::Hello { protocol: PROTOCOL, core: "mgba@3".into(), game: "ab12".into(), name: "PC".into() });
        round_trip(Message::Ping { n: 7, t: -5 });
        round_trip(Message::Pong { n: 8, t: i64::MAX });
        round_trip(Message::Begin { players: 2, input_delay: 2, window: 8, token: -42, state: vec![1, 2, 3, 0, 255] });
        round_trip(Message::Lines { first: 7, text: "I 1 0 5\nC 3 9\n".into() });
        round_trip(Message::End);
        round_trip(Message::Options { options: vec![("mgba_skip_bios".into(), "OFF".into()), ("é".into(), String::new())] });
        round_trip(Message::Options { options: vec![] });
    }

    #[test]
    fn bytes_are_what_java_writes() {
        // DataOutputStream: tag, int n, long t.
        let mut wire = Vec::new();
        write(&mut wire, &Message::Ping { n: 5, t: 1 }).unwrap();
        assert_eq!(wire, [2, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 1]);
        // Hello: tag, int, then three writeUTF (u16 length + bytes).
        wire.clear();
        write(&mut wire, &Message::Hello { protocol: 2, core: "ab".into(), game: String::new(), name: "é".into() }).unwrap();
        assert_eq!(wire, [1, 0, 0, 0, 2, 0, 2, b'a', b'b', 0, 0, 0, 2, 0xC3, 0xA9]);
    }

    #[test]
    fn options_are_the_bytes_the_phone_reads() {
        // The same bytes are checked in NetplayTest.kt: tag, size of what follows, count, then
        // each key and value as writeUTF.
        let m = Message::Options { options: vec![("a".into(), "1".into()), ("é".into(), "x".into())] };
        let want = [7, 0, 0, 0, 17, 0, 0, 0, 2, 0, 1, b'a', 0, 1, b'1', 0, 2, 0xC3, 0xA9, 0, 1, b'x'];
        let mut wire = Vec::new();
        write(&mut wire, &m).unwrap();
        assert_eq!(wire, want);
        assert_eq!(read(&mut want.as_slice()).unwrap(), m);
    }

    #[test]
    fn options_too_big_are_refused_before_allocating() {
        // The same bytes are checked in NetplayTest.kt: a size one past the limit.
        assert_eq!(MAX_OPTIONS, 65536);
        let wire = [7u8, 0, 1, 0, 1];
        assert!(read(&mut wire.as_slice()).is_err());
        // A negative size, a count the body can't hold, and bytes left over.
        assert!(read(&mut [7u8, 0xFF, 0xFF, 0xFF, 0xFF].as_slice()).is_err());
        assert!(read(&mut [7u8, 0, 0, 0, 4, 0x7F, 0xFF, 0xFF, 0xFF].as_slice()).is_err());
        assert!(read(&mut [7u8, 0, 0, 0, 5, 0, 0, 0, 0, 9].as_slice()).is_err());
        assert!(read(&mut [7u8, 0, 0, 0, 4, 0xFF, 0xFF, 0xFF, 0xFF].as_slice()).is_err());
    }

    #[test]
    fn options_that_do_not_fit_are_left_out() {
        // 300 options of about 230 bytes: only what fits in MAX_OPTIONS goes.
        let options: Vec<(String, String)> = (0..300).map(|i| (format!("key{i:03}"), "v".repeat(220))).collect();
        let mut wire = Vec::new();
        write(&mut wire, &Message::Options { options: options.clone() }).unwrap();
        assert!(wire.len() <= 1 + 4 + MAX_OPTIONS);
        let Message::Options { options: got } = read(&mut wire.as_slice()).unwrap() else { panic!() };
        assert!(got.len() > 200 && got.len() < 300, "{}", got.len());
        assert_eq!(got[..], options[..got.len()]);
        // One too long for writeUTF is left out; the rest still go.
        let huge = vec![("big".to_string(), "x".repeat(70_000)), ("small".to_string(), "1".to_string())];
        wire.clear();
        write(&mut wire, &Message::Options { options: huge }).unwrap();
        assert_eq!(read(&mut wire.as_slice()).unwrap(), Message::Options { options: vec![("small".into(), "1".into())] });
    }

    #[test]
    fn java_strings_with_nul_and_emoji_round_trip() {
        round_trip(Message::Hello { protocol: 2, core: "a\0b".into(), game: "😀 ação".into(), name: "x".into() });
        let mut wire = Vec::new();
        write(&mut wire, &Message::Hello { protocol: 2, core: "\0".into(), game: String::new(), name: String::new() }).unwrap();
        // NUL is C0 80 in Java's format.
        assert_eq!(&wire[5..9], [0, 2, 0xC0, 0x80]);
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(read(&mut [9u8].as_slice()).is_err());
        // A state bigger than the limit.
        let mut wire = vec![BEGIN];
        wire.extend_from_slice(&[0, 0, 0, 2, 0, 0, 0, 2, 0, 0, 0, 8]);
        wire.extend_from_slice(&5i64.to_be_bytes());
        wire.extend_from_slice(&i32::MAX.to_be_bytes());
        assert!(read(&mut wire.as_slice()).is_err());
        // Cut short.
        assert!(read(&mut [2u8, 0, 0].as_slice()).is_err());
    }
}
