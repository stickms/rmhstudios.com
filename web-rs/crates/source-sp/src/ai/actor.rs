//! `ai/actor.ts`: scripted actors, the people of the train station and Portal's stand-ins. Not the SDK's AI:
//! these maps drive them by scripts and scenes. An actor is a solid human hull, an animation, straight-line
//! walking that steps as an NPC does, and turning towards something.

use super::actor_models::default_actor_model;
use super::scripted::{self, MoveMode};
use crate::entities::base::{AnimState, Ent, Entity, Input, Kind, extra, float, kv_or, state};
use crate::math::hypot2;
use crate::physics::{BodyId, BodyKind, phys_group};
use crate::world::SpWorld;
use crate::world::convex_trace::Sweep;
use crate::world::events::SoundEvent;
use serde_json::json;
use source_formats::math::{Vec3, angle_diff, js, vec3};
use source_sim::constants::{CONTENTS_MONSTER, FL_ONGROUND, MASK_NPCSOLID};
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{DAMAGE_YES, EF_NODRAW, MOVETYPE_STEP, SOLID_BBOX, collision_group};
use source_sim::types::{NO_ENTITY, TraceResult};

const HULL_HUMAN: (Vec3, Vec3) = (vec3(-13.0, -13.0, 0.0), vec3(13.0, 13.0, 72.0));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorClass {
    Actor,
    /// npc_metropolice: shoves who crowds it, and minds being hit by a can.
    Metrocop,
    /// npc_security_camera: watches the player until it is knocked off its mount.
    Camera,
}

/// What an actor's walk is for: called when it arrives, or gives up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Done {
    Nothing,
    /// The pigeon that flew away.
    Remove,
    /// A scripted_sequence's mark.
    Script {
        script: Ent,
        mode: MoveMode,
    },
    /// An aiscripted_schedule.
    Schedule(Ent),
    /// An ai_goal_actbusy and its hint.
    Busy {
        goal: Ent,
        hint: Ent,
    },
    /// An ai_goal_actbusy_queue that this actor leaves.
    LeftQueue(Ent),
}

#[derive(Clone, Debug)]
pub struct MoveGoal {
    pub pos: Vec3,
    pub speed: f64,
    pub done: Done,
    /// To face on arrival.
    pub yaw: Option<f64>,
    activity: &'static str,
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub class: ActorClass,
    phys: Option<BodyId>,
    /// How many scripts and scenes it plays for: idle behaviour waits.
    pub scripted: i32,
    pub goal: Option<MoveGoal>,
    pub ideal_yaw: Option<f64>,
    pub face_target: Option<Ent>,
    pub dead: bool,
    /// The last damage's push and where it landed: the ragdoll's, on death.
    last_blow: Option<(Vec3, Vec3)>,
    stuck_ticks: u32,
    shove_at: f64,
    cup_copped: bool,
    /// Response rules' context, in the order it was set.
    pub response_context: Vec<(String, String)>,
    /// curtime until which it speaks.
    pub speaking_until: f64,
    /// The player is inside its hull: neither blocks the other until they are apart.
    pub overlaps_player: bool,
}

/// Degrees a second.
const YAW_SPEED: f64 = 180.0;

impl Actor {
    pub fn new(class: ActorClass) -> Self {
        Actor {
            class,
            phys: None,
            scripted: 0,
            goal: None,
            ideal_yaw: None,
            face_target: None,
            dead: false,
            last_blow: None,
            stuck_ticks: 0,
            shove_at: 0.0,
            cup_copped: false,
            response_context: Vec::new(),
            speaking_until: 0.0,
            overlaps_player: false,
        }
    }

    pub fn is_solid(&self, e: &Entity) -> bool {
        self.class != ActorClass::Camera && !self.dead && !e.removed && e.effects & EF_NODRAW == 0
    }

    pub fn is_usable(&self) -> bool {
        self.class != ActorClass::Camera && !self.dead
    }
}

pub(crate) fn actor(w: &SpWorld, e: Ent) -> &Actor {
    match &w[e].kind {
        Kind::Actor(a) => a,
        _ => unreachable!("an actor"),
    }
}

pub(crate) fn is_actor(w: &SpWorld, e: Ent) -> bool {
    matches!(w[e].kind, Kind::Actor(_))
}

