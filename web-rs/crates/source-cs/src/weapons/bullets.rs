//! `weapons/bullets.ts`: where each pellet goes, and on the host what it meets: hitboxes (rewound for the shooter over
//! the whole burst), range, and walls it goes through. Every pellet is a hit of its own.

use crate::combat::{MAX_PELLETS, damage_after_penetration, max_penetrations, penetration_depth, range_damage};
use crate::constants::{CS_DUCK_VIEW_Z, CS_VIEW_Z};
use crate::data::WeaponInfo;
use crate::player::cs_player;
use crate::world::{bullets_hit_teammates, cs_mut};
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::events::{EffectEvent, EffectKind};
use source_sim::game::damage_info::{DMG_BULLET, DMG_NEVERGIB, DamageInfo, TF_DMG_CUSTOM_HEADSHOT};
use source_sim::game::entity::{DAMAGE_NO, collision_group};
use source_sim::game::hitboxes::{Hitbox, build_hitbox_set, trace_hitbox_set};
use source_sim::game::hitscan::segment_hits_box;
use source_sim::game::lagcomp::Pose;
use source_sim::game::rules::GameRules;
use source_sim::game::v::{angle_vectors, js};
use source_sim::game::world::{EntityFilter, World};
use source_sim::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::sync::LazyLock;

/// What stops a bullet in the map.
const SOLID_MASK: u32 = CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_WINDOW | CONTENTS_GRATE;
/// The step of the search for a surface's far side.
const EXIT_STEP: f64 = 4.0;

/// The shared box model at Counter-Strike's eye heights, standing and crouched.
static HITBOXES: LazyLock<[[Hitbox; 7]; 2]> =
    LazyLock::new(|| [build_hitbox_set(CS_VIEW_Z, 0.8, false), build_hitbox_set(CS_DUCK_VIEW_Z, 0.8, true)]);

pub fn hitbox_set(ducked: bool) -> &'static [Hitbox; 7] {
    &HITBOXES[usize::from(ducked)]
}

/// The direction of a pellet offset by radians right and up.
pub fn shot_direction(angles: Vec3, offset: [f64; 2]) -> Vec3 {
    let (fwd, right, up) = angle_vectors(angles);
    let [ox, oy] = offset;
    let d =
        Vec3::new(fwd.x + right.x * ox + up.x * oy, fwd.y + right.y * ox + up.y * oy, fwd.z + right.z * ox + up.z * oy);
    let len = js::hypot(&[d.x, d.y, d.z]);
    let len = if len == 0.0 { 1.0 } else { len };
    Vec3::new(d.x / len, d.y / len, d.z / len)
}

/// The poses of every other living player are put back to where `shooter` saw them at `cmd_tick`, for `f`.
/// The shared compensation gives every body it moves TF2's hull, and it keeps it until the player's next command:
/// so it is here.
pub fn with_rewind<T>(w: &mut World, shooter: i32, cmd_tick: i64, f: impl FnOnce(&mut World) -> T) -> T {
    let seen = cs_player(w, shooter).map(|s| (s.is_bot, s.lerp_ticks as i64, s.latency));
    let Some((false, lerp, latency)) = seen.filter(|_| w.lagcomp.enabled && !cs_mut(w).rewinding) else {
        return f(w);
    };
    let target = w.lagcomp.target_time(w.tick_count, cmd_tick, lerp, latency);
    cs_mut(w).rewinding = true;
    let mut restore = Vec::new();
    for id in 1..=MAX_PLAYERS as i32 {
        let Some((now, true)) = pose_of(w, id) else { continue };
        if id == shooter {
            continue;
        }
        let Some(then) = w.lagcomp.backtrack(id as usize, now.origin, target) else { continue };
        restore.push((id, now));
        set_pose(w, id, then);
    }
    let out = f(w);
    for (id, pose) in restore {
        set_pose(w, id, pose);
    }
    cs_mut(w).rewinding = false;
    out
}

/// Where a player stands, and whether they are alive.
pub fn pose_of(w: &World, id: i32) -> Option<(Pose, bool)> {
    let (e, p) = (w.entity(id)?, cs_player(w, id)?);
    Some((Pose { origin: e.origin, yaw: p.eye_angles.y, ducked: p.mv.ducked }, w.is_alive(id)))
}

