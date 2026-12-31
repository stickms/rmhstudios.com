//! The framing every link shares (`wire.ts`), byte for byte.
//!
//! Unreliable channel: `PING 0x03 · u32 seq · f64 sentAt`, `PONG 0x04 · u32 seq · f64 sentAt · f64 tick`.
//! Reliable channel: `WHOLE 0x10 · message` or `FRAGMENT 0x11 · u32 messageId · u16 index · u16 count · chunk`.
//! A CONTROL message is `0x21 · UTF-8 JSON`. All little-endian.

use std::borrow::Cow;

pub const TAG_PING: u8 = 0x03;
pub const TAG_PONG: u8 = 0x04;
pub const FRAME_WHOLE: u8 = 0x10;
pub const FRAME_FRAGMENT: u8 = 0x11;
pub const TAG_CONTROL: u8 = 0x21;

/// Largest message on the unreliable channel.
pub const UNRELIABLE_MAX_BYTES: usize = 1_200;
/// Reliable messages are split above this.
pub const RELIABLE_CHUNK_BYTES: usize = 16_000;
pub const FRAGMENT_HEADER_BYTES: usize = 9;
/// A reassembled message may not exceed this.
pub const RELIABLE_MESSAGE_MAX_BYTES: usize = 1 << 20;
pub const RELIABLE_MAX_FRAGMENTS: usize = RELIABLE_MESSAGE_MAX_BYTES.div_ceil(RELIABLE_CHUNK_BYTES);

pub fn tagged(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + body.len());
    out.push(tag);
    out.extend_from_slice(body);
    out
}

/// A CONTROL message from its JSON text.
pub fn encode_control(json: &str) -> Vec<u8> {
    tagged(TAG_CONTROL, json.as_bytes())
}

/// The JSON text of a CONTROL message, or None when it is not valid UTF-8 JSON. Shape is the caller's to check.
pub fn decode_control(bytes: &[u8]) -> Option<&str> {
    let [TAG_CONTROL, body @ ..] = bytes else {
        return None;
    };
    let text = std::str::from_utf8(body).ok()?;
    // `TextDecoder` takes a byte order mark off.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    is_json(text).then_some(text)
}

/// Whether `JSON.parse` would take `text`. `kit::json` passes over what a type does not ask for without looking.
pub fn is_json(text: &str) -> bool {
    let s = text.as_bytes();
    let mut at = 0;
    // The closing byte of each open group.
    let mut open: Vec<u8> = Vec::new();
    loop {
        space(s, &mut at);
        match s.get(at) {
            Some(&c @ (b'{' | b'[')) => {
                at += 1;
                space(s, &mut at);
                let end = if c == b'{' { b'}' } else { b']' };
                if s.get(at) == Some(&end) {
                    at += 1;
                } else {
                    open.push(end);
                    if end == b'}' && !name(s, &mut at) {
                        return false;
                    }
                    continue;
                }
            }
            Some(b'"') => {
                if !string(s, &mut at) {
                    return false;
                }
            }
            Some(b'-' | b'0'..=b'9') => {
                if !number(s, &mut at) {
                    return false;
                }
            }
            _ => {
                let rest = &s[at..];
                let Some(word) = ["true", "false", "null"].iter().find(|w| rest.starts_with(w.as_bytes())) else {
                    return false;
                };
                at += word.len();
            }
        }
        // After a value: a comma and the next, or the ends of groups.
        loop {
            space(s, &mut at);
            let Some(&end) = open.last() else {
                return at == s.len();
            };
            match s.get(at) {
                Some(b',') => {
                    at += 1;
                    if end == b'}' && !name(s, &mut at) {
                        return false;
                    }
                    break;
                }
                Some(&c) if c == end => {
                    at += 1;
                    open.pop();
                }
                _ => return false,
            }
        }
    }
}

