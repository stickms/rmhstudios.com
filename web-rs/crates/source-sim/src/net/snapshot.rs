//! `net/snapshot.ts`: the world per client, delta-encoded against the last snapshot that client
//! acknowledged, within a byte budget, filtered by owner and PVS. Fully schema-driven: nothing here knows
//! what a rocket is. The game captures its entities into a [`CapturedFrame`] ([`capture_record`]).

use super::bitbuf::{
    BitReader, BitWriter, COORD_FRACTIONAL_BITS, MAX_COORD, quantize_angle, quantize_coord, to_uint32,
};
use super::event_codec::{StringLookup, WireEvent, read_event};
use super::schema::{self, FieldKind, Schema};
use super::string_table::{ClientStringKnowledge, ServerStringTable};
use crate::Vec3;
use crate::game::v::js;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

pub const SNAPSHOT_TAG: u32 = 0x53;
pub const SNAPSHOT_MAX_BYTES: usize = 1400;
pub const EVENT_BUDGET_BYTES: usize = 320;
pub const SNAPSHOT_HISTORY: usize = 64;
pub const PVS_NEAR_DISTANCE: f64 = 512.0;
pub const RULES_KEY: u64 = 0;
pub const WEAPON_KEY_BASE: u64 = 1 << 20;
pub const MAX_STR_BYTES: usize = 255;
pub const SNAPSHOT_COORD_RANGE: f64 = MAX_COORD;

pub fn weapon_key(player: u32, slot: u32) -> u64 {
    WEAPON_KEY_BASE + u64::from(player) * 8 + u64::from(slot)
}

/// Classnames sent whatever the PVS says (with players, brush entities and schemas 192 to 255).
pub const ALWAYS_CLASSNAMES: [&str; 14] = [
    "item_teamflag", "team_control_point", "team_control_point_master", "team_control_point_round",
    "trigger_capture_area", "team_round_timer", "team_train_watcher", "mapobj_cart_dispenser", "func_tracktrain",
    "tf_objective_resource", "tf_logic_koth", "tf_logic_arena", "func_capturezone", "func_respawnroomvisualizer",
];

/// A field's value. Canonical values compare as the TypeScript's `===` does.
#[derive(Clone, Debug, PartialEq)]
pub enum NetValue {
    Num(f64),
    Str(Arc<str>),
    Bool(bool),
}

impl NetValue {
    /// The value as a number; what is not one is 0.
    pub fn num(&self) -> f64 {
        let n = match self {
            NetValue::Num(n) => *n,
            NetValue::Bool(b) => f64::from(u8::from(*b)),
            NetValue::Str(s) => s.trim().parse().unwrap_or(0.0),
        };
        if n.is_finite() { n } else { 0.0 }
    }

    fn truthy(&self) -> bool {
        match self {
            NetValue::Num(n) => *n != 0.0 && !n.is_nan(),
            NetValue::Bool(b) => *b,
            NetValue::Str(s) => !s.is_empty(),
        }
    }

    pub fn zero(kind: FieldKind) -> NetValue {
        match kind {
            FieldKind::Str => NetValue::Str("".into()),
            FieldKind::Bool => NetValue::Bool(false),
            _ => NetValue::Num(0.0),
        }
    }
}

fn is_whole_varint(v: f64) -> bool {
    v.is_finite() && v.fract() == 0.0 && v.abs() <= f64::from(0x3fff_ffff)
}

fn canon_f32(v: f64, exact: bool) -> f64 {
    if v == 0.0 {
        0.0
    } else if exact || is_whole_varint(v) {
        v
    } else {
        js::fround(v)
    }
}

fn or_zero(v: f64) -> f64 {
    if v == 0.0 || v.is_nan() { 0.0 } else { v }
}

