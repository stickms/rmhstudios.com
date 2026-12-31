//! The payload: path_track and func_tracktrain (`sim/entities/movers.ts`), team_train_watcher and the cart's
//! dispenser (`sim/entities/train-watcher.ts`).
//!
//! Paths, trains and watchers call into one another in the middle of their own methods (a train passing a node
//! tells the watcher, which changes the train's speed, which reads the path), so their state is here in
//! [`Trains`], by entity id, and the classes only hand the world's calls on.

use super::conditions::tf_cond;
use super::damage_info::{DMG_CRUSH, DamageInfo};
use super::entity::*;
use super::physics::push_move;
use super::rules::{GR_STATE_RND_RUNNING, GameRules};
use super::text::{atof, atoi};
use super::triggers::{SF_TRIGGER_ALLOW_CLIENTS, Trigger, TriggerBase};
use super::v::{js, normalize, vector_angles};
use super::weapon::{TF_AMMO_METAL, TF_AMMO_PRIMARY, TF_AMMO_SECONDARY};
use super::world::{Factory, World};
use crate::Vec3;
use crate::constants::*;
use crate::events::{SimEvent, SoundEvent};
use crate::net::snapshot::NetValue;
use crate::types::NO_ENTITY;
use std::any::Any;
use std::collections::HashMap;

const SF_PATH_DISABLED: u32 = 0x01;
const SF_PATH_ALTREVERSE: u32 = 0x04;
const SF_PATH_DISABLE_TRAIN: u32 = 0x08;
const SF_PATH_TELEPORT: u32 = 0x10;
const SF_PATH_UPHILL: u32 = 0x20;
const SF_PATH_DOWNHILL: u32 = 0x40;
const SF_PATH_ALTERNATE: u32 = 0x8000;
const HILL_NONE: i32 = 0;
const HILL_UPHILL: i32 = 1;
const HILL_DOWNHILL: i32 = 2;
const ORIENTATION_FACE_PATH: i32 = 1;
const ORIENTATION_FACE_PATH_ANGLES: i32 = 2;

const SF_TRAIN_NOPITCH: u32 = 0x0001;
const SF_TRAIN_NOCONTROL: u32 = 0x0002;
const SF_TRAIN_PASSABLE: u32 = 0x0008;
const SF_TRAIN_FIXED_ORIENTATION: u32 = 0x0010;
const SF_TRAIN_UNBLOCKABLE: u32 = 0x0200;
const VELOCITY_INSTANTANEOUS: i32 = 0;
const VELOCITY_EASE: i32 = 2;
const TIME_EPS: f64 = 1e-6;
const CHAN_TRAIN: i32 = 6;

const ALERT_DISTANCE: f64 = 750.0;
const ALARM_DISTANCE: f64 = 200.0;
const THINK_INTERVAL: f64 = 0.1;
const ALARM_THINK_INTERVAL: f64 = 8.0;
const MAX_ALARM_TIME: f64 = 18.0;
const MAX_CP_LINKS: usize = 8;
const RECEDE_TIME: f64 = 30.0;
const RECEDE_TIME_OVERTIME: f64 = 5.0;
const NET_TRAIN_WATCHER: u32 = 195;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Path {
    next: Option<i32>,
    previous: Option<i32>,
    alt: Option<i32>,
    speed: f64,
    radius: f64,
    alt_name: String,
    orientation: i32,
}

