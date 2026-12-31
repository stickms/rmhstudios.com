//! CBaseObject (`sim/buildings/base-object.ts`): placement, construction, upgrades, wrench work, disabling,
//! carrying, damage and destruction.

use super::super::conditions::tf_cond;
use super::super::damage_info::*;
use super::super::data::{
    self, OBJECT_INFO, ObjectInfo, building as tables, dispenser, sapper, sentry, teleporter, wrench,
};
use super::super::entity::*;
use super::super::rules::{GR_STATE_TEAM_WIN, GameRules};
use super::super::v::{angle_vectors, js};
use super::super::world::{EntityFilter, World};
use super::*;
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{DamageEvent, EffectEvent, EffectKind, HudEvent, ObjectEvent, SimEvent, SoundEvent};
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use std::any::Any;

pub const BASE_OBJECT_THINK_DELAY: f64 = 0.1;
pub const OBJECT_CONSTRUCTION_STARTINGHEALTH: f64 = 0.1;
pub const OBJECT_MAX_LEVEL: i32 = 3;
const PLASMA_DISABLE_TIME: f64 = 4.0;
const PLACEMENT_OBJECT_BOX: f64 = 24.0;
const PLACEMENT_OBJECT_BOX_DEPTH: f64 = 32.0;
const GIB_METAL_COST_FRACTION: f64 = 0.5;
const CUSTOM_PLASMA: i32 = 46;
const CUSTOM_PLASMA_CHARGED: i32 = 47;

/// objects.txt, by OBJ_*.
pub fn object_info(kind: i32) -> &'static ObjectInfo {
    let name = ["OBJ_DISPENSER", "OBJ_TELEPORTER", "OBJ_SENTRYGUN", "OBJ_ATTACHMENT_SAPPER"][kind.clamp(0, 3) as usize];
    &OBJECT_INFO[name]
}

/// What the object costs to place.
pub fn object_cost(kind: i32) -> i32 {
    let info = object_info(kind);
    (info.cost * info.cost_multiplier).trunc() as i32
}

/// The engine's think time: a think rounds to the nearest tick.
pub fn think_time(t: f64) -> f64 {
    ticks_to_time(time_to_ticks(t))
}

fn due(at: f64, now: f64) -> bool {
    at >= 0.0 && at <= now + 1e-9
}

pub fn class_can_build(class: i32, object_type: i32) -> bool {
    if object_type == OBJ_ATTACHMENT_SAPPER {
        return class == TF_CLASS_SPY;
    }
    class == TF_CLASS_ENGINEER && matches!(object_type, OBJ_SENTRYGUN | OBJ_DISPENSER | OBJ_TELEPORTER)
}

/// UTIL_AngleMod: into [0, 360).
pub fn angle_mod(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a < 0.0 {
        a += 360.0;
    }
    a
}

fn approach_angle(target: f64, mut value: f64, speed: f64) -> f64 {
    let delta = super::super::v::angle_normalize(target - value);
    let speed = speed.abs();
    if delta > speed {
        value += speed;
    } else if delta < -speed {
        value -= speed;
    } else {
        value = target;
    }
    value
}

/// What every building keeps (CBaseObject).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Obj {
    pub object_type: i32,
    pub object_mode: i32,
    pub level: i32,
    pub builder: i32,
    pub building: bool,
    pub placing: bool,
    pub carried: bool,
    pub sapped: bool,
    pub disabled: bool,
    pub build_progress: f64,
    pub total_construction_time: f64,
    pub upgrade_metal: i32,
    pub build_mins: Vec3,
    pub build_maxs: Vec3,
    pub build_origin: Vec3,
    pub build_center_of_mass: Vec3,
    pub build_forward: Vec3,
    pub build_distance: f64,
    pub placement_ok: bool,
    pub desired_build_rotations: i32,
    pub current_build_rotation: f64,
    pub construction_time_left: f64,
    /// Wrench boosts: (player, value, expiry), in the order they first hit.
    pub constructors: Vec<(i32, f64, f64)>,
    pub upgrade_metal_required: i32,
    pub upgrading: bool,
    pub upgrade_complete_time: f64,
    pub highest_level: i32,
    pub carry_deploy: bool,
    pub carry_deploy_time: f64,
    pub health_on_pickup: f64,
    pub plasma_disabled: bool,
    pub plasma_disable_time: f64,
    pub sapper_id: i32,
    pub dying: bool,
    pub kills: u32,
    pub assists: u32,
    pub map_placed: bool,
    pub(super) base_next_think: f64,
    pub(super) context_next_think: f64,
    pub(super) spawned_once: bool,
}

/// Each kind's own state.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Sentry(Sentry),
    Dispenser(Dispenser),
    Teleporter(Teleporter),
    Sapper(Sapper),
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Building {
    pub o: Obj,
    pub kind: Kind,
}

impl Building {
    pub fn new(object_type: i32) -> Self {
        let kind = match object_type {
            OBJ_DISPENSER => Kind::Dispenser(Dispenser::default()),
            OBJ_TELEPORTER => Kind::Teleporter(Teleporter::default()),
            OBJ_SENTRYGUN => Kind::Sentry(Sentry::default()),
            _ => Kind::Sapper(Sapper::default()),
        };
        let o = Obj {
            object_type,
            object_mode: 0,
            level: 1,
            builder: NO_ENTITY,
            building: false,
            placing: false,
            carried: false,
            sapped: false,
            disabled: false,
            build_progress: 0.0,
            total_construction_time: 10.0,
            upgrade_metal: 0,
            build_mins: Vec3::ZERO,
            build_maxs: Vec3::ZERO,
            build_origin: Vec3::ZERO,
            build_center_of_mass: Vec3::ZERO,
            build_forward: Vec3::ZERO,
            build_distance: 0.0,
            placement_ok: false,
            desired_build_rotations: 0,
            current_build_rotation: 0.0,
            construction_time_left: 0.0,
            constructors: Vec::new(),
            upgrade_metal_required: 0,
            upgrading: false,
            upgrade_complete_time: 0.0,
            highest_level: 1,
            carry_deploy: false,
            carry_deploy_time: 0.0,
            health_on_pickup: 0.0,
            plasma_disabled: false,
            plasma_disable_time: 0.0,
            sapper_id: NO_ENTITY,
            dying: false,
            kills: 0,
            assists: 0,
            map_placed: false,
            base_next_think: -1.0,
            context_next_think: -1.0,
            spawned_once: false,
        };
        Self { o, kind }
    }

    pub fn base_health(&self) -> f64 {
        match self.o.object_type {
            OBJ_DISPENSER => dispenser::BASE_HEALTH,
            OBJ_TELEPORTER => teleporter::BASE_HEALTH,
            OBJ_SENTRYGUN => sentry::BASE_HEALTH,
            _ => sapper::HEALTH,
        }
    }

    pub fn hull(&self) -> (Vec3, Vec3) {
        match self.o.object_type {
            OBJ_DISPENSER => (dispenser::MINS, dispenser::MAXS),
            OBJ_TELEPORTER => (teleporter::MINS, teleporter::MAXS),
            OBJ_SENTRYGUN => (sentry::MINS, sentry::MAXS),
            _ => (Vec3::ZERO, Vec3::new(1.0, 1.0, 1.0)),
        }
    }

    pub fn kill_icon(&self) -> &'static str {
        match self.o.object_type {
            OBJ_DISPENSER => "obj_dispenser",
            OBJ_TELEPORTER => "obj_teleporter",
            OBJ_SENTRYGUN => ["obj_sentrygun", "obj_sentrygun", "obj_sentrygun2", "obj_sentrygun3"]
                [self.o.level.clamp(0, 3) as usize],
            _ => "obj_attachment_sapper",
        }
    }
}