fn yaw_to(from: Vec3, to: Vec3) -> f64 {
    (js::atan2(to.y - from.y, to.x - from.x) * 180.0) / std::f64::consts::PI
}

pub(crate) fn spawn(w: &mut SpWorld, e: Ent) {
    let class = actor(w, e).class;
    let ent = &mut w[e];
    if ent.model.is_empty() {
        ent.model = match (class, ent.classname.as_str()) {
            (ActorClass::Camera, "npc_security_camera") => "models/props/security_camera.mdl",
            (ActorClass::Camera, _) => "models/combine_camera/combine_camera.mdl",
            (_, c) => default_actor_model(c),
        }
        .into();
    }
    w.base_spawn(e);
    let ent = &mut w[e];
    ent.solid = SOLID_BBOX;
    ent.move_type = MOVETYPE_STEP;
    ent.collision_group = collision_group::NPC;
    ent.contents = CONTENTS_MONSTER;
    (ent.mins, ent.maxs) = match ent.classname.as_str() {
        "npc_cscanner" | "npc_pigeon" => (vec3(-8.0, -8.0, 0.0), vec3(8.0, 8.0, 16.0)),
        "npc_strider" => (vec3(-38.0, -38.0, 0.0), vec3(38.0, 38.0, 500.0)),
        _ => HULL_HUMAN,
    };
    ent.health = kv_or(ent, "health", 40.0);
    ent.max_health = ent.health;
    ent.take_damage = DAMAGE_YES;
    let (hull, origin) = ((ent.mins, ent.maxs), ent.origin);
    w.add_box(e);
    let groups = (phys_group::NPC, phys_group::PROP);
    let b = w.create_kinematic_box(e.id, hull, origin, groups);
    state!(w, e, Actor).phys = Some(b);
    play_activity(w, e, "ACT_IDLE");
    if w[e].spawnflags & 4 != 0 {
        drop_to_floor(w, e);
    }
    if class == ActorClass::Camera {
        let ent = &mut w[e];
        ent.mins = vec3(-8.0, -8.0, -8.0);
        ent.maxs = vec3(8.0, 8.0, 8.0);
        ent.extra = Some(extra! { kind: ent.core.classname, ragdolled: false, pitch: 0, yaw: 0 });
        w.physics.set_groups(b, 0, 0);
    }
}

/// The sequence of an activity (ACT_IDLE, ACT_WALK, ACT_RUN), looping.
pub(crate) fn play_activity(w: &mut SpWorld, e: Ent, act: &str) {
    if let Some(seq) = w.find_activity(e, act) {
        if w[e].anim.as_ref().is_none_or(|a| a.sequence != seq.name) {
            w.play_sequence(e, &seq.name, 1.0, true);
        }
    } else if w[e].anim.is_none() {
        let sequence = act.to_lowercase().replacen("act_", "", 1);
        let start_time = w.curtime;
        w[e].anim = Some(AnimState { sequence, start_time, rate: 1.0, looped: true, duration: 1.0 });
    }
}

fn sweep(w: &SpWorld, e: Ent, start: Vec3, end: Vec3, filter: &dyn Fn(i32, u32) -> bool) -> TraceResult {
    let mut tr = TraceResult::default();
    let s = Sweep { start, end, mins: w[e].mins, maxs: w[e].maxs };
    w.trace(&s, MASK_NPCSOLID, Some(filter), &mut tr);
    tr
}

fn drop_to_floor(w: &mut SpWorld, e: Ent) {
    let o = w[e].origin;
    let tr = sweep(w, e, o, vec3(o.x, o.y, o.z - 256.0), &|id, _| id != e.id);
    if !tr.start_solid && tr.fraction < 1.0 {
        w[e].origin = tr.end_pos;
    }
}

/// Walks or runs to a point.
pub(crate) fn move_to(w: &mut SpWorld, e: Ent, pos: Vec3, run: bool, done: Done, yaw: Option<f64>) {
    let activity = if run { "ACT_RUN" } else { "ACT_WALK" };
    let ground = w.find_activity(e, activity).map_or(0.0, |s| s.ground_speed);
    let speed = if ground > 10.0 {
        ground
    } else if run {
        190.0
    } else {
        75.0
    };
    let a = state!(w, e, Actor);
    a.goal = Some(MoveGoal { pos, speed, done, yaw, activity });
    a.stuck_ticks = 0;
}

