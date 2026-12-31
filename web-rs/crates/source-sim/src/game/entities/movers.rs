//! `sim/entities/movers.ts`: the moving brushes. Doors, linear movers and rotators; the track train and its path
//! are not written (they belong to the payload objective).

use crate::Vec3;
use crate::constants::TICK_INTERVAL;
use crate::events::{SimEvent, SoundEvent};
use crate::game::damage_info::{DMG_CRUSH, DamageInfo};
use crate::game::entity::*;
use crate::game::physics::push_move;
use crate::game::rules::GameRules;
use crate::game::text::{atof, atoi};
use crate::game::v::{angle_vectors, js};
use crate::game::world::{Factory, World};
use std::any::Any;

pub const TS_AT_TOP: i32 = 0;
pub const TS_AT_BOTTOM: i32 = 1;
pub const TS_GOING_UP: i32 = 2;
pub const TS_GOING_DOWN: i32 = 3;

const SF_DOOR_START_OPEN_OBSOLETE: u32 = 1;
const SF_DOOR_ROTATE_BACKWARDS: u32 = 2;
const SF_DOOR_NONSOLID_TO_PLAYER: u32 = 4;
const SF_DOOR_PASSABLE: u32 = 8;
const SF_DOOR_ONEWAY: u32 = 16;
const SF_DOOR_NO_AUTO_RETURN: u32 = 32;
const SF_DOOR_ROTATE_ROLL: u32 = 64;
const SF_DOOR_ROTATE_PITCH: u32 = 128;
const SF_DOOR_LOCKED: u32 = 2048;
const SF_DOOR_SILENT: u32 = 4096;
const FUNC_DOOR_SPAWN_OPEN: f64 = 1.0;
const SF_MOVELINEAR_NOTSOLID: u32 = 8;
const SF_BRUSH_ROTATE_START_ON: u32 = 1;
const SF_BRUSH_ROTATE_BACKWARDS: u32 = 2;
const SF_BRUSH_ROTATE_Z_AXIS: u32 = 4;
const SF_BRUSH_ROTATE_X_AXIS: u32 = 8;
const SF_ROTATING_NOT_SOLID: u32 = 64;
const TIME_EPS: f64 = 1e-6;
const CHAN_DOOR: i32 = 6;
const CHAN_LINEAR: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
enum Movement {
    #[default]
    None,
    Linear,
    Angular,
}

