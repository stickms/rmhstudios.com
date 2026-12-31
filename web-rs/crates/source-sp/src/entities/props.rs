//! `entities/props.ts`: model props (props.cpp CPhysicsProp, CDynamicProp, CPropDoorRotating), wall chargers,
//! and constraints (physconstraint.cpp).

use super::base::{AnimState, Ent, Input, Kind, float, float_or, kv_or, state};
use crate::assets::prop_data_health;
use crate::math::{hypot2, hypot3, js_number_to_string};
use crate::physics::{ALL_GROUPS, BodyId, BodyInit, BodyKind, box_hull, phys_group};
use crate::world::SpWorld;
use crate::world::convex_trace::Sweep;
use crate::world::events::{EffectKind, SoundEvent, SpEvent};
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{
    DAMAGE_YES, EF_NODRAW, FSOLID_NOT_SOLID, MOVETYPE_PUSH, MOVETYPE_VPHYSICS, SOLID_BBOX, SOLID_NONE, SOLID_VPHYSICS,
    collision_group,
};
use source_sim::game::text::atoi;
use source_sim::types::TraceResult;

/// What a breakable of material 0 sounds like, and any other.
pub(super) const GLASS_OR_CRATE: [&str; 2] = ["Breakable.MatGlass", "Breakable.Crate"];

fn at(name: &str, e: Ent) -> SoundEvent {
    SoundEvent { name: name.into(), entity: Some(e.id), ..SoundEvent::default() }
}

fn sound_key(w: &mut SpWorld, e: Ent, key: &str) {
    let name = w[e].kv_str(key);
    w.emit_sound(at(&name, e));
}

// ─── prop_physics ───

#[derive(Clone, Debug)]
pub struct PropPhysics {
    pub phys: Option<BodyId>,
    pub prevent_pickup: bool,
    pub motion_disabled: bool,
    was_asleep: bool,
    synced: bool,
    pub dissolving: bool,
    out_of_world_z: f64,
    /// When the player last threw it: metrocops mind being hit.
    pub thrown_at: f64,
}

impl Default for PropPhysics {
    fn default() -> Self {
        PropPhysics {
            phys: None,
            prevent_pickup: false,
            motion_disabled: false,
            was_asleep: true,
            synced: false,
            dissolving: false,
            out_of_world_z: f64::NEG_INFINITY,
            thrown_at: 0.0,
        }
    }
}

pub(super) fn spawn_physics(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    let info = w.model_of(e);
    let floor = w[w.world_entity].kv.as_ref().and_then(|kv| kv.get_vec3("world_mins"));
    let ent = &mut w[e];
    ent.move_type = MOVETYPE_VPHYSICS;
    ent.solid = SOLID_VPHYSICS;
    let f = ent.spawnflags;
    if f & 4 != 0 {
        ent.collision_group = collision_group::DEBRIS;
    }
    let mut health = ent.kv_number("health", 0.0);
    if health == 0.0 {
        health = info.map_or(0.0, |i| prop_data_health(&i.key_values));
    }
    if health > 0.0 {
        ent.health = health;
        ent.take_damage = DAMAGE_YES;
    }
    let p = state!(w, e, PropPhysics);
    p.prevent_pickup = f & 512 != 0;
    p.motion_disabled = f & 8 != 0;
    if let Some(floor) = floor {
        p.out_of_world_z = floor.z - 128.0;
    }
    create_body(w, e);
}