fn space(s: &[u8], at: &mut usize) {
    while matches!(s.get(*at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        *at += 1;
    }
}

/// A key and its colon.
fn name(s: &[u8], at: &mut usize) -> bool {
    space(s, at);
    if !string(s, at) {
        return false;
    }
    space(s, at);
    let colon = s.get(*at) == Some(&b':');
    *at += 1;
    colon
}

fn string(s: &[u8], at: &mut usize) -> bool {
    if s.get(*at) != Some(&b'"') {
        return false;
    }
    *at += 1;
    while let Some(&c) = s.get(*at) {
        *at += 1;
        match c {
            b'"' => return true,
            b'\\' => {
                let escape = s.get(*at).copied();
                *at += 1;
                match escape {
                    Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => {}
                    Some(b'u') => {
                        if !s.get(*at..*at + 4).is_some_and(|d| d.iter().all(u8::is_ascii_hexdigit)) {
                            return false;
                        }
                        *at += 4;
                    }
                    _ => return false,
                }
            }
            0..0x20 => return false,
            _ => {}
        }
    }
    false
}

fn number(s: &[u8], at: &mut usize) -> bool {
    let digits = |at: &mut usize| {
        let from = *at;
        while s.get(*at).is_some_and(u8::is_ascii_digit) {
            *at += 1;
        }
        *at > from
    };
    *at += usize::from(s.get(*at) == Some(&b'-'));
    if s.get(*at) == Some(&b'0') {
        *at += 1;
    } else if !digits(at) {
        return false;
    }
    if s.get(*at) == Some(&b'.') {
        *at += 1;
        if !digits(at) {
            return false;
        }
    }
    if matches!(s.get(*at), Some(b'e' | b'E')) {
        *at += 1;
        *at += usize::from(matches!(s.get(*at), Some(b'+' | b'-')));
        if !digits(at) {
            return false;
        }
    }
    true
}

pub fn encode_ping(seq: u32, sent_at: f64) -> Vec<u8> {
    let mut out = tagged(TAG_PING, &seq.to_le_bytes());
    out.extend_from_slice(&sent_at.to_le_bytes());
    out
}

/// `tick` is -1 when there is none.
pub fn encode_pong(seq: u32, sent_at: f64, tick: f64) -> Vec<u8> {
    let mut out = tagged(TAG_PONG, &seq.to_le_bytes());
    out.extend_from_slice(&sent_at.to_le_bytes());
    out.extend_from_slice(&tick.to_le_bytes());
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ping {
    pub seq: u32,
    pub sent_at: f64,
    pub tick: f64,
}

/// A ping or a pong.
pub fn decode_ping(bytes: &[u8]) -> Option<Ping> {
    let (&tag, body) = bytes.split_first()?;
    let (seq, body) = body.split_first_chunk::<4>()?;
    let (sent_at, body) = body.split_first_chunk::<8>()?;
    let tick = match tag {
        TAG_PING if body.is_empty() => -1.0,
        TAG_PONG => f64::from_le_bytes(body.try_into().ok()?),
        _ => return None,
    };
    let sent_at = f64::from_le_bytes(*sent_at);
    (sent_at.is_finite() && tick.is_finite()).then_some(Ping { seq: u32::from_le_bytes(*seq), sent_at, tick })
}

/// Splits a reliable message into link frames.
pub fn frame_reliable(message: &[u8], message_id: u32) -> Vec<Vec<u8>> {
    if message.len() <= RELIABLE_CHUNK_BYTES {
        return vec![tagged(FRAME_WHOLE, message)];
    }
    let count = message.len().div_ceil(RELIABLE_CHUNK_BYTES) as u16;
    message
        .chunks(RELIABLE_CHUNK_BYTES)
        .enumerate()
        .map(|(i, chunk)| {
            let mut out = Vec::with_capacity(FRAGMENT_HEADER_BYTES + chunk.len());
            out.push(FRAME_FRAGMENT);
            out.extend_from_slice(&message_id.to_le_bytes());
            out.extend_from_slice(&(i as u16).to_le_bytes());
            out.extend_from_slice(&count.to_le_bytes());
            out.extend_from_slice(chunk);
            out
        })
        .collect()
}

/// A protocol violation: the link drops the peer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Violation;

/// Reassembles reliable frames, which arrive in order.
#[derive(Default)]
pub struct ReliableAssembler {
    /// The message under way: its id, its fragment count and the next index.
    under_way: Option<(u32, u16, u16)>,
    bytes: Vec<u8>,
}

impl ReliableAssembler {
    /// A complete message, or None while one is still arriving.
    pub fn push<'a>(&mut self, frame: &'a [u8]) -> Result<Option<Cow<'a, [u8]>>, Violation> {
        if frame.len() < 2 {
            return Err(Violation);
        }
        if frame[0] == FRAME_WHOLE {
            return if self.under_way.is_some() { Err(Violation) } else { Ok(Some(Cow::Borrowed(&frame[1..]))) };
        }
        if frame[0] != FRAME_FRAGMENT || frame.len() <= FRAGMENT_HEADER_BYTES {
            return Err(Violation);
        }
        let id = u32::from_le_bytes([frame[1], frame[2], frame[3], frame[4]]);
        let index = u16::from_le_bytes([frame[5], frame[6]]);
        let count = u16::from_le_bytes([frame[7], frame[8]]);
        if count < 2 || usize::from(count) > RELIABLE_MAX_FRAGMENTS {
            return Err(Violation);
        }
        if index == 0 {
            if self.under_way.is_some() {
                return Err(Violation);
            }
            self.under_way = Some((id, count, 0));
            self.bytes.clear();
        }
        let Some((want_id, want_count, next)) = self.under_way else {
            return Err(Violation);
        };
        if id != want_id || index != next || count != want_count {
            return Err(Violation);
        }
        let chunk = &frame[FRAGMENT_HEADER_BYTES..];
        if self.bytes.len() + chunk.len() > RELIABLE_MESSAGE_MAX_BYTES {
            return Err(Violation);
        }
        self.bytes.extend_from_slice(chunk);
        if next + 1 < count {
            self.under_way = Some((id, count, next + 1));
            return Ok(None);
        }
        self.under_way = None;
        Ok(Some(Cow::Owned(std::mem::take(&mut self.bytes))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn fnv(bytes: &[u8]) -> u32 {
        bytes.iter().fold(0x811c_9dc5, |x, &c| (x ^ u32::from(c)).wrapping_mul(0x0100_0193))
    }

    fn pattern(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 251) as u8).collect()
    }

    /// Printed by the TypeScript (`npx tsx` over `lib/shared/p2p/{wire,relay}.ts`).
    #[test]
    fn the_bytes_are_the_typescript_ones() {
        assert_eq!(hex(&encode_ping(3, 1234.5)), "030300000000000000004a9340");
        assert_eq!(
            hex(&encode_pong(u32::MAX, 1_700_000_000_123.25, -1.0)),
            "04ffffffff00b48756febc7842000000000000f0bf"
        );
        assert_eq!(
            hex(&encode_control(r#"{"v":1,"k":"chat","s":7,"d":{"text":"hé ♠"}}"#)),
            "217b2276223a312c226b223a2263686174222c2273223a372c2264223a7b2274657874223a2268c3a920e299a0227d7d"
        );
        assert_eq!(hex(&super::super::relay::encode_relay(5, true, &[9, 8])), "01050908");
        assert_eq!(hex(&super::super::relay::encode_relay(127, false, &[1])), "007f01");
        assert_eq!(hex(&frame_reliable(&[1, 2, 3], 1)[0]), "10010203");
        let frames = frame_reliable(&pattern(40_000), 0x0102_0304);
        let got: Vec<_> = frames.iter().map(|f| (f.len(), hex(&f[..12]), fnv(f))).collect();
        let want = [
            (16_009, "110403020100000300000102", 0x2b21_6593),
            (16_009, "110403020101000300bbbcbd", 0xbb03_fc52),
            (8_009, "1104030201020003007b7c7d", 0x4fe5_af51),
        ];
        assert_eq!(got, want.map(|(n, head, sum)| (n, head.to_owned(), sum)));
    }

    fn push_all(assembler: &mut ReliableAssembler, message: &[u8], id: u32) -> Result<Option<Vec<u8>>, Violation> {
        let mut out = None;
        for frame in frame_reliable(message, id) {
            assert!(out.is_none());
            out = assembler.push(&frame)?.map(Cow::into_owned);
        }
        Ok(out)
    }

    #[test]
    fn reassembles_at_every_boundary_and_back_to_back() {
        let mut assembler = ReliableAssembler::default();
        let c = RELIABLE_CHUNK_BYTES;
        for n in [1, 100, c, c + 1, 3 * c, RELIABLE_MESSAGE_MAX_BYTES, 5] {
            let message = pattern(n);
            assert_eq!(frame_reliable(&message, 9).len(), n.div_ceil(c));
            assert_eq!(push_all(&mut assembler, &message, 9), Ok(Some(message)), "{n}");
        }
        assert_eq!(push_all(&mut assembler, &pattern(RELIABLE_MESSAGE_MAX_BYTES + 1), 5), Err(Violation));
    }

    #[test]
    fn flags_violations() {
        let frames = frame_reliable(&pattern(50_000), 77);
        let after_first = |next: &[u8]| {
            let mut a = ReliableAssembler::default();
            assert_eq!(a.push(&frames[0]), Ok(None));
            a.push(next).map(|m| m.is_some())
        };
        assert_eq!(after_first(&frames[2]), Err(Violation));
        assert_eq!(after_first(&frame_reliable(&[1, 2, 3], 1)[0]), Err(Violation));
        assert_eq!(after_first(&frame_reliable(&pattern(50_000), 78)[1]), Err(Violation));
        let mut bad_count = frames[0].clone();
        bad_count[7] = 1;
        for bad in [&frames[1][..], &bad_count, &[FRAME_WHOLE], &[0x99, 1, 2], &[FRAME_FRAGMENT, 1, 2, 3], &[]] {
            assert_eq!(ReliableAssembler::default().push(bad), Err(Violation));
        }
    }

    #[test]
    fn pings_and_control() {
        assert_eq!(decode_ping(&encode_ping(3, 1234.5)), Some(Ping { seq: 3, sent_at: 1234.5, tick: -1.0 }));
        assert_eq!(decode_ping(&encode_pong(7, 1.0, 99.0)), Some(Ping { seq: 7, sent_at: 1.0, tick: 99.0 }));
        assert_eq!(decode_ping(&encode_ping(3, 1.0)[..12]), None);
        assert_eq!(decode_ping(&encode_ping(1, f64::NAN)), None);
        assert_eq!(decode_ping(&[0; 13]), None);
        assert_eq!(decode_control(&[TAG_CONTROL, b'1']), Some("1"));
        for bad in [&[TAG_CONTROL, b'{'][..], &[TAG_CONTROL, 0xff, 0xfe], &[0x20, b'1'], &[TAG_CONTROL], &[]] {
            assert_eq!(decode_control(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn json_is_what_script_parses() {
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        for good in ["{}", " [1, -0.5e+3, \"\\u00e9\\n\", true, null, {\"a\":{}}] ", "0", &deep] {
            assert!(is_json(good), "{good:.40}");
        }
        for bad in [
            "",
            "{",
            "[1,]",
            "{,}",
            "{\"a\"}",
            "{\"a\":1,}",
            "01",
            "1.",
            ".1",
            "+1",
            "1e",
            "tru",
            "[1]2",
            "\"\t\"",
            "\"\\x\"",
            "\"\\u12g4\"",
            "{a:1}",
            "[}",
            "NaN",
        ] {
            assert!(!is_json(bad), "{bad}");
        }
    }
}
