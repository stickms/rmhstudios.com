//! `sim/weapons/flamethrower.ts` (CTFFlameThrower, CTFFlameManager): the flames as points swept through the
//! world, and the airblast that pushes players and turns projectiles back.

use super::super::conditions::{PERMANENT_CONDITION, tf_cond};
use super::super::damage::nearest_point;
use super::super::damage_info::{DMG_CRITICAL, DamageInfo, TF_DMG_CUSTOM_BURNING};
use super::super::data::flamethrower as ft;
use super::super::entity::{Class, EntityCore, collision_group};
use super::super::movement::{MOVE_COND_AIR_CURRENT, MOVE_COND_LOST_FOOTING};
use super::super::player::take_health;
use super::super::projectiles;
use super::super::rules::GameRules;
use super::super::v::{angle_vectors, js, normalize, remap_clamped, vector_angles};
use super::super::world::{EntityFilter, World};
use super::gun::eye_position;
use super::tf::*;
use super::{Cx, rewound, spy};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::random::UniformRandomStream;
use crate::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};
use std::any::Any;

const FT_STATE_IDLE: i32 = 0;
const FT_STATE_STARTFIRING: i32 = 1;
const FT_STATE_FIRING: i32 = 2;
const FT_STATE_SECONDARY: i32 = 3;
const AMMO_PER_SECOND: f64 = 14.0;
const START_FIRING_TIME: f64 = 0.16;
const MIN_BURST_TIME: f64 = 0.2;
const ATTACK_ANIM_INTERVAL: f64 = 1.4;
const AIRBLAST_EFFECT_RESET: f64 = 0.05;
const INITIAL_AFTERBURN: f64 = 3.0;
const AFTERBURN_RATE: f64 = 0.4;
const REFLECT_COEFF: f64 = 2.0;
const REFLECT_COST_COEFF: f64 = 0.5;
const NEW_HEAT_TIME: f64 = 0.02;
const BEHIND_DOT: f64 = 0.8;
const HEALING_DEBUFF_TIME: f64 = 2.0;
const MAX_FLAME_POINTS: usize = 64;
const WATER_EYES: i32 = 3;
const MAX_TRACE_LENGTH: f64 = 1.732050807569 * 32768.0;
const DEG2RAD: f64 = std::f64::consts::PI / 180.0;
const ACT_PREFIRE_POST: i32 = 16;
const ACT_SECONDARY: i32 = 4;
const PLAYERANIMEVENT_ATTACK_PRE: i32 = 23;
const PLAYERANIMEVENT_ATTACK_POST: i32 = 24;