fn create_body(w: &mut SpWorld, e: Ent) {
    let Some(info) = w.model_of(e) else { return };
    let phys = info.physics.as_ref();
    let hulls = match phys {
        Some(p) if !p.hulls.is_empty() => p.hulls.clone(),
        _ => vec![box_hull(info.mins, info.maxs)],
    };
    let ent = &w[e];
    let scale = ent.kv_number("massScale", 0.0);
    let debris = ent.collision_group == collision_group::DEBRIS;
    let surface = [phys.map_or("", |p| &p.surface_prop), &info.surface_prop, "default"];
    let init = BodyInit {
        mass: Some(phys.map_or(10.0, |p| p.mass) * if scale > 0.0 { scale } else { 1.0 }),
        damping: phys.map_or(0.0, |p| p.damping),
        rot_damping: phys.map_or(0.0, |p| p.rot_damping),
        inertia: phys.map_or(1.0, |p| p.inertia) * kv_or(ent, "inertiaScale", 1.0),
        surface: surface.into_iter().find(|s| !s.is_empty()).unwrap_or_default().into(),
        start_asleep: ent.spawnflags & 1 != 0,
        membership: Some(if debris { phys_group::DEBRIS } else { phys_group::PROP }),
        filter: debris.then_some(
            phys_group::WORLD
                | phys_group::BRUSH
                | phys_group::PORTAL_WALL_0
                | phys_group::PORTAL_WALL_1
                | phys_group::DEBRIS,
        ),
        no_trace: debris,
        ..BodyInit::new(e.id, BodyKind::Dynamic, hulls, ent.origin, ent.angles)
    };
    let body = w.create_body(init);
    let p = state!(w, e, PropPhysics);
    p.phys = body;
    let motion_disabled = p.motion_disabled;
    let Some(b) = body else { return };
    w.register_body(e, b);
    if motion_disabled {
        w.physics.set_motion_enabled(b, false);
    }
    sync_from_body(w, e);
}

/// The body's pose becomes the entity's, and the bounds it touches with.
pub(crate) fn sync_from_body(w: &mut SpWorld, e: Ent) {
    let Kind::PropPhysics(p) = &w[e].kind else { return };
    let Some(b) = p.phys.filter(|&b| !w.physics[b].removed) else { return };
    let asleep = w.physics.is_sleeping(b);
    if asleep && p.was_asleep && p.synced {
        return;
    }
    let (origin, angles, velocity) = (w.physics.origin(b), w.physics.angles(b), w.physics.velocity(b));
    let (mins, maxs) = w.physics.fast_bounds(b);
    let now = w.curtime;
    let ent = &mut w[e];
    ent.origin = origin;
    ent.angles = angles;
    ent.velocity = velocity;
    ent.mins = mins - origin;
    ent.maxs = maxs - origin;
    let p = state!(w, e, PropPhysics);
    p.synced = true;
    let woke = std::mem::replace(&mut p.was_asleep, asleep) && !asleep && now > 0.1;
    let fell = origin.z < p.out_of_world_z;
    if fell {
        p.out_of_world_z = f64::NEG_INFINITY;
    }
    if woke {
        w.fire(e, "OnAwakened", Some(e));
    }
    if fell {
        w.fire(e, "OnOutOfWorld", Some(e));
    }
}

fn dissolve_done(w: &mut SpWorld, e: Ent) {
    w.remove(e);
}

/// A fizzler's touch (CEntityDissolve).
pub(crate) fn dissolve(w: &mut SpWorld, e: Ent) {
    let p = state!(w, e, PropPhysics);
    if p.dissolving {
        return;
    }
    p.dissolving = true;
    if w.p().held == Some(e) {
        w.drop_held(false);
    }
    if let Some(b) = state!(w, e, PropPhysics).phys {
        w.physics.set_gravity_enabled(b, false);
        let v = w.physics.velocity(b);
        w.physics.set_velocity(b, vec3(v.x * 0.1, v.y * 0.1, 10.0), true);
    }
    let pos = w[e].origin;
    w.emit(SpEvent::Effect { kind: EffectKind::Dissolve, pos, normal: None, entity: Some(e.id), magnitude: None });
    w.emit_sound(at("Prop.Fizzled", e));
    w.fire(e, "OnFizzled", Some(e));
    let when = w.curtime + 1.0;
    w[e].set_think(Some(dissolve_done), when);
}

fn break_now(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    if w[e].removed {
        return;
    }
    w.fire(e, "OnBreak", activator);
    let pos = w[e].origin;
    w.emit(SpEvent::Effect { kind: EffectKind::Break, pos, normal: None, entity: Some(e.id), magnitude: None });
    w.remove(e);
}

pub(super) fn take_damage(w: &mut SpWorld, e: Ent, info: &DamageInfo) -> f64 {
    if w[e].take_damage != DAMAGE_YES || w[e].health <= 0.0 {
        return 0.0;
    }
    let attacker = w.entity(info.attacker);
    if w.hurt_by(e, info, attacker) {
        break_now(w, e, attacker);
    }
    info.damage
}

