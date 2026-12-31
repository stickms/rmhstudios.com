//! `sim/world.ts`'s hitscan: FireBullets and the attack trace (the map and damageable boxes, then enemy
//! players' hitboxes), inside one lag-compensation window.

use super::damage_info::{DMG_CRITICAL, DMG_USE_HITLOCATIONS, DamageInfo, TF_DMG_CUSTOM_HEADSHOT};
use super::entity::{DAMAGE_NO, collision_group};
use super::hitboxes::{hitbox_set, trace_hitbox_set};
use super::lagcomp::Pose;
use super::rules::{GameRules, LIFE_ALIVE};
use super::v::{angle_vectors, js, normalize};
use super::world::{EntityFilter, World};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind};
use crate::types::{TraceResult, WORLD_ENTITY};

const HITGROUP_GENERIC: i32 = 0;

/// FX_FireBullets' parameters.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FireBullets {
    pub attacker: i32,
    pub weapon_id: i32,
    pub defindex: i32,
    pub kill_icon: String,
    pub src: Vec3,
    pub angles: Vec3,
    pub spread: f64,
    pub bullets_per_shot: f64,
    pub damage: f64,
    pub damage_type: u32,
    pub custom_kill: i32,
    pub crit_type: i32,
    pub seed: i32,
    pub range: f64,
    pub last_fire_time: Option<f64>,
    pub first_shot_spread_scale: f64,
    /// A tracer every this many bullets; 0 none.
    pub tracer_freq: i32,
    pub cmd_tick: Option<i64>,
    pub headshot: Headshot,
}

/// Which head hits on players are headshot crits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Headshot {
    #[default]
    None,
    /// The Ambassador's: within 1200 units, unless crit boosted.
    Ambassador,
    /// The rifle's, decided when it fired.
    Any,
}

