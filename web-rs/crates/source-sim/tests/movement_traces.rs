//! `player_move` against `playerMove`, tick by tick, on recorded inputs (`traces/movement.ts`).

mod support;

use serde_json::Value;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::movement::*;
use source_sim::game::testworld::{BoxWorld, Brush, BrushPlane};
use source_sim::game::v::vec3;
use source_sim::types::UserCmd;
use support::*;

fn v3(a: &[f64]) -> Vec3 {
    vec3(a[0], a[1], a[2])
}

fn brush(b: &Value) -> Brush {
    Brush {
        planes: list(&b["planes"])
            .iter()
            .map(|p| {
                let p = nums(p);
                BrushPlane { normal: v3(&p), dist: p[3] }
            })
            .collect(),
        mins: v3(&nums(&b["mins"])),
        maxs: v3(&nums(&b["maxs"])),
        contents: num(&b["contents"]) as u32,
        surface_name: b["surface"].as_str().unwrap().into(),
        entity: num(&b["entity"]) as i32,
    }
}

struct Host {
    world: BoxWorld,
    curtime: f64,
    events: Vec<f64>,
}

impl MoveHost for Host {
    fn world(&self) -> &dyn CollisionWorld {
        &self.world
    }
    fn filter(&self, entity: i32, _mask: u32) -> bool {
        entity != 1
    }
    fn curtime(&self) -> f64 {
        self.curtime
    }
    fn entity_index(&self) -> i64 {
        1
    }
    fn is_player(&self, entity: i32) -> bool {
        (2..=5).contains(&entity)
    }
    fn entity_velocity(&self, e: i32) -> Vec3 {
        vec3(f64::from(e) * 10.0, f64::from(-e), if e == 3 { -40.0 } else { 0.0 })
    }
    fn surface_props(&self, name: &str) -> SurfaceProps {
        match name {
            "ice" => SurfaceProps { friction: 0.1, jump_factor: 1.0, max_speed_factor: 1.0 },
            "sand" => SurfaceProps { friction: 0.9, jump_factor: 0.8, max_speed_factor: 0.85 },
            _ => SurfaceProps::default(),
        }
    }
    fn on_land(&mut self, _: &mut MoveState, speed: f64) {
        self.events.extend([1.0, speed]);
    }
    fn on_fall_damage(&mut self, _: &mut MoveState, speed: f64) {
        self.events.extend([2.0, speed]);
    }
    fn on_jump(&mut self, _: &mut MoveState, dash: bool) {
        self.events.extend([3.0, f64::from(u8::from(dash))]);
    }
    fn on_footstep(&mut self, _: &mut MoveState, name: &str, volume: f64) {
        self.events.extend([4.0, hash_string(name), volume]);
    }
    fn on_water_level_change(&mut self, _: &mut MoveState, old: i32, new: i32, splash: bool) {
        self.events.extend([5.0, f64::from(old), f64::from(new), f64::from(u8::from(splash))]);
    }
    fn on_swim_sound(&mut self, _: &mut MoveState) {
        self.events.push(6.0);
    }
    fn on_charge_end(&mut self, _: &mut MoveState) {
        self.events.push(7.0);
    }
}

fn state_numbers(s: &MoveState) -> Vec<f64> {
    let mut o = Vec::with_capacity(80);
    let b = |x: bool| f64::from(u8::from(x));
    let i = |x: i32| f64::from(x);
    let u = |x: u32| f64::from(x);
    let vec = |o: &mut Vec<f64>, a: Vec3| o.extend([a.x, a.y, a.z]);
    o.extend([i(s.class_index), i(s.team), i(s.move_type), i(s.observer_mode), b(s.dead)]);
    vec(&mut o, s.origin);
    vec(&mut o, s.velocity);
    vec(&mut o, s.base_velocity);
    o.push(s.view_offset_z);
    vec(&mut o, s.punch_angle);
    vec(&mut o, s.punch_angle_vel);
    let surface = hash_string(s.surface_name.as_deref().unwrap_or(""));
    o.extend([u(s.flags), i(s.ground_entity), s.fall_velocity, s.gravity, s.surface_friction, surface, s.max_speed]);
    o.extend([u(s.old_buttons), s.old_forward_move, b(s.ducked), b(s.ducking), s.duck_time, s.duck_timer]);
    o.extend([i(s.air_ducked), i(s.air_dash), b(s.jumping), s.scout_hype]);
    o.extend([i(s.water_level), u(s.water_type), s.water_jump_time]);
    vec(&mut o, s.water_jump_vel);
    o.extend([s.swim_sound_time, s.step_sound_time, i(s.step_skip), s.stuck_last as f64]);
    o.extend([b(s.passing_through_enemies), b(s.game_moved), u(s.conds), s.stun_amount]);
    o.extend([b(s.stun_forward_only), s.stun_lerp_target, s.last_movement_stun_change, b(s.stun_needs_fade_out)]);
    o
}

