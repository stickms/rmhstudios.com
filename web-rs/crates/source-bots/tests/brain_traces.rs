//! Whole matches of the TypeScript's bots (`traces/brain.ts`): a bot that sees the same world does the same things and
//! presses the same keys, tick for tick.

mod support;

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;
use source_bots::brain::*;
use source_bots::nav::generate::{NavGenOptions, generate_nav_mesh};
use source_bots::path::PathWorld;
use source_formats::math::Vec3;
use source_sim::collision::map::MapCollision;
use source_sim::collision::{CollisionWorld, MapWorld};
use source_sim::game::entity::Handle;
use source_sim::types::TraceResult;
use support::*;

/// What the TypeScript's world showed its bots.
struct Recorded {
    map: MapCollision,
    parts: HashMap<String, Value>,
    /// The model of each brush entity that is asked about.
    models: HashMap<i32, usize>,
    /// What the bots of this tick did, and what came of it.
    acts: std::vec::IntoIter<Value>,
    said: Vec<Value>,
    place: String,
}

fn at(v: &[f64], from: usize) -> Vec3 {
    Vec3::from_f64(&v[from..])
}
trait FromF64 {
    fn from_f64(v: &[f64]) -> Self;
}
impl FromF64 for Vec3 {
    fn from_f64(v: &[f64]) -> Self {
        Vec3::new(v[0], v[1], v[2])
    }
}
fn handle(v: &[f64]) -> Handle {
    Handle { id: v[0] as i32, serial: v[1] as u32 }
}
fn point(v: &[f64]) -> Point {
    Point {
        index: v[0] as i32,
        owner: v[1] as i32,
        origin: at(v, 2),
        capping: v[5] as i32,
        locked: v[6] != 0.0,
        active: v[7] != 0.0,
        in_mini_round: v[8] != 0.0,
        may_capture: ByTeam([v[9] != 0.0, v[10] != 0.0]),
    }
}
fn read_gun(v: &Value) -> Option<Gun> {
    let v = nums(v);
    let kind = match *v.first()? as i32 {
        1 => GunKind::Medigun(v[1]),
        2 => GunKind::Sniper { zoomed: v[1] != 0.0, charged_damage: v[2] },
        3 => GunKind::Stickybombs,
        _ => GunKind::Other,
    };
    Some(Gun { kind, ammo_type: v[3] as usize, clip: v[4], max_clip: v[5], can_deploy: v[6] != 0.0 })
}

impl Recorded {
    fn part(&self, name: &str) -> &Value {
        self.parts.get(name).unwrap_or(&Value::Null)
    }
    fn numbers(&self, name: &str) -> Vec<f64> {
        nums(self.part(name))
    }
    fn rows(&self, name: &str) -> impl Iterator<Item = Vec<f64>> {
        list(self.part(name)).iter().map(nums)
    }
    fn change(&mut self, change: &Value) {
        for (key, value) in change.as_object().unwrap() {
            let key = if let Some(key) = key.strip_prefix('~') {
                let old = self.parts.get_mut(key).unwrap().as_array_mut().unwrap();
                for pair in list(value).chunks(2) {
                    old[num(&pair[0]) as usize] = pair[1].clone();
                }
                key
            } else {
                self.parts.insert(key.clone(), value.clone());
                key
            };
            if let Some(model) = key.strip_prefix("model") {
                let model = model.parse().unwrap();
                let v = self.numbers(key);
                self.map.set_model_transform(model, at(&v, 2), at(&v, 5));
                self.map.set_model_solid(model, v[0] != 0.0);
                self.map.set_model_contents(model, (v[1] >= 0.0).then_some(v[1] as u32));
            }
        }
        let models: Vec<_> =
            self.rows("areas").chain(self.rows("zones")).map(|v| (v[0] as i32, v[1] as usize)).collect();
        self.models.extend(models);
    }
    fn act(&mut self, player: i32, what: i32, a: i32, b: i32) {
        let act = self.acts.next().unwrap_or_else(|| panic!("{}: {player} does {what} {a} {b}", self.place));
        let was: Vec<f64> = list(&act)[..4].iter().map(num).collect();
        assert_eq!([player, what, a, b].map(f64::from).as_slice(), was, "{}", self.place);
        self.change(&act[4]);
    }
}

