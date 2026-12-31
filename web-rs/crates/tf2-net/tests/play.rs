//! The client of a match, against the TypeScript's, bit by bit (`compare/play.ts`): the snapshots, the commands, the
//! prediction, the clock and the interpolation, over a connection that delays, loses and reorders.

mod common;

use std::collections::BTreeSet;

use common::{b64, bytes, compare};
use serde_json::{Value, json};
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::constants::TICK_INTERVAL;
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, box_brush, room_brushes};
use source_sim::game::weapons::Kind;
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;
use tf2_net::input::Sender;
use tf2_net::interp::{Buffer, Found, RenderClock};
use tf2_net::predict::{Authority, Prediction};
use tf2_net::sim::SimPlayer;
use tf2_net::snapshots::{Snapshots, TimedEvent};

fn hash(values: &[NetValue]) -> u32 {
    let mut h = 0x811c_9dc5u32;
    let mut all = |bytes: &[u8]| {
        for b in bytes {
            h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
        }
    };
    for v in values {
        match v {
            NetValue::Str(s) => all(s.as_bytes()),
            NetValue::Num(n) => all(&(n + 0.0).to_le_bytes()),
            NetValue::Bool(b) => all(&f64::from(u8::from(*b)).to_le_bytes()),
        }
    }
    h
}

/// `roomClientWorld` of the TypeScript's tests.
fn room() -> World {
    let v = Vec3::new;
    let mut brushes = room_brushes(1024.0, 512.0, 32.0);
    brushes.push(box_brush(v(-200.0, -300.0, 0.0), v(-100.0, -200.0, 64.0)));
    brushes.push(box_brush(v(150.0, 100.0, 0.0), v(300.0, 260.0, 16.0)));
    brushes.push(box_brush(v(300.0, -500.0, 0.0), v(420.0, -380.0, 120.0)));
    let spawn = BspEntity { props: vec![("classname".into(), "worldspawn".into())] };
    let options = WorldOptions { is_server: false, lag_compensation: false, ..Default::default() };
    World::new(Map::Still(Box::new(BoxWorld::new(brushes))), vec![spawn], options, RulesOptions::default(), &[])
}

struct Client {
    wild: bool,
    snapshots: Snapshots,
    me: Prediction<SimPlayer>,
    clock: RenderClock,
    buffer: Buffer,
    known: BTreeSet<u64>,
}

fn kinds(events: &[TimedEvent]) -> Vec<&str> {
    events.iter().map(|e| e.event.kind.as_str()).collect()
}

impl Client {
    fn player(&self) -> Value {
        use tf2_net::predict::Predicted;
        let (me, o) = (&self.me, self.me.player.origin());
        let (world, id) = (&me.player.world, me.player.id());
        let (p, v) = (world.tf_player(id).unwrap(), world.entity(id).unwrap().velocity);
        let held = p.active_weapon().map(|w| {
            let real = w.kind != Kind::Stub;
            json!([
                w.stats.defindex,
                w.clip,
                w.next_primary_attack,
                w.next_secondary_attack,
                w.time_weapon_idle,
                w.reload_mode,
                w.in_reload,
                real.then_some(w.tf.crit_bucket),
                real.then_some(w.tf.vm_activity_seq)
            ])
        });
        let m = &p.mv;
        let state = json!([
            v.x,
            v.y,
            v.z,
            m.flags,
            m.duck_time,
            m.max_speed,
            p.active_slot,
            p.last_slot,
            p.ammo[1],
            p.ammo[2],
            p.cond.bits[0],
            p.life_state
        ]);
        json!([o.x, o.y, o.z, me.last_miss, me.worst_miss, me.last_correction, me.snaps, me.pending(), state, held])
    }

