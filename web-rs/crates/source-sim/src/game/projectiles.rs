//! `sim/projectiles/{common,rocket,syringe,pipebomb,cannonball}.ts`, and what makes every projectile. The other
//! unlocks' projectiles are in the `projectiles_*` modules beside this one.

use super::conditions::tf_cond;
use super::damage::{RadiusDamageInfo, radius_damage};
use super::damage_info::*;
use super::damage_push::damage_force;
use super::data::{WeaponScript, grenade_launcher, radius_damage as radii, rocket, stickybomb, syringe, tf_dmg_custom};
use super::entity::*;
use super::items::effects;
use super::physics::{MOVECOLLIDE_FLY_CUSTOM, ProjectileState};
use super::projectiles_arrow::Arrow;
use super::projectiles_energy::{EnergyBall, EnergyRing};
use super::projectiles_fireball::Fireball;
use super::projectiles_orb::Orb;
use super::projectiles_unlock::{Flare, GasManager, Jar};
use super::rules::GameRules;
use super::v::{js, remap_clamped, vector_angles};
use super::weapons::{Kind, weapon_script};
use super::world::{EntityFilter, Factory, World};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{EffectEvent, EffectKind, SoundEvent};
use crate::net::schema::NET_PROJECTILE;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::any::Any;

pub const KIND_ROCKET: i32 = 1;
pub const KIND_PIPE: i32 = 2;
pub const KIND_STICKY: i32 = 3;
pub const KIND_SYRINGE: i32 = 4;
pub const KIND_CANNONBALL: i32 = 9;
const CANNONBALL_MODEL: &str = "models/weapons/w_models/w_cannonball.mdl";

const ROCKET_MODEL: &str = "models/weapons/w_models/w_rocket.mdl";
const PIPE_MODEL: &str = "models/weapons/w_models/w_grenade_grenadelauncher.mdl";
const STICKY_MODEL: &str = "models/weapons/w_models/w_stickybomb.mdl";
const SYRINGE_MODEL: &str = "models/weapons/w_models/w_syringe_proj.mdl";

const DMG_TYPE_PIPE: u32 = DMG_BLAST | DMG_HALF_FALLOFF;
const DMG_TYPE_STICKY: u32 = DMG_BLAST | DMG_HALF_FALLOFF | DMG_NOCLOSEDISTANCEMOD;
const DMG_TYPE_SYRINGE: u32 = DMG_BULLET | DMG_USEDISTANCEMOD | DMG_NOCLOSEDISTANCEMOD | DMG_PREVENT_PHYSICS_FORCE;
const STICKY_DISTANCE_MOD_TIME: f64 = 5.0;
const GRENADE_DESTROYABLE_TIMER: f64 = 0.25;
const GRENADE_THINK_INTERVAL: f64 = 0.2;
const GRENADE_DETONATE_TRACE_UP: f64 = 8.0;
const GRENADE_DETONATE_TRACE_DOWN: f64 = 32.0;
const PIPEBOMB_DEFLECT_RESET_TIME: f64 = 10.0;
const GRENADE_FORCE_SLEEPTIME: f64 = 1.0;
const GRENADE_REST_SPEED: f64 = 30.0;
const GROUND_NORMAL_Z: f64 = 0.7;
const STICKY_IMPULSE_TO_VELOCITY: f64 = 0.5;
const NAIL_HALF_EXTENT: f64 = 1.0;

/// What a weapon launches.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Launch {
    pub owner: i32,
    /// The launching weapon's slot.
    pub slot: usize,
    pub origin: Vec3,
    pub angles: Vec3,
    pub velocity: Vec3,
    pub damage: f64,
    pub crit_type: i32,
    pub radius: f64,
    pub spin_x: f64,
    pub spin_y: f64,
    /// An arrow's type, gravity, penetration and light.
    #[serde(skip)]
    pub arrow: super::projectiles_arrow::ArrowExtra,
    /// The Cow Mangler's charged ball, and its afterburn.
    pub charged: bool,
    pub afterburn: f64,
    /// The Loose Cannon's ball keeps what is left of the charge.
    pub fuse: Option<f64>,
}

/// The launcher a projectile remembers: where it was, and its script.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Launcher {
    pub owner: i32,
    pub slot: usize,
    pub classname: String,
    /// The weapon's own attributes: it may have left the slot.
    pub attributes: super::items::attributes::AttributeSet,
}

impl Launcher {
    pub(super) fn script(&self, fallback: &str) -> Option<&'static WeaponScript> {
        weapon_script(&self.classname).or_else(|| weapon_script(fallback))
    }

    /// CALL_ATTRIB_HOOK on the launching weapon, while it exists.
    pub(super) fn hook(&self, w: &World, class: &str, value: f64) -> f64 {
        let Some(p) = w.tf_player(self.owner) else { return value };
        p.hook_attributes(&self.attributes, class, value)
    }
}

