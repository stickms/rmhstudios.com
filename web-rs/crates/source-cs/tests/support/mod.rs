//! The reader of what `traces/*.ts` records, and the generator its scripts draw from.

#![allow(dead_code)]

use serde_json::Value as Json;
use source_cs::data::WeaponTable;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::game::testworld::{BoxWorld, Brush, box_brush};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::snapshot::NetValue;
use std::sync::Arc;

pub const SEED: u32 = 0x811c_9dc5;

/// FNV-1a over the little-endian bytes of each number; -0 counts as 0 and every NaN as one NaN.
pub fn hash_from(values: &[f64], mut h: u32) -> u32 {
    for &v in values {
        let v = if v.is_nan() { f64::from_bits(0x7ff8_0000_0000_0000) } else { v + 0.0 };
        for b in v.to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    h
}

pub fn hash(values: &[f64]) -> f64 {
    f64::from(hash_from(values, SEED))
}

pub fn hash_string(s: &str) -> f64 {
    let codes: Vec<f64> = s.encode_utf16().map(f64::from).collect();
    hash(&codes)
}

/// mulberry32, as `traces/record.ts` has it.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() * f64::from(hi - lo + 1)).floor() as i32
    }
    pub fn num(&mut self, lo: i32, hi: i32) -> f64 {
        f64::from(self.int(lo, hi))
    }
    pub fn float(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next() * (hi - lo)
    }
    pub fn pick<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.int(0, of.len() as i32 - 1) as usize].clone()
    }
    pub fn chance(&mut self, p: f64) -> bool {
        self.next() < p
    }
}

