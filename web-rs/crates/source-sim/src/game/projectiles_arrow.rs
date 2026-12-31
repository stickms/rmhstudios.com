//! `sim/projectiles/arrow.ts`: the Huntsman's arrows, the Crusader's Crossbow's bolts and the Rescue Ranger's
//! repair claws.

use super::conditions::tf_cond;
use super::damage_info::*;
use super::entity::*;
use super::hitboxes::{hitbox_set, trace_hitbox_set};
use super::items::attributes::hook_int;
use super::physics::ProjectileState;
use super::projectiles::Launcher;
use super::rules::GameRules;
use super::v::{js, remap_clamped, vector_angles};
use super::world::World;
use crate::Vec3;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, Recipients, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use source_formats::math::js as math;
use std::any::Any;

pub const KIND_ARROW: i32 = 5;

/// ProjectileType_t values an arrow can be.
pub const HEALING_BOLT: i32 = 11;
pub const BUILDING_REPAIR_BOLT: i32 = 18;
pub const FESTIVE_ARROW: i32 = 19;
pub const FESTIVE_HEALING_BOLT: i32 = 23;

/// Alive this long, it is removed on its next touch.
const ARROW_MAX_LIFE: f64 = 10.0;
const ARROW_FADE_TIME: f64 = 3.0;
const TF_WEAPON_SHOTGUN_BUILDING_RESCUE: i32 = 90;
const TF_DMG_CUSTOM_FLYINGBURN: i32 = 18;

/// What FireArrow sets beyond the launch.
#[derive(Clone, Copy, Debug, Default)]
pub struct ArrowExtra {
    pub arrow_type: i32,
    pub gravity: f64,
    pub penetrate: bool,
    pub alight: bool,
    pub damage_type: u32,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Arrow {
    pub state: ProjectileState,
    pub(super) launcher: Launcher,
    pub arrow_type: i32,
    pub alight: bool,
    pub penetrate: bool,
    /// The launcher's damage bits.
    pub(super) damage_type: u32,
    gravity: f64,
    init_time: f64,
    /// Stopped in a target, waiting to fade.
    struck_enemy: bool,
    hit_entities: Vec<i32>,
    /// The player credited.
    pub(super) scorer: i32,
    fading: bool,
}

impl Arrow {
    pub(super) fn new(state: ProjectileState, launcher: Launcher, x: ArrowExtra) -> Self {
        Self {
            state: ProjectileState { kind: KIND_ARROW, ..state },
            launcher,
            arrow_type: x.arrow_type,
            alight: x.alight,
            penetrate: x.penetrate,
            damage_type: x.damage_type,
            gravity: x.gravity,
            ..Default::default()
        }
    }

    fn healing(&self) -> bool {
        self.arrow_type == HEALING_BOLT || self.arrow_type == FESTIVE_HEALING_BOLT
    }

    /// IsDeflectable.
    pub(super) fn deflectable(&self, core: &EntityCore) -> bool {
        core.move_type != MOVETYPE_NONE && !self.healing()
    }

    pub(super) fn deflected_by(&mut self, w: &mut World, id: i32, by: i32) {
        self.scorer = by;
        self.hit_entities = vec![by];
        let skin = self.skin(w, id);
        if let Some(e) = w.entity_mut(id) {
            e.skin = skin;
        }
    }

    /// A disguised Spy's arrows wear the disguise.
    fn skin(&self, w: &World, id: i32) -> f64 {
        let Some(e) = w.entity(id) else { return 0.0 };
        let mut team = e.team;
        if let Some(p) = w.tf_player(e.owner)
            && p.player_class == TF_CLASS_SPY
            && p.cond.has(tf_cond::DISGUISED)
        {
            team = p.disguise_team;
        }
        if team == TF_TEAM_BLUE { 1.0 } else { 0.0 }
    }

    /// A healing bolt grows 50 % to 100 % over its first 0.6 s.
    fn current_damage(&self, now: f64) -> f64 {
        if self.healing() {
            return self.state.damage * remap_clamped(now - self.init_time, 0.0, 0.6, 0.5, 1.0);
        }
        self.state.damage
    }