fn set_pose(w: &mut World, id: i32, pose: Pose) {
    if let Some((mv, eyes)) = w.player_body(id) {
        eyes.y = pose.yaw;
        mv.ducked = pose.ducked;
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = pose.origin;
        (e.mins, e.maxs) =
            if pose.ducked { (VEC_DUCK_HULL_MIN, VEC_DUCK_HULL_MAX) } else { (VEC_HULL_MIN, VEC_HULL_MAX) };
    }
}

/// `GameWorld::traceAttackWith`: the map and the boxes of what is not a player, then hitboxes. `skip` is a player the
/// bullet already went through.
pub fn trace_attack(w: &World, attacker: i32, start: Vec3, end: Vec3, hit_teammates: bool, skip: i32) -> TraceResult {
    let mut out = TraceResult::default();
    let team = w.entity(attacker).map_or(0, |e| e.team);
    let filter = EntityFilter {
        pass: Some(attacker),
        group: collision_group::NONE,
        ignore_team: if hit_teammates { 0 } else { team },
        ignore_players: true,
    };
    let f = |id: i32, mask: u32| w.should_hit(&filter, id, mask);
    w.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, MASK_SHOT & !CONTENTS_HITBOX, Some(&f), &mut out);
    out.hit_group = HITGROUP_GENERIC;
    let d = end - start;
    let mut best = out.fraction;
    for id in 1..=MAX_PLAYERS as i32 {
        if id == attacker || id == skip || !w.is_alive(id) {
            continue;
        }
        let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { continue };
        if !hit_teammates && e.team == team {
            continue;
        }
        // The hull, a little larger: hitboxes poke out of it.
        let mins = Vec3::new(e.origin.x + e.mins.x - 8.0, e.origin.y + e.mins.y - 8.0, e.origin.z + e.mins.z - 4.0);
        let maxs = Vec3::new(e.origin.x + e.maxs.x + 8.0, e.origin.y + e.maxs.y + 8.0, e.origin.z + e.maxs.z + 12.0);
        if !segment_hits_box(start, d, mins, maxs, best) {
            continue;
        }
        let boxes = hitbox_set(p.mv.ducked);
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
    out
}

/// Where a bullet that enters a solid at `entry` comes out within `max_depth`, and how thick that is.
fn find_exit(w: &World, entry: Vec3, d: Vec3, max_depth: f64) -> Option<(Vec3, f64)> {
    let mut dist = EXIT_STEP;
    while dist <= max_depth + EXIT_STEP {
        let probe = Vec3::new(entry.x + d.x * dist, entry.y + d.y * dist, entry.z + d.z * dist);
        dist += EXIT_STEP;
        if w.point_contents(probe) & SOLID_MASK != 0 {
            continue;
        }
        // Out: back again to find the far face.
        let mut tr = TraceResult::default();
        w.trace_line_world_only(probe, entry, SOLID_MASK, &mut tr);
        if tr.start_solid {
            continue;
        }
        let o = tr.end_pos;
        let thickness = js::hypot(&[o.x - entry.x, o.y - entry.y, o.z - entry.z]);
        return (thickness <= max_depth).then_some((o, thickness));
    }
    None
}

/// Fires a burst and gives each pellet's direction; only the host traces it.
pub fn fire_bullets(
    w: &mut World,
    rules: &mut GameRules,
    shooter: i32,
    weapon: &WeaponInfo,
    src: Vec3,
    angles: Vec3,
    offsets: &[[f64; 2]],
    cmd_tick: i64,
) -> [Vec3; MAX_PELLETS] {
    let mut dirs = [Vec3::ZERO; MAX_PELLETS];
    for (d, &o) in dirs.iter_mut().zip(offsets) {
        *d = shot_direction(angles, o);
    }
    if w.options.is_server {
        let run = |w: &mut World| {
            for (p, &d) in dirs.iter().enumerate().take(offsets.len()) {
                trace_bullet(w, rules, shooter, weapon, src, d, p == 0 && weapon.tracer_frequency > 0.0);
            }
        };
        with_rewind(w, shooter, cmd_tick, run);
    }
    dirs
}

/// The material's name; the TypeScript has '' for none.
fn material(tr: &TraceResult) -> String {
    tr.surface_name.as_deref().unwrap_or("").to_string()
}