pub(crate) fn teleport_to(w: &mut SpWorld, e: Ent, pos: Vec3, yaw: f64) {
    w[e].origin = pos;
    if !yaw.is_nan() {
        w[e].angles.y = yaw;
    }
    sync_body(w, e);
}

pub(crate) fn stop_moving(w: &mut SpWorld, e: Ent, ok: bool) {
    let a = state!(w, e, Actor);
    let goal = a.goal.take();
    if let Some(yaw) = goal.as_ref().and_then(|g| g.yaw) {
        a.ideal_yaw = Some(yaw);
    }
    if a.scripted == 0 {
        play_activity(w, e, "ACT_IDLE");
    }
    match goal.map_or(Done::Nothing, |g| g.done) {
        Done::Nothing => {}
        Done::Remove => w.remove(e),
        done => scripted::arrived(w, e, done, ok),
    }
}

pub(crate) fn simulate(w: &mut SpWorld, e: Ent) {
    let a = actor(w, e);
    if a.class == ActorClass::Camera {
        return watch_player(w, e);
    }
    if a.dead {
        return;
    }
    let (o, p) = (&w[e], &w[w.player]);
    let (mins, maxs) = (o.origin + o.mins, o.origin + o.maxs);
    let (pmins, pmaxs) = (p.origin + p.mins, p.origin + p.maxs);
    state!(w, e, Actor).overlaps_player = mins.x < pmaxs.x
        && maxs.x > pmins.x
        && mins.y < pmaxs.y
        && maxs.y > pmins.y
        && mins.z < pmaxs.z
        && maxs.z > pmins.z;
    let dt = w.tick();
    if let Some(g) = actor(w, e).goal.clone() {
        walk(w, e, &g, dt);
    }
    let a = actor(w, e);
    let mut yaw = a.ideal_yaw;
    if let Some(t) = a.face_target.filter(|&t| !w[t].removed) {
        yaw = Some(yaw_to(w[e].origin, w[t].origin));
    } else if a.goal.is_none() && a.scripted == 0 && a.ideal_yaw.is_none() {
        // Idle: it looks at a player near by.
        let (o, p) = (w[e].origin, w[w.player].origin);
        if hypot2(p.x - o.x, p.y - o.y) < 160.0 && !w.p().dead {
            yaw = Some(yaw_to(o, p));
        }
    }
    if let Some(yaw) = yaw {
        let diff = angle_diff(yaw, w[e].angles.y);
        let step = YAW_SPEED * dt;
        let done = diff.abs() <= step;
        w[e].angles.y += if done { diff } else { js::sign(diff) * step };
        let a = state!(w, e, Actor);
        if done && a.face_target.is_none() {
            a.ideal_yaw = None;
        }
    }
    if actor(w, e).class == ActorClass::Metrocop {
        shove_if_crowded(w, e);
        check_cup_copped(w, e);
    }
    sync_body(w, e);
}

fn walk(w: &mut SpWorld, e: Ent, g: &MoveGoal, dt: f64) {
    let o = w[e].origin;
    let (dx, dy) = (g.pos.x - o.x, g.pos.y - o.y);
    let dist = hypot2(dx, dy);
    if dist < 4.0 {
        return stop_moving(w, e, true);
    }
    play_activity(w, e, g.activity);
    state!(w, e, Actor).ideal_yaw = Some(yaw_to(o, g.pos));
    let step = js::min(dist, g.speed * dt);
    let moved = step_to(w, e, vec3(o.x + (dx / dist) * step, o.y + (dy / dist) * step, o.z));
    let a = state!(w, e, Actor);
    a.stuck_ticks = if moved { 0 } else { a.stuck_ticks + 1 };
    if a.stuck_ticks > 66 {
        stop_moving(w, e, false);
    }
}