impl Class for Building {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        core.flags |= FL_OBJECT;
        core.solid = SOLID_BBOX;
        core.contents = CONTENTS_SOLID | CONTENTS_MONSTER;
        core.collision_group = collision_group::TF_OBJECT;
        core.take_damage = DAMAGE_YES;
    }
    fn is_base_object(&self) -> bool {
        true
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(match self.o.object_type {
            OBJ_SENTRYGUN => 128,
            OBJ_DISPENSER => 129,
            OBJ_TELEPORTER => 130,
            _ => 131,
        })
    }
    fn net_field_in(&self, world: &World, _: Option<&GameRules>, core: &EntityCore, name: &str) -> NetValue {
        net_field(world, self, core, name)
    }
    fn transmits_to(&self, player: i32) -> bool {
        !self.o.placing || player == self.o.builder
    }
    // Triggers: the dispenser's box and the teleporter's pad.
    fn wants_toucher(&self, world: &World, _: i32, other: i32) -> bool {
        world.is_player(other)
    }
    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        match &self.kind {
            Kind::Dispenser(d) => super::dispenser::touches_box(d, mins, maxs),
            Kind::Teleporter(_) => super::teleporter::touches_box(world, id, mins, maxs),
            _ => false,
        }
    }
}

fn net_field(world: &World, b: &Building, core: &EntityCore, name: &str) -> NetValue {
    let n = |v: f64| NetValue::Num(v);
    let u = |v: i32| NetValue::Num(f64::from(v));
    let flag = NetValue::Bool;
    let o = &b.o;
    match name {
        "objectType" => u(o.object_type),
        "objectMode" => u(o.object_mode),
        "level" => u(o.level),
        "health" => n(js::max(0.0, core.health.ceil())),
        "maxHealth" => n(core.max_health),
        "buildProgress" => n(o.build_progress),
        "building" => flag(o.building),
        "placing" => flag(o.placing),
        "carried" => flag(o.carried),
        "sapped" => flag(o.sapped),
        "disabled" => flag(o.disabled),
        "upgradeMetal" => u(o.upgrade_metal),
        "highestLevel" => u(o.highest_level),
        "upgradeMetalRequired" => u(o.upgrade_metal_required),
        "upgrading" => flag(o.upgrading),
        "upgradeProgress" => {
            let duration = object_info(o.object_type).upgrade_duration;
            let duration = if duration == 0.0 { 1.0 } else { duration };
            n(if o.upgrading {
                js::min(1.0, js::max(0.0, 1.0 - (o.upgrade_complete_time - world.curtime) / duration))
            } else {
                0.0
            })
        }
        "placementOk" => flag(o.placement_ok),
        "carryDeploy" => flag(o.carry_deploy),
        "buildRotation" => n(o.current_build_rotation),
        "kills" => n(f64::from(o.kills)),
        _ => match &b.kind {
            Kind::Sentry(s) => super::sentry::net_field(s, o, core, name),
            Kind::Dispenser(d) => super::dispenser::net_field(d, name),
            Kind::Teleporter(t) => super::teleporter::net_field(world, t, name),
            Kind::Sapper(s) => (name == "target").then(|| u(s.built_on)),
        }
        .unwrap_or_else(|| base_net_field(core, name)),
    }
}

// ── Access ──────────────────────────────────────────────────────────────────

impl World {
    /// The building in a slot, removed or not.
    pub fn building(&self, id: i32) -> Option<&Building> {
        self.class::<Building>(id)
    }

    pub fn building_mut(&mut self, id: i32) -> Option<&mut Building> {
        self.class_mut::<Building>(id)
    }

    /// A building that has not been removed.
    pub fn live_building(&self, id: i32) -> Option<&Building> {
        self.entity(id)?;
        self.building(id)
    }
}

/// `let o = obj!(w, id);`, or out of the function when there is no building.
macro_rules! obj {
    ($w:expr, $id:expr) => {
        match $w.building_mut($id) {
            Some(b) => &mut b.o,
            None => return Default::default(),
        }
    };
}

/// SDK: CBaseObject::ShouldCollide: under construction it is solid only to the enemy's movement.
pub fn should_collide(e: &EntityCore, group: i32, mask: u32) -> bool {
    if group != collision_group::PLAYER_MOVEMENT
        || e.collision_group == collision_group::TF_OBJECT_SOLIDTOPLAYERMOVEMENT
    {
        return true;
    }
    !(e.team == TF_TEAM_RED && mask & CONTENTS_REDTEAM == 0)
        && !(e.team == TF_TEAM_BLUE && mask & CONTENTS_BLUETEAM == 0)
}

pub(crate) fn start_touch(w: &mut World, id: i32, other: i32) {
    match w.building(id).map(|b| b.o.object_type) {
        Some(OBJ_DISPENSER) => super::dispenser::start_touch(w, id, other),
        Some(OBJ_TELEPORTER) => super::teleporter::start_touch(w, id, other),
        _ => {}
    }
}

pub(crate) fn touch(w: &mut World, id: i32, other: i32) {
    if w.building(id).is_some_and(|b| b.o.object_type == OBJ_TELEPORTER) {
        super::teleporter::touch(w, id, other);
    }
}

pub(crate) fn end_touch(w: &mut World, id: i32, other: i32) {
    match w.building(id).map(|b| b.o.object_type) {
        Some(OBJ_DISPENSER) => super::dispenser::end_touch(w, id, other),
        Some(OBJ_TELEPORTER) => super::teleporter::end_touch(w, id, other),
        _ => {}
    }
}

fn team_of(w: &World, id: i32) -> i32 {
    w.entity(id).map_or(0, |e| e.team)
}

pub(super) fn sound(w: &mut World, name: &str, entity: i32) {
    w.emit_sound(SoundEvent { name: name.into(), entity, ..Default::default() });
}

pub(super) fn particle(w: &mut World, system: &str, pos: Vec3) {
    w.emit_effect(EffectEvent { system: Some(system.into()), pos, ..Default::default() });
}

pub(super) fn object_event(w: &mut World, kind: &'static str, object: i32, object_type: i32, owner: i32) {
    w.events.push(SimEvent::Object(ObjectEvent { kind, object, object_type, owner, ..Default::default() }));
}

// ── Spawning ────────────────────────────────────────────────────────────────

pub(crate) fn spawn(w: &mut World, rules: &mut GameRules, id: i32) {
    w.base_spawn(rules, id);
    let Some(b) = w.building_mut(id) else { return };
    if !b.o.spawned_once {
        b.o.spawned_once = true;
        w.buildings.push(id);
    }
    if let Some(e) = w.entity_mut(id) {
        e.flags |= FL_OBJECT;
        e.solid = SOLID_BBOX;
        e.move_type = MOVETYPE_NONE;
    }
    respawn_object(w, id);
    // FirstSpawn.
    let now = w.curtime;
    let Some(b) = w.building_mut(id) else { return };
    b.o.upgrade_metal = 0;
    b.o.kills = 0;
    b.o.assists = 0;
    b.o.base_next_think = think_time(now + BASE_OBJECT_THINK_DELAY);
    let health = max_health_for_current_level(b);
    if let Some(e) = w.entity_mut(id) {
        e.max_health = health;
        e.health = health;
    }
    schedule_think(w, id);
}