/// Cuts a string to at most `max` UTF-8 bytes on a character boundary.
fn clamp_utf8(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// The value `kind` decodes to after a round trip (what the client will hold).
pub fn canonical_value(kind: FieldKind, v: &NetValue, exact: bool) -> NetValue {
    let int = |lo: f64, hi: f64| {
        let n = or_zero(js::round(v.num()));
        NetValue::Num(if n < lo {
            lo
        } else if n > hi {
            hi
        } else {
            n
        })
    };
    match kind {
        FieldKind::Bool => NetValue::Bool(v.truthy()),
        FieldKind::Str => match v {
            NetValue::Str(s) if s.len() <= MAX_STR_BYTES => NetValue::Str(s.clone()),
            NetValue::Str(s) => NetValue::Str(clamp_utf8(s, MAX_STR_BYTES).into()),
            NetValue::Num(n) => NetValue::Str(n.to_string().into()),
            NetValue::Bool(b) => NetValue::Str(b.to_string().into()),
        },
        FieldKind::F32 => NetValue::Num(canon_f32(v.num(), exact)),
        FieldKind::Coord if exact => NetValue::Num(canon_f32(v.num(), true)),
        FieldKind::Coord => NetValue::Num(or_zero(quantize_coord(v.num(), COORD_FRACTIONAL_BITS))),
        FieldKind::Angle8 => NetValue::Num(or_zero(quantize_angle(v.num(), 8))),
        FieldKind::Angle16 => NetValue::Num(or_zero(quantize_angle(v.num(), 16))),
        FieldKind::I8 => int(-128.0, 127.0),
        FieldKind::U8 => int(0.0, 255.0),
        FieldKind::I16 => int(-32768.0, 32767.0),
        FieldKind::U16 => int(0.0, 65535.0),
        FieldKind::I32 => int(-2_147_483_648.0, 2_147_483_647.0),
        FieldKind::U32 => int(0.0, 4_294_967_295.0),
    }
}

fn write_f32(w: &mut BitWriter, v: f64, exact: bool) {
    if v == 0.0 {
        w.write_bits(0, 2);
    } else if is_whole_varint(v) {
        w.write_bits(1, 2);
        w.write_var_int(v);
    } else if !exact || js::fround(v) == v {
        w.write_bits(2, 2);
        w.write_float32(v);
    } else {
        w.write_bits(3, 2);
        w.write_float64(v);
    }
}

fn read_f32(r: &mut BitReader) -> f64 {
    match r.read_bits(2) {
        0 => 0.0,
        1 => r.read_var_int(),
        2 => r.read_float32(),
        _ => r.read_float64(),
    }
}

/// Writes a canonical value.
pub fn write_field_value(
    w: &mut BitWriter,
    kind: FieldKind,
    v: &NetValue,
    exact: bool,
    table: &mut ServerStringTable,
    used: &mut Vec<usize>,
) {
    match kind {
        FieldKind::Bool => w.write_bit(v.truthy()),
        FieldKind::I8 | FieldKind::U8 => w.write_bits(to_uint32(v.num()) & 0xff, 8),
        FieldKind::I16 | FieldKind::I32 => w.write_var_int(v.num()),
        FieldKind::U16 | FieldKind::U32 => w.write_var_uint(v.num()),
        FieldKind::Angle8 => w.write_angle(v.num(), 8),
        FieldKind::Angle16 => w.write_angle(v.num(), 16),
        FieldKind::Coord if exact => write_f32(w, v.num(), true),
        FieldKind::Coord => w.write_coord(v.num(), COORD_FRACTIONAL_BITS),
        FieldKind::F32 => write_f32(w, v.num(), exact),
        FieldKind::Str => {
            let s = match v {
                NetValue::Str(s) => &**s,
                _ => "",
            };
            match table.id_for(s) {
                Some(id) => {
                    w.write_bit(true);
                    w.write_var_uint(id as f64);
                    if id > 0 {
                        used.push(id);
                    }
                }
                None => {
                    w.write_bit(false);
                    w.write_string(s, MAX_STR_BYTES);
                }
            }
        }
    }
}

pub fn read_field_value(r: &mut BitReader, kind: FieldKind, exact: bool, lookup: StringLookup) -> NetValue {
    NetValue::Num(match kind {
        FieldKind::Bool => return NetValue::Bool(r.read_bit()),
        FieldKind::I8 => {
            let b = r.read_bits(8);
            f64::from(b as u8 as i8)
        }
        FieldKind::U8 => f64::from(r.read_bits(8)),
        FieldKind::I16 | FieldKind::I32 => r.read_var_int(),
        FieldKind::U16 | FieldKind::U32 => r.read_var_uint(),
        FieldKind::Angle8 => r.read_angle(8),
        FieldKind::Angle16 => r.read_angle(16),
        FieldKind::Coord if exact => read_f32(r),
        FieldKind::Coord => r.read_coord(COORD_FRACTIONAL_BITS),
        FieldKind::F32 => read_f32(r),
        FieldKind::Str => {
            let s = if r.read_bit() {
                lookup(r.read_var_uint()).unwrap_or_default()
            } else {
                r.read_string(MAX_STR_BYTES)
            };
            return NetValue::Str(s.into());
        }
    })
}

/// One entity as a client holds it.
#[derive(Clone, Debug)]
pub struct EntityState {
    pub key: u64,
    pub serial: f64,
    pub schema: Arc<Schema>,
    /// Seen as its owner: private fields present, exact numbers.
    pub owner: bool,
    pub values: Arc<[NetValue]>,
}

/// A client's whole mirror at one tick.
#[derive(Clone, Debug, Default)]
pub struct SnapshotFrame {
    pub tick: f64,
    pub states: BTreeMap<u64, EntityState>,
}

impl SnapshotFrame {
    pub fn get(&self, key: u64) -> Option<&EntityState> {
        self.states.get(&key)
    }
}

/// Which players a world entity is transmitted to; `None` is everyone.
pub type Transmit = Option<Arc<dyn Fn(i32) -> bool + Send + Sync>>;

/// One entity in a captured world frame.
#[derive(Clone)]
pub struct CapturedEntity {
    pub key: u64,
    pub serial: f64,
    pub schema: Arc<Schema>,
    /// The player whose client sees the owner view; −1 for none.
    pub owner_id: i32,
    /// Only the owner receives it (weapons).
    pub owner_only: bool,
    pub transmit: Transmit,
    /// Public canonical values (private fields at zero).
    pub pub_values: Arc<[NetValue]>,
    pub own_values: Option<Arc<[NetValue]>>,
    pub pos: Vec3,
    /// Ignores the PVS.
    pub always: bool,
    /// BSP cluster of the entity's centre (−1 unknown).
    pub cluster: i32,
}

#[derive(Clone, Default)]
pub struct CapturedFrame {
    pub tick: f64,
    /// Sorted by key.
    pub list: Vec<CapturedEntity>,
}

/// Canonical values of one view; `prev` is kept when nothing changed, so deltas compare by pointer.
pub fn canon_array(
    schema: &Schema,
    rec: &[NetValue],
    exact: bool,
    prev: Option<&Arc<[NetValue]>>,
) -> Arc<[NetValue]> {
    let out: Vec<NetValue> = schema
        .fields
        .iter()
        .enumerate()
        .map(|(i, f)| match rec.get(i) {
            Some(v) if exact || !f.private => canonical_value(f.kind, v, exact),
            _ => NetValue::zero(f.kind),
        })
        .collect();
    match prev {
        Some(p) if p[..] == out[..] => p.clone(),
        _ => out.into(),
    }
}

/// How a record is networked.
#[derive(Clone)]
pub struct CaptureOptions {
    pub owner_id: i32,
    pub owner_only: bool,
    pub transmit: Transmit,
    pub pos: Vec3,
    pub always: bool,
    pub cluster: i32,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self { owner_id: -1, owner_only: false, transmit: None, pos: Vec3::ZERO, always: true, cluster: -1 }
    }
}