/// CAI_MoveProbe's ground move: up a step, across, down to the floor.
fn step_to(w: &mut SpWorld, e: Ent, to: Vec3) -> bool {
    let through = actor(w, e).overlaps_player;
    let filter = |id: i32, _: u32| id != e.id && !(id == w.player.id && through);
    let o = w[e].origin;
    let start = sweep(w, e, o, vec3(o.x, o.y, o.z + 18.0), &filter).end_pos;
    let across = sweep(w, e, start, vec3(to.x, to.y, start.z), &filter);
    if across.fraction < 0.01 {
        return false;
    }
    let mid = across.end_pos;
    let down = sweep(w, e, mid, vec3(mid.x, mid.y, mid.z - 18.0 - 64.0), &filter);
    if down.start_solid {
        return false;
    }
    w[e].origin = down.end_pos;
    true
}

fn sync_body(w: &mut SpWorld, e: Ent) {
    if let Some(b) = actor(w, e).phys {
        let o = w[e].origin;
        w.physics.set_kinematic_target(b, o, Vec3::ZERO);
    }
}

pub(crate) fn take_damage(w: &mut SpWorld, e: Ent, info: &DamageInfo) -> f64 {
    if actor(w, e).dead || w[e].take_damage != DAMAGE_YES {
        return 0.0;
    }
    w[e].health -= info.damage;
    state!(w, e, Actor).last_blow = Some((info.force, info.position));
    let attacker = w.entity(info.attacker);
    w.fire(e, "OnDamaged", attacker);
    if w[e].health <= 0.0 {
        die(w, e, attacker);
    }
    info.damage
}

/// It becomes a ragdoll where it dies, pushed by the blow: the renderer builds that from `extra`.
fn die(w: &mut SpWorld, e: Ent, attacker: Option<Ent>) {
    let a = state!(w, e, Actor);
    if a.dead {
        return;
    }
    a.dead = true;
    a.goal = None;
    let (blow, phys) = (a.last_blow, a.phys);
    play_activity(w, e, "ACT_DIESIMPLE");
    let (force, at) = blow.unwrap_or((Vec3::ZERO, w[e].origin));
    let xyz = |v: Vec3| json!({ "x": v.x, "y": v.y, "z": v.z });
    w[e].set_extra("ragdoll", json!({ "force": xyz(force), "at": xyz(at) }));
    w.fire(e, "OnDeath", attacker);
    if let Some(b) = phys {
        w.physics.set_groups(b, 0, 0);
    }
}

pub(crate) fn on_remove(w: &mut SpWorld, e: Ent) {
    if let Some(b) = state!(w, e, Actor).phys.take() {
        w.physics.remove_body(b);
    }
    w.remove_box(e);
}

pub(crate) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    let a = state!(w, e, Actor);
    match i.name {
        "startscripting" => a.scripted += 1,
        "stopscripting" => a.scripted = (a.scripted - 1).max(0),
        "addcontext" => {
            let mut parts = i.value.split(':');
            let (k, v) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            if !k.is_empty() {
                match a.response_context.iter_mut().find(|(c, _)| c == k) {
                    Some(c) => v.clone_into(&mut c.1),
                    None => a.response_context.push((k.into(), v.into())),
                }
            }
        }
        "clearcontext" => a.response_context.clear(),
        "removecontext" => {
            let k = i.value.split(':').next().unwrap_or("");
            a.response_context.retain(|(c, _)| c != k);
        }
        "sethealth" => {
            w[e].health = float(i.value);
            if w[e].health <= 0.0 {
                die(w, e, i.activator);
            }
        }
        "givewepon" | "giveweapon" => w[e].set_extra("weapon", i.value.into()),
        "setpolicegoal" => w[e].set_extra("policeGoal", i.value.into()),
        "flyaway" => {
            let o = w[e].origin;
            move_to(w, e, vec3(o.x + 512.0, o.y, o.z + 256.0), true, Done::Remove, None);
        }
        "setfollowtarget" | "settargetentity" => {
            let t = w.find_for(e, i.value, i.activator, None);
            state!(w, e, Actor).face_target = t;
        }
        "setangry" => w[e].set_extra("angry", true.into()),
        "toggle" => w[e].visual_on = !w[e].visual_on,
        "ragdoll" => {
            if a.class == ActorClass::Camera && w[e].extra.as_ref().is_some_and(|x| x["ragdolled"] == false) {
                knock_off(w, e);
            }
        }
        "setrelationship"
        | "setsquad"
        | "setenemyfilter"
        | "wake"
        | "sleep"
        | "setreadinesslow"
        | "setreadinessmedium"
        | "setreadinesshigh"
        | "disableshadow"
        | "enableshadow"
        | "speakresponseconcept"
        | "ignitelifetime"
        | "startpatrolling"
        | "stoppatrolling"
        | "inspecttargetphoto"
        | "inspecttargetspotlight"
        | "setlightingoriginhack" => {}
        _ => return w.base_input(e, i),
    }
    true
}

