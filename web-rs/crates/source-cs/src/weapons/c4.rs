//! `weapons/c4.ts`: the bomb in the hand, planted by holding still inside a bomb target, and the bomb on the ground:
//! its countdown, the defuse and the blast.
//!
//! What the planted bomb is lives in the match's state (`CsState::planted`), because players and rules read it while
//! the entity itself is running; the entity keeps a copy for the wire.

use super::{After, CsWeapon, Kind, weapon_sound};
use crate::constants::*;
use crate::entities::any_class;
use crate::events::CsEvent;
use crate::net_schema::NET_CS_C4;
use crate::player::{self, cs_player};
use crate::rules;
use crate::weapons::grenades::{Blast, radius_damage};
use crate::world::{self, cs, cs_mut};
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::events::{EffectEvent, EffectKind, SoundEvent};
use source_sim::game::damage_info::DMG_BLAST;
use source_sim::game::entity::*;
use source_sim::game::rules::GameRules;
use source_sim::game::v::js;
use source_sim::game::world::World;
use source_sim::net::snapshot::NetValue;
use source_sim::types::{NO_ENTITY, TraceResult, UserCmd};
use std::any::Any;

pub const C4_ENTITY: &str = "planted_c4";

/// On the ground, inside a bomb target, in a live round with no bomb down.
fn can_plant(w: &World, rules: &GameRules, id: i32) -> bool {
    cs_player(w, id).is_some_and(|p| p.on_ground())
        && w.is_alive(id)
        && rules::may_plant(w, rules)
        && world::in_bomb_target(w, id)
}

pub(super) fn frame(x: &mut CsWeapon, w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) -> After {
    let t = w.curtime;
    let Kind::C4 { arm_started_at } = x.kind else { return After::Nothing };
    let planting = arm_started_at >= 0.0;
    let moving = cmd.forward_move != 0.0 || cmd.side_move != 0.0;
    let cancel = |x: &mut CsWeapon| {
        x.kind = Kind::C4 { arm_started_at: -1.0 };
        x.next_primary_attack = t + 0.5;
        x.set_activity(VM_IDLE);
    };
    if cmd.buttons & IN_ATTACK == 0 || moving {
        if planting {
            cancel(x);
        }
    } else if !planting {
        if t >= x.next_primary_attack && can_plant(w, rules, id) {
            x.kind = Kind::C4 { arm_started_at: t };
            x.set_activity(VM_FIRE);
            weapon_sound(w, id, "C4.PlantSound");
        }
    } else if !can_plant(w, rules, id) {
        cancel(x);
    } else if t - arm_started_at >= C4_ARM_TIME - 1e-6 {
        x.kind = Kind::C4 { arm_started_at: -1.0 };
        if w.options.is_server {
            return After::Planted;
        }
    }
    After::Nothing
}

/// Plants: the bomb on the floor under the planter, and out of the hand.
pub(super) fn leave_hand(w: &mut World, rules: &mut GameRules, id: i32, slot: usize) {
    let Some(o) = w.entity(id).map(|e| e.origin) else { return };
    let yaw = cs_player(w, id).map_or(0.0, |p| p.eye_angles.y);
    let mut tr = TraceResult::default();
    let (from, down) = (Vec3::new(o.x, o.y, o.z + 8.0), Vec3::new(o.x, o.y, o.z - 64.0));
    w.trace_line_world_only(from, down, MASK_SOLID, &mut tr);
    let now = w.curtime;
    let bomb = PlantedBomb {
        entity: Handle { id: -1, serial: 0 },
        owner: id,
        planted_at: now,
        explodes_at: now + cs(w).settings.c4_timer,
        defuser: NO_ENTITY,
        defuse_ends_at: 0.0,
        defused: false,
        exploded: false,
        next_beep_at: now,
    };
    let entity = w.spawn_entity_class(rules, C4_ENTITY, Box::new(PlantedC4 { bomb: bomb.clone() }), |e| {
        e.origin = tr.end_pos;
        e.angles.y = yaw;
        e.team = CS_TEAM_T;
        e.owner = id;
    });
    player::remove_weapon(w, id, slot);
    let Some(entity) = w.entity(entity).map(EntityCore::handle) else { return };
    cs_mut(w).planted = Some(PlantedBomb { entity, ..bomb });
    rules::on_bomb_planted(w, id);
}

/// The bomb down in this round.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlantedBomb {
    pub entity: Handle,
    /// Who planted it.
    pub owner: i32,
    pub planted_at: f64,
    pub explodes_at: f64,
    /// The Counter-Terrorist at it; `NO_ENTITY` for nobody.
    pub defuser: i32,
    pub defuse_ends_at: f64,
    pub defused: bool,
    pub exploded: bool,
    next_beep_at: f64,
}

