//! The client's mirror of the server's entities (CL_ParsePacketEntities), fed by the reliable stream and the snapshots.
//! A snapshot is decoded against the one it was made from, of which the latest 64 are kept. The newest is what the next
//! input packet acknowledges.
//!
//! Between peers the two streams travel apart. A snapshot may then come late, and is dropped, or name a string whose
//! definition is still on its way, and is kept until that is here.

use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use source_sim::net::event_codec::WireEvent;
use source_sim::net::protocol::{Hello, ReliableMessage, ScoreRow, decode_reliable};
use source_sim::net::snapshot::{
    EntityState, NetValue, RULES_KEY, SNAPSHOT_HISTORY, SnapshotDecodeError, SnapshotFrame, WEAPON_KEY_BASE,
    decode_snapshot, snapshot_tick, weapon_key,
};
use source_sim::net::string_table::ClientStringTable;

/// A few ticks' worth of snapshots that wait for their strings.
const WAITING_MAX: usize = 8;
/// More entities than the engine has room for. A host that sends more only wants our memory.
const ENTITIES_MAX: usize = 4096;
const ROSTER_MAX: usize = 256;
const WEAPON_SLOTS: u32 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct TimedEvent {
    /// The server tick it happened on.
    pub tick: f64,
    pub event: WireEvent,
    /// False for the cosmetic ones that came with a snapshot.
    pub reliable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RosterEntry {
    pub name: String,
    pub bot: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub snapshots: u32,
    pub snapshot_bytes: usize,
    pub reliable: u32,
    pub reliable_bytes: usize,
    /// Older than the newest one that was taken.
    pub stale: u32,
    pub malformed: u32,
    pub no_baseline: u32,
    pub unknown_schema: u32,
    pub unknown_string: u32,
    pub bad_reliable: u32,
}

/// What a snapshot that was taken brought.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    pub tick: f64,
    pub base_tick: f64,
    /// The last of our commands that the server has run.
    pub ack_cmd: f64,
    pub created: Vec<u64>,
    pub updated: Vec<u64>,
    pub removed: Vec<u64>,
    pub cosmetic: Vec<TimedEvent>,
}

#[derive(Debug)]
pub struct Snapshots {
    pub strings: ClientStringTable,
    frames: VecDeque<Arc<SnapshotFrame>>,
    /// Our player's entity, −1 for none.
    pub local_entity: f64,
    pub ack_cmd: f64,
    pub hello: Option<Hello>,
    /// By entity.
    pub roster: BTreeMap<u64, RosterEntry>,
    pub scores: BTreeMap<u64, ScoreRow>,
    /// When the map's time is up, in server time. 0 without a limit.
    pub map_ends_at: f64,
    pub stats: Stats,
    waiting: VecDeque<Vec<u8>>,
}

impl Default for Snapshots {
    fn default() -> Self {
        Self {
            strings: ClientStringTable::default(),
            frames: VecDeque::new(),
            local_entity: -1.0,
            ack_cmd: 0.0,
            hello: None,
            roster: BTreeMap::new(),
            scores: BTreeMap::new(),
            map_ends_at: 0.0,
            stats: Stats::default(),
            waiting: VecDeque::new(),
        }
    }
}

/// Puts a row in, unless the table is full of others.
fn put<T>(table: &mut BTreeMap<u64, T>, entity: f64, row: T) {
    let key = entity as u64;
    if table.len() < ROSTER_MAX || table.contains_key(&key) {
        table.insert(key, row);
    }
}

impl Snapshots {
    pub fn latest(&self) -> Option<&Arc<SnapshotFrame>> {
        self.frames.back()
    }

    /// The tick the next input packet acknowledges, 0 before the first snapshot.
    pub fn ack_tick(&self) -> f64 {
        self.latest().map_or(0.0, |f| f.tick)
    }

    /// A packet of the reliable stream: its tick and the events in it. None when it is malformed. Then take
    /// [`Snapshots::take_waiting`].
    pub fn on_reliable(&mut self, bytes: &[u8]) -> Option<(f64, Vec<TimedEvent>)> {
        let Some(decoded) = decode_reliable(bytes, &mut self.strings) else {
            self.stats.bad_reliable += 1;
            return None;
        };
        self.stats.reliable += 1;
        self.stats.reliable_bytes += bytes.len();
        let tick = decoded.tick;
        let mut events = Vec::new();
        for message in decoded.messages {
            match message {
                ReliableMessage::Event(event) => events.push(TimedEvent { tick, event, reliable: true }),
                ReliableMessage::Hello(hello) => {
                    if self.hello.as_ref().is_some_and(|had| had.local_entity != hello.local_entity) {
                        self.reset();
                    }
                    self.local_entity = hello.local_entity;
                    self.hello = Some(hello);
                }
                ReliableMessage::Player(p) if p.present => {
                    put(&mut self.roster, p.entity, RosterEntry { name: p.name, bot: p.bot });
                }
                ReliableMessage::Player(p) => {
                    self.roster.remove(&(p.entity as u64));
                    self.scores.remove(&(p.entity as u64));
                }
                ReliableMessage::Scores { rows, map_ends_at } => {
                    self.map_ends_at = map_ends_at;
                    for row in rows {
                        put(&mut self.scores, row.entity, row);
                    }
                }
                ReliableMessage::String { .. } => {}
            }
        }
        Some((tick, events))
    }

