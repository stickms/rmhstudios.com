//! `entities/triggers.ts` with the shared engine's triggers and filters under it (triggers.cpp, filters.cpp).
//! Single player's rule for who may touch: clients, NPCs, physics objects, everything. The world's touch pass
//! calls `start_touch`, `touch` and `end_touch`.

use super::base::{Ent, Input, Kind, extra, float, state};
use crate::entities::props;
use crate::level::transition::{CarriedEntity, CarriedGun, CarriedPlayer, TransitionData};
use crate::physics::BodyKind;
use crate::world::SpWorld;
use crate::world::events::SoundEvent;
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::constants::MOVETYPE_NONE;
use source_sim::game::damage_info::{DMG_GENERIC, DamageInfo, TF_DMG_CUSTOM_TRIGGER_HURT};
use source_sim::game::entity::{
    DAMAGE_NO, FL_BASEVELOCITY, FSOLID_NOT_SOLID, FSOLID_TRIGGER, MOVETYPE_PUSH, SOLID_BSP,
};
use source_sim::types::NO_ENTITY;

pub const SF_TRIGGER_ALLOW_CLIENTS: u32 = 0x01;
pub const SF_TRIGGER_ALLOW_NPCS: u32 = 0x02;
pub const SF_TRIGGER_ALLOW_PHYSICS: u32 = 0x08;
pub const SF_TRIGGER_ALLOW_ALL: u32 = 0x40;
const SF_TRIG_PUSH_ONCE: u32 = 0x80;
pub const SF_TRIG_TOUCH_DEBRIS: u32 = 0x400;
const SF_TELEPORT_PRESERVE_ANGLES: u32 = 0x20;

const DAMAGEMODEL_DOUBLE_FORGIVENESS: f64 = 1.0;
const TRIGGER_HURT_FORGIVE_TIME: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterClass {
    Name,
    Class,
    Multi,
    /// filter_combineball_type.
    Ball,
}

#[derive(Clone, Debug)]
pub struct Filter {
    pub class: FilterClass,
    pub negated: bool,
    /// filter_multi's own: any of them passes, in place of all.
    any: bool,
    filters: Vec<Ent>,
}

