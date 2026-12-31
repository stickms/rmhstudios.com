//! `sim/weapons/engineer.ts`: the Wrangler and the Short Circuit. (The Rescue Ranger is a gun that fires repair
//! bolts.)

use super::tf::{self, PLAYERANIMEVENT_ATTACK_PRIMARY, act};
use super::{Cx, gun, spy};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::game::buildings;
use crate::game::entity::{Class, EntityCore, FSOLID_NOT_SOLID};
use crate::game::projectiles::{self, Launch};
use crate::game::v::{angle_vectors, js};
use crate::game::world::{EntityFilter, World};
use crate::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};
use std::any::Any;

/// The dot appears this long after the draw.
const LASER_DOT_DELAY: f64 = 0.5;
const MAX_TRACE_LENGTH: f64 = 56756.0;
const ORB_COST: i32 = 65;
const ORB_SPEED: f64 = 700.0;
const REFIRE: f64 = 0.67;

/// env_laserdot: where the Wrangler points.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct LaserDot {
    /// The damageable entity under the dot.
    pub target: i32,
}

impl Class for LaserDot {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        core.move_type = MOVETYPE_NONE;
        core.solid_flags = FSOLID_NOT_SOLID;
    }
}

/// The dot of the Wrangler `player` has out.
pub(crate) fn laser_dot_of(w: &World, player: i32) -> Option<i32> {
    let p = w.tf_player(player)?;
    let x = p.active_weapon().filter(|x| x.kind == super::Kind::Wrangler && x.tf.deployed)?;
    x.tf.dot.filter(|&d| w.entity(d).is_some())
}

pub(super) fn deployed(cx: &mut Cx) {
    let t = cx.now();
    let tf = &mut cx.x().tf;
    tf.dot_time = t + LASER_DOT_DELAY;
    tf.deployed = true;
}

/// The sentry lets go.
pub(super) fn put_away(cx: &mut Cx) {
    cx.x().tf.dot_time = 0.0;
    let id = cx.id;
    if let Some(sentry) = buildings::sentry_of(cx.w, id) {
        buildings::clear_target(cx.w, sentry);
    }
    if let Some(dot) = cx.x().tf.dot.take()
        && cx.w.entity(dot).is_some()
    {
        cx.w.remove(dot);
    }
    cx.x().tf.deployed = false;
}

fn update_dot(cx: &mut Cx) {
    let id = cx.id;
    let Some(dot) = cx.x().tf.dot.filter(|&d| cx.w.entity(d).is_some()) else { return };
    let Some(angles) = cx.player().map(|p| p.eye_angles) else { return };
    let team = cx.team();
    let eye = gun::eye_position(cx.w, id);
    let fwd = angle_vectors(angles).0;
    let end =
        Vec3::new(eye.x + fwd.x * MAX_TRACE_LENGTH, eye.y + fwd.y * MAX_TRACE_LENGTH, eye.z + fwd.z * MAX_TRACE_LENGTH);
    let mut tr = TraceResult::default();
    {
        let w = &*cx.w;
        let filter = EntityFilter { pass: Some(id), ignore_team: team, ..Default::default() };
        let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
        w.trace_line(eye, end, MASK_SOLID, Some(&hit), &mut tr);
    }
    if let Some(e) = cx.w.entity_mut(dot) {
        e.origin = tr.end_pos;
    }
    let mut target = NO_ENTITY;
    if tr.entity != WORLD_ENTITY && cx.w.entity(tr.entity).is_some_and(|e| e.take_damage != 0) {
        target = tr.entity;
        if cx.w.tf_player(tr.entity).is_some()
            && let Some(sentry) = buildings::sentry_of(cx.w, id)
        {
            buildings::set_auto_aim_target(cx.w, sentry, tr.entity);
        }
    }
    if let Some(d) = cx.w.class_mut::<LaserDot>(dot) {
        d.target = target;
    }
}

/// The Wrangler's whole frame: the dot, then the weapon's own.
pub(super) fn wrangler_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    if !cx.x().tf.deployed {
        return;
    }
    let t = cx.now();
    let due = cx.x().tf.dot_time;
    if due > 0.0 && t >= due {
        cx.x().tf.dot_time = 0.0;
        let alive = cx.x().tf.dot.is_some_and(|d| cx.w.entity(d).is_some());
        if cx.x().tf.deployed && cx.w.options.is_server && !alive {
            let (id, team) = (cx.id, cx.team());
            let dot = cx.w.spawn_entity(cx.rules, "env_laserdot", |e| {
                e.owner = id;
                e.team = team;
            });
            cx.x().tf.dot = cx.w.entity(dot).map(|_| dot);
            update_dot(cx);
        }
    }
    if cx.x().tf.dot.is_some_and(|d| cx.w.entity(d).is_some()) {
        update_dot(cx);
    }
    tf::generic_item_post_frame(cx, cmd);
}