fn trace_bullet(
    w: &mut World,
    rules: &mut GameRules,
    shooter: i32,
    weapon: &WeaponInfo,
    src: Vec3,
    d: Vec3,
    tracer: bool,
) {
    let mut damage = weapon.damage;
    let mut traveled = 0.0;
    let mut pens = max_penetrations(weapon.penetration);
    let mut skip = NO_ENTITY;
    let mut start = src;
    let hit_teammates = bullets_hit_teammates(w);
    for guard in 0..8 {
        if damage < 1.0 {
            return;
        }
        let remaining = weapon.range - traveled;
        if remaining <= 1.0 {
            return;
        }
        let end = Vec3::new(start.x + d.x * remaining, start.y + d.y * remaining, start.z + d.z * remaining);
        let tr = trace_attack(w, shooter, start, end, hit_teammates, skip);
        if guard == 0 && tracer {
            let bot = cs_player(w, shooter).is_some_and(|p| p.is_bot);
            let mut effect = EffectEvent {
                kind: EffectKind::Tracer,
                pos: tr.end_pos,
                start: Some(src),
                end: Some(tr.end_pos),
                entity: Some(shooter),
                attachment: Some("muzzle".into()),
                ..Default::default()
            };
            effect.recipients.not_to = (!bot).then_some(shooter);
            w.emit_effect(effect);
        }
        if tr.fraction >= 1.0 {
            return;
        }
        let hit_dist = traveled + tr.fraction * remaining;
        let victim = if tr.entity > 0 { w.entity(tr.entity) } else { None };
        if let Some(takes) = victim.map(|v| v.take_damage != DAMAGE_NO) {
            let player = w.is_player(tr.entity);
            if player || takes {
                let dealt = range_damage(damage, weapon.range_modifier, hit_dist);
                apply_hit(w, rules, shooter, weapon, &tr, dealt, d, src);
            }
            if player {
                return;
            }
        }
        let impact = |pos: Vec3, normal: Vec3| EffectEvent {
            kind: EffectKind::Impact,
            pos,
            normal: Some(normal),
            material: Some(material(&tr)),
            ..Default::default()
        };
        w.emit_effect(impact(tr.end_pos, tr.plane.normal));
        // Through the surface, when there is power left for its material and thickness.
        if pens <= 0 || tr.start_solid {
            return;
        }
        let depth = penetration_depth(weapon.penetration, tr.surface_name.as_deref().unwrap_or(""));
        let Some((exit, thickness)) = find_exit(w, tr.end_pos, d, depth) else { return };
        damage = damage_after_penetration(damage, thickness, depth);
        pens -= 1;
        traveled = hit_dist + thickness;
        skip = if tr.entity != WORLD_ENTITY { tr.entity } else { NO_ENTITY };
        start = Vec3::new(exit.x + d.x, exit.y + d.y, exit.z + d.z);
        w.emit_effect(impact(exit, d));
    }
}

fn apply_hit(
    w: &mut World,
    rules: &mut GameRules,
    shooter: i32,
    weapon: &WeaponInfo,
    tr: &TraceResult,
    damage: f64,
    d: Vec3,
    src: Vec3,
) {
    let victim = tr.entity;
    if w.entity(victim).is_none() || damage <= 0.0 {
        return;
    }
    let info = DamageInfo {
        attacker: shooter,
        inflictor: shooter,
        weapon_id: weapon.defindex,
        weapon_def_index: weapon.defindex,
        kill_icon: weapon.short.clone(),
        damage,
        base_damage: damage,
        damage_type: DMG_BULLET | DMG_NEVERGIB,
        custom_kill: if tr.hit_group == HITGROUP_HEAD { TF_DMG_CUSTOM_HEADSHOT } else { 0 },
        hit_group: tr.hit_group,
        position: tr.end_pos,
        reported_position: src,
        force: Vec3::new(d.x * damage * 4.0, d.y * damage * 4.0, d.z * damage * 4.0),
        ..Default::default()
    };
    if w.is_player(victim) {
        w.emit_effect(EffectEvent {
            kind: EffectKind::Blood,
            pos: tr.end_pos,
            normal: Some(tr.plane.normal),
            entity: Some(victim),
            ..Default::default()
        });
    }
    w.apply_damage(rules, victim, &info);
}