/// After a checkpoint: a body destroyed since it comes back.
pub(crate) fn restore_physics(w: &mut SpWorld, e: Ent) {
    let gone = state!(w, e, PropPhysics).phys.is_none_or(|b| w.physics[b].removed);
    if gone {
        let p = state!(w, e, PropPhysics);
        p.phys = None;
        p.dissolving = false;
        create_body(w, e);
    }
}

pub(super) fn input_physics(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let p = state!(w, e, PropPhysics);
    let b = p.phys;
    match i.name {
        "enablemotion" | "disablemotion" => {
            let on = i.name == "enablemotion";
            p.motion_disabled = !on;
            if let Some(b) = b {
                w.physics.set_motion_enabled(b, on);
                if on {
                    w.physics.wake(b);
                }
            }
        }
        "wake" => {
            if let Some(b) = b {
                w.physics.wake(b);
            }
        }
        "sleep" => {
            if let Some(b) = b {
                w.physics.sleep(b);
            }
        }
        "break" => break_now(w, e, i.activator),
        "enablepuntsound"
        | "disablepuntsound"
        | "enabledamageforces"
        | "disabledamageforces"
        | "disableshadow"
        | "enableshadow"
        | "ignite"
        | "physdamagescale"
        | "setbodygroup" => {}
        "enablepickup" => p.prevent_pickup = false,
        "disablepickup" => p.prevent_pickup = true,
        _ => return w.base_input(e, i),
    }
    true
}

// ─── prop_dynamic ───

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorState {
    Closed,
    Opening,
    Open,
    Closing,
}

/// prop_door_rotating: a hinged door that opens away from who uses it.
#[derive(Clone, Debug)]
pub struct HingedDoor {
    pub closed_yaw: f64,
    pub state: DoorState,
    pub locked: bool,
    pub speed: f64,
    pub distance: f64,
    target: f64,
}