/// What runs when a move is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
enum Done {
    #[default]
    Nothing,
    DoorHitTop,
    DoorGoDown,
    DoorHitBottom,
    Arrive,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DoorState {
    pub rotating: bool,
    noise_moving: String,
    noise_arrived: String,
    noise_moving_closed: String,
    noise_arrived_closed: String,
    pub locked: bool,
    force_closed: bool,
    spawn_position: f64,
    door_group: bool,
    activator: Option<Handle>,
    moving_sound: String,
    close_portals_at: Option<f64>,
    has_move_dir: bool,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct LinearState {
    start_position: f64,
    sound_start: String,
    sound_stop: String,
    current_sound: String,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RotatingState {
    max_speed: f64,
    fan_friction: f64,
    pub spin_speed: f64,
    reversed: bool,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Door(DoorState),
    Linear(LinearState),
    Rotating(RotatingState),
}

/// CBaseToggle with the pusher physics every mover shares.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Mover {
    pub kind: Kind,
    pub speed: f64,
    wait: f64,
    lip: f64,
    move_distance: f64,
    block_damage: f64,
    pub toggle_state: i32,
    move_dir: Vec3,
    position1: Vec3,
    position2: Vec3,
    angle1: Vec3,
    angle2: Vec3,
    move_ang: Vec3,
    final_dest: Vec3,
    final_angle: Vec3,
    linear_velocity: Vec3,
    angular_velocity: Vec3,
    ltime: f64,
    move_done_at: f64,
    done: Done,
    movement: Movement,
    /// When the pusher physics next runs.
    physics_at: Option<f64>,
}

fn sound(world: &mut World, name: &str, entity: i32, channel: i32) {
    world.emit_sound(SoundEvent { name: name.into(), entity, channel, ..SoundEvent::default() });
}

fn stop_sound(world: &mut World, name: &str, entity: i32, channel: i32) {
    if world.options.is_server {
        world.events.push(SimEvent::Sound(SoundEvent {
            name: name.into(),
            entity,
            channel,
            stop: true,
            ..SoundEvent::default()
        }));
    }
}

fn flag(world: &World, id: i32, f: u32) -> bool {
    world.entity(id).is_some_and(|e| e.has_spawn_flags(f))
}

fn me(world: &World, id: i32) -> Option<Handle> {
    world.entity(id).map(EntityCore::handle)
}

fn angle_mod(a: f64) -> f64 {
    let r = a % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

fn not_solid(world: &mut World, id: i32) {
    if let Some(e) = world.entity_mut(id) {
        e.solid_flags |= FSOLID_NOT_SOLID;
    }
    world.set_brush_solid(id, false);
}

fn crush(world: &mut World, rules: &mut GameRules, mover: i32, other: i32, damage: f64) {
    let Some(position) = world.entity(other).map(|e| e.origin) else { return };
    let info = DamageInfo {
        attacker: mover,
        inflictor: mover,
        damage,
        base_damage: damage,
        damage_type: DMG_CRUSH,
        kill_icon: "crush".into(),
        position,
        ..DamageInfo::default()
    };
    world.apply_damage(rules, other, &info);
}

/// The other doors of the same name.
fn door_group_of(world: &World, id: i32) -> Vec<i32> {
    let Some(name) = world.entity(id).map(|e| e.targetname().to_owned()).filter(|n| !n.is_empty()) else {
        return Vec::new();
    };
    world
        .find_by_name(&name, None, None, None)
        .into_iter()
        .filter(|&d| d != id && world.class::<Mover>(d).is_some_and(|m| matches!(m.kind, Kind::Door(_))))
        .collect()
}

impl Mover {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            speed: 0.0,
            wait: 0.0,
            lip: 0.0,
            move_distance: 0.0,
            block_damage: 0.0,
            toggle_state: TS_AT_BOTTOM,
            move_dir: Vec3::ZERO,
            position1: Vec3::ZERO,
            position2: Vec3::ZERO,
            angle1: Vec3::ZERO,
            angle2: Vec3::ZERO,
            move_ang: Vec3::ZERO,
            final_dest: Vec3::ZERO,
            final_angle: Vec3::ZERO,
            linear_velocity: Vec3::ZERO,
            angular_velocity: Vec3::ZERO,
            ltime: 0.0,
            move_done_at: -1.0,
            done: Done::Nothing,
            movement: Movement::None,
            physics_at: None,
        }
    }

    fn door(rotating: bool) -> Self {
        Self::new(Kind::Door(DoorState { rotating, door_group: true, ..DoorState::default() }))
    }

    fn door_state(&mut self) -> Option<&mut DoorState> {
        match &mut self.kind {
            Kind::Door(d) => Some(d),
            _ => None,
        }
    }

    fn is_rotating_door(&self) -> bool {
        matches!(&self.kind, Kind::Door(d) if d.rotating)
    }

    fn rearm(&self, world: &mut World, id: i32) {
        let close = match &self.kind {
            Kind::Door(d) => d.close_portals_at,
            _ => None,
        };
        let next = [self.physics_at, close].into_iter().flatten().fold(
            -1.0,
            |m: f64, at| {
                if m < 0.0 || at < m { at } else { m }
            },
        );
        if let Some(e) = world.entity_mut(id) {
            e.next_think = next;
        }
    }

    fn set_move_done_time(&mut self, world: &mut World, id: i32, delay: f64) {
        self.move_done_at = if delay < 0.0 { -1.0 } else { self.ltime + delay };
        self.wake(world, id);
    }

    fn wake(&mut self, world: &mut World, id: i32) {
        if self.physics_at.is_none() {
            self.physics_at = Some(world.curtime);
            self.rearm(world, id);
        }
    }

    fn is_moving(&self) -> bool {
        self.linear_velocity != Vec3::ZERO || self.angular_velocity != Vec3::ZERO
    }

    fn linear_move(&mut self, world: &mut World, id: i32, dest: Vec3, speed: f64) {
        self.final_dest = dest;
        self.movement = Movement::Linear;
        let Some(o) = world.entity(id).map(|e| e.origin) else { return };
        if dest == o {
            self.move_done(world, id);
            return;
        }
        let d = dest - o;
        let travel = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() / speed;
        self.set_move_done_time(world, id, travel);
        self.linear_velocity = Vec3::new(d.x / travel, d.y / travel, d.z / travel);
    }

    fn angular_move(&mut self, world: &mut World, id: i32, dest: Vec3, speed: f64) {
        self.final_angle = dest;
        self.movement = Movement::Angular;
        let Some(a) = world.entity(id).map(|e| e.angles) else { return };
        if dest == a {
            self.move_done(world, id);
            return;
        }
        let d = dest - a;
        let mut travel = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() / speed;
        if travel < 0.01 {
            travel = 0.01;
        }
        self.set_move_done_time(world, id, travel);
        self.angular_velocity = Vec3::new(d.x / travel, d.y / travel, d.z / travel);
    }

    fn move_done(&mut self, world: &mut World, id: i32) {
        match self.movement {
            Movement::Linear => {
                if let Some(e) = world.entity_mut(id) {
                    e.origin = self.final_dest;
                }
                self.linear_velocity = Vec3::ZERO;
                self.move_done_at = -1.0;
                world.sync_brush_model(id);
            }
            Movement::Angular => {
                if let Some(e) = world.entity_mut(id) {
                    e.angles = self.final_angle;
                }
                self.angular_velocity = Vec3::ZERO;
                self.move_done_at = -1.0;
                world.sync_brush_model(id);
            }
            Movement::None => {}
        }
        self.movement = Movement::None;
        match self.done {
            Done::Nothing => {}
            Done::DoorHitTop => self.door_hit_top(world, id),
            Done::DoorGoDown => self.door_go_down(world, id),
            Done::DoorHitBottom => self.door_hit_bottom(world, id),
            Done::Arrive => self.arrived(world, id),
        }
    }

    fn physics(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let dt = TICK_INTERVAL;
        if let Kind::Rotating(_) = self.kind
            && world.entity(id).is_some_and(|e| e.solid_flags & FSOLID_NOT_SOLID != 0)
        {
            let a = self.angular_velocity;
            if let Some(e) = world.entity_mut(id) {
                e.angles = Vec3::new(
                    angle_mod(e.angles.x + a.x * dt),
                    angle_mod(e.angles.y + a.y * dt),
                    angle_mod(e.angles.z + a.z * dt),
                );
            }
            world.sync_brush_model(id);
            if self.is_moving() {
                self.physics_at = Some(world.curtime);
            }
            return;
        }
        let mut movetime = dt;
        if self.move_done_at >= 0.0 {
            let left = self.move_done_at - self.ltime;
            if left < dt {
                movetime = if left > 0.0 { left } else { 0.0 };
            }
        }
        if movetime > 0.0 {
            if self.is_moving() {
                let Some((o, a)) = world.entity(id).map(|e| (e.origin, e.angles)) else { return };
                let origin = o + self.linear_velocity * movetime;
                let angles = a + self.angular_velocity * movetime;
                match push_move(world, id, origin, angles, false) {
                    Ok(()) => self.ltime += movetime,
                    Err(blocker) => self.blocked(world, rules, id, blocker),
                }
            } else {
                self.ltime += movetime;
            }
        }
        if self.move_done_at >= 0.0 && self.ltime >= self.move_done_at - 1e-9 {
            self.move_done_at = -1.0;
            self.move_done(world, id);
        }
        if world.entity(id).is_none() {
            return;
        }
        if self.is_moving() || self.move_done_at >= 0.0 {
            self.physics_at = Some(world.curtime);
        }
    }

    fn travel_along(&self, world: &World, id: i32) -> f64 {
        let Some(e) = world.entity(id) else { return 0.0 };
        let s = e.maxs - e.mins;
        let d = self.move_dir;
        (d.x * (s.x - 2.0)).abs() + (d.y * (s.y - 2.0)).abs() + (d.z * (s.z - 2.0)).abs()
    }

    // ── Doors ────────────────────────────────────────────────────────────

    fn update_area_portals(&mut self, world: &mut World, id: i32, is_open: bool) {
        let rotating = self.is_rotating_door();
        if let Some(d) = self.door_state() {
            d.close_portals_at = None;
        }
        self.rearm(world, id);
        let open = is_open ^ (rotating && flag(world, id, SF_DOOR_START_OPEN_OBSOLETE));
        let Some(name) = world.entity(id).map(|e| e.targetname_lower().to_owned()).filter(|n| !n.is_empty()) else {
            return;
        };
        for p in world.ids() {
            if let Some(c) = world.class_mut::<super::AreaPortal>(p)
                && c.target == name
            {
                c.open = open;
            }
        }
    }

    fn start_moving_sound(&mut self, world: &mut World, id: i32) {
        if flag(world, id, SF_DOOR_SILENT) {
            return;
        }
        let closing = self.toggle_state == TS_GOING_DOWN || self.toggle_state == TS_AT_BOTTOM;
        let Some(d) = self.door_state() else { return };
        d.moving_sound = if d.noise_moving_closed.is_empty() || closing {
            d.noise_moving.clone()
        } else {
            d.noise_moving_closed.clone()
        };
        if !d.moving_sound.is_empty() {
            let name = d.moving_sound.clone();
            sound(world, &name, id, CHAN_DOOR);
        }
    }

    fn stop_moving_sound(&mut self, world: &mut World, id: i32) {
        if let Some(d) = self.door_state()
            && !d.moving_sound.is_empty()
        {
            let name = std::mem::take(&mut d.moving_sound);
            stop_sound(world, &name, id, CHAN_DOOR);
        }
    }

    fn starts_moving(&mut self, world: &mut World, id: i32) {
        if !flag(world, id, SF_DOOR_SILENT) && self.toggle_state != TS_GOING_UP && self.toggle_state != TS_GOING_DOWN {
            self.start_moving_sound(world, id);
        }
    }

    pub fn door_go_up(&mut self, world: &mut World, id: i32) {
        self.update_area_portals(world, id, true);
        self.starts_moving(world, id);
        self.toggle_state = TS_GOING_UP;
        self.done = Done::DoorHitTop;
        if self.is_rotating_door() {
            let mut sign = 1.0;
            let activator = match &self.kind {
                Kind::Door(d) => d.activator,
                _ => None,
            };
            if let Some(at) = activator.and_then(|h| world.get(h)).map(|a| a.origin)
                && !flag(world, id, SF_DOOR_ONEWAY)
                && self.move_ang.y != 0.0
                && let Some(e) = world.entity(id)
            {
                let lo = e.origin + e.mins;
                let hi = e.origin + e.maxs;
                let nx = js::min(js::max(at.x, lo.x), hi.x);
                let ny = js::min(js::max(at.y, lo.y), hi.y);
                let (ax, ay) = (nx - at.x, ny - at.y);
                let (ox, oy) = (e.origin.x - at.x, e.origin.y - at.y);
                if ox * ay - oy * ax > 0.0 {
                    sign = -1.0;
                }
            }
            let dest = self.angle2 * sign;
            self.angular_move(world, id, dest, self.speed);
        } else {
            self.linear_move(world, id, self.position2, self.speed);
        }
        let h = me(world, id);
        world.fire_output(id, "OnOpen", h, "", 0.0);
    }

    fn door_hit_top(&mut self, world: &mut World, id: i32) {
        if !flag(world, id, SF_DOOR_SILENT) {
            self.stop_moving_sound(world, id);
            if let Some(d) = self.door_state()
                && !d.noise_arrived.is_empty()
            {
                let name = d.noise_arrived.clone();
                sound(world, &name, id, CHAN_DOOR);
            }
        }
        self.toggle_state = TS_AT_TOP;
        if !flag(world, id, SF_DOOR_NO_AUTO_RETURN) {
            if self.wait != -1.0 {
                self.done = Done::DoorGoDown;
                self.set_move_done_time(world, id, self.wait);
            } else {
                self.done = Done::Nothing;
            }
        }
        let out = if flag(world, id, SF_DOOR_START_OPEN_OBSOLETE) { "OnFullyClosed" } else { "OnFullyOpen" };
        let h = me(world, id);
        world.fire_output(id, out, h, "", 0.0);
    }

    pub fn door_go_down(&mut self, world: &mut World, id: i32) {
        self.starts_moving(world, id);
        self.toggle_state = TS_GOING_DOWN;
        self.done = Done::DoorHitBottom;
        if self.is_rotating_door() {
            self.angular_move(world, id, self.angle1, self.speed);
        } else {
            self.linear_move(world, id, self.position1, self.speed);
        }
        let h = me(world, id);
        world.fire_output(id, "OnClose", h, "", 0.0);
    }

    fn door_hit_bottom(&mut self, world: &mut World, id: i32) {
        if !flag(world, id, SF_DOOR_SILENT) {
            self.stop_moving_sound(world, id);
            if let Some(d) = self.door_state() {
                let name = if d.noise_arrived_closed.is_empty() {
                    d.noise_arrived.clone()
                } else {
                    d.noise_arrived_closed.clone()
                };
                if !name.is_empty() {
                    sound(world, &name, id, CHAN_DOOR);
                }
            }
        }
        self.toggle_state = TS_AT_BOTTOM;
        self.done = Done::Nothing;
        let out = if flag(world, id, SF_DOOR_START_OPEN_OBSOLETE) { "OnFullyOpen" } else { "OnFullyClosed" };
        let activator = self.door_state().and_then(|d| d.activator).filter(|&h| world.get(h).is_some());
        world.fire_output(id, out, activator, "", 0.0);
        let at = world.curtime + 0.5;
        if let Some(d) = self.door_state() {
            d.close_portals_at = Some(at);
        }
        self.rearm(world, id);
    }

    fn set_toggle_state(&mut self, world: &mut World, id: i32, state: i32) {
        let top = state == TS_AT_TOP;
        let rotating = self.is_rotating_door();
        if let Some(e) = world.entity_mut(id) {
            if rotating {
                e.angles = if top { self.angle2 } else { self.angle1 };
            } else {
                e.origin = if top { self.position2 } else { self.position1 };
            }
        }
        world.sync_brush_model(id);
    }

    fn blocked(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        match &self.kind {
            Kind::Linear(_) => {
                if self.block_damage != 0.0 && world.entity(other).is_some_and(|e| e.take_damage != DAMAGE_EVENTS_ONLY)
                {
                    crush(world, rules, id, other, self.block_damage);
                }
                return;
            }
            Kind::Rotating(_) => return,
            Kind::Door(_) => {}
        }
        let force_closed = self.door_state().is_some_and(|d| d.force_closed);
        if self.block_damage != 0.0 {
            crush(world, rules, id, other, self.block_damage);
        } else if !world.is_player(other) {
            return;
        }
        if force_closed {
            return;
        }
        let h = world.entity(other).map(EntityCore::handle);
        if self.wait >= 0.0 {
            if self.toggle_state == TS_GOING_DOWN {
                world.fire_output(id, "OnBlockedClosing", h, "", 0.0);
                self.door_go_up(world, id);
            } else {
                world.fire_output(id, "OnBlockedOpening", h, "", 0.0);
                self.door_go_down(world, id);
            }
        }
        let grouped = self.door_state().is_some_and(|d| d.door_group);
        for d in door_group_of(world, id) {
            let origin = world.entity(id).map(|e| e.origin);
            world.with_class::<Mover, _>(d, |m, w| {
                if m.wait < 0.0 {
                    return;
                }
                if grouped && !m.is_rotating_door() {
                    if let (Some(e), Some(o)) = (w.entity_mut(d), origin) {
                        e.origin = o;
                    }
                    m.linear_velocity = Vec3::ZERO;
                    w.sync_brush_model(d);
                }
                if m.toggle_state == TS_GOING_DOWN {
                    m.door_go_up(w, d);
                } else {
                    m.door_go_down(w, d);
                }
            });
        }
    }

    // ── Linear ───────────────────────────────────────────────────────────

    fn linear_state(&mut self) -> Option<&mut LinearState> {
        match &mut self.kind {
            Kind::Linear(l) => Some(l),
            _ => None,
        }
    }

    fn move_to(&mut self, world: &mut World, id: i32, pos: Vec3, speed: f64) {
        if speed == 0.0 {
            return;
        }
        if let Some(l) = self.linear_state()
            && !l.sound_start.is_empty()
        {
            if l.current_sound == l.sound_start {
                let name = l.sound_stop.clone();
                stop_sound(world, &name, id, CHAN_LINEAR);
            } else {
                l.current_sound = l.sound_start.clone();
                let name = l.sound_start.clone();
                sound(world, &name, id, CHAN_LINEAR);
            }
        }
        self.done = Done::Arrive;
        self.linear_move(world, id, pos, speed);
    }

    fn arrived(&mut self, world: &mut World, id: i32) {
        if let Some(l) = self.linear_state() {
            if !l.sound_start.is_empty() && l.current_sound == l.sound_start {
                let name = l.sound_start.clone();
                stop_sound(world, &name, id, CHAN_LINEAR);
            }
            if !l.sound_stop.is_empty() && l.current_sound != l.sound_stop {
                l.current_sound = l.sound_stop.clone();
                let name = l.sound_stop.clone();
                sound(world, &name, id, CHAN_LINEAR);
            }
        }
        let Some(o) = world.entity(id).map(|e| e.origin) else { return };
        let h = me(world, id);
        if o == self.position2 {
            world.fire_output(id, "OnFullyOpen", h, "", 0.0);
        } else if o == self.position1 {
            world.fire_output(id, "OnFullyClosed", h, "", 0.0);
        }
    }

    // ── Rotating ─────────────────────────────────────────────────────────

    fn set_spin_speed(&mut self, world: &mut World, id: i32, speed: f64) {
        let Kind::Rotating(r) = &mut self.kind else { return };
        r.spin_speed = if r.reversed { -speed } else { speed };
        let spin = r.spin_speed;
        self.angular_velocity = self.move_ang * spin;
        if spin != 0.0 {
            self.wake(world, id);
        }
    }

    // ── Inputs ───────────────────────────────────────────────────────────

    fn door_input(&mut self, world: &mut World, id: i32, input: Input) -> bool {
        let activator = input.activator;
        let locked = self.door_state().is_some_and(|d| d.locked);
        match input.name {
            "open" => {
                if self.toggle_state != TS_AT_TOP && self.toggle_state != TS_GOING_UP && !locked {
                    if let Some(d) = self.door_state() {
                        d.activator = activator;
                    }
                    self.door_go_up(world, id);
                }
            }
            "close" => {
                if self.toggle_state != TS_AT_BOTTOM {
                    if let Some(d) = self.door_state() {
                        d.activator = activator;
                    }
                    self.door_go_down(world, id);
                }
            }
            "toggle" => {
                if !locked {
                    if let Some(d) = self.door_state() {
                        d.activator = activator;
                    }
                    if self.toggle_state == TS_AT_BOTTOM {
                        self.door_go_up(world, id);
                    } else if self.toggle_state == TS_AT_TOP {
                        self.door_go_down(world, id);
                    }
                }
            }
            "lock" | "unlock" => {
                if let Some(d) = self.door_state() {
                    d.locked = input.name == "lock";
                }
            }
            "setspeed" => self.speed = atof(input.value),
            "settogglestate" => self.set_toggle_state(world, id, atoi(input.value) as i32),
            _ => return false,
        }
        true
    }

    fn linear_input(&mut self, world: &mut World, id: i32, input: Input) -> bool {
        match input.name {
            "open" | "close" => {
                let to = if input.name == "open" { self.position2 } else { self.position1 };
                if world.entity(id).is_some_and(|e| e.origin != to) {
                    self.move_to(world, id, to, self.speed);
                }
            }
            "setposition" => {
                let fraction = atof(input.value);
                let t = self.position1 + (self.position2 - self.position1) * fraction;
                if let Some(o) = world.entity(id).map(|e| e.origin) {
                    let d = t - o;
                    if (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() > 0.001 {
                        self.move_to(world, id, t, self.speed);
                    }
                }
            }
            "setspeed" => {
                self.speed = atof(input.value);
                if let Some(o) = world.entity(id).map(|e| e.origin) {
                    let d = self.final_dest - o;
                    if d.x * d.x + d.y * d.y + d.z * d.z > 1e-12 {
                        self.linear_move(world, id, self.final_dest, self.speed);
                    }
                }
            }
            _ => return false,
        }
        true
    }

    fn rotating_input(&mut self, world: &mut World, id: i32, input: Input) -> bool {
        let Kind::Rotating(r) = &mut self.kind else { return false };
        let (max, spin) = (r.max_speed, r.spin_speed);
        match input.name {
            "start" => self.set_spin_speed(world, id, max),
            "stop" => self.set_spin_speed(world, id, 0.0),
            "toggle" => self.set_spin_speed(world, id, if spin != 0.0 { 0.0 } else { max }),
            "setspeed" => self.set_spin_speed(world, id, js::max(0.0, js::min(1.0, atof(input.value))) * max),
            "reverse" => {
                r.reversed = !r.reversed;
                self.set_spin_speed(world, id, spin.abs());
            }
            "startforward" | "startbackward" => {
                r.reversed = input.name == "startbackward";
                self.set_spin_speed(world, id, max);
            }
            _ => return false,
        }
        true
    }

    // ── Spawn ────────────────────────────────────────────────────────────

    fn spawn_door(&mut self, world: &mut World, id: i32) {
        let rotating = self.is_rotating_door();
        let has_move_dir = self.door_state().is_some_and(|d| d.has_move_dir);
        if !rotating && let Some(e) = world.entity_mut(id) {
            if !has_move_dir {
                self.move_dir = e.angles;
            }
            e.angles = Vec3::ZERO;
        }
        self.move_dir = angle_vectors(self.move_dir).0;
        self.position1 = world.entity(id).map_or(Vec3::ZERO, |e| e.origin);
        let travel = self.travel_along(world, id) - self.lip;
        self.position2 = self.position1 + self.move_dir * travel;
        let spawn_position = self.door_state().map_or(0.0, |d| d.spawn_position);
        if !rotating {
            if spawn_position == FUNC_DOOR_SPAWN_OPEN || flag(world, id, SF_DOOR_START_OPEN_OBSOLETE) {
                if let Some(e) = world.entity_mut(id) {
                    e.origin = self.position2;
                }
                self.toggle_state = TS_AT_TOP;
            } else {
                self.toggle_state = TS_AT_BOTTOM;
            }
        }
        if self.speed == 0.0 {
            self.speed = 100.0;
        }
        if flag(world, id, SF_DOOR_PASSABLE) {
            not_solid(world, id);
        }
        let ignore_debris = world.entity(id).is_some_and(|e| e.kv_bool("ignoredebris", false));
        let passable = flag(world, id, SF_DOOR_NONSOLID_TO_PLAYER);
        let locked = flag(world, id, SF_DOOR_LOCKED);
        if let Some(e) = world.entity_mut(id) {
            if passable {
                e.collision_group = collision_group::PASSABLE_DOOR;
            } else if ignore_debris {
                e.collision_group = collision_group::INTERACTIVE;
            }
        }
        if let Some(d) = self.door_state() {
            d.locked |= locked;
            let pick = |name: &mut String, rotating_name: &str, plain: &str| {
                if name.is_empty() {
                    *name = if rotating { rotating_name } else { plain }.to_owned();
                }
            };
            pick(&mut d.noise_moving, "RotDoorSound.DefaultMove", "DoorSound.DefaultMove");
            pick(&mut d.noise_arrived, "RotDoorSound.DefaultArrive", "DoorSound.DefaultArrive");
        }
        world.sync_brush_model(id);
        if rotating {
            self.spawn_rotating_door(world, id, spawn_position);
        }
    }

    fn spawn_rotating_door(&mut self, world: &mut World, id: i32, spawn_position: f64) {
        self.move_ang = if flag(world, id, SF_DOOR_ROTATE_ROLL) {
            Vec3::new(0.0, 0.0, 1.0)
        } else if flag(world, id, SF_DOOR_ROTATE_PITCH) {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        if flag(world, id, SF_DOOR_ROTATE_BACKWARDS) {
            self.move_ang = self.move_ang * -1.0;
        }
        self.angle1 = world.entity(id).map_or(Vec3::ZERO, |e| e.angles);
        self.angle2 = self.angle1 + self.move_ang * self.move_distance;
        let at = if flag(world, id, SF_DOOR_START_OPEN_OBSOLETE) {
            std::mem::swap(&mut self.angle1, &mut self.angle2);
            self.move_ang = self.move_ang * -1.0;
            self.toggle_state = TS_AT_BOTTOM;
            Some(self.angle1)
        } else if spawn_position == FUNC_DOOR_SPAWN_OPEN {
            self.toggle_state = TS_AT_TOP;
            Some(self.angle2)
        } else {
            self.toggle_state = TS_AT_BOTTOM;
            None
        };
        if let (Some(a), Some(e)) = (at, world.entity_mut(id)) {
            e.angles = a;
        }
        world.sync_brush_model(id);
    }

    fn spawn_linear(&mut self, world: &mut World, id: i32) {
        self.move_dir = angle_vectors(self.move_dir).0;
        if let Some(e) = world.entity_mut(id) {
            e.angles = Vec3::ZERO;
        }
        if self.speed <= 0.0 {
            self.speed = 100.0;
        }
        if self.move_distance <= 0.0 {
            self.move_distance = self.travel_along(world, id) - self.lip;
        }
        let d = self.move_distance;
        let origin = world.entity(id).map_or(Vec3::ZERO, |e| e.origin);
        let start = self.linear_state().map_or(0.0, |l| l.start_position);
        self.position1 = Vec3::new(
            origin.x - self.move_dir.x * d * start,
            origin.y - self.move_dir.y * d * start,
            origin.z - self.move_dir.z * d * start,
        );
        self.position2 = self.position1 + self.move_dir * d;
        self.final_dest = origin;
        if flag(world, id, SF_MOVELINEAR_NOTSOLID) {
            not_solid(world, id);
        }
        world.sync_brush_model(id);
    }

    fn spawn_rotating(&mut self, world: &mut World, id: i32) {
        let Kind::Rotating(r) = &mut self.kind else { return };
        if r.fan_friction == 0.0 {
            r.fan_friction = 1.0;
        }
        let max = r.max_speed;
        self.move_ang = if flag(world, id, SF_BRUSH_ROTATE_Z_AXIS) {
            Vec3::new(0.0, 0.0, 1.0)
        } else if flag(world, id, SF_BRUSH_ROTATE_X_AXIS) {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        if flag(world, id, SF_BRUSH_ROTATE_BACKWARDS) {
            self.move_ang = self.move_ang * -1.0;
        }
        if flag(world, id, SF_ROTATING_NOT_SOLID) {
            not_solid(world, id);
        }
        world.sync_brush_model(id);
        if flag(world, id, SF_BRUSH_ROTATE_START_ON) {
            self.set_spin_speed(world, id, max);
        }
    }
}

/// `Number()` of each of three words, 0 where there is none.
fn parse_move_dir(value: &str) -> Vec3 {
    let mut p = value.split_whitespace().map(|n| {
        let v = source_formats::keyvalues::js_number(n);
        if v.is_nan() { 0.0 } else { v }
    });
    let mut next = || p.next().unwrap_or(0.0);
    Vec3::new(next(), next(), next())
}

impl Class for Mover {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    // `clone_into` as the value of an arm: only whether a key was one of the kind's matters.
    #[allow(clippy::unit_arg)]
    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "speed" => self.speed = atof(value),
            "wait" => self.wait = atof(value),
            "lip" => self.lip = atof(value),
            "distance" => self.move_distance = atof(value),
            "dmg" => self.block_damage = atof(value),
            "movedir" => {
                self.move_dir = parse_move_dir(value);
                if let Some(d) = self.door_state() {
                    d.has_move_dir = true;
                }
            }
            _ => {
                let mine = match &mut self.kind {
                    Kind::Door(d) => match key {
                        "noise1" => Some(value.clone_into(&mut d.noise_moving)),
                        "noise2" => Some(value.clone_into(&mut d.noise_arrived)),
                        "startclosesound" => Some(value.clone_into(&mut d.noise_moving_closed)),
                        "closesound" => Some(value.clone_into(&mut d.noise_arrived_closed)),
                        "spawnpos" => Some(d.spawn_position = atoi(value)),
                        "forceclosed" => Some(d.force_closed = atoi(value) != 0.0),
                        _ => None,
                    },
                    Kind::Linear(l) => match key {
                        "startposition" => Some(l.start_position = atof(value)),
                        "movedistance" => Some(self.move_distance = atof(value)),
                        "blockdamage" => Some(self.block_damage = atof(value)),
                        "startsound" => Some(value.clone_into(&mut l.sound_start)),
                        "stopsound" => Some(value.clone_into(&mut l.sound_stop)),
                        _ => None,
                    },
                    Kind::Rotating(r) => match key {
                        "maxspeed" => Some(r.max_speed = atof(value).abs()),
                        "fanfriction" => Some(r.fan_friction = atof(value)),
                        _ => None,
                    },
                };
                return mine.is_some() || base_key_value(core, key, value);
            }
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.move_type = MOVETYPE_PUSH;
            e.solid = SOLID_BSP;
        }
        match self.kind {
            Kind::Door(_) => self.spawn_door(world, id),
            Kind::Linear(_) => self.spawn_linear(world, id),
            Kind::Rotating(_) => self.spawn_rotating(world, id),
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if !matches!(self.kind, Kind::Door(_)) {
            return;
        }
        let mut grouped = true;
        for d in door_group_of(world, id) {
            let (Some(m), Some(theirs), Some(mine)) = (world.class::<Mover>(d), world.entity(d), world.entity(id))
            else {
                continue;
            };
            if m.move_dir != self.move_dir {
                continue;
            }
            let misaligned =
                if m.is_rotating_door() { theirs.angles != mine.angles } else { theirs.origin != mine.origin };
            grouped &= !misaligned;
        }
        if let Some(d) = self.door_state() {
            d.door_group = grouped;
        }
        if self.toggle_state == TS_AT_TOP {
            self.update_area_portals(world, id, true);
        } else if self.toggle_state == TS_AT_BOTTOM {
            self.update_area_portals(world, id, false);
        }
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime + TIME_EPS;
        if self.physics_at.is_some_and(|at| at <= now) {
            self.physics_at = None;
            self.physics(world, rules, id);
            if world.entity(id).is_none() {
                return;
            }
        }
        let close = matches!(&self.kind, Kind::Door(d) if d.close_portals_at.is_some_and(|at| at <= now));
        if close {
            self.update_area_portals(world, id, false);
        }
        self.rearm(world, id);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let handled = match self.kind {
            Kind::Door(_) => self.door_input(world, id, input),
            Kind::Linear(_) => self.linear_input(world, id, input),
            Kind::Rotating(_) => self.rotating_input(world, id, input),
        };
        handled || world.base_accept_input(rules, id, input)
    }
}

pub const FACTORIES: [(&str, Factory); 6] = [
    ("func_door", || Box::new(Mover::door(false))),
    ("func_water", || Box::new(Mover::door(false))),
    ("func_door_rotating", || Box::new(Mover::door(true))),
    ("func_movelinear", || Box::new(Mover::new(Kind::Linear(LinearState::default())))),
    ("momentary_door", || Box::new(Mover::new(Kind::Linear(LinearState::default())))),
    ("func_rotating", || Box::new(Mover::new(Kind::Rotating(RotatingState::default())))),
];
