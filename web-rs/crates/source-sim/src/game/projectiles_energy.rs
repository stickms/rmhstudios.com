//! `sim/projectiles/energy.ts`: the rings of the Righteous Bison and the Pomson, and the Cow Mangler's ball.

use super::damage_info::*;
use super::data::radius_damage as radii;
use super::entity::*;
use super::items::attributes::hook_int;
use super::physics::ProjectileState;
use super::projectiles::{Explosion, Launcher, explode_projectile};
use super::rules::GameRules;
use super::v::vector_angles;
use super::world::World;
use crate::Vec3;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use source_formats::math::js as math;
use std::any::Any;

pub const KIND_ENERGY_BALL: i32 = 10;
pub const KIND_ENERGY_RING: i32 = 11;

const MODEL: &str = "models/weapons/w_models/w_drg_ball.mdl";
const RING_DAMAGE: f64 = 60.0;
const BISON_DAMAGE: f64 = 20.0;
const BISON_TICK_TIME: f64 = 0.025;
/// The players are swept with this half-width.
const RING_HALF: f64 = 2.0;
const CHARGED_SELF_RADIUS_SCALE: f64 = 1.33;
const TF_DMG_CUSTOM_PLASMA: i32 = 46;

macro_rules! energy {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
        fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
            self.state.impact = tr.clone();
            if let Some(player) = other {
                self.state.enemy = player;
            }
        }
        fn net_schema(&self, _: &EntityCore) -> Option<u32> {
            Some(NET_PROJECTILE)
        }
        fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
            self.state.net_field(core, name)
        }
    };
}

fn team_skin(e: &mut EntityCore) {
    e.skin = if e.team == TF_TEAM_RED { 0.0 } else { 1.0 };
}

/// Segment a + t·d (t ∈ [0, 1]) against a box grown by `half`; the entry t.
pub(super) fn swept_hit(a: Vec3, d: Vec3, e: &EntityCore, half: f64) -> Option<f64> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let axes = [
        (a.x, d.x, e.origin.x + e.mins.x, e.origin.x + e.maxs.x),
        (a.y, d.y, e.origin.y + e.mins.y, e.origin.y + e.maxs.y),
        (a.z, d.z, e.origin.z + e.mins.z, e.origin.z + e.maxs.z),
    ];
    for (a, d, lo, hi) in axes {
        let (lo, hi) = (lo - half, hi + half);
        if d.abs() < 1e-9 {
            if a < lo || a > hi {
                return None;
            }
            continue;
        }
        let (mut ta, mut tb) = ((lo - a) / d, (hi - a) / d);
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
            return None;
        }
    }
    Some(t0)
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EnergyRing {
    pub state: ProjectileState,
    pub(super) launcher: Launcher,
    last_hit_time: f64,
    /// The Bison's: it passes through.
    penetrate: bool,
    last: Vec3,
}

impl EnergyRing {
    pub(super) fn new(state: ProjectileState, launcher: Launcher) -> Self {
        Self {
            state: ProjectileState { kind: KIND_ENERGY_RING, ..state },
            launcher,
            last_hit_time: -1.0,
            ..Default::default()
        }
    }

