//! `sim/entity.ts`: CBaseEntity. An entity is an [`EntityCore`] (what every entity has, which the world
//! and every other entity read) and a [`Class`] (its own state and virtual methods). The world takes the
//! class out of its slot while one of its methods runs, so the method gets `&mut World` beside `&mut self`;
//! a call back into the same entity in that time gets the base behaviour.

use super::damage_info::DamageInfo;
use super::io::EntityOutput;
use super::rules::{GameRules, RulesPlayer};
use super::world::World;
use crate::constants::MOVETYPE_NONE;
use crate::net::schema::{NET_BRUSH, NET_ENTITY};
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, TraceResult};
use crate::{QAngle, Vec3};
use source_formats::keyvalues::BspEntity;
use std::any::Any;

pub const SOLID_NONE: i32 = 0;
pub const SOLID_BSP: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_OBB: i32 = 3;
pub const SOLID_VPHYSICS: i32 = 6;

pub const FSOLID_NOT_SOLID: u32 = 0x0004;
pub const FSOLID_TRIGGER: u32 = 0x0008;
pub const FSOLID_NOT_STANDABLE: u32 = 0x0010;

pub const EF_BONEMERGE: u32 = 0x001;
pub const EF_NOINTERP: u32 = 0x008;
pub const EF_NOSHADOW: u32 = 0x010;
pub const EF_NODRAW: u32 = 0x020;
pub const EF_ITEM_BLINK: u32 = 0x100;

pub const DAMAGE_NO: i32 = 0;
pub const DAMAGE_EVENTS_ONLY: i32 = 1;
pub const DAMAGE_YES: i32 = 2;
pub const DAMAGE_AIM: i32 = 3;

pub const MOVETYPE_STEP: i32 = 3;
pub const MOVETYPE_VPHYSICS: i32 = 6;
pub const MOVETYPE_PUSH: i32 = 7;

pub const RENDER_NORMAL: i32 = 0;
pub const RENDER_TRANS_COLOR: i32 = 1;
pub const RENDER_NONE: i32 = 10;

pub const FL_CLIENT: u32 = 1 << 8;
pub const FL_FAKECLIENT: u32 = 1 << 20;
pub const FL_BASEVELOCITY: u32 = 1 << 23;
pub const FL_OBJECT: u32 = 1 << 27;

pub mod collision_group {
    pub const NONE: i32 = 0;
    pub const DEBRIS: i32 = 1;
    pub const DEBRIS_TRIGGER: i32 = 2;
    pub const INTERACTIVE_DEBRIS: i32 = 3;
    pub const INTERACTIVE: i32 = 4;
    pub const PLAYER: i32 = 5;
    pub const BREAKABLE_GLASS: i32 = 6;
    pub const VEHICLE: i32 = 7;
    pub const PLAYER_MOVEMENT: i32 = 8;
    pub const NPC: i32 = 9;
    pub const IN_VEHICLE: i32 = 10;
    pub const WEAPON: i32 = 11;
    pub const VEHICLE_CLIP: i32 = 12;
    pub const PROJECTILE: i32 = 13;
    pub const DOOR_BLOCKER: i32 = 14;
    pub const PASSABLE_DOOR: i32 = 15;
    pub const DISSOLVING: i32 = 16;
    pub const PUSHAWAY: i32 = 17;
    pub const NPC_ACTOR: i32 = 18;
    pub const NPC_SCRIPTED: i32 = 19;
    pub const TF_GRENADES: i32 = 20;
    pub const TF_OBJECT: i32 = 21;
    pub const TF_OBJECT_SOLIDTOPLAYERMOVEMENT: i32 = 22;
    pub const TF_COMBATOBJECT: i32 = 23;
    pub const TF_ROCKETS: i32 = 24;
    pub const TF_RESPAWNROOMS: i32 = 25;
    pub const TF_TANK: i32 = 26;
    pub const TF_ROCKET_BUT_NOT_WITH_OTHER_ROCKETS: i32 = 27;
}

