//! `sim/projectiles/{jar,flare}.ts`: thrown jars, the cleaver, the gas cloud and flares. Airblasting these is
//! not written.

use super::conditions::tf_cond;
use super::damage::{RadiusDamageInfo, radius_damage};
use super::damage_info::*;
use super::data::grenade_launcher;
use super::entity::*;
use super::items::effects;
use super::physics::ProjectileState;
use super::projectiles::Launcher;
use super::rules::GameRules;
use super::v::{js, vector_angles};
use super::weapons::weapon_script;
use super::world::{EntityFilter, World};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::any::Any;

pub const KIND_FLARE: i32 = 6;
pub const KIND_JAR: i32 = 7;
pub const KIND_CLEAVER: i32 = 8;

const JAR_EXPLODE_RADIUS: f64 = 200.0;
const JAR_EFFECT_DURATION: f64 = 10.0;
const CLEAVER_DAMAGE: f64 = 50.0;
const CLEAVER_BLEED_TIME: f64 = 5.0;
const CLEAVER_REMOVE_DELAY: f64 = 2.0;
const JAR_NEAR_WALL: f64 = 32.0;
const GAS_LIFETIME: f64 = 5.0;
const GAS_POINT_RADIUS: f64 = 25.0;
const GAS_FALLRATE: f64 = 5.0;
const GAS_MOVE_DISTANCE: f64 = 10.0;
const GAS_MAX_POINTS: usize = 20;
const FLARE_MODEL: &str = "models/weapons/w_models/w_flaregun_shell.mdl";
const FLARE_DET_RADIUS: f64 = 110.0;
const FLARE_RADIUS_FOR_FJS: f64 = 100.0;
const FLARE_IMPACT_TIME: f64 = 0.1;
const FLARE_GRAVITY: f64 = 0.3;
const FLARE_AFTERBURN: f64 = 7.5;
const DETONATE: i32 = 1;
const GRORDBORT: i32 = 2;
const SCORCHSHOT: i32 = 3;
const TF_DMG_CUSTOM_FLARE_EXPLOSION: i32 = 44;
const TF_DMG_CUSTOM_CLEAVER: i32 = 54;

macro_rules! projectile {
    () => {
        projectile!(without_mask);
        fn solid_mask(&self, core: &EntityCore) -> u32 {
            self.state.solid_mask(core.team)
        }
    };
    (without_mask) => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
        fn impact(&mut self, tr: &TraceResult, other: Option<i32>) {
            self.state.impact = tr.clone();
            if let Some(player) = other
                && self.state.enemy == NO_ENTITY
            {
                self.state.enemy = player;
            }
        }
        fn resolve_fly_collision(&mut self, _: &mut World, _: &mut GameRules, _: i32, _: &TraceResult, _: f64) {}
        fn net_schema(&self, _: &EntityCore) -> Option<u32> {
            Some(NET_PROJECTILE)
        }
        fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
            self.state.net_field(core, name)
        }
    };
}

fn team_skin(e: &mut EntityCore) {
    e.skin = if e.team == TF_TEAM_BLUE { 1.0 } else { 0.0 };
}

fn trace_between(w: &World, id: i32, start: Vec3, end: Vec3, half: f64, mask: u32) -> TraceResult {
    let filter = EntityFilter { pass: Some(id), ..Default::default() };
    let hit = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    let h = Vec3::new(half, half, half);
    w.trace_hull(start, end, Vec3::new(-half, -half, -half), h, mask, Some(&hit), &mut tr);
    tr
}

fn sound_at(w: &mut World, name: &str, pos: Vec3) {
    w.emit_sound(SoundEvent { name: name.into(), pos: Some(pos), ..Default::default() });
}

fn particle(w: &mut World, system: &str, pos: Vec3) {
    w.emit_effect(EffectEvent { kind: EffectKind::Particle, system: Some(system.into()), pos, ..Default::default() });
}

/// Stops where it is, thinking again in `delay`.
fn stop(w: &mut World, id: i32, delay: f64) {
    let t = w.curtime;
    if let Some(e) = w.entity_mut(id) {
        e.velocity = Vec3::ZERO;
        e.move_type = MOVETYPE_NONE;
        e.next_think = t + delay;
    }
}