/// CBaseObject::Spawn, run again when a carried building is placed.
pub fn respawn_object(w: &mut World, id: i32) {
    let Some(b) = w.building_mut(id) else { return };
    let (mins, maxs) = b.hull();
    let kind = b.o.object_type;
    let info = object_info(kind);
    b.o.sapped = false;
    b.o.sapper_id = NO_ENTITY;
    b.o.desired_build_rotations = 0;
    b.o.current_build_rotation = 0.0;
    b.o.level = 1;
    b.o.upgrade_metal_required = info.upgrade_cost as i32;
    if let Some(e) = w.entity_mut(id) {
        e.mins = mins;
        e.maxs = maxs;
        e.collision_group = if info.solid_to_player_movement {
            collision_group::TF_OBJECT_SOLIDTOPLAYERMOVEMENT
        } else {
            collision_group::TF_OBJECT
        };
        e.take_damage = DAMAGE_YES;
    }
    match kind {
        OBJ_SENTRYGUN => super::sentry::respawned(w, id),
        OBJ_DISPENSER => super::dispenser::respawned(w, id),
        OBJ_TELEPORTER => super::teleporter::respawned(w, id),
        _ => super::sapper::respawned(w, id),
    }
}

pub(crate) fn on_remove(w: &mut World, id: i32) {
    let Some(kind) = w.building(id).map(|b| b.o.object_type) else { return };
    match kind {
        OBJ_DISPENSER => super::dispenser::removed(w, id),
        OBJ_TELEPORTER => super::teleporter::removed(w, id),
        OBJ_ATTACHMENT_SAPPER => super::sapper::removed(w, id),
        _ => {}
    }
    w.buildings.retain(|&b| b != id);
    // A sapper goes with its building.
    let sapper = w.building(id).map_or(NO_ENTITY, |b| b.o.sapper_id);
    if sapper != NO_ENTITY {
        w.remove(sapper);
        if let Some(b) = w.building_mut(id) {
            b.o.sapper_id = NO_ENTITY;
        }
    }
}

// ── Health and levels ───────────────────────────────────────────────────────

pub fn max_health_for_current_level(b: &Building) -> f64 {
    if b.o.object_type == OBJ_ATTACHMENT_SAPPER {
        return b.base_health();
    }
    data::building_max_health(b.base_health(), b.o.level)
}

/// A redeploying building cannot go above the health it was picked up with.
pub(super) fn set_health(w: &mut World, id: i32, mut health: f64) {
    let Some(b) = w.building(id) else { return };
    if b.o.carry_deploy && health > b.o.health_on_pickup {
        health = b.o.health_on_pickup;
    }
    if let Some(e) = w.entity_mut(id) {
        e.health = health;
    }
}

// ── Thinking ────────────────────────────────────────────────────────────────

pub(super) fn schedule_think(w: &mut World, id: i32) {
    let Some(b) = w.building(id) else { return };
    let mut t = b.o.base_next_think;
    if b.o.context_next_think >= 0.0 && (t < 0.0 || b.o.context_next_think < t) {
        t = b.o.context_next_think;
    }
    if let Some(e) = w.entity_mut(id) {
        e.next_think = t;
    }
}

pub(super) fn set_context_think_in(w: &mut World, id: i32, seconds: f64) {
    let at = think_time(w.curtime + seconds);
    let o = obj!(w, id);
    o.context_next_think = at;
    schedule_think(w, id);
}

pub(crate) fn think(w: &mut World, rules: &mut GameRules, id: i32) {
    let now = w.curtime;
    let Some(b) = w.live_building(id) else { return };
    if due(b.o.base_next_think, now) {
        obj!(w, id).base_next_think = think_time(now + BASE_OBJECT_THINK_DELAY);
        base_object_think(w, rules, id);
        if w.entity(id).is_none() {
            return;
        }
    }
    let Some(b) = w.building(id) else { return };
    if due(b.o.context_next_think, now) {
        let kind = b.o.object_type;
        obj!(w, id).context_next_think = -1.0;
        match kind {
            OBJ_SENTRYGUN => super::sentry::context_think(w, rules, id),
            OBJ_DISPENSER => super::dispenser::context_think(w, id),
            OBJ_TELEPORTER => super::teleporter::context_think(w, rules, id),
            _ => super::sapper::context_think(w, rules, id),
        }
        if w.entity(id).is_none() {
            return;
        }
    }
    schedule_think(w, id);
}

fn base_object_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let now = w.curtime;
    let o = obj!(w, id);
    if o.plasma_disabled && now > o.plasma_disable_time {
        o.plasma_disabled = false;
    }
    if !check_builder(w, rules, id) {
        return;
    }
    let disabled = should_be_disabled(w, rules, id);
    set_disabled(w, id, disabled);
    let Some(b) = w.building(id) else { return };
    let o = &b.o;
    if o.placing {
        update_desired_build_rotation(w, id, BASE_OBJECT_THINK_DELAY);
        return;
    }
    if o.carried {
        let builder = o.builder;
        if let Some(origin) = w.tf_player(builder).and_then(|_| w.entity(builder)).map(|e| e.origin)
            && let Some(e) = w.entity_mut(id)
        {
            e.origin = origin;
        }
        return;
    }
    if o.building {
        let max = w.entity(id).map_or(0.0, |e| e.max_health);
        let amount = (max - OBJECT_CONSTRUCTION_STARTINGHEALTH) / o.total_construction_time * BASE_OBJECT_THINK_DELAY;
        construct(w, id, amount);
        return;
    }
    if o.upgrading {
        if now > o.upgrade_complete_time {
            finish_upgrading(w, id);
        }
    } else if o.level < o.highest_level {
        start_upgrading(w, id);
    } else {
        obj!(w, id).carry_deploy = false;
    }
}

/// The builder is still entitled to the building. False when it is gone.
fn check_builder(w: &mut World, rules: &mut GameRules, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    let (map_placed, builder, kind, carried) = (b.o.map_placed, b.o.builder, b.o.object_type, b.o.carried);
    if map_placed {
        return true;
    }
    let Some((class, alive)) =
        w.tf_player(builder).map(|p| (p.player_class, p.life_state == super::super::rules::LIFE_ALIVE))
    else {
        if kind == OBJ_ATTACHMENT_SAPPER {
            w.remove(id);
        } else {
            detonate(w, rules, id);
        }
        return false;
    };
    if team_of(w, builder) != team_of(w, id) {
        detonate(w, rules, id);
        return false;
    }
    if !class_can_build(class, kind) {
        remove_object_quietly(w, id);
        return false;
    }
    if carried && !alive {
        let killer = super::super::player::recent_damager(w, builder, 0, 10.0).unwrap_or(builder);
        let info = DamageInfo {
            attacker: killer,
            inflictor: killer,
            damage_type: DMG_GENERIC,
            custom_kill: TF_DMG_CUSTOM_CARRIED_BUILDING,
            position: w.entity(id).map_or(Vec3::ZERO, |e| e.origin),
            ..Default::default()
        };
        drop_carried_object(w, id);
        on_killed(w, rules, id, &info);
        return false;
    }
    true
}

// ── Placement ───────────────────────────────────────────────────────────────