pub fn factories() -> impl Iterator<Item = (&'static str, Factory)> {
    let list: [(&str, Factory); 20] = [
        ("tf_projectile_mechanicalarmorb", || Box::<Orb>::default()),
        ("env_laserdot", || Box::<super::weapons::engineer::LaserDot>::default()),
        ("tf_projectile_balloffire", || Box::<Fireball>::default()),
        ("tf_projectile_cannonball", || Box::new(Pipebomb::cannonball())),
        ("tf_projectile_energy_ring", || Box::<EnergyRing>::default()),
        ("tf_projectile_energy_ball", || Box::<EnergyBall>::default()),
        ("tf_projectile_arrow", || Box::<Arrow>::default()),
        ("tf_projectile_healing_bolt", || Box::<Arrow>::default()),
        ("tf_flame_manager", || Box::<super::weapons::flamethrower::FlameManager>::default()),
        ("env_sniperdot", || Box::<super::weapons::sniper::SniperDot>::default()),
        ("tf_projectile_rocket", || Box::<Rocket>::default()),
        ("tf_projectile_syringe", || Box::<Syringe>::default()),
        ("tf_projectile_pipe", || Box::new(Pipebomb::new(false))),
        ("tf_projectile_pipe_remote", || Box::new(Pipebomb::new(true))),
        ("tf_projectile_flare", || Box::<Flare>::default()),
        ("tf_projectile_jar", || Box::<Jar>::default()),
        ("tf_projectile_jar_milk", || Box::<Jar>::default()),
        ("tf_projectile_cleaver", || Box::<Jar>::default()),
        ("tf_projectile_jar_gas", || Box::<Jar>::default()),
        ("tf_gas_manager", || Box::<GasManager>::default()),
    ];
    list.into_iter()
}

/// The Detonator's alt fire.
pub fn detonate_flare(w: &mut World, rules: &mut GameRules, id: i32, self_only: bool) {
    let Some(mut class) = w.class_mut::<Flare>(id).map(std::mem::take) else { return };
    class.detonate(w, rules, id, self_only);
    if let Some(slot) = w.class_mut::<Flare>(id) {
        *slot = class;
    }
}

/// A projectile's `launcher`, as (owner, slot), while the weapon exists.
pub fn launcher_weapon(w: &World, id: i32) -> Option<(i32, usize)> {
    let l = w
        .class::<Rocket>(id)
        .map(|r| &r.launcher)
        .or_else(|| w.class::<Pipebomb>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<Jar>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<Flare>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<Arrow>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<EnergyRing>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<EnergyBall>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<Fireball>(id).map(|p| &p.launcher))
        .or_else(|| w.class::<Orb>(id).map(|p| &p.launcher))?;
    w.tf_player(l.owner)?.weapons.get(l.slot)?.as_ref()?;
    Some((l.owner, l.slot))
}

/// `GameWorld::spawnProjectile`, from a weapon.
pub fn spawn(w: &mut World, rules: &mut GameRules, classname: &str, launch: &Launch) -> Option<i32> {
    if !w.options.is_server {
        return None;
    }
    let team = w.entity(launch.owner)?.team;
    let x = w.tf_player(launch.owner)?.weapons[launch.slot].as_ref()?;
    let state = ProjectileState {
        damage: launch.damage,
        crit_type: launch.crit_type,
        launcher_def_index: x.stats.defindex,
        weapon_id: x.stats.weapon_id,
        kill_icon: x.stats.kill_icon.clone(),
        ..Default::default()
    };
    let launcher = Launcher {
        owner: launch.owner,
        slot: launch.slot,
        classname: x.stats.classname.clone(),
        attributes: x.attributes.clone(),
    };
    let arrow = super::projectiles_arrow::ArrowExtra { damage_type: x.stats.damage_type, ..launch.arrow };
    let class: Box<dyn Class> = match classname {
        "tf_projectile_rocket" => {
            Box::new(Rocket { state: ProjectileState { kind: KIND_ROCKET, ..state }, launcher, ..Default::default() })
        }
        "tf_projectile_flare" => Box::new(Flare { state, launcher, ..Default::default() }),
        "tf_projectile_arrow" => Box::new(Arrow::new(state, launcher, arrow)),
        "tf_projectile_energy_ring" => Box::new(EnergyRing::new(state, launcher)),
        "tf_projectile_balloffire" => Box::new(Fireball::new(state, launcher)),
        "tf_projectile_mechanicalarmorb" => Box::new(Orb::new(state, launcher)),
        "tf_projectile_energy_ball" => Box::new(EnergyBall::new(state, launcher, launch.charged, launch.afterburn)),
        "tf_projectile_healing_bolt" => {
            Box::new(Arrow::new(ProjectileState { collide_with_teammates: true, ..state }, launcher, arrow))
        }
        "tf_projectile_jar" | "tf_projectile_jar_milk" | "tf_projectile_cleaver" | "tf_projectile_jar_gas" => {
            Box::new(Jar { state, launcher, ..Default::default() })
        }
        "tf_projectile_syringe" => {
            Box::new(Syringe { state: ProjectileState { kind: KIND_SYRINGE, collide_with_teammates: true, ..state } })
        }
        _ => {
            let mut pipe = if classname == "tf_projectile_cannonball" {
                Pipebomb::cannonball()
            } else {
                Pipebomb::new(classname == "tf_projectile_pipe_remote")
            };
            pipe.fuse = launch.fuse.unwrap_or(-1.0);
            pipe.state = ProjectileState { kind: pipe.state.kind, ..state };
            pipe.launcher = launcher;
            if launch.radius > 0.0 {
                pipe.damage_radius = launch.radius;
            }
            pipe.spin = Vec3::new(launch.spin_x, launch.spin_y, 0.0);
            Box::new(pipe)
        }
    };
    let launch = *launch;
    Some(w.spawn_entity_class(rules, classname, class, |e| {
        e.origin = launch.origin;
        e.angles = launch.angles;
        e.velocity = launch.velocity;
        e.owner = launch.owner;
        e.team = team;
    }))
}

// ── The explosion ───────────────────────────────────────────────────────────

pub(super) struct Explosion<'a> {
    pub(super) attacker: i32,
    pub(super) damage: f64,
    pub(super) damage_type: u32,
    pub(super) custom_kill: i32,
    pub(super) radius: f64,
    /// The radius against the shooter.
    pub(super) self_radius: f64,
    pub(super) self_base_damage: f64,
    pub(super) script: Option<&'a WeaponScript>,
    pub(super) reported: Option<Vec3>,
}

