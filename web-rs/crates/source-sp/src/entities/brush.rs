//! `entities/brush.ts`: brush entities (doors.cpp, bmodels.cpp, buttons.cpp, trains.cpp, func_break.cpp,
//! physobj.cpp). Every solid one has a kinematic body from its brushes, so that props collide with it; traces
//! use the map's own brush model. Movers go through `SpWorld::move_brush`, which pushes and carries the player.

use super::base::{Ent, Input, Kind, float, float_or, kv_or, state};
use super::props::GLASS_OR_CRATE;
use crate::constants::DMG_CRUSH;
use crate::math::{hypot2, hypot3};
use crate::physics::brush_hulls::brush_vertices;
use crate::physics::{ALL_GROUPS, BodyId, BodyInit, BodyKind, phys_group};
use crate::world::SpWorld;
use crate::world::events::{EffectKind, SoundEvent, SpEvent};
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::collision::MapWorld;
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{DAMAGE_YES, EF_NODRAW, FSOLID_NOT_SOLID, MOVETYPE_PUSH};
use source_sim::types::NO_ENTITY;

/// CONTENTS_SOLID, WINDOW, GRATE, MOVEABLE: what physics collides with.
pub(crate) const PHYSICS_CONTENTS: u32 = 0x1 | 0x2 | 0x8 | 0x4000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorClass {
    /// Slides along `movedir`.
    Door,
    /// Turns about its origin.
    Rotating,
    /// CBaseButton: a door that is pressed.
    Button,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorState {
    AtTop,
    AtBottom,
    GoingUp,
    GoingDown,
}

#[derive(Clone, Debug)]
pub struct Door {
    pub class: DoorClass,
    pub pos1: Vec3,
    pub pos2: Vec3,
    pub ang1: Vec3,
    pub ang2: Vec3,
    pub speed: f64,
    pub wait: f64,
    pub state: DoorState,
    pub locked: bool,
    pub dmg: f64,
    pub force_closed: bool,
    /// 0 to 1 from the first place to the second.
    pub progress: f64,
}

#[derive(Clone, Debug, Default)]
pub struct TrackTrain {
    pub max_speed: f64,
    pub speed: f64,
    /// The node ahead and the one left behind.
    pub next: Option<Ent>,
    pub prev_node: Option<Ent>,
    pub height: f64,
    pub moving: bool,
}

#[derive(Clone, Debug)]
pub struct Train {
    pub speed: f64,
    pub target: Option<Ent>,
    pub moving: bool,
    pub wait_until: f64,
}

impl Default for Train {
    fn default() -> Self {
        Train { speed: 100.0, target: None, moving: false, wait_until: 0.0 }
    }
}

#[derive(Clone, Debug)]
pub enum BrushClass {
    /// func_brush and its kin.
    Func {
        disabled: bool,
    },
    ClipVPhysics,
    Door(Door),
    Rotating {
        speed: f64,
        max_speed: f64,
        axis: Vec3,
    },
    TrackTrain(TrackTrain),
    Train(Train),
    Breakable,
    Physbox {
        prevent_pickup: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Brush {
    pub phys: Option<BodyId>,
    /// Solid to props, and to the player through the map.
    pub solid: bool,
    pub class: BrushClass,
}

impl Brush {
    pub fn new(class: BrushClass) -> Box<Self> {
        Box::new(Brush { phys: None, solid: true, class })
    }

    pub fn door(class: DoorClass) -> Box<Self> {
        Self::new(BrushClass::Door(Door {
            class,
            pos1: Vec3::ZERO,
            pos2: Vec3::ZERO,
            ang1: Vec3::ZERO,
            ang2: Vec3::ZERO,
            speed: 100.0,
            wait: 3.0,
            state: DoorState::AtBottom,
            locked: false,
            dmg: 0.0,
            force_closed: false,
            progress: 0.0,
        }))
    }

    pub fn is_usable(&self, spawnflags: u32) -> bool {
        match &self.class {
            BrushClass::Door(d) if d.class == DoorClass::Button => spawnflags & 1024 != 0,
            BrushClass::Door(_) => spawnflags & 256 != 0 && spawnflags & 32768 == 0,
            _ => false,
        }
    }
}

/// The state of a door, a train and so on, where the caller knows the class.
macro_rules! class {
    ($w:expr, $e:expr, $variant:ident) => {
        match &mut state!($w, $e, Brush).class {
            BrushClass::$variant(s) => s,
            _ => unreachable!("the class of a brush never changes"),
        }
    };
}

fn brush_of(w: &SpWorld, e: Ent) -> &Brush {
    match &w[e].kind {
        Kind::Brush(b) => b,
        _ => unreachable!("a brush entity"),
    }
}

/// The class of a brush entity, copied: its state never holds a borrow while the world moves.
fn class_of(w: &SpWorld, e: Ent) -> BrushClass {
    brush_of(w, e).class.clone()
}

/// The hulls of the model's brushes, model space.
fn brush_hulls(w: &SpWorld, e: Ent) -> Vec<Vec<f32>> {
    let model = w[e].bsp_model;
    if model <= 0 {
        return Vec::new();
    }
    w.map
        .model_brushes(model as usize)
        .iter()
        .filter(|&&b| w.bsp.brushes.contents[b] as u32 & PHYSICS_CONTENTS != 0)
        .filter_map(|&b| brush_vertices(&w.bsp, b))
        .collect()
}

fn create_body(w: &mut SpWorld, e: Ent, membership: u32) {
    if brush_of(w, e).phys.is_some() || w[e].bsp_model <= 0 {
        return;
    }
    let hulls = brush_hulls(w, e);
    if hulls.is_empty() {
        return;
    }
    let init = BodyInit {
        membership: Some(membership),
        filter: Some(ALL_GROUPS),
        no_trace: true,
        ..BodyInit::new(e.id, BodyKind::Kinematic, hulls, w[e].origin, w[e].angles)
    };
    let body = w.create_body(init);
    state!(w, e, Brush).phys = body;
}

/// Solidity for traces and physics alike.
fn set_solid(w: &mut SpWorld, e: Ent, on: bool) {
    state!(w, e, Brush).solid = on;
    w.set_brush_solid(e, on);
    if on {
        create_body(w, e, phys_group::BRUSH);
    }
    if let Some(b) = brush_of(w, e).phys {
        w.physics.set_groups(b, if on { phys_group::BRUSH } else { 0 }, ALL_GROUPS);
    }
}

fn sync_body(w: &mut SpWorld, e: Ent) {
    if let Some(b) = brush_of(w, e).phys {
        let (o, a) = (w[e].origin, w[e].angles);
        w.physics.set_kinematic_target(b, o, a);
    }
}

/// To a world pose, pushing and carrying the player; false when blocked. A parented mover moves in its
/// parent's frame.
fn move_to(w: &mut SpWorld, e: Ent, origin: Vec3, angles: Vec3) -> bool {
    if w[e].parent != NO_ENTITY {
        if w.entity(w[e].parent).is_some() {
            let by = origin - w[e].origin;
            w[e].parent_offset += by;
        }
        let turn = angles - w[e].angles;
        w[e].angles_at_set += turn;
        w[e].origin = origin;
        w[e].angles = angles;
        w.sync_brush_model(e);
        sync_body(w, e);
        return true;
    }
    let ok = w.move_brush(e, origin, angles);
    sync_body(w, e);
    ok
}

fn sound(w: &mut SpWorld, e: Ent, key: &str, stop: bool) {
    let name = w[e].kv_str(key);
    named_sound(w, e, name, stop);
}

fn named_sound(w: &mut SpWorld, e: Ent, name: String, stop: bool) {
    if !name.is_empty() && name != "0" && w[e].spawnflags & 4096 == 0 {
        w.emit_sound(SoundEvent { name, entity: Some(e.id), stop: Some(stop), ..SoundEvent::default() });
    }
}

pub(super) fn spawn(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let class = class_of(w, e);
    if matches!(class, BrushClass::Physbox { .. }) {
        return spawn_physbox(w, e);
    }
    let model = w[e].bsp_model;
    let solid = model > 0 && w.map.is_model_solid(model as usize);
    state!(w, e, Brush).solid = solid;
    if solid {
        create_body(w, e, phys_group::BRUSH);
    }
    let f = w[e].spawnflags;
    match class {
        BrushClass::Func { .. } => {
            if never_solid(w, e) {
                set_solid(w, e, false);
            }
            if w[e].kv_bool("StartDisabled", false) {
                turn(w, e, false);
            }
        }
        BrushClass::ClipVPhysics => {
            w.set_brush_solid(e, false);
            create_body(w, e, phys_group::VPHYSICS_CLIP);
            if w[e].kv_bool("StartDisabled", false)
                && let Some(b) = brush_of(w, e).phys
            {
                w.physics.set_groups(b, 0, 0);
            }
        }
        BrushClass::Door(d) => spawn_door(w, e, d),
        BrushClass::Rotating { mut axis, .. } => {
            let max_speed = w[e].kv_number("maxspeed", 100.0);
            if f & 4 != 0 {
                axis = vec3(1.0, axis.y, 0.0);
            } else if f & 8 != 0 {
                axis = vec3(axis.x, 1.0, 0.0);
            }
            if f & 2 != 0 {
                let r = -(axis.x + axis.y + axis.z);
                axis = vec3(r, r, r);
            }
            let speed = if f & 1 != 0 { max_speed } else { 0.0 };
            state!(w, e, Brush).class = BrushClass::Rotating { speed, max_speed, axis };
        }
        BrushClass::TrackTrain(_) => {
            w[e].move_type = MOVETYPE_PUSH;
            let k = |k: &str, d: f64| w[e].kv_number(k, d);
            let t = TrackTrain {
                max_speed: k("startspeed", 100.0),
                speed: k("speed", 0.0),
                height: k("height", 0.0),
                ..TrackTrain::default()
            };
            state!(w, e, Brush).class = BrushClass::TrackTrain(t);
            if f & 8 != 0 {
                set_solid(w, e, false);
            }
        }
        BrushClass::Train(_) => {
            w[e].move_type = MOVETYPE_PUSH;
            class!(w, e, Train).speed = kv_or(&w[e], "speed", 100.0);
        }
        BrushClass::Breakable => {
            if w[e].health > 0.0 && f & 1 == 0 {
                w[e].take_damage = DAMAGE_YES;
            }
        }
        BrushClass::Physbox { .. } => {}
    }
}

pub(super) fn activate(w: &mut SpWorld, e: Ent) {
    match &brush_of(w, e).class {
        BrushClass::TrackTrain(_) => {
            // CFuncTrackTrain::Activate schedules Find once every parent link exists.
            let at = w.curtime + 0.1;
            w[e].set_think(Some(track_train_find), at);
        }
        BrushClass::Train(_) => {
            let name = w[e].kv_str("target");
            let Some(t) = w.find_by_name(&name).filter(|&t| matches!(w[t].kind, Kind::PathCorner(_))) else { return };
            let (o, a) = (w[t].origin, w[e].angles);
            move_to(w, e, o, a);
            let next = w.path_corner_next(t);
            class!(w, e, Train).target = next;
        }
        _ => {}
    }
}

pub(super) fn simulate(w: &mut SpWorld, e: Ent) {
    match class_of(w, e) {
        BrushClass::Door(_) => simulate_door(w, e),
        BrushClass::Rotating { speed, axis, .. } => {
            if speed == 0.0 {
                return;
            }
            let d = speed * w.tick();
            // Pitch turns about Y, yaw about Z, roll about X.
            let (o, a) = (w[e].origin, w[e].angles);
            move_to(w, e, o, vec3(a.x + axis.y * d, a.y + axis.z * d, a.z + axis.x * d));
        }
        BrushClass::TrackTrain(_) => simulate_track_train(w, e),
        BrushClass::Train(_) => simulate_train(w, e),
        _ => {}
    }
}

pub(super) fn on_remove(w: &mut SpWorld, e: Ent) {
    if let Some(b) = state!(w, e, Brush).phys.take() {
        w.physics.remove_body(b);
    }
}

/// After a checkpoint: a body destroyed since it comes back.
pub(crate) fn restore_physics(w: &mut SpWorld, e: Ent) {
    if brush_of(w, e).phys.is_some_and(|b| w.physics[b].removed) {
        state!(w, e, Brush).phys = None;
    }
    if brush_of(w, e).solid {
        create_body(w, e, phys_group::BRUSH);
    }
    sync_body(w, e);
}

// ─── func_brush ───

fn never_solid(w: &SpWorld, e: Ent) -> bool {
    w[e].classname == "func_illusionary" || w[e].kv_number("Solidity", 0.0) == 1.0
}

/// A func_brush that blocks only one class (excludednpc with invert_exclusion) lets the player through.
pub(crate) fn passable_to_player(w: &SpWorld, e: Ent) -> bool {
    let ex = w[e].kv_str("excludednpc").to_lowercase();
    if ex.is_empty() {
        return false;
    }
    if w[e].kv_bool("invert_exclusion", false) { ex != "player" } else { ex == "player" }
}

/// Whether it blocks a class (the energy ball asks).
pub(crate) fn blocks_class(w: &SpWorld, e: Ent, class: &str) -> bool {
    let ex = w[e].kv_str("excludednpc").to_lowercase();
    ex.is_empty() || (ex == class) == w[e].kv_bool("invert_exclusion", false)
}

fn turn(w: &mut SpWorld, e: Ent, on: bool) {
    state!(w, e, Brush).class = BrushClass::Func { disabled: !on };
    if on {
        w[e].effects &= !EF_NODRAW;
    } else {
        w[e].effects |= EF_NODRAW;
    }
    if never_solid(w, e) {
        return;
    }
    let always = w[e].kv_number("Solidity", 0.0) == 2.0;
    set_solid(w, e, always || on);
}

// ─── Doors and buttons ───

fn spawn_door(w: &mut SpWorld, e: Ent, mut d: Door) {
    let ent = &mut w[e];
    ent.move_type = MOVETYPE_PUSH;
    let f = ent.spawnflags;
    d.speed = kv_or(ent, "speed", 100.0);
    d.wait = ent.kv_number("wait", 3.0);
    d.dmg = ent.kv_number("dmg", 0.0);
    d.force_closed = ent.kv_bool("forceclosed", false);
    d.locked = f & 2048 != 0;
    d.pos1 = ent.origin;
    d.ang1 = ent.angles;
    if d.class == DoorClass::Rotating {
        d.pos2 = ent.origin;
        let dist = ent.kv_number("distance", 90.0);
        let axis = if f & 64 != 0 {
            vec3(0.0, 0.0, 1.0)
        } else if f & 128 != 0 {
            vec3(1.0, 0.0, 0.0)
        } else {
            vec3(0.0, 1.0, 0.0)
        };
        let sign = if f & 2 != 0 { -1.0 } else { 1.0 };
        let a = d.ang1;
        d.ang2 = vec3(a.x + axis.x * dist * sign, a.y + axis.y * dist * sign, a.z + axis.z * dist * sign);
    } else {
        let md = ent.kv.as_ref().and_then(|kv| kv.get_vec3("movedir")).unwrap_or_default();
        let dir = angle_vectors(md).forward;
        let size = ent.maxs - ent.mins;
        let travel = (dir.x * (size.x - 2.0)).abs() + (dir.y * (size.y - 2.0)).abs() + (dir.z * (size.z - 2.0)).abs()
            - ent.kv_number("lip", 0.0);
        d.pos2 = d.pos1.ma(travel, dir);
        d.ang2 = d.ang1;
        if d.class == DoorClass::Button && f & 1 != 0 {
            d.pos2 = d.pos1; // it does not move
        }
    }
    let button = d.class == DoorClass::Button;
    state!(w, e, Brush).class = BrushClass::Door(d);
    if f & 8 != 0 {
        set_solid(w, e, false); // passable
    }
    if f & 1 != 0 || w[e].kv_number("spawnpos", 0.0) == 1.0 {
        let d = class!(w, e, Door);
        d.state = DoorState::AtTop;
        d.progress = 1.0;
        apply_progress(w, e);
    }
    if button && w[e].health > 0.0 {
        w[e].take_damage = DAMAGE_YES;
    }
}

/// Units or degrees from the first place to the second.
fn travel(d: &Door) -> f64 {
    if d.class == DoorClass::Rotating {
        let t = d.ang2 - d.ang1;
        return js::max(1.0, t.x.abs() + t.y.abs() + t.z.abs());
    }
    let l = hypot3(d.pos2 - d.pos1);
    if l == 0.0 || l.is_nan() { 1.0 } else { l }
}

fn apply_progress(w: &mut SpWorld, e: Ent) -> bool {
    let d = class!(w, e, Door);
    let (o, a) = (d.pos1.lerp(d.pos2, d.progress), d.ang1.lerp(d.ang2, d.progress));
    move_to(w, e, o, a)
}

fn is_open(d: &Door) -> bool {
    matches!(d.state, DoorState::AtTop | DoorState::GoingUp)
}

fn close_think(w: &mut SpWorld, e: Ent) {
    close(w, e, None);
}

fn open(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let d = class!(w, e, Door);
    let (state, wait) = (d.state, d.wait);
    if is_open(d) {
        // Opening an open door starts its wait again.
        if state == DoorState::AtTop && wait >= 0.0 && w[e].spawnflags & 32 == 0 {
            let at = w.curtime + wait;
            w[e].set_think(Some(close_think), at);
        }
        return;
    }
    d.state = DoorState::GoingUp;
    w.fire(e, "OnOpen", activator);
    sound(w, e, "noise1", false);
    w[e].set_think(None, -1.0);
}

fn still(d: &Door) -> bool {
    d.pos2 == d.pos1
}

fn close(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let d = class!(w, e, Door);
    if d.class == DoorClass::Button {
        if d.state != DoorState::AtTop {
            return;
        }
        d.state = DoorState::GoingDown;
        if still(d) {
            d.progress = 0.0;
            arrived(w, e);
        }
        return;
    }
    if matches!(d.state, DoorState::GoingDown | DoorState::AtBottom) {
        return;
    }
    d.state = DoorState::GoingDown;
    w.fire(e, "OnClose", activator);
    sound(w, e, "noise1", false);
    w[e].set_think(None, -1.0);
}

fn simulate_door(w: &mut SpWorld, e: Ent) {
    let tick = w.tick();
    let d = class!(w, e, Door);
    let target = match d.state {
        DoorState::GoingUp => 1.0,
        DoorState::GoingDown => 0.0,
        _ => {
            w[e].velocity = Vec3::ZERO;
            return;
        }
    };
    let step = (d.speed * tick) / travel(d);
    let before = d.progress;
    d.progress = if target > before { js::min(1.0, before + step) } else { js::max(0.0, before - step) };
    let now = d.progress;
    let from = w[e].origin;
    if !apply_progress(w, e) {
        class!(w, e, Door).progress = before;
        return blocked(w, e);
    }
    set_velocity(w, e, from);
    if now == target {
        arrived(w, e);
    }
}

/// What a mover's velocity was over the tick.
fn set_velocity(w: &mut SpWorld, e: Ent, from: Vec3) {
    let dt = w.tick();
    let o = w[e].origin;
    w[e].velocity = vec3((o.x - from.x) / dt, (o.y - from.y) / dt, (o.z - from.z) / dt);
}

fn arrived(w: &mut SpWorld, e: Ent) {
    let d = class!(w, e, Door);
    let up = d.state == DoorState::GoingUp;
    let wait = d.wait;
    let button = d.class == DoorClass::Button;
    d.state = if up { DoorState::AtTop } else { DoorState::AtBottom };
    let toggles = w[e].spawnflags & 32 != 0;
    if button {
        w.fire(e, if up { "OnIn" } else { "OnOut" }, None);
        if up && !toggles && wait >= 0.0 {
            let at = w.curtime + js::max(wait, 0.1);
            w[e].set_think(Some(close_think), at);
        }
        w[e].velocity = Vec3::ZERO;
        return;
    }
    w[e].velocity = Vec3::ZERO;
    sound(w, e, "noise1", true);
    sound(w, e, "noise2", false);
    w.fire(e, if up { "OnFullyOpen" } else { "OnFullyClosed" }, None);
    if up && wait >= 0.0 && !toggles {
        let at = w.curtime + wait;
        w[e].set_think(Some(close_think), at);
    }
}

/// CBaseDoor::Blocked: hurts the player in the way, then turns back unless it is forced shut.
fn blocked(w: &mut SpWorld, e: Ent) {
    let d = class!(w, e, Door).clone();
    let p = w.player;
    if d.dmg > 0.0 {
        w.damage(p, d.dmg, DMG_CRUSH, Some(e), Some(e));
    }
    let opening = d.state == DoorState::GoingUp;
    w.fire(e, if opening { "OnBlockedOpening" } else { "OnBlockedClosing" }, Some(p));
    if d.force_closed && !opening {
        return;
    }
    if d.wait >= 0.0 {
        class!(w, e, Door).state = if opening { DoorState::GoingDown } else { DoorState::GoingUp };
    }
}

pub(super) fn use_brush(w: &mut SpWorld, e: Ent, activator: Ent) {
    let BrushClass::Door(d) = class_of(w, e) else { return };
    if d.class == DoorClass::Button {
        return press(w, e, Some(activator));
    }
    if d.locked {
        w.fire(e, "OnLockedUse", Some(activator));
        return sound(w, e, "locked_sound", false);
    }
    if is_open(&d) && (w[e].spawnflags & 8192 != 0 || d.wait < 0.0) {
        close(w, e, Some(activator));
    } else {
        open(w, e, Some(activator));
    }
}

/// CBaseButton::ButtonActivate.
fn press(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    let d = class!(w, e, Door).clone();
    if d.locked {
        w.fire(e, "OnUseLocked", activator);
        let s = w[e].kv_str("locked_sound");
        let name = if !s.is_empty() && s != "0" { format!("Buttons.snd{s}") } else { String::new() };
        return named_sound(w, e, name, false);
    }
    match d.state {
        DoorState::GoingUp | DoorState::GoingDown => return,
        DoorState::AtTop => {
            // A toggle button goes back out on the next press.
            if w[e].spawnflags & 32 != 0 {
                close(w, e, activator);
                w.fire(e, "OnOut", activator);
            }
            return;
        }
        DoorState::AtBottom => {}
    }
    let s = w[e].kv_number("sounds", 0.0);
    if s != 0.0 {
        let name = format!("Buttons.snd{}", crate::math::js_number_to_string(s));
        w.emit_sound(SoundEvent { name, entity: Some(e.id), ..SoundEvent::default() });
    }
    w.fire(e, "OnPressed", activator);
    let b = class!(w, e, Door);
    b.state = DoorState::GoingUp;
    if still(&d) {
        b.progress = 1.0;
        arrived(w, e);
    }
}

// ─── Trains ───

fn faces_travel(w: &SpWorld, e: Ent) -> bool {
    w[e].kv_number("orientationtype", 1.0) != 0.0 && w[e].spawnflags & 16 == 0
}

fn track_of(w: &SpWorld, name: &str) -> Option<Ent> {
    w.find_by_name(name).filter(|&t| matches!(w[t].kind, Kind::PathTrack(_)))
}

fn heading(dx: f64, dy: f64) -> f64 {
    (js::atan2(dy, dx) * 180.0) / std::f64::consts::PI
}

/// CFuncTrackTrain::Find: to the first node, facing along the path, then ArriveAtNode.
fn track_train_find(w: &mut SpWorld, e: Ent) {
    let name = w[e].kv_str("target");
    let Some(t) = track_of(w, &name) else { return };
    let height = class!(w, e, TrackTrain).height;
    let at = w[t].origin;
    let mut angles = w[e].angles;
    let next = w.path_track_next(t);
    if let Some(n) = next
        && faces_travel(w, e)
    {
        let d = w[n].origin - at;
        if hypot2(d.x, d.y) > 1e-3 {
            angles.y = heading(d.x, d.y);
        }
    }
    w[e].origin = vec3(at.x, at.y, at.z + height);
    w[e].angles = angles;
    w.sync_brush_model(e);
    sync_body(w, e);
    let tt = class!(w, e, TrackTrain);
    tt.prev_node = Some(t);
    tt.next = next;
    if tt.speed != 0.0 {
        tt.moving = true;
    }
    w.fire(t, "OnPass", Some(e));
}

fn simulate_track_train(w: &mut SpWorld, e: Ent) {
    let tick = w.tick();
    let t = class!(w, e, TrackTrain).clone();
    if !t.moving || t.speed == 0.0 || t.next.is_none() {
        w[e].velocity = Vec3::ZERO;
        return;
    }
    let mut budget = t.speed.abs() * tick;
    let from = w[e].origin;
    let mut pos = from;
    let mut guard = 0;
    while budget > 0.0
        && guard < 16
        && let Some(next) = class!(w, e, TrackTrain).next
    {
        guard += 1;
        let n = w[next].origin;
        let target = vec3(n.x, n.y, n.z + t.height);
        let d = target - pos;
        let len = hypot3(d);
        if len <= budget {
            pos = target;
            budget -= len;
            pass_node(w, e, next);
            continue;
        }
        pos.x += (d.x / len) * budget;
        pos.y += (d.y / len) * budget;
        pos.z += (d.z / len) * budget;
        budget = 0.0;
    }
    let mut angles = w[e].angles;
    if faces_travel(w, e) {
        let d = pos - from;
        if hypot2(d.x, d.y) > 1e-3 {
            angles.y = heading(d.x, d.y);
            if class!(w, e, TrackTrain).speed < 0.0 {
                angles.y += 180.0;
            }
        }
    }
    if !move_to(w, e, pos, angles) {
        let dmg = w[e].kv_number("dmg", 0.0);
        if dmg > 0.0 {
            w.damage(w.player, dmg, DMG_CRUSH, Some(e), Some(e));
        }
        return;
    }
    set_velocity(w, e, from);
}

fn pass_node(w: &mut SpWorld, e: Ent, node: Ent) {
    w.fire(node, "OnPass", Some(e));
    let s = w[node].kv_number("speed", 0.0);
    let t = class!(w, e, TrackTrain);
    if s > 0.0 && t.speed != 0.0 {
        t.speed = js::sign(t.speed) * s;
    }
    t.prev_node = Some(node);
    let forward = t.speed >= 0.0;
    // path_track's flag 8 stops the train that passes.
    if w[node].spawnflags & 8 != 0 {
        return stop_track_train(w, e);
    }
    let next = if forward { w.path_track_next(node) } else { w.path_track_previous(node) };
    class!(w, e, TrackTrain).next = next;
    if next.is_none() {
        stop_track_train(w, e);
    }
}

fn stop_track_train(w: &mut SpWorld, e: Ent) {
    if class!(w, e, TrackTrain).moving {
        let name = w[e].kv_str("StopSound");
        w.emit_sound(SoundEvent { name, entity: Some(e.id), ..SoundEvent::default() });
        let name = w[e].kv_str("MoveSound");
        w.emit_sound(SoundEvent { name, entity: Some(e.id), stop: Some(true), ..SoundEvent::default() });
    }
    class!(w, e, TrackTrain).moving = false;
    w[e].velocity = Vec3::ZERO;
}

fn start_track_train(w: &mut SpWorld, e: Ent, speed: f64) {
    class!(w, e, TrackTrain).speed = speed;
    if speed == 0.0 {
        return stop_track_train(w, e);
    }
    let forward = speed > 0.0;
    let t = class!(w, e, TrackTrain).clone();
    let mut next = t.next;
    if let Some(prev) = t.prev_node {
        // From the last node on, or back to the one before it.
        let ahead = w.path_track_next(prev);
        next = if !forward {
            w.path_track_previous(prev)
        } else if next.is_some() && next == ahead {
            next
        } else {
            ahead
        };
    }
    if next.is_none() {
        let name = w[e].kv_str("target");
        if let Some(t) = track_of(w, &name) {
            next = if forward { w.path_track_next(t) } else { w.path_track_previous(t) };
        }
    }
    if !t.moving {
        let name = w[e].kv_str("MoveSound");
        w.emit_sound(SoundEvent { name, entity: Some(e.id), looped: Some(true), ..SoundEvent::default() });
    }
    let t = class!(w, e, TrackTrain);
    t.next = next;
    t.moving = true;
}

fn input_track_train(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let v = float(i.value);
    let t = class!(w, e, TrackTrain).clone();
    let last = if t.speed == 0.0 || t.speed.is_nan() { t.max_speed } else { t.speed };
    match i.name {
        "startforward" => start_track_train(w, e, t.max_speed),
        "startbackward" => start_track_train(w, e, -t.max_speed),
        "stop" => stop_track_train(w, e),
        "resume" => start_track_train(w, e, last),
        "toggle" if t.moving => stop_track_train(w, e),
        "toggle" => start_track_train(w, e, last),
        "reverse" => start_track_train(w, e, -last),
        "setspeed" => {
            let sign = if t.speed < 0.0 { -1.0 } else { 1.0 };
            start_track_train(w, e, t.max_speed * js::min(1.0, js::max(0.0, v)) * sign);
        }
        "setspeedreal" => start_track_train(w, e, v),
        "setspeeddir" => start_track_train(w, e, t.max_speed * v),
        "setmaxspeed" => class!(w, e, TrackTrain).max_speed = v,
        "teleporttopathtrack" => {
            if let Some(n) = track_of(w, i.value) {
                let (o, a) = (w[n].origin, w[e].angles);
                move_to(w, e, vec3(o.x, o.y, o.z + t.height), a);
                let next = w.path_track_next(n);
                let t = class!(w, e, TrackTrain);
                t.prev_node = Some(n);
                t.next = next;
            }
        }
        _ => return w.base_input(e, i),
    }
    true
}

fn simulate_train(w: &mut SpWorld, e: Ent) {
    let t = class!(w, e, Train).clone();
    let Some(target) = t.target.filter(|_| t.moving && w.curtime >= t.wait_until) else { return };
    let (from, angles, to) = (w[e].origin, w[e].angles, w[target].origin);
    let d = to - from;
    let len = hypot3(d);
    let step = t.speed * w.tick();
    if len <= step {
        move_to(w, e, to, angles);
        w.fire(target, "OnPass", Some(e));
        let (wait, s) = (w[target].kv_number("wait", 0.0), w[target].kv_number("speed", 0.0));
        let next = w.path_corner_next(target).filter(|&n| matches!(w[n].kind, Kind::PathCorner(_)));
        let until = w.curtime + wait;
        let t = class!(w, e, Train);
        if wait == -1.0 {
            t.moving = false;
        } else {
            t.wait_until = until;
        }
        if s > 0.0 {
            t.speed = s;
        }
        t.target = next;
        return;
    }
    let to = vec3(from.x + (d.x / len) * step, from.y + (d.y / len) * step, from.z + (d.z / len) * step);
    move_to(w, e, to, angles);
}

// ─── Breakables and physics boxes ───

fn break_now(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    if w[e].removed {
        return;
    }
    w.fire(e, "OnBreak", activator);
    let pos = w[e].world_space_center();
    w.emit(SpEvent::Effect { kind: EffectKind::Break, pos, normal: None, entity: Some(e.id), magnitude: None });
    let name = GLASS_OR_CRATE[usize::from(w[e].kv_number("material", 0.0) != 0.0)].into();
    w.emit_sound(SoundEvent { name, pos: Some(pos), ..SoundEvent::default() });
    w.remove(e);
}

/// `None` leaves it to CBaseEntity.
pub(super) fn take_damage(w: &mut SpWorld, e: Ent, info: &DamageInfo) -> Option<f64> {
    let attacker = w.entity(info.attacker);
    match &brush_of(w, e).class {
        BrushClass::Door(d) if d.class == DoorClass::Button => {
            if w[e].health <= 0.0 {
                return Some(0.0);
            }
            w.fire(e, "OnDamaged", attacker);
            press(w, e, attacker);
            Some(info.damage)
        }
        BrushClass::Breakable => {
            if w[e].take_damage != DAMAGE_YES {
                return Some(0.0);
            }
            if w.hurt_by(e, info, attacker) {
                break_now(w, e, attacker);
            }
            Some(info.damage)
        }
        _ => None,
    }
}

/// func_physbox: a dynamic body in place of the kinematic one; traces no longer see the brush model.
fn spawn_physbox(w: &mut SpWorld, e: Ent) {
    w.set_brush_solid(e, false);
    w[e].solid_flags &= !FSOLID_NOT_SOLID;
    let hulls = brush_hulls(w, e);
    let scale = w[e].kv_number("massScale", 0.0);
    if !hulls.is_empty() {
        let init = BodyInit {
            mass: Some(if scale > 0.0 { scale * 30.0 } else { 30.0 }),
            surface: "wood_crate".into(),
            ..BodyInit::new(e.id, BodyKind::Dynamic, hulls, w[e].origin, w[e].angles)
        };
        let body = w.create_body(init);
        state!(w, e, Brush).phys = body;
        if let Some(b) = body {
            w.register_body(e, b);
            if w[e].spawnflags & 8 != 0 || w[e].kv_bool("motiondisabled", false) {
                w.physics.set_motion_enabled(b, false);
            }
        }
    }
    let prevent_pickup = w[e].spawnflags & 0x20000 != 0;
    state!(w, e, Brush).class = BrushClass::Physbox { prevent_pickup };
}

pub(crate) fn sync_from_body(w: &mut SpWorld, e: Ent) {
    if !matches!(brush_of(w, e).class, BrushClass::Physbox { .. }) {
        return;
    }
    let Some(b) = brush_of(w, e).phys else { return };
    w[e].origin = w.physics.origin(b);
    w[e].angles = w.physics.angles(b);
    w.sync_brush_model(e);
}

// ─── Inputs ───

fn input_door(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let d = class!(w, e, Door);
    let opened = is_open(d);
    match i.name {
        "press" if d.class == DoorClass::Button => press(w, e, i.activator),
        "pressin" if d.class == DoorClass::Button => {
            if d.state == DoorState::AtBottom {
                press(w, e, i.activator);
            }
        }
        "pressout" if d.class == DoorClass::Button => close(w, e, i.activator),
        "open" => open(w, e, i.activator),
        "close" => close(w, e, i.activator),
        "toggle" if opened => close(w, e, i.activator),
        "toggle" => open(w, e, i.activator),
        "lock" => d.locked = true,
        "unlock" => d.locked = false,
        "setspeed" => d.speed = float_or(i.value, d.speed),
        "setposition" => {
            d.progress = js::min(1.0, js::max(0.0, float(i.value)));
            apply_progress(w, e);
        }
        "disableshadow" | "enableshadow" => {}
        _ => return w.base_input(e, i),
    }
    true
}

pub(super) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match class_of(w, e) {
        BrushClass::Func { disabled } => match i.name {
            "enable" | "turnon" => turn(w, e, true),
            "disable" | "turnoff" => turn(w, e, false),
            "toggle" => turn(w, e, disabled),
            "disableshadow" | "enableshadow" | "setexcluded" | "setinvert" => {}
            _ => return w.base_input(e, i),
        },
        BrushClass::ClipVPhysics => {
            let groups = match i.name {
                "enable" => (phys_group::VPHYSICS_CLIP, ALL_GROUPS),
                "disable" => (0, 0),
                _ => return w.base_input(e, i),
            };
            if let Some(b) = brush_of(w, e).phys {
                w.physics.set_groups(b, groups.0, groups.1);
            }
        }
        BrushClass::Door(_) => return input_door(w, e, i),
        BrushClass::Rotating { speed, max_speed, axis } => {
            let speed = match i.name {
                "start" | "startforward" => max_speed,
                "startbackward" => -max_speed,
                "stop" => 0.0,
                "toggle" if speed != 0.0 && !speed.is_nan() => 0.0,
                "toggle" => max_speed,
                "reverse" => -speed,
                "setspeed" => max_speed * float(i.value),
                _ => return w.base_input(e, i),
            };
            state!(w, e, Brush).class = BrushClass::Rotating { speed, max_speed, axis };
        }
        BrushClass::TrackTrain(_) => return input_track_train(w, e, i),
        BrushClass::Train(_) => {
            let t = class!(w, e, Train);
            match i.name {
                "start" => t.moving = true,
                "stop" => t.moving = false,
                "toggle" => t.moving = !t.moving,
                "setspeed" => t.speed = float_or(i.value, t.speed),
                _ => return w.base_input(e, i),
            }
        }
        BrushClass::Breakable if i.name == "break" => break_now(w, e, i.activator),
        BrushClass::Breakable | BrushClass::Physbox { .. } => return w.base_input(e, i),
    }
    true
}

// ─── Ladders ───

/// func_useableladder: +use near it climbs between its two points.
#[derive(Clone, Debug, Default)]
pub struct Ladder {
    pub bottom: Vec3,
    pub top: Vec3,
    pub disabled: bool,
}

pub(super) fn spawn_ladder(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let ent = &mut w[e];
    let point = |k: &str| ent.kv.as_ref().and_then(|kv| kv.get_vec3(k)).unwrap_or_default();
    let (p0, p1) = (point("point0"), point("point1"));
    let (lo, hi) = if p0.z <= p1.z { (p0, p1) } else { (p1, p0) };
    let o = ent.origin;
    ent.mins = vec3(js::min(lo.x, hi.x) - 16.0 - o.x, js::min(lo.y, hi.y) - 16.0 - o.y, lo.z - o.z);
    ent.maxs = vec3(js::max(lo.x, hi.x) + 16.0 - o.x, js::max(lo.y, hi.y) + 16.0 - o.y, hi.z + 72.0 - o.z);
    let disabled = ent.kv_bool("StartDisabled", false);
    ent.kind = Kind::Ladder(Ladder { bottom: lo, top: hi, disabled });
}

pub(super) fn input_ladder(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match i.name {
        "enable" => state!(w, e, Ladder).disabled = false,
        "disable" => state!(w, e, Ladder).disabled = true,
        "forceplayertogeton" => w.mount_ladder(e),
        "forceplayertogetoff" => w.dismount_ladder(),
        _ => return w.base_input(e, i),
    }
    true
}