// ── The flame manager ───────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct FlamePoint {
    pub pos: Vec3,
    prev: Vec3,
    pub vel: Vec3,
    attacker_vel: Vec3,
    initial_pos: Vec3,
    spawn_time: f64,
    life_time: f64,
    index: usize,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct BurnRecord {
    id: i32,
    last_burn: f64,
    heat: f64,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct FlameManager {
    attacker: i32,
    /// The launching weapon: its slot and identity.
    slot: usize,
    weapon_id: i32,
    def_index: i32,
    kill_icon: String,
    damage_type: u32,
    flame_damage: f64,
    burn_frequency: f64,
    crit_from_behind: bool,
    is_firing: bool,
    pub points: Vec<FlamePoint>,
    next_index: usize,
    last_update_time: f64,
    random_seed: i32,
    burnt: Vec<BurnRecord>,
    mins: Vec3,
    maxs: Vec3,
}

impl FlameManager {
    fn add_point(&mut self, w: &World, tick: i64) {
        if self.points.len() >= MAX_FLAME_POINTS {
            return;
        }
        let index = self.next_index;
        let Some(attacker) = w.tf_player(self.attacker) else { return };
        if self.points.iter().any(|p| p.index == index) {
            return;
        }
        self.next_index = (index + 1) % MAX_FLAME_POINTS;
        let mut stream =
            UniformRandomStream::new((tick as i32).wrapping_add(self.random_seed).wrapping_add(index as i32));
        let pos = flame_origin(w, self.attacker);
        let (fwd, right, up) = angle_vectors(attacker.eye_angles);
        let spread = ft::FLAME_SPREAD_DEGREES * DEG2RAD;
        let (mut x, mut y) = (0.0, 0.0);
        if spread > 0.0 {
            let flatness = 0.5;
            loop {
                x = stream.random_float(-1.0, 1.0) * flatness + stream.random_float(-1.0, 1.0) * (1.0 - flatness);
                y = stream.random_float(-1.0, 1.0) * flatness + stream.random_float(-1.0, 1.0) * (1.0 - flatness);
                if x * x + y * y <= 1.0 {
                    break;
                }
            }
        }
        let speed = ft::FLAME_SPEED;
        let part = |f: f64, r: f64, u: f64| (f + x * spread * r + y * spread * u) * speed;
        let vel = Vec3::new(part(fwd.x, right.x, up.x), part(fwd.y, right.y, up.y), part(fwd.z, right.z, up.z));
        let offset = ft::FLAME_RANDOM_LIFETIME_OFFSET;
        let life_time = ft::FLAME_LIFETIME + stream.random_float(-offset, offset);
        self.points.push(FlamePoint {
            pos,
            prev: pos,
            vel,
            attacker_vel: w.entity(self.attacker).map_or(Vec3::ZERO, |e| e.velocity),
            initial_pos: pos,
            spawn_time: w.curtime,
            life_time,
            index,
        });
    }

    fn update(&mut self, w: &mut World, id: i32) {
        let t = w.curtime;
        let dt = t - self.last_update_time;
        if dt <= 0.0 {
            return;
        }
        self.last_update_time = t;
        let r = ft::BOX_SIZE;
        let inf = f64::INFINITY;
        let (mut lo, mut hi) = (Vec3::new(inf, inf, inf), Vec3::new(-inf, -inf, -inf));
        let mut i = self.points.len();
        while i > 0 {
            i -= 1;
            let p = &mut self.points[i];
            let mut remove = t > p.spawn_time + p.life_time;
            if !remove && w.point_contents(p.pos) & MASK_WATER != 0 {
                remove = true;
            }
            if !remove && !update_point(w, id, p, dt) {
                remove = true;
            }
            if remove {
                self.points.remove(i);
                continue;
            }
            let pos = self.points[i].pos;
            if pos.x - r < lo.x {
                lo.x = pos.x - r;
            }
            if pos.y - r < lo.y {
                lo.y = pos.y - r;
            }
            if pos.z - r < lo.z {
                lo.z = pos.z - r;
            }
            if pos.x + r > hi.x {
                hi.x = pos.x + r;
            }
            if pos.y + r > hi.y {
                hi.y = pos.y + r;
            }
            if pos.z + r > hi.z {
                hi.z = pos.z + r;
            }
        }
        (self.mins, self.maxs) = (lo, hi);
        if !self.points.is_empty()
            && let Some(e) = w.entity_mut(id)
        {
            e.origin = Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, (lo.z + hi.z) * 0.5);
        }
    }

    /// Living players in the flames' bounds, the attacker apart. Buildings are not written.
    fn touch_targets(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        for target in w.ids() {
            if target == self.attacker || !w.is_player(target) || !w.is_alive(target) {
                continue;
            }
            let Some(e) = w.entity(target) else { continue };
            let (o, mins, maxs) = (e.origin, e.mins, e.maxs);
            if o.x + maxs.x < self.mins.x
                || o.x + mins.x > self.maxs.x
                || o.y + maxs.y < self.mins.y
                || o.y + mins.y > self.maxs.y
                || o.z + maxs.z < self.mins.z
                || o.z + mins.z > self.maxs.z
            {
                continue;
            }
            let hit = self.points.iter().find(|p| swept_box_hits(p.prev, p.pos, ft::BOX_SIZE, o, mins, maxs)).copied();
            if let Some(p) = hit {
                self.collide(w, rules, id, target, &p);
            }
        }
    }

    fn damage_scale(&self, t: f64, p: &FlamePoint, victim: i32) -> f64 {
        let cap = p.life_time * ft::MIN_DAMAGE_SCALE_TIME_CAP;
        let mut scale = remap_clamped(t - p.spawn_time, 0.0, cap, 1.0, ft::MIN_DAMAGE_SCALE);
        if let Some(b) = self.burnt.iter().find(|b| b.id == victim) {
            scale *= remap_clamped(b.heat, ft::HEAT_REMAP[0], ft::HEAT_REMAP[1], ft::HEAT_MIN_SCALE, 1.0);
        }
        scale
    }

    fn collide(&mut self, w: &mut World, rules: &mut GameRules, id: i32, target: i32, p: &FlamePoint) {
        let (Some(attacker), Some(victim)) = (w.entity(self.attacker), w.entity(target)) else { return };
        let (team, origin) = (attacker.team, attacker.origin);
        let (teammate, center, yaw) = (victim.team == team, victim.world_space_center(), victim.angles.y);
        let t = w.curtime;
        let record = self.burnt.iter().position(|b| b.id == target);
        if let Some(i) = record {
            self.burnt[i].heat +=
                remap_clamped(t - p.spawn_time, 0.0, NEW_HEAT_TIME, ft::HEAT_PER_COLLIDE * 2.0, ft::HEAT_PER_COLLIDE);
        }
        if record.is_some_and(|i| t - self.burnt[i].last_burn < self.burn_frequency) {
            return;
        }
        if teammate && w.tf_player(target).is_some_and(|p| p.player_class == TF_CLASS_SNIPER) {
            super::bow::light_teammate_arrow(w, target);
        }
        if !teammate {
            let mut damage_type = self.damage_type;
            let pyro = w.tf_player(self.attacker).is_some_and(|a| a.player_class == TF_CLASS_PYRO);
            let from = self.attacker;
            if pyro && let Some(v) = w.tf_player_mut(target) {
                v.cond.add(tf_cond::HEALING_DEBUFF, HEALING_DEBUFF_TIME, from);
            }
            if self.crit_from_behind {
                let d = p.pos - p.initial_pos;
                let len = js::hypot(&[d.x, d.y, d.z]);
                let len = if len == 0.0 { 1.0 } else { len };
                let yaw = yaw * DEG2RAD;
                if d.x / len * js::cos(yaw) + d.y / len * js::sin(yaw) > BEHIND_DOT {
                    damage_type |= DMG_CRITICAL;
                }
            }
            let burning = w.tf_player(target).is_some_and(|v| v.cond.has(tf_cond::BURNING));
            let info = DamageInfo {
                attacker: self.attacker,
                inflictor: id,
                weapon_id: self.weapon_id,
                weapon_def_index: self.def_index,
                kill_icon: self.kill_icon.clone(),
                damage: js::max(self.damage_scale(t, p, target) * self.flame_damage, 1.0),
                damage_type,
                custom_kill: TF_DMG_CUSTOM_BURNING,
                crit_type: if damage_type & DMG_CRITICAL != 0 { 2 } else { 0 },
                reported_position: origin,
                position: center,
                afterburn: if burning { AFTERBURN_RATE } else { INITIAL_AFTERBURN + AFTERBURN_RATE },
                ..Default::default()
            };
            w.apply_damage(rules, target, &info);
        }
        match record {
            Some(i) => self.burnt[i].last_burn = t,
            None => self.burnt.push(BurnRecord { id: target, last_burn: t, heat: ft::HEAT_PER_COLLIDE }),
        }
    }

    fn cool(&mut self, t: f64) {
        let frequency = self.burn_frequency;
        self.burnt.retain(|b| t - b.last_burn <= frequency);
        for b in &mut self.burnt {
            b.heat = js::max(b.heat - ft::HEAT_DRAIN_RATE, 0.0);
        }
    }
}