/// An entity as the TypeScript's object reference: the slot and which life of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Handle {
    pub id: i32,
    pub serial: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EntityCore {
    pub id: i32,
    pub serial: u32,
    /// Lower-case.
    pub classname: String,
    targetname: String,
    targetname_lower: String,
    pub origin: Vec3,
    pub angles: QAngle,
    pub velocity: Vec3,
    pub base_velocity: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub team: i32,
    pub solid: i32,
    pub solid_flags: u32,
    pub collision_group: i32,
    /// CONTENTS_* a trace sees when it hits the box.
    pub contents: u32,
    pub move_type: i32,
    pub move_collide: i32,
    /// Brush model index, or −1.
    pub bsp_model: i32,
    pub model: String,
    pub skin: f64,
    pub body: f64,
    pub model_scale: f64,
    pub render_mode: i32,
    pub render_alpha: f64,
    pub render_color: u32,
    pub flags: u32,
    pub effects: u32,
    pub health: f64,
    pub max_health: f64,
    pub take_damage: i32,
    pub owner: i32,
    pub parent: i32,
    pub parent_name: String,
    pub parent_offset: Vec3,
    pub parent_angles_at_set: QAngle,
    pub angles_at_set: QAngle,
    /// curtime at which `think` runs next; −1 never.
    pub next_think: f64,
    pub spawnflags: u32,
    pub gravity: f64,
    pub friction: f64,
    pub elasticity: f64,
    pub ground_entity: i32,
    /// The lump's keys, `None` for entities made at run time.
    pub kv: Option<BspEntity>,
    pub outputs: Vec<EntityOutput>,
    pub removed: bool,
    pub spawn_time: f64,
    pub from_map: bool,
    /// Survives CleanUpMap.
    pub preserved: bool,
}

impl EntityCore {
    pub fn new(classname: &str) -> Self {
        Self {
            id: 0,
            serial: 0,
            classname: classname.to_lowercase(),
            targetname: String::new(),
            targetname_lower: String::new(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            velocity: Vec3::ZERO,
            base_velocity: Vec3::ZERO,
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
            team: 0,
            solid: SOLID_NONE,
            solid_flags: 0,
            collision_group: collision_group::NONE,
            contents: 0x1,
            move_type: MOVETYPE_NONE,
            move_collide: 0,
            bsp_model: -1,
            model: String::new(),
            skin: 0.0,
            body: 0.0,
            model_scale: 1.0,
            render_mode: RENDER_NORMAL,
            render_alpha: 255.0,
            render_color: 0xff_ffff,
            flags: 0,
            effects: 0,
            health: 0.0,
            max_health: 0.0,
            take_damage: DAMAGE_NO,
            owner: NO_ENTITY,
            parent: NO_ENTITY,
            parent_name: String::new(),
            parent_offset: Vec3::ZERO,
            parent_angles_at_set: Vec3::ZERO,
            angles_at_set: Vec3::ZERO,
            next_think: -1.0,
            spawnflags: 0,
            gravity: 1.0,
            friction: 1.0,
            elasticity: 1.0,
            ground_entity: NO_ENTITY,
            kv: None,
            outputs: Vec::new(),
            removed: false,
            spawn_time: 0.0,
            from_map: false,
            preserved: false,
        }
    }

    pub fn handle(&self) -> Handle {
        Handle { id: self.id, serial: self.serial }
    }

    pub fn targetname(&self) -> &str {
        &self.targetname
    }

    pub fn targetname_lower(&self) -> &str {
        &self.targetname_lower
    }

    pub fn set_targetname(&mut self, name: &str) {
        name.clone_into(&mut self.targetname);
        self.targetname_lower = name.to_lowercase();
    }

    pub fn is_solid(&self) -> bool {
        self.solid != SOLID_NONE && self.solid_flags & FSOLID_NOT_SOLID == 0
    }

    pub fn is_trigger(&self) -> bool {
        self.solid_flags & FSOLID_TRIGGER != 0
    }

    pub fn has_spawn_flags(&self, f: u32) -> bool {
        self.spawnflags & f != 0
    }

    pub fn world_space_center(&self) -> Vec3 {
        Vec3::new(
            self.origin.x + (self.mins.x + self.maxs.x) * 0.5,
            self.origin.y + (self.mins.y + self.maxs.y) * 0.5,
            self.origin.z + (self.mins.z + self.maxs.z) * 0.5,
        )
    }

    pub fn kv_string<'a>(&'a self, key: &str, fallback: &'a str) -> &'a str {
        self.kv.as_ref().and_then(|kv| kv.get(key)).unwrap_or(fallback)
    }

    pub fn kv_number(&self, key: &str, fallback: f64) -> f64 {
        self.kv.as_ref().map_or(fallback, |kv| kv.get_number(key, fallback))
    }

    pub fn kv_bool(&self, key: &str, fallback: bool) -> bool {
        match self.kv.as_ref().and_then(|kv| kv.get(key)) {
            Some(v) => super::text::atoi(v) != 0.0,
            None => fallback,
        }
    }

    pub fn output(&self, name: &str) -> Option<&EntityOutput> {
        self.outputs.iter().find(|o| o.name.eq_ignore_ascii_case(name))
    }

    /// The named output, created on first use.
    pub fn output_mut(&mut self, name: &str) -> &mut EntityOutput {
        let at = self.outputs.iter().position(|o| o.name.eq_ignore_ascii_case(name));
        let at = at.unwrap_or_else(|| {
            self.outputs.push(EntityOutput::new(name));
            self.outputs.len() - 1
        });
        &mut self.outputs[at]
    }

    /// Whether anything is connected to an output.
    pub fn connected(&self, name: &str) -> bool {
        self.output(name).is_some_and(|o| !o.actions.is_empty())
    }
}

/// What an input carries.
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    /// Lower-case.
    pub name: &'a str,
    pub value: &'a str,
    pub activator: Option<Handle>,
    pub caller: Option<Handle>,
}