    /// ProjectileTouch against a player or a building.
    fn hit(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        let Some((team, owner, origin, velocity)) = w.entity(id).map(|e| (e.team, e.owner, e.origin, e.velocity))
        else {
            return;
        };
        let Some(other_team) = w.entity(other).map(|e| e.team) else { return };
        if self.penetrate && (other_team == team || w.curtime - self.last_hit_time < BISON_TICK_TIME) {
            return;
        }
        self.last_hit_time = w.curtime;
        if let Some(at) = w.entity(owner).map(|e| e.origin) {
            let script = self.launcher.script("tf_weapon_shotgun_primary");
            let len = match math::hypot(&[velocity.x, velocity.y, velocity.z]) {
                0.0 => 1.0,
                l => l,
            };
            let info = DamageInfo {
                attacker: owner,
                inflictor: id,
                weapon_id: self.state.weapon_id,
                weapon_def_index: self.state.launcher_def_index,
                kill_icon: self.state.kill_icon.clone(),
                damage: self.state.damage,
                damage_type: script.map_or(0, |s| s.damage_type)
                    | if self.state.crit_type == 2 { DMG_CRITICAL } else { 0 },
                crit_type: if self.state.crit_type == 2 { 2 } else { 0 },
                custom_kill: TF_DMG_CUSTOM_PLASMA,
                reported_position: at,
                position: origin,
                force: Vec3::new(velocity.x / len, velocity.y / len, velocity.z / len),
                ..Default::default()
            };
            w.apply_damage(rules, other, &info);
        }
        let flesh = w.tf_player(other).is_some();
        self.impact_effects(w, id, flesh);
        if !self.penetrate {
            w.remove(id);
        }
    }

    fn impact_effects(&self, w: &mut World, id: i32, flesh: bool) {
        let Some(pos) = w.entity(id).map(|e| e.origin) else { return };
        w.emit_effect(EffectEvent {
            kind: EffectKind::Particle,
            system: Some("drg_pomson_impact".into()),
            pos,
            ..Default::default()
        });
        // (The SDK's names are swapped.)
        let sound = match (self.penetrate, flesh) {
            (true, true) => "Weapon_Bison.ProjectileImpactWorld",
            (true, false) => "Weapon_Bison.ProjectileImpactFlesh",
            (false, true) => "Weapon_Pomson.ProjectileImpactWorld",
            (false, false) => "Weapon_Pomson.ProjectileImpactFlesh",
        };
        w.emit_sound(SoundEvent { name: sound.into(), pos: Some(pos), ..Default::default() });
    }
}

impl Class for EnergyRing {
    energy!();

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.model = MODEL.into();
        core.mins = Vec3::ZERO;
        core.maxs = Vec3::ZERO;
        core.gravity = 0.0;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        let t = w.curtime;
        let owner = w.entity(id).map_or(NO_ENTITY, |e| e.owner);
        self.penetrate =
            w.tf_player(owner).is_some_and(|p| hook_int(p.hook_player("energy_weapon_penetration", 0.0)) != 0.0);
        self.state.damage = if self.penetrate { BISON_DAMAGE } else { RING_DAMAGE };
        let Some(e) = w.entity_mut(id) else { return };
        team_skin(e);
        e.angles = vector_angles(e.velocity);
        self.last = e.origin;
        e.next_think = t;
    }

    /// Only the world stops a ring; combat entities are the swept test's.
    fn solid_mask(&self, _: &EntityCore) -> u32 {
        MASK_SOLID_BRUSHONLY
    }

    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let Some((origin, team, owner)) = w.entity(id).map(|e| (e.origin, e.team, e.owner)) else { return };
        let (from, delta) = (self.last, origin - self.last);
        self.last = origin;
        let mut best = None;
        let mut best_t = 2.0;
        for other in w.ids() {
            let Some(e) = w.entity(other) else { continue };
            if other == owner || e.removed || e.take_damage == DAMAGE_NO {
                continue;
            }
            let combat = if w.tf_player(other).is_some() { w.is_alive(other) } else { w.is_base_object(other) };
            if !combat || e.team <= 1 || (e.team == team && !self.penetrate) {
                continue;
            }
            if let Some(t) = swept_hit(from, delta, e, RING_HALF)
                && t < best_t
            {
                best_t = t;
                best = Some(other);
            }
        }
        if let Some(other) = best {
            self.hit(w, rules, id, other);
            if w.entity(id).is_none_or(|e| e.removed) {
                return;
            }
        }
        let t = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.next_think = t;
        }
    }

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.state.impact.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        if w.tf_player(other).is_some() || w.is_base_object(other) {
            self.hit(w, rules, id, other);
            return;
        }
        self.impact_effects(w, id, false);
        w.remove(id);
    }

    fn resolve_fly_collision(&mut self, w: &mut World, _: &mut GameRules, id: i32, _: &TraceResult, _: f64) {
        self.impact_effects(w, id, false);
        w.remove(id);
    }
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct EnergyBall {
    pub state: ProjectileState,
    pub(super) launcher: Launcher,
    charged: bool,
    afterburn: f64,
    pub(super) exploded: bool,
}