/// A captured entity from a record: one value per field of the schema, in order.
pub fn capture_record(
    key: u64,
    serial: f64,
    schema: &Arc<Schema>,
    rec: &[NetValue],
    opts: CaptureOptions,
    previous: Option<&CapturedEntity>,
) -> CapturedEntity {
    let same = previous.filter(|p| p.serial == serial && p.schema.id == schema.id);
    let pub_values = canon_array(schema, rec, false, same.map(|p| &p.pub_values));
    let own_values = (opts.owner_id >= 0 && schema.has_private)
        .then(|| canon_array(schema, rec, true, same.and_then(|p| p.own_values.as_ref())));
    CapturedEntity {
        key,
        serial,
        schema: schema.clone(),
        owner_id: opts.owner_id,
        owner_only: opts.owner_only,
        transmit: opts.transmit,
        pub_values,
        own_values,
        pos: opts.pos,
        always: opts.always,
        cluster: opts.cluster,
    }
}

/// The potentially-visible set of a map (CM_ClusterPVS and the leaf lookup).
pub trait Pvs {
    /// The cluster of a point, −1 unknown.
    fn cluster_at(&self, point: Vec3) -> i32;
    /// Whether `cluster` can be seen from `from`.
    fn visible(&self, from: i32, cluster: i32) -> bool;
}