/// CTFBaseRocket::Explode / CTFWeaponBaseGrenadeProj::Explode.
pub(super) fn explode_projectile(
    w: &mut World,
    rules: &mut GameRules,
    id: i32,
    state: &ProjectileState,
    tr: Option<&TraceResult>,
    other: Option<i32>,
    x: Explosion,
) {
    if let Some(tr) = tr.filter(|tr| tr.fraction != 1.0)
        && let Some(e) = w.entity_mut(id)
    {
        e.origin = tr.end_pos + tr.plane.normal;
    }
    let Some(e) = w.entity(id) else { return };
    let (origin, team) = (e.origin, e.team);
    let hit_player = other.is_some_and(|o| w.is_player(o));
    let in_water = w.point_contents(origin) & MASK_WATER != 0;
    let system = x.script.and_then(|s| {
        if in_water {
            s.explosion_water_effect.clone()
        } else if hit_player {
            s.explosion_player_effect.clone()
        } else {
            s.explosion_effect.clone()
        }
    });
    let mut effect = EffectEvent {
        kind: EffectKind::Explosion,
        pos: origin,
        normal: tr.map(|t| t.plane.normal),
        system,
        entity: other.filter(|_| hit_player),
        value: Some(f64::from(state.weapon_id)),
        ..Default::default()
    };
    effect.team = Some(team);
    w.emit_effect(effect);
    if let Some(name) = x.script.and_then(|s| s.explosion_sound.clone()).filter(|s| !s.is_empty()) {
        w.emit_sound(SoundEvent { name, pos: Some(origin), ..Default::default() });
    }
    if let Some(tr) = tr
        && other.is_some()
        && !hit_player
    {
        w.emit_effect(EffectEvent {
            kind: EffectKind::Decal,
            pos: tr.end_pos,
            normal: Some(tr.plane.normal),
            system: Some("Scorch".into()),
            ..Default::default()
        });
    }
    if x.attacker == NO_ENTITY || w.entity(x.attacker).is_none() {
        return;
    }
    let info = DamageInfo {
        attacker: x.attacker,
        inflictor: id,
        weapon_id: state.weapon_id,
        weapon_def_index: state.launcher_def_index,
        kill_icon: state.kill_icon.clone(),
        damage: x.damage,
        damage_type: x.damage_type | if state.crit_type == 2 { DMG_CRITICAL } else { 0 },
        crit_type: if state.crit_type == 2 { 2 } else { 0 },
        custom_kill: x.custom_kill,
        position: origin,
        reported_position: x.reported.unwrap_or(Vec3::ZERO),
        direct_hit_entity: other.filter(|&o| o != WORLD_ENTITY).unwrap_or(NO_ENTITY),
        ..Default::default()
    };
    let mut radius = RadiusDamageInfo::new(info, origin, x.radius);
    radius.rj_radius = x.self_radius;
    radius.rj_base_damage = x.self_base_damage;
    radius_damage(w, rules, &mut radius);
}

// ── Rockets ─────────────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Rocket {
    pub state: ProjectileState,
    pub launcher: Launcher,
    /// The original launcher's script.
    #[serde(with = "crate::game::checkpoint::script")]
    script: Option<&'static WeaponScript>,
    destroyable_time: f64,
    exploded: bool,
}

fn team_skin(e: &mut EntityCore) {
    e.skin = if e.team == TF_TEAM_BLUE { 1.0 } else { 0.0 };
}

impl Class for Rocket {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        core.model = ROCKET_MODEL.into();
        core.mins = Vec3::ZERO;
        core.maxs = Vec3::ZERO;
        core.gravity = rocket::GRAVITY;
        self.state.kind = KIND_ROCKET;
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(world, rules, id);
        self.destroyable_time = world.curtime + rocket::DESTROYABLE_AFTER;
        self.script = self.launcher.script("tf_weapon_rocketlauncher");
        if let Some(e) = world.entity_mut(id) {
            e.angles = vector_angles(e.velocity);
            team_skin(e);
        }
    }
    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        world.remove(id);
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
    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.exploded || world.entity(other).is_none_or(|o| other != WORLD_ENTITY && o.is_trigger()) {
            return;
        }
        let tr = self.state.impact.clone();
        if tr.surface_flags & SURF_SKY != 0 {
            world.remove(id);
            return;
        }
        self.exploded = true;
        self.state.enemy = if other == WORLD_ENTITY { NO_ENTITY } else { other };
        let script = self.script;
        let Some(owner) = world.entity(id).map(|e| e.owner) else { return };
        // A sentry's rocket credits its builder.
        let attacker = match world.entity(owner) {
            Some(o) if !world.is_player(owner) && o.owner != NO_ENTITY => o.owner,
            _ => owner,
        };
        let radius = self.launcher.hook(world, "mult_explosion_radius", radii::ROCKET_RADIUS);
        let x = Explosion {
            attacker,
            damage: self.state.damage,
            damage_type: script.map_or(0, |s| s.damage_type),
            custom_kill: 0,
            radius,
            self_radius: radii::ROCKET_SELF_RADIUS,
            self_base_damage: script.map_or(0.0, |s| s.primary.damage),
            script,
            reported: None,
        };
        explode_projectile(world, rules, id, &self.state, Some(&tr), Some(other), x);
        world.remove(id);
    }
    /// Rockets never bounce.
    fn resolve_fly_collision(&mut self, _: &mut World, _: &mut GameRules, _: i32, _: &TraceResult, _: f64) {}
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}