pub fn start_placement(w: &mut World, id: i32, player: i32) {
    let team = team_of(w, player);
    let is_player = w.tf_player(player).is_some();
    let o = obj!(w, id);
    o.placing = true;
    o.building = false;
    if is_player {
        o.builder = player;
    }
    let kind = o.object_type;
    if let Some(e) = w.entity_mut(id) {
        e.solid_flags |= FSOLID_NOT_SOLID;
        if is_player {
            e.owner = player;
            e.team = team;
        }
        e.effects &= !EF_NODRAW;
    }
    let Some(e) = w.entity(id) else { return };
    let (mins, maxs, team) = (e.mins, e.maxs, e.team);
    let o = obj!(w, id);
    o.build_mins = Vec3::new(mins.x - 4.0, mins.y - 4.0, mins.z);
    o.build_maxs = Vec3::new(maxs.x + 4.0, maxs.y + 4.0, maxs.z);
    if let Some(e) = w.entity_mut(id) {
        e.skin = if team == TF_TEAM_RED { 0.0 } else { 1.0 };
    }
    if kind == OBJ_ATTACHMENT_SAPPER {
        super::sapper::start_placement(w, id);
    }
}

pub fn rotate_build_angles(w: &mut World, id: i32) {
    let o = obj!(w, id);
    o.desired_build_rotations = (o.desired_build_rotations + 1) % 4;
}

fn update_desired_build_rotation(w: &mut World, id: i32, dt: f64) {
    let o = obj!(w, id);
    o.current_build_rotation = approach_angle(
        f64::from(90 * o.desired_build_rotations),
        o.current_build_rotation,
        tables::BLUEPRINT_ROTATION_SPEED * dt,
    );
}

/// Finds a spot, validates it and moves the blueprint there.
pub fn update_placement(w: &mut World, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    if b.o.object_type == OBJ_ATTACHMENT_SAPPER {
        return super::sapper::update_attachment_placement(w, id, None);
    }
    let ok = is_placement_pos_valid(w, id);
    let Some(b) = w.building_mut(id) else { return ok };
    b.o.placement_ok = ok;
    let origin = b.o.build_origin;
    if let Some(e) = w.entity_mut(id) {
        e.origin = origin;
    }
    ok
}

/// The map and the brush entities, never boxes.
pub(super) fn brush_filter(w: &World, id: i32) -> impl Fn(i32, u32) -> bool + '_ {
    move |other, mask| {
        if other == WORLD_ENTITY || w.entity(other).is_none() {
            return true;
        }
        if other == id || w.is_base_object(other) || w.is_player(other) {
            return false;
        }
        w.with_volume(other, |c| c.should_collide(collision_group::PLAYER_MOVEMENT, mask)).unwrap_or(true)
    }
}

fn calculate_placement_pos(w: &mut World, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    let (builder, rotation, build_mins, build_maxs) =
        (b.o.builder, b.o.current_build_rotation, b.o.build_mins, b.o.build_maxs);
    let Some(eye_yaw) = w.tf_player(builder).map(|p| p.eye_angles.y) else { return false };
    let Some(player) = w.entity(builder) else { return false };
    let (player_mins, player_maxs, center) = (player.mins, player.maxs, player.world_space_center());
    let yaw = eye_yaw;
    if let Some(e) = w.entity_mut(id) {
        e.angles = Vec3::new(0.0, yaw + rotation, 0.0);
    }
    let forward = angle_vectors(Vec3::new(0.0, yaw, 0.0)).0;

    let obj_rx = js::max(build_mins.x.abs(), build_maxs.x.abs());
    let obj_ry = js::max(build_mins.y.abs(), build_maxs.y.abs());
    let pl_rx = js::max(player_mins.x.abs(), player_maxs.x.abs());
    let pl_ry = js::max(player_mins.y.abs(), player_maxs.y.abs());
    let distance = js::hypot(&[obj_rx, obj_ry]) + js::hypot(&[pl_rx, pl_ry]) + 4.0;
    let mut bo =
        Vec3::new(center.x + forward.x * distance, center.y + forward.y * distance, center.z + forward.z * distance);

    let dim_x = build_maxs.x - build_mins.x;
    let dim_y = build_maxs.y - build_mins.y;
    let dim_z = build_maxs.z - build_mins.z;
    let (half_x, half_y, half_z) = (dim_x * 0.5, dim_y * 0.5, dim_z * 0.5);
    // Where the blueprint sits while invalid.
    let error = Vec3::new(bo.x - half_x - build_mins.x, bo.y - half_y - build_mins.y, bo.z - half_z - build_mins.z);

    let half_xy = Vec3::new(half_x, half_y, 0.0);
    let neg_half_xy = Vec3::new(-half_x, -half_y, 0.0);
    let half_player_z = (player_maxs.z - player_mins.z) * 0.5;
    let box_top_z = center.z + half_player_z + dim_z;
    let box_bottom_z = center.z - half_player_z - dim_z;

    let found = {
        let filter = brush_filter(w, id);
        let mut tr = TraceResult::default();
        // Sweep the footprint down to find the ground, starting lower when the top is in something.
        let iterations = 8;
        let mut top_z = box_top_z;
        let top_z_inc = (box_bottom_z - box_top_z) / f64::from(iterations - 1);
        let mut bottom_z = 0.0;
        let mut it = 0;
        let mut ok = true;
        while it < iterations {
            let a = Vec3::new(bo.x, bo.y, top_z);
            let b = Vec3::new(bo.x, bo.y, box_bottom_z);
            w.trace_hull(a, b, neg_half_xy, half_xy, MASK_PLAYERSOLID_BRUSHONLY, Some(&filter), &mut tr);
            bottom_z = tr.end_pos.z;
            if tr.fraction == 1.0 {
                ok = false;
                break;
            }
            if top_z - bottom_z > dim_z && !tr.start_solid {
                break;
            }
            top_z += top_z_inc;
            it += 1;
        }
        ok = ok && it != iterations && (top_z - bottom_z >= dim_z);
        ok = ok && !(tr.entity > 0 && w.entity(tr.entity).is_some_and(|e| e.classname == "func_tracktrain"));
        // Not too steep: every corner finds ground close below.
        let corner = |x_off: f64, y_off: f64| {
            let a = Vec3::new(bo.x + x_off, bo.y + y_off, bottom_z + 2.0);
            let b = Vec3::new(a.x, a.y, a.z - tables::GROUND_CLEARANCE);
            let mut tr = TraceResult::default();
            w.trace_line(a, b, MASK_PLAYERSOLID_BRUSHONLY, Some(&filter), &mut tr);
            if tr.fraction < 1.0 {
                let n = tr.plane.normal;
                let len = js::hypot(&[n.x, n.y, n.z]);
                let len = if len == 0.0 { 1.0 } else { len };
                if n.z / len < 0.65 {
                    return false;
                }
            }
            !tr.start_solid && tr.fraction < 1.0
        };
        (ok && corner(-half_x, -half_y) && corner(half_x, half_y) && corner(half_x, -half_y) && corner(-half_x, half_y))
            .then_some(bottom_z)
    };

    let o = match w.building_mut(id) {
        Some(b) => &mut b.o,
        None => return false,
    };
    o.build_forward = forward;
    o.build_distance = distance;
    let Some(bottom_z) = found else {
        o.build_origin = error;
        return false;
    };
    bo.x = bo.x - half_x - build_mins.x;
    bo.y = bo.y - half_y - build_mins.y;
    bo.z = bottom_z - build_mins.z;
    o.build_origin = bo;
    o.build_center_of_mass = Vec3::new(bo.x, bo.y, bo.z + half_z);
    true
}

/// IsTakingTriggerHurtDamageAtPoint.
fn taking_trigger_hurt_at(w: &World, p: Vec3) -> bool {
    w.find_by_classname("trigger_hurt").into_iter().any(|i| {
        w.class::<super::super::triggers::TriggerHurt>(i)
            .is_some_and(|h| !h.base.disabled && h.damage > 0.0 && w.point_in_brush_entity(i, p))
    })
}