fn box_in_sphere(w: &World, id: i32, c: Vec3, radius: f64) -> bool {
    let Some(e) = w.entity(id) else { return false };
    let (lo, hi) = (e.origin + e.mins, e.origin + e.maxs);
    let axis = |v: f64, lo: f64, hi: f64| {
        if v < lo {
            lo - v
        } else if v > hi {
            v - hi
        } else {
            0.0
        }
    };
    let d = [axis(c.x, lo.x, hi.x), axis(c.y, lo.y, hi.y), axis(c.z, lo.z, hi.z)];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= radius * radius
}

fn wet_immune(w: &World, id: i32) -> bool {
    w.tf_player(id).is_none_or(|p| {
        p.cond.invulnerable()
            || p.cond.has(tf_cond::PHASE)
            || super::items::attributes::hook_int(p.hook_player("wet_immunity", 0.0)) != 0.0
    })
}

/// Jarate and milk soak the enemies in the splash and put out burning friends.
fn splash(w: &mut World, attacker: Option<i32>, launcher: &Launcher, at: Vec3, team: i32, cond: usize) {
    for p in w.ids() {
        if w.tf_player(p).is_none() || !w.is_alive(p) || !box_in_sphere(w, p, at, JAR_EXPLODE_RADIUS) {
            continue;
        }
        let Some((origin, pteam)) = w.entity(p).map(|e| (e.origin, e.team)) else { continue };
        let mut tr = TraceResult::default();
        w.trace_line_world_only(at, origin, MASK_SHOT & !CONTENTS_HITBOX, &mut tr);
        if tr.fraction < 1.0 {
            continue;
        }
        if pteam != team {
            if wet_immune(w, p) {
                continue;
            }
            let by = attacker.unwrap_or(NO_ENTITY);
            let snare =
                attacker.and_then(|a| w.tf_player(a)).map_or(1.0, |a| a.hook_player("applies_snare_effect", 1.0));
            if let Some(x) = w.tf_player_mut(p) {
                x.cond.add(cond, JAR_EFFECT_DURATION, by);
                x.unlock.pee_attacker = by;
            }
            if snare != 1.0 {
                effects::stun_player(w, p, JAR_EFFECT_DURATION, snare, effects::TF_STUN_MOVEMENT, attacker);
            }
        } else if let Some(a) = attacker
            && w.tf_player(p).is_some_and(|x| x.cond.has(tf_cond::BURNING))
        {
            w.emit_sound(SoundEvent { name: "TFPlayer.FlameOut".into(), entity: p, ..Default::default() });
            if let Some(x) = w.tf_player_mut(p) {
                x.extinguish();
            }
            if a != p {
                if let Some(x) = w.tf_player_mut(a) {
                    x.stats.bonus_points += 10.0;
                }
                extinguish_cooldown(w, launcher);
            }
        }
    }
}

/// extinguish_reduces_cooldown: the jar comes back sooner.
fn extinguish_cooldown(w: &mut World, launcher: &Launcher) {
    let now = w.curtime;
    let Some(p) = w.tf_player(launcher.owner) else { return };
    let Some(x) = p.weapons.get(launcher.slot).and_then(Option::as_ref) else { return };
    let cooldown = 1.0 - p.hook_weapon(x, true, "extinguish_reduces_cooldown", 1.0);
    let ammo = x.stats.ammo_type;
    let base = if x.stats.classname == "tf_weapon_cleaver" { 5.1 } else { 20.1 };
    let time = p.hook_weapon(x, true, "effectbar_recharge_rate", base);
    let due = x.tf.effect_bar_regen_time;
    let progress = if p.ammo[ammo] < p.max_ammo[ammo] { (time - (due - now)) / time } else { 1.0 };
    if cooldown > 0.0
        && progress < cooldown
        && let Some(x) = w.tf_player_mut(launcher.owner).and_then(|p| p.weapons[launcher.slot].as_mut())
    {
        x.tf.effect_bar_regen_time -= time * cooldown;
    }
}

// ── Jars and the cleaver ────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Jar {
    pub state: ProjectileState,
    pub launcher: Launcher,
    pub(super) spin: Vec3,
    pub(super) exploded: bool,
}