/// An entity class. Every method has CBaseEntity's behaviour by default. `id` is the entity's own.
pub trait Class: Any + Send {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// What the class's constructor sets on a new entity.
    fn init(&mut self, _core: &mut EntityCore) {}

    /// What the entity's own movement traces against.
    fn solid_mask(&self, _core: &EntityCore) -> u32 {
        crate::constants::MASK_SOLID
    }

    /// The entity is about to be touched because its movement hit something: the trace, and the other
    /// entity when it is a player.
    fn impact(&mut self, _trace: &TraceResult, _player: Option<i32>) {}

    fn touch(&mut self, _world: &mut World, _rules: &mut GameRules, _id: i32, _other: i32) {}

    // What a touch volume answers (registered with `World::register_trigger`).
    fn wants_toucher(&self, _world: &World, _id: i32, _other: i32) -> bool {
        false
    }
    fn touches_box(&self, _world: &World, _id: i32, _mins: Vec3, _maxs: Vec3) -> bool {
        false
    }
    fn touch_disabled(&self) -> bool {
        false
    }
    fn start_touch(&mut self, _world: &mut World, _rules: &mut GameRules, _id: i32, _other: i32) {}
    /// `rules` is `None` when the toucher is removed while the rules themselves are running.
    fn end_touch(&mut self, _world: &mut World, _rules: Option<&mut GameRules>, _id: i32, _other: i32) {}

    fn is_trigger_class(&self) -> bool {
        false
    }

    fn is_filter(&self) -> bool {
        false
    }
    /// A filter's answer; `None` when this is not a filter.
    fn passes_filter(
        &self,
        _world: &World,
        _rules: &GameRules,
        _id: i32,
        _caller: Option<i32>,
        _entity: i32,
    ) -> Option<bool> {
        None
    }

    /// The MOVECOLLIDE_FLY_CUSTOM answer to an impact that did not remove the entity.
    /// The class is out of its slot here, so what the default bounce runs into while it slides on does not reach
    /// `touch`: a class that lives through that does its own bounce.
    fn resolve_fly_collision(
        &mut self,
        world: &mut World,
        rules: &mut GameRules,
        id: i32,
        trace: &TraceResult,
        dt: f64,
    ) {
        super::physics::resolve_fly_collision_bounce(world, rules, id, trace, dt);
    }

    /// Whether it counts as alive (IsAlive): every entity but a dead player.
    fn alive(&self) -> bool {
        true
    }

