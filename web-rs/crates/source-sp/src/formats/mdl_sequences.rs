//! `formats/mdl-sequences.ts`: what the simulation needs to play a model's animations by name (studio.h):
//! sequences with their activity, rate, length and events, attachment names and included models.

use source_formats::binary::{Result, err, read_cstring};
use source_formats::math::js;
use source_formats::mdl::MDL_IDENT;
use std::cell::Cell;

pub const STUDIO_LOOPING: i32 = 0x0001;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MdlEvent {
    /// 0 to 1 of the sequence.
    pub cycle: f64,
    pub event: i32,
    /// The event's name when it is stored by name.
    pub name: String,
    pub options: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MdlSequence {
    pub name: String,
    pub activity: String,
    pub flags: i32,
    pub looping: bool,
    pub fps: f64,
    pub frames: i32,
    /// Seconds for one cycle, a tick at least.
    pub duration: f64,
    pub events: Vec<MdlEvent>,
    /// units/s from the first animation's movement.
    pub ground_speed: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MdlInfo {
    pub sequences: Vec<MdlSequence>,
    pub attachments: Vec<String>,
    pub includes: Vec<String>,
}

/// The file, and whether anything before its beginning was asked for, on which the TypeScript gives up.
struct View<'a>(&'a [u8], Cell<bool>);

impl View<'_> {
    fn four(&self, o: i64) -> Option<[u8; 4]> {
        self.1.set(self.1.get() || o < 0);
        let o = usize::try_from(o).ok()?;
        self.0.get(o..o.checked_add(4)?)?.try_into().ok()
    }
    fn i32(&self, o: i64) -> i64 {
        self.four(o).map_or(0, |b| i64::from(i32::from_le_bytes(b)))
    }
    fn f32(&self, o: i64) -> f64 {
        self.four(o).map_or(0.0, |b| f64::from(f32::from_le_bytes(b)))
    }
    fn str(&self, o: i64) -> String {
        match usize::try_from(o) {
            Ok(at) if at > 0 && at < self.0.len() => read_cstring(self.0, at, self.0.len()),
            _ => String::new(),
        }
    }
    /// Whether a record lies within the file.
    fn holds(&self, o: i64, size: i64) -> bool {
        self.1.set(self.1.get() || (o < 0 && size > 0));
        o >= 0 && o + size <= self.0.len() as i64
    }
}

/// Fails on anything that is not an MDL.
pub fn parse_mdl_sequences(bytes: &[u8]) -> Result<MdlInfo> {
    let v = View(bytes, Cell::new(false));
    if bytes.len() < 408 || v.i32(0) as u32 != MDL_IDENT {
        return err("mdl: bad signature");
    }
    let num_anims = v.i32(180);
    let anim_index = v.i32(184);
    // The first animation's rate, frames and ground speed.
    let anim = |a: i64| {
        if a < 0 || a >= num_anims {
            return (30.0, 1, 0.0);
        }
        let base = anim_index + a * 100;
        let rate = v.f32(base + 8);
        let fps = if rate == 0.0 || rate.is_nan() { 30.0 } else { rate };
        let frames = v.i32(base + 16).max(1);
        let mut speed = 0.0;
        let movement = v.i32(base + 24);
        if v.i32(base + 20) > 0 && movement != 0 {
            let m = base + movement;
            let end_frame = v.i32(m);
            let dist = js::hypot(&[v.f32(m + 32), v.f32(m + 36)]);
            if end_frame > 0 {
                speed = (dist * fps) / end_frame as f64;
            }
        }
        (fps, frames, speed)
    };
    let mut out = MdlInfo::default();
    for i in 0..v.i32(188).min(4096) {
        let s = v.i32(192) + i * 212;
        if !v.holds(s, 212) {
            break;
        }
        let first = s + v.i32(s + 60);
        v.holds(first, 2);
        let first_anim = match usize::try_from(first).ok().and_then(|o| bytes.get(o..o + 2)) {
            Some(b) => i64::from(i16::from_le_bytes([b[0], b[1]])),
            None => 0,
        };
        let (fps, frames, ground_speed) = anim(first_anim);
        let flags = v.i32(s + 12) as i32;
        let mut events = Vec::new();
        for e in 0..v.i32(s + 24).min(256) {
            let at = s + v.i32(s + 28) + e * 80;
            if !v.holds(at, 80) {
                break;
            }
            let name = v.i32(at + 76);
            events.push(MdlEvent {
                cycle: v.f32(at),
                event: v.i32(at + 4) as i32,
                name: if name != 0 { v.str(at + name) } else { String::new() },
                options: read_cstring(bytes, at as usize + 12, 64),
            });
        }
        out.sequences.push(MdlSequence {
            name: v.str(s + v.i32(s + 4)),
            activity: v.str(s + v.i32(s + 8)),
            flags,
            looping: flags & STUDIO_LOOPING != 0,
            fps,
            frames: frames as i32,
            duration: js::max(0.015, if frames > 1 { (frames - 1) as f64 / fps } else { 0.015 }),
            events,
            ground_speed,
        });
    }
    for i in 0..v.i32(240).min(512) {
        let a = v.i32(244) + i * 92;
        if !v.holds(a, 92) {
            break;
        }
        out.attachments.push(v.str(a + v.i32(a)));
    }
    for i in 0..v.i32(336).min(64) {
        let g = v.i32(340) + i * 8;
        if !v.holds(g, 8) {
            break;
        }
        let n = v.str(g + v.i32(g + 4));
        if !n.is_empty() {
            out.includes.push(n.replace('\\', "/").to_lowercase());
        }
    }
    if v.1.get() { err("mdl: an offset before the file") } else { Ok(out) }
}