impl Jar {
    fn explode(&mut self, w: &mut World, rules: &mut GameRules, id: i32, tr: Option<&TraceResult>) {
        if self.exploded {
            return;
        }
        self.exploded = true;
        if let Some(tr) = tr.filter(|t| t.fraction != 1.0)
            && let Some(e) = w.entity_mut(id)
        {
            e.origin = tr.end_pos + tr.plane.normal;
        }
        let Some(e) = w.entity(id) else { return };
        let (origin, team, owner, classname) = (e.origin, e.team, e.owner, e.classname.clone());
        let attacker = w.tf_player(owner).map(|_| owner);
        if classname == "tf_projectile_jar_gas" {
            let system = if team == TF_TEAM_BLUE { "gas_can_impact_blue" } else { "gas_can_impact_red" };
            particle(w, system, origin);
            sound_at(w, "Weapon_GasCan.Explode", origin);
            if let Some(a) = attacker {
                spawn_gas(w, rules, a, origin);
            }
        } else {
            let milk = classname == "tf_projectile_jar_milk";
            particle(w, if milk { "peejar_impact_milk" } else { "peejar_impact" }, origin);
            sound_at(w, "Jar.Explode", origin);
            let cond = if milk { tf_cond::MAD_MILK } else { tf_cond::URINE };
            splash(w, attacker, &self.launcher, origin, team, cond);
        }
        w.remove(id);
    }

    fn cleaver_hit(&mut self, w: &mut World, rules: &mut GameRules, id: i32, victim: i32) {
        let Some(e) = w.entity(id) else { return };
        let (owner, origin, spawned) = (e.owner, e.origin, e.spawn_time);
        let team = |i| w.entity(i).map(|e| e.team);
        if w.tf_player(owner).is_none() || team(victim) == team(owner) {
            return;
        }
        if w.tf_player(victim).is_none_or(|p| p.cond.invulnerable() || p.cond.has(tf_cond::INVULNERABLE_WEARINGOFF)) {
            return;
        }
        self.exploded = true;
        // A hit after half a second of flight brings the next one sooner.
        if w.curtime - spawned >= 0.5
            && let Some(x) = w.tf_player_mut(self.launcher.owner).and_then(|p| p.weapons[self.launcher.slot].as_mut())
        {
            x.tf.effect_bar_regen_time -= 1.5;
        }
        let weapon = w
            .tf_player(self.launcher.owner)
            .and_then(|p| p.weapons[self.launcher.slot].as_ref())
            .map(|x| (self.launcher.owner, x.stats.defindex));
        let bleed = effects::TF_BLEEDING_DMG;
        effects::make_bleed(w, victim, owner, weapon, CLEAVER_BLEED_TIME, bleed, false, TF_DMG_CUSTOM_BLEEDING);
        let crit = self.state.crit_type == 2;
        let icon = if self.state.kill_icon.is_empty() { "guillotine".into() } else { self.state.kill_icon.clone() };
        let info = DamageInfo {
            attacker: owner,
            inflictor: id,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: icon,
            damage: CLEAVER_DAMAGE,
            custom_kill: TF_DMG_CUSTOM_CLEAVER,
            damage_type: DMG_CLUB | if crit { DMG_CRITICAL } else { 0 },
            crit_type: if crit { 2 } else { 0 },
            position: origin,
            ..Default::default()
        };
        w.apply_damage(rules, victim, &info);
        sound_at(w, "Cleaver.ImpactFlesh", origin);
        if let Some(e) = w.entity_mut(id) {
            e.effects |= EF_NODRAW;
            e.solid_flags |= FSOLID_NOT_SOLID;
        }
        stop(w, id, CLEAVER_REMOVE_DELAY);
    }
}