pub fn text(name: &str) -> String {
    let path = std::env::var("FIXTURES").unwrap_or(format!("{}/tests/fixtures", env!("CARGO_MANIFEST_DIR")));
    let path = format!("{path}/{name}.json");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn fixture(name: &str) -> Json {
    serde_json::from_str(&text(name)).unwrap()
}

/// The hand-written item document.
pub fn weapon_table() -> Arc<WeaponTable> {
    let path = format!("{}/tests/fixtures/weapons.json", env!("CARGO_MANIFEST_DIR"));
    Arc::new(WeaponTable::from_json(&std::fs::read_to_string(path).unwrap()).unwrap())
}

pub fn list(v: &Json) -> &[Json] {
    v.as_array().expect("a list")
}

pub fn num(v: &Json) -> f64 {
    v.as_f64().expect("a number")
}

pub fn nums(v: &Json) -> Vec<f64> {
    list(v).iter().map(num).collect()
}

pub fn strings(v: &Json) -> Vec<String> {
    list(v).iter().map(|s| s.as_str().unwrap().to_string()).collect()
}

pub fn brush(b: &Json) -> Brush {
    let n: Vec<f64> = list(b)[..6].iter().map(num).collect();
    let name = b[6].as_str().unwrap();
    Brush {
        surface_name: name.into(),
        ..box_brush(Vec3::new(n[0], n[1], n[2]), Vec3::new(n[3], n[4], n[5]))
    }
}

pub fn box_world(brushes: &Json) -> BoxWorld {
    BoxWorld::new(list(brushes).iter().map(brush).collect())
}

pub fn entities(v: &Json) -> Vec<BspEntity> {
    list(v)
        .iter()
        .map(|e| BspEntity { props: list(e).iter().map(strings).map(|p| (p[0].clone(), p[1].clone())).collect() })
        .collect()
}

pub fn net(v: &NetValue) -> f64 {
    match v {
        NetValue::Str(s) => hash_string(s),
        NetValue::Bool(b) => f64::from(u8::from(*b)),
        NetValue::Num(n) => *n,
    }
}

pub fn value_hash(v: &Value) -> f64 {
    match v {
        Value::Null => hash(&[0.0]),
        Value::Bool(b) => hash(&[1.0, f64::from(u8::from(*b))]),
        Value::Num(n) => hash(&[2.0, *n]),
        Value::Str(s) => hash(&[3.0, hash_string(s)]),
        Value::Vec(v) => hash(&[4.0, v.x, v.y, v.z]),
        Value::Array(a) => {
            let mut n = vec![5.0, a.len() as f64];
            n.extend(a.iter().map(value_hash));
            hash(&n)
        }
        Value::Object(o) => object_hash(o.clone()),
    }
}

fn object_hash(mut o: Vec<(String, Value)>) -> f64 {
    o.sort_by(|a, b| a.0.cmp(&b.0));
    let mut n = vec![6.0];
    for (k, v) in &o {
        n.extend([hash_string(k), value_hash(v)]);
    }
    hash(&n)
}

/// An event with its type, as the TypeScript's object.
pub fn event_hash(wire: &WireEvent) -> f64 {
    let mut fields = wire.fields.clone();
    fields.push(("type".into(), Value::Str(wire.kind.clone())));
    object_hash(fields)
}

// ── The made-up map (`__fixtures__/cs-world.ts`) ─────────────────────────

use source_cs::player::{CsPlayer, cs_player, cs_player_mut};
use source_cs::rules::CsSettings;
use source_cs::world::{CsMode, CsWorld, CsWorldInit};
use source_sim::game::world::{Map, WorldOptions};
use source_sim::types::UserCmd;

pub const SITE_A: Vec3 = Vec3::new(0.0, 650.0, 0.03125);

pub struct Match {
    pub w: CsWorld,
    commands: i32,
}

pub fn wall(mins: [f64; 3], maxs: [f64; 3], material: &str) -> Brush {
    let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
    Brush { surface_name: material.into(), ..box_brush(v(mins), v(maxs)) }
}

impl Match {
    pub fn with(mode: CsMode, walls: Vec<Brush>, settings: impl Fn(&mut CsSettings)) -> Self {
        let doc = fixture("match");
        let mut map = box_world(&doc["brushes"]);
        map.brushes.extend(walls);
        let w = CsWorld::new(CsWorldInit {
            map: Map::Still(Box::new(map)),
            entities: entities(&doc["entities"]),
            mode,
            weapons: weapon_table(),
            settings: &settings,
            options: WorldOptions { seed: 11, ..Default::default() },
        });
        Self { w, commands: 0 }
    }

    /// Bomb defusal with short waits.
    pub fn new(settings: impl Fn(&mut CsSettings)) -> Self {
        Self::with(CsMode::De, Vec::new(), |s| {
            s.freeze_time = 2.0;
            s.round_restart_delay = 1.0;
            settings(s);
        })
    }

    pub fn join(&mut self, team: i32) -> i32 {
        let id = self.w.add_player("p", false).unwrap();
        self.w.request_team(id, team);
        self.w.request_class(id);
        id
    }

    pub fn p(&self, id: i32) -> &CsPlayer {
        cs_player(&self.w, id).unwrap()
    }

    pub fn p_mut(&mut self, id: i32) -> &mut CsPlayer {
        cs_player_mut(&mut self.w, id).unwrap()
    }

    pub fn health(&self, id: i32) -> f64 {
        self.w.entity(id).unwrap().health
    }

    pub fn origin(&self, id: i32) -> Vec3 {
        self.w.entity(id).unwrap().origin
    }

    pub fn state(&self) -> i32 {
        self.w.rules().unwrap().state
    }

    pub fn put(&mut self, id: i32, at: Vec3, yaw: f64) {
        self.w.teleport_entity(id, at, Some(Vec3::new(0.0, yaw, 0.0)), Some(Vec3::ZERO));
    }

    /// One tick: everyone idles but who has a command.
    pub fn tick(&mut self, cmds: &[(i32, UserCmd)]) {
        for id in 1..=32 {
            let Some(p) = cs_player(&self.w, id) else { continue };
            let idle = UserCmd { view_angles: p.eye_angles, ..Default::default() };
            let cmd = cmds.iter().find(|c| c.0 == id).map_or(idle, |c| c.1);
            self.commands += 1;
            let cmd = UserCmd {
                command_number: self.commands,
                tick_count: self.w.tick_count as i32 + 1,
                random_seed: (self.commands.wrapping_mul(-1_640_531_535) as u32 >> 1) as i32,
                ..cmd
            };
            self.w.queue_command(id, cmd);
        }
        self.w.step();
    }

    /// Ticks until `done`, at most `max`; how many it took.
    pub fn until(&mut self, max: usize, done: impl Fn(&Match) -> bool) -> Option<usize> {
        self.until_with(max, done, |_| Vec::new())
    }

    pub fn until_with(
        &mut self,
        max: usize,
        done: impl Fn(&Match) -> bool,
        cmds: impl Fn(&Match) -> Vec<(i32, UserCmd)>,
    ) -> Option<usize> {
        for i in 0..max {
            if done(self) {
                return Some(i);
            }
            let cmds = cmds(self);
            self.tick(&cmds);
        }
        None
    }

    pub fn run(&mut self, ticks: usize) {
        self.until(ticks, |_| false);
    }

    pub fn until_state(&mut self, state: i32) {
        self.until(66 * 60, |m| m.state() == state).expect("the state comes");
    }

    pub fn kill(&mut self, id: i32) {
        self.w.with_player(id, source_cs::player::commit_suicide);
    }

    pub fn give(&mut self, id: i32, name: &str) -> Option<usize> {
        source_cs::player::give_named_weapon(&mut self.w, id, name)
    }

    /// Given, out, and drawn.
    pub fn arm(&mut self, id: i32, name: &str) {
        let slot = self.give(id, name).unwrap();
        source_cs::player::switch_to_slot(&mut self.w, id, slot as i32);
        self.run(80);
    }

    pub fn events(&mut self, kind: &str) -> Vec<WireEvent> {
        self.w.drain_events().iter().map(WireEvent::from).filter(|e| e.kind == kind).collect()
    }
}