    /// One key of the lump, lower-case.
    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        base_key_value(core, key, value)
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
    }

    /// Runs when `next_think` comes due.
    fn think(&mut self, _world: &mut World, _rules: &mut GameRules, _id: i32) {}

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        world.base_accept_input(rules, id, input)
    }

    fn on_remove(&mut self, _world: &mut World, _id: i32) {}

    fn on_take_damage(&mut self, world: &mut World, rules: &mut GameRules, id: i32, info: &DamageInfo) -> f64 {
        world.base_take_damage(rules, id, info)
    }

    /// The entity's half of the collision rules.
    fn should_collide(&self, _group: i32, _mask: u32) -> bool {
        true
    }

    /// Set for a player: what the rules read of it.
    fn rules_player(&self, _core: &EntityCore) -> Option<RulesPlayer> {
        None
    }

    /// Set for a player: its movement and where it looks, for what moves players about.
    fn player_body(&mut self) -> Option<(&mut super::movement::MoveState, &mut QAngle)> {
        None
    }

    /// A mover shoved this player (`move.gameMoved`).
    fn pushed(&mut self) {}

    /// The rules set a player's life state around a respawn.
    fn set_life_state(&mut self, _life_state: i32) {}

    fn is_base_object(&self) -> bool {
        false
    }

    /// The schema id the entity is networked as, `None` when it is not.
    fn net_schema(&self, core: &EntityCore) -> Option<u32> {
        if core.bsp_model > 0 {
            Some(NET_BRUSH)
        } else if !core.model.is_empty() && core.effects & EF_NODRAW == 0 {
            Some(NET_ENTITY)
        } else {
            None
        }
    }

    /// The value of one field of the entity's schema; a class answers its own and passes the rest on.
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        base_net_field(core, name)
    }

    /// `net_field` for a class whose state is not in itself (the objectives').
    fn net_field_in(&self, _world: &World, _rules: Option<&GameRules>, core: &EntityCore, name: &str) -> NetValue {
        self.net_field(core, name)
    }

    /// Whether `player` is sent this entity at all.
    fn transmits_to(&self, _player: i32) -> bool {
        true
    }
}

pub fn base_net_field(core: &EntityCore, name: &str) -> NetValue {
    let n = NetValue::Num;
    match name {
        "ox" => n(core.origin.x),
        "oy" => n(core.origin.y),
        "oz" => n(core.origin.z),
        "pitch" => n(core.angles.x),
        "yaw" => n(core.angles.y),
        "roll" => n(core.angles.z),
        "model" => NetValue::Str(core.model.as_str().into()),
        "bspModel" => n(f64::from(core.bsp_model)),
        "skin" => n(core.skin),
        "body" => n(core.body),
        "effects" => n(f64::from(core.effects)),
        "team" => n(f64::from(core.team)),
        "renderMode" => n(f64::from(core.render_mode)),
        "renderAlpha" => n(core.render_alpha),
        "renderColor" => n(f64::from(core.render_color)),
        "parent" => n(f64::from(core.parent)),
        "owner" => n(f64::from(core.owner)),
        "solid" => NetValue::Bool(core.is_solid()),
        _ => n(0.0),
    }
}

fn parse_color(v: &str) -> u32 {
    let mut parts = v.split_whitespace().map(|n| super::text::atoi(n) as i64 as u32 & 255);
    let mut next = || parts.next().unwrap_or(0);
    next() << 16 | next() << 8 | next()
}

fn parse_vec(value: &str) -> Vec3 {
    let mut parts = value.split_whitespace().map(|n| {
        let v = source_formats::keyvalues::js_number(n);
        if v.is_nan() { 0.0 } else { v }
    });
    let mut next = || parts.next().unwrap_or(0.0);
    Vec3::new(next(), next(), next())
}

/// CBaseEntity::KeyValue.
pub fn base_key_value(core: &mut EntityCore, key: &str, value: &str) -> bool {
    use super::text::{atof, atoi};
    let int = || atoi(value) as i64;
    match key {
        "targetname" => core.set_targetname(value),
        "origin" => core.origin = parse_vec(value),
        "angles" => core.angles = parse_vec(value),
        "angle" => {
            let y = source_formats::keyvalues::js_parse_float(value);
            if y == -1.0 {
                core.angles.x = -90.0;
            } else if y == -2.0 {
                core.angles.x = 90.0;
            } else {
                core.angles.y = if y.is_finite() { y } else { 0.0 };
            }
        }
        "model" => match value.strip_prefix('*') {
            Some(n) => core.bsp_model = atoi(n) as i32,
            None => value.clone_into(&mut core.model),
        },
        "skin" => core.skin = atoi(value),
        "body" => core.body = atoi(value),
        "spawnflags" => core.spawnflags = int() as u32,
        "teamnum" => core.team = int() as i32,
        "parentname" => value.clone_into(&mut core.parent_name),
        "rendermode" => core.render_mode = int() as i32,
        "renderamt" => core.render_alpha = atoi(value).clamp(0.0, 255.0),
        "rendercolor" => core.render_color = parse_color(value),
        "health" => core.health = atoi(value),
        "max_health" => core.max_health = atoi(value),
        "modelscale" => {
            let v = atof(value);
            core.model_scale = if v == 0.0 { 1.0 } else { v };
        }
        "gravity" => core.gravity = atof(value),
        "effects" => core.effects = int() as u32,
        _ => return false,
    }
    true
}

/// A point entity with no behaviour (info_target, unknown classnames).
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct PointEntity;

impl Class for PointEntity {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