impl Class for Jar {
    projectile!();

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        let (model, spin) = match core.classname.as_str() {
            "tf_projectile_jar_milk" => {
                ("models/workshop/weapons/c_models/c_madmilk/c_madmilk.mdl", Vec3::new(300.0, 0.0, 0.0))
            }
            "tf_projectile_cleaver" => {
                ("models/workshop_partner/weapons/c_models/c_sd_cleaver/c_sd_cleaver.mdl", Vec3::new(0.0, 500.0, 0.0))
            }
            "tf_projectile_jar_gas" => ("models/weapons/c_models/c_gascan/c_gascan.mdl", Vec3::new(300.0, 0.0, 0.0)),
            _ => ("models/weapons/c_models/urinejar.mdl", Vec3::new(300.0, 0.0, 0.0)),
        };
        self.spin = spin;
        self.state.kind = if core.classname == "tf_projectile_cleaver" { KIND_CLEAVER } else { KIND_JAR };
        core.model = model.into();
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.gravity = grenade_launcher::GRAVITY;
        core.mins = Vec3::new(-2.0, -2.0, -2.0);
        core.maxs = Vec3::new(2.0, 2.0, 2.0);
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        let t = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        team_skin(e);
        e.next_think = t;
        if e.classname == "tf_projectile_cleaver" {
            return;
        }
        let (origin, v) = (e.origin, e.velocity);
        let len = js::hypot(&[v.x, v.y, v.z]);
        let dir = v * (1.0 / if len == 0.0 { 1.0 } else { len });
        let tr = trace_between(w, id, origin, origin + dir * JAR_NEAR_WALL, 8.0, MASK_SOLID_BRUSHONLY);
        if tr.fraction < 1.0 {
            self.explode(w, rules, id, Some(&tr));
        }
    }

    fn think(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        let t = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if e.move_type == MOVETYPE_NONE {
            w.remove(id);
            return;
        }
        e.angles.x = (e.angles.x + self.spin.x * TICK_INTERVAL) % 360.0;
        e.angles.y = (e.angles.y + self.spin.y * TICK_INTERVAL) % 360.0;
        e.next_think = t;
        let (origin, cleaver) = (e.origin, e.classname == "tf_projectile_cleaver");
        if !cleaver && w.point_contents(origin) & MASK_WATER != 0 {
            self.explode(w, rules, id, None);
        }
    }

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.exploded || w.entity(other).is_none_or(|o| other != WORLD_ENTITY && o.is_trigger()) {
            return;
        }
        let tr = self.state.impact.clone();
        if w.entity(id).is_some_and(|e| e.owner == other) {
            return;
        }
        if tr.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        if w.entity(id).is_some_and(|e| e.classname == "tf_projectile_cleaver") {
            if w.tf_player(other).is_some() {
                self.cleaver_hit(w, rules, id, other);
            } else {
                self.exploded = true;
                if let Some(origin) = w.entity(id).map(|e| e.origin) {
                    sound_at(w, "Cleaver.ImpactWorld", origin);
                }
                stop(w, id, CLEAVER_REMOVE_DELAY);
            }
            return;
        }
        self.state.enemy = w.tf_player(other).map_or(NO_ENTITY, |_| other);
        self.explode(w, rules, id, Some(&tr));
    }
}

// ── The gas cloud ───────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GasManager {
    pub state: ProjectileState,
    /// Where each point is, and when it was made.
    points: Vec<(Vec3, f64)>,
    touched: Vec<i32>,
    settled: bool,
    last_move: f64,
}

fn spawn_gas(w: &mut World, rules: &mut GameRules, thrower: i32, at: Vec3) {
    let up = Vec3::new(at.x, at.y, at.z + GAS_POINT_RADIUS * 1.2);
    let tr = trace_between(w, thrower, at, up, 0.0, MASK_SOLID_BRUSHONLY);
    let pos = if tr.fraction != 1.0 { at } else { up };
    let Some(team) = w.entity(thrower).map(|e| e.team) else { return };
    let id = w.spawn_entity(rules, "tf_gas_manager", |e| {
        e.origin = pos;
        e.owner = thrower;
        e.team = team;
    });
    let t = w.curtime;
    let points: Vec<(Vec3, f64)> = (0..GAS_MAX_POINTS)
        .map(|_| {
            let a = w.random.random_float(0.0, std::f64::consts::PI * 2.0);
            let r = w.random.random_float(0.0, GAS_POINT_RADIUS);
            let z = w.random.random_float(-GAS_POINT_RADIUS, GAS_POINT_RADIUS) * 0.5;
            (Vec3::new(pos.x + a.cos() * r, pos.y + a.sin() * r, pos.z + z), t)
        })
        .collect();
    if let Some(g) = w.class_mut::<GasManager>(id) {
        g.points = points;
        g.last_move = -1.0;
    }
    if let Some(e) = w.entity_mut(id) {
        e.next_think = t;
    }
}