impl Default for HingedDoor {
    fn default() -> Self {
        HingedDoor {
            closed_yaw: 0.0,
            state: DoorState::Closed,
            locked: false,
            speed: 100.0,
            distance: 90.0,
            target: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum DynamicClass {
    Prop,
    Door(HingedDoor),
    /// item_suitcharger and item_healthcharger, with what is left in it.
    Charger {
        juice: f64,
    },
}

#[derive(Clone, Debug)]
pub struct PropDynamic {
    pub phys: Option<BodyId>,
    pub default_anim: String,
    /// −1 when no sequence is to end.
    pub anim_ends_at: f64,
    pub collision_on: bool,
    /// DisableCollision was used: animations leave the collision alone.
    collision_forced_off: bool,
    pub enabled: bool,
    box_solid: bool,
    pub class: DynamicClass,
}

impl PropDynamic {
    pub fn new(class: DynamicClass) -> Self {
        PropDynamic {
            phys: None,
            default_anim: String::new(),
            anim_ends_at: -1.0,
            collision_on: true,
            collision_forced_off: false,
            enabled: true,
            box_solid: false,
            class,
        }
    }

    pub fn is_solid(&self) -> bool {
        self.box_solid && self.collision_on && self.enabled
    }

    pub fn is_usable(&self, spawnflags: u32) -> bool {
        match self.class {
            DynamicClass::Prop => false,
            DynamicClass::Door(_) => spawnflags & 32768 == 0,
            DynamicClass::Charger { .. } => true,
        }
    }
}

fn dynamic(w: &SpWorld, e: Ent) -> &PropDynamic {
    match &w[e].kind {
        Kind::PropDynamic(p) => p,
        _ => unreachable!("a prop_dynamic"),
    }
}

fn door(w: &mut SpWorld, e: Ent) -> Option<&mut HingedDoor> {
    match &mut w[e].kind {
        Kind::PropDynamic(p) => match &mut p.class {
            DynamicClass::Door(d) => Some(d),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn spawn_dynamic(w: &mut SpWorld, e: Ent) {
    let suit = w[e].classname == "item_suitcharger";
    let charger = matches!(dynamic(w, e).class, DynamicClass::Charger { .. });
    if charger && w[e].model.is_empty() {
        let kind = if suit { "suit" } else { "health" };
        w[e].model = format!("models/props_combine/{kind}_charger001.mdl");
    }
    w.base_spawn(e);
    let info = w.model_of(e);
    let ent = &mut w[e];
    let solid = ent.kv_number("solid", f64::from(SOLID_VPHYSICS));
    ent.solid = js::to_int32(solid);
    let default_anim = ent.kv_str("DefaultAnim");
    if let Some(i) = &info {
        ent.mins = i.mins;
        ent.maxs = i.maxs;
    }
    let (origin, angles, solid) = (ent.origin, ent.angles, ent.solid);
    let hulls = info.as_ref().and_then(|i| i.physics.as_ref()).filter(|p| !p.hulls.is_empty());
    let init = |hulls| BodyInit {
        membership: Some(phys_group::BRUSH),
        filter: Some(ALL_GROUPS),
        ..BodyInit::new(e.id, BodyKind::Kinematic, hulls, origin, angles)
    };
    let mut body = None;
    if solid == SOLID_VPHYSICS
        && let Some(p) = hulls
    {
        body = w.create_body(BodyInit { surface: p.surface_prop.clone(), ..init(p.hulls.clone()) });
    } else if (solid == SOLID_BBOX || solid == SOLID_VPHYSICS)
        && let Some(i) = info.as_ref().filter(|i| i.maxs.x > i.mins.x)
    {
        state!(w, e, PropDynamic).box_solid = true;
        w.add_box(e);
        body = w.create_body(BodyInit { no_trace: true, ..init(vec![box_hull(i.mins, i.maxs)]) });
    }
    let p = state!(w, e, PropDynamic);
    p.phys = body;
    p.default_anim.clone_from(&default_anim);
    if let Some(b) = body {
        w.register_body(e, b);
    }
    if solid == SOLID_NONE {
        w[e].solid_flags |= FSOLID_NOT_SOLID;
    }
    if w[e].kv_bool("StartDisabled", false) {
        set_enabled(w, e, false);
    }
    w[e].move_type = MOVETYPE_PUSH;
    w[e].ctx_fn = Some(animation_done);
    if !default_anim.is_empty() {
        w.play_sequence(e, &default_anim, 1.0, true);
    } else if let Some(s) = info.as_ref().and_then(|i| i.sequences.first()) {
        w[e].anim = Some(AnimState {
            sequence: s.name.clone(),
            start_time: 0.0,
            rate: 1.0,
            looped: s.looping,
            duration: s.duration,
        });
    }
    if charger {
        state!(w, e, PropDynamic).class = DynamicClass::Charger { juice: if suit { 75.0 } else { 50.0 } };
    }
    if door(w, e).is_some() {
        spawn_door(w, e);
    }
}

fn set_collision(w: &mut SpWorld, e: Ent, on: bool) {
    let p = state!(w, e, PropDynamic);
    p.collision_on = on;
    let on = on && p.enabled;
    let box_solid = p.box_solid;
    if let Some(b) = p.phys {
        w.physics.set_groups(b, if on { phys_group::BRUSH } else { 0 }, ALL_GROUPS);
        w.physics[b].no_trace = !on || box_solid;
    }
}

fn set_enabled(w: &mut SpWorld, e: Ent, on: bool) {
    let p = state!(w, e, PropDynamic);
    p.enabled = on;
    let collision = p.collision_on;
    if on {
        w[e].effects &= !EF_NODRAW;
    } else {
        w[e].effects |= EF_NODRAW;
    }
    set_collision(w, e, collision);
}

/// Plays a sequence; at its end come OnAnimationDone and the default animation.
fn set_animation(w: &mut SpWorld, e: Ent, name: &str) {
    // Bones do not carry the collision here: an "open" sequence opens the way and a "close" shuts it, unless
    // the map switched collision off itself.
    let p = dynamic(w, e);
    if p.phys.is_some() && !p.collision_forced_off {
        let lc = name.to_lowercase();
        if lc.contains("open") {
            set_collision(w, e, false);
        } else if lc.contains("close") {
            set_collision(w, e, true);
        }
    }
    let rate = w[e].anim.as_ref().map_or(1.0, |a| a.rate);
    let d = w.play_sequence(e, name, rate, false);
    if w.find_sequence(e, name).is_some_and(|s| s.looping) {
        state!(w, e, PropDynamic).anim_ends_at = -1.0;
        return;
    }
    let ends = w.curtime + js::max(d, w.tick());
    state!(w, e, PropDynamic).anim_ends_at = ends;
    w[e].set_context_think(ends);
}

fn animation_done(w: &mut SpWorld, e: Ent) {
    let p = state!(w, e, PropDynamic);
    p.anim_ends_at = -1.0;
    let default = p.default_anim.clone();
    w.fire(e, "OnAnimationDone", Some(e));
    if !default.is_empty() {
        w.play_sequence(e, &default, 1.0, true);
    }
}

pub(super) fn remove_dynamic(w: &mut SpWorld, e: Ent) {
    if let Some(b) = state!(w, e, PropDynamic).phys.take() {
        w.forget_body(e.id);
        w.physics.remove_body(b);
    }
    w.remove_box(e);
}

pub(super) fn input_dynamic(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    if door(w, e).is_some() && input_door(w, e, i) {
        return true;
    }
    match i.name {
        "setanimation" => set_animation(w, e, i.value),
        "setdefaultanimation" => {
            let p = state!(w, e, PropDynamic);
            i.value.clone_into(&mut p.default_anim);
            if p.anim_ends_at < 0.0 && !i.value.is_empty() {
                w.play_sequence(e, i.value, 1.0, true);
            }
        }
        "setplaybackrate" => {
            if let Some(a) = &mut w[e].anim {
                a.rate = float(i.value);
            }
        }
        "enable" | "turnon" => set_enabled(w, e, true),
        "disable" | "turnoff" => set_enabled(w, e, false),
        "enablecollision" | "disablecollision" => {
            let on = i.name == "enablecollision";
            state!(w, e, PropDynamic).collision_forced_off = !on;
            set_collision(w, e, on);
        }
        "setbodygroup" => w[e].set_extra("bodygroup", atoi(i.value).into()),
        "setparentattachment" => w[e].set_extra("parentAttachment", i.value.into()),
        "disableshadow"
        | "enableshadow"
        | "setparentattachmentmaintainoffset"
        | "setlightingorigin"
        | "setlightingoriginhack" => {}
        _ => return w.base_input(e, i),
    }
    true
}

// ─── prop_door_rotating ───

fn sync_pose(w: &mut SpWorld, e: Ent) {
    if let Some(b) = dynamic(w, e).phys {
        let (o, a) = (w[e].origin, w[e].angles);
        w.physics.set_kinematic_target(b, o, a);
        w.physics.set_pose_angles(b, o, a);
    }
}

fn spawn_door(w: &mut SpWorld, e: Ent) {
    let ent = &w[e];
    let closed_yaw = ent.angles.y;
    let distance = ent.kv_number("distance", 90.0);
    let speed = kv_or(ent, "speed", 100.0);
    let locked = ent.spawnflags & 2048 != 0;
    let spawnpos = ent.kv_number("spawnpos", 0.0);
    let ajar = ent.kv.as_ref().and_then(|kv| kv.get_vec3("ajarangles"));
    let mut state = DoorState::Closed;
    if spawnpos == 1.0 || spawnpos == 2.0 {
        w[e].angles.y = closed_yaw + if spawnpos == 1.0 { distance } else { -distance };
        state = DoorState::Open;
    } else if spawnpos == 3.0
        && let Some(a) = ajar
    {
        // Ajar counts as closed: a +use swings it fully open.
        w[e].angles.y = a.y;
    }
    if let Some(d) = door(w, e) {
        *d = HingedDoor { closed_yaw, state, locked, speed, distance, target: 0.0 };
    }
    if (1.0..=3.0).contains(&spawnpos) && spawnpos.fract() == 0.0 {
        sync_pose(w, e);
    }
}

fn open_door(w: &mut SpWorld, e: Ent, from: Option<Ent>) {
    let Some(d) = door(w, e).cloned() else { return };
    if d.locked || matches!(d.state, DoorState::Open | DoorState::Opening) {
        return;
    }
    let ent = &w[e];
    let opendir = ent.kv_number("opendir", 0.0);
    let mut dir = 1.0;
    if opendir == 2.0 {
        dir = -1.0;
    } else if opendir != 1.0
        && let Some(from) = from
    {
        // Away from the user: to the side where the panel's centre ends farther from them.
        let (cx, cy) = ((ent.mins.x + ent.maxs.x) / 2.0, (ent.mins.y + ent.maxs.y) / 2.0);
        let (o, f) = (ent.origin, w[from].origin);
        let far = |yaw: f64| {
            let r = (yaw * std::f64::consts::PI) / 180.0;
            let px = o.x + cx * js::cos(r) - cy * js::sin(r);
            let py = o.y + cx * js::sin(r) + cy * js::cos(r);
            hypot2(px - f.x, py - f.y)
        };
        if far(d.closed_yaw + d.distance) < far(d.closed_yaw - d.distance) {
            dir = -1.0;
        }
    }
    if let Some(d) = door(w, e) {
        d.target = d.closed_yaw + dir * d.distance;
        d.state = DoorState::Opening;
    }
    w.fire(e, "OnOpen", from);
    sound_key(w, e, "soundopen");
}

fn close_door(w: &mut SpWorld, e: Ent, from: Option<Ent>) {
    let Some(d) = door(w, e) else { return };
    if matches!(d.state, DoorState::Closed | DoorState::Closing) {
        return;
    }
    d.target = d.closed_yaw;
    d.state = DoorState::Closing;
    w.fire(e, "OnClose", from);
    sound_key(w, e, "soundmove");
}

fn return_think(w: &mut SpWorld, e: Ent) {
    close_door(w, e, None);
}

pub(super) fn simulate_door(w: &mut SpWorld, e: Ent) {
    let tick = w.tick();
    let Some(d) = door(w, e).cloned() else { return };
    let closing = match d.state {
        DoorState::Opening => false,
        DoorState::Closing => true,
        _ => return,
    };
    let step = d.speed * tick;
    let prev = w[e].angles.y;
    let left = d.target - prev;
    w[e].angles.y = if left.abs() <= step { d.target } else { prev + js::sign(left) * step };
    let pose = |w: &mut SpWorld| {
        let (o, a) = (w[e].origin, w[e].angles);
        if let Some(b) = dynamic(w, e).phys {
            w.physics.set_pose_angles(b, o, a);
        }
    };
    pose(w);
    // Into the player? Then it is blocked.
    let p = &w[w.player];
    let s = Sweep { start: p.origin, end: p.origin, mins: p.mins, maxs: p.maxs };
    let mut tr = TraceResult::default();
    w.trace(&s, 0x1, Some(&|id, _| id == e.id), &mut tr);
    if tr.start_solid && tr.entity == e.id {
        w[e].angles.y = prev;
        pose(w);
        w.fire(e, if closing { "OnBlockedClosing" } else { "OnBlockedOpening" }, Some(w.player));
        if !(w[e].kv_bool("forceclosed", false) && closing)
            && let Some(d) = door(w, e)
        {
            d.state = if closing { DoorState::Open } else { DoorState::Closed };
        }
        return;
    }
    sync_pose(w, e);
    if w[e].angles.y != d.target {
        return;
    }
    if let Some(d) = door(w, e) {
        d.state = if closing { DoorState::Closed } else { DoorState::Open };
    }
    if closing {
        w.fire(e, "OnFullyClosed", None);
        sound_key(w, e, "soundclose");
    } else {
        w.fire(e, "OnFullyOpen", None);
        let delay = w[e].kv_number("returndelay", -1.0);
        if delay >= 0.0 {
            let when = w.curtime + delay;
            w[e].set_think(Some(return_think), when);
        }
    }
}

/// False when the input is prop_dynamic's.
fn input_door(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let Some(d) = door(w, e) else { return false };
    let shut = matches!(d.state, DoorState::Closed | DoorState::Closing);
    match i.name {
        "open" => open_door(w, e, i.activator),
        "openawayfrom" => {
            let from = w.find_for(e, i.value, i.activator, i.caller);
            open_door(w, e, from);
        }
        "close" => close_door(w, e, i.activator),
        "toggle" if shut => open_door(w, e, i.activator),
        "toggle" => close_door(w, e, i.activator),
        "lock" => d.locked = true,
        "unlock" => d.locked = false,
        "setrotationdistance" => d.distance = float_or(i.value, d.distance),
        "setspeed" => d.speed = float_or(i.value, d.speed),
        _ => return false,
    }
    true
}

pub(super) fn use_dynamic(w: &mut SpWorld, e: Ent, activator: Ent) {
    match dynamic(w, e).class.clone() {
        DynamicClass::Prop => {}
        DynamicClass::Door(d) if d.locked => {
            w.fire(e, "OnLockedUse", Some(activator));
            sound_key(w, e, "soundlocked");
        }
        DynamicClass::Door(d) => {
            if !matches!(d.state, DoorState::Open | DoorState::Opening) {
                open_door(w, e, Some(activator));
            } else if w[e].spawnflags & 8192 != 0 {
                close_door(w, e, Some(activator));
            }
        }
        DynamicClass::Charger { juice } => charge(w, e, juice, activator),
    }
}

/// A wall charger gives the suit armor (with the suit on), or health.
fn charge(w: &mut SpWorld, e: Ent, juice: f64, activator: Ent) {
    let p = w.player;
    if activator != p {
        return;
    }
    let suit = w[e].classname == "item_suitcharger";
    if juice <= 0.0 || (suit && !w.p().has_suit) {
        return w.emit_sound(at(if suit { "SuitRecharge.Deny" } else { "WallHealth.Deny" }, e));
    }
    let give = js::min(juice, 100.0 - if suit { w.p().armor } else { w[p].health });
    if give <= 0.0 {
        return;
    }
    if suit {
        w.p_mut().armor += give;
    } else {
        w[p].health += give;
    }
    let juice = juice - give;
    state!(w, e, PropDynamic).class = DynamicClass::Charger { juice };
    w.fire_value(e, "OutRemainingCharge", Some(p), &js_number_to_string(juice));
    if juice <= 0.0 {
        w.fire(e, "OnEmpty", Some(p));
    }
    w.emit_sound(at(if suit { "SuitRecharge.Start" } else { "WallHealth.Start" }, e));
}

// ─── Constraints ───

/// phys_ballsocket, phys_hinge, phys_lengthconstraint: made once the bodies exist.
pub(super) fn make_constraint(w: &mut SpWorld, e: Ent) {
    if *state!(w, e, PhysConstraint) {
        return;
    }
    let body = |key: &str| {
        let name = w[e].kv_str(key);
        if name.is_empty() { None } else { w.find_by_name(&name).and_then(|e| w.body_of(e.id)) }
    };
    let (a, b) = (body("attach1"), body("attach2"));
    let second = a.and(b);
    let Some(first) = a.or(b).filter(|&f| w.physics[f].kind == BodyKind::Dynamic) else { return };
    *state!(w, e, PhysConstraint) = true;
    let ent = &w[e];
    let o = ent.origin;
    let point = |key: &str| ent.kv.as_ref().and_then(|kv| kv.get_vec3(key));
    match ent.classname.as_str() {
        "phys_hinge" => {
            let axis = point("hingeaxis").unwrap_or(vec3(o.x, o.y, o.z + 1.0)) - o;
            let l = hypot3(axis);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            w.physics.add_hinge_joint(first, second, o, vec3(axis.x / l, axis.y / l, axis.z / l));
        }
        "phys_lengthconstraint" => {
            let to = point("attachpoint").unwrap_or(o);
            let length = hypot3(to - o) + ent.kv_number("addlength", 0.0);
            w.physics.add_length_joint(first, second, o, to, length);
        }
        _ => w.physics.add_ball_joint(first, second, o),
    }
}

pub(super) fn simulate_thruster(w: &mut SpWorld, e: Ent) {
    if !*state!(w, e, PhysThruster) {
        return;
    }
    let name = w[e].kv_str("attach1");
    let Some(b) = w.find_by_name(&name).and_then(|e| w.body_of(e.id)) else { return };
    let f: Vec3 = angle_vectors(w[e].angles).forward;
    let force = w[e].kv_number("force", 0.0) * w.tick();
    w.physics.apply_impulse(b, f * force);
}

pub(super) fn input_thruster(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    match i.name {
        "activate" => *state!(w, e, PhysThruster) = true,
        "deactivate" => *state!(w, e, PhysThruster) = false,
        "scale" => {}
        _ => return w.base_input(e, i),
    }
    true
}