fn set_attrs(s: &mut MoveState, n: i32) {
    s.attrs = MoveAttributes {
        jump_height_mod: if n == 1 { 1.2 } else { 1.0 },
        air_control_mod: if n == 2 { 3.0 } else { 1.0 },
        blast_jump_air_control_mod: if n == 2 { 2.0 } else { 1.0 },
        air_dash_count: if n == 3 { 2 } else { 1 },
        air_dash_disabled: n == 4,
        no_jump: n == 5,
        no_duck: n == 5,
        cannot_swim: n == 6,
        swimming_mastery: n == 7,
        forward_pull: if n == 8 { 50.0 } else { 0.0 },
        hype_resets_on_jump: if n == 9 { 25.0 } else { 0.0 },
        parachute: n == 10,
        parachute_disabled: false,
        agility_rune: n == 11,
        spin_while_stunned: n == 12,
    };
}

fn poke(s: &mut MoveState, p: &Value) {
    let get = |k: &str| p.get(k).and_then(Value::as_f64);
    let flag = |k: &str| p.get(k).and_then(Value::as_bool);
    if let Some(c) = get("conds") {
        s.conds = c as u32;
    }
    if let Some(a) = get("stunAmount") {
        s.stun_amount = a;
        s.stun_forward_only = flag("stunForwardOnly").unwrap();
    }
    if let Some(v) = p.get("velocity") {
        s.velocity = v3(&nums(v));
    }
    if let Some(m) = flag("gameMoved") {
        s.game_moved = m;
    }
    if let Some(n) = get("attrs") {
        set_attrs(s, n as i32);
    }
    if let Some(m) = get("moveType") {
        s.move_type = m as i32;
    }
    if let Some(d) = flag("dead") {
        s.dead = d;
    }
    if let Some(f) = flag("frozen") {
        s.flags = if f { s.flags | FL_FROZEN } else { s.flags & !FL_FROZEN };
    }
    if let Some(g) = get("gravity") {
        s.gravity = g;
    }
    if let Some(m) = get("maxSpeed") {
        s.max_speed = m;
    }
}

#[test]
fn every_tick_is_the_typescripts() {
    let data = fixture("movement");
    let mut failures = Vec::new();
    let mut ticks = 0;
    for sc in list(&data["scenarios"]) {
        let seed = num(&sc["seed"]);
        let mut s = MoveState::new(num(&sc["cls"]) as i32, num(&sc["team"]) as i32);
        s.origin = v3(&nums(&sc["origin"]));
        let world = BoxWorld::new(list(&sc["brushes"]).iter().map(brush).collect());
        let mut host = Host { world, curtime: 0.0, events: Vec::new() };
        let cmds: Vec<Vec<f64>> = list(&sc["cmds"]).iter().map(nums).collect();
        let mut pokes = list(&sc["pokes"]).iter().peekable();
        let mut states = list(&sc["states"]).iter();
        let mut next = 0;
        let mut yaw_rate = 0.0;
        let mut cmd = UserCmd::default();
        for (t, want) in list(&sc["hashes"]).iter().enumerate() {
            if next < cmds.len() && cmds[next][0] as usize == t {
                let c = &cmds[next];
                cmd.forward_move = c[1];
                cmd.side_move = c[2];
                cmd.up_move = c[3];
                cmd.buttons = c[4] as u32;
                cmd.view_angles = vec3(c[5], c[6], 0.0);
                yaw_rate = c[7];
                next += 1;
            }
            cmd.view_angles.y += yaw_rate;
            if let Some(p) = pokes.next_if(|p| num(&p["tick"]) as usize == t) {
                poke(&mut s, p);
            }
            cmd.command_number += 1;
            player_move(&mut s, &cmd, &mut host);
            host.curtime += TICK_INTERVAL;
            ticks += 1;
            let numbers = state_numbers(&s);
            let got = hash_from(&host.events, hash(&numbers));
            host.events.clear();
            let full = if t % 250 == 249 { states.next() } else { None };
            if f64::from(got) != num(want) {
                let detail = full.map(|f| format!(" want {:?} got {numbers:?}", nums(f))).unwrap_or_default();
                failures.push(format!("seed {seed}: first difference at tick {t}; state {numbers:?}{detail}"));
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{} scenarios differ:\n{}", failures.len(), failures.join("\n"));
    assert!(ticks >= 27 * 1200);
}