impl PathWorld for Recorded {
    fn curtime(&self) -> f64 {
        num(&self.part("time")[0])
    }
    fn tick_count(&self) -> i64 {
        num(&self.part("time")[1]) as i64
    }
    fn map(&self) -> &dyn CollisionWorld {
        &self.map
    }
    fn brushes(&self) -> Option<&dyn MapWorld> {
        Some(&self.map)
    }
}

impl BotWorld for Recorded {
    fn frametime(&self) -> f64 {
        0.015
    }
    fn gravity(&self) -> f64 {
        800.0
    }
    fn brushes_mut(&mut self) -> Option<&mut dyn MapWorld> {
        Some(&mut self.map)
    }
    fn is_running(&self) -> bool {
        num(&self.part("round")[0]) != 0.0
    }
    fn winner(&self) -> Option<i32> {
        Some(num(&self.part("round")[1]) as i32).filter(|team| *team >= 0)
    }
    fn is_frozen(&self, player: i32) -> bool {
        self.numbers(&format!("p{player}"))[35] != 0.0
    }
    fn body(&self, id: i32) -> Option<Body> {
        let v = self.numbers(&format!("p{id}"));
        let is = |k: usize| v[k] != 0.0;
        let int = |k: usize| v[k] as i32;
        (!v.is_empty()).then(|| Body {
            id,
            alive: is(0),
            is_bot: is(1),
            team: int(2),
            class: int(3),
            desired_class: int(4),
            origin: at(&v, 5),
            velocity: at(&v, 8),
            yaw: v[11],
            health: v[12],
            max_health: v[13],
            flags: v[14] as u32,
            move_flags: v[15] as u32,
            water_level: int(16),
            ducked: is(17),
            view_offset: v[18],
            buttons: v[19] as u32,
            aiming: is(20),
            burning: is(21),
            invulnerable: is(22),
            stealthed: is(23),
            stealth_blink: is(24),
            disguising: is(25),
            disguised: is(26),
            disguise_team: int(27),
            cloak_meter: v[28],
            has_flag: is(29),
            last_damage_time: v[30],
            is_healed: is(31),
            heal_target: int(32),
            active_slot: int(33),
            in_respawn_room: is(34),
        })
    }
    fn gun(&self, player: i32, slot: usize) -> Option<Gun> {
        read_gun(self.part(&format!("g{player}.{slot}")))
    }
    fn active_gun(&self, player: i32) -> Option<Gun> {
        match self.part(&format!("h{player}")) {
            Value::Number(slot) => self.gun(player, slot.as_f64()? as usize),
            own => read_gun(own),
        }
    }
    fn ammo(&self, player: i32, kind: usize) -> (i32, i32) {
        let v = self.numbers(&format!("a{player}"));
        (v[kind] as i32, v[v.len() / 2 + kind] as i32)
    }
    fn last_attacker(&self, player: i32, within: f64) -> Option<i32> {
        let v = self.numbers(&format!("d{player}"));
        Some(v[if within == 1.0 { 0 } else { 1 }] as i32).filter(|id| *id > 0)
    }
    fn medics_on(&self, player: i32, but: i32) -> usize {
        self.numbers(&format!("m{player}")).into_iter().filter(|id| *id != f64::from(but)).count()
    }
    fn stickies(&self, player: i32) -> Option<Vec<Vec3>> {
        let v = self.part(&format!("s{player}"));
        v.is_array().then(|| nums(v).chunks(3).map(Vec3::from_f64).collect())
    }
    fn builder(&self, player: i32) -> Option<Builder> {
        let v = self.numbers(&format!("b{player}"));
        (!v.is_empty()).then(|| Builder { active: v[0] != 0.0, can_place: v[1] != 0.0 })
    }
    fn trace_world(&self, from: Vec3, to: Vec3, mask: u32, out: &mut TraceResult) {
        self.map.trace_line(from, to, mask, None, out);
    }
    fn place_of(&self, thing: Handle) -> Option<Vec3> {
        self.rows("things").find(|v| handle(v) == thing).map(|v| at(&v, 2))
    }
    fn is_inside(&self, brush_entity: i32, p: Vec3) -> bool {
        self.map.point_in_model(self.models[&brush_entity], p)
    }
    fn buildings(&self) -> Vec<Building> {
        let kind = |v: &[f64]| match (v[2] as i32, v[3] as i32) {
            (0, _) => BuildingKind::Dispenser,
            (1, 0) => BuildingKind::TeleporterEntrance,
            (1, _) => BuildingKind::TeleporterExit,
            (2, _) => BuildingKind::Sentry,
            _ => BuildingKind::Sapper,
        };
        let read = |v: Vec<f64>| Building {
            id: handle(&v),
            kind: kind(&v),
            team: v[4] as i32,
            owner: v[5] as i32,
            origin: at(&v, 6),
            placing: v[9] != 0.0,
            carried: v[10] != 0.0,
            building: v[11] != 0.0,
            sapped: v[12] != 0.0,
            health: v[13],
            max_health: v[14],
            level: v[15] as i32,
        };
        self.rows("buildings").map(read).collect()
    }
    fn shots(&self) -> Vec<Shot> {
        let read = |v: Vec<f64>| Shot { id: v[0] as i32, team: v[1] as i32, origin: at(&v, 2), velocity: at(&v, 5) };
        self.rows("shots").map(read).collect()
    }
    fn pickups(&self) -> Vec<Pickup> {
        let read = |v: Vec<f64>| Pickup { id: handle(&v), origin: at(&v, 2), health: v[5] != 0.0, ammo: v[6] != 0.0 };
        self.rows("pickups").map(read).collect()
    }
    fn objectives(&self) -> Objectives {
        use GameType::*;
        let area = |v: Vec<f64>| CaptureArea {
            id: v[0] as i32,
            active: v[2] != 0.0,
            on_cart: v[3] != 0.0,
            origin: at(&v, 4),
            mins: at(&v, 7),
            maxs: at(&v, 10),
            can_cap: ByTeam([v[13] != 0.0, v[14] != 0.0]),
            point: (v.len() > 15).then(|| point(&v[15..])),
        };
        let flag = |v: Vec<f64>| Flag {
            team: v[0] as i32,
            origin: at(&v, 1),
            home: at(&v, 4),
            is_home: v[7] != 0.0,
            is_dropped: v[8] != 0.0,
            carrier: Some(v[9] as i32).filter(|id| *id > 0),
        };
        let cart = |v: Vec<f64>| Cart {
            id: handle(&v),
            origin: at(&v, 2),
            team: v[5] as i32,
            area: Some(v[6] as i32).filter(|id| *id >= 0),
            pushers: v[7] as i32,
            points: v[8..].chunks(5).map(|p| (p[0] as i32, p[1] as i32, at(p, 2))).collect(),
        };
        Objectives {
            game: [None, Ctf, ControlPoints, AttackDefend, Koth, Payload, Arena][num(self.part("game")) as usize],
            points: self.rows("points").map(|v| point(&v)).collect(),
            areas: self.rows("areas").map(area).collect(),
            flags: self.rows("flags").map(flag).collect(),
            zones: self
                .rows("zones")
                .map(|v| CaptureZone { id: v[0] as i32, team: v[2] as i32, pos: at(&v, 3) })
                .collect(),
            carts: self.rows("carts").map(cart).collect(),
        }
    }
    fn request_class(&mut self, player: i32, class: i32) {
        self.act(player, 0, class, 0);
    }
    fn say(&mut self, player: i32, line: &'static str) {
        self.said.extend([player.into(), line.into()]);
    }
    fn disguise(&mut self, player: i32, class: i32, team: i32) {
        self.act(player, 2, class, team);
    }
    fn build(&mut self, player: i32, what: BuildingKind) {
        let (kind, mode) = match what {
            BuildingKind::Dispenser => (0, 0),
            BuildingKind::TeleporterEntrance => (1, 0),
            BuildingKind::TeleporterExit => (1, 1),
            BuildingKind::Sentry => (2, 0),
            BuildingKind::Sapper => (3, 0),
        };
        self.act(player, 1, kind, mode);
    }
}