    fn strike(&mut self, w: &mut World, rules: &mut GameRules, id: i32, victim: i32, group: i32) -> bool {
        let Some((team, owner, origin, velocity)) = w.entity(id).map(|e| (e.team, e.owner, e.origin, e.velocity))
        else {
            return true;
        };
        let Some(vteam) = w.entity(victim).map(|e| e.team) else { return true };
        let Some(v) = w.tf_player(victim) else { return true };
        if victim != owner && v.cond.invulnerable() && vteam != team {
            return false;
        }
        let mut apply = true;
        if self.penetrate {
            if self.hit_entities.contains(&victim) {
                apply = false;
            } else {
                self.hit_entities.push(victim);
            }
        }
        let attacker = if w.entity(self.scorer).is_some() { self.scorer } else { owner };
        if w.entity(attacker).is_none() {
            return true;
        }
        if vteam != team {
            if apply {
                let mut ty = self.damage_type;
                let mut custom = 0;
                if self.alight {
                    ty |= DMG_IGNITE;
                    custom = TF_DMG_CUSTOM_FLYINGBURN;
                }
                let can_headshot = self.arrow_type != BUILDING_REPAIR_BOLT && !self.healing();
                if group == HITGROUP_HEAD && can_headshot {
                    ty |= DMG_CRITICAL;
                    custom = TF_DMG_CUSTOM_HEADSHOT;
                }
                if self.state.crit_type == 2 {
                    ty |= DMG_CRITICAL;
                }
                let info = DamageInfo {
                    attacker,
                    inflictor: id,
                    weapon_id: self.state.weapon_id,
                    weapon_def_index: self.state.launcher_def_index,
                    kill_icon: self.state.kill_icon.clone(),
                    damage: self.current_damage(w.curtime),
                    damage_type: ty,
                    crit_type: if ty & DMG_CRITICAL != 0 { 2 } else { 0 },
                    custom_kill: custom,
                    hit_group: group,
                    position: origin,
                    force: velocity,
                    afterburn: if self.alight { 7.5 } else { 0.0 },
                    ..Default::default()
                };
                w.apply_damage(rules, victim, &info);
                self.impact_sound(w, id, "Weapon_Arrow.ImpactFlesh", Some(attacker));
            }
        } else if apply {
            self.impact_team_player(w, id, victim);
        }
        if !self.penetrate {
            // Stick in the target.
            if w.is_alive(victim) {
                w.set_parent(id, Some(victim));
            }
            let pos = w.entity(id).map_or(origin, |e| e.origin);
            w.emit_effect(EffectEvent {
                kind: EffectKind::Particle,
                system: Some("arrow_impact".into()),
                pos,
                entity: Some(victim),
                value: Some(f64::from(self.arrow_type)),
                ..Default::default()
            });
            self.fade_out(w, id, ARROW_FADE_TIME);
        }
        true
    }

    /// A healing bolt heals twice its damage.
    fn impact_team_player(&mut self, w: &mut World, id: i32, other: i32) {
        if !self.healing() {
            return;
        }
        let Some(owner) = w.entity(id).map(|e| e.owner) else { return };
        if w.tf_player(owner).is_none() {
            return;
        }
        let Some(p) = w.tf_player(other) else { return };
        let active = p.active_weapon();
        if active.is_some_and(|x| hook_int(p.hook_weapon(x, true, "weapon_blocks_healing", 0.0)) != 0.0) {
            return;
        }
        let mut health = self.current_damage(w.curtime) * 2.0;
        health = p.hook_player("mult_healing_from_medics", health);
        if let Some(x) = active {
            health = p.hook_weapon(x, false, "mult_health_fromhealers_penalty_active", health);
        }
        let healed = w.take_health(other, health, false);
        if healed <= 0.0 {
            return;
        }
        self.impact_sound(w, id, "Weapon_Arrow.ImpactFleshCrossbowHeal", Some(owner));
        if let Some(p) = w.tf_player_mut(owner) {
            p.stats.healing += healed;
        }
        if let Some(p) = w.tf_player_mut(other) {
            p.cond.add(tf_cond::HEALTH_OVERHEALED, 1.2, NO_ENTITY);
        }
    }

    /// A repair claw mends a friendly building.
    fn building_healing(&mut self, w: &mut World, id: i32, other: i32) {
        let Some((team, origin)) = w.entity(id).map(|e| (e.team, e.origin)) else { return };
        let scorer = self.scorer;
        let Some(p) = w.tf_player(scorer) else { return };
        if w.entity(other).is_none_or(|e| e.team != team) {
            return;
        }
        let mut amount = hook_int(p.hook_player("arrow_heals_buildings", 0.0));
        if amount == 0.0 {
            return;
        }
        let Some(b) = w.building(other) else { return };
        if b.o.sapped || b.o.plasma_disabled || b.o.building || b.o.placing {
            return;
        }
        // A wrangled (shielded) building takes a third of it.
        if super::buildings::shield_level(w, other) == 1 {
            amount = (amount * 0.33).trunc();
        }
        if super::buildings::arrow_repair(w, other, scorer, amount) > 0.0 {
            let system = if team == TF_TEAM_BLUE { "repair_claw_heal_blue" } else { "repair_claw_heal_red" };
            w.emit_effect(EffectEvent {
                kind: EffectKind::Particle,
                system: Some(system.into()),
                pos: origin,
                ..Default::default()
            });
        }
    }

