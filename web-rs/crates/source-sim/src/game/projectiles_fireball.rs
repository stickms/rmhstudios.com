//! `sim/projectiles/fireball.ts`: the Dragon's Fury's fireball.

use super::conditions::tf_cond;
use super::damage_info::*;
use super::entity::*;
use super::physics::ProjectileState;
use super::projectiles::Launcher;
use super::projectiles_energy::swept_hit;
use super::rules::GameRules;
use super::v::vector_angles;
use super::weapons::Kind;
use super::world::World;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{Recipients, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::TraceResult;
use source_formats::math::js as math;
use std::any::Any;

pub const KIND_FIREBALL: i32 = 12;

const DISTANCE: f64 = 500.0;
const SPEED: f64 = 3000.0;
const DAMAGE: f64 = 25.0;
const BURN_DURATION: f64 = 2.0;
const RADIUS: f64 = 22.5;
const BURNING_BONUS: f64 = 3.0;
const MAX_LIFETIME: f64 = 0.5;
const TF_DMG_CUSTOM_IGNITE: i32 = 78;
const TF_DMG_CUSTOM_BONUS_BURNING: i32 = 79;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Fireball {
    pub state: ProjectileState,
    pub(super) launcher: Launcher,
    spawn_origin: Vec3,
    /// Players and buildings burned, Snipers lit.
    hit: Vec<i32>,
    fizzling: bool,
    stopped: bool,
    refunded: bool,
    impact_sound_played: bool,
    last: Vec3,
}

impl Fireball {
    pub(super) fn new(state: ProjectileState, launcher: Launcher) -> Self {
        Self { state: ProjectileState { kind: KIND_FIREBALL, ..state }, launcher, ..Default::default() }
    }

    fn stop_and_fizzle(&mut self, w: &mut World, id: i32) {
        if self.fizzling {
            return;
        }
        self.fizzling = true;
        self.stopped = true;
        let t = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.velocity = Vec3::ZERO;
            e.move_type = MOVETYPE_NONE;
            e.next_think = t + 0.1;
        }
    }

    /// The burn swept over the last move.
    fn sweep(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let Some((origin, owner)) = w.entity(id).map(|e| (e.origin, e.owner)) else { return };
        let (from, delta) = (self.last, origin - self.last);
        self.last = origin;
        for other in w.ids() {
            if w.entity(id).is_none_or(|e| e.removed) {
                return;
            }
            let Some(e) = w.entity(other) else { continue };
            if other == owner || e.removed || e.take_damage == DAMAGE_NO {
                continue;
            }
            let combat = if w.tf_player(other).is_some() { w.is_alive(other) } else { w.is_base_object(other) };
            if !combat || self.hit.contains(&other) || swept_hit(from, delta, e, RADIUS).is_none() {
                continue;
            }
            self.burn(w, rules, id, other);
        }
    }

    fn burn(&mut self, w: &mut World, rules: &mut GameRules, id: i32, target: i32) {
        let Some((origin, velocity, owner)) = w.entity(id).map(|e| (e.origin, e.velocity, e.owner)) else { return };
        let Some(owner_team) = w.entity(owner).map(|e| e.team) else { return };
        let Some((team, at)) = w.entity(target).map(|e| (e.team, e.origin)) else { return };
        let player = w.tf_player(target).is_some();
        if team == owner_team {
            // A Sniper's drawn arrow catches fire.
            if w.tf_player(target).is_some_and(|p| p.player_class == TF_CLASS_SNIPER) {
                self.hit.push(target);
                super::weapons::bow::light_teammate_arrow(w, target);
            }
            return;
        }
        self.hit.push(target);
        let mut tr = TraceResult::default();
        w.trace_line_world_only(origin, at, MASK_SOLID_BRUSHONLY, &mut tr);
        if tr.fraction < 1.0 {
            return;
        }
        let mut info = DamageInfo {
            attacker: owner,
            inflictor: id,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: self.state.kill_icon.clone(),
            damage_type: DMG_IGNITE
                | DMG_USEDISTANCEMOD
                | DMG_NOCLOSEDISTANCEMOD
                | if self.state.crit_type == 2 { DMG_CRITICAL } else { 0 },
            crit_type: if self.state.crit_type == 2 { 2 } else { 0 },
            afterburn: BURN_DURATION,
            position: origin,
            ..Default::default()
        };
        let bonus;
        if player {
            let Some(p) = w.tf_player(target) else { return };
            if p.cond.has(tf_cond::PHASE) || p.cond.invulnerable() {
                return;
            }
            // Would the centre strike the box within the next 1.5 frames?
            let dt = TICK_INTERVAL * 1.5;
            let ahead = Vec3::new(velocity.x * dt, velocity.y * dt, velocity.z * dt);
            let pyro = p.player_class == TF_CLASS_PYRO;
            let burning = p.cond.has(tf_cond::BURNING);
            let strikes = w.entity(target).is_some_and(|e| swept_hit(origin, ahead, e, 0.0).is_some());
            bonus = burning && strikes;
            info.damage = self.state.damage * if bonus { BURNING_BONUS } else { 1.0 };
            info.custom_kill = if bonus { TF_DMG_CUSTOM_BONUS_BURNING } else { TF_DMG_CUSTOM_IGNITE };
            if pyro && let Some(p) = w.tf_player_mut(target) {
                p.cond.add(tf_cond::BURNING_PYRO, BURN_DURATION * 0.5, owner);
            }
        } else {
            bonus = true;
            info.damage = self.state.damage * BURNING_BONUS;
            info.custom_kill = TF_DMG_CUSTOM_BONUS_BURNING;
        }
        if !self.refunded {
            self.refunded = true;
            // The launcher repressurises faster.
            if let Some(p) = w.tf_player_mut(self.launcher.owner)
                && let Some(x) = &mut p.weapons[self.launcher.slot]
                && x.kind == Kind::DragonsFury
                && x.tf.pressure < 100.0
            {
                x.tf.recharge_scale = super::weapons::dragons_fury::HIT_RECHARGE_BOOST;
            }
        }
        w.apply_damage(rules, target, &info);
        if bonus && !self.impact_sound_played {
            self.impact_sound_played = true;
            let one = |name: &str, entity: i32, to: Option<i32>| SoundEvent {
                name: name.into(),
                entity,
                recipients: Recipients { to, ..Default::default() },
                ..Default::default()
            };
            w.emit_sound(one("Weapon_DragonsFury.BonusDamage", target, None));
            if player {
                w.emit_sound(one("Weapon_DragonsFury.BonusDamagePain", target, Some(target)));
            }
            w.emit_sound(one("Weapon_DragonsFury.BonusDamageHit", owner, Some(owner)));
        }
    }
}