impl Class for GasManager {
    projectile!();

    fn init(&mut self, core: &mut EntityCore) {
        core.move_type = MOVETYPE_NONE;
        core.solid_flags = FSOLID_NOT_SOLID;
        core.effects |= EF_NODRAW;
    }

    fn think(&mut self, w: &mut World, _: &mut GameRules, id: i32) {
        let t = w.curtime;
        self.points.retain(|p| t <= p.1 + GAS_LIFETIME && w.point_contents(p.0) & MASK_WATER == 0);
        if self.points.is_empty() {
            w.remove(id);
            return;
        }
        if self.last_move <= 1.0 {
            self.last_move = t;
        }
        let delta = t - self.last_move;
        self.last_move = t;
        if !self.settled {
            let mut moved = false;
            for p in &mut self.points {
                let a = Vec3::new(p.0.x, p.0.y, p.0.z - GAS_POINT_RADIUS);
                let b = Vec3::new(a.x, a.y, a.z - delta * GAS_POINT_RADIUS);
                if trace_between(w, id, a, b, 0.0, MASK_SOLID_BRUSHONLY).fraction != 1.0 {
                    continue;
                }
                p.0.z -= delta * GAS_POINT_RADIUS * GAS_FALLRATE;
                moved = true;
            }
            for i in 0..self.points.len() {
                let at = self.points[i].0;
                let mut push = Vec3::ZERO;
                let mut n = 0;
                for (j, other) in self.points.iter().enumerate() {
                    let d = other.0 - at;
                    if i != j && js::hypot(&[d.x, d.y, d.z]) < GAS_POINT_RADIUS * 1.9 {
                        push = push + d;
                        n += 1;
                    }
                }
                let len = js::hypot(&[push.x, push.y, push.z]);
                if n == 0 || len < 1e-6 {
                    continue;
                }
                let to = at - push * (GAS_MOVE_DISTANCE / len);
                if trace_between(w, id, at, to, 0.0, MASK_SOLID_BRUSHONLY).fraction != 1.0 {
                    continue;
                }
                self.points[i].0 = to;
                moved = true;
            }
            self.settled = !moved;
        }
        let Some((team, owner)) = w.entity(id).map(|e| (e.team, e.owner)) else { return };
        for p in w.ids() {
            let pteam = w.entity(p).map_or(0, |e| e.team);
            if w.tf_player(p).is_none() || !w.is_alive(p) || pteam == team || pteam <= 1 || self.touched.contains(&p) {
                continue;
            }
            if !self.points.iter().any(|pt| box_in_sphere(w, p, pt.0, GAS_POINT_RADIUS)) {
                continue;
            }
            if !wet_immune(w, p) {
                let by = w.entity(owner).map_or(NO_ENTITY, |_| owner);
                if let Some(x) = w.tf_player_mut(p) {
                    x.cond.add(tf_cond::GAS, JAR_EFFECT_DURATION, by);
                }
            }
            self.touched.push(p);
        }
        if let Some(e) = w.entity_mut(id) {
            e.next_think = t;
        }
    }
}

// ── Flares ──────────────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Flare {
    pub state: ProjectileState,
    pub launcher: Launcher,
    pub(super) flare_type: i32,
    pub(super) impact_time: f64,
    pub(super) scorched: bool,
    pub(super) exploded: bool,
}

impl Flare {
    fn damage_type(&self) -> u32 {
        let script = weapon_script(&self.launcher.classname).or_else(|| weapon_script("tf_weapon_shotgun_pyro"));
        script.map_or(0, |s| s.damage_type) | if self.state.crit_type == 2 { DMG_CRITICAL } else { 0 }
    }

    fn info(&self, w: &World, id: i32) -> Option<DamageInfo> {
        let e = w.entity(id)?;
        w.tf_player(e.owner)?;
        Some(DamageInfo {
            attacker: e.owner,
            inflictor: id,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: self.state.kill_icon.clone(),
            damage: self.state.damage,
            damage_type: self.damage_type(),
            crit_type: if self.state.crit_type == 2 { 2 } else { 0 },
            afterburn: FLARE_AFTERBURN,
            position: e.origin,
            ..Default::default()
        })
    }