// ── Syringes ────────────────────────────────────────────────────────────────

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Syringe {
    pub state: ProjectileState,
}

impl Class for Syringe {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        let h = NAIL_HALF_EXTENT;
        core.model = SYRINGE_MODEL.into();
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.gravity = syringe::GRAVITY;
        core.mins = Vec3::new(-h, -h, -h);
        core.maxs = Vec3::new(h, h, h);
        core.collision_group = collision_group::PROJECTILE;
        self.state.kind = KIND_SYRINGE;
        self.state.collide_with_teammates = true;
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(world, rules, id);
        let t = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.angles = vector_angles(e.velocity);
            team_skin(e);
            e.next_think = t;
        }
    }
    /// The angles stay on the velocity.
    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        let t = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.angles = vector_angles(e.velocity);
            e.next_think = t;
        }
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
    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        let tr = self.state.impact.clone();
        let takes = world.entity(other).is_some_and(|o| o.take_damage != DAMAGE_NO);
        let Some(e) = world.entity(id) else { return };
        if tr.surface_flags & SURF_SKY != 0 || other == WORLD_ENTITY || !takes {
            world.remove(id);
            return;
        }
        let v = e.velocity;
        let len = js::hypot(&[v.x, v.y, v.z]);
        let len = if len == 0.0 { 1.0 } else { len };
        let d = self.state.damage;
        let crit = self.state.crit_type == 2;
        let info = DamageInfo {
            attacker: e.owner,
            inflictor: e.owner,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: self.state.kill_icon.clone(),
            damage: d,
            damage_type: DMG_TYPE_SYRINGE | if crit { DMG_CRITICAL } else { 0 },
            crit_type: if crit { 2 } else { 0 },
            position: e.origin,
            force: Vec3::new(v.x / len * d, v.y / len * d, v.z / len * d),
            hit_group: tr.hit_group,
            ..Default::default()
        };
        world.apply_damage(rules, other, &info);
        if world.is_player(other) {
            world.emit_effect(EffectEvent {
                kind: EffectKind::Blood,
                pos: tr.end_pos,
                entity: Some(other),
                ..Default::default()
            });
        }
        world.remove(id);
    }
    fn resolve_fly_collision(&mut self, _: &mut World, _: &mut GameRules, _: i32, _: &TraceResult, _: f64) {}
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}

// ── Pipes and stickies ──────────────────────────────────────────────────────

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pipebomb {
    pub state: ProjectileState,
    pub launcher: Launcher,
    pub sticky: bool,
    full_damage: f64,
    /// Has touched the world: a pipe no longer explodes on contact, a sticky is stuck.
    pub touched: bool,
    creation_time: f64,
    detonate_time: f64,
    damage_radius: f64,
    /// Removed without exploding.
    pub fizzle: bool,
    min_sleep_time: f64,
    deflected_time: f64,
    spin: Vec3,
    next_detonate_check: f64,
    last_origin: Vec3,
    exploded: bool,
    /// The Loose Cannon's ball: it pushes whom it meets until it has touched the world.
    cannonball: bool,
    penetrated: Vec<i32>,
    /// What was left of the cannon's charge (−1: the pipe's own fuse).
    fuse: f64,
}

impl Pipebomb {
    pub fn new(sticky: bool) -> Self {
        Self {
            state: ProjectileState { kind: if sticky { KIND_STICKY } else { KIND_PIPE }, ..Default::default() },
            launcher: Launcher::default(),
            sticky,
            full_damage: 0.0,
            touched: false,
            creation_time: 0.0,
            detonate_time: f64::INFINITY,
            damage_radius: radii::GRENADE_SELF_RADIUS,
            fizzle: false,
            min_sleep_time: 0.0,
            deflected_time: 0.0,
            spin: Vec3::ZERO,
            next_detonate_check: 0.0,
            last_origin: Vec3::ZERO,
            exploded: false,
            cannonball: false,
            penetrated: Vec::new(),
            fuse: -1.0,
        }
    }

    fn cannonball() -> Self {
        let mut ball = Self::new(false);
        ball.cannonball = true;
        ball.state.kind = KIND_CANNONBALL;
        ball
    }

    /// The launcher takes it off its list.
    fn notify_launcher(&self, world: &mut World, id: i32) {
        let Some(p) = world.tf_player_mut(self.launcher.owner) else { return };
        if let Some(x) = &mut p.weapons[self.launcher.slot]
            && x.kind == Kind::Sticky
        {
            x.tf.pipebombs.retain(|&s| s != id);
            x.tf.pipebomb_count = x.tf.pipebombs.len() as f64;
        }
    }

    fn remove_self(&mut self, world: &mut World, id: i32) {
        self.notify_launcher(world, id);
        world.remove(id);
    }