#[derive(Clone, Copy, Debug)]
pub struct SnapshotViewer {
    /// The client's player entity id (−1 before it has one).
    pub entity_id: i32,
    /// Eye position; `None` is everything visible.
    pub eye: Option<Vec3>,
}

/// An event already encoded, waiting for a snapshot or a reliable packet.
#[derive(Clone, Debug)]
pub struct EncodedEvent {
    pub tick: f64,
    pub bytes: Vec<u8>,
    pub bit_length: usize,
    /// String ids it uses (definitions must reach the client first).
    pub strings: Vec<usize>,
}

/// The server's bookkeeping for one client.
#[derive(Default)]
pub struct ClientSnapshotState {
    /// Frames sent, oldest first.
    pub frames: VecDeque<Arc<SnapshotFrame>>,
    pub ack_tick: f64,
    pub pending_events: Vec<EncodedEvent>,
    /// Tick each entity was last written (priority starvation).
    pub last_sent: HashMap<u64, f64>,
    pub strings: ClientStringKnowledge,
    pub bytes_sent: usize,
    pub snapshots_sent: usize,
    pub full_snapshots: usize,
}

impl ClientSnapshotState {
    /// Records an ack; acks only move forward, and only to a tick that was sent.
    pub fn acknowledge(&mut self, tick: f64) {
        if tick <= self.ack_tick || !self.frames.iter().any(|f| f.tick == tick) {
            return;
        }
        self.ack_tick = tick;
        while self.frames.front().is_some_and(|f| f.tick < tick) {
            self.frames.pop_front();
        }
    }

    pub fn baseline(&self) -> Option<Arc<SnapshotFrame>> {
        if self.ack_tick <= 0.0 {
            return None;
        }
        self.frames.iter().find(|f| f.tick == self.ack_tick).cloned()
    }

    pub fn push_frame(&mut self, frame: SnapshotFrame) {
        self.frames.push_back(Arc::new(frame));
        while self.frames.len() > SNAPSHOT_HISTORY {
            self.frames.pop_front();
        }
    }

    /// Forgets everything (a rejoin): the next snapshot is full.
    pub fn reset(&mut self) {
        self.frames.clear();
        self.ack_tick = 0.0;
        self.pending_events.clear();
        self.last_sent.clear();
    }
}

const OP_UPDATE: u32 = 0;
const OP_CREATE: u32 = 1;
const OP_REMOVE: u32 = 2;

struct Op {
    kind: u32,
    key: u64,
    target: Option<EntityState>,
    base: Option<Arc<[NetValue]>>,
    prio: f64,
}