    pub fn detonate(&mut self, w: &mut World, rules: &mut GameRules, id: i32, self_only: bool) {
        if self.exploded {
            return;
        }
        self.exploded = true;
        let Some(e) = w.entity_mut(id) else { return };
        e.solid_flags |= FSOLID_NOT_SOLID;
        e.effects |= EF_NODRAW;
        let origin = e.origin;
        let script = weapon_script(&self.launcher.classname).or_else(|| weapon_script("tf_weapon_shotgun_pyro"));
        if let Some(mut info) = self.info(w, id) {
            let radius = if self_only {
                0.0
            } else {
                w.tf_player(self.launcher.owner)
                    .and_then(|p| Some((p, p.weapons[self.launcher.slot].as_ref()?)))
                    .map_or(FLARE_DET_RADIUS, |(p, x)| {
                        p.hook_weapon(x, true, "mult_explosion_radius", FLARE_DET_RADIUS)
                    })
            };
            info.damage_type |= DMG_HALF_FALLOFF | if self_only { DMG_BLAST } else { 0 };
            info.custom_kill = TF_DMG_CUSTOM_FLARE_EXPLOSION;
            let mut r = RadiusDamageInfo::new(info, origin, radius);
            r.rj_radius = FLARE_RADIUS_FOR_FJS;
            r.rj_base_damage = script.map_or(0.0, |s| s.primary.damage);
            radius_damage(w, rules, &mut r);
        }
        particle(w, if self_only { "Explosions_MA_FlyingEmbers" } else { "ExplosionCore_MidAir_Flare" }, origin);
        let sound = script.and_then(|s| s.sounds.get(if self_only { "special3" } else { "special1" }));
        if let Some(name) = sound.filter(|n| !n.is_empty()) {
            sound_at(w, name, origin);
        }
        w.remove(id);
    }

    /// The Scorch Shot's first hit knocks and bounces on.
    fn scorch_hit(&mut self, w: &mut World, rules: &mut GameRules, id: i32, victim: i32) {
        let burning = w.tf_player(victim).is_some_and(|p| p.cond.has(tf_cond::BURNING));
        self.scorched = true;
        let info = self.info(w, id);
        let attacker = info.as_ref().map(|i| i.attacker);
        if let Some(mut info) = info {
            info.damage_type |= DMG_PREVENT_PHYSICS_FORCE;
            w.apply_damage(rules, victim, &info);
        }
        let team = |i| w.entity(i).map(|e| e.team);
        let enemy = attacker.is_some_and(|a| team(a) != team(victim));
        let v = w.entity(id).map_or(Vec3::ZERO, |e| e.velocity);
        if enemy && w.is_alive(victim) && w.tf_player(victim).is_some_and(|p| !p.cond.has(tf_cond::MEGAHEAL)) {
            let len = js::hypot(&[v.x, v.y, v.z]);
            let len = if len == 0.0 { 1.0 } else { len };
            if w.tf_player(victim).is_some_and(|p| !p.cond.has(tf_cond::KNOCKED_INTO_AIR)) {
                effects::stun_player(w, victim, 0.5, 1.0, effects::TF_STUN_MOVEMENT, attacker);
            }
            let force = if burning { 400.0 } else { 100.0 };
            if let Some(p) = w.tf_player_mut(victim) {
                p.mv.flags &= !FL_ONGROUND;
                p.mv.ground_entity = NO_ENTITY;
            }
            if let Some(e) = w.entity_mut(victim) {
                e.ground_entity = NO_ENTITY;
                e.flags &= !FL_ONGROUND;
                e.velocity = e.velocity + Vec3::new(v.x / len * force, v.y / len * force, force);
            }
        }
        let rx = w.random.random_float(-2.0, 2.0);
        let ry = w.random.random_float(-2.0, 2.0);
        let rz = w.random.random_float(-2.0, 2.0);
        let origin = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
        if let Some(e) = w.entity_mut(id) {
            e.velocity = Vec3::new(v.x * 0.07 + rx, v.y * 0.07 + ry, 100.0 + rz);
        }
        sound_at(w, "Rubber.BulletImpact", origin);
    }
}

impl Class for Flare {
    projectile!(without_mask);

