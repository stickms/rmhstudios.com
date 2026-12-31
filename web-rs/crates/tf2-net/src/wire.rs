//! What crosses the two channels between a host and one member, and the hub's relay when there is no path between
//! them. Little-endian.
//!
//! `unreliable` (unordered, never sent again), every message within [`UNRELIABLE_MAX`], so that no datagram is cut up
//! on the way: a tag, then for [`TAG_INPUT`] and [`TAG_SNAPSHOT`] the header of [`sequenced`] and the packet; for
//! [`TAG_PING`] a u32 number and the f64 time it was sent; for [`TAG_PONG`] the same echoed and the f64 match tick (−1
//! for none).
//!
//! `reliable` (ordered): frames that carry a message whole or in parts ([`frames`]). A message is [`TAG_EVENTS`] and a
//! batch of the reliable stream, [`TAG_CONTROL`] and JSON, or [`TAG_CHECKPOINT`] and a packed checkpoint.

use source_formats::math::js;

pub const TAG_INPUT: u8 = 0x01;
pub const TAG_SNAPSHOT: u8 = 0x02;
pub const TAG_PING: u8 = 0x03;
pub const TAG_PONG: u8 = 0x04;
pub const TAG_EVENTS: u8 = 0x20;
pub const TAG_CONTROL: u8 = 0x21;
/// The host's to its successor.
pub const TAG_CHECKPOINT: u8 = 0x22;

pub const FRAME_WHOLE: u8 = 0x10;
pub const FRAME_PART: u8 = 0x11;

/// Below the path's MTU once DTLS, SCTP, UDP and IP have added theirs.
pub const UNRELIABLE_MAX: usize = 1200;
/// SCTP's message size that every browser takes is 16 KiB.
pub const RELIABLE_CHUNK: usize = 16_000;
const PART_HEADER: usize = 9;
/// A stranger cannot make us keep more than this of one message.
pub const RELIABLE_MESSAGE_MAX: usize = 1 << 20;
pub const RELIABLE_MAX_PARTS: usize = RELIABLE_MESSAGE_MAX.div_ceil(RELIABLE_CHUNK);

/// A match between peers holds its snapshots to this, so that one with its header is one datagram.
pub const PEER_SNAPSHOT_MAX: usize = 1100;

pub fn tagged(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + body.len());
    out.push(tag);
    out.extend_from_slice(body);
    out
}

fn u16_at(from: &[u8], at: usize) -> Option<u16> {
    from.get(at..at + 2)?.try_into().ok().map(u16::from_le_bytes)
}

fn u32_at(from: &[u8], at: usize) -> Option<u32> {
    from.get(at..at + 4)?.try_into().ok().map(u32::from_le_bytes)
}

fn f64_at(from: &[u8], at: usize) -> Option<f64> {
    from.get(at..at + 8)?.try_into().ok().map(f64::from_le_bytes).filter(|v| v.is_finite())
}

/// The JSON of a control message.
pub fn control(json: &str) -> Vec<u8> {
    tagged(TAG_CONTROL, json.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ping {
    pub number: u32,
    pub sent_at: f64,
    /// −1 for none, and for a ping.
    pub tick: f64,
}

pub fn ping(number: u32, sent_at: f64) -> Vec<u8> {
    let mut out = vec![TAG_PING];
    out.extend(number.to_le_bytes());
    out.extend(sent_at.to_le_bytes());
    out
}

pub fn pong(to: Ping, tick: f64) -> Vec<u8> {
    let mut out = ping(to.number, to.sent_at);
    out[0] = TAG_PONG;
    out.extend(tick.to_le_bytes());
    out
}

/// A ping or a pong, with its tag. `None` for one of another length or without a finite time.
pub fn read_ping(bytes: &[u8]) -> Option<Ping> {
    let tick = match (bytes.first()?, bytes.len()) {
        (&TAG_PING, 13) => -1.0,
        (&TAG_PONG, 21) => f64_at(bytes, 13)?,
        _ => return None,
    };
    Some(Ping { number: u32_at(bytes, 1)?, sent_at: f64_at(bytes, 5)?, tick })
}

/// The header that loss, jitter and choke are measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sequence {
    pub number: u16,
    /// The sender's clock in milliseconds, which goes round every 65.536 seconds.
    pub sent_ms: u16,
    /// How many of these the sender had to drop since the last one that left.
    pub choke: u8,
}

const SEQUENCE_BYTES: usize = 5;

pub fn sequenced(tag: u8, sequence: Sequence, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + SEQUENCE_BYTES + body.len());
    out.push(tag);
    out.extend(sequence.number.to_le_bytes());
    out.extend(sequence.sent_ms.to_le_bytes());
    out.push(sequence.choke);
    out.extend_from_slice(body);
    out
}