    fn snap(&mut self, data: &[u8], now: f64) -> Value {
        let Some(taken) = self.snapshots.on_snapshot(data) else { return Value::Null };
        self.clock.on_snapshot(taken.tick, now);
        for key in &taken.removed {
            self.buffer.remove(*key);
            self.known.remove(key);
        }
        for state in self.snapshots.entities() {
            self.buffer.push(taken.tick * TICK_INTERVAL, state);
            self.known.insert(state.key);
        }
        if let Some(player) = self.snapshots.local_player().filter(|_| !self.wild) {
            let weapons = self.snapshots.local_weapons();
            let rules = self.snapshots.rules();
            let auth = Authority { tick: taken.tick, ack_cmd: taken.ack_cmd, player, weapons: &weapons, rules };
            self.me.reconcile(&auth, now);
        }
        let cosmetic: Vec<Value> = taken.cosmetic.iter().map(|e| json!([e.tick, e.event.kind])).collect();
        json!([
            taken.tick,
            taken.base_tick,
            taken.ack_cmd,
            taken.created,
            taken.updated,
            taken.removed,
            cosmetic,
            self.player()
        ])
    }

    fn frame(&mut self, now: f64) -> Value {
        let at = self.clock.render_time(now);
        self.buffer.prune(at);
        let (offset, shown) = (self.me.offset(now), self.me.shown_origin(now));
        let mut out = Vec::new();
        let others: Vec<Value> = self
            .known
            .iter()
            .map(|&key| {
                let how = match self.buffer.sample(key, at, &mut out) {
                    Some(Found::Between) => "interpolated",
                    Some(Found::Beyond) => "extrapolated",
                    Some(Found::Held) => "held",
                    None => "none",
                };
                json!([key, how, hash(&out)])
            })
            .collect();
        json!([at, offset.x, offset.y, offset.z, shown.x, shown.y, shown.z, others])
    }
}

fn play(ask: &Value) -> Value {
    let mut client = Client {
        wild: ask["wild"] == true,
        snapshots: Snapshots::default(),
        me: Prediction::new(SimPlayer::join(room(), "Ada").unwrap()),
        clock: RenderClock::default(),
        buffer: Buffer::default(),
        known: BTreeSet::new(),
    };
    let mut sender = Sender::default();
    let step = |step: &Value| -> Value {
        let now = step[0].as_f64().unwrap();
        let num = |at: usize| step[at].as_f64().unwrap();
        match step[1].as_str().unwrap() {
            "snap" => client.snap(&bytes(&step[2]), now),
            "rel" => {
                let read = client.snapshots.on_reliable(&bytes(&step[2]));
                let read = read.map(|(tick, events)| json!([tick, kinds(&events)]));
                let waited: Vec<Value> =
                    client.snapshots.take_waiting().iter().map(|data| client.snap(data, now)).collect();
                json!([read, waited])
            }
            "cmd" => {
                let made = UserCmd {
                    view_angles: Vec3::new(num(3), num(2), 0.0),
                    forward_move: num(4),
                    side_move: num(5),
                    buttons: num(6) as u32,
                    weapon_select: num(7) as i32,
                    ..Default::default()
                };
                let cmd = sender.command(client.snapshots.ack_tick() + 7.0, made);
                client.me.add(cmd);
                let packet = sender.packet(client.snapshots.ack_tick(), 4.0).unwrap();
                json!([b64(&packet), client.player()])
            }
            "frame" => client.frame(now),
            "end" => {
                let s = &client.snapshots;
                let n = s.stats;
                let roster: Vec<Value> = s.roster.iter().map(|(id, r)| json!([id, r.name, r.bot])).collect();
                let scores: Vec<Value> = s.scores.values().map(|r| json!([r.entity, r.score, r.kills])).collect();
                json!([
                    [
                        n.snapshots,
                        n.snapshot_bytes,
                        n.reliable,
                        n.reliable_bytes,
                        n.stale,
                        n.malformed,
                        n.no_baseline,
                        n.unknown_schema,
                        n.unknown_string,
                        n.bad_reliable
                    ],
                    roster,
                    scores,
                    s.map_ends_at,
                    s.local_entity
                ])
            }
            quiet => {
                match quiet {
                    "hold" => client.clock.hold(now),
                    "release" => client.clock.release(now),
                    "resync" => client.clock.resync(),
                    "rate" => client.clock.set_rate(num(2)),
                    "teleported" => client.buffer.teleported(num(2) as u64),
                    other => panic!("{other}"),
                }
                Value::Null
            }
        }
    };
    ask["steps"].as_array().unwrap().iter().map(step).collect()
}

#[test]
fn play_over_a_bad_connection() {
    compare("play", play);
}