    pub fn detonate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let Some(e) = world.entity(id) else { return };
        if self.exploded {
            return;
        }
        let origin = e.origin;
        if self.fizzle {
            self.exploded = true;
            let system = Some(e.model.clone());
            world.emit_effect(EffectEvent {
                kind: EffectKind::Gibs,
                pos: origin,
                entity: Some(id),
                system,
                ..Default::default()
            });
            self.remove_self(world, id);
            return;
        }
        let start = Vec3::new(origin.x, origin.y, origin.z + GRENADE_DETONATE_TRACE_UP);
        let end = Vec3::new(start.x, start.y, start.z - GRENADE_DETONATE_TRACE_DOWN);
        let mut tr = TraceResult::default();
        {
            let filter = EntityFilter { pass: Some(id), group: 0, ..EntityFilter::default() };
            let hit = |other: i32, mask: u32| world.should_hit(&filter, other, mask);
            world.trace_line(start, end, MASK_SHOT_HULL, Some(&hit), &mut tr);
        }
        let hit = (tr.fraction < 1.0).then(|| if world.entity(tr.entity).is_some() { tr.entity } else { WORLD_ENTITY });
        self.explode(world, rules, id, Some(&tr), hit);
    }

    /// Air-detonated stickies are smaller at first.
    fn radius_now(&self, curtime: f64) -> f64 {
        let mut r = self.damage_radius;
        if self.sticky && !self.touched {
            let arm = stickybomb::ARM_TIME;
            r *= remap_clamped(
                curtime - self.creation_time,
                arm,
                arm + stickybomb::RADIUS_RAMP_TIME,
                stickybomb::AIR_DET_RADIUS_SCALE,
                1.0,
            );
        }
        r
    }

    fn explode(
        &mut self,
        world: &mut World,
        rules: &mut GameRules,
        id: i32,
        tr: Option<&TraceResult>,
        other: Option<i32>,
    ) {
        if self.exploded {
            return;
        }
        self.exploded = true;
        let script =
            self.launcher.script(if self.sticky { "tf_weapon_pipebomblauncher" } else { "tf_weapon_grenadelauncher" });
        let Some(owner) = world.entity(id).map(|e| e.owner) else { return };
        let t = world.curtime;
        let mut damage_type = DMG_TYPE_PIPE;
        let mut custom = 0.0;
        if self.sticky {
            damage_type = DMG_TYPE_STICKY;
            if t - self.creation_time < STICKY_DISTANCE_MOD_TIME {
                damage_type |= DMG_USEDISTANCEMOD;
            }
            custom = if self.touched {
                tf_dmg_custom::TF_DMG_CUSTOM_STANDARD_STICKY
            } else {
                tf_dmg_custom::TF_DMG_CUSTOM_AIR_STICKY_BURST
            };
        }
        let x = Explosion {
            attacker: owner,
            damage: self.state.damage,
            damage_type,
            custom_kill: custom as i32,
            radius: self.radius_now(t),
            self_radius: radii::GRENADE_SELF_RADIUS,
            self_base_damage: script.map_or(0.0, |s| s.primary.damage),
            script,
            reported: world.entity(owner).map(|o| o.origin),
        };
        explode_projectile(world, rules, id, &self.state, tr, other, x);
        self.remove_self(world, id);
    }

    /// An enemy before the world: full damage, now.
    fn pipebomb_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.touched || self.exploded {
            return;
        }
        if self.cannonball {
            self.cannon_touch(world, rules, id, other);
            return;
        }
        let (Some(e), Some(o)) = (world.entity(id), world.entity(other)) else { return };
        if other == e.owner || o.team == 0 || o.team == e.team || o.take_damage == 0 {
            return;
        }
        self.state.enemy = other;
        self.state.damage = self.full_damage;
        self.explode(world, rules, id, None, Some(other));
    }

    /// TF_GL_MODE_CANNONBALL: hurt, stun and push each enemy once, and mark it for the double donk.
    fn cannon_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        let Some((owner, team, origin)) = world.entity(id).map(|e| (e.owner, e.team, e.origin)) else { return };
        let Some(o) = world.entity(other) else { return };
        if other == owner || o.team == 0 || o.team == team || o.take_damage == DAMAGE_NO {
            return;
        }
        let (at, center) = (o.origin, o.world_space_center());
        let Some((from, from_center)) = world.entity(owner).map(|a| (a.origin, a.world_space_center())) else {
            return;
        };
        let player = world.tf_player(other).is_some();
        if !(player || world.is_base_object(other)) || self.penetrated.contains(&other) {
            return;
        }
        let d = at - from;
        let info = DamageInfo {
            attacker: owner,
            inflictor: id,
            weapon_id: self.state.weapon_id,
            weapon_def_index: self.state.launcher_def_index,
            kill_icon: self.state.kill_icon.clone(),
            damage: remap_clamped(d.x * d.x + d.y * d.y + d.z * d.z, 512.0 * 512.0, 1024.0 * 1024.0, 50.0, 25.0),
            damage_type: DMG_BLAST,
            custom_kill: tf_dmg_custom::TF_DMG_CUSTOM_CANNONBALL_PUSH as i32,
            position: origin,
            ..Default::default()
        };
        world.apply_damage(rules, other, &info);
        if player && world.is_alive(other) {
            if world.tf_player(other).is_some_and(|p| !p.cond.has(tf_cond::KNOCKED_INTO_AIR)) {
                let by = world.tf_player(owner).is_some().then_some(owner);
                effects::stun_player(world, other, 0.5, 1.0, effects::TF_STUN_MOVEMENT, by);
            }
            let push = center - from_center;
            let len = source_formats::math::js::hypot(&[push.x, push.y, push.z]);
            let len = if len == 0.0 { 1.0 } else { len };
            let push = Vec3::new(push.x / len * 400.0, push.y / len * 400.0, push.z / len * 400.0 + 350.0);
            if let Some(p) = world.tf_player_mut(other) {
                p.mv.flags &= !FL_ONGROUND;
                p.mv.ground_entity = NO_ENTITY;
            }
            if let Some(e) = world.entity_mut(other) {
                e.ground_entity = NO_ENTITY;
                e.flags &= !FL_ONGROUND;
                e.velocity += push;
            }
        }
        self.penetrated.push(other);
        world.emit_sound(SoundEvent { name: "Weapon_LooseCannon.BallImpact".into(), entity: id, ..Default::default() });
        let t = world.curtime;
        if let Some(p) = world.tf_player_mut(self.launcher.owner)
            && let Some(x) = &mut p.weapons[self.launcher.slot]
            && x.kind == Kind::Cannon
        {
            super::weapons::cannon::add_donk(x, other, t);
        }
    }

    /// The pipe's box swept over its last move against living enemy players.
    fn sweep_enemy_players(&self, world: &World, id: i32) -> Option<i32> {
        let e = world.entity(id)?;
        let a = self.last_origin;
        let d = e.origin - a;
        let mut best = None;
        let mut best_t = 2.0;
        for i in 1..=MAX_PLAYERS as i32 {
            let Some(p) = world.entity(i) else { continue };
            if !world.is_player(i) || !world.is_alive(i) || p.team == e.team || p.team <= 1 {
                continue;
            }
            if let Some(t) = swept_box_hit(a, d, p.origin, p.mins, p.maxs)
                && t < best_t
            {
                best_t = t;
                best = Some(i);
            }
        }
        best
    }

    /// Knocked loose: it flies again, and may only stick after a while.
    fn unstick(&mut self, world: &mut World, id: i32) {
        self.min_sleep_time = world.curtime + GRENADE_FORCE_SLEEPTIME;
        self.touched = false;
        if let Some(e) = world.entity_mut(id) {
            e.move_type = MOVETYPE_FLYGRAVITY;
            e.flags &= !FL_ONGROUND;
            e.ground_entity = NO_ENTITY;
        }
    }

    /// Break or push a stuck sticky.
    fn damaged(&mut self, world: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        let team = world.entity(id).map_or(0, |e| e.team);
        let Some(attacker) = world.entity(info.attacker) else { return 0.0 };
        if attacker.team == team || !self.sticky || !self.touched {
            return 0.0;
        }
        let dt = info.damage_type;
        if dt & (DMG_BULLET | DMG_BUCKSHOT | DMG_BLAST | DMG_SONIC | DMG_MELEE) == 0 {
            return 0.0;
        }
        let mut scale = 1.0;
        let mut breaks = false;
        if dt & (DMG_BULLET | DMG_MELEE) != 0 {
            scale = stickybomb::FORCE_FROM_BULLET;
            breaks = true;
        }
        if dt & DMG_SONIC != 0 {
            scale = stickybomb::FORCE_FROM_BULLET;
        } else if dt & DMG_BUCKSHOT != 0 {
            scale = stickybomb::FORCE_FROM_BUCKSHOT;
            breaks = true;
        } else if dt & DMG_BLAST != 0 {
            breaks |= dt & DMG_IGNITE != 0;
            scale = stickybomb::FORCE_FROM_BLAST;
        }
        if breaks {
            self.fizzle = true;
            self.detonate(world, rules, id);
            return 1.0;
        }
        let f = Vec3::new(info.force.x * scale, info.force.y * scale, info.force.z * scale);
        if f.x * f.x + f.y * f.y + f.z * f.z > stickybomb::FORCE_TO_MOVE * stickybomb::FORCE_TO_MOVE {
            self.unstick(world, id);
            if let Some(e) = world.entity_mut(id) {
                e.velocity.x += f.x * STICKY_IMPULSE_TO_VELOCITY;
                e.velocity.y += f.y * STICKY_IMPULSE_TO_VELOCITY;
                e.velocity.z += f.z * STICKY_IMPULSE_TO_VELOCITY;
            }
            return 1.0;
        }
        0.0
    }
}

