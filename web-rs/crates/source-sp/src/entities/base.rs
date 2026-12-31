//! `entities/base.ts`: an entity and the table of classes.
//!
//! An entity is the record every class shares ([`EntityCore`], from the shared crate), what single player
//! adds to it (animation, extra renderer state, thinks), and its class's own state ([`Kind`]). Behaviour is
//! functions of (world, entity) that borrow the state briefly: an entity can be called back while one of its
//! own methods runs, as in the TypeScript.

use crate::ai::actor::Actor;
use crate::ai::scene::Scene;
use crate::ai::scripted::{ActBusyQueue, GoalPolice, NpcMaker, ScriptConditions, ScriptedSequence};
use crate::entities::brush::{Brush, Ladder};
use crate::entities::env::{Ambient, ViewControl};
use crate::entities::logic::{MathCounter, PathTrack, Timer};
use crate::entities::props::{PropDynamic, PropPhysics};
use crate::entities::triggers::{Filter, Trigger};
use crate::entities::{brush, env, logic, props, triggers};
use crate::formats::mdl_sequences::MdlSequence;
use crate::player::SpPlayer;
use crate::portal::entities::{BallLauncher, Detector, EnergyBall, PropPortal};
use crate::world::SpWorld;
use crate::{ai, portal};
use serde_json::{Map, Value};
use source_formats::keyvalues::{BspEntity, is_js_space, js_parse_float};
use source_formats::math::{Vec3, js, vec3};
use source_sim::game::damage_info::{DMG_GENERIC, DamageInfo};
use source_sim::game::entity::{
    DAMAGE_EVENTS_ONLY, DAMAGE_NO, EF_NODRAW, EF_NOINTERP, EntityCore, FSOLID_NOT_SOLID, base_key_value,
};
use source_sim::game::io::{EntityOutput, parse_add_output, parse_output_action};
use source_sim::game::text::atoi;
use source_sim::types::NO_ENTITY;
use std::ops::{Deref, DerefMut};

/// An entity as the TypeScript's object reference: `id` is its slot, `serial` its place among all that were
/// ever made. It goes on naming the same entity when that is removed and its slot is used again.
pub use source_sim::game::entity::Handle as Ent;
pub use source_sim::game::entity::Input;

pub type ThinkFn = fn(&mut SpWorld, Ent);
/// The renderer's own fields of an entity.
pub type Extra = Map<String, Value>;

/// USE_TYPE.
pub const USE_OFF: i32 = 0;
pub const USE_ON: i32 = 1;
pub const USE_SET: i32 = 2;
pub const USE_TOGGLE: i32 = 3;

const TIME_EPS: f64 = 1e-6;

/// The animation a model plays.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimState {
    pub sequence: String,
    /// curtime at which it began.
    pub start_time: f64,
    /// 1 is the authored rate.
    pub rate: f64,
    pub looped: bool,
    /// Seconds a cycle, 0 when unknown.
    pub duration: f64,
}

/// Each class's own state.
#[derive(Clone)]
pub enum Kind {
    /// A point entity with no behaviour (PointEntity), unknown classnames too.
    Point,
    /// A plain SpEntity.
    Plain,
    Player(Box<SpPlayer>),

    LogicAuto,
    LogicRelay {
        disabled: bool,
        wait_for_refire: bool,
    },
    LogicTimer(Timer),
    /// The cases still to come of PickRandomShuffle.
    LogicCase(Vec<usize>),
    LogicBranch(bool),
    MathCounter(MathCounter),
    MathRemap,
    EnvGlobal(String),
    LogicAutosave,
    PointTemplate,
    EnvEntityMaker,
    PointTeleport,
    PointClientCommand,
    InertLogic,
    /// The next corner's name.
    PathCorner(String),
    PathTrack(PathTrack),
    Filter(Filter),
    Trigger(Box<Trigger>),

    Brush(Box<Brush>),
    Ladder(Ladder),

    PropPhysics(PropPhysics),
    PropDynamic(Box<PropDynamic>),
    /// Whether the joint was made.
    PhysConstraint(bool),
    /// Whether it pushes.
    PhysThruster(bool),

    AmbientGeneric(Ambient),
    /// Whether it is disabled.
    EnvSoundscape(bool),
    EnvFade,
    EnvShake,
    EnvMessage,
    GameText,
    EnvHudHint,
    EnvZoom,
    EnvCredits,
    VisualToggle,
    PointViewControl(ViewControl),
    ScriptIntro,
    EnvPhysExplosion,
    EnvPhysImpact,

    PropPortal(PropPortal),
    WeaponPortalgun,
    PortalDetector(Detector),
    /// func_noportal_volume and func_portal_bumper: whether it is inactive.
    NoPortalVolume(bool),
    EnergyBall(EnergyBall),
    BallLauncher(BallLauncher),

