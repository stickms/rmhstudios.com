//! `player/sp-player.ts`: the player (CBasePlayer and CHL2_Player; Portal's from its public behaviour). It moves
//! by the shared movement with this game's numbers, has health, armor and suit power, uses, carries, climbs
//! and pushes, and dies back to the last checkpoint.
//!
//! What the TypeScript's class shares with every entity (health, bounds, angles) is on the entity; the rest is
//! [`SpPlayer`]. The methods are the world's: they reach the player through it, and nothing stays borrowed.

use crate::constants::*;
use crate::entities::base::{Ent, Kind};
use crate::entities::brush::{self, BrushClass, Ladder};
use crate::math::{Quat, hypot3, quat_from_angles, quat_mul};
use crate::physics::{ALL_GROUPS, BodyId, phys_group};
use crate::world::SpWorld;
use crate::world::events::{SoundEvent, SpEvent};
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{DAMAGE_YES, collision_group};
use source_sim::game::movement::{MoveHost, MoveParams, MoveState, SurfaceProps, player_move};
use source_sim::types::{NO_ENTITY, TraceResult, UserCmd, WORLD_ENTITY};

pub const IN_WALK: u32 = 1 << 18;
pub const IN_ZOOM: u32 = 1 << 19;
/// Impulse 100 switches the flashlight.
pub const IMPULSE_FLASHLIGHT: i32 = 100;
/// Seconds dead before the checkpoint loads.
const DEATH_RELOAD_DELAY: f64 = 3.0;

/// One tick of input and CUserCmd::impulse.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpUserCmd {
    pub cmd: UserCmd,
    pub impulse: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Portalgun {
    pub can_fire1: bool,
    pub can_fire2: bool,
    pub next_fire: f64,
}

#[derive(Clone, Debug)]
pub struct SpPlayer {
    pub mv: MoveState,
    pub params: MoveParams,
    pub eye_angles: Vec3,
    pub armor: f64,
    pub has_suit: bool,
    pub suit_power: f64,
    suit_recharge_at: f64,
    pub sprinting: bool,
    pub flashlight: bool,
    pub dead: bool,
    death_time: f64,
    /// The console's `buddha`: damage lands and never kills.
    pub buddha: bool,
    pub buttons: u32,
    pub old_buttons: u32,
    /// What +use carries.
    pub held: Option<Ent>,
    held_error: f64,
    /// How far in front of the eyes it is kept.
    hold_distance: f64,
    hold_rotation: Quat,
    /// The kinematic boxes that stand in for the hull, standing and ducked.
    pub(crate) phys: Option<BodyId>,
    pub(crate) duck_phys: Option<BodyId>,
    pub portalgun: Option<Portalgun>,
    last_cmd: SpUserCmd,
    /// How many hold the player still (a view control).
    pub frozen_by: i32,
    /// Portal's long-fall boots.
    no_fall_damage: bool,
    /// The func_useableladder being climbed.
    pub ladder: Option<Ent>,
    /// 0 to 1 of it.
    ladder_t: f64,
}

impl SpPlayer {
    pub(crate) fn new(game: SpGame) -> Self {
        let (params, max_speed) = match game {
            SpGame::Hl2 => (HL2_MOVE_PARAMS, HL2_NORM_SPEED),
            SpGame::Portal => (PORTAL_MOVE_PARAMS, PORTAL_NORM_SPEED),
        };
        let mut mv = MoveState::new(0, 0);
        mv.view_offset_z = HL2_VIEW_Z;
        mv.max_speed = max_speed;
        SpPlayer {
            mv,
            params,
            eye_angles: Vec3::ZERO,
            armor: 0.0,
            has_suit: false,
            suit_power: 100.0,
            suit_recharge_at: 0.0,
            sprinting: false,
            flashlight: false,
            dead: false,
            death_time: 0.0,
            buddha: false,
            buttons: 0,
            old_buttons: 0,
            held: None,
            held_error: 0.0,
            hold_distance: 0.0,
            hold_rotation: Quat::IDENTITY,
            phys: None,
            duck_phys: None,
            portalgun: None,
            last_cmd: SpUserCmd::default(),
            frozen_by: 0,
            no_fall_damage: game == SpGame::Portal,
            ladder: None,
            ladder_t: 0.0,
        }
    }

