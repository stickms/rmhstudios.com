//! `weapons/knife.ts`: a slash and a stab, stronger from behind.

use super::bullets::{trace_attack, with_rewind};
use super::{After, CsWeapon, weapon_sound};
use crate::constants::*;
use crate::player::{self, cs_player, cs_player_mut};
use crate::world::bullets_hit_teammates;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::damage_info::{DMG_NEVERGIB, DMG_SLASH, DamageInfo, TF_DMG_CUSTOM_BACKSTAB};
use source_sim::game::entity::collision_group;
use source_sim::game::rules::GameRules;
use source_sim::game::v::{angle_vectors, js};
use source_sim::game::world::{EntityFilter, World};
use source_sim::types::{NO_ENTITY, TraceResult, UserCmd};

const SWING_MINS: Vec3 = Vec3::new(-16.0, -16.0, -18.0);
const SWING_MAXS: Vec3 = Vec3::new(16.0, 16.0, 18.0);

pub(super) fn frame(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) -> After {
    let t = w.curtime;
    if player::cannot_attack(w, rules, id) {
        return After::Nothing;
    }
    if cmd.buttons & IN_ATTACK2 != 0 && t >= x.next_secondary_attack {
        swing(x, w, rules, id, cmd, true, t);
    } else if cmd.buttons & IN_ATTACK != 0 && t >= x.next_primary_attack {
        swing(x, w, rules, id, cmd, false, t);
    } else if t >= x.time_weapon_idle && x.vm_activity != VM_IDLE {
        x.set_activity(VM_IDLE);
    }
    After::Nothing
}

/// Who a swing meets, whether it met a wall, and the trace: a line at the hitboxes, then a hull for a near miss.
fn trace_swing(w: &World, id: i32, eye: Vec3, end: Vec3) -> (i32, bool, TraceResult) {
    let teammates = bullets_hit_teammates(w);
    let mut tr = trace_attack(w, id, eye, end, teammates, NO_ENTITY);
    if tr.fraction < 1.0 && tr.entity > 0 && w.is_player(tr.entity) {
        return (tr.entity, false, tr);
    }
    let hit_world = tr.fraction < 1.0;
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ..Default::default() };
    let f = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    w.trace_hull(eye, end, SWING_MINS, SWING_MAXS, MASK_SHOT, Some(&f), &mut tr);
    let hit = tr.fraction < 1.0;
    let team = |i: i32| w.entity(i).map(|e| e.team);
    if hit
        && tr.entity > 0
        && w.is_player(tr.entity)
        && w.is_alive(tr.entity)
        && (teammates || team(tr.entity) != team(id))
    {
        return (tr.entity, hit_world, tr);
    }
    (-1, hit_world || hit, tr)
}

fn swing(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd, stab: bool, t: f64) {
    let eye = player::eye_position(w, id);
    let (fwd, _, _) = angle_vectors(cmd.view_angles);
    let range = if stab { KNIFE_STAB_RANGE } else { KNIFE_SLASH_RANGE };
    let end = Vec3::new(eye.x + fwd.x * range, eye.y + fwd.y * range, eye.z + fwd.z * range);
    let (victim, hit_world, tr) = if w.options.is_server {
        with_rewind(w, id, i64::from(cmd.tick_count), |w| trace_swing(w, id, eye, end))
    } else {
        (-1, false, TraceResult::default())
    };
    let victim = (victim > 0 && w.entity(victim).is_some()).then_some(victim);
    let back = victim.is_some_and(|v| {
        let (Some(me), Some(them), Some(p)) = (w.entity(id), w.entity(v), cs_player(w, v)) else { return false };
        is_behind(me.origin, them.origin, p.eye_angles.y)
    });
    let follow_up = !stab && x.swing > 0 && t - x.last_fire_time < KNIFE_FOLLOWUP_WINDOW;
    let damage = match (stab, back) {
        (true, true) => KNIFE_STAB_BACKSTAB_DAMAGE,
        (true, false) => KNIFE_STAB_DAMAGE,
        (false, true) => KNIFE_SLASH_BACKSTAB_DAMAGE,
        (false, false) if follow_up => KNIFE_SLASH_FOLLOWUP_DAMAGE,
        _ => KNIFE_SLASH_DAMAGE,
    };
    let cycle = if stab {
        KNIFE_STAB_CYCLE
    } else if victim.is_some() {
        KNIFE_SLASH_CYCLE_HIT
    } else {
        KNIFE_SLASH_CYCLE_MISS
    };
    x.next_primary_attack = t + cycle;
    x.next_secondary_attack = t + cycle;
    x.time_weapon_idle = t + 1.0;
    x.last_fire_time = t;
    if stab {
        x.swing = 0;
    } else if victim.is_some() {
        x.swing = 1;
    }
    x.set_activity(if stab { VM_SECONDARY } else { VM_FIRE });
    if let Some(p) = cs_player_mut(w, id) {
        p.on_fired_weapon();
        p.do_animation_event(if stab {
            player::PLAYERANIMEVENT_ATTACK_SECONDARY
        } else {
            player::PLAYERANIMEVENT_ATTACK_PRIMARY
        });
    }
    let sound = match victim {
        Some(_) => "Weapon_Knife.Hit",
        None if hit_world => "Weapon_Knife.HitWall",
        None => "Weapon_Knife.Slash",
    };
    weapon_sound(w, id, sound);
    let Some(victim) = victim.filter(|_| w.options.is_server) else { return };
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        weapon_id: x.info.defindex,
        weapon_def_index: x.info.defindex,
        kill_icon: x.info.short.clone(),
        damage,
        base_damage: damage,
        damage_type: DMG_SLASH | DMG_NEVERGIB,
        custom_kill: if back { TF_DMG_CUSTOM_BACKSTAB } else { 0 },
        position: tr.end_pos,
        force: Vec3::new(fwd.x * damage * 4.0, fwd.y * damage * 4.0, fwd.z * damage * 4.0),
        ..Default::default()
    };
    w.apply_damage(rules, victim, &info);
}

/// Whether someone at `from` is behind a victim at `at` who faces `yaw`, on the flat.
pub fn is_behind(from: Vec3, at: Vec3, yaw: f64) -> bool {
    let r = (yaw * std::f64::consts::PI) / 180.0;
    let (vx, vy) = (js::cos(r), js::sin(r));
    let (dx, dy) = (at.x - from.x, at.y - from.y);
    let len = js::hypot(&[dx, dy]);
    if len < 1e-3 {
        return false;
    }
    vx * (dx / len) + vy * (dy / len) > BACKSTAB_DOT
}