// ─── The metrocop ───

fn shove_if_crowded(w: &mut SpWorld, e: Ent) {
    let a = actor(w, e);
    if a.scripted != 0 || a.goal.is_some() || w.p().dead {
        return;
    }
    let (o, p) = (w[e].origin, w[w.player].origin);
    let now = w.curtime;
    if hypot2(p.x - o.x, p.y - o.y) > 44.0 || (p.z - o.z).abs() > 40.0 || now < a.shove_at {
        return;
    }
    let a = state!(w, e, Actor);
    a.shove_at = now + 2.0;
    a.ideal_yaw = Some(yaw_to(o, p));
    let mut dir = vec3(p.x - o.x, p.y - o.y, 0.0);
    dir.normalize();
    let mv = &mut w.p_mut().mv;
    mv.velocity.x += dir.x * 300.0;
    mv.velocity.y += dir.y * 300.0;
    mv.velocity.z += 100.0;
    mv.ground_entity = NO_ENTITY;
    mv.flags &= !FL_ONGROUND;
    mv.punch_angle.x = 8.0;
    if let Some(seq) = w.find_sequence(e, "pushplayer") {
        w.play_sequence(e, &seq.name, 1.0, false);
    }
    let name = "NPC_MetroPolice.Shove".into();
    w.emit_sound(SoundEvent { name, entity: Some(e.id), ..SoundEvent::default() });
    w.fire(e, "OnPushedPlayer", Some(w.player));
}

/// "Pick up that can": something the player threw hit this cop.
fn check_cup_copped(w: &mut SpWorld, e: Ent) {
    if actor(w, e).cup_copped {
        return;
    }
    let c = w[e].world_space_center();
    let hit = w.bodies_by_entity().iter().any(|&(id, b)| {
        if w.physics[b].kind != BodyKind::Dynamic || w.physics[b].held {
            return false;
        }
        let Some(Kind::PropPhysics(p)) = w.entity(id).map(|t| &w[t].kind) else { return false };
        if p.thrown_at == 0.0 || w.curtime - p.thrown_at > 3.0 {
            return false;
        }
        let d = w.physics.center(b) - c;
        let near = d.x.abs() <= 24.0 && d.y.abs() <= 24.0 && d.z.abs() <= 44.0;
        near && crate::math::hypot3(w.physics.velocity(b)) >= 60.0
    });
    if hit {
        state!(w, e, Actor).cup_copped = true;
        w.fire(e, "OnCupCopped", Some(w.player));
    }
}

// ─── The camera ───

fn watch_player(w: &mut SpWorld, e: Ent) {
    if w[e].extra.as_ref().is_some_and(|x| x["ragdolled"] == true) {
        return;
    }
    let d = w.eye_position() - w[e].origin;
    if let Some(x) = &mut w[e].extra {
        let deg = |r: f64| (r * 180.0) / std::f64::consts::PI;
        x.insert("yaw".into(), deg(js::atan2(d.y, d.x)).into());
        x.insert("pitch".into(), deg(-js::atan2(d.z, hypot2(d.x, d.y))).into());
    }
}

/// Off its mount: a falling prop takes its place.
fn knock_off(w: &mut SpWorld, e: Ent) {
    w[e].set_extra("ragdolled", true.into());
    let model = w[e].model.clone();
    if w.assets.model(&model).is_some_and(|m| m.physics.is_some()) {
        let (origin, angles) = (w[e].origin, w[e].angles);
        w.spawn_entity("prop_physics", None, |w, p| {
            w[p].model = model;
            w[p].origin = origin;
            w[p].angles = angles;
        });
        w[e].effects |= EF_NODRAW;
    }
    let name = "Portal.Camera_Die".into();
    w.emit_sound(SoundEvent { name, entity: Some(e.id), ..SoundEvent::default() });
}