    Actor(Box<Actor>),
    ChoreographedScene(Box<Scene>),
    ScriptedSequence(ScriptedSequence),
    AiScriptedSchedule,
    AiGoalActBusy,
    AiGoalActBusyQueue(ActBusyQueue),
    AiGoalPolice(GoalPolice),
    AiScriptConditions(ScriptConditions),
    NpcMaker(NpcMaker),
}

#[derive(Clone)]
pub struct Entity {
    pub core: EntityCore,
    pub kind: Kind,
    /// Whether the TypeScript's class extends SpEntity: thinks are counted differently, and +use looks only
    /// at these.
    pub is_sp: bool,
    pub think_fn: Option<ThinkFn>,
    main_at: f64,
    /// The one context think a class has.
    pub ctx_at: f64,
    pub ctx_fn: Option<ThinkFn>,
    /// `None` is a still model.
    pub anim: Option<AnimState>,
    /// The switch of sprites, beams and lights.
    pub visual_on: bool,
    pub extra: Option<Extra>,
}

impl Deref for Entity {
    type Target = EntityCore;
    fn deref(&self) -> &EntityCore {
        &self.core
    }
}

impl DerefMut for Entity {
    fn deref_mut(&mut self) -> &mut EntityCore {
        &mut self.core
    }
}

/// The state of the class `$variant` of an entity known to be one.
macro_rules! state {
    ($w:expr, $e:expr, $variant:ident) => {
        match &mut $w[$e].kind {
            $crate::entities::base::Kind::$variant(s) => s,
            _ => unreachable!("the class of an entity never changes"),
        }
    };
}
pub(crate) use state;

/// `{ key: value, … }` of the renderer's fields.
macro_rules! extra {
    ($($key:ident: $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut m = $crate::entities::base::Extra::new();
        $(m.insert(stringify!($key).into(), ::serde_json::json!($value));)*
        m
    }};
}
pub(crate) use extra;

impl Entity {
    pub fn new(classname: &str, kind: Kind) -> Self {
        let is_sp = !matches!(kind, Kind::Point | Kind::LogicRelay { .. } | Kind::Filter(_) | Kind::Trigger(_));
        Entity {
            core: EntityCore::new(classname),
            kind,
            is_sp,
            think_fn: None,
            main_at: -1.0,
            ctx_at: -1.0,
            ctx_fn: None,
            anim: None,
            visual_on: true,
            extra: None,
        }
    }

    pub fn kv_str(&self, key: &str) -> String {
        self.kv_string(key, "").to_owned()
    }

    pub fn is_npc(&self) -> bool {
        matches!(self.kind, Kind::Actor(_))
    }

    pub fn is_player(&self) -> bool {
        matches!(self.kind, Kind::Player(_))
    }

    /// Replaces or adds a key, for whoever reads it later (SetText, SetTargetN).
    pub fn set_kv(&mut self, key: &str, value: &str) {
        let Some(kv) = &mut self.core.kv else { return };
        match kv.props.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            Some(p) => value.clone_into(&mut p.1),
            None => kv.props.push((key.into(), value.into())),
        }
    }

    pub fn set_extra(&mut self, key: &str, value: Value) {
        self.extra.get_or_insert_default().insert(key.into(), value);
    }

    /// Whether anything is connected to an output.
    fn rearm(&mut self) {
        let mut at = self.main_at;
        if self.ctx_at >= 0.0 && (at < 0.0 || self.ctx_at < at) {
            at = self.ctx_at;
        }
        self.next_think = at;
    }

    pub fn set_context_think(&mut self, at: f64) {
        self.ctx_at = at;
        self.rearm();
    }

    pub fn set_think(&mut self, f: Option<ThinkFn>, at: f64) {
        self.think_fn = f;
        let at = if f.is_some() { at } else { -1.0 };
        if self.is_sp {
            self.main_at = at;
            self.rearm();
        } else {
            self.next_think = at;
        }
    }

    pub fn teleport(&mut self, origin: Option<Vec3>, angles: Option<Vec3>, velocity: Option<Vec3>) {
        self.origin = origin.unwrap_or(self.origin);
        self.angles = angles.unwrap_or(self.angles);
        self.velocity = velocity.unwrap_or(self.velocity);
        self.effects |= EF_NOINTERP;
        self.ground_entity = NO_ENTITY;
    }

    /// The point of the box nearest to `p`.
    pub fn nearest_point(&self, p: Vec3) -> Vec3 {
        let c = |p: f64, o: f64, lo: f64, hi: f64| js::min(js::max(p, o + lo), o + hi);
        let (o, lo, hi) = (self.origin, self.mins, self.maxs);
        vec3(c(p.x, o.x, lo.x, hi.x), c(p.y, o.y, lo.y, hi.y), c(p.z, o.z, lo.z, hi.z))
    }
}