fn update_point(w: &World, id: i32, p: &mut FlamePoint, dt: f64) -> bool {
    let r = ft::BOX_SIZE;
    let gz = ft::FLAME_GRAVITY * dt;
    let mut dir = p.vel;
    normalize(&mut dir);
    let along = p.attacker_vel.x * dir.x + p.attacker_vel.y * dir.y + p.attacker_vel.z * dir.z;
    let mut vel =
        Vec3::new(p.vel.x + along * dir.x, p.vel.y + along * dir.y, p.vel.z + gz + ft::FLAME_UP_SPEED + along * dir.z);
    let mut next = Vec3::new(p.pos.x + dt * vel.x, p.pos.y + dt * vel.y, p.pos.z + dt * vel.z);
    let filter = EntityFilter { pass: Some(id), group: collision_group::DEBRIS, ..EntityFilter::default() };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_hull(p.pos, next, Vec3::new(-r, -r, -r), Vec3::new(r, r, r), MASK_SOLID, Some(&hit), &mut tr);
    if tr.start_solid {
        return false;
    }
    if tr.fraction < 1.0 {
        let n = tr.plane.normal;
        let d = n.x * vel.x + n.y * vel.y + n.z * vel.z;
        vel = Vec3::new(vel.x - d * n.x, vel.y - d * n.y, vel.z - d * n.z);
        p.attacker_vel = Vec3::ZERO;
        let rem = (1.0 - tr.fraction) * dt;
        next = Vec3::new(
            tr.end_pos.x + r * n.x + rem * vel.x,
            tr.end_pos.y + r * n.y + rem * vel.y,
            tr.end_pos.z + r * n.z + rem * vel.z,
        );
    } else {
        vel = p.vel;
    }
    let speed = js::hypot(&[vel.x, vel.y, vel.z]);
    let slowed = js::min(js::max(speed - dt * ft::FLAME_DRAG * speed, 0.0), speed);
    let k = if speed > 0.0 { slowed / speed } else { 0.0 };
    p.vel = Vec3::new(vel.x * k, vel.y * k, vel.z * k + gz);
    p.prev = p.pos;
    p.pos = next;
    true
}

