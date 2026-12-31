//! The player's half of the match (`client/tf2-client.ts`, its network half, as `cs-client/src/net.rs` has it): the
//! mirror of the server's entities, the clock and the samples others are drawn from, the commands that go out, and
//! what the HUD is told. There is no prediction yet: this player is where the last snapshot says.

use crate::events;
use source_formats::math::QAngle;
use source_sim::Vec3;
use source_sim::constants::TICK_INTERVAL;
use source_sim::events::SimEvent;
use source_sim::game::rules::LIFE_ALIVE;
use source_sim::net::snapshot::EntityState;
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;
use std::collections::{BTreeSet, HashMap};
use tf2_client::hud::{Around, Entity, Items, Log, Name, Record, Score, Someone, Source, State, View};
use tf2_net::input::Sender;
use tf2_net::interp::{Buffer, RenderClock};
use tf2_net::snapshots::{Snapshots, TimedEvent};

/// What happened, for whoever draws and plays sounds.
#[derive(Clone, Debug, PartialEq)]
pub struct Happened(pub SimEvent);

pub struct Net {
    pub snap: Snapshots,
    pub clock: RenderClock,
    pub buffer: Buffer,
    pub sender: Sender,
    pub log: Log,
    pub view_angles: QAngle,
    /// Entities of the last snapshot.
    known: BTreeSet<u64>,
    pub timescale: f64,
    /// The eye of the last picture, and the page's own clock in seconds.
    pub eye: Vec3,
    pub now: f64,
    /// The server's time in that picture, in seconds.
    pub server_time: f64,
    pub happened: Vec<Happened>,
}

impl Default for Net {
    fn default() -> Self {
        Self {
            snap: Snapshots::default(),
            clock: RenderClock::default(),
            buffer: Buffer::default(),
            sender: Sender::default(),
            log: Log::default(),
            view_angles: Vec3::ZERO,
            known: BTreeSet::new(),
            timescale: 1.0,
            eye: Vec3::ZERO,
            now: 0.0,
            server_time: 0.0,
            happened: Vec::new(),
        }
    }
}

fn place(of: &EntityState) -> Vec3 {
    Vec3::new(num(Some(of), "ox"), num(Some(of), "oy"), num(Some(of), "oz"))
}

impl Net {
    /// Another player in the match, or the stream from its beginning. Commands go on being counted.
    pub fn restart(&mut self) {
        self.snap.reset();
        self.buffer.clear();
        self.known.clear();
        self.sender = Sender::after(self.sender.last());
        self.clock.resync();
    }

    pub fn local(&self) -> i32 {
        self.snap.local_entity as i32
    }
    pub fn me(&self) -> Option<&EntityState> {
        self.snap.local_player()
    }
    pub fn alive(&self) -> bool {
        self.me().is_some_and(|me| num(Some(me), "lifeState") as i32 == LIFE_ALIVE)
    }
    pub fn team(&self) -> i32 {
        num(self.me(), "team") as i32
    }

    /// A packet of the reliable stream. `now` is the page's clock in milliseconds, here and below.
    pub fn reliable(&mut self, bytes: &[u8], now: f64) {
        let Some((_, events)) = self.snap.on_reliable(bytes) else { return };
        for event in events {
            self.event(event);
        }
        // What came before its strings did.
        for held in self.snap.take_waiting() {
            self.snapshot(&held, now);
        }
    }

    pub fn snapshot(&mut self, bytes: &[u8], now: f64) {
        let Some(taken) = self.snap.on_snapshot(bytes) else { return };
        self.clock.on_snapshot(taken.tick, now);
        let t = taken.tick * TICK_INTERVAL;
        let mut present = BTreeSet::new();
        for entity in self.snap.entities() {
            present.insert(entity.key);
            self.buffer.push(t, entity);
        }
        for gone in self.known.difference(&present) {
            self.buffer.remove(*gone);
        }
        self.known = present;
        for event in taken.cosmetic {
            self.event(event);
        }
    }

