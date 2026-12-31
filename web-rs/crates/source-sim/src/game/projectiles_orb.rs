//! `sim/projectiles/orb.ts`: the Short Circuit's orb.

use super::conditions::tf_cond;
use super::damage_info::*;
use super::entity::*;
use super::physics::ProjectileState;
use super::projectiles::{self, Launcher};
use super::rules::GameRules;
use super::world::World;
use crate::Vec3;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{TraceResult, WORLD_ENTITY};
use std::any::Any;

const SIZE: f64 = 100.0;
const LIFETIME: f64 = 1.2;
const ZAP_TARGETS: usize = 2;
const ZAP_DAMAGE: f64 = 15.0;
const THINK: f64 = 0.1;
const ZAP_INTERVAL: f64 = 0.15;
const OWNER_ZAP_RANGE: f64 = 80.0;
const TF_DMG_CUSTOM_PLASMA: i32 = 46;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Orb {
    pub state: ProjectileState,
    pub(super) launcher: Launcher,
    next_zap_time: f64,
    next_think_time: f64,
    exploded: bool,
}

fn particle(w: &mut World, system: &str, pos: Vec3, entity: Option<i32>) {
    w.emit_effect(EffectEvent {
        kind: EffectKind::Particle,
        system: Some(system.into()),
        pos,
        entity,
        ..Default::default()
    });
}

fn hit_system(team: i32) -> &'static str {
    if team == TF_TEAM_BLUE { "dxhr_lightningball_hit_blue" } else { "dxhr_lightningball_hit_red" }
}

impl Orb {
    pub(super) fn new(state: ProjectileState, launcher: Launcher) -> Self {
        Self {
            state: ProjectileState { kind: super::projectiles_energy::KIND_ENERGY_BALL, ..state },
            launcher,
            next_zap_time: -1.0,
            ..Default::default()
        }
    }

    /// CheckForPlayers: zap up to `count` enemies near it, and the owner who stands too close.
    fn check_players(&mut self, w: &mut World, rules: &mut GameRules, id: i32, count: usize) {
        let Some((origin, owner)) = w.entity(id).map(|e| (e.origin, e.owner)) else { return };
        if w.tf_player(owner).is_none() {
            return;
        }
        let Some(owner_team) = w.entity(owner).map(|e| e.team) else { return };
        let mut near = Vec::new();
        for i in 1..=MAX_PLAYERS as i32 {
            let Some(e) = w.entity(i) else { continue };
            if w.tf_player(i).is_none() || !w.is_alive(i) || e.team == owner_team || e.team <= 1 {
                continue;
            }
            let d = Vec3::new(e.origin.x - origin.x, e.origin.y - origin.y, e.origin.z + e.maxs.z * 0.5 - origin.z);
            if d.x * d.x + d.y * d.y + d.z * d.z > SIZE * SIZE {
                continue;
            }
            near.push(i);
        }
        for i in (1..near.len()).rev() {
            let j = w.random.random_int(0, i as i32) as usize;
            near.swap(i, j);
        }
        let mut hits = 0;
        for p in near {
            if hits >= count {
                break;
            }
            if w.tf_player(p).is_none_or(|p| p.cond.has(tf_cond::PHASE) || p.cond.invulnerable()) {
                continue;
            }
            let Some(at) = w.entity(p).map(|e| e.origin) else { continue };
            let mut tr = TraceResult::default();
            w.trace_line_world_only(origin, at, MASK_SOLID, &mut tr);
            if tr.fraction < 1.0 {
                continue;
            }
            self.zap(w, rules, id, owner, p);
            hits += 1;
        }
        if hits > 0 {
            w.emit_sound(SoundEvent { name: "TFPlayer.MedicChargedDeath".into(), entity: id, ..Default::default() });
            if let Some(o) = w.entity(owner).map(|e| e.origin) {
                let d = o - origin;
                if d.x * d.x + d.y * d.y + d.z * d.z < OWNER_ZAP_RANGE * OWNER_ZAP_RANGE {
                    self.zap(w, rules, id, owner, owner);
                }
            }
        }
        self.next_zap_time = w.curtime + ZAP_INTERVAL;
    }