impl Class for Fireball {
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
        self.state.damage = self.launcher.hook(w, "mult_dmg", DAMAGE);
        let Some(e) = w.entity_mut(id) else { return };
        let v = e.velocity;
        let len = match math::hypot(&[v.x, v.y, v.z]) {
            0.0 => 1.0,
            l => l,
        };
        e.velocity = Vec3::new(v.x / len * SPEED, v.y / len * SPEED, v.z / len * SPEED);
        e.angles = vector_angles(e.velocity);
        self.spawn_origin = e.origin;
        self.last = e.origin;
        e.next_think = t;
    }

    /// The world only: players and buildings are the swept burn test's.
    fn solid_mask(&self, _: &EntityCore) -> u32 {
        MASK_SOLID_BRUSHONLY
    }

    /// The range, the lifetime and the burn sweep.
    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        if self.stopped {
            w.remove(id);
            return;
        }
        self.sweep(w, rules, id);
        let t = w.curtime;
        let Some(e) = w.entity(id) else { return };
        if e.removed {
            return;
        }
        let (origin, velocity, born) = (e.origin, e.velocity, e.spawn_time);
        if t - born >= MAX_LIFETIME {
            w.remove(id);
            return;
        }
        if !self.fizzling && w.point_contents(origin) & MASK_WATER != 0 {
            self.stop_and_fizzle(w, id);
        }
        let mut velocity = velocity;
        if !self.fizzling {
            let d = origin - self.spawn_origin;
            let dist = math::hypot(&[d.x, d.y, d.z]);
            let dt = TICK_INTERVAL;
            let n = Vec3::new(
                origin.x + velocity.x * dt - self.spawn_origin.x,
                origin.y + velocity.y * dt - self.spawn_origin.y,
                origin.z + velocity.z * dt - self.spawn_origin.z,
            );
            if n.x * n.x + n.y * n.y + n.z * n.z > DISTANCE * DISTANCE {
                let to_go = DISTANCE - dist;
                if to_go.abs() <= 1.0 {
                    self.fizzling = true;
                    velocity = Vec3::ZERO;
                } else {
                    let len = match math::hypot(&[velocity.x, velocity.y, velocity.z]) {
                        0.0 => 1.0,
                        l => l,
                    };
                    let s = to_go / dt / len;
                    velocity = Vec3::new(velocity.x * s, velocity.y * s, velocity.z * s);
                }
            }
        }
        // Stopped by the water, it waits for its removal.
        if !self.stopped
            && let Some(e) = w.entity_mut(id)
        {
            e.velocity = velocity;
            e.next_think = t;
        }
    }

    fn touch(&mut self, w: &mut World, _: &mut GameRules, id: i32, other: i32) {
        if self.state.impact.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        if w.tf_player(other).is_some() || w.is_base_object(other) {
            return;
        }
        self.stop_and_fizzle(w, id);
    }

    fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(player) = other {
            self.state.enemy = player;
        }
    }

    fn resolve_fly_collision(&mut self, w: &mut World, _: &mut GameRules, id: i32, _: &TraceResult, _: f64) {
        self.stop_and_fizzle(w, id);
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}