    /// The Scorch Shot after a hit meets only the world.
    fn solid_mask(&self, core: &EntityCore) -> u32 {
        if self.scorched { MASK_SOLID_BRUSHONLY } else { self.state.solid_mask(core.team) }
    }

    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        self.state.kind = KIND_FLARE;
        core.model = FLARE_MODEL.into();
        core.mins = Vec3::ZERO;
        core.maxs = Vec3::ZERO;
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.gravity = FLARE_GRAVITY;
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(w, rules, id);
        let t = w.curtime;
        let launcher = w
            .tf_player(self.launcher.owner)
            .and_then(|p| Some((p, p.weapons[self.launcher.slot].as_ref()?)))
            .map(|(p, x)| {
                (
                    p.hook_weapon(x, true, "mult_projectile_speed", FLARE_GRAVITY),
                    super::items::attributes::hook_int(p.hook_weapon(x, true, "set_weapon_mode", 0.0)) as i32,
                )
            });
        let Some(e) = w.entity_mut(id) else { return };
        if let Some((gravity, kind)) = launcher {
            e.gravity = gravity;
            self.flare_type = kind;
        }
        team_skin(e);
        e.angles = vector_angles(e.velocity);
        e.next_think = t;
        let (origin, owner) = (e.origin, e.owner);
        if w.tf_player(owner).is_some() {
            let eye = super::player::eye_position(w, owner);
            let tr = trace_between(w, id, eye, origin, 0.0, MASK_SOLID_BRUSHONLY);
            if tr.fraction < 1.0 && w.entity(tr.entity).is_none_or(|h| tr.entity == WORLD_ENTITY || h.take_damage == 0)
            {
                self.detonate(w, rules, id, true);
            }
        }
    }

    fn think(&mut self, w: &mut World, _: &mut GameRules, id: i32) {
        let t = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if self.impact_time == 0.0 {
            e.angles = vector_angles(e.velocity);
            e.next_think = t;
            return;
        }
        if t <= self.impact_time {
            e.next_think = t + FLARE_IMPACT_TIME;
            return;
        }
        let (pos, team) = (e.origin, e.team);
        if self.state.enemy != NO_ENTITY {
            w.emit_effect(EffectEvent {
                kind: EffectKind::Explosion,
                pos,
                value: Some(f64::from(self.state.weapon_id)),
                team: Some(team),
                ..Default::default()
            });
        }
        self.exploded = true;
        w.remove(id);
    }

    fn touch(&mut self, w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.exploded || w.entity(other).is_none_or(|o| other != WORLD_ENTITY && o.is_trigger()) {
            return;
        }
        let tr = self.state.impact.clone();
        if tr.surface_flags & SURF_SKY != 0 {
            w.remove(id);
            return;
        }
        let player = w.tf_player(other).is_some();
        if self.flare_type == SCORCHSHOT && player && !self.scorched {
            self.scorch_hit(w, rules, id, other);
            return;
        }
        if self.impact_time > 0.0 {
            return;
        }
        if self.state.enemy == NO_ENTITY && other != WORLD_ENTITY {
            self.state.enemy = other;
        }
        if let Some(e) = w.entity_mut(id) {
            e.solid_flags |= FSOLID_NOT_SOLID;
        }
        let detonate = self.flare_type == DETONATE || self.flare_type == SCORCHSHOT;
        let no_crit = self.flare_type == GRORDBORT || self.flare_type == SCORCHSHOT;
        if w.tf_player(other).is_some_and(|p| p.cond.has(tf_cond::BURNING)) && !detonate && !no_crit {
            self.state.crit_type = 2;
        }
        if other != WORLD_ENTITY
            && w.entity(other).is_some_and(|o| o.take_damage != 0)
            && let Some(mut info) = self.info(w, id)
        {
            info.custom_kill = TF_DMG_CUSTOM_BURNING_FLARE;
            w.apply_damage(rules, other, &info);
        }
        if player {
            w.emit_sound(SoundEvent { name: "TFPlayer.FlareImpact".into(), entity: other, ..Default::default() });
            self.exploded = true;
            w.remove(id);
            return;
        }
        self.impact_time = w.curtime + FLARE_IMPACT_TIME;
        stop(w, id, 0.0);
        if detonate {
            self.detonate(w, rules, id, self.flare_type != SCORCHSHOT);
        }
    }
}