    /// A snapshot, which is the newest frame then. None when it is stale or cannot be decoded: the server goes on from
    /// the frame that we keep acknowledging.
    pub fn on_snapshot(&mut self, bytes: &[u8]) -> Option<Taken> {
        let newest = self.latest().map(|f| f.tick);
        let is_old = |tick: f64| newest.is_some_and(|newest| tick <= newest);
        if snapshot_tick(bytes).is_some_and(is_old) {
            self.stats.stale += 1;
            return None;
        }
        let missing = Cell::new(false);
        let decoded = decode_snapshot(bytes, &|tick| self.frame(tick).cloned(), &|id| {
            let found = self.strings.get(id).map(str::to_owned);
            missing.set(missing.get() || found.is_none());
            found
        });
        let decoded = match decoded {
            Ok(decoded) if decoded.frame.states.len() <= ENTITIES_MAX => decoded,
            Ok(_) | Err(SnapshotDecodeError::Malformed) => {
                self.stats.malformed += 1;
                return None;
            }
            Err(SnapshotDecodeError::NoBaseline) => {
                self.stats.no_baseline += 1;
                return None;
            }
            Err(SnapshotDecodeError::UnknownSchema) => {
                self.stats.unknown_schema += 1;
                return None;
            }
        };
        if missing.get() {
            self.stats.unknown_string += 1;
            self.waiting.push_back(bytes.to_vec());
            if self.waiting.len() > WAITING_MAX {
                self.waiting.pop_front();
            }
            return None;
        }
        self.stats.snapshots += 1;
        self.stats.snapshot_bytes += bytes.len();
        self.frames.push_back(Arc::new(decoded.frame));
        // The server never goes back behind the frame it just used.
        while self.frames.len() > SNAPSHOT_HISTORY
            || (self.frames.len() > 1 && self.frames.front().is_some_and(|f| f.tick < decoded.base_tick))
        {
            self.frames.pop_front();
        }
        self.local_entity = decoded.local_entity;
        self.ack_cmd = decoded.ack_cmd;
        let cosmetic = |(tick, event)| TimedEvent { tick, event, reliable: false };
        Some(Taken {
            tick: decoded.tick,
            base_tick: decoded.base_tick,
            ack_cmd: decoded.ack_cmd,
            created: decoded.created,
            updated: decoded.updated,
            removed: decoded.removed,
            cosmetic: decoded.events.into_iter().map(cosmetic).collect(),
        })
    }

    /// The snapshots that waited for a string, oldest first, to be given to [`Snapshots::on_snapshot`] again.
    pub fn take_waiting(&mut self) -> Vec<Vec<u8>> {
        self.waiting.drain(..).collect()
    }

    fn frame(&self, tick: f64) -> Option<&Arc<SnapshotFrame>> {
        self.frames.iter().rev().find(|f| f.tick == tick)
    }

    /// An entity of the newest frame.
    pub fn entity(&self, key: u64) -> Option<&EntityState> {
        self.latest()?.get(key)
    }

    pub fn rules(&self) -> Option<&EntityState> {
        self.entity(RULES_KEY)
    }

    fn local(&self) -> Option<u32> {
        // An entity's id has at most 20 bits before it is a weapon's key.
        (self.local_entity >= 0.0 && self.local_entity < WEAPON_KEY_BASE as f64).then_some(self.local_entity as u32)
    }

    /// Our player, with what only its owner is sent.
    pub fn local_player(&self) -> Option<&EntityState> {
        self.entity(u64::from(self.local()?))
    }

    /// Our weapons by slot.
    pub fn local_weapons(&self) -> Vec<(usize, &EntityState)> {
        let Some(local) = self.local() else { return Vec::new() };
        (0..WEAPON_SLOTS).filter_map(|slot| Some((slot as usize, self.entity(weapon_key(local, slot))?))).collect()
    }

    /// Everything in the world, without the rules and the weapons.
    pub fn entities(&self) -> impl Iterator<Item = &EntityState> {
        let all = self.latest().into_iter().flat_map(|f| f.states.values());
        all.filter(|s| s.key != RULES_KEY && s.key < WEAPON_KEY_BASE)
    }

    /// Another match, or another player. What was heard in the reliable stream before stays defined.
    pub fn reset(&mut self) {
        self.waiting.clear();
        self.frames.clear();
        self.local_entity = -1.0;
        self.ack_cmd = 0.0;
        self.roster.clear();
        self.scores.clear();
    }
}

/// A field of an entity by its name.
pub fn field<'a>(of: &'a EntityState, name: &str) -> Option<&'a NetValue> {
    of.values.get(of.schema.index(name)?)
}
