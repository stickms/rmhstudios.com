//! Entity interpolation (C_BaseEntity::Interpolate with cl_interp_ratio 2): others are drawn where they were two
//! snapshots ago, so that there are always two to blend between.

use std::collections::BTreeMap;
use std::sync::Arc;

use source_formats::math::js;
use source_sim::constants::TICK_INTERVAL;
use source_sim::net::schema::{FieldKind, Schema};
use source_sim::net::snapshot::{EntityState, NetValue};

/// Snapshots come 33 times a second.
pub const SNAPSHOT_INTERVAL: f64 = 2.0 * TICK_INTERVAL;
pub const DEFAULT_INTERP: f64 = 2.0 * SNAPSHOT_INTERVAL;
/// cl_extrapolate_amount.
pub const MAX_EXTRAPOLATION: f64 = 0.25;
/// Nothing legal moves faster, in units a second: a longer way between two samples is a teleport,
const TELEPORT_SPEED: f64 = 4000.0;
/// but never one shorter than this.
const TELEPORT_MIN: f64 = 192.0;
const SAMPLES_MAX: usize = 16;
/// How far back arrivals count, in seconds.
const WINDOW: f64 = 1.0;
/// How much faster or slower the clock may be made to run, as a share of the time that passes.
const SLEW: f64 = 0.05;
/// A clock this far off is set, not slewed.
const JUMP: f64 = 0.25;

// ── The clock ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// The server's time, from when snapshots arrive: the least delayed of the last second sets it, and it is moved gently
/// so that what is drawn never jumps.
#[derive(Clone, Debug)]
pub struct RenderClock {
    /// How far behind the server others are drawn, in seconds.
    pub interp: f64,
    /// Server time less local time, as it is applied. None before the first snapshot.
    offset: Option<f64>,
    /// When snapshots came, and what each says the offset is.
    window: Vec<(f64, f64)>,
    last_local: f64,
    /// Local time when the clock was stopped, and the server time it shows.
    held: Option<(f64, f64)>,
    /// host_timescale: server time passes this much faster. Local time is read through a line that bends where the rate
    /// changes and has no steps.
    rate: f64,
    scaled: f64,
    last_raw: Option<f64>,
}

impl Default for RenderClock {
    fn default() -> Self {
        Self {
            interp: DEFAULT_INTERP,
            offset: None,
            window: Vec::new(),
            last_local: 0.0,
            held: None,
            rate: 1.0,
            scaled: 0.0,
            last_raw: None,
        }
    }
}

impl RenderClock {
    pub fn set_rate(&mut self, rate: f64) {
        self.rate = if rate.is_finite() && rate > 0.0 { rate } else { 1.0 };
    }

    fn local(&mut self, ms: f64) -> f64 {
        if self.rate == 1.0 && self.scaled == 0.0 {
            return ms / 1000.0;
        }
        let Some(last) = self.last_raw else {
            self.last_raw = Some(ms);
            self.scaled = ms / 1000.0;
            return self.scaled;
        };
        let passed = (ms - last) / 1000.0;
        if passed < 0.0 {
            return self.scaled + passed * self.rate;
        }
        self.scaled += passed * self.rate;
        self.last_raw = Some(ms);
        self.scaled
    }

    /// A snapshot of this tick arrived.
    pub fn on_snapshot(&mut self, tick: f64, ms: f64) {
        let now = self.local(ms);
        // One that was on its way when the clock was stopped came at that moment.
        let local = self.held.map_or(now, |(at, _)| at);
        let offset = tick * TICK_INTERVAL - local;
        self.window.push((local, offset));
        let old = self.window.iter().take_while(|(at, _)| *at < local - WINDOW).count();
        self.window.drain(..old);
        if self.offset.is_none() {
            self.offset = Some(offset);
            self.last_local = local;
        }
    }

    pub fn is_synced(&self) -> bool {
        self.offset.is_some()
    }

    /// Forgets what it knew. The next snapshot sets it.
    pub fn resync(&mut self) {
        self.offset = None;
        self.window.clear();
        self.held = None;
    }

