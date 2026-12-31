//! `formats/scene-image.ts`: choreographed scenes (.vcd) compiled and packed into scenes/scenes.image
//! (SceneImageFile.h, CChoreoScene::RestoreFromBinaryBuffer). Flex tracks and ramps are read past.

use source_formats::binary::{BinaryReader, FormatError, Result, err, latin1};
use source_formats::lzma::{decode_valve_lzma, is_valve_lzma};
use source_formats::math::js;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// CChoreoEvent::EVENTTYPE.
pub mod vcd_event {
    pub const UNSPECIFIED: i32 = 0;
    pub const SECTION: i32 = 1;
    pub const EXPRESSION: i32 = 2;
    pub const LOOKAT: i32 = 3;
    pub const MOVETO: i32 = 4;
    pub const SPEAK: i32 = 5;
    pub const GESTURE: i32 = 6;
    pub const SEQUENCE: i32 = 7;
    pub const FACE: i32 = 8;
    pub const FIRETRIGGER: i32 = 9;
    pub const FLEXANIMATION: i32 = 10;
    pub const SUBSCENE: i32 = 11;
    pub const LOOP: i32 = 12;
    pub const INTERRUPT: i32 = 13;
    pub const STOPPOINT: i32 = 14;
    pub const PERMIT_RESPONSES: i32 = 15;
    pub const GENERIC: i32 = 16;
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VcdEvent {
    pub kind: i32,
    pub name: String,
    pub start: f64,
    /// −1 for an event with no length.
    pub end: f64,
    pub param1: String,
    pub param2: String,
    pub param3: String,
    /// "" for a scene-level event.
    pub actor: String,
    pub channel: String,
    /// A speak event's caption ("" = the sound's name).
    pub cc_token: String,
    /// 0 master, 1 slave, 2 disabled.
    pub cc_type: i32,
    /// −1 forever.
    pub loop_count: i32,
    pub active: bool,
    pub resume_condition: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VcdScene {
    pub events: Vec<VcdEvent>,
    pub actors: Vec<String>,
    /// The end of the last event.
    pub duration: f64,
}

const SCENE_IMAGE_ID: u32 = 0x4649_5356; // 'VSIF'
const BVCD_TAG: i32 = 0x6463_7662; // 'bvcd'

/// CRC-32 (IEEE) over each UTF-16 unit's low byte, as the TypeScript takes them.
fn crc32(text: &str) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for unit in text.encode_utf16() {
        let mut c = (crc ^ u32::from(unit)) & 0xff;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        crc = c ^ (crc >> 8);
    }
    !crc
}

/// The image's key for a scene path ("scenes/test_chamber/ai_00_a_entry.vcd").
pub fn scene_image_key(path: &str) -> u32 {
    let p = path.to_lowercase().replace('/', "\\");
    match p.find("scenes\\") {
        Some(i) => crc32(&p[i..]),
        None => crc32(&format!("scenes\\{p}")),
    }
}

/// Scenes looked up by path, decoded when first asked for.
pub struct SceneImage {
    bytes: Arc<[u8]>,
    strings: Vec<String>,
    entries: HashMap<u32, (i32, i32)>,
    cache: RefCell<HashMap<u32, Option<Arc<VcdScene>>>>,
}

impl SceneImage {
    pub fn new(bytes: Arc<[u8]>) -> Result<SceneImage> {
        let mut r = BinaryReader::new(&bytes, 0);
        if bytes.len() < 20 || r.u32()? != SCENE_IMAGE_ID {
            return err("scenes.image: bad id");
        }
        r.i32()?;
        let (scenes, count, at) = (r.i32()?, r.i32()?, r.i32()?);
        let mut strings = Vec::new();
        for _ in 0..count {
            let off = (r.u32()? as usize).min(bytes.len());
            let rest = &bytes[off..];
            strings.push(latin1(&rest[..rest.iter().position(|&b| b == 0).unwrap_or(rest.len())]));
        }
        let mut entries = HashMap::new();
        for i in 0..i64::from(scenes) {
            let o = i64::from(at) + i * 16;
            let Some(start) = usize::try_from(o).ok().filter(|o| o + 16 <= bytes.len()) else { break };
            let mut e = BinaryReader::new(&bytes, start);
            entries.insert(e.u32()?, (e.i32()?, e.i32()?));
        }
        Ok(SceneImage { bytes, strings, entries, cache: RefCell::default() })
    }

    pub fn scene_count(&self) -> usize {
        self.entries.len()
    }

    pub fn has(&self, path: &str) -> bool {
        self.entries.contains_key(&scene_image_key(path))
    }

    /// `None` when the image does not hold it or it does not read.
    pub fn scene(&self, path: &str) -> Option<Arc<VcdScene>> {
        let key = scene_image_key(path);
        if let Some(hit) = self.cache.borrow().get(&key) {
            return hit.clone();
        }
        let out = self.entries.get(&key).and_then(|&(offset, length)| self.read(offset, length)).map(Arc::new);
        self.cache.borrow_mut().insert(key, out.clone());
        out
    }