fn write_field_changes(
    w: &mut BitWriter,
    state: &EntityState,
    base: Option<&[NetValue]>,
    table: &mut ServerStringTable,
    used: &mut Vec<usize>,
) {
    let mut next = 0;
    for (i, f) in state.schema.fields.iter().enumerate() {
        if !(state.owner || !f.private) {
            continue;
        }
        let v = &state.values[i];
        let unchanged = match base {
            Some(b) => *v == b[i],
            None => *v == NetValue::zero(f.kind),
        };
        if unchanged {
            continue;
        }
        w.write_bit(true);
        let skip = i - next;
        w.write_bit(skip != 0);
        if skip != 0 {
            w.write_var_uint((skip - 1) as f64);
        }
        write_field_value(w, f.kind, v, state.owner, table, used);
        next = i + 1;
    }
    w.write_bit(false);
}

fn same_values(a: &[NetValue], b: &[NetValue], schema: &Schema, owner: bool) -> bool {
    schema.fields.iter().enumerate().all(|(i, f)| !(owner || !f.private) || a[i] == b[i])
}

pub struct EncodeParams {
    pub tick: f64,
    /// Last command number the server ran for this client's player.
    pub ack_cmd: f64,
    pub viewer: SnapshotViewer,
    pub max_bytes: usize,
}

pub struct EncodedSnapshot {
    pub bytes: Vec<u8>,
    /// String ids this snapshot uses that the client had not been sent.
    pub new_strings: Vec<usize>,
    pub full: bool,
    /// Entity ops that did not fit.
    pub deferred: usize,
}