    fn zap(&mut self, w: &mut World, rules: &mut GameRules, id: i32, owner: i32, victim: i32) {
        let Some((origin, team)) = w.entity(id).map(|e| (e.origin, e.team)) else { return };
        let info = DamageInfo {
            attacker: owner,
            inflictor: id,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: self.state.kill_icon.clone(),
            damage: ZAP_DAMAGE,
            damage_type: DMG_SHOCK,
            custom_kill: TF_DMG_CUSTOM_PLASMA,
            position: origin,
            ..Default::default()
        };
        particle(w, hit_system(team), origin, Some(victim));
        w.apply_damage(rules, victim, &info);
    }

    /// Enemy projectiles near it are destroyed. (The TypeScript's orbs cannot destroy one another: an orb is
    /// not destroyable.)
    fn check_projectiles(&mut self, w: &mut World, id: i32) {
        let Some((origin, team, owner)) = w.entity(id).map(|e| (e.origin, e.team, e.owner)) else { return };
        for other in w.ids() {
            if other == id {
                continue;
            }
            let Some(e) = w.entity(other) else { continue };
            if e.removed || e.team == team || !projectiles::is_destroyable(w, other) {
                continue;
            }
            let at = e.origin;
            let d = at - origin;
            if d.x * d.x + d.y * d.y + d.z * d.z > SIZE * SIZE {
                continue;
            }
            let mut tr = TraceResult::default();
            w.trace_line_world_only(origin, at, MASK_SOLID, &mut tr);
            if tr.fraction < 1.0 {
                continue;
            }
            particle(w, hit_system(team), at, None);
            w.emit_sound(SoundEvent {
                name: "Weapon_Upgrade.ExplosiveHeadshot".into(),
                entity: id,
                ..Default::default()
            });
            particle(w, "mvm_soldier_shockwave", at, None);
            w.remove(other);
            if let Some(p) = w.tf_player_mut(owner) {
                p.stats.bonus_points += 2.0;
            }
        }
    }

    fn explode_and_remove(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        if self.exploded {
            return;
        }
        self.exploded = true;
        let Some((origin, team)) = w.entity(id).map(|e| (e.origin, e.team)) else { return };
        let system =
            if team == TF_TEAM_BLUE { "drg_cow_explosioncore_normal_blue" } else { "drg_cow_explosioncore_normal" };
        particle(w, system, origin, None);
        w.emit_sound(SoundEvent {
            name: "Halloween.spell_lightning_impact".into(),
            pos: Some(origin),
            ..Default::default()
        });
        self.check_players(w, rules, id, 16);
        w.remove(id);
    }
}

impl Class for Orb {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.model = String::new();
        core.mins = Vec3::ZERO;
        core.maxs = Vec3::ZERO;
        core.move_type = MOVETYPE_FLY;
        core.gravity = 0.0;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        let t = w.curtime;
        self.next_think_time = t;
        let Some(e) = w.entity_mut(id) else { return };
        e.skin = if e.team == TF_TEAM_BLUE { 1.0 } else { 0.0 };
        e.next_think = t;
    }

    /// Players pass through it; the world ends it.
    fn solid_mask(&self, _: &EntityCore) -> u32 {
        MASK_SOLID_BRUSHONLY
    }

    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let t = w.curtime;
        let Some(born) = w.entity(id).map(|e| e.spawn_time) else { return };
        if t - born >= LIFETIME {
            self.explode_and_remove(w, rules, id);
            return;
        }
        if t >= self.next_think_time {
            self.next_think_time = t + THINK;
            if t >= self.next_zap_time {
                self.check_players(w, rules, id, ZAP_TARGETS);
            }
            self.check_projectiles(w, id);
            if w.entity(id).is_none_or(|e| e.removed) {
                return;
            }
        }
        if let Some(e) = w.entity_mut(id) {
            e.next_think = t;
        }
    }

    fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(player) = other {
            self.state.enemy = player;
        }
    }

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if other != WORLD_ENTITY && w.tf_player(other).is_some() {
            return;
        }
        if self.state.impact.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        self.explode_and_remove(w, rules, id);
    }

    fn resolve_fly_collision(&mut self, w: &mut World, rules: &mut GameRules, id: i32, _: &TraceResult, _: f64) {
        self.explode_and_remove(w, rules, id);
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}