pub fn segment_hits_box(start: Vec3, d: Vec3, mins: Vec3, maxs: Vec3, max_t: f64) -> bool {
    let (mut t0, mut t1) = (0.0, max_t);
    for a in 0..3 {
        let (s, d, lo, hi) = (start.get(a), d.get(a), mins.get(a), maxs.get(a));
        if d.abs() < 1e-12 {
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

/// Records every player at the end of a tick.
pub fn record_players(w: &mut World) {
    let time = w.curtime;
    for id in 1..=MAX_PLAYERS as i32 {
        let (Some(e), Some(p)) = (w.entity(id), w.tf_player(id)) else { continue };
        let pose = Pose { origin: e.origin, yaw: p.eye_angles.y, ducked: p.mv.ducked };
        let alive = p.life_state == LIFE_ALIVE;
        w.lagcomp.record(id as usize, time, pose, alive);
    }
}

fn set_pose(w: &mut World, id: i32, pose: Pose) {
    let Some(p) = w.tf_player_mut(id) else { return };
    p.eye_angles.y = pose.yaw;
    p.mv.ducked = pose.ducked;
    if let Some(e) = w.entity_mut(id) {
        e.origin = pose.origin;
    }
}

fn set_hull(w: &mut World, id: i32, ducked: bool) {
    if let Some(e) = w.entity_mut(id) {
        (e.mins, e.maxs) = if ducked { (VEC_DUCK_HULL_MIN, VEC_DUCK_HULL_MAX) } else { (VEC_HULL_MIN, VEC_HULL_MAX) };
    }
}

/// Runs `f` with every other living player moved back to where `shooter` saw them at `cmd_tick`.
pub fn with_rewind<T>(w: &mut World, shooter: i32, cmd_tick: i64, f: impl FnOnce(&mut World) -> T) -> T {
    let Some(s) = w.tf_player(shooter).filter(|s| w.lagcomp.enabled && !w.rewinding && !s.is_bot) else {
        return f(w);
    };
    let target = w.lagcomp.target_time(w.tick_count, cmd_tick, s.lerp_ticks as i64, s.latency);
    w.rewinding = true;
    let mut restore = Vec::new();
    for id in 1..=MAX_PLAYERS as i32 {
        let (Some(e), Some(p)) = (w.entity(id), w.tf_player(id)) else { continue };
        if id == shooter || p.life_state != LIFE_ALIVE {
            continue;
        }
        let now = Pose { origin: e.origin, yaw: p.eye_angles.y, ducked: p.mv.ducked };
        let Some(then) = w.lagcomp.backtrack(id as usize, now.origin, target) else { continue };
        restore.push((id, now));
        set_pose(w, id, then);
        set_hull(w, id, then.ducked);
    }
    let out = f(w);
    for (id, pose) in restore {
        set_pose(w, id, pose);
        set_hull(w, id, pose.ducked);
    }
    w.rewinding = false;
    out
}

/// A hitscan trace from `attacker`; teammates are passed through.
pub fn trace_attack(w: &World, attacker: i32, start: Vec3, end: Vec3, out: &mut TraceResult) {
    let team = w.entity(attacker).map_or(0, |e| e.team);
    let filter =
        EntityFilter { pass: Some(attacker), group: collision_group::NONE, ignore_team: team, ignore_players: true };
    let f = |id: i32, mask: u32| w.should_hit(&filter, id, mask);
    w.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, MASK_SHOT & !CONTENTS_HITBOX, Some(&f), out);
    out.hit_group = HITGROUP_GENERIC;
    let d = end - start;
    let mut best = out.fraction;
    for id in 1..=MAX_PLAYERS as i32 {
        if id == attacker {
            continue;
        }
        let (Some(e), Some(p)) = (w.entity(id), w.tf_player(id)) else { continue };
        if p.life_state != LIFE_ALIVE || e.team == team {
            continue;
        }
        // The hull, a little larger: hitboxes poke out of it.
        let mins = Vec3::new(e.origin.x + e.mins.x - 8.0, e.origin.y + e.mins.y - 8.0, e.origin.z + e.mins.z - 4.0);
        let maxs = Vec3::new(e.origin.x + e.maxs.x + 8.0, e.origin.y + e.maxs.y + 8.0, e.origin.z + e.maxs.z + 12.0);
        if !segment_hits_box(start, d, mins, maxs, best) {
            continue;
        }
        let boxes = hitbox_set(p.player_class, p.mv.ducked);
        let Some(hit) = trace_hitbox_set(e.origin, p.eye_angles.y, boxes, start, end) else { continue };
        if hit.fraction >= best {
            continue;
        }
        best = hit.fraction;
        out.fraction = best;
        out.end_pos = Vec3::new(start.x + d.x * best, start.y + d.y * best, start.z + d.z * best);
        out.plane.normal = hit.normal;
        out.entity = id;
        out.hit_group = hit.group;
        out.contents = CONTENTS_HITBOX | CONTENTS_MONSTER;
        out.surface_flags = 0;
        out.surface_name = Some("flesh".into());
        out.start_solid = false;
        out.all_solid = false;
    }
}

fn headshot_counts(w: &World, shot: &FireBullets, victim: i32, hit_group: i32) -> bool {
    const HITGROUP_HEAD: i32 = 1;
    const AMBASSADOR_CRIT_RANGE: f64 = 1200.0;
    let (Some(o), Some(v), Some(p)) = (w.entity(shot.attacker), w.entity(victim), w.tf_player(shot.attacker)) else {
        return false;
    };
    if w.tf_player(victim).is_none() || hit_group != HITGROUP_HEAD {
        return false;
    }
    let (dx, dy) = (o.origin.x - v.origin.x, o.origin.y - v.origin.y);
    shot.headshot == Headshot::Any
        || p.cond.crit_boosted()
        || dx * dx + dy * dy <= AMBASSADOR_CRIT_RANGE * AMBASSADOR_CRIT_RANGE
}

/// FX_FireBullets: spread from the command's seed (a seed per bullet), damage gathered per victim and
/// applied once.
pub fn fire_bullets(w: &mut World, rules: &mut GameRules, shot: &FireBullets) {
    fire_bullets_with(w, rules, shot, &mut |_, _| {});
}

/// What a shooter that is not a player adds to each hit's damage.
pub type OnHit<'a> = dyn FnMut(&TraceResult, &mut DamageInfo) + 'a;

/// `fire_bullets`, with a hook on every bullet that hits something that takes damage.
pub fn fire_bullets_with(w: &mut World, rules: &mut GameRules, shot: &FireBullets, on_hit: &mut OnHit) {
    let mut run = |w: &mut World| {
        let victims = trace_bullets(w, shot, on_hit);
        if !w.options.is_server {
            return;
        }
        // Inside the window, so what a hit reads of positions is what the shooter saw.
        for (id, info) in victims {
            if w.entity(id).is_some() {
                w.apply_damage(rules, id, &info);
            }
        }
    };
    match shot.cmd_tick {
        Some(tick) if !w.rewinding => with_rewind(w, shot.attacker, tick, run),
        _ => run(w),
    }
}

fn trace_bullets(w: &mut World, shot: &FireBullets, on_hit: &mut OnHit) -> Vec<(i32, DamageInfo)> {
    let (fwd, right, up) = angle_vectors(shot.angles);
    let n = js::max(1.0, f64::from(js::to_int32(shot.bullets_per_shot))) as i32;
    let bot = w.tf_player(shot.attacker).is_some_and(|p| p.is_bot);
    let mut victims: Vec<(i32, DamageInfo)> = Vec::new();
    for b in 0..n {
        let mut stream = crate::random::UniformRandomStream::new(shot.seed.wrapping_add(b));
        let (mut x, mut y) = (0.0, 0.0);
        let mut variance = 0.5;
        if b == 0
            && let Some(last) = shot.last_fire_time
        {
            let since = w.curtime - last;
            if (n > 1 && since > 0.25) || (n == 1 && since > 1.25) {
                variance = shot.first_shot_spread_scale;
            }
        }
        if variance != 0.0 {
            x = stream.random_float(-variance, variance) + stream.random_float(-variance, variance);
            y = stream.random_float(-variance, variance) + stream.random_float(-variance, variance);
        }
        let s = shot.spread;
        let mut dir = Vec3::new(
            fwd.x + x * s * right.x + y * s * up.x,
            fwd.y + x * s * right.y + y * s * up.y,
            fwd.z + x * s * right.z + y * s * up.z,
        );
        normalize(&mut dir);
        let end = Vec3::new(
            shot.src.x + dir.x * shot.range,
            shot.src.y + dir.y * shot.range,
            shot.src.z + dir.z * shot.range,
        );
        let mut tr = TraceResult::default();
        trace_attack(w, shot.attacker, shot.src, end, &mut tr);
        if shot.tracer_freq != 0 && b % shot.tracer_freq == 0 {
            let mut effect = EffectEvent {
                kind: EffectKind::Tracer,
                pos: tr.end_pos,
                start: Some(shot.src),
                end: Some(tr.end_pos),
                entity: Some(shot.attacker),
                attachment: Some("muzzle".into()),
                ..Default::default()
            };
            effect.recipients.not_to = (!bot).then_some(shot.attacker);
            w.emit_effect(effect);
        }
        if tr.fraction >= 1.0 {
            continue;
        }
        let target = w.entity(tr.entity).filter(|e| e.take_damage != DAMAGE_NO && e.id != WORLD_ENTITY);
        let Some(victim) = target.map(|e| e.id) else {
            w.emit_effect(EffectEvent {
                kind: EffectKind::Impact,
                pos: tr.end_pos,
                normal: Some(tr.plane.normal),
                material: tr.surface_name.as_deref().map(str::to_string),
                ..Default::default()
            });
            continue;
        };
        let at = victims.iter().position(|v| v.0 == victim).unwrap_or_else(|| {
            victims.push((
                victim,
                DamageInfo {
                    attacker: shot.attacker,
                    inflictor: shot.attacker,
                    weapon_id: shot.weapon_id,
                    weapon_def_index: shot.defindex,
                    kill_icon: shot.kill_icon.clone(),
                    damage_type: shot.damage_type,
                    custom_kill: shot.custom_kill,
                    crit_type: shot.crit_type,
                    hit_group: tr.hit_group,
                    position: tr.end_pos,
                    reported_position: shot.src,
                    ..Default::default()
                },
            ));
            victims.len() - 1
        });
        let headshot = shot.headshot != Headshot::None && headshot_counts(w, shot, victim, tr.hit_group);
        let info = &mut victims[at].1;
        info.damage += shot.damage;
        info.force.x += dir.x * shot.damage * 4.0;
        info.force.y += dir.y * shot.damage * 4.0;
        info.force.z += dir.z * shot.damage * 4.0;
        if headshot && info.damage_type & DMG_USE_HITLOCATIONS != 0 {
            info.damage_type |= DMG_CRITICAL;
            info.crit_type = 2;
            info.custom_kill = TF_DMG_CUSTOM_HEADSHOT;
        }
        on_hit(&tr, info);
        if w.tf_player(victim).is_some() {
            w.emit_effect(EffectEvent {
                kind: EffectKind::Blood,
                pos: tr.end_pos,
                normal: Some(tr.plane.normal),
                entity: Some(victim),
                ..Default::default()
            });
        }
    }
    victims
}