impl EnergyBall {
    pub(super) fn new(state: ProjectileState, launcher: Launcher, charged: bool, afterburn: f64) -> Self {
        Self {
            state: ProjectileState { kind: KIND_ENERGY_BALL, ..state },
            launcher,
            charged,
            afterburn,
            exploded: false,
        }
    }
}

impl Class for EnergyBall {
    energy!();

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.model = MODEL.into();
        core.mins = Vec3::ZERO;
        core.maxs = Vec3::ZERO;
        core.gravity = 0.0;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        if let Some(e) = w.entity_mut(id) {
            e.angles = vector_angles(e.velocity);
            team_skin(e);
        }
    }

    fn think(&mut self, w: &mut World, _: &mut GameRules, id: i32) {
        w.remove(id);
    }

    fn solid_mask(&self, core: &EntityCore) -> u32 {
        self.state.solid_mask(core.team)
    }

    fn resolve_fly_collision(&mut self, _: &mut World, _: &mut GameRules, _: i32, _: &TraceResult, _: f64) {}

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.exploded || w.entity(other).is_none_or(|o| other != WORLD_ENTITY && o.is_trigger()) {
            return;
        }
        let tr = self.state.impact.clone();
        if tr.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        self.exploded = true;
        self.state.enemy = if other == WORLD_ENTITY { NO_ENTITY } else { other };
        let Some((team, owner)) = w.entity(id).map(|e| (e.team, e.owner)) else { return };
        let red = team == TF_TEAM_RED;
        let system = match (self.charged, red) {
            (true, true) => "drg_cow_explosioncore_charged",
            (true, false) => "drg_cow_explosioncore_charged_blue",
            (false, true) => "drg_cow_explosioncore_normal",
            (false, false) => "drg_cow_explosioncore_normal_blue",
        };
        let base = self.launcher.script("tf_weapon_rocketlauncher");
        // The charged shot's mini-crit comes from its custom kill.
        if self.charged {
            self.state.crit_type = 0;
        }
        let script = base.map(|s| {
            let mut s = s.clone();
            s.explosion_effect = Some(system.into());
            s.explosion_player_effect = Some(system.into());
            s.explosion_water_effect = Some(system.into());
            s.explosion_sound = Some("Weapon_CowMangler.Explode".into());
            s
        });
        let blast = DMG_BLAST | DMG_HALF_FALLOFF | DMG_USEDISTANCEMOD;
        let damage_type = if self.charged {
            blast | DMG_IGNITE
        } else {
            blast | if self.state.crit_type == 2 { DMG_CRITICAL } else { 0 }
        };
        let radius = self.launcher.hook(w, "mult_explosion_radius", radii::ROCKET_RADIUS);
        let x = Explosion {
            attacker: owner,
            damage: self.state.damage,
            damage_type,
            custom_kill: if self.charged { TF_DMG_CUSTOM_PLASMA_CHARGED } else { TF_DMG_CUSTOM_PLASMA },
            radius,
            self_radius: radii::ROCKET_SELF_RADIUS * if self.charged { CHARGED_SELF_RADIUS_SCALE } else { 1.0 },
            self_base_damage: base.map_or(0.0, |s| s.primary.damage),
            script: script.as_ref(),
            reported: None,
        };
        explode_projectile(w, rules, id, &self.state, Some(&tr), Some(other), x);
        w.remove(id);
    }
}