fn swept_box_hits(a: Vec3, b: Vec3, r: f64, o: Vec3, mins: Vec3, maxs: Vec3) -> bool {
    let (mut t0, mut t1) = (0.0, 1.0);
    for axis in 0..3 {
        let s = a.get(axis);
        let d = b.get(axis) - s;
        let lo = o.get(axis) + mins.get(axis) - r;
        let hi = o.get(axis) + maxs.get(axis) + r;
        if d.abs() < 1e-9 {
            if s < lo || s > hi {
                return false;
            }
            continue;
        }
        let (mut ta, mut tb) = ((lo - s) / d, (hi - s) / d);
        if ta > tb {
            std::mem::swap(&mut ta, &mut tb);
        }
        if ta > t0 {
            t0 = ta;
        }
        if tb < t1 {
            t1 = tb;
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

impl Class for FlameManager {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        core.solid = super::super::entity::SOLID_NONE;
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let t = world.curtime;
        self.last_update_time = t;
        self.random_seed = world.random.random_int(0, 9999);
        if let Some(e) = world.entity_mut(id) {
            e.next_think = t;
        }
    }
    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let had = !self.points.is_empty();
        self.update(world, id);
        if !self.points.is_empty() {
            self.touch_targets(world, rules, id);
        }
        self.cool(world.curtime);
        if had && self.points.is_empty() && !self.is_firing {
            if let Some(p) = world.tf_player_mut(self.attacker)
                && let Some(x) = &mut p.weapons[self.slot]
                && x.tf.flame_manager == Some(id)
            {
                x.tf.flame_manager = None;
            }
            world.remove(id);
            return;
        }
        let t = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = t;
        }
    }
}

// ── The Flame Thrower ───────────────────────────────────────────────────────

fn flame_origin(w: &World, id: i32) -> Vec3 {
    let (fwd, right, up) = angle_vectors(w.tf_player(id).map_or(Vec3::ZERO, |p| p.eye_angles));
    let eye = eye_position(w, id);
    use ft::new_flame_offset as off;
    Vec3::new(
        eye.x + off::FORWARD * fwd.x + off::RIGHT * right.x + off::UP * up.x,
        eye.y + off::FORWARD * fwd.y + off::RIGHT * right.y + off::UP * up.y,
        eye.z + off::FORWARD * fwd.z + off::RIGHT * right.z + off::UP * up.z,
    )
}

fn water_eyes(cx: &Cx) -> bool {
    cx.player().is_some_and(|p| p.mv.water_level == WATER_EYES)
}

fn origin(cx: &Cx) -> Vec3 {
    cx.w.entity(cx.id).map_or(Vec3::ZERO, |e| e.origin)
}

fn flame_effect(cx: &mut Cx, value: f64) {
    let crit = cx.x().tf.crit_fire;
    let system = if water_eyes(cx) {
        "flamethrower_underwater"
    } else if !crit {
        "new_flame"
    } else if cx.team() == TF_TEAM_BLUE {
        "new_flame_crit_blue"
    } else {
        "new_flame_crit_red"
    };
    particle(cx, system, Some(value));
}

fn particle(cx: &mut Cx, system: &str, value: Option<f64>) {
    let effect = EffectEvent {
        kind: EffectKind::Particle,
        system: Some(system.into()),
        pos: origin(cx),
        entity: Some(cx.id),
        attachment: Some("muzzle".into()),
        value,
        ..Default::default()
    };
    cx.w.emit_effect(effect);
}

fn set_state(cx: &mut Cx, state: i32) {
    let was = cx.x().tf.weapon_state;
    if was == state {
        return;
    }
    let flames = |s: i32| s == FT_STATE_STARTFIRING || s == FT_STATE_FIRING;
    cx.x().tf.weapon_state = state;
    if flames(state) && !flames(was) {
        cx.weapon_sound("single_shot");
        flame_effect(cx, 1.0);
    } else if !flames(state) && flames(was) {
        if let Some(name) = cx.x().sound_name("single_shot") {
            cx.stop_sound(name);
        }
        cx.weapon_sound("special3");
        flame_effect(cx, 0.0);
    }
}

fn stop_firing(cx: &mut Cx) {
    if let Some(m) = cx.x().tf.flame_manager
        && let Some(m) = cx.w.class_mut::<FlameManager>(m)
    {
        m.is_firing = false;
    }
}