    pub fn is_solid(&self) -> bool {
        !self.dead && self.mv.move_type != MOVETYPE_NOCLIP
    }

    /// How far in front of the eyes what is held is kept.
    pub fn hold_distance(&self) -> f64 {
        self.hold_distance
    }

    pub fn on_ground(&self) -> bool {
        self.mv.flags & FL_ONGROUND != 0
    }
}

fn sound(name: &str, e: Ent) -> SoundEvent {
    SoundEvent { name: name.into(), entity: Some(e.id), ..SoundEvent::default() }
}

/// The world as the player's movement sees it, with the portals' holes cut.
struct Mover<'a>(&'a mut SpWorld);

impl Mover<'_> {
    /// Movement holds the state; what an event sets off reads and changes it through the player.
    fn with(&mut self, state: &mut MoveState, f: impl FnOnce(&mut SpWorld)) {
        std::mem::swap(&mut self.0.p_mut().mv, state);
        f(self.0);
        std::mem::swap(&mut self.0.p_mut().mv, state);
    }
}

impl MoveHost for Mover<'_> {
    fn world(&self) -> &dyn CollisionWorld {
        self.0
    }
    fn filter(&self, entity: i32, _mask: u32) -> bool {
        self.0.player_hits(entity)
    }
    fn curtime(&self) -> f64 {
        self.0.curtime
    }
    fn params(&self) -> MoveParams {
        self.0.p().params
    }
    fn sprinting(&self) -> bool {
        self.0.p().sprinting
    }
    fn entity_index(&self) -> i64 {
        i64::from(PLAYER_ENTITY_ID)
    }
    fn is_player(&self, entity: i32) -> bool {
        entity == PLAYER_ENTITY_ID
    }
    fn entity_velocity(&self, entity: i32) -> Vec3 {
        self.0.entity_velocity(entity)
    }
    fn surface_props(&self, name: &str) -> SurfaceProps {
        self.0.surface_of(name).movement
    }
    fn on_fall_damage(&mut self, state: &mut MoveState, speed: f64) {
        self.with(state, |w| w.fall_damage(speed));
    }
    fn on_jump(&mut self, state: &mut MoveState, _air_dash: bool) {
        self.with(state, |w| w.emit_sound(sound("HL2Player.Jump", w.player)));
    }
    fn on_footstep(&mut self, state: &mut MoveState, surface: &str, volume: f64) {
        let step = self.0.surface_of(surface).step_left.clone();
        let name = if step.is_empty() { "Default.StepLeft" } else { &step };
        self.with(state, |w| w.emit_sound(SoundEvent { volume: Some(volume), ..sound(name, w.player) }));
    }
}

impl SpWorld {
    /// The player's own state.
    pub fn p(&self) -> &SpPlayer {
        match &self[self.player].kind {
            Kind::Player(p) => p,
            _ => unreachable!("the player's slot"),
        }
    }