/// No-build brushes, trigger_hurt and respawn rooms.
fn estimate_valid_build_pos(w: &World, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    let (origin, com, kind, team) = (b.o.build_origin, b.o.build_center_of_mass, b.o.object_type, team_of(w, id));
    !(w.in_no_build_zone(origin, kind, team)
        || w.in_no_build_zone(com, kind, team)
        || taking_trigger_hurt_at(w, origin)
        || taking_trigger_hurt_at(w, com)
        || w.point_in_respawn_room(None, origin)
        || w.point_in_respawn_room(None, com))
}

fn boxes_overlap(e: &EntityCore, mins: Vec3, maxs: Vec3) -> bool {
    mins.x < e.origin.x + e.maxs.x
        && maxs.x > e.origin.x + e.mins.x
        && mins.y < e.origin.y + e.maxs.y
        && maxs.y > e.origin.y + e.mins.y
        && mins.z < e.origin.z + e.maxs.z
        && maxs.z > e.origin.z + e.mins.z
}

fn is_placement_pos_valid(w: &mut World, id: i32) -> bool {
    if !calculate_placement_pos(w, id) {
        return false;
    }
    let Some(b) = w.building(id) else { return false };
    let (builder, origin, build_maxs, kind) = (b.o.builder, b.o.build_origin, b.o.build_maxs, b.o.object_type);
    if w.tf_player(builder).is_none() || !estimate_valid_build_pos(w, id) {
        return false;
    }
    let Some(e) = w.entity(id) else { return false };
    let (mins, maxs) = (e.mins, e.maxs);
    // The whole object fits: players and other buildings count.
    let mut tr = TraceResult::default();
    {
        let f = EntityFilter { pass: Some(id), group: collision_group::PLAYER, ..Default::default() };
        let filter = |o: i32, mask: u32| w.should_hit(&f, o, mask);
        w.trace_hull(origin, origin, mins, maxs, MASK_SOLID, Some(&filter), &mut tr);
    }
    if tr.fraction < 1.0 || tr.start_solid {
        return false;
    }
    // The builder can see the spot.
    let eye = super::super::player::eye_position(w, builder);
    let to = Vec3::new(origin.x, origin.y, origin.z + build_maxs.z * 0.5);
    {
        let filter = brush_filter(w, id);
        let small = Vec3::new(2.0, 2.0, 2.0);
        w.trace_hull(eye, to, Vec3::new(-2.0, -2.0, -2.0), small, MASK_PLAYERSOLID_BRUSHONLY, Some(&filter), &mut tr);
    }
    if tr.fraction < 1.0 {
        return false;
    }
    // Not on top of another building.
    let lo = Vec3::new(
        origin.x - PLACEMENT_OBJECT_BOX,
        origin.y - PLACEMENT_OBJECT_BOX,
        origin.z - PLACEMENT_OBJECT_BOX_DEPTH,
    );
    let hi =
        Vec3::new(origin.x + PLACEMENT_OBJECT_BOX, origin.y + PLACEMENT_OBJECT_BOX, origin.z + PLACEMENT_OBJECT_BOX);
    for &i in &w.buildings {
        let (Some(e), Some(other)) = (w.entity(i), w.building(i)) else { continue };
        let o = &other.o;
        if i == id || o.placing || o.carried || o.object_type == OBJ_ATTACHMENT_SAPPER {
            continue;
        }
        if boxes_overlap(e, lo, hi) {
            return false;
        }
    }
    if kind == OBJ_TELEPORTER {
        return super::teleporter::fits_a_player(w, id);
    }
    true
}

// ── Construction ────────────────────────────────────────────────────────────

/// Charges the builder, or redeploys a carried building. False (and the blueprint is gone) when he cannot pay.
pub fn start_building(w: &mut World, id: i32, builder: i32) -> bool {
    let now = w.curtime;
    let team = team_of(w, builder);
    let Some(b) = w.building(id) else { return false };
    let (carried, kind) = (b.o.carried, b.o.object_type);
    if w.tf_player(builder).is_some() {
        if !carried {
            let cost = object_cost(kind);
            let Some(p) = w.tf_player_mut(builder) else { return false };
            if cost > p.ammo[super::super::weapon::TF_AMMO_METAL] {
                let mut hud = HudEvent { kind: "center", key: "#TF_Not_Enough_Resources".into(), ..Default::default() };
                hud.recipients.to = Some(builder);
                w.events.push(SimEvent::Hud(hud));
                w.remove(id);
                return false;
            }
            p.ammo[super::super::weapon::TF_AMMO_METAL] -= cost;
        } else if let Some(b) = w.building_mut(id) {
            b.o.carried = false;
            b.o.carry_deploy = true;
            b.o.carry_deploy_time = now;
        }
        if let Some(b) = w.building_mut(id) {
            b.o.builder = builder;
        }
        if let Some(e) = w.entity_mut(id) {
            e.owner = builder;
            e.team = team;
        }
    }
    let Some(b) = w.building_mut(id) else { return false };
    b.o.placing = false;
    b.o.building = true;
    let health = if b.o.carry_deploy { b.o.health_on_pickup } else { OBJECT_CONSTRUCTION_STARTINGHEALTH };
    b.o.build_progress = 0.0;
    b.o.total_construction_time = object_info(kind).build_time;
    b.o.construction_time_left = b.o.total_construction_time;
    let origin = b.o.build_origin;
    if let Some(e) = w.entity_mut(id) {
        e.take_damage = DAMAGE_YES;
        e.health = health;
        e.render_alpha = 255.0;
        e.solid_flags &= !FSOLID_NOT_SOLID;
        e.effects &= !EF_NODRAW;
        e.origin = origin;
    }
    match kind {
        OBJ_SENTRYGUN => super::sentry::start_building(w, id),
        OBJ_DISPENSER => super::dispenser::start_building(w, id),
        OBJ_TELEPORTER => super::teleporter::start_building(w, id),
        _ => {}
    }
    true
}

/// A wrench hit adds its construction value for a while.
fn on_construction_hit(w: &mut World, id: i32, player: i32, value: f64) {
    let expire = w.curtime + wrench::CONSTRUCTION_HIT_DURATION;
    let o = obj!(w, id);
    match o.constructors.iter_mut().find(|c| c.0 == player) {
        Some(c) => c.2 = expire,
        None => o.constructors.push((player, value, expire)),
    }
    let Some(center) = w.entity(id).map(EntityCore::world_space_center) else { return };
    particle(w, "nutsnbolts_build", center);
}

/// A redeployed sentry builds three times as fast, a dispenser or teleporter four.
fn redeploy_build_bonus(kind: i32, redeploy: bool) -> f64 {
    match (redeploy, kind) {
        (true, OBJ_SENTRYGUN) => 2.0,
        (true, OBJ_DISPENSER | OBJ_TELEPORTER) => 3.0,
        _ => 0.0,
    }
}

fn construction_multiplier(w: &mut World, id: i32) -> f64 {
    let now = w.curtime;
    let mut mult = 1.0;
    let Some(b) = w.building_mut(id) else { return mult };
    b.o.constructors.retain(|c| {
        let live = c.2 >= now;
        if live {
            mult += c.1;
        }
        live
    });
    let (builder, kind, redeploy) = (b.o.builder, b.o.object_type, b.o.carry_deploy);
    if w.tf_player(builder).is_some() {
        mult += redeploy_build_bonus(kind, redeploy);
    }
    mult
}