pub fn holster(cx: &mut Cx) {
    set_state(cx, FT_STATE_IDLE);
    stop_firing(cx);
    cx.x().tf.min_burst_time = 0.0;
}

pub fn owner_died(cx: &mut Cx) {
    set_state(cx, FT_STATE_IDLE);
    stop_firing(cx);
}

pub fn refilled(cx: &mut Cx) {
    let x = cx.x();
    x.tf.ammo_remainder = 0.0;
    x.tf.min_burst_time = 0.0;
}

/// The category whose loop the state plays on its owner.
pub fn loop_category(state: i32, crit: bool, has_ammo: bool) -> &'static str {
    match state {
        FT_STATE_STARTFIRING | FT_STATE_FIRING if crit => "burst",
        FT_STATE_STARTFIRING | FT_STATE_FIRING => "special1",
        FT_STATE_IDLE if has_ammo => "special2",
        _ => "",
    }
}

pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let mut buttons = cmd.buttons;
    let ammo = cx.reserve();
    cx.x().tf.fired_secondary = false;
    if cx.alive() && buttons & IN_ATTACK2 != 0 {
        secondary(cx, cmd);
    }
    let x = cx.x();
    if x.tf.fired_both {
        if buttons & IN_ATTACK != 0 && buttons & IN_ATTACK2 == 0 {
            buttons &= !IN_ATTACK;
        }
        x.tf.fired_both = false;
    }
    if buttons & IN_ATTACK == 0 && x.tf.min_burst_time > 0.0 && t > x.tf.min_burst_time {
        x.tf.min_burst_time = 0.0;
        stop_firing(cx);
    }
    let x = cx.x();
    if buttons & IN_ATTACK != 0 && buttons & IN_ATTACK2 != 0 {
        x.tf.fired_both = true;
    }
    let force = x.tf.min_burst_time > 0.0 && t < x.tf.min_burst_time;
    if !x.tf.fired_secondary {
        if cx.alive() && (buttons & IN_ATTACK != 0 || force) && ammo > 0.0 {
            primary(cx, cmd);
        } else if cx.x().tf.weapon_state > FT_STATE_IDLE && cx.x().tf.weapon_state != FT_STATE_SECONDARY {
            cx.send_anim(ACT_PREFIRE_POST);
            cx.animate(PLAYERANIMEVENT_ATTACK_POST);
            set_state(cx, FT_STATE_IDLE);
            cx.x().tf.crit_fire = false;
        }
    }
    let x = cx.x();
    if !(buttons & (IN_ATTACK | IN_RELOAD | IN_ATTACK2) != 0 || x.tf.fired_secondary)
        && !force
        && !x.in_reload
        && x.tf.secondary_anim_time < t
    {
        base_weapon_idle(cx, cmd);
    }
}

fn primary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if cx.x().next_primary_attack > t {
        return;
    }
    if !cx.can_attack() {
        set_state(cx, FT_STATE_IDLE);
        return;
    }
    cx.x().tf.weapon_mode = TF_WEAPON_PRIMARY_MODE;
    cx.calc_crit(cmd);
    // A muzzle behind a wall fires nothing.
    let muzzle = flame_origin(cx.w, cx.id);
    let eye = eye_position(cx.w, cx.id);
    let mut tr = TraceResult::default();
    {
        let (w, id) = (&*cx.w, cx.id);
        let filter = EntityFilter { pass: Some(id), ..EntityFilter::default() };
        let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
        w.trace_line(eye, muzzle, MASK_SOLID, Some(&hit), &mut tr);
    }
    if tr.fraction < 1.0 {
        let takes = tr.entity != WORLD_ENTITY && cx.w.entity(tr.entity).is_some_and(|e| e.take_damage != 0);
        if !takes {
            if cx.x().tf.weapon_state > FT_STATE_IDLE {
                set_state(cx, FT_STATE_IDLE);
            }
            return;
        }
    }
    let crit = cx.x().tf.current_attack_is_crit;
    let x = cx.x();
    let (state, started, anim) = (x.tf.weapon_state, t > x.tf.start_firing_time, t >= x.tf.next_attack_anim);
    match state {
        FT_STATE_IDLE => {
            cx.animate(PLAYERANIMEVENT_ATTACK_PRE);
            cx.send_anim(act::VM_PRIMARYATTACK);
            let x = cx.x();
            x.tf.start_firing_time = t + START_FIRING_TIME;
            if x.tf.min_burst_time == 0.0 {
                x.tf.min_burst_time = t + MIN_BURST_TIME;
            }
            x.tf.crit_fire = crit;
            set_state(cx, FT_STATE_STARTFIRING);
        }
        FT_STATE_STARTFIRING if started => {
            set_state(cx, FT_STATE_FIRING);
            cx.x().tf.next_attack_anim = t;
        }
        FT_STATE_FIRING if anim => {
            cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
            cx.x().tf.next_attack_anim = t + ATTACK_ANIM_INTERVAL;
        }
        _ => {}
    }
    let interval = ft::NEW_FLAME_DELAY;
    if !water_eyes(cx) {
        cx.x().tf.crit_fire = crit;
        if cx.w.options.is_server {
            flames(cx);
        }
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            spy::remove_invisibility(p, t);
        }
    }
    let slot = cx.slot;
    let x = cx.x();
    x.tf.ammo_remainder += AMMO_PER_SECOND * interval;
    let take = x.tf.ammo_remainder.trunc();
    if take > 0.0 {
        let kind = x.stats.ammo_type;
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.ammo[kind] = (p.ammo[kind] - take as i32).max(0);
            if let Some(x) = &mut p.weapons[slot] {
                x.tf.ammo_remainder -= take;
                x.tf.ammo_remainder = (x.tf.ammo_remainder * 100.0).trunc() / 100.0;
            }
        }
    }
    let x = cx.x();
    x.next_primary_attack = t + interval;
    x.time_weapon_idle = t + interval;
    x.last_fire_time = t;
}

