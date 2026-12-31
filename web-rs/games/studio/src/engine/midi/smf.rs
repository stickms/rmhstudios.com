//! `smf-types.ts`, `smf-read.ts`, `smf-write.ts`: reads type 0 and 1 defensively, writes type 1.

use serde::{Deserialize, Serialize};

pub const SMF_PPQ: u32 = 480;
pub const SMF_MAX_BYTES: usize = 1024 * 1024;
pub const SMF_MAX_TRACKS: u16 = 64;
pub const SMF_MAX_EVENTS: u32 = 200_000;
pub const SMF_MAX_VLQ: f64 = 268_435_455.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SmfMessage {
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8, velocity: u8 },
    Tempo(u32),
    TimeSignature { numerator: u32, denominator: u32 },
    TrackName(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmfEvent {
    pub tick: u64,
    pub message: SmfMessage,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmfFile {
    /// 0 or 1.
    pub format: u16,
    /// Ticks per quarter note.
    pub ppq: u32,
    pub tracks: Vec<Vec<SmfEvent>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SmfError {
    TooLarge,
    NotMidi,
    Truncated,
    UnsupportedFormat,
    UnsupportedTiming,
    TooManyTracks,
    TooManyEvents,
    Malformed,
}

struct Cursor<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn remaining(&self) -> usize {
        self.data.len() - self.at
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], SmfError> {
        if self.remaining() < n {
            return Err(SmfError::Truncated);
        }
        let out = &self.data[self.at..self.at + n];
        self.at += n;
        Ok(out)
    }
    fn u8(&mut self) -> Result<u8, SmfError> {
        Ok(self.bytes(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, SmfError> {
        let b = self.bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, SmfError> {
        let b = self.bytes(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn vlq(&mut self) -> Result<u32, SmfError> {
        let mut value = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            value = (value << 7) | u32::from(b & 0x7f);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(SmfError::Malformed)
    }
}

fn read_track(c: &mut Cursor, budget: &mut u32) -> Result<Vec<SmfEvent>, SmfError> {
    let mut events = Vec::new();
    let mut tick = 0u64;
    let mut running = 0u8;
    while c.remaining() > 0 {
        *budget += 1;
        if *budget > SMF_MAX_EVENTS {
            return Err(SmfError::TooManyEvents);
        }
        tick += u64::from(c.vlq()?);
        let mut status = c.u8()?;
        if status < 0x80 {
            // Running status: the byte just read is the previous message's data.
            if running == 0 {
                return Err(SmfError::Malformed);
            }
            c.at -= 1;
            status = running;
        }
        if status == 0xff {
            let kind = c.u8()?;
            let len = c.vlq()? as usize;
            let data = c.bytes(len)?;
            if kind == 0x2f {
                break;
            }
            let message = if kind == 0x51 && len == 3 {
                Some(SmfMessage::Tempo(u32::from_be_bytes([0, data[0], data[1], data[2]])))
            } else if kind == 0x58 && len >= 2 {
                Some(SmfMessage::TimeSignature { numerator: data[0].into(), denominator: 1 << data[1].min(7) })
            } else if kind == 0x03 {
                Some(SmfMessage::TrackName(String::from_utf8_lossy(data).replace('\0', "")))
            } else {
                None
            };
            events.extend(message.map(|message| SmfEvent { tick, message }));
            continue;
        }
        if status == 0xf0 || status == 0xf7 {
            let len = c.vlq()? as usize;
            c.bytes(len)?;
            continue;
        }
        if status >= 0xf8 {
            continue;
        }
        if status >= 0xf1 {
            return Err(SmfError::Malformed);
        }
        running = status;
        let kind = status & 0xf0;
        let channel = status & 0x0f;
        if kind == 0xc0 || kind == 0xd0 {
            c.bytes(1)?;
            continue;
        }
        let note = c.u8()?;
        let velocity = c.u8()?;
        if note > 127 || velocity > 127 {
            return Err(SmfError::Malformed);
        }
        let message = if kind == 0x90 && velocity > 0 {
            Some(SmfMessage::NoteOn { channel, note, velocity })
        } else if kind == 0x80 || kind == 0x90 {
            Some(SmfMessage::NoteOff { channel, note, velocity })
        } else {
            None
        };
        events.extend(message.map(|message| SmfEvent { tick, message }));
    }
    Ok(events)
}

pub fn read_smf(data: &[u8]) -> Result<SmfFile, SmfError> {
    if data.len() > SMF_MAX_BYTES {
        return Err(SmfError::TooLarge);
    }
    if data.len() < 4 {
        return Err(SmfError::NotMidi);
    }
    let mut c = Cursor { data, at: 0 };
    if c.bytes(4)? != b"MThd" {
        return Err(SmfError::NotMidi);
    }
    let head_len = c.u32()? as usize;
    if head_len < 6 {
        return Err(SmfError::Malformed);
    }
    let mut head = Cursor { data: c.bytes(head_len)?, at: 0 };
    let format = head.u16()?;
    let count = head.u16()?;
    let division = head.u16()?;
    if format > 1 {
        return Err(SmfError::UnsupportedFormat);
    }
    if division & 0x8000 != 0 {
        return Err(SmfError::UnsupportedTiming);
    }
    if division == 0 {
        return Err(SmfError::Malformed);
    }
    if count > SMF_MAX_TRACKS {
        return Err(SmfError::TooManyTracks);
    }
    if format == 0 && count != 1 {
        return Err(SmfError::Malformed);
    }
    let mut budget = 0;
    let mut tracks = Vec::new();
    while tracks.len() < count as usize {
        if c.remaining() == 0 {
            return Err(SmfError::Truncated);
        }
        let tag = c.bytes(4)?;
        let len = c.u32()? as usize;
        let body = c.bytes(len)?;
        // Unknown chunks are skipped.
        if tag != b"MTrk" {
            continue;
        }
        tracks.push(read_track(&mut Cursor { data: body, at: 0 }, &mut budget)?);
    }
    Ok(SmfFile { format, ppq: division.into(), tracks })
}

fn write_vlq(out: &mut Vec<u8>, value: u64) {
    let mut v = value.min(SMF_MAX_VLQ as u64);
    let mut bytes = vec![(v & 0x7f) as u8];
    v >>= 7;
    while v > 0 {
        bytes.push((v & 0x7f) as u8 | 0x80);
        v >>= 7;
    }
    out.extend(bytes.iter().rev());
}

fn write_event(out: &mut Vec<u8>, message: &SmfMessage) {
    match message {
        SmfMessage::NoteOn { channel, note, velocity } => {
            out.extend([0x90 | (channel & 0x0f), (*note).min(127), (*velocity).min(127)]);
        }
        SmfMessage::NoteOff { channel, note, velocity } => {
            out.extend([0x80 | (channel & 0x0f), (*note).min(127), (*velocity).min(127)]);
        }
        SmfMessage::Tempo(micros) => {
            let m = (*micros).clamp(1, 0xff_ffff).to_be_bytes();
            out.extend([0xff, 0x51, 0x03, m[1], m[2], m[3]]);
        }
        SmfMessage::TimeSignature { numerator, denominator } => {
            let power = f64::from((*denominator).max(1)).log2().round().clamp(0.0, 7.0) as u8;
            out.extend([0xff, 0x58, 0x04, (*numerator).min(255) as u8, power, 24, 8]);
        }
        SmfMessage::TrackName(name) => {
            // At most 120 bytes of UTF-8, as the TypeScript cuts them.
            let data = &name.as_bytes()[..name.len().min(120)];
            out.extend([0xff, 0x03]);
            write_vlq(out, data.len() as u64);
            out.extend_from_slice(data);
        }
    }
}

/// At one tick meta events lead and a note-off goes before a note-on.
fn rank(message: &SmfMessage) -> u8 {
    match message {
        SmfMessage::NoteOff { .. } => 1,
        SmfMessage::NoteOn { .. } => 2,
        _ => 0,
    }
}

pub fn write_smf(file: &SmfFile) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(file.format.to_be_bytes());
    out.extend((file.tracks.len() as u16).to_be_bytes());
    out.extend((file.ppq as u16).to_be_bytes());
    for track in &file.tracks {
        let mut sorted: Vec<&SmfEvent> = track.iter().collect();
        sorted.sort_by_key(|e| (e.tick, rank(&e.message)));
        let mut body = Vec::new();
        let mut last = 0;
        for e in sorted {
            let tick = e.tick.max(last);
            write_vlq(&mut body, tick - last);
            last = tick;
            write_event(&mut body, &e.message);
        }
        body.extend([0x00, 0xff, 0x2f, 0x00]);
        out.extend(b"MTrk");
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
    }
    out
}