fn is_output_key(key: &str, value: &str) -> bool {
    let k = key.to_lowercase();
    (k.starts_with("on") || k.starts_with("out"))
        && (value.contains('\x1b') || value.bytes().filter(|&b| b == b',').count() >= 4)
}

pub(crate) fn parse_color(v: &str) -> u32 {
    let mut p = v.split_whitespace().map(|n| js::to_int32(atoi(n)) as u32 & 255);
    let mut next = || p.next().unwrap_or(0);
    next() << 16 | next() << 8 | next()
}

/// The class of a classname, `None` when it has none.
fn class_of(c: &str) -> Option<Kind> {
    use crate::entities::brush::BrushClass as B;
    use crate::entities::triggers::{FilterClass as F, TriggerClass as T};
    Some(match c {
        "logic_auto" => Kind::LogicAuto,
        "logic_relay" => Kind::LogicRelay { disabled: false, wait_for_refire: false },
        "logic_timer" => Kind::LogicTimer(Timer::default()),
        "logic_case" => Kind::LogicCase(Vec::new()),
        "logic_branch" => Kind::LogicBranch(false),
        "math_counter" => Kind::MathCounter(MathCounter::default()),
        "math_remap" => Kind::MathRemap,
        "env_global" => Kind::EnvGlobal(String::new()),
        "logic_autosave" => Kind::LogicAutosave,
        "point_template" => Kind::PointTemplate,
        "env_entity_maker" => Kind::EnvEntityMaker,
        "point_teleport" => Kind::PointTeleport,
        "point_clientcommand" => Kind::PointClientCommand,
        "path_corner" => Kind::PathCorner(String::new()),
        "path_track" => Kind::PathTrack(PathTrack::default()),
        "filter_activator_name" => Kind::Filter(Filter::new(F::Name)),
        "filter_activator_class" => Kind::Filter(Filter::new(F::Class)),
        "filter_multi" => Kind::Filter(Filter::new(F::Multi)),
        "filter_combineball_type" => Kind::Filter(Filter::new(F::Ball)),
        "ai_relationship"
        | "ai_speechfilter"
        | "logic_achievement"
        | "logic_navigation"
        | "logic_collision_pair"
        | "env_microphone"
        | "env_speaker"
        | "shadow_control"
        | "func_areaportal"
        | "func_occluder"
        | "info_overlay_accessor"
        | "water_lod_control"
        | "info_lighting_relative" => Kind::InertLogic,

        "trigger_multiple" => Kind::Trigger(Trigger::new(T::Multiple)),
        "trigger_once" => Kind::Trigger(Trigger::new(T::Once)),
        "trigger_hurt" => Kind::Trigger(Trigger::new(T::Hurt)),
        "trigger_push" => Kind::Trigger(Trigger::new(T::Push)),
        "trigger_teleport" => Kind::Trigger(Trigger::new(T::Teleport)),
        "trigger_look" => Kind::Trigger(Trigger::new(T::Look)),
        "trigger_wind" => Kind::Trigger(Trigger::new(T::Wind)),
        "trigger_transition" => Kind::Trigger(Trigger::new(T::Transition)),
        "trigger_changelevel" => Kind::Trigger(Trigger::new(T::ChangeLevel)),
        "trigger_portal_cleanser" => Kind::Trigger(Trigger::new(T::Cleanser)),

        "func_brush"
        | "func_wall"
        | "func_wall_toggle"
        | "func_illusionary"
        | "func_lod"
        | "func_monitor"
        | "func_reflective_glass" => Kind::Brush(Brush::new(B::Func { disabled: false })),
        "func_clip_vphysics" => Kind::Brush(Brush::new(B::ClipVPhysics)),
        "func_door" | "func_movelinear" => Kind::Brush(Brush::door(brush::DoorClass::Door)),
        "func_door_rotating" => Kind::Brush(Brush::door(brush::DoorClass::Rotating)),
        "func_button" => Kind::Brush(Brush::door(brush::DoorClass::Button)),
        "func_rotating" => {
            Kind::Brush(Brush::new(B::Rotating { speed: 0.0, max_speed: 100.0, axis: vec3(0.0, 0.0, 1.0) }))
        }
        "func_tracktrain" => Kind::Brush(Brush::new(B::TrackTrain(brush::TrackTrain::default()))),
        "func_train" => Kind::Brush(Brush::new(B::Train(brush::Train::default()))),
        "func_breakable" => Kind::Brush(Brush::new(B::Breakable)),
        "func_physbox" => Kind::Brush(Brush::new(B::Physbox { prevent_pickup: false })),
        "func_useableladder" => Kind::Ladder(Ladder::default()),

        "prop_physics" | "prop_physics_override" | "prop_physics_multiplayer" | "prop_physics_respawnable" => {
            Kind::PropPhysics(PropPhysics::default())
        }
        "prop_dynamic" | "prop_dynamic_override" | "prop_dynamic_ornament" => {
            Kind::PropDynamic(Box::new(PropDynamic::new(props::DynamicClass::Prop)))
        }
        "prop_door_rotating" => {
            Kind::PropDynamic(Box::new(PropDynamic::new(props::DynamicClass::Door(props::HingedDoor::default()))))
        }
        "item_suitcharger" | "item_healthcharger" => {
            Kind::PropDynamic(Box::new(PropDynamic::new(props::DynamicClass::Charger { juice: 75.0 })))
        }
        "phys_ballsocket" | "phys_hinge" | "phys_lengthconstraint" | "phys_ragdollconstraint" => {
            Kind::PhysConstraint(false)
        }
        "phys_thruster" => Kind::PhysThruster(false),

        "ambient_generic" => Kind::AmbientGeneric(Ambient::default()),
        "env_soundscape" => Kind::EnvSoundscape(false),
        "env_fade" => Kind::EnvFade,
        "env_shake" => Kind::EnvShake,
        "env_message" => Kind::EnvMessage,
        "game_text" => Kind::GameText,
        "env_hudhint" => Kind::EnvHudHint,
        "env_zoom" => Kind::EnvZoom,
        "env_credits" => Kind::EnvCredits,
        "point_viewcontrol" => Kind::PointViewControl(ViewControl::default()),
        "script_intro" => Kind::ScriptIntro,
        "env_physexplosion" => Kind::EnvPhysExplosion,
        "env_physimpact" => Kind::EnvPhysImpact,
        "light"
        | "light_spot"
        | "light_dynamic"
        | "light_environment"
        | "env_sprite"
        | "env_beam"
        | "env_spark"
        | "env_steam"
        | "env_splash"
        | "env_funnel"
        | "env_starfield"
        | "env_citadel_energy_core"
        | "env_smokestack"
        | "env_texturetoggle"
        | "env_tonemap_controller"
        | "env_fog_controller"
        | "env_sun"
        | "color_correction"
        | "material_modify_control"
        | "point_spotlight"
        | "point_camera"
        | "info_particle_system"
        | "sky_camera"
        | "func_smokevolume"
        | "keyframe_rope"
        | "move_rope"
        | "infodecal" => Kind::VisualToggle,

        "prop_portal" => Kind::PropPortal(PropPortal::default()),
        "weapon_portalgun" => Kind::WeaponPortalgun,
        "func_portal_detector" => Kind::PortalDetector(Detector::default()),
        "func_noportal_volume" | "func_portal_bumper" => Kind::NoPortalVolume(false),
        "prop_energy_ball" => Kind::EnergyBall(EnergyBall::default()),
        "point_energy_ball_launcher" => Kind::BallLauncher(BallLauncher::default()),

        "npc_metropolice" => Kind::Actor(Box::new(Actor::new(ai::actor::ActorClass::Metrocop))),
        "npc_security_camera" | "npc_combine_camera" => {
            Kind::Actor(Box::new(Actor::new(ai::actor::ActorClass::Camera)))
        }
        "npc_citizen" | "npc_barney" | "npc_breen" | "npc_kleiner" | "npc_vortigaunt" | "npc_cscanner"
        | "npc_strider" | "npc_pigeon" | "generic_actor" | "cycler_actor" | "monster_generic" => {
            Kind::Actor(Box::new(Actor::new(ai::actor::ActorClass::Actor)))
        }
        "logic_choreographed_scene" | "logic_scene_list_manager" => Kind::ChoreographedScene(Box::default()),
        "scripted_sequence" | "scripted_target" => Kind::ScriptedSequence(ScriptedSequence::default()),
        "aiscripted_schedule" => Kind::AiScriptedSchedule,
        "ai_goal_actbusy" => Kind::AiGoalActBusy,
        "ai_goal_actbusy_queue" => Kind::AiGoalActBusyQueue(ActBusyQueue::default()),
        "ai_goal_police" => Kind::AiGoalPolice(GoalPolice::default()),
        "ai_script_conditions" => Kind::AiScriptConditions(ScriptConditions::default()),
        "npc_maker" | "npc_template_maker" => Kind::NpcMaker(NpcMaker::default()),

        "func_ladderendpoint"
        | "info_ladder"
        | "info_ladder_dismount"
        | "phys_constraintsystem"
        | "info_node"
        | "info_node_air"
        | "info_node_hint"
        | "info_node_air_hint"
        | "info_node_link"
        | "func_portal_volume"
        | "func_portal_orientation" => Kind::Plain,
        "info_landmark"
        | "info_target"
        | "info_teleport_destination"
        | "info_player_start"
        | "info_hint"
        | "info_npc_spawn_destination" => Kind::Point,
        _ => return None,
    })
}