/// The planted bomb while its entity is there.
pub fn live_bomb(w: &World) -> Option<&PlantedBomb> {
    cs(w).planted.as_ref().filter(|b| w.get(b.entity).is_some())
}

/// A Counter-Terrorist starts defusing (the player's use checks reach and look).
pub fn start_defuse(w: &mut World, defuser: i32, seconds: f64) {
    let now = w.curtime;
    let Some(b) = &mut cs_mut(w).planted else { return };
    b.defuser = defuser;
    b.defuse_ends_at = now + seconds;
    let entity = b.entity.id;
    w.emit_sound(SoundEvent { name: "c4.disarmstart".into(), entity, ..Default::default() });
}

pub fn stop_defuse(w: &mut World, defuser: i32) {
    if let Some(b) = &mut cs_mut(w).planted
        && b.defuser == defuser
    {
        b.defuser = NO_ENTITY;
        b.defuse_ends_at = 0.0;
    }
}

/// The bomb's entity: its think, and its record.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct PlantedC4 {
    /// As it was at the last capture.
    pub bomb: PlantedBomb,
}

impl Class for PlantedC4 {
    any_class!();

    fn init(&mut self, core: &mut EntityCore) {
        core.solid = SOLID_NONE;
        core.solid_flags |= FSOLID_NOT_SOLID;
        core.take_damage = DAMAGE_NO;
        core.model = "models/weapons/w_c4_planted.mdl".into();
        core.mins = Vec3::new(-8.0, -8.0, 0.0);
        core.maxs = Vec3::new(8.0, 8.0, 8.0);
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        let now = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.next_think = now;
        }
    }

    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let Some(b) = cs(w).planted.clone().filter(|b| b.entity.id == id) else { return };
        if b.defused || b.exploded {
            return;
        }
        let t = w.curtime;
        let sound = |name: &str| SoundEvent { name: name.into(), entity: id, ..Default::default() };
        if b.defuser != NO_ENTITY && t >= b.defuse_ends_at {
            if let Some(b) = &mut cs_mut(w).planted {
                b.defused = true;
            }
            w.emit_sound(sound("c4.disarmfinish"));
            rules::on_bomb_defused(w, rules, id, b.defuser);
            return;
        }
        if t >= b.explodes_at {
            explode(w, rules, id);
            return;
        }
        if t >= b.next_beep_at {
            w.emit_sound(sound("C4.PlantSoundB"));
            // The beeps quicken as the timer runs out.
            let left = js::max(0.0, b.explodes_at - t);
            let frac = js::max(0.0, js::min(1.0, left / js::max(1.0, cs(w).settings.c4_timer)));
            if let Some(b) = &mut cs_mut(w).planted {
                b.next_beep_at = t + C4_BEEP_FAST + (C4_BEEP_SLOW - C4_BEEP_FAST) * frac;
            }
        }
        if let Some(e) = w.entity_mut(id) {
            e.next_think = t + 0.05;
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_C4)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        let b = &self.bomb;
        match name {
            "plantedAt" => NetValue::Num(b.planted_at),
            "explodesAt" => NetValue::Num(b.explodes_at),
            "defuser" => NetValue::Num(f64::from(b.defuser)),
            "defuseEndsAt" => NetValue::Num(b.defuse_ends_at),
            "defused" => NetValue::Bool(b.defused),
            "exploded" => NetValue::Bool(b.exploded),
            _ => base_net_field(core, name),
        }
    }
}

/// The blast. The round is the Terrorists' by the bomb before it kills anyone.
pub fn explode(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(o) = w.entity(id).map(|e| e.origin) else { return };
    let owner = match &mut cs_mut(w).planted {
        Some(b) if !b.exploded => {
            b.exploded = true;
            b.owner
        }
        _ => return,
    };
    let radius = world::bomb_radius(w);
    let at = Vec3::new(o.x, o.y, o.z + 8.0);
    w.emit_effect(EffectEvent {
        kind: EffectKind::Explosion,
        pos: at,
        system: Some("explosion_c4_500".into()),
        ..Default::default()
    });
    w.emit_sound(SoundEvent { name: "c4.explode".into(), pos: Some(at), ..Default::default() });
    CsEvent::bomb("exploded", owner).with("entity", id).emit(w);
    rules::on_bomb_exploded(w, rules);
    radius_damage(
        w,
        rules,
        &Blast {
            src: at,
            damage: radius,
            radius: radius * BOMB_RADIUS_SCALE,
            attacker: owner,
            weapon_def_index: -1,
            kill_icon: C4_ENTITY,
            damage_type: DMG_BLAST,
        },
    );
}