    fn read(&self, offset: i32, length: i32) -> Option<VcdScene> {
        let start = usize::try_from(offset).ok()?;
        let data = self.bytes.get(start..start.checked_add(usize::try_from(length).ok()?)?)?;
        let data = if is_valve_lzma(data) { Cow::from(decode_valve_lzma(data).ok()?) } else { Cow::from(data) };
        parse_binary_vcd(&data, |i| usize::try_from(i).ok().and_then(|i| self.strings.get(i)).cloned()).ok()
    }
}

struct Scene<'a, F> {
    r: BinaryReader<'a>,
    left: usize,
    str: F,
}

impl<F: Fn(i16) -> Option<String>> Scene<'_, F> {
    fn need(&mut self, n: usize) -> Result<()> {
        self.left = self.left.checked_sub(n).ok_or_else(|| FormatError("vcd: truncated".into()))?;
        Ok(())
    }
    fn u8(&mut self) -> Result<u8> {
        self.need(1)?;
        self.r.u8()
    }
    fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }
    fn i16(&mut self) -> Result<i16> {
        self.need(2)?;
        self.r.i16()
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(self.i16()? as u16)
    }
    fn i32(&mut self) -> Result<i32> {
        self.need(4)?;
        self.r.i32()
    }
    fn f32(&mut self) -> Result<f64> {
        self.need(4)?;
        Ok(f64::from(self.r.f32()?))
    }
    fn s(&mut self) -> Result<String> {
        let i = self.i16()?;
        Ok((self.str)(i).unwrap_or_default())
    }
    fn skip(&mut self, n: usize) -> Result<()> {
        self.need(n)?;
        self.r.skip(n);
        Ok(())
    }

    fn event(&mut self, actor: &str, channel: &str) -> Result<VcdEvent> {
        let mut e = VcdEvent {
            kind: i32::from(self.i8()?),
            name: self.s()?,
            start: self.f32()?,
            end: self.f32()?,
            param1: self.s()?,
            param2: self.s()?,
            param3: self.s()?,
            actor: actor.into(),
            channel: channel.into(),
            ..VcdEvent::default()
        };
        // The ramp.
        let n = usize::from(self.u8()?);
        self.skip(n * 5)?;
        let flags = self.u8()?;
        self.f32()?; // distance to target
        // Relative and timing tags.
        for _ in 0..2 {
            let n = usize::from(self.u8()?);
            self.skip(n * 3)?;
        }
        // Absolute tags, twice.
        for _ in 0..2 {
            let n = usize::from(self.u8()?);
            self.skip(n * 4)?;
        }
        if e.kind == vcd_event::GESTURE {
            self.f32()?;
        }
        if self.i8()? == 1 {
            self.skip(4)?;
        }
        for _ in 0..self.u8()? {
            self.i16()?;
            let combo = self.u8()? & 2 != 0;
            self.skip(8)?;
            let n = self.i16()?;
            // The TypeScript steps back over a count below zero; no scene has one.
            self.skip(usize::from(n.max(0) as u16) * 7)?;
            if combo {
                let m = usize::from(self.u16()?);
                self.skip(m * 7)?;
            }
        }
        if e.kind == vcd_event::LOOP {
            e.loop_count = i32::from(self.i8()?);
        }
        if e.kind == vcd_event::SPEAK {
            e.cc_type = i32::from(self.i8()?);
            e.cc_token = self.s()?;
            self.i8()?;
        }
        e.active = flags & 8 != 0;
        e.resume_condition = flags & 1 != 0;
        Ok(e)
    }
}

/// CChoreoScene::RestoreFromBinaryBuffer, version 4. `str` gives a string of the pool.
pub fn parse_binary_vcd(data: &[u8], str: impl Fn(i16) -> Option<String>) -> Result<VcdScene> {
    let mut s = Scene { r: BinaryReader::new(data, 0), left: data.len(), str };
    if s.i32()? != BVCD_TAG {
        return err("vcd: not bvcd");
    }
    if s.u8()? != 4 {
        return err("vcd: unsupported version");
    }
    s.i32()?; // crc
    let mut events = Vec::new();
    let mut actors = Vec::new();
    for _ in 0..s.u8()? {
        events.push(s.event("", "")?);
    }
    for _ in 0..s.u8()? {
        let actor = s.s()?;
        for _ in 0..s.u8()? {
            let channel = s.s()?;
            for _ in 0..s.u8()? {
                events.push(s.event(&actor, &channel)?);
            }
            s.i8()?; // channel active
        }
        s.i8()?; // actor active
        actors.push(actor);
    }
    let mut duration = 0.0;
    for e in &events {
        duration = js::max(duration, if e.end >= 0.0 { e.end } else { e.start });
    }
    events.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    Ok(VcdScene { events, actors, duration })
}