/// Whether the game has a class of this name; any other is made as an inert point.
pub fn is_known_class(classname: &str) -> bool {
    class_of(&classname.to_lowercase()).is_some()
}

pub fn create_entity(classname: &str) -> Entity {
    let lc = classname.to_lowercase();
    let kind = class_of(&lc).unwrap_or(Kind::Point);
    Entity::new(&lc, kind)
}

// ─── What every entity does, and which class does it otherwise ───

impl SpWorld {
    pub fn apply_key_values(&mut self, e: Ent, kv: BspEntity) {
        for (k, v) in &kv.props {
            if is_output_key(k, v) {
                self[e].output_mut(k).actions.push(parse_output_action(v));
            } else {
                self.key_value(e, &k.to_lowercase(), v);
            }
        }
        let ent = &mut self[e];
        ent.core.kv = Some(kv);
        ent.from_map = true;
    }

    fn key_value(&mut self, e: Ent, key: &str, value: &str) {
        base_key_value(&mut self[e].core, key, value);
    }

    /// CBaseEntity::Spawn: a brush entity takes its model's bounds.
    pub fn base_spawn(&mut self, e: Ent) {
        if self[e].bsp_model > 0 {
            self.apply_brush_model_bounds(e);
        }
    }

    pub fn spawn(&mut self, e: Ent) {
        match &self[e].kind {
            Kind::LogicRelay { .. }
            | Kind::LogicTimer(_)
            | Kind::LogicBranch(_)
            | Kind::MathCounter(_)
            | Kind::EnvGlobal(_)
            | Kind::PathCorner(_)
            | Kind::PathTrack(_) => logic::spawn(self, e),
            Kind::Filter(_) | Kind::Trigger(_) => triggers::spawn(self, e),
            Kind::Brush(_) => brush::spawn(self, e),
            Kind::Ladder(_) => brush::spawn_ladder(self, e),
            Kind::PropPhysics(_) => props::spawn_physics(self, e),
            Kind::PropDynamic(_) => props::spawn_dynamic(self, e),
            Kind::AmbientGeneric(_)
            | Kind::EnvSoundscape(_)
            | Kind::VisualToggle
            | Kind::PointViewControl(_)
            | Kind::ScriptIntro => env::spawn(self, e),
            Kind::PropPortal(_)
            | Kind::WeaponPortalgun
            | Kind::PortalDetector(_)
            | Kind::NoPortalVolume(_)
            | Kind::EnergyBall(_)
            | Kind::BallLauncher(_) => portal::entities::spawn(self, e),
            Kind::Actor(_) => ai::actor::spawn(self, e),
            Kind::AiGoalPolice(_) | Kind::AiScriptConditions(_) | Kind::NpcMaker(_) => ai::scripted::spawn(self, e),
            _ => self.base_spawn(e),
        }
    }