/// Encodes one client's snapshot; `table` is the match's.
pub fn encode_snapshot(
    table: &mut ServerStringTable,
    client: &mut ClientSnapshotState,
    captured: &CapturedFrame,
    pvs: Option<&dyn Pvs>,
    p: &EncodeParams,
) -> EncodedSnapshot {
    let mut w = BitWriter::with_limit(p.max_bytes);
    let mut used: Vec<usize> = Vec::new();
    let base = client.baseline();
    let empty = SnapshotFrame::default();
    let base_frame = base.as_deref().unwrap_or(&empty);
    let me = p.viewer.entity_id;
    let tick = p.tick;

    w.write_u8(f64::from(SNAPSHOT_TAG));
    w.write_var_uint(tick);
    w.write_var_uint(base.as_ref().map_or(0.0, |b| b.tick));
    w.write_var_uint(f64::from(me + 1));
    w.write_var_uint(p.ack_cmd);

    // Cosmetic events, dropped beyond their budget.
    let mut evw = BitWriter::with_limit(EVENT_BUDGET_BYTES);
    let mut count = 0;
    for e in client.pending_events.drain(..) {
        let mark = evw.mark();
        evw.write_var_uint(js::max(0.0, tick - e.tick));
        evw.write_bits_from(&e.bytes, e.bit_length);
        if evw.overflowed {
            evw.rollback(mark);
            continue;
        }
        used.extend(e.strings);
        count += 1;
    }
    w.write_var_uint(f64::from(count));
    w.write_bits_from(evw.view(), evw.bit_length());

    let eye = p.viewer.eye;
    let view_cluster = match (pvs, eye) {
        (Some(pvs), Some(eye)) => pvs.cluster_at(eye),
        _ => -1,
    };
    let near_sq = PVS_NEAR_DISTANCE * PVS_NEAR_DISTANCE;
    let dist_sq = |pos: Vec3, eye: Vec3| {
        let (x, y, z) = (pos.x - eye.x, pos.y - eye.y, pos.z - eye.z);
        x * x + y * y + z * z
    };

    let mut ops: Vec<Op> = Vec::new();
    let mut baseline = base_frame.states.iter().peekable();
    let removal = |key: u64, state: &EntityState| Op {
        kind: OP_REMOVE,
        key,
        target: None,
        base: Some(state.values.clone()),
        prio: -2.0,
    };
    for c in &captured.list {
        if c.owner_only && c.owner_id != me {
            continue;
        }
        if c.transmit.as_ref().is_some_and(|t| !t(me)) {
            continue;
        }
        if !c.always
            && view_cluster >= 0
            && c.cluster >= 0
            && c.owner_id != me
            && pvs.is_some_and(|pvs| !pvs.visible(view_cluster, c.cluster))
            && eye.map_or(0.0, |eye| dist_sq(c.pos, eye)) > near_sq
        {
            continue;
        }
        while let Some((&k, s)) = baseline.next_if(|(k, _)| **k < c.key) {
            ops.push(removal(k, s));
        }
        let owner = c.owner_id == me && me >= 0 && c.own_values.is_some();
        let values = match &c.own_values {
            Some(own) if owner => own.clone(),
            _ => c.pub_values.clone(),
        };
        let b = baseline.next_if(|(k, _)| **k == c.key).map(|(_, s)| s);
        let prio = if (c.owner_id == me && me >= 0) || c.key == RULES_KEY {
            -1.0
        } else {
            let d = eye.map_or(0.0, |eye| dist_sq(c.pos, eye).sqrt());
            let waited = tick - client.last_sent.get(&c.key).copied().unwrap_or(0.0);
            (d + 64.0) / (1.0 + js::min(waited, 132.0) / 4.0)
        };
        let target = EntityState { key: c.key, serial: c.serial, schema: c.schema.clone(), owner, values };
        match b {
            Some(b) if b.serial == c.serial && b.schema.id == c.schema.id && b.owner == owner => {
                if Arc::ptr_eq(&b.values, &target.values) || same_values(&b.values, &target.values, &c.schema, owner) {
                    continue;
                }
                let base = Some(b.values.clone());
                ops.push(Op { kind: OP_UPDATE, key: c.key, target: Some(target), base, prio });
            }
            _ => {
                let base = b.map(|b| b.values.clone());
                ops.push(Op { kind: OP_CREATE, key: c.key, target: Some(target), base, prio });
            }
        }
    }
    for (&k, s) in baseline {
        ops.push(removal(k, s));
    }
    ops.sort_by(|a, b| a.prio.total_cmp(&b.prio).then(a.key.cmp(&b.key)));

    // Within the budget, keeping one bit for the terminator.
    let mut next = base_frame.states.clone();
    let mut deferred = 0;
    for op in ops {
        let mark = w.mark();
        let used_len = used.len();
        w.write_bit(true);
        w.write_var_uint(op.key as f64);
        w.write_bits(op.kind, 2);
        if let Some(t) = &op.target {
            if op.kind == OP_CREATE {
                w.write_var_uint(t.serial);
                w.write_var_uint(f64::from(t.schema.id));
                w.write_bit(t.owner);
                write_field_changes(&mut w, t, None, table, &mut used);
            } else {
                write_field_changes(&mut w, t, op.base.as_deref(), table, &mut used);
            }
        }
        if w.overflowed || w.bits_left() < 1 {
            w.rollback(mark);
            used.truncate(used_len);
            deferred += 1;
            continue;
        }
        match op.target {
            Some(t) => {
                client.last_sent.insert(op.key, tick);
                next.insert(op.key, t);
            }
            None => {
                next.remove(&op.key);
            }
        }
    }
    w.write_bit(false);

    client.push_frame(SnapshotFrame { tick, states: next });

    let mut new_strings = Vec::new();
    for id in used {
        if id > 0 && !client.strings.has(id) {
            client.strings.add(id);
            new_strings.push(id);
        }
    }
    let bytes = w.to_bytes();
    client.bytes_sent += bytes.len();
    client.snapshots_sent += 1;
    if base.is_none() {
        client.full_snapshots += 1;
    }
    EncodedSnapshot { bytes, new_strings, full: base.is_none(), deferred }
}