    /// Stops with the match, for a pause. Server time stands until [`RenderClock::release`], and goes on from there as
    /// the server's own does, so nothing has to be put right afterwards.
    pub fn hold(&mut self, ms: f64) {
        if self.held.is_none() && self.is_synced() {
            let shown = self.server_time(ms);
            self.held = Some((self.last_local, shown));
        }
    }

    pub fn release(&mut self, ms: f64) {
        let Some((at, _)) = self.held else { return };
        let local = self.local(ms);
        let stood = js::max(0.0, local - at);
        self.held = None;
        self.offset = self.offset.map(|offset| offset - stood);
        for (at, offset) in &mut self.window {
            *offset -= stood;
            *at += stood;
        }
        self.last_local = local;
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// The server's time now, in seconds. Once a frame, with a clock that never goes back.
    pub fn server_time(&mut self, ms: f64) -> f64 {
        let local = self.local(ms);
        let Some(mut offset) = self.offset else { return 0.0 };
        if let Some((_, shown)) = self.held {
            return shown;
        }
        let passed = js::max(0.0, local - self.last_local);
        self.last_local = local;
        if let Some(target) = self.window.iter().map(|(_, offset)| *offset).reduce(f64::max) {
            let off = target - offset;
            let step = SLEW * passed;
            offset =
                if off.abs() > JUMP { target } else { offset + if off > step { step } else { js::max(off, -step) } };
        }
        self.offset = Some(offset);
        local + offset
    }

    /// The time others are drawn at.
    pub fn render_time(&mut self, ms: f64) -> f64 {
        self.server_time(ms) - self.interp
    }
}

// ── The samples ─────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct Sample {
    t: f64,
    serial: f64,
    values: Arc<[NetValue]>,
    /// Between the sample before and this one it was moved, and did not go there.
    teleport: bool,
}

/// How a field gets from one sample to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Line,
    /// The shorter way round.
    Turn,
    Step,
}

#[derive(Debug)]
struct Track {
    schema: Arc<Schema>,
    samples: Vec<Sample>,
    ways: Vec<Way>,
    pos: Option<[usize; 3]>,
    vel: Option<[usize; 3]>,
    moved: bool,
}

impl Track {
    fn new(schema: Arc<Schema>) -> Self {
        let way = |f: &source_sim::net::schema::Field| match f.kind {
            _ if f.private => Way::Step,
            FieldKind::Coord | FieldKind::F32 => Way::Line,
            FieldKind::Angle8 | FieldKind::Angle16 => Way::Turn,
            _ => Way::Step,
        };
        let three = |[x, y, z]: [&str; 3]| Some([schema.index(x)?, schema.index(y)?, schema.index(z)?]);
        Self {
            ways: schema.fields.iter().map(way).collect(),
            pos: three(["ox", "oy", "oz"]),
            vel: three(["vx", "vy", "vz"]),
            samples: Vec::new(),
            moved: false,
            schema,
        }
    }
}

/// Where what [`Buffer::sample`] gives comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Between two samples.
    Between,
    /// From the last one onwards, along its velocity.
    Beyond,
    /// At one end, standing.
    Held,
}

fn num(values: &[NetValue], at: usize) -> f64 {
    match values.get(at) {
        Some(NetValue::Num(n)) => *n,
        Some(NetValue::Bool(true)) => 1.0,
        Some(NetValue::Str(s)) if !s.is_empty() => 1.0,
        _ => 0.0,
    }
}

fn three(values: &[NetValue], at: [usize; 3]) -> [f64; 3] {
    at.map(|i| num(values, i))
}

fn turn(a: f64, b: f64, t: f64) -> f64 {
    let mut d = (b - a) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    a + d * t
}

/// What each entity was in the latest snapshots.
#[derive(Debug, Default)]
pub struct Buffer {
    tracks: BTreeMap<u64, Track>,
}