/// +attack: the sentry fires next think.
pub(super) fn wrangler_primary(cx: &mut Cx) {
    if !cx.can_attack() {
        return;
    }
    let id = cx.id;
    let Some(sentry) = buildings::sentry_of(cx.w, id) else { return };
    buildings::fire_next_frame(cx.w, sentry);
    cx.send_anim(act::VM_RELOAD);
}

/// +attack2: a level 3 sentry's rockets.
pub(super) fn wrangler_secondary(cx: &mut Cx) {
    if !cx.can_attack() {
        return;
    }
    let id = cx.id;
    if let Some(sentry) = buildings::sentry_of(cx.w, id) {
        buildings::fire_rocket_next_frame(cx.w, sentry);
    }
}

/// mod_ammo_per_shot: the metal a shot costs.
fn metal_per_shot(cx: &mut Cx) -> i32 {
    js::to_int32(cx.hook("mod_ammo_per_shot", 0.0))
}

pub(super) fn arm_primary(cx: &mut Cx, cmd: &UserCmd) {
    let delay = gun::fire_delay(cx);
    let t = cx.now();
    let kind = cx.x().stats.ammo_type;
    let cost = metal_per_shot(cx);
    let Some((metal, water)) = cx.player().map(|p| (p.ammo[kind], p.mv.water_level)) else { return };
    if cost > metal || water == 3 {
        cx.weapon_sound("empty");
        cx.x().next_primary_attack = t + delay;
        return;
    }
    if cx.x().next_primary_attack > t || !cx.can_attack() {
        return;
    }
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.ammo[kind] = (p.ammo[kind] - cost).max(0);
    }
    cx.calc_crit(cmd);
    gun::fire_projectile(cx, cmd);
    cx.send_anim(act::VM_PRIMARYATTACK);
    let idle = cx.idle_time();
    let x = cx.x();
    x.next_primary_attack = t + delay;
    x.time_weapon_idle = t + idle;
}

/// +attack2: the orb.
pub(super) fn arm_secondary(cx: &mut Cx) {
    let t = cx.now();
    if cx.x().next_secondary_attack > t {
        return;
    }
    let kind = cx.x().stats.ammo_type;
    let cost = metal_per_shot(cx);
    let Some((metal, water)) = cx.player().map(|p| (p.ammo[kind], p.mv.water_level)) else { return };
    if cost > metal || water == 3 {
        cx.weapon_sound("empty");
        cx.x().next_secondary_attack = t + REFIRE;
        return;
    }
    if !cx.can_attack() {
        return;
    }
    if metal >= ORB_COST {
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            spy::remove_invisibility(p, t);
            p.ammo[kind] -= ORB_COST;
        }
        cx.weapon_sound("special3");
        launch_orb(cx);
    } else {
        cx.weapon_sound("empty");
    }
    cx.send_anim(act::VM_PRIMARYATTACK);
    cx.animate(PLAYERANIMEVENT_ATTACK_PRIMARY);
    let x = cx.x();
    x.next_primary_attack = t + REFIRE;
    x.next_secondary_attack = t + REFIRE;
}

/// From the eye + (40 forward, 15 right, 10 down), unless that is inside the world.
fn launch_orb(cx: &mut Cx) {
    if !cx.w.options.is_server {
        return;
    }
    let id = cx.id;
    let Some(angles) = cx.player().map(|p| p.eye_angles) else { return };
    let (fwd, right, up) = angle_vectors(angles);
    let eye = gun::eye_position(cx.w, id);
    let part = |e: f64, f: f64, r: f64, u: f64| e + f * 40.0 + r * 15.0 - u * 10.0;
    let src = Vec3::new(
        part(eye.x, fwd.x, right.x, up.x),
        part(eye.y, fwd.y, right.y, up.y),
        part(eye.z, fwd.z, right.z, up.z),
    );
    let mut tr = TraceResult::default();
    {
        let w = &*cx.w;
        let filter = EntityFilter { pass: Some(id), ..Default::default() };
        let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
        let h = Vec3::new(8.0, 8.0, 8.0);
        w.trace_hull(eye, src, Vec3::new(-8.0, -8.0, -8.0), h, MASK_SOLID_BRUSHONLY, Some(&hit), &mut tr);
    }
    if tr.fraction < 1.0 {
        return;
    }
    let launch = Launch {
        owner: id,
        slot: cx.slot,
        origin: src,
        angles,
        velocity: Vec3::new(fwd.x * ORB_SPEED, fwd.y * ORB_SPEED, fwd.z * ORB_SPEED),
        ..Default::default()
    };
    projectiles::spawn(cx.w, cx.rules, "tf_projectile_mechanicalarmorb", &launch);
}