    pub fn p_mut(&mut self) -> &mut SpPlayer {
        let player = self.player;
        match &mut self[player].kind {
            Kind::Player(p) => p,
            _ => unreachable!("the player's slot"),
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        let o = self[self.player].origin;
        vec3(o.x, o.y, o.z + self.p().mv.view_offset_z)
    }

    /// A material's surface, or a surface by its own name.
    fn surface_of(&self, name: &str) -> std::sync::Arc<crate::physics::surface_props::SurfaceData> {
        let surfaces = self.assets.surface_props();
        if name.contains('/') { surfaces.get(&self.assets.material(name).surface_prop) } else { surfaces.get(name) }
    }

    /// Puts the player somewhere: spawn, transition, checkpoint. `None` keeps the angles and stops it.
    pub fn place_player(&mut self, origin: Vec3, angles: Option<Vec3>, velocity: Option<Vec3>) {
        let v = velocity.unwrap_or_default();
        let p = self.p_mut();
        p.mv.origin = origin;
        p.mv.velocity = v;
        p.mv.ground_entity = NO_ENTITY;
        p.mv.flags &= !FL_ONGROUND;
        p.mv.game_moved = true;
        if let Some(a) = angles {
            p.eye_angles = a;
        }
        let player = self.player;
        let e = &mut self[player];
        e.origin = origin;
        e.velocity = v;
        if let Some(a) = angles {
            e.angles.y = a.y;
        }
        self.sync_player_bodies();
    }

    /// Whether the player's movement meets an entity.
    pub fn player_hits(&self, id: i32) -> bool {
        if id == self.player.id {
            return false;
        }
        if id == WORLD_ENTITY {
            return true;
        }
        if self.p().held.is_some_and(|h| h.id == id) {
            return false;
        }
        let Some(e) = self.entity(id) else { return true };
        if self.is_not_solid_flag(e) || self[e].collision_group == collision_group::DEBRIS {
            return false;
        }
        match &self[e].kind {
            Kind::Brush(b) if matches!(b.class, BrushClass::Func { .. }) => !brush::passable_to_player(self, e),
            Kind::Actor(a) => !a.overlaps_player,
            _ => true,
        }
    }

    /// CSingleplayRules::FlPlayerFallDamage.
    fn fall_damage(&mut self, speed: f64) {
        let dmg = (speed - PLAYER_MAX_SAFE_FALL_SPEED) * DAMAGE_FOR_FALL_SPEED;
        if self.p().no_fall_damage || dmg <= 0.0 {
            return;
        }
        let p = self.player;
        self.emit_sound(sound("Player.FallDamage", p));
        self.damage(p, dmg, DMG_FALL, None, None);
    }

    // ─── The command ───

    /// One command; `None` repeats the last one.
    pub(crate) fn run_command(&mut self, cmd: Option<SpUserCmd>) {
        let player = self.player;
        let now = self.curtime;
        let repeats = cmd.is_none();
        let p = self.p_mut();
        let SpUserCmd { cmd, impulse } = cmd.unwrap_or(p.last_cmd);
        p.last_cmd = SpUserCmd { cmd, impulse };
        p.old_buttons = p.buttons;
        p.buttons = cmd.buttons;
        if p.dead {
            p.mv.dead = true;
            if now >= p.death_time + DEATH_RELOAD_DELAY {
                self.reload_after_death();
            }
            return;
        }
        let frozen = p.frozen_by > 0;
        if !(frozen && self.view_control.is_some()) {
            let mut a = cmd.view_angles;
            a.x = js::max(-89.0, js::min(89.0, a.x));
            self.p_mut().eye_angles = a;
            self[player].angles.y = a.y;
        }
        if impulse == IMPULSE_FLASHLIGHT {
            self.toggle_flashlight();
        }
        self.update_speed(cmd.buttons);

        let mut m = if frozen {
            UserCmd { command_number: cmd.command_number, tick_count: cmd.tick_count, ..UserCmd::default() }
        } else {
            cmd
        };
        let p = self.p_mut();
        m.view_angles = p.eye_angles;
        if frozen {
            p.mv.flags |= FL_FROZEN;
        } else {
            p.mv.flags &= !FL_FROZEN;
            if repeats {
                p.last_cmd.cmd.view_angles = m.view_angles;
            }
        }
        let pressed = p.buttons & !p.old_buttons;
        if p.ladder.is_some() {
            self.climb(&m);
            if pressed & IN_USE != 0 {
                self.dismount_ladder();
            }
            return;
        }
        if p.mv.move_type != MOVETYPE_NONE {
            let mut state = p.mv.clone();
            self.carving.set(true);
            player_move(&mut state, &m, &mut Mover(self));
            self.carving.set(false);
            self.p_mut().mv = state;
        }
        let p = self.p();
        let (mv, params) = (&p.mv, p.params);
        let (origin, velocity, ground, flags) = (mv.origin, mv.velocity, mv.ground_entity, mv.flags);
        let hull =
            if mv.ducked { (params.duck_hull_min, params.duck_hull_max) } else { (params.hull_min, params.hull_max) };
        let e = &mut self[player];
        e.origin = origin;
        e.velocity = velocity;
        (e.mins, e.maxs) = hull;
        e.flags = (e.flags & !(FL_ONGROUND | FL_DUCKING)) | (flags & (FL_ONGROUND | FL_DUCKING));
        e.ground_entity = ground;

        self.push_props();
        self.sync_player_bodies();
        if pressed & IN_USE != 0 {
            self.press_use();
        }
        if self.p().held.is_some() {
            self.update_held(pressed);
        }
        let p = self.p();
        if p.held.is_none() && p.portalgun.is_some() && p.frozen_by == 0 {
            self.gun_input(self.p().buttons, pressed);
        }
        self.update_suit_power();
    }

    fn update_speed(&mut self, buttons: u32) {
        let game = self.game;
        let p = self.p_mut();
        let walks = buttons & IN_WALK != 0;
        p.mv.max_speed = if game == SpGame::Hl2 {
            let wants = buttons & IN_SPEED != 0 && p.has_suit;
            if wants && !p.sprinting && p.suit_power >= SUIT_SPRINT_MIN_POWER && !p.mv.ducked {
                p.sprinting = true;
            }
            if !wants || p.suit_power <= 0.0 || p.mv.ducked {
                p.sprinting = false;
            }
            if p.sprinting {
                HL2_SPRINT_SPEED
            } else if walks {
                HL2_WALK_SPEED
            } else {
                HL2_NORM_SPEED
            }
        } else {
            p.sprinting = false;
            if walks { PORTAL_WALK_SPEED } else { PORTAL_NORM_SPEED }
        };
    }

    /// CHL2_Player::SuitPower_Update.
    fn update_suit_power(&mut self) {
        let (now, dt) = (self.curtime, self.tick());
        let p = self.p_mut();
        if !p.has_suit {
            return;
        }
        let mut drain = 0.0;
        if p.sprinting && p.mv.velocity.length() > 1.0 {
            drain += SUIT_SPRINT_DRAIN;
        }
        if p.flashlight {
            drain += SUIT_FLASHLIGHT_DRAIN;
        }
        if drain > 0.0 {
            p.suit_power = js::max(0.0, p.suit_power - drain * dt);
            p.suit_recharge_at = now + SUITPOWER_BEGIN_RECHARGE_DELAY;
            if p.suit_power <= 0.0 {
                p.sprinting = false;
                if p.flashlight {
                    self.toggle_flashlight();
                }
            }
        } else if now >= p.suit_recharge_at {
            p.suit_power = js::min(100.0, p.suit_power + SUITPOWER_CHARGE_RATE * dt);
        }
    }

    pub fn toggle_flashlight(&mut self) {
        if self.game == SpGame::Portal || !self.p().has_suit {
            return;
        }
        let p = self.p_mut();
        p.flashlight = !p.flashlight;
        let name = if p.flashlight { "HL2Player.FlashLightOn" } else { "HL2Player.FlashLightOff" };
        self.emit_sound(sound(name, self.player));
    }

    // ─── Ladders ───

    fn ladder(&self) -> Option<Ladder> {
        match &self[self.p().ladder?].kind {
            Kind::Ladder(l) => Some(l.clone()),
            _ => None,
        }
    }

    /// The player takes to the ladder's line at the nearest height.
    pub(crate) fn mount_ladder(&mut self, l: Ent) {
        if self.p().held.is_some() {
            self.drop_held(false);
        }
        let z = self[self.player].origin.z;
        self.p_mut().ladder = Some(l);
        let Some(l) = self.ladder() else { return };
        let h = l.top.z - l.bottom.z;
        let h = if h == 0.0 { 1.0 } else { h };
        let p = self.p_mut();
        p.ladder_t = js::min(1.0, js::max(0.0, (z - l.bottom.z) / h));
        p.mv.velocity = Vec3::ZERO;
        self.emit_sound(sound("Ladder.StepRight", self.player));
    }

    pub(crate) fn dismount_ladder(&mut self) {
        let p = self.p_mut();
        if p.ladder.take().is_some() {
            p.mv.ground_entity = NO_ENTITY;
            p.mv.flags &= !FL_ONGROUND;
            p.mv.game_moved = true;
        }
    }

    /// Forward and back climb (looking down turns them round); the ends and a jump leave it.
    fn climb(&mut self, cmd: &UserCmd) {
        let Some(l) = self.ladder() else { return };
        let len = hypot3(l.top - l.bottom);
        let len = if len == 0.0 { 1.0 } else { len };
        let tick = self.tick();
        if cmd.buttons & IN_JUMP != 0 {
            let f = angle_vectors(self.p().eye_angles).forward;
            self.dismount_ladder();
            let v = &mut self.p_mut().mv.velocity;
            v.x = -f.x * 150.0;
            v.y = -f.y * 150.0;
            return;
        }
        let p = self.p_mut();
        let dir = js::sign(cmd.forward_move) * if p.eye_angles.x > 45.0 { -1.0 } else { 1.0 };
        p.ladder_t += (dir * 200.0 * tick) / len;
        let t = p.ladder_t;
        if !(0.0..1.0).contains(&t) {
            let top = t >= 1.0;
            p.ladder_t = js::min(1.0, js::max(0.0, t));
            let at = if top { vec3(l.top.x, l.top.y, l.top.z + 2.0) } else { l.bottom };
            self.place_player(at, None, None);
            return self.dismount_ladder();
        }
        let at = l.bottom.lerp(l.top, t);
        p.mv.origin = at;
        let player = self.player;
        self[player].origin = at;
        self.sync_player_bodies();
    }

    // ─── The hull among bodies ───

    /// Moves the boxes that props meet.
    pub(crate) fn sync_player_bodies(&mut self) {
        let p = self.p();
        let (ducked, dead, origin) = (p.mv.ducked, p.dead, self[self.player].origin);
        for (body, ours) in [(p.phys, !ducked), (p.duck_phys, ducked)] {
            if let Some(b) = body {
                let membership = if ours && !dead { phys_group::PLAYER } else { 0 };
                self.physics.set_groups(b, membership, phys_group::PROP);
                self.physics.set_kinematic_target(b, origin, Vec3::ZERO);
            }
        }
    }

    /// Light props the hull presses into get its speed along the contact, by the masses (85 kg of player).
    fn push_props(&mut self) {
        let v = self.p().mv.velocity;
        let speed2 = v.x * v.x + v.y * v.y;
        if speed2 < 1.0 {
            return;
        }
        let e = &self[self.player];
        let (o, lo, hi) = (e.origin, e.mins, e.maxs);
        let near = self.physics.bodies_in_box(
            vec3(o.x + lo.x - 2.0, o.y + lo.y - 2.0, o.z + lo.z + 2.0),
            vec3(o.x + hi.x + 2.0, o.y + hi.y + 2.0, o.z + hi.z),
        );
        let speed = speed2.sqrt();
        let (dx, dy) = (v.x / speed, v.y / speed);
        let cz = o.z + (lo.z + hi.z) * 0.5;
        for b in near {
            let body = &self.physics[b];
            let (entity, mass) = (body.entity, body.mass);
            if body.held || !self.physics.is_motion_enabled(b) || entity == self.p().mv.ground_entity {
                continue;
            }
            if self.entity(entity).is_some() && !self.player_hits(entity) {
                continue;
            }
            // The point of its bounds nearest the hull's leading face.
            let (bmn, bmx) = self.physics.fast_bounds(b);
            let contact = vec3(
                js::min(js::max(o.x + dx * 16.0, bmn.x), bmx.x),
                js::min(js::max(o.y + dy * 16.0, bmn.y), bmx.y),
                js::min(js::max(cz, bmn.z), bmx.z),
            );
            if (contact.x - o.x) * dx + (contact.y - o.y) * dy <= 0.0 {
                continue; // behind
            }
            // How fast that point goes already.
            let (bv, av) = (self.physics.velocity(b), self.physics.angular_velocity(b));
            let l = contact - self.physics.center(b);
            let k = std::f64::consts::PI / 180.0;
            let px = bv.x + (av.y * k * l.z - av.z * k * l.y);
            let py = bv.y + (av.z * k * l.x - av.x * k * l.z);
            let has = px * dx + py * dy;
            if has >= speed {
                continue;
            }
            let ratio = 85.0 / (85.0 + mass);
            let dv = js::min(speed - has, speed) * ratio * 0.25;
            self.physics.apply_impulse_at(b, vec3(dx * dv * mass, dy * dv * mass, 0.0), contact);
        }
    }

    // ─── +use ───

    fn press_use(&mut self) {
        if self.p().held.is_some() {
            return self.drop_held(false);
        }
        let Some(target) = self.find_use_entity() else {
            return self.emit_sound(sound("HL2Player.UseDeny", self.player));
        };
        if self.is_holdable(target) && self.can_pickup(target) {
            self.pickup(target);
        } else {
            self.use_entity(target, self.player);
        }
    }

    /// CBasePlayer::FindUseEntity: what the eyes are on, else the nearest usable thing within reach near the
    /// middle of the view.
    pub fn find_use_entity(&self) -> Option<Ent> {
        let eye = self.eye_position();
        let fwd = angle_vectors(self.p().eye_angles).forward;
        let mut tr = TraceResult::default();
        let filter = |id: i32, _: u32| self.player_hits(id);
        self.trace_line(eye, eye.ma(PLAYER_USE_RANGE, fwd), MASK_SOLID | 0x200_0000, Some(&filter), &mut tr);
        if tr.fraction < 1.0
            && tr.entity > 0
            && let Some(e) = self.entity(tr.entity).filter(|&e| self.usable(e))
        {
            return Some(e);
        }
        let mut best = None;
        let mut best_dot = 0.8;
        for e in self.entities() {
            if e == self.player || !self.usable(e) {
                continue;
            }
            let center = self[e].world_space_center();
            let dist = (self[e].nearest_point(eye) - eye).length();
            if dist > PLAYER_USE_RANGE {
                continue;
            }
            let mut dir = center - eye;
            dir.normalize();
            let d = dir.dot(fwd);
            if d <= best_dot && dist > 8.0 {
                continue;
            }
            let clear = |id: i32, _: u32| id != self.player.id && id != e.id && self.player_hits(id);
            self.trace_line(eye, center, MASK_SOLID, Some(&clear), &mut tr);
            if tr.fraction < 0.99 && tr.entity != e.id {
                continue;
            }
            best_dot = d;
            best = Some(e);
        }
        best
    }

    fn usable(&self, e: Ent) -> bool {
        !self[e].removed && (self.is_holdable(e) || self.is_usable(e))
    }

    /// The body of something that can be carried.
    pub(crate) fn held_body(&self, h: Ent) -> Option<BodyId> {
        match &self[h].kind {
            Kind::PropPhysics(p) => p.phys,
            Kind::Brush(b) => b.phys,
            _ => None,
        }
    }

    /// Whether +use can carry it at all.
    fn is_holdable(&self, e: Ent) -> bool {
        match &self[e].kind {
            Kind::PropPhysics(p) => p
                .phys
                .is_some_and(|b| !p.prevent_pickup && !p.dissolving && self.physics.is_motion_enabled(b)),
            Kind::Brush(b) => b.phys.is_some() && matches!(b.class, BrushClass::Physbox { prevent_pickup: false }),
            _ => false,
        }
    }

    /// Not too heavy, not frozen, not what the player stands on.
    fn can_pickup(&self, h: Ent) -> bool {
        let most = if self.game == SpGame::Portal { PORTAL_MAX_LIFT_MASS } else { PLAYER_MAX_LIFT_MASS };
        self.held_body(h).is_some_and(|b| {
            self.physics.is_motion_enabled(b)
                && self.physics[b].mass <= most
                && self.p().mv.ground_entity != h.id
        })
    }

    /// CPlayerPickupController::Init.
    fn pickup(&mut self, h: Ent) {
        let Some(b) = self.held_body(h) else { return };
        let player = self.player;
        self.p_mut().held = Some(h);
        self.physics[b].held = true;
        self.physics.set_gravity_enabled(b, false);
        self.physics.set_groups(
            b,
            phys_group::HELD,
            phys_group::WORLD
                | phys_group::PROP
                | phys_group::BRUSH
                | phys_group::PORTAL_WALL_0
                | phys_group::PORTAL_WALL_1
                | phys_group::NPC,
        );
        let (radius, turn) = (self.physics[b].radius, self.physics.quat(b));
        let p = self.p_mut();
        p.hold_distance = 24.0 + radius * 2.0;
        // It keeps its yaw as seen from the player.
        let yaw = quat_from_angles(vec3(0.0, p.eye_angles.y, 0.0));
        p.hold_rotation = quat_mul(yaw.inverse(), turn);
        p.held_error = 0.0;
        if let Kind::PropPhysics(_) = self[h].kind {
            self.fire(h, "OnPhysGunPickup", Some(player));
            self.fire(h, "OnPlayerPickup", Some(player));
            if self[h].spawnflags & 256 != 0 {
                self.fire(h, "OnPlayerUse", Some(player));
            }
        }
        self.emit_sound(sound("Player.PickupWeapon", player));
    }

    /// CPlayerPickupController::Shutdown: drops what is held, or throws it.
    pub(crate) fn drop_held(&mut self, thrown: bool) {
        let Some(h) = self.p_mut().held.take() else { return };
        let player = self.player;
        if let Some(b) = self.held_body(h).filter(|&b| !self.physics[b].removed) {
            self.physics[b].held = false;
            self.physics.set_gravity_enabled(b, true);
            let filter = if self.physics[b].filter == 0 { ALL_GROUPS } else { crate::physics::PROP_FILTER };
            self.physics.set_groups(b, phys_group::PROP, filter);
            if thrown {
                let f = angle_vectors(self.p().eye_angles).forward;
                let m = js::min(15.0, js::max(0.5, self.physics[b].mass));
                let factor = 0.5 + ((m - 0.5) / 14.5) * 3.5;
                self.physics.apply_impulse(b, f * (PLAYER_THROW_FORCE * factor));
                let x = (self.random() - 0.5) * 20.0 * factor;
                let y = (self.random() - 0.5) * 20.0 * factor;
                self.physics.apply_angular_impulse(b, vec3(x, y, 0.0));
            }
        }
        let now = self.curtime;
        if let Kind::PropPhysics(p) = &mut self[h].kind {
            if thrown {
                p.thrown_at = now;
            }
            self.fire(h, "OnPhysGunDrop", Some(player));
            if thrown {
                self.fire(h, "OnPhysGunPunt", Some(player));
            }
        }
    }

    /// CGrabController::UpdateObject: a velocity towards the place in front of the eyes and the turn it was picked
    /// up with. Dropped after a second more than 12 units off, or on +attack2; +attack throws.
    fn update_held(&mut self, pressed: u32) {
        let body = self.p().held.and_then(|h| self.held_body(h));
        let Some(b) = body.filter(|&b| !self.physics[b].removed && self.physics.is_motion_enabled(b)) else {
            return self.drop_held(false);
        };
        if pressed & (IN_ATTACK | IN_ATTACK2) != 0 {
            return self.drop_held(pressed & IN_ATTACK != 0);
        }
        let dt = self.tick();
        let fwd = angle_vectors(self.p().eye_angles).forward;
        let to = self.eye_position().ma(self.p().hold_distance, fwd);
        let e = to - self.physics.center(b);
        let err = (e.x * e.x + e.y * e.y + e.z * e.z).sqrt();
        let p = self.p_mut();
        p.held_error = if err > 12.0 { p.held_error + dt } else { 0.0 };
        if p.held_error > 1.0 {
            return self.drop_held(false);
        }
        let gain = 0.5 / dt;
        let max_speed = 1500.0;
        let m = p.mv.velocity;
        let mut v = vec3(e.x * gain + m.x, e.y * gain + m.y, e.z * gain + m.z);
        let s = v.length();
        if s > max_speed {
            v = v * (max_speed / s);
        }
        let target = quat_mul(quat_from_angles(vec3(0.0, p.eye_angles.y, 0.0)), p.hold_rotation);
        self.physics.set_velocity(b, v, true);
        // 2·log(target·cur⁻¹)/dt, halved.
        let mut d = quat_mul(target, self.physics.quat(b).inverse());
        if d.w < 0.0 {
            d = Quat { x: -d.x, y: -d.y, z: -d.z, w: -d.w };
        }
        let sin_half = (d.x * d.x + d.y * d.y + d.z * d.z).sqrt();
        let angle = 2.0 * js::atan2(sin_half, d.w);
        let scale = if sin_half > 1e-6 { ((angle / sin_half) * 0.5) / dt } else { 0.0 };
        let deg = 180.0 / std::f64::consts::PI;
        self.physics.set_angular_velocity(b, vec3(d.x * scale * deg, d.y * scale * deg, d.z * scale * deg), true);
    }

    // ─── Damage and death ───

    /// CBasePlayer::OnTakeDamage with CHL2_Player's armor, which takes 80 in 100 but for falls and drowning.
    pub(crate) fn player_take_damage(&mut self, info: &DamageInfo) -> f64 {
        let player = self.player;
        if self.p().dead || self[player].take_damage != DAMAGE_YES {
            return 0.0;
        }
        let mut dmg = info.damage;
        let p = self.p_mut();
        if p.armor > 0.0 && info.damage_type & (DMG_FALL | DMG_DROWN) == 0 {
            let to_health = dmg * 0.2;
            let to_armor = dmg - to_health;
            if to_armor > p.armor {
                dmg -= p.armor;
                p.armor = 0.0;
            } else {
                p.armor -= to_armor;
                dmg = to_health;
            }
        }
        let whole = (dmg + 0.5).floor();
        dmg = if whole != 0.0 && !whole.is_nan() {
            whole
        } else if dmg > 0.0 {
            1.0
        } else {
            0.0
        };
        p.mv.punch_angle.x = js::min(p.mv.punch_angle.x + dmg * 0.3, 10.0);
        let buddha = p.buddha;
        self[player].health -= dmg;
        let fell = info.damage_type & DMG_FALL != 0;
        self.emit_sound(sound(if fell { "Player.FallDamage" } else { "Player.Pain" }, player));
        if self[player].health <= 0.0 {
            if buddha {
                self[player].health = 1.0;
            } else {
                self.kill_player();
            }
        }
        dmg
    }

    pub fn kill_player(&mut self) {
        let (player, now) = (self.player, self.curtime);
        let p = self.p_mut();
        if p.dead {
            return;
        }
        p.dead = true;
        p.death_time = now;
        p.mv.dead = true;
        p.mv.view_offset_z = HL2_DEAD_VIEW_Z;
        self[player].health = 0.0;
        self.drop_held(false);
        self.emit(SpEvent::Death);
        self.emit(SpEvent::Fade {
            color: [255.0, 0.0, 0.0, 128.0],
            duration: 0.5,
            hold: DEATH_RELOAD_DELAY,
            fade_in: false,
            modulate: false,
            stay_out: true,
        });
    }

    /// Alive again at the checkpoint; the world put the rest back.
    pub(crate) fn revive_player(&mut self) {
        let p = self.p_mut();
        p.dead = false;
        p.mv.dead = false;
        p.mv.view_offset_z = HL2_VIEW_Z;
    }
}