/// Makes the manager if there is none, and adds this tick's flame.
fn flames(cx: &mut Cx) {
    let alive = cx.x().tf.flame_manager.filter(|&m| cx.w.entity(m).is_some());
    let manager = match alive {
        Some(m) => m,
        None => {
            let (id, team, slot) = (cx.id, cx.team(), cx.slot);
            let x = cx.x();
            let class = Box::new(FlameManager {
                attacker: id,
                slot,
                weapon_id: x.stats.weapon_id,
                def_index: x.stats.defindex,
                kill_icon: x.stats.kill_icon.clone(),
                burn_frequency: ft::BURN_FREQUENCY,
                ..Default::default()
            });
            let m = cx.w.spawn_entity_class(cx.rules, "tf_flame_manager", class, |e| {
                e.owner = id;
                e.team = team;
            });
            cx.x().tf.flame_manager = Some(m);
            m
        }
    };
    let damage_type = cx.x().stats.damage_type | if cx.x().tf.current_attack_is_crit { DMG_CRITICAL } else { 0 };
    let behind = js::to_int32(cx.hook("set_flamethrower_back_crit", 0.0)) == 1;
    let tick = cx.w.tick_count;
    cx.w.with_class::<FlameManager, _>(manager, |m, w| {
        m.is_firing = true;
        m.damage_type = damage_type;
        m.flame_damage = ft::DAMAGE_PER_TICK;
        m.burn_frequency = ft::BURN_FREQUENCY;
        m.crit_from_behind = behind;
        m.add_point(w, tick);
    });
}

pub(super) fn secondary(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if x.next_secondary_attack > t {
        if x.tf.reset_burst_effect <= t && x.tf.weapon_state == FT_STATE_SECONDARY {
            set_state(cx, FT_STATE_IDLE);
        }
        return;
    }
    if water_eyes(cx) {
        return;
    }
    if !cx.can_attack() {
        set_state(cx, FT_STATE_IDLE);
        return;
    }
    if js::to_int32(cx.hook("airblast_disabled", 0.0)) != 0 {
        return;
    }
    let cost = (ft::AIRBLAST_COST * cx.hook("mult_airblast_cost", 1.0)).trunc();
    if cx.reserve() < cost {
        return;
    }
    cx.x().tf.fired_secondary = true;
    set_state(cx, FT_STATE_SECONDARY);
    cx.send_anim(ACT_SECONDARY);
    cx.animate(PLAYERANIMEVENT_ATTACK_SECONDARY);
    cx.x().tf.secondary_anim_time = t + ft::AIRBLAST_REFIRE;
    cx.weapon_sound("double_shot");
    particle(cx, "pyro_blast", None);
    if !water_eyes(cx) {
        rewound(cx, cmd, airblast);
    }
    let x = cx.x();
    x.next_secondary_attack = t + ft::AIRBLAST_REFIRE;
    x.next_primary_attack = t + ft::AIRBLAST_PRIMARY_DELAY;
    x.tf.reset_burst_effect = t + AIRBLAST_EFFECT_RESET;
    let kind = x.stats.ammo_type;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.ammo[kind] = (p.ammo[kind] - cost as i32).max(0);
    }
}