/// The header and the body of a sequenced message, `None` when it is too short to have one.
pub fn read_sequenced(message: &[u8]) -> Option<(Sequence, &[u8])> {
    let sequence =
        Sequence { number: u16_at(message, 1)?, sent_ms: u16_at(message, 3)?, choke: message.get(5).copied()? };
    Some((sequence, message.get(1 + SEQUENCE_BYTES..)?))
}

/// The u16 clock of a time in milliseconds.
pub fn clock16(ms: f64) -> u16 {
    js::to_int32(ms.floor()) as u16
}

/// A reliable message as the frames that carry it.
pub fn frames(message: &[u8], id: u32) -> Vec<Vec<u8>> {
    if message.len() <= RELIABLE_CHUNK {
        return vec![tagged(FRAME_WHOLE, message)];
    }
    let count = message.len().div_ceil(RELIABLE_CHUNK) as u16;
    let part = |(at, chunk): (usize, &[u8])| {
        let mut out = Vec::with_capacity(PART_HEADER + chunk.len());
        out.push(FRAME_PART);
        out.extend(id.to_le_bytes());
        out.extend((at as u16).to_le_bytes());
        out.extend(count.to_le_bytes());
        out.extend_from_slice(chunk);
        out
    };
    message.chunks(RELIABLE_CHUNK).enumerate().map(part).collect()
}

/// A frame that no sender of ours makes. The link ends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken;

/// Puts messages together from their frames, which come in order.
#[derive(Debug, Default)]
pub struct Assembler {
    /// The message that is still coming: its id, how many parts it has, how many are here.
    open: Option<(u32, u16, u16)>,
    parts: Vec<u8>,
}

impl Assembler {
    /// The whole message, or `None` while it is still coming.
    pub fn push(&mut self, frame: &[u8]) -> Result<Option<Vec<u8>>, Broken> {
        let (&kind, rest) = frame.split_first().filter(|(_, rest)| !rest.is_empty()).ok_or(Broken)?;
        if kind == FRAME_WHOLE {
            let fits = self.open.is_none() && rest.len() <= RELIABLE_MESSAGE_MAX;
            return if fits { Ok(Some(rest.to_vec())) } else { Err(Broken) };
        }
        if kind != FRAME_PART || frame.len() <= PART_HEADER {
            return Err(Broken);
        }
        let head = (u32_at(frame, 1), u16_at(frame, 5), u16_at(frame, 7));
        let (Some(id), Some(index), Some(count)) = head else { return Err(Broken) };
        if count < 2 || usize::from(count) > RELIABLE_MAX_PARTS {
            return Err(Broken);
        }
        if index == 0 {
            if self.open.is_some() {
                return Err(Broken);
            }
            self.open = Some((id, count, 0));
        }
        let Some((open, parts, here)) = &mut self.open else { return Err(Broken) };
        let chunk = frame.get(PART_HEADER..).unwrap_or_default();
        if (*open, *parts, *here) != (id, count, index) || self.parts.len() + chunk.len() > RELIABLE_MESSAGE_MAX {
            return Err(Broken);
        }
        self.parts.extend_from_slice(chunk);
        *here += 1;
        if *here < *parts {
            return Ok(None);
        }
        self.open = None;
        Ok(Some(std::mem::take(&mut self.parts)))
    }
}

// ── The hub's relay ─────────────────────────────────────────────────────────────────────────────────────────────────

/// A packet that the hub carries for a member with no path of its own: a byte whose lowest bit says `reliable`, the
/// member's slot (1 to 127, which the hub writes itself on a member's packets), and what the channel would have
/// carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relayed<'a> {
    pub slot: u8,
    pub reliable: bool,
    pub payload: &'a [u8],
}

pub fn relayed(slot: u8, reliable: bool, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + payload.len());
    out.extend([u8::from(reliable), slot & 0x7f]);
    out.extend_from_slice(payload);
    out
}

/// `None` for a packet with nothing in it or a flag that is not known.
pub fn read_relayed(bytes: &[u8]) -> Option<Relayed<'_>> {
    match bytes {
        [flags @ 0..=1, slot, payload @ ..] if !payload.is_empty() => {
            Some(Relayed { slot: slot & 0x7f, reliable: *flags == 1, payload })
        }
        _ => None,
    }
}

/// Whether bytes begin as a packed checkpoint does. What is behind the header is for whoever unpacks it.
pub fn is_checkpoint(bytes: &[u8]) -> bool {
    bytes.len() > 5 && bytes.starts_with(b"TF2M")
}