    /// CBaseEntity::Activate: every map entity has spawned.
    pub fn base_activate(&mut self, e: Ent) {
        if !self[e].parent_name.is_empty() {
            let name = self[e].parent_name.clone();
            if let Some(p) = self.find_by_name(&name) {
                self.set_parent(e, Some(p));
            }
        }
    }

    pub fn activate(&mut self, e: Ent) {
        self.base_activate(e);
        match &self[e].kind {
            Kind::LogicAuto | Kind::LogicRelay { .. } | Kind::PathTrack(_) => logic::activate(self, e),
            Kind::Filter(_) | Kind::Trigger(_) => triggers::activate(self, e),
            Kind::Brush(_) => brush::activate(self, e),
            Kind::PhysConstraint(_) => {
                let at = self.curtime + 0.02;
                self[e].set_think(Some(props::make_constraint), at);
            }
            Kind::PropPortal(_) | Kind::BallLauncher(_) => portal::entities::activate(self, e),
            Kind::ScriptedSequence(_) => ai::scripted::activate(self, e),
            _ => {}
        }
    }

    /// `next_think` came due.
    pub fn think(&mut self, e: Ent) {
        if !self[e].is_sp {
            if let Some(f) = self[e].think_fn {
                f(self, e);
            }
            return;
        }
        let now = self.curtime + TIME_EPS;
        if self[e].main_at >= 0.0 && self[e].main_at <= now {
            self[e].main_at = -1.0;
            if let Some(f) = self[e].think_fn {
                f(self, e);
            }
        }
        if let Some(f) = self[e].ctx_fn
            && self[e].ctx_at >= 0.0
            && self[e].ctx_at <= now
        {
            self[e].ctx_at = -1.0;
            f(self, e);
        }
        self[e].rearm();
    }

    /// What runs every tick besides thinks: movers, actors, scenes.
    pub(crate) fn simulate(&mut self, e: Ent) {
        match &self[e].kind {
            Kind::Brush(_) => brush::simulate(self, e),
            Kind::PropDynamic(_) => props::simulate_door(self, e),
            Kind::PhysThruster(_) => props::simulate_thruster(self, e),
            Kind::PortalDetector(_) | Kind::EnergyBall(_) => portal::entities::simulate(self, e),
            Kind::Actor(_) => ai::actor::simulate(self, e),
            Kind::ChoreographedScene(_) => ai::scene::simulate(self, e),
            _ => {}
        }
    }