impl Default for Path {
    fn default() -> Self {
        Self {
            next: None,
            previous: None,
            alt: None,
            speed: 0.0,
            radius: 0.0,
            alt_name: String::new(),
            orientation: ORIENTATION_FACE_PATH,
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Train {
    length: f64,
    height: f64,
    max_speed: f64,
    bank: f64,
    /// Signed current speed.
    speed: f64,
    old_speed: f64,
    pub desired_speed: f64,
    accel_to_speed: bool,
    speed_forward_modifier: f64,
    unmodified_desired_speed: f64,
    accel: f64,
    decel: f64,
    manual_speed_changes: bool,
    velocity_type: i32,
    orientation_type: i32,
    dir: i32,
    path: Option<i32>,
    block_damage: f64,
    sound_move: String,
    sound_start: String,
    sound_stop: String,
    sound_playing: bool,
    next_pending: bool,
    dead_end_pending: bool,
    linear_velocity: Vec3,
    angular_velocity: Vec3,
    ltime: f64,
    move_done_at: f64,
    /// The dead end's move-done function.
    dead_end: bool,
    physics_at: Option<f64>,
    find_at: Option<f64>,
}

impl Default for Train {
    fn default() -> Self {
        Self {
            length: 0.0,
            height: 0.0,
            max_speed: 0.0,
            bank: 0.0,
            speed: 0.0,
            old_speed: 0.0,
            desired_speed: 0.0,
            accel_to_speed: false,
            speed_forward_modifier: 1.0,
            unmodified_desired_speed: 0.0,
            accel: 0.0,
            decel: 0.0,
            manual_speed_changes: false,
            velocity_type: VELOCITY_INSTANTANEOUS,
            orientation_type: ORIENTATION_FACE_PATH,
            dir: 1,
            path: None,
            block_damage: 0.0,
            sound_move: String::new(),
            sound_start: String::new(),
            sound_stop: String::new(),
            sound_playing: false,
            next_pending: false,
            dead_end_pending: false,
            linear_velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            ltime: 0.0,
            move_done_at: -1.0,
            dead_end: false,
            physics_at: None,
            find_at: None,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Link {
    path: i32,
    point: i32,
    distance: f64,
    alert_played: bool,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Watcher {
    pub disabled: bool,
    train_name: String,
    start_name: String,
    goal_name: String,
    link_paths: Vec<String>,
    link_points: Vec<String>,
    can_recede: bool,
    handle_movement: bool,
    speed_levels: [f64; 3],
    spark_name: String,
    speed_forward_modifier: f64,
    recede_time_setting: f64,
    train: Option<i32>,
    start_node: Option<i32>,
    goal_node: Option<i32>,
    links: Vec<Link>,
    total_distance: f64,
    progress: f64,
    speed_level: i32,
    recede_at: f64,
    recede_total: f64,
    waiting_to_recede: bool,
    cap_blocked: bool,
    num_cappers: i32,
    hill: i32,
    current_speed: f64,
    receding: bool,
    distance_from_start: f64,
    alarm: bool,
    alarm_playing: bool,
    alarm_played: bool,
    alarm_end: f64,
    think_at: f64,
    alarm_at: f64,
}

impl Default for Watcher {
    fn default() -> Self {
        Self {
            disabled: false,
            train_name: String::new(),
            start_name: String::new(),
            goal_name: String::new(),
            link_paths: vec![String::new(); MAX_CP_LINKS],
            link_points: vec![String::new(); MAX_CP_LINKS],
            can_recede: true,
            handle_movement: false,
            speed_levels: [0.0; 3],
            spark_name: String::new(),
            speed_forward_modifier: 1.0,
            recede_time_setting: 0.0,
            train: None,
            start_node: None,
            goal_node: None,
            links: Vec::new(),
            total_distance: 0.0,
            progress: 0.0,
            speed_level: 0,
            recede_at: 0.0,
            recede_total: 0.0,
            waiting_to_recede: false,
            cap_blocked: false,
            num_cappers: 0,
            hill: HILL_NONE,
            current_speed: 0.0,
            receding: false,
            distance_from_start: 0.0,
            alarm: false,
            alarm_playing: false,
            alarm_played: false,
            alarm_end: -1.0,
            think_at: -1.0,
            alarm_at: -1.0,
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Trains {
    pub paths: HashMap<i32, Path>,
    pub trains: HashMap<i32, Train>,
    pub watchers: HashMap<i32, Watcher>,
    /// The watchers in the order they spawned.
    pub watcher_ids: Vec<i32>,
    /// The cart's capture area, and the watcher it tells.
    pub areas: HashMap<i32, i32>,
    /// The rules' overtime, for what runs without the rules.
    pub in_overtime: bool,
}

fn origin_of(w: &World, id: i32) -> Vec3 {
    w.entity(id).map_or(Vec3::ZERO, |e| e.origin)
}

fn has(w: &World, id: i32, f: u32) -> bool {
    w.entity(id).is_some_and(|e| e.has_spawn_flags(f))
}

fn distance(a: Vec3, b: Vec3) -> f64 {
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn path_named(w: &World, name: &str) -> Option<i32> {
    if name.is_empty() {
        return None;
    }
    w.find_by_name(name, None, None, None).first().copied().filter(|p| w.trains.paths.contains_key(p))
}

fn fire(w: &mut World, id: i32, output: &str, activator: i32) {
    let h = w.handle_of(activator);
    w.fire_output(id, output, h, "", 0.0);
}

fn sound(w: &mut World, name: &str, entity: i32, channel: i32) {
    w.emit_sound(SoundEvent { name: name.into(), entity, channel, ..Default::default() });
}

fn stop_sound(w: &mut World, name: &str, entity: i32, channel: i32) {
    if w.options.is_server {
        w.events.push(SimEvent::Sound(SoundEvent {
            name: name.into(),
            entity,
            channel,
            stop: true,
            ..Default::default()
        }));
    }
}

// ── path_track ──────────────────────────────────────────────────────────────

fn next_of(w: &World, id: i32) -> Option<i32> {
    let p = w.trains.paths.get(&id)?;
    if p.alt.is_some() && has(w, id, SF_PATH_ALTERNATE) && !has(w, id, SF_PATH_ALTREVERSE) {
        return p.alt;
    }
    p.next
}

fn previous_of(w: &World, id: i32) -> Option<i32> {
    let p = w.trains.paths.get(&id)?;
    if p.alt.is_some() && has(w, id, SF_PATH_ALTERNATE) && has(w, id, SF_PATH_ALTREVERSE) {
        return p.alt;
    }
    p.previous
}

fn in_dir(w: &World, id: i32, forward: bool) -> Option<i32> {
    if forward { next_of(w, id) } else { previous_of(w, id) }
}

fn valid(w: &World, p: Option<i32>, test: bool) -> Option<i32> {
    p.filter(|&p| !(test && has(w, p, SF_PATH_DISABLED)))
}

fn hill_type(w: &World, id: i32) -> i32 {
    if has(w, id, SF_PATH_UPHILL) {
        HILL_UPHILL
    } else if has(w, id, SF_PATH_DOWNHILL) {
        HILL_DOWNHILL
    } else {
        HILL_NONE
    }
}

fn set_previous(w: &mut World, id: i32, previous: i32) {
    let name = w.entity(previous).map(|e| e.targetname_lower().to_owned()).unwrap_or_default();
    if let Some(p) = w.trains.paths.get_mut(&id)
        && name != p.alt_name.to_lowercase()
    {
        p.previous = Some(previous);
    }
}

fn link(w: &mut World, id: i32) {
    let Some(target) = w.entity(id).map(|e| e.kv_string("target", "").to_owned()) else { return };
    if let Some(t) = path_named(w, &target).filter(|&t| t != id) {
        if let Some(p) = w.trains.paths.get_mut(&id) {
            p.next = Some(t);
        }
        set_previous(w, t, id);
    }
    let alt = w.trains.paths.get(&id).map(|p| p.alt_name.clone()).unwrap_or_default();
    if let Some(a) = path_named(w, &alt) {
        if let Some(p) = w.trains.paths.get_mut(&id) {
            p.alt = Some(a);
        }
        set_previous(w, a, id);
    }
}

/// CPathTrack::LookAhead: walks `dist` along the path from `origin` (backwards when negative), leaving the point
/// there. The node whose segment the point is on, and the node after.
fn look_ahead(w: &World, start: i32, origin: &mut Vec3, dist: f64, moving: bool) -> (Option<i32>, Option<i32>) {
    let mut current = start;
    let original = dist;
    let forward = dist >= 0.0;
    let mut dist = dist.abs();
    let mut at = *origin;
    while dist > 0.0 {
        let Some(n) = valid(w, in_dir(w, current, forward), moving) else {
            if !moving && let Some(back) = in_dir(w, current, !forward) {
                // Project past the end.
                let (a, b) = (origin_of(w, back), origin_of(w, current));
                let mut dir = b - a;
                normalize(&mut dir);
                *origin = Vec3::new(b.x + dir.x * dist, b.y + dir.y * dist, b.z + dir.z * dist);
            }
            return (None, None);
        };
        let p = origin_of(w, n);
        let (dx, dy, dz) = (p.x - at.x, p.y - at.y, p.z - at.z);
        let length = (dx * dx + dy * dy + dz * dz).sqrt();
        if length == 0.0 && valid(w, in_dir(w, n, forward), moving).is_none() {
            return if dist == original { (None, None) } else { (Some(n), None) };
        }
        if length > dist {
            let f = dist / length;
            *origin = Vec3::new(at.x + dx * f, at.y + dy * f, at.z + dz * f);
            return (Some(current), Some(n));
        }
        dist -= length;
        at = p;
        current = n;
        *origin = at;
    }
    (Some(current), in_dir(w, current, forward))
}

/// CPathTrack::GetOrientation.
fn orientation(w: &World, node: i32, forward: bool) -> Vec3 {
    let angles = w.entity(node).map_or(Vec3::ZERO, |e| e.angles);
    if w.trains.paths.get(&node).is_some_and(|p| p.orientation == ORIENTATION_FACE_PATH_ANGLES) {
        return angles;
    }
    let (mut previous, mut next) = (Some(node), in_dir(w, node, forward));
    if next.is_none() {
        previous = in_dir(w, node, !forward);
        next = Some(node);
    }
    match (previous, next) {
        (Some(a), Some(b)) => vector_angles(origin_of(w, b) - origin_of(w, a)),
        _ => angles,
    }
}

/// "path_track_passed": the node fires, and the watchers adjust for hills.
fn pass(w: &mut World, node: i32, activator: i32) {
    fire(w, node, "OnPass", activator);
    for id in w.trains.watcher_ids.clone() {
        passed(w, id, node);
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct PathTrack;

impl Class for PathTrack {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        // These are read from the lump at spawn.
        match key {
            "radius" | "speed" | "altpath" | "orientationtype" => true,
            _ => base_key_value(core, key, value),
        }
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let Some(e) = world.entity_mut(id) else { return };
        e.mins = Vec3::new(-8.0, -8.0, -8.0);
        e.maxs = Vec3::new(8.0, 8.0, 8.0);
        let path = Path {
            radius: e.kv_number("radius", 0.0),
            speed: e.kv_number("speed", 0.0),
            alt_name: e.kv_string("altpath", "").to_owned(),
            orientation: atoi(e.kv_string("orientationtype", "1")) as i32,
            ..Default::default()
        };
        world.trains.paths.insert(id, path);
    }
    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if world.entity(id).is_some_and(|e| !e.targetname().is_empty()) {
            link(world, id);
        }
    }
    fn on_remove(&mut self, world: &mut World, id: i32) {
        world.trains.paths.remove(&id);
    }
    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let alternate = world.trains.paths.get(&id).is_some_and(|p| p.alt.is_some());
        let flags = |world: &mut World, set: u32, clear: u32, toggle: u32| {
            if let Some(e) = world.entity_mut(id) {
                e.spawnflags = ((e.spawnflags | set) & !clear) ^ toggle;
            }
        };
        match input.name {
            "inpass" => pass(world, id, input.activator.map_or(id, |h| h.id)),
            "inteleport" => fire(world, id, "OnTeleport", input.activator.map_or(id, |h| h.id)),
            "enablealternatepath" if alternate => flags(world, SF_PATH_ALTERNATE, 0, 0),
            "disablealternatepath" if alternate => flags(world, 0, SF_PATH_ALTERNATE, 0),
            "togglealternatepath" if alternate => flags(world, 0, 0, SF_PATH_ALTERNATE),
            "enablealternatepath" | "disablealternatepath" | "togglealternatepath" => {}
            "enablepath" => flags(world, 0, SF_PATH_DISABLED, 0),
            "disablepath" => flags(world, SF_PATH_DISABLED, 0, 0),
            "togglepath" => flags(world, 0, 0, SF_PATH_DISABLED),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

// ── func_tracktrain ─────────────────────────────────────────────────────────

fn t(w: &mut World, id: i32) -> Option<&mut Train> {
    w.trains.trains.get_mut(&id)
}

fn train_rearm(w: &mut World, id: i32) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let next =
        [x.find_at, x.physics_at].into_iter().flatten().fold(-1.0, |m: f64, at| if m < 0.0 || at < m { at } else { m });
    if let Some(e) = w.entity_mut(id) {
        e.next_think = next;
    }
}

fn wake(w: &mut World, id: i32) {
    let now = w.curtime;
    if let Some(x) = t(w, id)
        && x.physics_at.is_none()
    {
        x.physics_at = Some(now);
        train_rearm(w, id);
    }
}

fn move_done_in(w: &mut World, id: i32, delay: f64) {
    if let Some(x) = t(w, id) {
        x.move_done_at = if delay < 0.0 { -1.0 } else { x.ltime + delay };
    }
    wake(w, id);
}

fn set_dir_forward(w: &mut World, id: i32, forward: bool) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let (dir, path) = (x.dir, x.path);
    let wanted = if forward { 1 } else { -1 };
    if dir == wanted {
        return;
    }
    let other = path.and_then(|p| if forward { previous_of(w, p) } else { next_of(w, p) });
    if let Some(x) = t(w, id) {
        if other.is_some() {
            x.path = other;
        }
        x.dir = wanted;
    }
}

fn start(w: &mut World, id: i32) {
    fire(w, id, "OnStart", id);
    next(w, id);
}

fn sound_start(w: &mut World, id: i32) {
    let Some(x) = w.trains.trains.get(&id).filter(|x| !x.sound_playing) else { return };
    let (begin, moving) = (x.sound_start.clone(), x.sound_move.clone());
    if !begin.is_empty() {
        sound(w, &begin, id, 0);
    }
    if !moving.is_empty() {
        sound(w, &moving, id, CHAN_TRAIN);
    }
    if let Some(x) = t(w, id) {
        x.sound_playing = true;
    }
}

fn sound_halt(w: &mut World, id: i32) {
    let Some(x) = w.trains.trains.get(&id).filter(|x| x.sound_playing) else { return };
    let (moving, end) = (x.sound_move.clone(), x.sound_stop.clone());
    if !moving.is_empty() {
        stop_sound(w, &moving, id, CHAN_TRAIN);
    }
    if !end.is_empty() {
        sound(w, &end, id, 0);
    }
    if let Some(x) = t(w, id) {
        x.sound_playing = false;
    }
}

fn stop(w: &mut World, id: i32) {
    if let Some(x) = t(w, id) {
        x.linear_velocity = Vec3::ZERO;
        x.angular_velocity = Vec3::ZERO;
        x.old_speed = x.speed;
        x.speed = 0.0;
    }
    sound_halt(w, id);
    if let Some(x) = t(w, id) {
        x.next_pending = false;
    }
}

pub fn set_speed(w: &mut World, id: i32, speed_in: f64, accel: bool) {
    let Some(x) = t(w, id) else { return };
    x.accel_to_speed = accel;
    x.unmodified_desired_speed = speed_in;
    let old = x.speed;
    let mut speed = speed_in;
    if x.speed_forward_modifier < 1.0 && x.dir > 0 {
        speed *= x.speed_forward_modifier;
    }
    let dir = f64::from(x.dir);
    if accel {
        x.desired_speed = speed.abs() * dir;
        if x.speed == 0.0 && x.desired_speed.abs() > 0.0 {
            x.speed = 0.1;
        }
        start(w, id);
        return;
    }
    x.speed = speed.abs() * dir;
    let now = x.speed;
    if now != old {
        if now != 0.0 {
            if old == 0.0 { start(w, id) } else { next(w, id) }
        } else {
            stop(w, id);
        }
    }
}

fn set_speed_dir_accel(w: &mut World, id: i32, speed: f64) {
    set_dir_forward(w, id, speed >= 0.0);
    let Some(max) = w.trains.trains.get(&id).map(|x| x.max_speed) else { return };
    set_speed(w, id, max * js::max(0.0, js::min(1.0, speed.abs())), true);
}

fn set_speed_forward_modifier(w: &mut World, id: i32, m: f64) {
    let Some(x) = t(w, id) else { return };
    x.speed_forward_modifier = js::max(0.0, js::min(1.0, m.abs()));
    let speed = x.unmodified_desired_speed;
    set_speed(w, id, speed, true);
}

/// CFuncTrackTrain::Next: picks the velocity for the next tick.
fn next(w: &mut World, id: i32) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let (speed, path, height, manual, desired) = (x.speed, x.path, x.height, x.manual_speed_changes, x.desired_speed);
    let Some(path) = path.filter(|_| speed != 0.0) else {
        sound_halt(w, id);
        if let Some(x) = t(w, id) {
            if speed != 0.0 {
                x.speed = 0.0;
            }
            x.next_pending = false;
        }
        return;
    };
    sound_start(w, id);
    let origin = origin_of(w, id);
    let mut pos = origin;
    pos.z -= height;
    let (mut ahead, after) = look_ahead(w, path, &mut pos, speed * 0.1, true);
    if manual && (speed < 0.0) != (desired < 0.0) && ahead.is_none() {
        ahead = Some(path);
    }
    pos.z += height;
    let Some(ahead) = ahead else {
        sound_halt(w, id);
        let mut v = pos - origin;
        let d = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
        let Some(x) = t(w, id) else { return };
        x.angular_velocity = Vec3::ZERO;
        x.linear_velocity = v;
        x.old_speed = x.speed;
        x.speed = 0.0;
        x.next_pending = false;
        if d > 0.0 {
            let time = d / x.old_speed.abs();
            let s = x.old_speed / d;
            v = Vec3::new(v.x * s, v.y * s, v.z * s);
            if x.old_speed < 0.0 {
                v = Vec3::new(-v.x, -v.y, -v.z);
            }
            x.linear_velocity = v;
            x.dead_end_pending = true;
            x.dead_end = true;
            move_done_in(w, id, time);
        } else {
            dead_end(w, id);
        }
        return;
    };
    update_velocity(w, id, path, after, pos);
    update_orientation(w, id);
    if ahead != path {
        if let Some(x) = t(w, id) {
            x.path = Some(ahead);
        }
        arrive_at(w, id, ahead);
        if let Some(tele) = next_of(w, ahead).filter(|&n| has(w, n, SF_PATH_TELEPORT)) {
            teleport_to(w, id, tele);
        }
    }
    fire(w, id, "OnNextPoint", ahead);
    if let Some(x) = t(w, id) {
        x.next_pending = true;
        x.dead_end_pending = false;
        x.move_done_at = -1.0;
    }
    wake(w, id);
}

fn arrive_at(w: &mut World, id: i32, node: i32) {
    // FirePassInputs from the node to the one after it.
    let end = next_of(w, node);
    let mut at = Some(node);
    let mut guard = 0;
    while at.is_some() && at != end && guard < 4096 {
        let n = at.expect("checked");
        pass(w, n, id);
        at = next_of(w, n);
        guard += 1;
    }
    let speed = w.trains.paths.get(&node).map_or(0.0, |p| p.speed);
    if has(w, node, SF_PATH_DISABLE_TRAIN)
        && let Some(e) = w.entity_mut(id)
    {
        e.spawnflags |= SF_TRAIN_NOCONTROL;
    }
    if has(w, id, SF_TRAIN_NOCONTROL) && speed != 0.0 {
        set_speed(w, id, speed, false);
    }
}

fn update_velocity(w: &mut World, id: i32, previous: i32, next: Option<i32>, pos: Vec3) {
    let origin = origin_of(w, id);
    let (prev_origin, prev_speed_key) =
        (origin_of(w, previous), w.trains.paths.get(&previous).map_or(0.0, |p| p.speed));
    let next = next.map(|n| (origin_of(w, n), w.trains.paths.get(&n).map_or(0.0, |p| p.speed)));
    let Some(x) = t(w, id) else { return };
    if x.velocity_type != VELOCITY_INSTANTANEOUS {
        if x.accel_to_speed {
            let (p, n) = (x.speed, x.desired_speed);
            if p != n {
                let rate = if n.abs() > p.abs() { x.accel } else { x.decel };
                x.speed = approach(x.desired_speed, x.speed, rate * TICK_INTERVAL);
            }
        } else if let Some((next_origin, next_speed_key)) = next {
            let mut p = x.speed;
            if prev_speed_key != 0.0 {
                p = prev_speed_key;
            }
            let mut n = p;
            if next_speed_key != 0.0 {
                n = next_speed_key;
            }
            if p != n {
                let segment = distance(next_origin, prev_origin);
                if segment != 0.0 {
                    let mut f = distance(origin, prev_origin) / segment;
                    if x.velocity_type == VELOCITY_EASE {
                        f = f * f * (3.0 - 2.0 * f);
                    }
                    x.speed = f64::from(x.dir) * (p * (1.0 - f) + n * f);
                }
            } else {
                x.speed = f64::from(x.dir) * p;
            }
        }
    }
    let v = pos - origin;
    let length = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    let s = if length > 0.0 { x.speed.abs() / length } else { 0.0 };
    x.linear_velocity = Vec3::new(v.x * s, v.y * s, v.z * s);
}

fn approach(target: f64, value: f64, speed: f64) -> f64 {
    let delta = target - value;
    if delta > speed {
        value + speed
    } else if delta < -speed {
        value - speed
    } else {
        target
    }
}

fn angle_mod(a: f64) -> f64 {
    let r = a % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

fn angle_distance(next: f64, current: f64) -> f64 {
    let mut d = next - current;
    while d < -180.0 {
        d += 360.0;
    }
    while d > 180.0 {
        d -= 360.0;
    }
    d
}

fn approach_angle(target: f64, value: f64, speed: f64) -> f64 {
    let (t, v) = (angle_mod(target), angle_mod(value));
    let mut delta = t - v;
    let speed = speed.abs();
    if delta < -180.0 {
        delta += 360.0;
    } else if delta > 180.0 {
        delta -= 360.0;
    }
    if delta > speed {
        v + speed
    } else if delta < -speed {
        v - speed
    } else {
        t
    }
}

fn update_orientation(w: &mut World, id: i32) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let (kind, path, height, length, forward, manual, bank) =
        (x.orientation_type, x.path, x.height, x.length, x.dir == 1, x.manual_speed_changes, x.bank);
    if has(w, id, SF_TRAIN_FIXED_ORIENTATION) || kind == 0 {
        return;
    }
    let Some(path) = path else { return };
    let Some((origin, angles_now)) = w.entity(id).map(|e| (e.origin, e.angles)) else { return };
    let mut front = origin;
    front.z -= height;
    let length = if length > 0.0 { length } else { 100.0 };
    let (_, node) = look_ahead(w, path, &mut front, if forward { length } else { -length }, false);
    front.z += height;
    let mut face = front - origin;
    if !forward {
        face = Vec3::new(-face.x, -face.y, -face.z);
    }
    let a = vector_angles(face);
    let mut angles = Vec3::new(angle_mod(a.x), angle_mod(a.y), angle_mod(a.z));
    if manual
        && let Some(n) = node
        && w.trains.paths.get(&n).is_some_and(|p| p.orientation == ORIENTATION_FACE_PATH_ANGLES)
    {
        angles = orientation(w, n, forward);
    }
    let current = Vec3::new(angle_mod(angles_now.x), angle_mod(angles_now.y), angle_mod(angles_now.z));
    if face.x == 0.0 && face.y == 0.0 {
        angles = current;
    }
    let mut vx = if has(w, id, SF_TRAIN_NOPITCH) { 0.0 } else { angle_distance(angles.x, current.x) };
    let mut vy = angle_distance(angles.y, current.y);
    if vx.abs() < 0.1 {
        vx = 0.0;
    }
    if vy.abs() < 0.1 {
        vy = 0.0;
    }
    let interval = TICK_INTERVAL;
    let Some(x) = t(w, id) else { return };
    x.angular_velocity.x = vx / interval;
    x.angular_velocity.y = vy / interval;
    if bank != 0.0 {
        let y = x.angular_velocity.y;
        let z = current.z;
        x.angular_velocity.z = if y < -5.0 {
            angle_distance(approach_angle(-bank, z, bank * 2.0), z)
        } else if y > 5.0 {
            angle_distance(approach_angle(bank, z, bank * 2.0), z)
        } else {
            angle_distance(approach_angle(0.0, z, bank * 4.0), z) * 4.0
        };
    }
}

fn teleport_to(w: &mut World, id: i32, tele: i32) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let (length, forward) = (x.length, x.dir == 1);
    let at = origin_of(w, tele);
    let mut ahead = at;
    look_ahead(w, tele, &mut ahead, length, false);
    if !has(w, id, SF_TRAIN_FIXED_ORIENTATION) && ahead != at {
        let mut angles = orientation(w, tele, forward);
        let keep = has(w, id, SF_TRAIN_NOPITCH);
        if let Some(e) = w.entity_mut(id) {
            if keep {
                angles.x = e.angles.x;
            }
            e.angles = angles;
        }
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = at;
    }
    if let Some(x) = t(w, id) {
        x.angular_velocity = Vec3::ZERO;
    }
    w.sync_brush_model(id);
    fire(w, tele, "OnTeleport", id);
}

fn dead_end(w: &mut World, id: i32) {
    let Some(x) = t(w, id) else { return };
    x.dead_end_pending = false;
    x.dead_end = false;
    let (mut track, old) = (x.path, x.old_speed);
    if let Some(at) = &mut track {
        let mut guard = 0;
        while guard < 4096 {
            let n = valid(w, if old < 0.0 { previous_of(w, *at) } else { next_of(w, *at) }, true);
            let Some(n) = n else { break };
            *at = n;
            guard += 1;
        }
    }
    if let Some(x) = t(w, id) {
        x.linear_velocity = Vec3::ZERO;
        x.angular_velocity = Vec3::ZERO;
    }
    if let Some(n) = track {
        pass(w, n, id);
    }
}

fn is_moving(x: &Train) -> bool {
    x.linear_velocity != Vec3::ZERO || x.angular_velocity != Vec3::ZERO
}

/// CFuncTrackTrain::Find: snap onto the first path_track.
fn find(w: &mut World, id: i32) {
    let target = w.entity(id).map(|e| e.kv_string("target", "").to_owned()).unwrap_or_default();
    let Some(node) = path_named(w, &target) else {
        if let Some(x) = t(w, id) {
            x.path = None;
        }
        return;
    };
    let Some(x) = t(w, id) else { return };
    x.path = Some(node);
    let (length, height, speed) = (x.length, x.height, x.speed);
    let mut pos = origin_of(w, node);
    let mut ahead = pos;
    look_ahead(w, node, &mut ahead, length, false);
    pos.z += height;
    ahead.z += height;
    let Some(e) = w.entity(id) else { return };
    let angles = if e.has_spawn_flags(SF_TRAIN_FIXED_ORIENTATION) {
        e.angles
    } else {
        let mut a = vector_angles(ahead - pos);
        if e.has_spawn_flags(SF_TRAIN_NOPITCH) {
            a.x = 0.0;
        }
        a
    };
    if let Some(e) = w.entity_mut(id) {
        e.origin = pos;
        e.angles = angles;
    }
    w.sync_brush_model(id);
    arrive_at(w, id, node);
    let still = w.trains.trains.get(&id).map_or(speed, |x| x.speed);
    if still != 0.0 {
        let at = w.curtime + 0.1;
        if let Some(x) = t(w, id) {
            x.next_pending = true;
            x.physics_at = Some(at);
        }
        train_rearm(w, id);
        sound_start(w, id);
    }
}

fn blocked(w: &mut World, rules: &mut GameRules, id: i32, other: i32) {
    let Some(x) = w.trains.trains.get(&id) else { return };
    let (speed, damage) = (x.speed, x.block_damage);
    let unblockable = has(w, id, SF_TRAIN_UNBLOCKABLE);
    let flags = w.tf_player(other).map(|p| p.mv.flags);
    let Some(e) = w.entity(other) else { return };
    let riding = flags.unwrap_or(e.flags) & FL_ONGROUND != 0 && e.ground_entity == id;
    if riding {
        let delta = js::min(speed.abs(), 50.0);
        if let Some(e) = w.entity_mut(other)
            && e.velocity.z == 0.0
        {
            e.velocity.z += delta;
        }
        return;
    }
    let takes = e.take_damage;
    let mut v = e.origin - origin_of(w, id);
    normalize(&mut v);
    if let Some(e) = w.entity_mut(other) {
        e.velocity = Vec3::new(v.x * damage, v.y * damage, v.z * damage);
    }
    if (unblockable && w.is_player(other)) || damage <= 0.0 || takes == DAMAGE_NO {
        return;
    }
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        damage,
        base_damage: damage,
        damage_type: DMG_CRUSH,
        kill_icon: "crush".into(),
        position: origin_of(w, other),
        ..Default::default()
    };
    w.apply_damage(rules, other, &info);
}

fn physics(w: &mut World, rules: &mut GameRules, id: i32) {
    let dt = TICK_INTERVAL;
    let Some(x) = w.trains.trains.get(&id) else { return };
    let mut time = dt;
    if x.move_done_at >= 0.0 {
        let left = x.move_done_at - x.ltime;
        if left < dt {
            time = if left > 0.0 { left } else { 0.0 };
        }
    }
    if time > 0.0 {
        if is_moving(x) {
            let (lv, av) = (x.linear_velocity, x.angular_velocity);
            let unblockable = has(w, id, SF_TRAIN_UNBLOCKABLE);
            let Some((o, a)) = w.entity(id).map(|e| (e.origin, e.angles)) else { return };
            match push_move(w, id, o + lv * time, a + av * time, unblockable) {
                Ok(()) => {
                    if let Some(x) = t(w, id) {
                        x.ltime += time;
                    }
                }
                Err(blocker) => blocked(w, rules, id, blocker),
            }
        } else if let Some(x) = t(w, id) {
            x.ltime += time;
        }
    }
    let Some(x) = t(w, id) else { return };
    if x.move_done_at >= 0.0 && x.ltime >= x.move_done_at - 1e-9 {
        x.move_done_at = -1.0;
        if x.dead_end {
            dead_end(w, id);
        }
    }
    if w.trains.trains.get(&id).is_some_and(|x| x.next_pending && !x.dead_end_pending) {
        next(w, id);
    }
    if w.entity(id).is_none() {
        return;
    }
    let now = w.curtime;
    if let Some(x) = t(w, id)
        && (is_moving(x) || x.move_done_at >= 0.0 || x.next_pending)
    {
        x.physics_at = Some(now);
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TrackTrain;

impl Class for TrackTrain {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "wheels" | "height" | "startspeed" | "bank" | "speed" | "movesound" | "startsound" | "stopsound"
            | "velocitytype" | "orientationtype" | "manualspeedchanges" | "manualaccelspeed" | "manualdecelspeed"
            | "dmg" => true,
            _ => base_key_value(core, key, value),
        }
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let now = world.curtime;
        let Some(e) = world.entity_mut(id) else { return };
        e.move_type = MOVETYPE_PUSH;
        e.solid = SOLID_BSP;
        let text = |k: &str| e.kv_string(k, "").to_owned();
        let number = |k: &str| atof(e.kv_string(k, "0"));
        let mut x = Train {
            length: number("wheels"),
            height: number("height"),
            max_speed: number("startspeed"),
            bank: number("bank"),
            speed: number("speed"),
            sound_move: text("movesound"),
            sound_start: text("startsound"),
            sound_stop: text("stopsound"),
            velocity_type: atoi(e.kv_string("velocitytype", "0")) as i32,
            orientation_type: atoi(e.kv_string("orientationtype", "1")) as i32,
            manual_speed_changes: atoi(e.kv_string("manualspeedchanges", "0")) != 0.0,
            accel: number("manualaccelspeed"),
            decel: number("manualdecelspeed"),
            block_damage: number("dmg"),
            find_at: Some(now),
            ..Default::default()
        };
        if x.max_speed == 0.0 {
            x.max_speed = if x.speed == 0.0 { 100.0 } else { x.speed };
        }
        let passable = e.has_spawn_flags(SF_TRAIN_PASSABLE);
        if passable {
            e.solid_flags |= FSOLID_NOT_SOLID;
        }
        world.trains.trains.insert(id, x);
        if passable {
            world.set_brush_solid(id, false);
        }
        train_rearm(world, id);
    }
    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime + TIME_EPS;
        if t(world, id).is_some_and(|x| x.find_at.is_some_and(|at| at <= now)) {
            if let Some(x) = t(world, id) {
                x.find_at = None;
            }
            find(world, id);
        }
        if t(world, id).is_some_and(|x| x.physics_at.is_some_and(|at| at <= now)) {
            if let Some(x) = t(world, id) {
                x.physics_at = None;
            }
            physics(world, rules, id);
        }
        if world.entity(id).is_some() {
            train_rearm(world, id);
        }
    }
    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let Some(x) = world.trains.trains.get(&id) else { return world.base_accept_input(rules, id, input) };
        let (max, speed, old, forward) = (x.max_speed, x.speed, x.old_speed, x.dir == 1);
        let unit = |v: f64| js::max(0.0, js::min(1.0, v));
        match input.name {
            "stop" => stop(world, id),
            "resume" => {
                if let Some(x) = t(world, id) {
                    x.speed = old;
                }
                start(world, id);
            }
            "reverse" => {
                set_dir_forward(world, id, !forward);
                set_speed(world, id, speed, false);
            }
            "startforward" | "startbackward" => {
                set_dir_forward(world, id, input.name == "startforward");
                set_speed(world, id, max, false);
            }
            "toggle" => set_speed(world, id, if speed == 0.0 { max } else { 0.0 }, false),
            "setspeed" => set_speed(world, id, max * unit(atof(input.value)), false),
            "setspeedreal" => set_speed(world, id, js::max(0.0, js::min(max, atof(input.value))), false),
            "setspeeddir" => {
                let s = atof(input.value);
                set_dir_forward(world, id, s >= 0.0);
                set_speed(world, id, max * unit(s.abs()), false);
            }
            "setspeeddiraccel" => set_speed_dir_accel(world, id, atof(input.value)),
            "setspeedforwardmodifier" => set_speed_forward_modifier(world, id, atof(input.value)),
            "teleporttopathtrack" => {
                if let Some(node) = path_named(world, input.value) {
                    teleport_to(world, id, node);
                    if let Some(x) = t(world, id) {
                        x.path = Some(node);
                    }
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
    fn on_remove(&mut self, world: &mut World, id: i32) {
        sound_halt(world, id);
        world.trains.trains.remove(&id);
    }
}

// ── team_train_watcher ──────────────────────────────────────────────────────

fn x(w: &mut World, id: i32) -> Option<&mut Watcher> {
    w.trains.watchers.get_mut(&id)
}

fn watcher_rearm(w: &mut World, id: i32) {
    let Some(v) = w.trains.watchers.get(&id) else { return };
    let next = [v.think_at, v.alarm_at].into_iter().fold(
        -1.0,
        |m: f64, at| {
            if at >= 0.0 && (m < 0.0 || at < m) { at } else { m }
        },
    );
    if let Some(e) = w.entity_mut(id) {
        e.next_think = next;
    }
}

fn alarm_in(w: &mut World, id: i32, at: f64) {
    if let Some(v) = x(w, id) {
        v.alarm_at = at;
    }
    watcher_rearm(w, id);
}

fn stop_alarm(w: &mut World, id: i32) {
    let Some(v) = w.trains.watchers.get(&id) else { return };
    if v.alarm_playing {
        let entity = v.links.last().map_or(id, |l| l.point);
        stop_sound(w, "Cart.Warning", entity, 6);
        if let Some(v) = x(w, id) {
            v.alarm_playing = false;
            v.alarm_end = -1.0;
        }
    }
    alarm_in(w, id, -1.0);
}

fn activate_watcher(w: &mut World, id: i32) {
    let Some(v) = x(w, id) else { return };
    v.recede_at = 0.0;
    v.waiting_to_recede = false;
    v.cap_blocked = false;
    v.distance_from_start = 0.0;
    v.alarm_played = false;
    w.trains.areas.retain(|_, watcher| *watcher != id);
    stop_alarm(w, id);
    let Some(v) = w.trains.watchers.get(&id) else { return };
    let (train_name, handle, start_name, goal_name, paths, points) = (
        v.train_name.clone(),
        v.handle_movement,
        v.start_name.clone(),
        v.goal_name.clone(),
        v.link_paths.clone(),
        v.link_points.clone(),
    );
    let train = (!train_name.is_empty())
        .then(|| w.find_by_name(&train_name, None, None, None).first().copied())
        .flatten()
        .filter(|t| w.trains.trains.contains_key(t));
    if handle && let Some(train) = train {
        let area = w.objectives.area_ids.iter().copied().find(|&a| w.entity(a).is_some_and(|e| e.parent == train));
        if let Some(area) = area {
            w.trains.areas.insert(area, id);
        }
    }
    let mut links = Vec::new();
    for i in 0..MAX_CP_LINKS {
        let path = path_named(w, &paths[i]);
        let wanted = points[i].to_lowercase();
        let point = (!wanted.is_empty())
            .then(|| {
                w.objectives
                    .point_ids
                    .iter()
                    .copied()
                    .find(|&p| w.entity(p).is_some_and(|e| e.targetname_lower() == wanted))
            })
            .flatten();
        if let (Some(path), Some(point)) = (path, point) {
            links.push(Link { path, point, distance: 0.0, alert_played: false });
        }
    }
    let start_node = path_named(w, &start_name);
    let goal_node = path_named(w, &goal_name);
    let mut total = 0.0;
    if let (Some(first), Some(goal)) = (start_node, goal_node) {
        let mut previous = first;
        let mut node = next_of(w, first);
        let mut guard = 0;
        while let Some(n) = node {
            if guard >= 4096 {
                break;
            }
            guard += 1;
            total += distance(origin_of(w, n), origin_of(w, previous));
            if let Some(l) = links.iter_mut().find(|l| l.path == n) {
                l.distance = total;
            }
            if n == goal {
                break;
            }
            previous = n;
            node = next_of(w, n);
        }
    }
    if total > 0.0 {
        for l in &links {
            if let Some(p) = w.objectives.points.get_mut(&l.point) {
                p.track_distance = l.distance / total;
            }
        }
    }
    let now = w.curtime;
    let Some(v) = x(w, id) else { return };
    v.train = train;
    v.links = links;
    v.start_node = start_node;
    v.goal_node = goal_node;
    v.total_distance = total;
    let modifier = v.speed_forward_modifier;
    v.think_at = now + THINK_INTERVAL;
    watcher_rearm(w, id);
    set_modifier(w, id, modifier);
}

fn set_modifier(w: &mut World, id: i32, m: f64) {
    let Some(v) = x(w, id) else { return };
    if v.disabled || !v.handle_movement {
        return;
    }
    v.speed_forward_modifier = js::max(0.0, js::min(1.0, m.abs()));
    let (modifier, train) = (v.speed_forward_modifier, v.train);
    if let Some(train) = train {
        set_speed_forward_modifier(w, train, modifier);
    }
}

fn sparks(w: &mut World, id: i32, on: bool) {
    let Some(v) = w.trains.watchers.get(&id) else { return };
    if v.disabled || !v.handle_movement || v.spark_name.is_empty() {
        return;
    }
    let name = v.spark_name.clone();
    let input = if on { "StartSpark" } else { "StopSpark" };
    w.add_event(&name, input, "", 0.0, None);
}

fn handle_movement(w: &mut World, id: i32, start_receding: bool) {
    let Some(v) = x(w, id) else { return };
    if v.disabled || !v.handle_movement {
        return;
    }
    let Some(train) = v.train else { return };
    let mut speed = 0.0;
    if start_receding {
        speed = -0.1;
        v.receding = true;
    } else if v.num_cappers > 0 {
        v.receding = false;
        speed = if v.hill == HILL_DOWNHILL {
            1.0
        } else if v.num_cappers == 1 {
            0.55
        } else if v.num_cappers == 2 {
            0.77
        } else {
            1.0
        };
    } else if v.num_cappers == -1 || v.current_speed > 0.0 {
        if v.hill == HILL_DOWNHILL {
            speed = 1.0;
        }
    } else if v.hill == HILL_UPHILL {
        speed = -1.0;
    } else if v.receding {
        speed = -0.1;
    }
    if v.current_speed != speed {
        if speed >= 0.0 {
            v.receding = false;
        }
        v.current_speed = speed;
        set_speed_dir_accel(w, train, speed);
        sparks(w, id, speed < 0.0);
    }
}

fn passed(w: &mut World, id: i32, node: i32) {
    let Some(v) = w.trains.watchers.get(&id) else { return };
    if v.disabled || !v.handle_movement {
        return;
    }
    let (first, receding, hill_now, speed) = (v.start_node, v.receding, v.hill, v.current_speed);
    let mut at = first;
    let mut guard = 0;
    while at.is_some() && at != Some(node) && guard < 4096 {
        at = at.and_then(|n| next_of(w, n));
        guard += 1;
    }
    if at != Some(node) {
        return;
    }
    if receding && previous_of(w, node).is_some_and(|p| has(w, p, SF_PATH_DISABLED)) {
        return;
    }
    let mut hill = hill_type(w, node);
    let mut update = hill_now != hill;
    if !update && hill_now != HILL_NONE {
        let after = if speed < 0.0 { previous_of(w, node) } else { next_of(w, node) };
        if after.is_some_and(|n| hill_now != hill_type(w, n)) {
            update = true;
            hill = HILL_NONE;
        }
    }
    if update {
        if let Some(v) = x(w, id) {
            v.hill = hill;
        }
        handle_movement(w, id, false);
    }
}

fn set_cappers(w: &mut World, id: i32, n: i32, area: Option<i32>) {
    let now = w.curtime;
    let overtime = w.rules().map_or(w.trains.in_overtime, |r| r.in_overtime);
    let blocked = area.and_then(|a| w.objectives.areas.get(&a)).map(|a| a.blocked);
    let Some(v) = x(w, id) else { return };
    if v.disabled {
        return;
    }
    v.num_cappers = n;
    if let Some(blocked) = blocked {
        v.cap_blocked = blocked;
    }
    if n <= 0 && !v.cap_blocked && v.can_recede {
        if !v.waiting_to_recede {
            v.waiting_to_recede = true;
            v.recede_total = if overtime {
                RECEDE_TIME_OVERTIME
            } else if v.recede_time_setting > 0.0 {
                v.recede_time_setting
            } else {
                RECEDE_TIME
            };
            v.recede_at = now + v.recede_total;
        }
    } else {
        v.waiting_to_recede = false;
        v.recede_at = 0.0;
    }
    handle_movement(w, id, false);
}

/// The cart's capture area says how many push.
pub fn area_cappers(w: &mut World, area: i32, n: i32) {
    let Some(&id) = w.trains.areas.get(&area) else { return };
    if w.entity(id).is_some() && w.trains.watchers.get(&id).is_some_and(|v| !v.disabled && v.handle_movement) {
        set_cappers(w, id, n, Some(area));
    }
}

pub fn start_overtime(w: &mut World) {
    let now = w.curtime;
    for v in w.trains.watchers.values_mut() {
        if v.waiting_to_recede && v.recede_at - now > RECEDE_TIME_OVERTIME {
            v.recede_total = RECEDE_TIME_OVERTIME;
            v.recede_at = now + v.recede_total;
        }
    }
}

/// Whether no watcher holds the round open.
pub fn timers_may_expire(w: &World) -> bool {
    w.trains.watchers.values().all(|v| v.disabled || (!v.waiting_to_recede && !v.cap_blocked))
}

fn capture_alert(w: &mut World, rules: &GameRules, point: i32) {
    if rules.state != GR_STATE_RND_RUNNING {
        return;
    }
    let is_final = super::objectives::point::is_final_point(w, point);
    let name = if is_final { "Announcer.Cart.FinalWarning" } else { "Announcer.Cart.Warning" };
    sound(w, name, point, 0);
}

fn watch(w: &mut World, rules: &mut GameRules, id: i32) {
    let now = w.curtime;
    let Some(v) = x(w, id) else { return };
    if v.waiting_to_recede && v.recede_at < now {
        v.waiting_to_recede = false;
        if !rules.in_overtime {
            fire(w, id, "OnTrainStartRecede", id);
            handle_movement(w, id, true);
        }
    }
    let disable_alarm = rules.state != GR_STATE_RND_RUNNING;
    if disable_alarm {
        stop_alarm(w, id);
    }
    let Some(v) = w.trains.watchers.get(&id) else { return };
    let train = v.train.filter(|&t| w.entity(t).is_some());
    let state = train.and_then(|t| w.trains.trains.get(&t)).map(|t| (t.desired_speed, t.speed, t.path));
    if let (Some(train), Some((speed, current, path))) = (train, state) {
        let old = v.speed_level;
        let levels = v.speed_levels;
        let level = if speed < 0.0 {
            if current == 0.0 { 0 } else { -1 }
        } else if speed > levels[2] {
            3
        } else if speed > levels[1] {
            2
        } else {
            i32::from(speed > levels[0])
        };
        let (handles, goal) = (v.handle_movement, v.goal_node);
        if let Some(v) = x(w, id) {
            v.speed_level = level;
        }
        if level != old && handles && level == 0 && old != 0 {
            sparks(w, id, false);
        }
        let mut node = path.and_then(|p| next_of(w, p));
        if speed < 0.0 {
            node = path;
        }
        if let Some(node) = node {
            let mut to_goal = distance(origin_of(w, node), origin_of(w, train));
            if Some(node) != goal {
                let mut previous = node;
                let mut at = next_of(w, node);
                let mut guard = 0;
                while let Some(n) = at {
                    if guard >= 4096 {
                        break;
                    }
                    guard += 1;
                    to_goal += distance(origin_of(w, n), origin_of(w, previous));
                    if Some(n) == goal {
                        break;
                    }
                    previous = n;
                    at = next_of(w, n);
                }
            }
            progress(w, rules, id, to_goal, disable_alarm);
        }
    }
    if let Some(v) = x(w, id) {
        v.think_at = now + THINK_INTERVAL;
    }
    watcher_rearm(w, id);
}

fn progress(w: &mut World, rules: &mut GameRules, id: i32, to_goal: f64, disable_alarm: bool) {
    let now = w.curtime;
    let Some(v) = x(w, id) else { return };
    if v.total_distance <= 0.0 {
        v.total_distance = 1.0;
    }
    v.progress = js::max(0.0, js::min(1.0, 1.0 - to_goal / v.total_distance));
    v.distance_from_start = v.total_distance - to_goal;
    let mut alerts = Vec::new();
    for l in &mut v.links {
        if v.distance_from_start < l.distance - ALERT_DISTANCE {
            if v.distance_from_start < l.distance - ALERT_DISTANCE * 2.0 || !v.can_recede {
                l.alert_played = false;
            }
        } else if v.distance_from_start < l.distance && !l.alert_played {
            l.alert_played = true;
            alerts.push(l.point);
        }
    }
    for point in alerts {
        capture_alert(w, rules, point);
    }
    let Some(v) = x(w, id) else { return };
    if to_goal <= ALARM_DISTANCE {
        v.alarm = true;
        if disable_alarm {
            return;
        }
        if !v.alarm_playing {
            if let Some(point) = v.links.last().map(|l| l.point)
                && !v.alarm_played
            {
                v.alarm_played = true;
                stop_alarm(w, id);
                sound(w, "Cart.Warning", point, 6);
                if let Some(v) = x(w, id) {
                    v.alarm_playing = true;
                    v.alarm_end = now + MAX_ALARM_TIME;
                }
            }
        } else if !v.can_recede && v.alarm_end > 0.0 && v.alarm_end < now {
            stop_alarm(w, id);
            alarm_in(w, id, now + ALARM_THINK_INTERVAL);
        }
    } else {
        v.alarm = false;
        stop_alarm(w, id);
        if let Some(v) = x(w, id) {
            v.alarm_played = false;
        }
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct TrainWatcher;

impl Class for TrainWatcher {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn init(&mut self, core: &mut EntityCore) {
        core.team = TF_TEAM_BLUE;
    }
    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        if key.starts_with("linked_pathtrack_") || key.starts_with("linked_cp_") {
            return true;
        }
        match key {
            "train"
            | "start_node"
            | "goal_node"
            | "train_can_recede"
            | "handle_train_movement"
            | "hud_min_speed_level_1"
            | "hud_min_speed_level_2"
            | "hud_min_speed_level_3"
            | "startdisabled"
            | "env_spark_name"
            | "speed_forward_modifier"
            | "train_recede_time" => true,
            _ => base_key_value(core, key, value),
        }
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let Some(e) = world.entity(id) else { return };
        let text = |k: &str| e.kv_string(k, "").to_owned();
        let number = |k: &str, d: &str| atof(e.kv_string(k, d));
        let mut v = Watcher {
            train_name: text("train"),
            start_name: text("start_node"),
            goal_name: text("goal_node"),
            can_recede: atoi(e.kv_string("train_can_recede", "1")) != 0.0,
            handle_movement: atoi(e.kv_string("handle_train_movement", "0")) != 0.0,
            speed_levels: [1, 2, 3].map(|i| number(&format!("hud_min_speed_level_{i}"), "0")),
            disabled: atoi(e.kv_string("startdisabled", "0")) != 0.0,
            spark_name: text("env_spark_name"),
            speed_forward_modifier: number("speed_forward_modifier", "1"),
            recede_time_setting: atoi(e.kv_string("train_recede_time", "0")),
            ..Default::default()
        };
        for i in 0..MAX_CP_LINKS {
            v.link_paths[i] = text(&format!("linked_pathtrack_{}", i + 1));
            v.link_points[i] = text(&format!("linked_cp_{}", i + 1));
        }
        world.trains.watchers.insert(id, v);
        world.trains.watcher_ids.push(id);
    }
    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime + TIME_EPS;
        if x(world, id).is_some_and(|v| v.think_at >= 0.0 && v.think_at <= now) {
            if let Some(v) = x(world, id) {
                v.think_at = -1.0;
            }
            watch(world, rules, id);
        }
        if x(world, id).is_some_and(|v| v.alarm_at >= 0.0 && v.alarm_at <= now) {
            if let Some(point) = world.trains.watchers.get(&id).and_then(|v| v.links.last()).map(|l| l.point) {
                sound(world, "Cart.WarningSingle", point, 0);
            }
            if let Some(v) = x(world, id) {
                v.alarm_at = now + ALARM_THINK_INTERVAL;
            }
        }
        watcher_rearm(world, id);
    }
    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "roundactivate" => {
                stop_alarm(world, id);
                if x(world, id).is_some_and(|v| !v.disabled) {
                    activate_watcher(world, id);
                }
            }
            "setnumtraincappers" => {
                let area = input.caller.map(|h| h.id).filter(|a| world.objectives.areas.contains_key(a));
                set_cappers(world, id, atoi(input.value) as i32, area);
            }
            "onstartovertime" => start_overtime(world),
            "enable" => {
                stop_alarm(world, id);
                if let Some(v) = x(world, id) {
                    v.disabled = false;
                }
                activate_watcher(world, id);
            }
            "disable" => {
                stop_alarm(world, id);
                let Some(v) = x(world, id) else { return true };
                v.disabled = true;
                v.think_at = -1.0;
                v.waiting_to_recede = false;
                let train = v.train.filter(|_| v.handle_movement);
                if let Some(train) = train {
                    v.current_speed = 0.0;
                    set_speed_dir_accel(world, train, 0.0);
                    sparks(world, id, false);
                }
                watcher_rearm(world, id);
            }
            "setspeedforwardmodifier" => set_modifier(world, id, atof(input.value)),
            "settrainrecedetime" | "settrainrecedetimeandupdate" => {
                let s = atoi(input.value);
                let now = world.curtime;
                if let Some(v) = x(world, id) {
                    v.recede_time_setting = if s >= 0.0 { s } else { 0.0 };
                    if input.name == "settrainrecedetimeandupdate" && v.recede_at > 0.0 {
                        v.recede_total = if v.recede_time_setting > 0.0 { v.recede_time_setting } else { RECEDE_TIME };
                        v.recede_at = now + v.recede_total;
                    }
                }
            }
            "settraincanrecede" => {
                let yes = !matches!(input.value, "" | "0" | "false");
                if let Some(v) = x(world, id) {
                    v.can_recede = yes;
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
    fn on_remove(&mut self, world: &mut World, id: i32) {
        stop_alarm(world, id);
        world.trains.watchers.remove(&id);
        world.trains.watcher_ids.retain(|&w| w != id);
        world.trains.areas.retain(|_, watcher| *watcher != id);
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_TRAIN_WATCHER)
    }
    fn net_field_in(&self, world: &World, _: Option<&GameRules>, core: &EntityCore, name: &str) -> NetValue {
        let n = NetValue::Num;
        let Some(v) = world.trains.watchers.get(&core.id) else { return n(0.0) };
        match name {
            "team" => n(f64::from(core.team)),
            "disabled" => NetValue::Bool(v.disabled),
            "progress" => n(v.progress),
            "speedLevel" => n(f64::from(v.speed_level)),
            "recedeTime" => n(v.recede_at),
            "numCappers" => n(f64::from(v.num_cappers)),
            "train" => n(f64::from(v.train.filter(|&t| world.entity(t).is_some()).unwrap_or(NO_ENTITY))),
            "alarm" => NetValue::Bool(v.alarm),
            "trainDistance" => n(v.distance_from_start),
            "totalDistance" => n(v.total_distance),
            _ => n(0.0),
        }
    }
}

// ── The cart's dispenser ────────────────────────────────────────────────────

const HEAL_RATES: [f64; 4] = [0.0, 10.0, 15.0, 20.0];
const AMMO_RATES: [f64; 4] = [0.0, 0.2, 0.3, 0.4];
const DROP_METAL: i32 = 40;
const MAX_METAL: f64 = 400.0;
const DISPENSER_RADIUS: f64 = 64.0;

/// dispenser_touch_trigger.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct DispenserTrigger {
    pub base: TriggerBase,
}

impl Trigger for DispenserTrigger {
    fn base(&mut self) -> &mut TriggerBase {
        &mut self.base
    }
}

impl Class for DispenserTrigger {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn is_trigger_class(&self) -> bool {
        true
    }
    fn touch_disabled(&self) -> bool {
        self.base.disabled
    }
    fn touches_box(&self, world: &World, id: i32, mins: Vec3, maxs: Vec3) -> bool {
        world.box_touches_brush_entity(id, mins, maxs)
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.spawnflags |= SF_TRIGGER_ALLOW_CLIENTS;
        }
    }
    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }
    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }
    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
    }
    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
    }
    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        self.trigger_input(world, rules, id, input)
    }
}

/// mapobj_cart_dispenser: an invisible level 1 dispenser riding the cart.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct CartDispenser {
    level: usize,
    disabled: bool,
    trigger: Option<i32>,
    metal: f64,
    next_ammo: f64,
    healing: Vec<i32>,
    dispense_at: f64,
    refill_at: f64,
}

impl Default for CartDispenser {
    fn default() -> Self {
        Self {
            level: 1,
            disabled: false,
            trigger: None,
            metal: 25.0,
            next_ammo: 0.0,
            healing: Vec::new(),
            dispense_at: -1.0,
            refill_at: -1.0,
        }
    }
}

impl CartDispenser {
    fn rearm(&self, w: &mut World, id: i32) {
        let next = [self.dispense_at, self.refill_at]
            .into_iter()
            .fold(-1.0, |m: f64, at| if at >= 0.0 && (m < 0.0 || at < m) { at } else { m });
        if let Some(e) = w.entity_mut(id) {
            e.next_think = next;
        }
    }

    fn could_heal(w: &World, id: i32, player: i32) -> bool {
        let Some(p) = w.tf_player(player).filter(|_| w.is_alive(player)) else { return false };
        let team = |i| w.entity(i).map_or(0, |e| e.team);
        let mut theirs = team(player);
        if theirs != team(id) && p.cond.has(tf_cond::DISGUISED) {
            theirs = p.disguise_team;
        }
        theirs == team(id)
    }

    fn stop_healing(&mut self, w: &mut World, id: i32, player: i32) {
        let Some(i) = self.healing.iter().position(|&p| p == player) else { return };
        self.healing.remove(i);
        if let Some(p) = w.tf_player_mut(player) {
            p.remove_healer(id);
        }
    }

    fn dispense(&mut self, w: &mut World, id: i32) {
        let now = w.curtime;
        self.dispense_at = now + 0.1;
        let touching: Vec<i32> = self
            .trigger
            .and_then(|t| w.class::<DispenserTrigger>(t))
            .map(|t| t.base.touching.iter().filter_map(|&h| w.get(h)).map(|e| e.id).collect())
            .unwrap_or_default();
        let touching: Vec<i32> = touching.into_iter().filter(|&p| w.tf_player(p).is_some()).collect();
        for p in self.healing.clone().into_iter().rev() {
            if !touching.contains(&p) || !Self::could_heal(w, id, p) {
                self.stop_healing(w, id, p);
            }
        }
        let due = self.next_ammo <= now;
        let mut received = false;
        for player in touching {
            let valid = Self::could_heal(w, id, player);
            if valid && !self.healing.contains(&player) {
                self.healing.push(player);
                if let Some(p) = w.tf_player_mut(player) {
                    p.add_healer(id, HEAL_RATES[self.level], 1.0, true);
                }
            }
            if due && valid {
                let rate = AMMO_RATES[self.level];
                let metal = self.metal as i32;
                let Some(p) = w.tf_player_mut(player) else { continue };
                let mut got = 0;
                got += p.give_ammo((f64::from(p.max_ammo[TF_AMMO_PRIMARY]) * rate).trunc(), TF_AMMO_PRIMARY);
                got += p.give_ammo((f64::from(p.max_ammo[TF_AMMO_SECONDARY]) * rate).trunc(), TF_AMMO_SECONDARY);
                got += p.give_ammo(f64::from(metal.min(DROP_METAL)), TF_AMMO_METAL);
                if got > 0 {
                    sound(w, "BaseCombatCharacter.AmmoPickup", id, 0);
                    received = true;
                }
            }
        }
        if due {
            self.next_ammo = now + if received { 1.0 } else { 0.1 };
        }
    }
}

impl Class for CartDispenser {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.effects |= EF_NODRAW;
        }
    }
    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        let name = world.entity(id).map(|e| e.kv_string("touch_trigger", "").to_owned()).unwrap_or_default();
        let named = (!name.is_empty())
            .then(|| world.find_by_name(&name, None, None, None).first().copied())
            .flatten()
            .filter(|&t| world.with_volume(t, |c| c.is_trigger_class()).unwrap_or(false));
        self.trigger = named.or_else(|| {
            let origin = world.entity(id)?.origin;
            let parent = world.entity(id)?.parent;
            let r = DISPENSER_RADIUS;
            let t = world.spawn_entity(rules, "dispenser_touch_trigger", |e| {
                e.origin = origin;
                e.mins = Vec3::new(-r, -r, -r);
                e.maxs = Vec3::new(r, r, r);
            });
            if world.entity(parent).is_some() {
                world.set_parent(t, Some(parent));
            }
            Some(t)
        });
        let now = world.curtime;
        self.metal = 25.0;
        self.refill_at = now + 3.0;
        self.dispense_at = now + 0.1;
        self.next_ammo = now + 0.5;
        self.rearm(world, id);
    }
    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        let now = world.curtime + TIME_EPS;
        if self.dispense_at >= 0.0 && self.dispense_at <= now {
            if self.disabled {
                for p in self.healing.clone().into_iter().rev() {
                    self.stop_healing(world, id, p);
                }
                self.dispense_at = world.curtime + 0.1;
            } else {
                self.dispense(world, id);
            }
        }
        if self.refill_at >= 0.0 && self.refill_at <= now {
            self.refill_at = world.curtime + 6.0;
            if !self.disabled && self.metal < MAX_METAL {
                self.metal = (self.metal + MAX_METAL * 0.1 + (self.level as f64 - 1.0) * 10.0).min(MAX_METAL);
            }
        }
        self.rearm(world, id);
    }
    fn on_remove(&mut self, world: &mut World, id: i32) {
        for p in self.healing.clone().into_iter().rev() {
            self.stop_healing(world, id, p);
        }
    }
    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "setdispenserlevel" => {
                let l = atoi(input.value);
                if (1.0..=3.0).contains(&l) {
                    self.level = l as usize;
                    for &p in &self.healing {
                        if let Some(p) = world.tf_player_mut(p) {
                            p.add_healer(id, HEAL_RATES[self.level], 1.0, true);
                        }
                    }
                }
            }
            "enable" => self.disabled = false,
            "disable" => self.disabled = true,
            "firehalloweenbonus" => {
                for &p in &self.healing {
                    if let Some(p) = world.tf_player_mut(p) {
                        p.cond.add(tf_cond::CRITBOOSTED_CTF_CAPTURE, atoi(input.value), NO_ENTITY);
                    }
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

pub const FACTORIES: [(&str, Factory); 5] = [
    ("path_track", || Box::new(PathTrack)),
    ("func_tracktrain", || Box::new(TrackTrain)),
    ("team_train_watcher", || Box::new(TrainWatcher)),
    ("mapobj_cart_dispenser", || Box::<CartDispenser>::default()),
    ("dispenser_touch_trigger", || Box::<DispenserTrigger>::default()),
];