/// Builds or heals by `amount`; true once built or whole.
fn construct(w: &mut World, id: i32, amount: f64) -> bool {
    let h = amount * construction_multiplier(w, id);
    if h == 0.0 || h.is_nan() {
        return false;
    }
    let Some((health, max)) = w.entity(id).map(|e| (e.health, e.max_health)) else { return false };
    let Some(b) = w.building(id) else { return false };
    if b.o.building {
        let rate = (max - OBJECT_CONSTRUCTION_STARTINGHEALTH) / b.o.total_construction_time;
        let t = (h / rate).abs();
        let Some(b) = w.building_mut(id) else { return false };
        b.o.construction_time_left = js::min(b.o.total_construction_time, js::max(0.0, b.o.construction_time_left - t));
        b.o.build_progress = js::min(1.0, js::max(0.0, 1.0 - b.o.construction_time_left / b.o.total_construction_time));
        let done = b.o.construction_time_left <= 1e-6;
        set_health(w, id, js::min(max, health + h));
        // Float steps that land a hair under the maximum count as it.
        if w.entity(id).is_some_and(|e| max - e.health < 1e-6) {
            set_health(w, id, max);
        }
        if done {
            finished_building(w, id);
            return true;
        }
        return false;
    }
    if health >= max {
        return true;
    }
    set_health(w, id, js::min(max, js::max(1.0, health + h)));
    w.entity(id).is_some_and(|e| e.health == max)
}

fn finished_building(w: &mut World, id: i32) {
    let Some(b) = w.building_mut(id) else { return };
    b.o.building = false;
    b.o.build_progress = 1.0;
    let (kind, builder) = (b.o.object_type, b.o.builder);
    if let Some(e) = w.entity_mut(id) {
        e.collision_group = if object_info(kind).solid_to_player_movement {
            collision_group::TF_OBJECT_SOLIDTOPLAYERMOVEMENT
        } else {
            collision_group::TF_OBJECT
        };
    }
    object_event(w, "built", id, kind, builder);
    match kind {
        OBJ_SENTRYGUN => super::sentry::go_active(w, id),
        OBJ_DISPENSER => super::dispenser::go_active(w, id),
        OBJ_TELEPORTER => super::teleporter::go_active(w, id),
        _ => super::sapper::go_active(w, id),
    }
    update_disabled_state(w, id);
}

// ── Upgrades ────────────────────────────────────────────────────────────────

fn can_be_upgraded(w: &World, id: i32, player: i32) -> bool {
    let (Some(b), Some(p)) = (w.building(id), w.tf_player(player)) else { return false };
    b.o.object_type != OBJ_ATTACHMENT_SAPPER
        && !b.o.upgrading
        && class_can_build(p.player_class, b.o.object_type)
        && b.o.level < OBJECT_MAX_LEVEL
}

pub(super) fn check_upgrade_on_hit(w: &mut World, rules: &GameRules, id: i32, player: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    if b.o.carry_deploy || !can_be_upgraded(w, id, player) {
        return false;
    }
    let (required, have) = (b.o.upgrade_metal_required, b.o.upgrade_metal);
    let per_hit = (tables::UPGRADE_METAL_PER_HIT * if rules.in_setup { 2.0 } else { 1.0 }) as i32;
    let Some(p) = w.tf_player_mut(player) else { return false };
    let metal = p.ammo[super::super::weapon::TF_AMMO_METAL];
    let mut add = per_hit.min(metal);
    if add > required - have {
        add = required - have;
    }
    p.ammo[super::super::weapon::TF_AMMO_METAL] -= add;
    let Some(b) = w.building_mut(id) else { return false };
    b.o.upgrade_metal += add;
    if b.o.upgrade_metal >= b.o.upgrade_metal_required {
        start_upgrading(w, id);
        obj!(w, id).upgrade_metal = 0;
    }
    add > 0
}

fn start_upgrading(w: &mut World, id: i32) {
    let now = w.curtime;
    let Some(b) = w.building_mut(id) else { return };
    b.o.level += 1;
    if b.o.highest_level < b.o.level {
        b.o.highest_level = b.o.level;
    }
    let (kind, builder, redeploy) = (b.o.object_type, b.o.builder, b.o.carry_deploy);
    let max = max_health_for_current_level(b);
    let info = object_info(kind);
    b.o.upgrading = true;
    b.o.upgrade_complete_time = now + info.upgrade_duration;
    if !redeploy && let Some(e) = w.entity_mut(id) {
        e.max_health = max;
        e.health = max;
    }
    if let Some(s) = info.upgrade_sound.as_deref().filter(|s| !s.is_empty()) {
        sound(w, s, id);
    }
    object_event(w, "upgraded", id, kind, builder);
    match kind {
        OBJ_SENTRYGUN => super::sentry::start_upgrading(w, id),
        OBJ_DISPENSER => super::dispenser::start_upgrading(w, id),
        OBJ_TELEPORTER => super::teleporter::start_upgrading(w, id),
        _ => {}
    }
}

fn finish_upgrading(w: &mut World, id: i32) {
    let Some(b) = w.building_mut(id) else { return };
    b.o.upgrading = false;
    let kind = b.o.object_type;
    if let Some(s) = object_info(kind).upgrade_sound.as_deref().filter(|s| !s.is_empty()) {
        sound(w, s, id);
    }
    match kind {
        OBJ_SENTRYGUN => super::sentry::finish_upgrading(w, id),
        OBJ_DISPENSER => super::dispenser::finish_upgrading(w, id),
        OBJ_TELEPORTER => super::teleporter::finish_upgrading(w, id),
        _ => {}
    }
}

// ── Wrench work ─────────────────────────────────────────────────────────────

/// A friendly wrench hit: damages a sapper, speeds construction, or repairs, upgrades and refills. True when
/// the hit did work.
pub fn on_wrench_hit(
    w: &mut World,
    rules: &mut GameRules,
    id: i32,
    player: i32,
    slot: usize,
    hit: Option<Vec3>,
) -> bool {
    let Some(b) = w.live_building(id) else { return false };
    let (placing, carried, sapped, sapper_id, upgrading, building) =
        (b.o.placing, b.o.carried, b.o.sapped, b.o.sapper_id, b.o.upgrading, b.o.building);
    if w.tf_player(player).is_none() || placing || carried {
        return false;
    }
    if sapped {
        let Some(before) = w.entity(sapper_id).filter(|_| w.is_base_object(sapper_id)).map(|e| e.health) else {
            return false;
        };
        let x = w.tf_player(player).and_then(|p| p.weapons[slot].as_ref());
        let info = DamageInfo {
            attacker: player,
            inflictor: player,
            damage: wrench::SAPPER_DAMAGE,
            damage_type: DMG_CLUB,
            custom_kill: TF_DMG_WRENCH_FIX,
            weapon_id: x.map_or(0, |x| x.stats.weapon_id),
            weapon_def_index: x.map_or(-1, |x| x.stats.defindex),
            kill_icon: x.map_or_else(|| "wrench".into(), |x| x.stats.kill_icon.clone()),
            position: w.entity(sapper_id).map_or(Vec3::ZERO, EntityCore::world_space_center),
            ..Default::default()
        };
        w.apply_damage(rules, sapper_id, &info);
        return w.entity(sapper_id).is_none_or(|e| e.health != before);
    }
    if !upgrading && building {
        on_construction_hit(w, id, player, wrench::CONSTRUCTION_VALUE);
        return true;
    }
    wrench_work(w, rules, id, player, hit)
}