    fn event(&mut self, timed: TimedEvent) {
        let (local, team) = (self.local(), self.team());
        if !timed.event.visible_to(local, team) {
            return;
        }
        let event = events::read(&timed.event);
        match &event {
            SimEvent::Cvar { name, value } => {
                self.cvar(name, value);
                return;
            }
            SimEvent::Teleport { player, yaw } => {
                self.buffer.teleported(u64::from(player.unsigned_abs()));
                if let Some(yaw) = yaw.filter(|_| *player == local) {
                    self.view_angles = Vec3::new(0.0, yaw, 0.0);
                }
            }
            _ => {}
        }
        let snap = &self.snap;
        let who = |id: i32| {
            let entity = snap.entity(u64::from(id.unsigned_abs()));
            let n = |name: &str| num(entity, name);
            let name = snap.roster.get(&u64::from(id.unsigned_abs())).map(|row| row.name.clone());
            Some(Someone {
                name: name.unwrap_or_default(),
                team: n("team") as i32,
                class: n("cls") as i32,
                health: n("health"),
                max_health: n("maxHealth"),
            })
        };
        let around = Around {
            now: self.now,
            local,
            who: &who,
            place: &|id| snap.entity(u64::from(id.unsigned_abs())).map(place),
            eye: Some(self.eye),
            sees: &|_| true,
            chance: &|| 0.0,
        };
        self.log.on(&event, &around);
        self.happened.push(Happened(event));
    }

    fn cvar(&mut self, name: &str, value: &str) {
        if let ("host_timescale", Ok(value)) = (name, value.parse::<f64>()) {
            self.timescale = if value > 0.0 { value } else { 1.0 };
            self.clock.set_rate(self.timescale);
        }
    }

    /// One command, packed for the server.
    pub fn command(&mut self, tick: f64, made: UserCmd) -> Option<Vec<u8>> {
        let _ = self.sender.command(tick, made);
        self.sender.packet(self.snap.ack_tick(), (self.clock.interp / TICK_INTERVAL).round())
    }

    /// What the HUD shows.
    pub fn hud(&mut self, map: &str, connected: bool, fps: f64, yaw: f64, items: &dyn Items) -> State {
        let now = self.server_time;
        let snap = &self.snap;
        let entities: Vec<Entity> = snap
            .entities()
            .map(|entity| Entity { id: entity.key as i32, kind: entity.schema.kind, record: entity as &dyn Record })
            .collect();
        let weapons: Vec<(i32, &dyn Record)> =
            snap.local_weapons().into_iter().map(|(slot, record)| (slot as i32, record as &dyn Record)).collect();
        let name = |(id, row): (&u64, &tf2_net::snapshots::RosterEntry)| {
            (*id as i32, Name { name: row.name.clone(), bot: row.bot })
        };
        let names: HashMap<i32, Name> = snap.roster.iter().map(name).collect();
        let score = |(id, row): (&u64, &source_sim::net::protocol::ScoreRow)| {
            let score = Score {
                score: row.score,
                kills: row.kills,
                deaths: row.deaths,
                assists: row.assists,
                ping_ms: row.ping_ms,
                dominating: row.dominating,
                stats: row.stats.clone(),
            };
            (*id as i32, score)
        };
        let scores: HashMap<i32, Score> = snap.scores.iter().map(score).collect();
        let source = Source {
            curtime: now,
            local: snap.local_entity as i32,
            player: snap.local_player().map(|me| me as &dyn Record),
            weapons: &weapons,
            rules: snap.rules().map(|rules| rules as &dyn Record),
            entities: &entities,
            names: &names,
            scores: &scores,
            map,
            server: snap.hello.as_ref().map(|hello| hello.name.as_str()),
            map_ends_at: snap.map_ends_at,
            view: Some(View { origin: self.eye, yaw }),
            items,
        };
        tf2_client::hud::state(&source, &mut self.log, self.now, connected, fps)
    }
}

pub fn num(of: Option<&EntityState>, name: &str) -> f64 {
    let Some(of) = of else { return 0.0 };
    let at = of.schema.fields.iter().position(|field| field.name == name);
    match at.and_then(|at| of.values.get(at)) {
        Some(NetValue::Num(n)) => *n,
        Some(NetValue::Bool(on)) => f64::from(u8::from(*on)),
        _ => 0.0,
    }
}