impl Filter {
    pub fn new(class: FilterClass) -> Self {
        Filter { class, negated: false, any: false, filters: Vec::new() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerClass {
    Multiple,
    Once,
    Hurt,
    Push,
    Teleport,
    Look,
    Wind,
    Transition,
    ChangeLevel,
    /// trigger_portal_cleanser, the fizzler.
    Cleanser,
}

#[derive(Clone, Debug)]
pub struct Trigger {
    pub class: TriggerClass,
    pub disabled: bool,
    filter_name: String,
    filter: Option<Ent>,
    /// Who passed the filters and is inside, in the order they came.
    pub touching: Vec<Ent>,
    /// trigger_multiple: seconds between two OnTriggers; below 0 there is only one.
    wait: f64,
    ready_at: f64,
    spent: bool,
    /// trigger_hurt: per second.
    damage: f64,
    original_damage: f64,
    damage_cap: f64,
    damage_type: u32,
    damage_model: f64,
    dmg_reset_time: f64,
    hurt_this_pass: Vec<Ent>,
    push_dir: Vec3,
    speed: f64,
    /// trigger_look: since when the player looks at the target, and stands inside.
    look_start: f64,
    touch_start: f64,
    /// trigger_changelevel: false until a player who began inside has left.
    armed: bool,
}

impl Trigger {
    pub fn new(class: TriggerClass) -> Box<Self> {
        Box::new(Trigger {
            class,
            disabled: false,
            filter_name: String::new(),
            filter: None,
            touching: Vec::new(),
            wait: 0.2,
            ready_at: 0.0,
            spent: false,
            damage: 10.0,
            original_damage: 10.0,
            damage_cap: 20.0,
            damage_type: DMG_GENERIC,
            damage_model: 0.0,
            dmg_reset_time: 0.0,
            hurt_this_pass: Vec::new(),
            push_dir: vec3(0.0, 0.0, 1.0),
            speed: 100.0,
            look_start: -1.0,
            touch_start: -1.0,
            armed: true,
        })
    }
}

fn trigger(w: &SpWorld, e: Ent) -> &Trigger {
    match &w[e].kind {
        Kind::Trigger(t) => t,
        _ => unreachable!("a trigger"),
    }
}

/// CBaseFilter::PassesFilter.
fn passes_filter(w: &SpWorld, f: Ent, other: Ent) -> bool {
    filter_at(w, f, other, 0)
}

/// A filter_multi that leads back to itself passes nothing (the TypeScript runs out of stack on it).
fn filter_at(w: &SpWorld, f: Ent, other: Ent, depth: usize) -> bool {
    if depth > 32 {
        return false;
    }
    let Kind::Filter(s) = &w[f].kind else { return true };
    let pass = match s.class {
        FilterClass::Name => {
            let name = w[f].kv_str("filtername").to_lowercase();
            let target = w[other].targetname_lower();
            name.strip_suffix('*').map_or(target == name, |prefix| target.starts_with(prefix))
        }
        FilterClass::Class => w[other].classname == w[f].kv_str("filterclass").to_lowercase(),
        FilterClass::Ball => matches!(w[other].classname.as_str(), "prop_energy_ball" | "prop_combine_ball"),
        FilterClass::Multi if s.filters.is_empty() => true,
        FilterClass::Multi if s.any => s.filters.iter().any(|&f| filter_at(w, f, other, depth + 1)),
        FilterClass::Multi => s.filters.iter().all(|&f| filter_at(w, f, other, depth + 1)),
    };
    pass != s.negated
}

fn is_physics(w: &SpWorld, e: Ent) -> bool {
    !w[e].is_player() && !w[e].is_npc() && w[e].move_type != MOVETYPE_PUSH
}

/// CBaseTrigger::PassesTriggerFilters.
fn passes(w: &SpWorld, e: Ent, other: Ent) -> bool {
    let f = w[e].spawnflags;
    let player = w[other].is_player();
    let allowed = f & SF_TRIGGER_ALLOW_ALL != 0
        || (f & SF_TRIGGER_ALLOW_CLIENTS != 0 && player)
        || (f & SF_TRIGGER_ALLOW_NPCS != 0 && w[other].is_npc())
        || (f & (SF_TRIGGER_ALLOW_PHYSICS | SF_TRIG_TOUCH_DEBRIS) != 0 && is_physics(w, other));
    allowed && !(player && !w.alive(other)) && trigger(w, e).filter.is_none_or(|f| passes_filter(w, f, other))
}

/// Whether the world should try `other` at all.
pub(crate) fn wants_toucher(w: &SpWorld, e: Ent, other: Ent) -> bool {
    if trigger(w, e).class == TriggerClass::Transition {
        return false;
    }
    let own = if w[other].is_player() {
        SF_TRIGGER_ALLOW_CLIENTS
    } else if w[other].is_npc() {
        SF_TRIGGER_ALLOW_NPCS
    } else {
        SF_TRIGGER_ALLOW_PHYSICS | SF_TRIG_TOUCH_DEBRIS
    };
    w[e].spawnflags & (SF_TRIGGER_ALLOW_ALL | own) != 0
}

pub(super) fn spawn(w: &mut SpWorld, e: Ent) {
    w.base_spawn(e);
    if let Kind::Filter(_) = w[e].kind {
        state!(w, e, Filter).negated = w[e].kv_bool("Negated", false);
        return;
    }
    let ent = &mut w[e];
    ent.solid = SOLID_BSP;
    ent.solid_flags |= FSOLID_TRIGGER | FSOLID_NOT_SOLID;
    let disabled = ent.kv_bool("StartDisabled", false);
    let filter_name = ent.kv_str("filtername");
    if ent.bsp_model > 0 {
        w.set_brush_solid(e, false);
    }
    w.register_trigger(e);
    let ent = &mut w[e];
    let Kind::Trigger(t) = &mut ent.kind else { unreachable!("a trigger") };
    let num = |k: &str, d: f64| ent.core.kv_number(k, d);
    t.disabled = disabled;
    t.filter_name = filter_name;
    match t.class {
        TriggerClass::Multiple | TriggerClass::Wind | TriggerClass::Cleanser => {
            let wait = num("wait", 0.0);
            t.wait = if wait == 0.0 { 0.2 } else { wait };
        }
        TriggerClass::Once | TriggerClass::Look => t.wait = -1.0,
        TriggerClass::ChangeLevel => {
            t.wait = -1.0;
            ent.core.spawnflags |= SF_TRIGGER_ALLOW_CLIENTS;
        }
        TriggerClass::Hurt => {
            t.damage = num("damage", 10.0);
            t.original_damage = t.damage;
            t.damage_cap = num("damagecap", 20.0);
            t.damage_type = js::to_int32(num("damagetype", 0.0)) as u32;
            t.damage_model = num("damagemodel", 0.0);
        }
        TriggerClass::Push => {
            let dir = ent.core.kv.as_ref().and_then(|kv| kv.get_vec3("pushdir")).unwrap_or_default();
            t.push_dir = angle_vectors(dir).forward;
            let speed = num("speed", 0.0);
            t.speed = if speed == 0.0 { 100.0 } else { speed };
        }
        TriggerClass::Teleport | TriggerClass::Transition => {}
    }
    if t.class == TriggerClass::Cleanser {
        ent.extra = Some(extra! { kind: "trigger_portal_cleanser", on: !disabled });
    }
}

pub(super) fn activate(w: &mut SpWorld, e: Ent) {
    let is_filter = |w: &SpWorld, f: &Ent| matches!(w[*f].kind, Kind::Filter(_));
    if let Kind::Filter(f) = &w[e].kind {
        if f.class != FilterClass::Multi {
            return;
        }
        let any = w[e].kv_number("FilterType", 0.0) != 0.0;
        let names = (1..=10).map(|i| w[e].kv_str(&format!("Filter{i:02}"))).filter(|n| !n.is_empty());
        let filters = names.filter_map(|n| w.find_by_name(&n)).filter(|f| is_filter(w, f)).collect();
        let f = state!(w, e, Filter);
        f.any = any;
        f.filters = filters;
        return;
    }
    let name = trigger(w, e).filter_name.clone();
    if !name.is_empty() {
        let f = w.find_by_name(&name).filter(|f| is_filter(w, f));
        state!(w, e, Trigger).filter = f;
    }
    rearm_check(w, e);
}

/// Arriving inside a changelevel (the way back) must not send the player back.
pub(crate) fn rearm_check(w: &mut SpWorld, e: Ent) {
    if trigger(w, e).class != TriggerClass::ChangeLevel {
        return;
    }
    let p = &w[w.player];
    let (mins, maxs) = (p.origin + p.mins, p.origin + p.maxs);
    if touches_box(w, e, mins, maxs) {
        state!(w, e, Trigger).armed = false;
    }
}

/// The touch pass's test of the volume.
pub(crate) fn touches_box(w: &SpWorld, e: Ent, mins: Vec3, maxs: Vec3) -> bool {
    w.box_touches_entity(e, mins, maxs)
}

pub(crate) fn start_touch(w: &mut SpWorld, e: Ent, other: Ent) {
    if passes(w, e, other) {
        let t = state!(w, e, Trigger);
        let first = !t.touching.contains(&other) && {
            t.touching.push(other);
            t.touching.len() == 1
        };
        w.fire(e, "OnStartTouch", Some(other));
        if first {
            w.fire(e, "OnStartTouchAll", Some(other));
        }
    }
    let t = trigger(w, e);
    if t.class == TriggerClass::Cleanser && !t.disabled {
        cleanse(w, e, other);
    }
}

/// The fizzler: the player's portals close, props dissolve.
fn cleanse(w: &mut SpWorld, e: Ent, other: Ent) {
    if w[other].is_player() {
        if w.fizzle_gun_portals() > 0 {
            w.fire(e, "OnFizzle", Some(other));
            w.emit_sound(SoundEvent {
                name: "Portal.FizzlerShimmy".into(),
                entity: Some(other.id),
                ..SoundEvent::default()
            });
        }
        return;
    }
    if matches!(&w[other].kind, Kind::PropPhysics(p) if !p.dissolving) {
        props::dissolve(w, other);
        w.fire(e, "OnDissolve", Some(other));
        let model = w[other].model.to_lowercase();
        if model.contains("metal_box") || model.contains("cube") {
            w.fire(e, "OnDissolveBox", Some(other));
        }
    }
}

pub(crate) fn end_touch(w: &mut SpWorld, e: Ent, other: Ent) {
    match trigger(w, e).class {
        TriggerClass::Hurt => {
            // Who leaves unhurt takes half a second's worth now.
            if passes(w, e, other) && !trigger(w, e).hurt_this_pass.contains(&other) {
                let half = trigger(w, e).damage * 0.5;
                hurt_entity(w, e, other, half);
            }
        }
        TriggerClass::Look => {
            let t = state!(w, e, Trigger);
            t.look_start = -1.0;
            t.touch_start = -1.0;
        }
        TriggerClass::ChangeLevel if w[other].is_player() => state!(w, e, Trigger).armed = true,
        _ => {}
    }
    let Some(i) = trigger(w, e).touching.iter().position(|&t| t == other) else { return };
    state!(w, e, Trigger).touching.remove(i);
    w.fire(e, "OnEndTouch", Some(other));
    // The dead and removed go too.
    let mut left = std::mem::take(&mut state!(w, e, Trigger).touching);
    left.retain(|&t| w.alive(t));
    let empty = left.is_empty();
    state!(w, e, Trigger).touching = left;
    if empty {
        w.fire(e, "OnEndTouchAll", Some(other));
    }
}

fn remove_think(w: &mut SpWorld, e: Ent) {
    w.remove(e);
}

pub(crate) fn touch(w: &mut SpWorld, e: Ent, other: Ent) {
    let t = trigger(w, e);
    if t.disabled {
        return;
    }
    let now = w.curtime;
    match t.class {
        TriggerClass::Multiple | TriggerClass::Once => {
            if t.spent || !passes(w, e, other) || trigger(w, e).ready_at > now {
                return;
            }
            // CTriggerMultiple::ActivateMultiTrigger.
            w.fire(e, "OnTrigger", Some(other));
            let t = state!(w, e, Trigger);
            if t.wait > 0.0 {
                t.ready_at = now + t.wait;
            } else {
                t.spent = true;
                w[e].set_think(Some(remove_think), now + 0.1);
            }
        }
        TriggerClass::Hurt => {
            if w[e].think_fn.is_none() {
                w[e].set_think(Some(hurt_think), now);
            }
        }
        TriggerClass::Push => push(w, e, other),
        TriggerClass::Teleport => teleport(w, e, other),
        TriggerClass::Look => look(w, e, other),
        TriggerClass::Wind => blow(w, e, other),
        TriggerClass::ChangeLevel => {
            if w[other].is_player() && w[e].spawnflags & 2 == 0 && t.armed {
                change_level(w, e, Some(other));
            }
        }
        TriggerClass::Transition | TriggerClass::Cleanser => {}
    }
}

// ─── trigger_hurt ───

fn hurt_think(w: &mut SpWorld, e: Ent) {
    if hurt_all_touchers(w, e, 0.5) == 0 {
        w[e].set_think(None, -1.0);
    } else {
        w[e].next_think = w.curtime + 0.5;
    }
}

/// CTriggerHurt::HurtEntity.
fn hurt_entity(w: &mut SpWorld, e: Ent, other: Ent, amount: f64) -> bool {
    if w[other].take_damage == DAMAGE_NO || !passes(w, e, other) {
        return false;
    }
    if amount < 0.0 {
        w.take_health(other, -amount);
    } else {
        let info = DamageInfo {
            attacker: e.id,
            inflictor: e.id,
            damage: amount,
            base_damage: amount,
            damage_type: trigger(w, e).damage_type,
            custom_kill: TF_DMG_CUSTOM_TRIGGER_HURT,
            kill_icon: "trigger_hurt".into(),
            position: w[other].nearest_point(w[e].world_space_center()),
            ..DamageInfo::default()
        };
        w.on_take_damage(other, &info);
    }
    w.fire(e, if w[other].is_player() { "OnHurtPlayer" } else { "OnHurt" }, Some(other));
    let hurt = &mut state!(w, e, Trigger).hurt_this_pass;
    if !hurt.contains(&other) {
        hurt.push(other);
    }
    true
}

/// CTriggerHurt::HurtAllTouchers.
fn hurt_all_touchers(w: &mut SpWorld, e: Ent, dt: f64) -> usize {
    state!(w, e, Trigger).hurt_this_pass.clear();
    let mut count = 0;
    let mut i = 0;
    // The list may shrink under the loop: who breaks leaves it.
    while let Some(&other) = w.trigger_links(e).get(i) {
        i += 1;
        let amount = trigger(w, e).damage * dt;
        if hurt_entity(w, e, other, amount) {
            count += 1;
        }
    }
    let now = w.curtime;
    let t = state!(w, e, Trigger);
    if t.damage_model == DAMAGEMODEL_DOUBLE_FORGIVENESS {
        if count == 0 {
            if now > t.dmg_reset_time {
                t.damage = t.original_damage;
            }
        } else {
            t.damage = js::min(t.damage * 2.0, t.damage_cap);
            t.dmg_reset_time = now + TRIGGER_HURT_FORGIVE_TIME;
        }
    }
    count
}

// ─── The others ───

/// CTriggerPush::Touch.
fn push(w: &mut SpWorld, e: Ent, other: Ent) {
    let o = &w[other];
    if o.move_type == MOVETYPE_PUSH || o.move_type == MOVETYPE_NONE {
        return;
    }
    if !w.is_solid(other) && !o.is_player() || !passes(w, e, other) || o.parent != NO_ENTITY {
        return;
    }
    let t = trigger(w, e);
    let mut p = t.push_dir * t.speed;
    if w[e].spawnflags & SF_TRIG_PUSH_ONCE != 0 {
        w[other].velocity += p;
        if p.z > 0.0 {
            w.clear_ground(other);
        }
        w.remove(e);
        return;
    }
    if w[other].flags & FL_BASEVELOCITY != 0 {
        p += w[other].base_velocity;
    }
    if p.z > 0.0 && w.is_on_ground(other) {
        w.clear_ground(other);
        w[other].origin.z += 1.0;
    }
    w[other].base_velocity = p;
    w[other].flags |= FL_BASEVELOCITY;
}

/// CTriggerTeleport::Touch: velocity is zeroed on arrival, but not through a landmark.
fn teleport(w: &mut SpWorld, e: Ent, other: Ent) {
    if !passes(w, e, other) {
        return;
    }
    let (target, landmark) = (w[e].kv_str("target"), w[e].kv_str("landmark"));
    let find = |name: &str| w.find_for(e, name, Some(other), Some(other));
    let Some(target) = find(&target) else { return };
    let landmark = if landmark.is_empty() { None } else { find(&landmark) };
    let mut d = w[target].origin;
    if let Some(l) = landmark {
        d += w[other].origin - w[l].origin;
    }
    let keep_angles = landmark.is_some() || w[e].spawnflags & SF_TELEPORT_PRESERVE_ANGLES != 0;
    let angles = (!keep_angles).then_some(w[target].angles);
    w.teleport_entity(other, d, angles, landmark.is_none().then_some(Vec3::ZERO));
    if other == w.player {
        w.portals.reset_player_tracking();
    }
}

/// CTriggerLook: the player inside looks at the target for LookTime seconds.
fn look(w: &mut SpWorld, e: Ent, other: Ent) {
    if !w[other].is_player() || !passes(w, e, other) {
        return;
    }
    let now = w.curtime;
    let t = state!(w, e, Trigger);
    if t.touch_start < 0.0 {
        t.touch_start = now;
    }
    let since = t.touch_start;
    let timeout = w[e].kv_number("timeout", 0.0);
    if timeout > 0.0 && now - since > timeout {
        w.fire(e, "OnTimeout", Some(other));
        disable(w, e);
        w.remove(e);
        return;
    }
    let name = w[e].kv_str("target");
    let Some(target) = w.find_by_name(&name) else { return };
    let f = angle_vectors(w.p().eye_angles).forward;
    let mut d = w[target].world_space_center() - w.eye_position();
    d.normalize();
    let fov = w[e].kv_number("FieldOfView", 0.9);
    let look_time = w[e].kv_number("LookTime", 0.5);
    let t = state!(w, e, Trigger);
    if d.x * f.x + d.y * f.y + d.z * f.z < fov {
        t.look_start = -1.0;
        return;
    }
    if t.look_start < 0.0 {
        t.look_start = now;
    }
    if now - t.look_start >= look_time {
        t.look_start = -1.0;
        let once = t.wait < 0.0;
        t.disabled |= once;
        w.fire(e, "OnTrigger", Some(other));
        if once {
            w.remove(e);
        }
    }
}

/// trigger_wind: a steady push on what is loose inside.
fn blow(w: &mut SpWorld, e: Ent, other: Ent) {
    if w[other].is_player() {
        return;
    }
    let Some(b) = w.body_of(other.id).filter(|&b| !w.physics[b].held) else { return };
    let angles = w[e].kv.as_ref().and_then(|kv| kv.get_vec3("angles")).unwrap_or(w[e].angles);
    let f = angle_vectors(angles).forward;
    let speed = w[e].kv_number("Speed", 200.0);
    let v = w.physics.velocity(b);
    let along = v.x * f.x + v.y * f.y + v.z * f.z;
    if along >= speed {
        return;
    }
    let dv = js::min(speed - along, 600.0 * w.tick());
    let mass = w.physics[b].mass;
    w.physics.apply_impulse(b, vec3(f.x * dv * mass, f.y * dv * mass, f.z * dv * mass));
}

/// CChangeLevel::ChangeLevelNow: the player, and what is loose inside the landmark's trigger_transition.
fn change_level(w: &mut SpWorld, e: Ent, activator: Option<Ent>) {
    if w.pending_change_level.is_some() {
        return;
    }
    let (map, landmark) = (w[e].kv_str("map"), w[e].kv_str("landmark"));
    let lm = if landmark.is_empty() { None } else { w.find_landmark(&landmark) };
    let base = lm.map_or(Vec3::ZERO, |l| w[l].origin);
    let mut entities = Vec::new();
    if lm.is_some() {
        let mut volumes = w.all_by_name(&landmark, None, None, None);
        volumes.retain(|&v| matches!(&w[v].kind, Kind::Trigger(t) if t.class == TriggerClass::Transition));
        for &(id, b) in w.bodies_by_entity() {
            let Some(e) = w.entity(id).filter(|_| w.physics[b].kind == BodyKind::Dynamic) else { continue };
            let Some(kv) = &w[e].kv else { continue };
            let c = w.physics.center(b);
            if !volumes.iter().any(|&v| w.point_in_entity(v, c)) {
                continue;
            }
            entities.push(CarriedEntity {
                classname: w[e].classname.clone(),
                targetname: w[e].targetname().into(),
                globalname: kv.get("globalname").unwrap_or("").into(),
                model: w[e].model.clone(),
                offset: w[e].origin - base,
                angles: w[e].angles,
                velocity: w.physics.velocity(b),
                angular_velocity: w.physics.angular_velocity(b),
                skin: w[e].skin,
                keyvalues: kv.props.clone(),
            });
        }
    }
    if w.p().held.is_some() {
        w.drop_held(false);
    }
    let p = w.p();
    let transition = TransitionData {
        from_map: w.map_name.clone(),
        to_map: map.clone(),
        landmark: landmark.clone(),
        player: CarriedPlayer {
            offset: w[w.player].origin - base,
            velocity: p.mv.velocity,
            eye_angles: p.eye_angles,
            ducked: p.mv.ducked,
            health: w[w.player].health,
            armor: p.armor,
            has_suit: p.has_suit,
            suit_power: p.suit_power,
            flashlight: p.flashlight,
            portalgun: p.portalgun.map(|g| CarriedGun { can_fire1: g.can_fire1, can_fire2: g.can_fire2 }),
        },
        entities,
        globals: w.globals.iter().map(|(k, &v)| (k.clone(), v)).collect(),
    };
    w.fire(e, "OnChangeLevel", activator);
    w.request_change_level(map, landmark, transition);
}

// ─── Inputs ───

fn enable(w: &mut SpWorld, e: Ent) {
    let t = state!(w, e, Trigger);
    if t.disabled {
        t.disabled = false;
        // Whoever is inside now touches again on the next pass.
        w.reset_trigger_touches(e);
    }
    shimmer(w, e, true);
}

fn disable(w: &mut SpWorld, e: Ent) {
    let t = state!(w, e, Trigger);
    if !t.disabled {
        t.disabled = true;
        w.end_all_touches(e);
    }
    shimmer(w, e, false);
}

/// The fizzler's field is drawn while it is on.
fn shimmer(w: &mut SpWorld, e: Ent, on: bool) {
    if trigger(w, e).class == TriggerClass::Cleanser {
        w[e].set_extra("on", on.into());
    }
}

pub(super) fn input(w: &mut SpWorld, e: Ent, i: &Input) -> bool {
    if let Kind::Filter(_) = w[e].kind {
        if i.name != "testactivator" {
            return w.base_input(e, i);
        }
        if let Some(a) = i.activator {
            let output = if passes_filter(w, e, a) { "OnPass" } else { "OnFail" };
            w.fire(e, output, Some(a));
        }
        return true;
    }
    let t = trigger(w, e);
    match i.name {
        "setdamage" if t.class == TriggerClass::Hurt => state!(w, e, Trigger).damage = float(i.value),
        "changelevel" if t.class == TriggerClass::ChangeLevel => change_level(w, e, i.activator),
        "enable" => enable(w, e),
        "disable" => disable(w, e),
        "toggle" if t.disabled => enable(w, e),
        "toggle" => disable(w, e),
        "touchtest" => {
            let output = if t.touching.is_empty() { "OnNotTouching" } else { "OnTouching" };
            w.fire(e, output, i.activator);
        }
        "starttouch" => {
            if let Some(a) = i.activator {
                start_touch(w, e, a);
            }
        }
        "endtouch" => {
            if let Some(a) = i.activator {
                end_touch(w, e, a);
            }
        }
        _ => return w.base_input(e, i),
    }
    true
}