impl Buffer {
    /// The entity at a server time, in seconds. To be called for every entity of a snapshot.
    pub fn push(&mut self, t: f64, state: &EntityState) {
        let track = self.tracks.entry(state.key).or_insert_with(|| Track::new(state.schema.clone()));
        if !Arc::ptr_eq(&track.schema, &state.schema) {
            *track = Track::new(state.schema.clone());
        }
        let last = track.samples.last();
        if last.is_some_and(|last| t <= last.t) {
            return;
        }
        let same = last.filter(|last| last.serial == state.serial);
        let moved = std::mem::take(&mut track.moved);
        let far = |last: &Sample| {
            let Some(pos) = track.pos else { return false };
            let (now, then) = (three(&state.values, pos), three(&last.values, pos));
            let [x, y, z] = [now[0] - then[0], now[1] - then[1], now[2] - then[2]];
            let limit = js::max(TELEPORT_MIN, TELEPORT_SPEED * (t - last.t));
            x * x + y * y + z * z > limit * limit
        };
        let teleport = moved || same.is_none_or(far);
        if same.is_none() {
            // Another entity has the key now.
            track.samples.clear();
        }
        track.samples.push(Sample { t, serial: state.serial, values: state.values.clone(), teleport });
        if track.samples.len() > SAMPLES_MAX {
            track.samples.remove(0);
        }
    }

    /// The entity left the snapshot.
    pub fn remove(&mut self, key: u64) {
        self.tracks.remove(&key);
    }

    /// The server moved it: the next sample is jumped to.
    pub fn teleported(&mut self, key: u64) {
        if let Some(track) = self.tracks.get_mut(&key) {
            track.moved = true;
        }
    }

    pub fn has(&self, key: u64) -> bool {
        self.tracks.contains_key(&key)
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
    }

    /// Lets go of what is long past. Once a frame, with the render time.
    pub fn prune(&mut self, render_time: f64) {
        for track in self.tracks.values_mut() {
            let newer = track.samples.iter().skip(1);
            let old = newer.take_while(|s| s.t < render_time - 0.5).count().min(track.samples.len().saturating_sub(2));
            track.samples.drain(..old);
        }
    }

    pub fn schema(&self, key: u64) -> Option<&Arc<Schema>> {
        self.tracks.get(&key).map(|t| &t.schema)
    }

    /// Writes the entity's fields at a time into `out`, in the order of its schema. None for an entity that is not
    /// known.
    pub fn sample(&self, key: u64, time: f64, out: &mut Vec<NetValue>) -> Option<Found> {
        let track = self.tracks.get(&key)?;
        let (first, newest) = (track.samples.first()?, track.samples.last()?);
        out.clear();
        if time >= newest.t {
            out.extend_from_slice(&newest.values);
            return Some(self.beyond(track, newest, time, out));
        }
        if time <= first.t {
            out.extend_from_slice(&first.values);
            return Some(Found::Held);
        }
        let at = track.samples.iter().position(|s| s.t > time)?;
        let (a, b) = (track.samples.get(at.checked_sub(1)?)?, track.samples.get(at)?);
        out.extend_from_slice(&a.values);
        if b.teleport {
            return Some(Found::Between);
        }
        let f = (time - a.t) / (b.t - a.t);
        for (i, (way, out)) in track.ways.iter().zip(out).enumerate() {
            let (from, to) = (num(&a.values, i), num(&b.values, i));
            match way {
                Way::Line => *out = NetValue::Num(from + (to - from) * f),
                Way::Turn => *out = NetValue::Num(turn(from, to, f)),
                Way::Step => {}
            }
        }
        Some(Found::Between)
    }

    fn beyond(&self, track: &Track, newest: &Sample, time: f64, out: &mut [NetValue]) -> Found {
        let ahead = js::min(time - newest.t, MAX_EXTRAPOLATION);
        let Some(pos) = track.pos.filter(|_| ahead > 0.0) else { return Found::Held };
        let mut speed = track.vel.map_or([0.0; 3], |vel| three(&newest.values, vel));
        let at = three(&newest.values, pos);
        if speed == [0.0; 3]
            && !newest.teleport
            && let Some(before) = track.samples.iter().rev().nth(1).filter(|s| newest.t > s.t)
        {
            let then = three(&before.values, pos);
            speed = [0, 1, 2].map(|i| (at[i] - then[i]) / (newest.t - before.t));
        }
        if speed == [0.0; 3] {
            return Found::Held;
        }
        for i in 0..3 {
            if let Some(out) = out.get_mut(pos[i]) {
                *out = NetValue::Num(at[i] + speed[i] * ahead);
            }
        }
        Found::Beyond
    }
}