impl Class for Pipebomb {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        ProjectileState::init(core);
        let h = grenade_launcher::HALF_EXTENT;
        core.model = if self.sticky {
            STICKY_MODEL
        } else if self.cannonball {
            CANNONBALL_MODEL
        } else {
            PIPE_MODEL
        }
        .into();
        core.move_type = MOVETYPE_FLYGRAVITY;
        core.move_collide = MOVECOLLIDE_FLY_CUSTOM;
        core.collision_group = collision_group::TF_GRENADES;
        core.mins = Vec3::new(-h, -h, -h);
        core.maxs = Vec3::new(h, h, h);
        (core.gravity, core.friction, core.elasticity) = if self.sticky {
            (stickybomb::GRAVITY, stickybomb::FRICTION, stickybomb::ELASTICITY)
        } else {
            (grenade_launcher::GRAVITY, grenade_launcher::FRICTION, grenade_launcher::ELASTICITY)
        };
        // Solid, so bullets and melee reach it; players pass by the group rules.
        core.solid_flags = 0;
        core.take_damage = DAMAGE_EVENTS_ONLY;
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.state.spawn(world, rules, id);
        let t = world.curtime;
        self.creation_time = t;
        self.full_damage = self.state.damage;
        if !self.sticky {
            self.state.damage *= grenade_launcher::FUSE_DAMAGE_SCALE;
            self.detonate_time = t + grenade_launcher::FUSE;
        }
        self.next_detonate_check = t + GRENADE_THINK_INTERVAL;
        if self.fuse >= 0.0 {
            self.detonate_time = t + self.fuse;
            self.next_detonate_check = self.detonate_time;
        }
        if let Some(e) = world.entity_mut(id) {
            team_skin(e);
            self.last_origin = e.origin;
            e.next_think = t;
        }
        // Held to the end of the charge: it goes off in the shooter's face.
        if self.fuse == 0.0 {
            self.detonate(world, rules, id);
        }
    }
    /// The touch against enemy players (pipes), the 0.2 s DetonateThink, and the spin.
    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let t = world.curtime;
        if !self.sticky
            && !self.touched
            && !self.exploded
            && let Some(hit) = self.sweep_enemy_players(world, id)
        {
            self.pipebomb_touch(world, rules, id, hit);
            if world.entity(id).is_none() {
                return;
            }
        }
        let spin = self.spin;
        let Some(e) = world.entity_mut(id) else { return };
        self.last_origin = e.origin;
        if e.move_type != MOVETYPE_NONE && e.flags & FL_ONGROUND == 0 {
            e.angles.x = (e.angles.x + spin.x * TICK_INTERVAL) % 360.0;
            e.angles.y = (e.angles.y + spin.y * TICK_INTERVAL) % 360.0;
        }
        if t >= self.next_detonate_check - 1e-9 {
            self.next_detonate_check = t + GRENADE_THINK_INTERVAL;
            if t > self.detonate_time {
                self.detonate(world, rules, id);
                return;
            }
            if self.sticky && self.state.deflected != 0 && self.deflected_time <= t {
                self.state.deflected = 0;
                self.state.deflected_by = NO_ENTITY;
            }
        }
        if let Some(e) = world.entity_mut(id) {
            e.next_think = t;
        }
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
    fn touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        if self.exploded {
            return;
        }
        let tr = self.state.impact.clone();
        if tr.surface_flags & SURF_SKY != 0 {
            self.remove_self(world, id);
            return;
        }
        let (Some(o), Some(e)) = (world.entity(other), world.entity(id)) else { return };
        let is_world = other == WORLD_ENTITY || o.bsp_model > 0;
        if !self.sticky {
            // Enemy buildings set it off with full damage.
            if !is_world && o.team != 0 && o.team != e.team && o.take_damage != 0 {
                if !self.touched {
                    self.pipebomb_touch(world, rules, id, other);
                } else {
                    self.detonate(world, rules, id);
                }
                return;
            }
            if !self.touched {
                world.emit_sound(SoundEvent {
                    name: "Weapon_Grenade_Pipebomb.Bounce".into(),
                    entity: id,
                    ..Default::default()
                });
            }
            self.touched = true;
            return;
        }
        // Stickies stick to the world (and brush entities) once they may sleep.
        if is_world && world.curtime > self.min_sleep_time {
            self.touched = true;
            if let Some(e) = world.entity_mut(id) {
                e.velocity = Vec3::ZERO;
                e.move_type = MOVETYPE_NONE;
                e.flags |= FL_ONGROUND;
                e.ground_entity = if tr.entity == NO_ENTITY { WORLD_ENTITY } else { tr.entity };
            }
        }
    }
    /// The VPhysics bounce stand-in: normal × elasticity, tangent × (1 − friction); settles when slow.
    fn resolve_fly_collision(&mut self, world: &mut World, _: &mut GameRules, id: i32, tr: &TraceResult, _: f64) {
        let Some(e) = world.entity_mut(id) else { return };
        if e.move_type == MOVETYPE_NONE {
            return;
        }
        let n = tr.plane.normal;
        let (keep, elasticity) = (1.0 - e.friction, e.elasticity);
        let v = &mut e.velocity;
        let vn = v.x * n.x + v.y * n.y + v.z * n.z;
        if vn < 0.0 {
            let (tx, ty, tz) = (v.x - vn * n.x, v.y - vn * n.y, v.z - vn * n.z);
            v.x = tx * keep - vn * elasticity * n.x;
            v.y = ty * keep - vn * elasticity * n.y;
            v.z = tz * keep - vn * elasticity * n.z;
        }
        if n.z > GROUND_NORMAL_Z && v.x * v.x + v.y * v.y + v.z * v.z < GRENADE_REST_SPEED * GRENADE_REST_SPEED {
            *v = Vec3::ZERO;
            e.flags |= FL_ONGROUND;
            e.ground_entity = if tr.entity == NO_ENTITY { WORLD_ENTITY } else { tr.entity };
        }
    }
    fn on_remove(&mut self, world: &mut World, id: i32) {
        self.notify_launcher(world, id);
    }
    fn on_take_damage(&mut self, world: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        self.damaged(world, rules, id, info)
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_PROJECTILE)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.state.net_field(core, name)
    }
}