fn replay(name: &str) {
    let run = fixture(name);
    let (bsp, mut map) = read_map(&run["map"]);
    let mut mgr = if run["alone"] == true {
        BotManager::with_map(bsp, NavGenOptions::default())
    } else {
        BotManager::with_mesh(Arc::new(generate_nav_mesh(bsp, &mut map, NavGenOptions::default()).0))
    };
    let classes = |v: &Value| nums(v).into_iter().map(|class| class as i32).collect::<Vec<_>>();
    mgr.force_class = run["settings"]["force"].as_i64().unwrap_or(0) as i32;
    for team in [2, 3] {
        mgr.class_preference.insert(team, classes(&run["settings"][format!("team{team}")]));
    }
    let mut bots: Vec<_> = list(&run["bots"])
        .iter()
        .map(|bot| {
            let id = num(&bot[0]) as i32;
            if num(&bot[3]) > 0.0 {
                mgr.fixed_class.insert(id, num(&bot[3]) as i32);
            }
            let difficulty = BotDifficulty::named(bot[1].as_str().unwrap()).unwrap();
            (id, TfBotBrain::new(id, difficulty, bot[2].as_i64().map(|seed| seed as i32)))
        })
        .collect();
    let (parts, models) = (HashMap::new(), HashMap::new());
    let mut world =
        Recorded { map, parts, models, acts: Vec::new().into_iter(), said: Vec::new(), place: String::new() };
    for (tick, row) in list(&run["ticks"]).iter().enumerate() {
        world.place = format!("{name}, tick {tick}");
        world.change(&row[0]);
        world.acts = row.get(2).map_or_else(Vec::new, |acts| list(acts).to_vec()).into_iter();
        world.said.clear();
        let mut keys = Vec::new();
        for (id, brain) in &mut bots {
            let cmd = brain.think(&mut world, &mut mgr, *id);
            keys.extend([cmd.forward_move, cmd.side_move, cmd.up_move, cmd.buttons.into(), cmd.weapon_select.into()]);
            keys.extend([cmd.view_angles.x, cmd.view_angles.y]);
        }
        assert_eq!(world.acts.next(), None, "{name}, tick {tick}: not done");
        assert_eq!(world.said, row.get(3).map_or(&[][..], list), "{name}, tick {tick}");
        assert_eq!(hash(&keys), num(&row[1]), "{name}, tick {tick}: {keys:?}");
    }
    assert_eq!(mgr.nav_gen_ticks, num(&run["genTicks"]) as u32, "{name}");
    for ((id, brain), end) in bots.iter().zip(list(&run["ends"])) {
        let stats = (f64::from(brain.stats.shots), brain.stats.distance_moved, brain.stats.goal);
        assert_eq!(stats, (num(&end[0]), num(&end[1]), end[2].as_str().unwrap()), "{name}, bot {id}");
    }
}

#[test]
fn bots_press_the_same_keys() {
    let runs = std::env::var("RUNS").map_or(4, |n| n.parse().unwrap());
    for i in 0..runs {
        replay(&format!("brain{i}"));
    }
}