fn wrench_work(w: &mut World, rules: &mut GameRules, id: i32, player: i32, hit: Option<Vec3>) -> bool {
    if w.building(id).is_some_and(|b| b.o.object_type == OBJ_SENTRYGUN) {
        return super::sentry::wrench_work(w, rules, id, player, hit);
    }
    let repaired = command_repair(w, id, player, wrench::REPAIR_PER_HIT, 1.0) > 0.0;
    let mut upgraded = false;
    if !repaired {
        upgraded = check_upgrade_on_hit(w, rules, id, player);
        if upgraded && w.building(id).is_some_and(|b| b.o.object_type == OBJ_TELEPORTER) {
            super::teleporter::copy_to_match(w, id);
        }
    }
    do_wrench_hit_effect(w, id, hit, repaired, upgraded);
    repaired || upgraded
}

pub(super) fn do_wrench_hit_effect(w: &mut World, id: i32, hit: Option<Vec3>, repair: bool, upgrade: bool) {
    if !repair && !upgrade {
        return;
    }
    let Some(pos) = hit.or_else(|| w.entity(id).map(EntityCore::world_space_center)) else { return };
    particle(w, if repair { "nutsnbolts_repair" } else { "nutsnbolts_upgrade" }, pos);
}

/// The Rescue Ranger's claw: 4 health a metal (the teleporter keeps its own rate).
pub(crate) fn arrow_repair(w: &mut World, id: i32, player: i32, amount: f64) -> f64 {
    if w.building(id).is_some_and(|b| b.o.object_type == OBJ_TELEPORTER) {
        return super::teleporter::command_repair(w, id, player, amount, 1.0);
    }
    repair(w, id, player, amount, 1.0, 4.0)
}

/// Up to `amount × mod` health for metal. Returns the health added.
pub(super) fn command_repair(w: &mut World, id: i32, player: i32, amount: f64, modifier: f64) -> f64 {
    if w.building(id).is_some_and(|b| b.o.object_type == OBJ_TELEPORTER) {
        return super::teleporter::command_repair(w, id, player, amount, modifier);
    }
    repair(w, id, player, amount, modifier, tables::REPAIR_HEALTH_PER_METAL)
}

pub(super) fn repair(w: &mut World, id: i32, player: i32, amount: f64, modifier: f64, ratio: f64) -> f64 {
    let Some(b) = w.building(id) else { return 0.0 };
    let (carry_deploy, pickup) = (b.o.carry_deploy, b.o.health_on_pickup);
    if b.o.building || b.o.placing || b.o.carried {
        return 0.0;
    }
    let Some((health, max_health)) = w.entity(id).map(|e| (e.health, e.max_health)) else { return 0.0 };
    let max = js::round(amount * modifier);
    let repair = js::min(max, max_health - js::round(health));
    let mut cost = (repair / ratio).ceil();
    let Some(p) = w.tf_player_mut(player) else { return 0.0 };
    let metal = f64::from(p.ammo[super::super::weapon::TF_AMMO_METAL]);
    if cost > metal {
        cost = metal;
    }
    if cost <= 0.0 {
        return 0.0;
    }
    let mut added = cost * ratio;
    let mut new_health = js::min(max_health, health + added);
    if carry_deploy && new_health > pickup {
        new_health = pickup;
        added = 0.0;
    } else {
        p.ammo[super::super::weapon::TF_AMMO_METAL] -= cost as i32;
    }
    set_health(w, id, new_health);
    added
}

// ── Disabled state and sappers ──────────────────────────────────────────────

fn should_be_disabled(w: &World, rules: &GameRules, id: i32) -> bool {
    let Some(b) = w.building(id) else { return false };
    let lost = rules.state == GR_STATE_TEAM_WIN && rules.winning_team != team_of(w, id);
    b.o.sapped || b.o.plasma_disabled || lost
}

/// UpdateDisabledState, from what the world last heard of the rules.
pub fn update_disabled_state(w: &mut World, id: i32) {
    let Some(b) = w.building(id) else { return };
    let (round, winner) = w.round_outcome();
    let lost = round == GR_STATE_TEAM_WIN && winner != team_of(w, id);
    let disabled = b.o.sapped || b.o.plasma_disabled || lost;
    set_disabled(w, id, disabled);
}

fn set_disabled(w: &mut World, id: i32, disabled: bool) {
    let o = obj!(w, id);
    if disabled == o.disabled {
        return;
    }
    o.disabled = disabled;
    if o.object_type == OBJ_SENTRYGUN {
        super::sentry::disabled_changed(w, id, disabled);
    }
}

pub fn set_plasma_disabled(w: &mut World, id: i32, duration: f64) {
    let until = w.curtime + duration;
    let o = obj!(w, id);
    o.plasma_disabled = true;
    o.plasma_disable_time = until;
    update_disabled_state(w, id);
}

// ── Carrying ────────────────────────────────────────────────────────────────

pub fn make_carried_object(w: &mut World, id: i32, carrier: i32) {
    let Some(health) = w.entity(id).map(|e| e.health) else { return };
    let Some(origin) = w.entity(carrier).map(|e| e.origin) else { return };
    let o = obj!(w, id);
    o.carried = true;
    o.carry_deploy = false;
    o.placing = false;
    o.health_on_pickup = health.ceil();
    o.builder = carrier;
    let kind = o.object_type;
    if let Some(e) = w.entity_mut(id) {
        e.solid_flags |= FSOLID_NOT_SOLID;
        e.effects |= EF_NODRAW;
        e.take_damage = DAMAGE_NO;
        e.origin = origin;
    }
    match kind {
        OBJ_SENTRYGUN => super::sentry::made_carried(w, id),
        OBJ_DISPENSER => super::dispenser::made_carried(w, id),
        OBJ_TELEPORTER => super::teleporter::made_carried(w, id),
        _ => {}
    }
}

pub fn drop_carried_object(w: &mut World, id: i32) {
    let o = obj!(w, id);
    o.carried = false;
    o.carry_deploy = false;
}

// ── Damage and destruction ──────────────────────────────────────────────────

pub(crate) fn on_take_damage(w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
    let Some(b) = w.live_building(id) else { return 0.0 };
    // Only a wrench's fix hurts a sapper.
    if b.o.object_type == OBJ_ATTACHMENT_SAPPER && info.custom_kill != TF_DMG_WRENCH_FIX {
        return 0.0;
    }
    let placing = b.o.placing;
    let Some(e) = w.entity(id) else { return 0.0 };
    if e.take_damage == DAMAGE_NO || placing {
        return 0.0;
    }
    let team = e.team;
    let attacker = w.entity(info.attacker).map(|a| (a.id, a.team));
    if attacker.is_some_and(|(a, t)| a != id && t == team) {
        return 0.0;
    }
    let mut damage = match w.building(id) {
        Some(b) if b.o.object_type == OBJ_SENTRYGUN => super::sentry::modify_damage(w, id, info),
        _ => info.damage,
    };
    // Buildings resist plasma; a charged shot also disables them.
    if info.custom_kill == CUSTOM_PLASMA {
        damage *= 0.2;
    } else if info.custom_kill == CUSTOM_PLASMA_CHARGED {
        damage *= 0.2;
        set_plasma_disabled(w, id, PLASMA_DISABLE_TIME);
    }
    if let Some((owner, slot)) = super::super::damage::damage_weapon(w, info)
        && let Some(p) = w.tf_player(owner)
        && let Some(x) = &p.weapons[slot]
    {
        damage = p.hook_weapon(x, true, "mult_dmg_vs_buildings", damage);
    }
    if damage <= 0.0 {
        return 0.0;
    }
    let Some(e) = w.entity_mut(id) else { return 0.0 };
    e.health -= damage;
    let health = e.health;
    w.events.push(SimEvent::Damage(DamageEvent {
        victim: id,
        attacker: info.attacker,
        amount: js::round(damage),
        health: js::max(0.0, js::round(health)),
        crit: info.crit_type,
        custom_kill: info.custom_kill,
        pos: info.position,
        ..Default::default()
    }));
    if health <= 0.0 {
        on_killed(w, rules, id, info);
    }
    damage
}