    pub fn accept_input(&mut self, e: Ent, i: &Input) -> bool {
        match &self[e].kind {
            Kind::LogicRelay { .. }
            | Kind::LogicTimer(_)
            | Kind::LogicCase(_)
            | Kind::LogicBranch(_)
            | Kind::MathCounter(_)
            | Kind::MathRemap
            | Kind::EnvGlobal(_)
            | Kind::LogicAutosave
            | Kind::PointTemplate
            | Kind::EnvEntityMaker
            | Kind::PointTeleport
            | Kind::PointClientCommand
            | Kind::InertLogic
            | Kind::PathCorner(_)
            | Kind::PathTrack(_) => logic::input(self, e, i),
            Kind::Filter(_) | Kind::Trigger(_) => triggers::input(self, e, i),
            Kind::Brush(_) => brush::input(self, e, i),
            Kind::Ladder(_) => brush::input_ladder(self, e, i),
            Kind::PropPhysics(_) => props::input_physics(self, e, i),
            Kind::PropDynamic(_) => props::input_dynamic(self, e, i),
            Kind::PhysThruster(_) => props::input_thruster(self, e, i),
            Kind::AmbientGeneric(_)
            | Kind::EnvSoundscape(_)
            | Kind::EnvFade
            | Kind::EnvShake
            | Kind::EnvMessage
            | Kind::GameText
            | Kind::EnvHudHint
            | Kind::EnvZoom
            | Kind::EnvCredits
            | Kind::VisualToggle
            | Kind::PointViewControl(_)
            | Kind::ScriptIntro
            | Kind::EnvPhysExplosion
            | Kind::EnvPhysImpact => env::input(self, e, i),
            Kind::PropPortal(_)
            | Kind::WeaponPortalgun
            | Kind::PortalDetector(_)
            | Kind::NoPortalVolume(_)
            | Kind::EnergyBall(_)
            | Kind::BallLauncher(_) => portal::entities::input(self, e, i),
            Kind::Actor(_) => ai::actor::input(self, e, i),
            Kind::ChoreographedScene(_) => ai::scene::input(self, e, i),
            Kind::ScriptedSequence(_)
            | Kind::AiScriptedSchedule
            | Kind::AiGoalActBusy
            | Kind::AiGoalActBusyQueue(_)
            | Kind::AiGoalPolice(_)
            | Kind::AiScriptConditions(_)
            | Kind::NpcMaker(_) => ai::scripted::input(self, e, i),
            Kind::Point | Kind::Plain | Kind::Player(_) | Kind::LogicAuto | Kind::PhysConstraint(_) => {
                self.base_input(e, i)
            }
        }
    }

    /// CBaseEntity::AcceptInput: the inputs every entity has. True when it was one.
    pub fn base_input(&mut self, e: Ent, i: &Input) -> bool {
        let int = || atoi(i.value);
        match i.name {
            "kill" => self.remove(e),
            // Two that are each other's parent go once (the TypeScript runs out of stack on them).
            "killhierarchy" if self.killing.contains(&e) => {}
            "killhierarchy" => {
                self.killing.push(e);
                for c in self.entities() {
                    if !self[c].removed && self[c].parent == e.id {
                        self.accept_input(c, &Input { name: "killhierarchy", value: "", ..*i });
                    }
                }
                self.killing.pop();
                self.remove(e);
            }
            "addoutput" => {
                if let Some((output, action)) = parse_add_output(i.value) {
                    self[e].output_mut(output).actions.push(action);
                } else if let Some(sp) = i.value.find(' ').filter(|&s| s > 0) {
                    let (k, v) = i.value.split_at(sp);
                    self.key_value(e, &k.to_lowercase(), source_formats::keyvalues::js_trim(v));
                }
            }
            "fireuser1" => self.fire(e, "OnUser1", i.activator),
            "fireuser2" => self.fire(e, "OnUser2", i.activator),
            "fireuser3" => self.fire(e, "OnUser3", i.activator),
            "fireuser4" => self.fire(e, "OnUser4", i.activator),
            "setparent" => {
                let p = if i.value.is_empty() { None } else { self.find_for(e, i.value, i.activator, i.caller) };
                self.set_parent(e, p);
            }
            "clearparent" => self.set_parent(e, None),
            "setteam" | "setteamnum" => self[e].team = js::to_int32(int()),
            "alpha" => self[e].render_alpha = js::max(0.0, js::min(255.0, int())),
            "color" => self[e].render_color = parse_color(i.value),
            "disabledraw" => self[e].effects |= EF_NODRAW,
            "enabledraw" => self[e].effects &= !EF_NODRAW,
            "skin" => self[e].skin = int(),
            "sethealth" => {
                // Up to the value, or down to it through the damage path.
                let target = int();
                let ent = &mut self[e];
                if ent.take_damage == DAMAGE_NO {
                    ent.health = target;
                } else if target > ent.health {
                    let more = target - ent.health;
                    self.take_health(e, more);
                } else if target < ent.health {
                    let damage = ent.health - target;
                    let info = DamageInfo {
                        attacker: e.id,
                        inflictor: e.id,
                        damage,
                        damage_type: DMG_GENERIC,
                        ..DamageInfo::default()
                    };
                    self.on_take_damage(e, &info);
                }
            }
            "addhealth" => self[e].health += int(),
            "removehealth" => self[e].health -= int(),
            _ => return false,
        }
        true
    }