    /// The sky removes it, the world keeps it 3 s.
    fn skybox_impact(&mut self, w: &mut World, id: i32, other: i32, tr: &TraceResult) {
        if tr.surface_flags & SURF_SKY != 0 {
            self.fade_out(w, id, ARROW_FADE_TIME);
            if let Some(e) = w.entity_mut(id) {
                e.effects |= EF_NODRAW;
            }
            return;
        }
        if other != WORLD_ENTITY && w.entity(other).is_some_and(|e| e.bsp_model <= 0) {
            self.break_arrow(w, id);
            return;
        }
        w.emit_effect(EffectEvent {
            kind: EffectKind::Impact,
            system: Some("TFBoltImpact".into()),
            pos: tr.end_pos,
            normal: Some(tr.plane.normal),
            material: tr.surface_name.as_ref().map(|s| s.to_string()),
            value: Some(f64::from(self.arrow_type)),
            ..Default::default()
        });
        self.fade_out(w, id, ARROW_FADE_TIME);
        let m = tr.surface_name.as_deref().unwrap_or("").to_lowercase();
        let has = |words: &[&str]| words.iter().any(|x| m.contains(x));
        let sound = if has(&["wood"]) {
            "Weapon_Arrow.ImpactWood"
        } else if has(&["concrete", "rock", "brick", "tile", "plaster", "dirt", "gravel", "sand"]) {
            "Weapon_Arrow.ImpactConcrete"
        } else {
            "Weapon_Arrow.ImpactMetal"
        };
        self.impact_sound(w, id, sound, None);
    }

    /// Louder for the shooter.
    fn impact_sound(&self, w: &mut World, id: i32, name: &str, attacker: Option<i32>) {
        let Some(pos) = w.entity(id).map(|e| e.origin) else { return };
        let recipients = Recipients { not_to: attacker, ..Default::default() };
        w.emit_sound(SoundEvent { name: name.into(), pos: Some(pos), recipients, ..Default::default() });
        if let Some(a) = attacker {
            let recipients = Recipients { to: Some(a), ..Default::default() };
            w.emit_sound(SoundEvent { name: name.into(), entity: a, recipients, ..Default::default() });
        }
    }

    fn break_arrow(&mut self, w: &mut World, id: i32) {
        let Some((pos, model)) = w.entity(id).map(|e| (e.origin, e.model.clone())) else { return };
        w.emit_effect(EffectEvent {
            kind: EffectKind::Gibs,
            pos,
            entity: Some(id),
            system: Some(model),
            ..Default::default()
        });
        self.fade_out(w, id, ARROW_FADE_TIME);
        if let Some(e) = w.entity_mut(id) {
            e.effects |= EF_NODRAW;
        }
    }