fn entity_sound(cx: &mut Cx, name: &str, entity: i32) {
    cx.w.emit_sound(SoundEvent { name: name.into(), entity, ..Default::default() });
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Aim {
    eye: Vec3,
    fwd: Vec3,
    center: Vec3,
}

fn airblast(cx: &mut Cx) {
    let (fwd, _, _) = angle_vectors(cx.player().map_or(Vec3::ZERO, |p| p.eye_angles));
    let eye = eye_position(cx.w, cx.id);
    let radius = ft::AIRBLAST_RADIUS;
    let center = Vec3::new(eye.x + fwd.x * radius, eye.y + fwd.y * radius, eye.z + fwd.z * radius);
    let mut aim = Aim { eye, fwd, center };
    let mut deflected = false;
    let mut pushed = false;
    for target in cx.w.ids() {
        if target == cx.id {
            continue;
        }
        let Some(e) = cx.w.entity(target) else { continue };
        let is_player = cx.w.is_player(target);
        if is_player {
            if !cx.w.is_alive(target) || e.team <= 1 {
                continue;
            }
        } else if !projectiles::is_deflectable(cx.w, target) {
            continue;
        }
        let body = e.world_space_center();
        let Some(near) = nearest_point(cx.w, target, aim.center) else { continue };
        let d = near - aim.center;
        if d.x * d.x + d.y * d.y + d.z * d.z > radius * radius {
            continue;
        }
        let mut tr = TraceResult::default();
        cx.w.trace_line_world_only(aim.eye, body, MASK_SOLID, &mut tr);
        if tr.fraction < 1.0 && tr.entity != target {
            continue;
        }
        if is_player {
            let r = deflect_player(cx, &mut aim, target);
            pushed |= r;
            deflected |= r;
        } else {
            deflected |= deflect_entity(cx, &aim, target);
        }
    }
    if deflected && pushed {
        let id = cx.id;
        entity_sound(cx, "TFPlayer.AirBlastImpact", id);
    }
}

fn deflect_player(cx: &mut Cx, aim: &mut Aim, target: i32) -> bool {
    let Some(e) = cx.w.entity(target) else { return false };
    let (team, body) = (e.team, e.world_space_center());
    if team == cx.team() {
        // A burning friend is put out.
        if cx.w.tf_player(target).is_some_and(|p| p.cond.has(tf_cond::BURNING)) {
            if let Some(p) = cx.w.tf_player_mut(target) {
                p.extinguish();
            }
            entity_sound(cx, "TFPlayer.FlameOut", target);
            take_health(cx.w, cx.id, ft::EXTINGUISH_HEAL, false);
        }
        return false;
    }
    let own = cx.w.entity(cx.id).map_or(Vec3::ZERO, |e| e.world_space_center());
    // As the TypeScript does: its one scratch vector for the blast's centre is left on the Pyro, so the players
    // after this one are measured from there.
    aim.center = own;
    let mut to_target = body - own;
    normalize(&mut to_target);
    if !box_in_cone(cx.w, target, aim) {
        return false;
    }
    let mut angles = vector_angles(aim.fwd);
    angles.y = vector_angles(to_target).y;
    let (push, _, _) = angle_vectors(angles);
    let force = airblast_force(cx.w, target, push);
    if let Some(p) = cx.w.tf_player_mut(target) {
        p.mv.flags &= !FL_ONGROUND;
        p.mv.ground_entity = NO_ENTITY;
        p.mv.conds |= MOVE_COND_LOST_FOOTING | MOVE_COND_AIR_CURRENT;
        p.cond.add(tf_cond::KNOCKED_INTO_AIR, PERMANENT_CONDITION, NO_ENTITY);
        p.mv.game_moved = true;
    }
    if let Some(e) = cx.w.entity_mut(target) {
        e.flags &= !FL_ONGROUND;
        e.ground_entity = NO_ENTITY;
        e.velocity.x += force.x;
        e.velocity.y += force.y;
        e.velocity.z += force.z;
    }
    true
}

/// Whether the target's box comes within the cone ahead.
fn box_in_cone(w: &World, target: i32, aim: &Aim) -> bool {
    let h = 2.0 * ft::AIRBLAST_RADIUS;
    let cos = js::cos(ft::AIRBLAST_CONE_DEGREES * DEG2RAD);
    let (apex, fwd) = (aim.eye, aim.fwd);
    for k in 0..=8 {
        let d = h * f64::from(k) / 8.0;
        let at = Vec3::new(apex.x + fwd.x * d, apex.y + fwd.y * d, apex.z + fwd.z * d);
        let Some(near) = nearest_point(w, target, at) else { return false };
        let v = near - apex;
        let len = js::hypot(&[v.x, v.y, v.z]);
        if len < 1e-6 {
            return true;
        }
        let along = v.x * fwd.x + v.y * fwd.y + v.z * fwd.z;
        if along < 0.0 || along > h {
            continue;
        }
        if along / len >= cos {
            return true;
        }
    }
    false
}

/// CTFPlayer::ApplyAirBlastImpulse's push.
fn airblast_force(w: &World, target: i32, aim: Vec3) -> Vec3 {
    let (Some(e), Some(p)) = (w.entity(target), w.tf_player(target)) else { return Vec3::ZERO };
    let v = e.velocity;
    let mut out = Vec3::ZERO;
    let momentum = v.x * aim.x + v.y * aim.y + v.z * aim.z;
    if momentum < 0.0 {
        let reflect = -REFLECT_COEFF * momentum;
        out = Vec3::new(aim.x * reflect, aim.y * reflect, aim.z * reflect);
    }
    let preamp = js::hypot(&[out.x, out.y, out.z]);
    let remaining = ft::AIRBLAST_PUSH_POWER - preamp * REFLECT_COST_COEFF;
    if remaining > 0.0 {
        out.x += aim.x * remaining;
        out.y += aim.y * remaining;
        out.z += aim.z * remaining;
    }
    let on_ground = e.ground_entity != NO_ENTITY || p.mv.flags & FL_ONGROUND != 0;
    if !on_ground {
        return out;
    }
    let down = Vec3::new(e.origin.x, e.origin.y, e.origin.z - 5.0);
    let filter =
        EntityFilter { pass: Some(target), group: collision_group::PLAYER_MOVEMENT, ..EntityFilter::default() };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_hull(e.origin, down, e.mins, e.maxs, MASK_PLAYERSOLID, Some(&hit), &mut tr);
    if tr.fraction < 1.0 {
        let n = tr.plane.normal;
        let from = (v.x + out.x) * n.x + (v.y + out.y) * n.y + (v.z + out.z) * n.z;
        if from < 0.0 {
            out.x += n.x * -2.0 * from;
            out.y += n.y * -2.0 * from;
            out.z += n.z * -2.0 * from;
        }
    }
    let min_z = ft::AIRBLAST_GROUND_MIN_Z;
    if min_z > 0.0 {
        let mut add = min_z - (v.z + out.z);
        if add > 0.0 {
            add = js::min(add, js::hypot(&[out.x, out.y]));
            let all = out.x * out.x + out.y * out.y + out.z * out.z;
            if all < add * add {
                out = Vec3::new(0.0, 0.0, all.sqrt());
            } else {
                let flat = out.x * out.x + out.y * out.y;
                let base = -(add * add) - 2.0 * add * out.z + flat;
                let s = if flat > 0.0 { js::max(base, 0.0).sqrt() / flat.sqrt() } else { 0.0 };
                out = Vec3::new(out.x * s, out.y * s, out.z + add);
            }
        }
    }
    out
}

/// Turns a projectile back along the Pyro's crosshair.
fn deflect_entity(cx: &mut Cx, aim: &Aim, target: i32) -> bool {
    if !projectiles::is_deflectable(cx.w, target) || cx.w.entity(target).is_none_or(|e| e.team == cx.team()) {
        return false;
    }
    let l = MAX_TRACE_LENGTH;
    let end = Vec3::new(aim.eye.x + aim.fwd.x * l, aim.eye.y + aim.fwd.y * l, aim.eye.z + aim.fwd.z * l);
    let mut tr = TraceResult::default();
    {
        let (w, id) = (&*cx.w, cx.id);
        let filter = EntityFilter { pass: Some(id), ignore_players: true, ..EntityFilter::default() };
        let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
        w.trace_line(aim.eye, end, MASK_SOLID, Some(&hit), &mut tr);
    }
    let Some(e) = cx.w.entity_mut(target) else { return false };
    let mut to = tr.end_pos - e.world_space_center();
    normalize(&mut to);
    let speed = js::hypot(&[e.velocity.x, e.velocity.y, e.velocity.z]);
    e.velocity = Vec3::new(to.x * speed, to.y * speed, to.z * speed);
    let by = cx.id;
    projectiles::deflected(cx.w, cx.rules, target, by, to);
    let Some(e) = cx.w.entity_mut(target) else { return true };
    e.angles = vector_angles(to);
    let pos = e.origin;
    cx.w.emit_effect(EffectEvent {
        kind: EffectKind::Particle,
        system: Some("deflect_fx".into()),
        pos,
        entity: Some(target),
        ..Default::default()
    });
    entity_sound(cx, "Weapon_FlameThrower.AirBurstAttackDeflect", target);
    true
}