    pub fn take_health(&mut self, e: Ent, amount: f64) -> f64 {
        let ent = &mut self[e];
        if ent.take_damage == DAMAGE_NO {
            return 0.0;
        }
        let max = if ent.max_health > 0.0 { ent.max_health } else { f64::INFINITY };
        let before = ent.health;
        ent.health = js::min(max, before + amount);
        ent.health - before
    }

    /// The damage taken, 0 when it was ignored.
    pub fn on_take_damage(&mut self, e: Ent, info: &DamageInfo) -> f64 {
        match &self[e].kind {
            Kind::Player(_) => return self.player_take_damage(info),
            Kind::PropPhysics(_) => return props::take_damage(self, e, info),
            Kind::Actor(_) => return ai::actor::take_damage(self, e, info),
            Kind::Brush(_) => {
                if let Some(d) = brush::take_damage(self, e, info) {
                    return d;
                }
            }
            _ => {}
        }
        let ent = &mut self[e];
        if ent.take_damage == DAMAGE_NO || ent.take_damage == DAMAGE_EVENTS_ONLY {
            return 0.0;
        }
        ent.health -= info.damage;
        if ent.health <= 0.0 {
            ent.take_damage = DAMAGE_NO;
            self.remove(e);
        }
        info.damage
    }

    pub(crate) fn on_remove(&mut self, e: Ent) {
        match &self[e].kind {
            Kind::Trigger(_) | Kind::WeaponPortalgun => self.unregister_trigger(e),
            Kind::Brush(_) => brush::on_remove(self, e),
            Kind::PropPhysics(_) => {
                self.unregister_body(e);
                state!(self, e, PropPhysics).phys = None;
            }
            Kind::PropDynamic(_) => props::remove_dynamic(self, e),
            Kind::PointViewControl(_) => env::disable_view(self, e),
            Kind::PropPortal(_) | Kind::EnergyBall(_) => portal::entities::on_remove(self, e),
            Kind::Actor(_) => ai::actor::on_remove(self, e),
            _ => {}
        }
    }

    pub fn is_solid(&self, e: Ent) -> bool {
        match &self[e].kind {
            Kind::PropDynamic(p) => p.is_solid(),
            Kind::Actor(a) => a.is_solid(&self[e]),
            Kind::Player(p) => p.is_solid(),
            _ => self[e].core.is_solid(),
        }
    }

    pub fn is_trigger(&self, e: Ent) -> bool {
        matches!(self[e].kind, Kind::Trigger(_)) || self[e].core.is_trigger()
    }

    pub fn alive(&self, e: Ent) -> bool {
        !self[e].removed && !matches!(&self[e].kind, Kind::Player(p) if p.dead)
    }

    // ─── +use ───

    /// Whether +use looks at this entity at all.
    pub fn is_usable(&self, e: Ent) -> bool {
        let f = self[e].spawnflags;
        match &self[e].kind {
            Kind::Brush(b) => b.is_usable(f),
            Kind::Ladder(l) => !l.disabled,
            Kind::PropPhysics(p) => p.phys.is_some(),
            Kind::PropDynamic(p) => p.is_usable(f),
            Kind::WeaponPortalgun => true,
            Kind::Actor(a) => a.is_usable(),
            _ => false,
        }
    }

    pub fn use_entity(&mut self, e: Ent, activator: Ent) {
        match &self[e].kind {
            Kind::Brush(_) => brush::use_brush(self, e, activator),
            Kind::Ladder(_) => {
                if activator == self.player {
                    self.mount_ladder(e);
                }
            }
            Kind::PropPhysics(_) => {
                if self[e].spawnflags & 256 != 0 {
                    self.fire(e, "OnPlayerUse", Some(activator));
                }
            }
            Kind::PropDynamic(_) => props::use_dynamic(self, e, activator),
            Kind::WeaponPortalgun => portal::entities::give_gun(self, e, activator),
            Kind::Actor(_) => self.fire(e, "OnPlayerUse", Some(activator)),
            _ => {}
        }
    }

    // ─── Touching ───