/// GetDeathScorer: a player, or the builder of the object that did it.
fn death_scorer(w: &World, attacker: i32) -> Option<i32> {
    w.entity(attacker)?;
    if w.tf_player(attacker).is_some() {
        return Some(attacker);
    }
    let builder = w.building(attacker)?.o.builder;
    w.tf_player(builder).map(|_| builder)
}

fn killing_weapon_name(w: &World, info: &DamageInfo) -> String {
    let inflictor = w.entity(info.inflictor);
    if inflictor.is_some()
        && let Some(b) = w.building(info.inflictor)
    {
        return b.kill_icon().to_string();
    }
    if !info.kill_icon.is_empty() {
        return info.kill_icon.clone();
    }
    inflictor.map_or_else(|| "world".into(), |e| e.classname.clone())
}

pub fn on_killed(w: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) {
    let Some(b) = w.live_building(id) else { return };
    if b.o.dying {
        return;
    }
    let (kind, builder, sapped, plasma, sapper_id) =
        (b.o.object_type, b.o.builder, b.o.sapped, b.o.plasma_disabled, b.o.sapper_id);
    // A sapper's death leaves its building disabled for a moment.
    if kind == OBJ_ATTACHMENT_SAPPER {
        super::sapper::killed(w, id);
    }
    let o = obj!(w, id);
    o.dying = true;
    if let Some(e) = w.entity_mut(id) {
        e.take_damage = DAMAGE_NO;
    }
    let inflictor = w.entity(info.inflictor).map(|e| e.id);
    let scorer = death_scorer(w, info.attacker);
    let mut assister = None;
    let sapper = w.entity(sapper_id).filter(|_| sapped);
    if sapper.is_some() && info.damage_type & DMG_CRUSH == 0 && !plasma {
        let spy = w.building(sapper_id).map_or(NO_ENTITY, |s| s.o.builder);
        if w.tf_player(spy).is_some() {
            assister = Some(spy);
        }
    } else if let Some(h) = scorer.and_then(|s| w.tf_player(s)).and_then(|p| p.healers.first().copied())
        && !h.dispenser
        && w.tf_player(h.id).is_some_and(|p| p.player_class == TF_CLASS_MEDIC)
    {
        assister = Some(h.id);
    }
    if assister == scorer {
        assister = None;
    }
    if let Some(scorer) = scorer
        && inflictor != Some(id)
    {
        let weapon = killing_weapon_name(w, info);
        w.events.push(SimEvent::Object(ObjectEvent {
            kind: "destroyed",
            object: id,
            object_type: kind,
            owner: builder,
            attacker: Some(scorer),
            assister: Some(assister.unwrap_or(0)),
            weapon: Some(weapon),
        }));
        if let Some(i) = inflictor
            && let Some(b) = w.building_mut(i)
        {
            b.o.kills += 1;
        }
        // CTF_GameStats.Event_PlayerDestroyedBuilding and the assist.
        let team = team_of(w, id);
        if team_of(w, scorer) != team
            && let Some(p) = w.tf_player_mut(scorer)
        {
            p.stats.destructions += 1.0;
        }
        if let Some(p) = assister.and_then(|a| w.tf_player_mut(a)) {
            p.stats.assists += 1.0;
        }
    } else {
        object_event(w, "detonated", id, kind, builder);
    }
    if kind == OBJ_TELEPORTER {
        super::teleporter::exploding(w, id);
    }
    explode(w, rules, id);
    w.remove(id);
}

fn explode(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(b) = w.building(id) else { return };
    let kind = b.o.object_type;
    let info = object_info(kind);
    let Some(e) = w.entity(id) else { return };
    let (pos, team, model) = (e.origin, e.team, e.model.clone());
    if let Some(name) = info.explode_sound.as_deref().filter(|s| !s.is_empty()) {
        w.emit_sound(SoundEvent { name: name.into(), pos: Some(pos), ..Default::default() });
    }
    if let Some(system) = info.explode_effect.as_deref().filter(|s| !s.is_empty()) {
        w.emit_effect(EffectEvent {
            system: Some(system.into()),
            pos,
            angles: Some(Vec3::new(-90.0, 0.0, 0.0)),
            ..Default::default()
        });
    }
    w.emit_effect(EffectEvent {
        kind: EffectKind::Gibs,
        pos,
        entity: Some(id),
        team: Some(team),
        value: Some(f64::from(kind)),
        system: Some(model),
        ..Default::default()
    });
    // A sapper drops no metal.
    if kind == OBJ_ATTACHMENT_SAPPER || !w.options.is_server {
        return;
    }
    let metal = if info.metal_to_drop_in_gibs == 0.0 {
        (info.cost * GIB_METAL_COST_FRACTION).trunc()
    } else {
        info.metal_to_drop_in_gibs
    };
    if metal <= 0.0 {
        return;
    }
    let ix = w.random.random_float(-0.5, 0.5);
    let iy = w.random.random_float(-0.5, 0.5);
    let iz = w.random.random_float(0.75, 1.25);
    let speed =
        js::min(tables::GIB_MAX_SPEED, w.random.random_float(tables::GIB_VELOCITY_MIN, tables::GIB_VELOCITY_MAX));
    let len = js::hypot(&[ix, iy, iz]);
    let len = if len == 0.0 { 1.0 } else { len };
    let pack = super::super::pickups::DroppedAmmoPack { metal, from_object: true, ..Default::default() };
    w.spawn_entity_class(rules, "tf_ammo_pack", Box::new(pack), |e| {
        e.origin = pos;
        e.origin.z += 8.0;
        e.owner = id;
        e.team = team;
        e.model = "models/weapons/w_models/w_toolbox.mdl".into();
        e.skin = if team == TF_TEAM_RED { 0.0 } else { 1.0 };
        e.velocity = Vec3::new(ix / len * speed, iy / len * speed, iz / len * speed);
    });
}

/// DetonateObject: killed by itself, without credit.
pub fn detonate(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(b) = w.live_building(id) else { return };
    if b.o.dying {
        return;
    }
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        damage_type: DMG_GENERIC,
        position: w.entity(id).map_or(Vec3::ZERO, |e| e.origin),
        ..Default::default()
    };
    on_killed(w, rules, id, &info);
}

/// Removed without an explosion (a class change).
pub fn remove_object_quietly(w: &mut World, id: i32) {
    let Some(b) = w.live_building(id) else { return };
    let (kind, builder) = (b.o.object_type, b.o.builder);
    object_event(w, "removed", id, kind, builder);
    if let Some(e) = w.entity_mut(id) {
        e.solid = 0;
    }
    w.remove(id);
}

/// Whether a condition-carrying player is cloaked and not blinking.
pub(super) fn stealthed(w: &World, player: i32) -> bool {
    w.tf_player(player).is_some_and(|p| p.cond.has(tf_cond::STEALTHED) && !p.cond.has(tf_cond::STEALTHED_BLINK))
}