/// Segment start + t·d (t in [0, 1]) of a ±HALF box against an entity's box: the entry t.
fn swept_box_hit(a: Vec3, d: Vec3, o: Vec3, mins: Vec3, maxs: Vec3) -> Option<f64> {
    let half = grenade_launcher::HALF_EXTENT;
    let (mut t0, mut t1) = (0.0, 1.0);
    for i in 0..3 {
        let (s, d) = (a.get(i), d.get(i));
        let lo = (o.get(i) + mins.get(i)) - half;
        let hi = (o.get(i) + maxs.get(i)) + half;
        if d.abs() < 1e-9 {
            if s < lo || s > hi {
                return None;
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
            return None;
        }
    }
    Some(t0)
}

// ── What the launcher does to its stickies ──────────────────────────────────

pub fn is_sticky(w: &World, id: i32) -> bool {
    w.class::<Pipebomb>(id).is_some()
}

pub fn is_armed(w: &World, id: i32) -> bool {
    w.class::<Pipebomb>(id).is_some_and(|p| w.curtime - p.creation_time >= stickybomb::ARM_TIME)
}

/// Explodes at its next think after `time`.
pub fn set_timer(w: &mut World, id: i32, time: f64) {
    if let Some(p) = w.class_mut::<Pipebomb>(id) {
        p.detonate_time = time;
        p.next_detonate_check = time;
    }
}

pub fn detonate(w: &mut World, rules: &mut GameRules, id: i32, fizzle: bool) {
    w.with_class::<Pipebomb, _>(id, |p, w| {
        p.fizzle |= fizzle;
        p.detonate(w, rules, id);
    });
}

/// IsDeflectable: a rocket or grenade that has not gone off.
pub fn is_deflectable(w: &World, id: i32) -> bool {
    w.class::<Rocket>(id).is_some_and(|r| !r.exploded)
        || w.class::<Pipebomb>(id).is_some_and(|p| !p.exploded)
        || w.class::<Arrow>(id).zip(w.entity(id)).is_some_and(|(a, e)| a.deflectable(e))
        || w.class::<EnergyBall>(id).is_some_and(|b| !b.exploded)
        || w.class::<Jar>(id).zip(w.entity(id)).is_some_and(|(j, e)| !j.exploded && e.move_type != MOVETYPE_NONE)
        || w.class::<Flare>(id).is_some_and(|f| !f.exploded && f.impact_time == 0.0)
}

/// What a Short Circuit's orb can destroy: a rocket or a grenade that has flown a while, else what an airblast
/// could turn.
pub fn is_destroyable(w: &World, id: i32) -> bool {
    if let Some(r) = w.class::<Rocket>(id) {
        return w.curtime > r.destroyable_time;
    }
    if let Some(p) = w.class::<Pipebomb>(id) {
        return w.curtime > p.creation_time + GRENADE_DESTROYABLE_TIMER;
    }
    is_deflectable(w, id)
}

/// Whether it has been airblasted (its hits then mini-crit).
pub fn is_deflected(w: &World, id: i32) -> bool {
    w.class::<Rocket>(id)
        .map(|r| r.state.deflected)
        .or_else(|| w.class::<Pipebomb>(id).map(|p| p.state.deflected))
        .or_else(|| w.class::<Arrow>(id).map(|p| p.state.deflected))
        .or_else(|| w.class::<EnergyBall>(id).map(|p| p.state.deflected))
        .or_else(|| w.class::<Jar>(id).map(|p| p.state.deflected))
        .or_else(|| w.class::<Flare>(id).map(|p| p.state.deflected))
        .is_some_and(|d| d > 0)
}

/// Who airblasted it now owns it: the weapon out in their hands becomes its launcher.
fn take_over(w: &mut World, id: i32, by: i32, state: &mut ProjectileState, launcher: &mut Launcher) {
    let Some(team) = w.entity(by).map(|e| e.team) else { return };
    let Some(p) = w.tf_player(by) else { return };
    if let Ok(slot) = usize::try_from(p.active_slot)
        && let Some(x) = &p.weapons[slot]
    {
        *launcher =
            Launcher { owner: by, slot, classname: x.stats.classname.clone(), attributes: x.attributes.clone() };
    }
    if p.cond.crit_boosted() {
        state.crit_type = 2;
    }
    if let Some(e) = w.entity_mut(id) {
        e.team = team;
        e.owner = by;
        team_skin(e);
    }
}

/// `onDeflected`, after the velocity has been turned to `dir`.
pub fn deflected(w: &mut World, rules: &mut GameRules, id: i32, by: i32, dir: Vec3) {
    w.with_class::<Rocket, _>(id, |r, w| {
        take_over(w, id, by, &mut r.state, &mut r.launcher);
        r.state.deflected_by = by;
        r.state.deflected += 1;
    });
    w.with_class::<Arrow, _>(id, |a, w| {
        take_over(w, id, by, &mut a.state, &mut a.launcher);
        a.state.deflected_by = by;
        a.state.deflected += 1;
        a.deflected_by(w, id, by);
    });
    w.with_class::<EnergyBall, _>(id, |b, w| {
        take_over(w, id, by, &mut b.state, &mut b.launcher);
        b.state.deflected_by = by;
        b.state.deflected += 1;
    });
    w.with_class::<Jar, _>(id, |j, w| {
        let crit = j.state.crit_type;
        take_over(w, id, by, &mut j.state, &mut j.launcher);
        j.state.crit_type = crit;
        j.state.deflected_by = by;
        j.state.deflected += 1;
    });
    // A flare keeps its launcher.
    w.with_class::<Flare, _>(id, |f, w| {
        let mut launcher = f.launcher.clone();
        take_over(w, id, by, &mut f.state, &mut launcher);
        f.state.deflected_by = by;
        f.state.deflected += 1;
    });
    let Some(sticky) = w.class::<Pipebomb>(id).map(|p| p.sticky) else { return };
    if sticky {
        deflect_sticky(w, rules, id, by, dir);
        return;
    }
    w.with_class::<Pipebomb, _>(id, |p, w| {
        take_over(w, id, by, &mut p.state, &mut p.launcher);
        p.state.deflected_by = by;
        p.state.deflected += 1;
    });
}

/// The airblast's shove on a sticky (CTFGrenadePipebombProjectile::Deflected).
fn deflect_sticky(w: &mut World, rules: &mut GameRules, id: i32, by: i32, dir: Vec3) {
    let size = Vec3::new(
        grenade_launcher::HALF_EXTENT * 2.0,
        grenade_launcher::HALF_EXTENT * 2.0,
        grenade_launcher::HALF_EXTENT * 2.0,
    );
    let force = js::min(1000.0, damage_force(size, 90.0, 12.0));
    let info = DamageInfo {
        attacker: by,
        damage_type: DMG_SONIC,
        force: Vec3::new(dir.x * force, dir.y * force, dir.z * force),
        ..Default::default()
    };
    w.with_class::<Pipebomb, _>(id, |p, w| {
        p.damaged(w, rules, id, &info);
        p.deflected_time = w.curtime + PIPEBOMB_DEFLECT_RESET_TIME;
        p.state.deflected_by = by;
        p.state.deflected += 1;
    });
}