    /// Who touches triggers besides the player.
    pub(crate) fn touch_candidate(&self, e: Ent) -> bool {
        match &self[e].kind {
            Kind::PropPhysics(p) => p.phys.is_some() && !p.dissolving,
            Kind::Brush(b) => matches!(b.class, brush::BrushClass::Physbox { .. }),
            Kind::Actor(a) => !a.dead,
            Kind::EnergyBall(_) => true,
            _ => false,
        }
    }

    pub(crate) fn touch_disabled(&self, t: Ent) -> bool {
        matches!(&self[t].kind, Kind::Trigger(s) if s.disabled)
    }

    // ─── Outputs ───

    /// Fires an output if anything is connected to it.
    pub fn fire(&mut self, e: Ent, output: &str, activator: Option<Ent>) {
        self.fire_value(e, output, activator, "");
    }

    pub fn fire_value(&mut self, e: Ent, output: &str, activator: Option<Ent>, value: &str) {
        let now = self.curtime;
        let ent = &mut self.objects[e.serial as usize];
        let output: Option<&mut EntityOutput> =
            ent.core.outputs.iter_mut().find(|o| o.name.eq_ignore_ascii_case(output));
        if let Some(o) = output {
            o.fire(&mut self.queue, now, activator, Some(e), value, 0.0);
        }
    }

    pub fn set_parent(&mut self, e: Ent, parent: Option<Ent>) {
        let Some(p) = parent else {
            self[e].parent = NO_ENTITY;
            return;
        };
        let (origin, angles) = (self[p].origin, self[p].angles);
        let ent = &mut self[e];
        ent.parent = p.id;
        ent.parent_offset = ent.origin - origin;
        ent.parent_angles_at_set = angles;
        ent.angles_at_set = ent.angles;
    }

    // ─── Animation ───

    fn sequence_where(&self, e: Ent, pick: impl Fn(&MdlSequence) -> bool) -> Option<MdlSequence> {
        if self[e].model.is_empty() {
            return None;
        }
        self.assets.model(&self[e].model)?.sequences.iter().find(|s| pick(s)).cloned()
    }

    pub fn find_sequence(&self, e: Ent, name: &str) -> Option<MdlSequence> {
        let lc = name.to_lowercase();
        self.sequence_where(e, |s| s.name.to_lowercase() == lc)
    }

    /// A sequence of an activity (ACT_IDLE).
    pub fn find_activity(&self, e: Ent, activity: &str) -> Option<MdlSequence> {
        let uc = activity.to_uppercase();
        self.sequence_where(e, |s| s.activity.to_uppercase() == uc)
    }

    /// Starts a sequence at the authored rate or another; gives its length in seconds, 0 when the model lacks it.
    pub fn play_sequence(&mut self, e: Ent, name: &str, rate: f64, looped: bool) -> f64 {
        let seq = self.find_sequence(e, name);
        let duration = seq.as_ref().map_or(0.0, |s| s.duration);
        let start_time = self.curtime;
        self[e].anim = Some(AnimState {
            sequence: seq.map_or_else(|| name.to_owned(), |s| s.name),
            start_time,
            rate,
            looped,
            duration,
        });
        if rate > 0.0 { duration / rate } else { duration }
    }

    /// 0 to 1 of the sequence that plays.
    pub fn anim_cycle(&self, e: Ent) -> f64 {
        let Some(a) = self[e].anim.as_ref().filter(|a| a.duration > 0.0) else { return 0.0 };
        let t = ((self.curtime - a.start_time) * a.rate) / a.duration;
        if a.looped { t - t.floor() } else { js::min(1.0, js::max(0.0, t)) }
    }

    pub fn is_not_solid_flag(&self, e: Ent) -> bool {
        self[e].solid_flags & FSOLID_NOT_SOLID != 0
    }
}

/// `value.split(/\s+/)`: a word that is "" stands before a space at the beginning and after one at the end.
pub(crate) fn js_words(value: &str) -> impl Iterator<Item = &str> {
    let edge = |at_edge: bool| at_edge.then_some("").into_iter();
    let words = value.split(is_js_space).filter(|w| !w.is_empty());
    let none = value.chars().all(is_js_space);
    edge(none || value.starts_with(is_js_space))
        .chain(words)
        .chain(edge(!value.is_empty() && value.ends_with(is_js_space)))
}

/// `parseFloat(value) || fallback`.
pub(crate) fn float_or(value: &str, fallback: f64) -> f64 {
    let n = js_parse_float(value);
    if n == 0.0 || n.is_nan() { fallback } else { n }
}

/// `parseFloat(value) || 0`. An endless number stays endless, as in the TypeScript.
pub(crate) fn float(value: &str) -> f64 {
    float_or(value, 0.0)
}

/// `kvNumber(key, fallback) || fallback`.
pub(crate) fn kv_or(e: &Entity, key: &str, fallback: f64) -> f64 {
    let n = e.kv_number(key, fallback);
    if n == 0.0 { fallback } else { n }
}