#[derive(Debug)]
pub struct DecodedSnapshot {
    pub tick: f64,
    pub base_tick: f64,
    /// The receiving client's player entity id (−1 none).
    pub local_entity: f64,
    pub ack_cmd: f64,
    pub frame: SnapshotFrame,
    /// Cosmetic events with the tick they happened on.
    pub events: Vec<(f64, WireEvent)>,
    pub created: Vec<u64>,
    pub updated: Vec<u64>,
    pub removed: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotDecodeError {
    Malformed,
    NoBaseline,
    UnknownSchema,
}

/// A snapshot's tick from its header, `None` when it is not a snapshot.
pub fn snapshot_tick(bytes: &[u8]) -> Option<f64> {
    let mut r = BitReader::new(bytes);
    if r.read_u8() != SNAPSHOT_TAG {
        return None;
    }
    let tick = r.read_var_uint();
    (!r.overflowed).then_some(tick)
}

fn read_field_changes(
    r: &mut BitReader,
    schema: &Schema,
    owner: bool,
    values: &mut [NetValue],
    lookup: StringLookup,
) -> bool {
    let mut next = 0.0;
    while r.read_bit() {
        let i = next + if r.read_bit() { r.read_var_uint() + 1.0 } else { 0.0 };
        if i >= schema.fields.len() as f64 || r.overflowed {
            return false;
        }
        let at = i as usize;
        let f = &schema.fields[at];
        if !(owner || !f.private) {
            return false;
        }
        values[at] = read_field_value(r, f.kind, owner, lookup);
        next = i + 1.0;
    }
    !r.overflowed
}

/// Decodes a snapshot against the client's frame history. `baseline(tick)` returns the frame the client
/// built for that tick.
pub fn decode_snapshot(
    bytes: &[u8],
    baseline: &dyn Fn(f64) -> Option<Arc<SnapshotFrame>>,
    lookup: StringLookup,
) -> Result<DecodedSnapshot, SnapshotDecodeError> {
    use SnapshotDecodeError::{Malformed, NoBaseline, UnknownSchema};
    let mut r = BitReader::new(bytes);
    if r.read_u8() != SNAPSHOT_TAG {
        return Err(Malformed);
    }
    let tick = r.read_var_uint();
    let base_tick = r.read_var_uint();
    let local_entity = r.read_var_uint() - 1.0;
    let ack_cmd = r.read_var_uint();
    let mut states = if base_tick == 0.0 {
        BTreeMap::new()
    } else {
        baseline(base_tick).ok_or(NoBaseline)?.states.clone()
    };

    let mut events = Vec::new();
    let count = r.read_var_uint();
    if count > 4096.0 {
        return Err(Malformed);
    }
    for _ in 0..count as usize {
        if r.overflowed {
            break;
        }
        let back = r.read_var_uint();
        events.push((tick - back, read_event(&mut r, lookup)));
    }

    let (mut created, mut updated, mut removed) = (Vec::new(), Vec::new(), Vec::new());
    let mut guard = 0;
    while r.read_bit() {
        guard += 1;
        if guard > 65536 || r.overflowed {
            return Err(Malformed);
        }
        // A varint holds at most 56 bits, so it fits.
        let key = r.read_var_uint() as u64;
        match r.read_bits(2) {
            OP_REMOVE => {
                if states.remove(&key).is_some() {
                    removed.push(key);
                }
            }
            OP_CREATE => {
                let serial = r.read_var_uint();
                let id = r.read_var_uint();
                let owner = r.read_bit();
                let schema = (id <= f64::from(u32::MAX))
                    .then(|| schema::by_id(id as u32))
                    .flatten()
                    .ok_or(UnknownSchema)?;
                let mut values: Vec<NetValue> = schema.fields.iter().map(|f| NetValue::zero(f.kind)).collect();
                if !read_field_changes(&mut r, &schema, owner, &mut values, lookup) {
                    return Err(Malformed);
                }
                states.insert(key, EntityState { key, serial, schema, owner, values: values.into() });
                created.push(key);
            }
            OP_UPDATE => {
                let state = states.get_mut(&key).ok_or(Malformed)?;
                let mut values = state.values.to_vec();
                let schema = state.schema.clone();
                if !read_field_changes(&mut r, &schema, state.owner, &mut values, lookup) {
                    return Err(Malformed);
                }
                state.values = values.into();
                updated.push(key);
            }
            _ => return Err(Malformed),
        }
    }
    if r.overflowed {
        return Err(Malformed);
    }
    Ok(DecodedSnapshot {
        tick,
        base_tick,
        local_entity,
        ack_cmd,
        frame: SnapshotFrame { tick, states },
        events,
        created,
        updated,
        removed,
    })
}