    /// Stop, stop colliding, remove after `time`.
    fn fade_out(&mut self, w: &mut World, id: i32, time: f64) {
        self.fading = true;
        let t = w.curtime;
        if let Some(e) = w.entity_mut(id) {
            e.move_type = MOVETYPE_NONE;
            e.velocity = Vec3::ZERO;
            e.solid_flags |= FSOLID_NOT_SOLID;
            e.next_think = t + time;
        }
    }
}

/// The hitbox nearest the arrow's point a little ahead of the impact.
fn nearest_group(origin: Vec3, yaw: f64, class: i32, ducked: bool, arrow: Vec3, velocity: Vec3) -> i32 {
    let speed = match math::hypot(&[velocity.x, velocity.y, velocity.z]) {
        0.0 => 1.0,
        s => s,
    };
    let probe = Vec3::new(
        arrow.x + (velocity.x / speed) * 16.0,
        arrow.y + (velocity.y / speed) * 16.0,
        arrow.z + (velocity.z / speed) * 16.0,
    );
    let rad = (yaw * std::f64::consts::PI) / 180.0;
    let (c, s) = (js::cos(rad), js::sin(rad));
    let (mut best, mut group) = (f64::INFINITY, 0);
    for b in hitbox_set(class, ducked) {
        let cx = origin.x + b.center[0] * c - b.center[1] * s;
        let cy = origin.y + b.center[0] * s + b.center[1] * c;
        let cz = origin.z + b.center[2];
        let d = (cx - probe.x) * (cx - probe.x) + (cy - probe.y) * (cy - probe.y) + (cz - probe.z) * (cz - probe.z);
        if d < best {
            best = d;
            group = b.group;
        }
    }
    group
}

impl Class for Arrow {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.mins = Vec3::new(-1.0, -1.0, -1.0);
        core.maxs = Vec3::new(1.0, 1.0, 1.0);
        core.collision_group = collision_group::TF_ROCKET_BUT_NOT_WITH_OTHER_ROCKETS;
        core.model = "models/weapons/w_models/w_arrow.mdl".into();
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        if let Some(e) = w.entity_mut(id) {
            e.gravity = self.gravity;
        }
        self.state.spawn(w, rules, id);
        let t = w.curtime;
        self.init_time = t;
        let Some(owner) = w.entity(id).map(|e| e.owner) else { return };
        self.scorer = owner;
        self.hit_entities = vec![owner];
        let skin = self.skin(w, id);
        let Some(e) = w.entity_mut(id) else { return };
        e.angles = vector_angles(e.velocity);
        e.skin = skin;
        match self.arrow_type {
            BUILDING_REPAIR_BOLT => {
                e.model = "models/weapons/w_models/w_repair_claw.mdl".into();
                self.state.weapon_id = TF_WEAPON_SHOTGUN_BUILDING_RESCUE;
            }
            HEALING_BOLT => {
                e.model = "models/weapons/w_models/w_syringe_proj.mdl".into();
                e.model_scale = 3.0;
            }
            FESTIVE_HEALING_BOLT => {
                e.model = "models/weapons/c_models/c_crusaders_crossbow/c_crusaders_crossbow_xmas_proj.mdl".into();
                e.model_scale = 3.0;
            }
            FESTIVE_ARROW => e.model = "models/weapons/w_models/w_arrow_xmas.mdl".into(),
            _ => {}
        }
        e.next_think = t;
    }

    fn think(&mut self, w: &mut World, _: &mut GameRules, id: i32) {
        if self.fading {
            w.remove(id);
            return;
        }
        let t = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if e.move_type == MOVETYPE_NONE {
            return;
        }
        e.angles = vector_angles(e.velocity);
        e.next_think = t;
    }

    fn solid_mask(&self, core: &EntityCore) -> u32 {
        self.state.solid_mask(core.team)
    }

    fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
        self.state.impact = tr.clone();
        if let Some(player) = other {
            self.state.enemy = player;
        }
    }

    fn resolve_fly_collision(&mut self, _: &mut World, _: &mut GameRules, _: i32, _: &TraceResult, _: f64) {}

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        let tr = self.state.impact.clone();
        let Some((team, origin, velocity, move_type)) =
            w.entity(id).map(|e| (e.team, e.origin, e.velocity, e.move_type))
        else {
            return;
        };
        if w.curtime - self.init_time >= ARROW_MAX_LIFE {
            w.remove(id);
            return;
        }
        if self.struck_enemy || move_type == MOVETYPE_NONE {
            return;
        }
        let Some(o) = w.entity(other) else { return };
        if other != WORLD_ENTITY && o.is_trigger() {
            return;
        }
        let other_team = o.team;
        let object = w.is_base_object(other);
        if other == WORLD_ENTITY || (w.tf_player(other).is_none() && !object) {
            self.skybox_impact(w, id, other, &tr);
            return;
        }
        if object {
            if other_team == team {
                self.building_healing(w, id, other);
            }
            self.break_arrow(w, id);
            return;
        }
        let Some(at) = w.entity(other).map(|e| e.origin) else { return };
        let Some(p) = w.tf_player(other) else { return };
        let (yaw, class, ducked) = (p.eye_angles.y, p.player_class, p.mv.ducked);
        // The hitbox the flight runs into, else the one nearest the impact.
        let dt = TICK_INTERVAL;
        let start = Vec3::new(origin.x - velocity.x * dt, origin.y - velocity.y * dt, origin.z - velocity.z * dt);
        let end = Vec3::new(
            origin.x + velocity.x * dt * 2.0,
            origin.y + velocity.y * dt * 2.0,
            origin.z + velocity.z * dt * 2.0,
        );
        let hit =
            (other_team != team).then(|| trace_hitbox_set(at, yaw, hitbox_set(class, ducked), start, end)).flatten();
        let group = match hit {
            Some(h) => h.group,
            None => nearest_group(at, yaw, class, ducked, origin, velocity),
        };
        if !self.strike(w, rules, id, other, group) {
            self.break_arrow(w, id);
        }
        if !self.penetrate {
            self.struck_enemy = true;
        }
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}
