//! `bots/brain/tf-bot-brain.ts`: one bot. This file has its tick, what it sees and remembers, where it goes and how it
//! turns. What it does with its weapons is in `fight.rs`, and what its class is for in `jobs.rs`.

use std::collections::HashMap;

use source_formats::math::{Vec3, angle_diff, js, vec3};
use source_sim::constants::*;
use source_sim::game::entity::Handle;
use source_sim::random::UniformRandomStream;
use source_sim::types::{TraceResult, UserCmd};

use super::difficulty::{BotDifficulty, BotSkill};
use super::manager::{BotManager, Supply, SupplyId};
use super::objective::{Doing, Goal, bot_hash, find_goal, in_zone};
use super::view::{Body, BotWorld, Building, BuildingKind, Gun};
use crate::nav::NAV_CROUCH;
use crate::path::{MoveIntent, PathFollower, Walker};

/// Ticks between two looks around. Not all bots look in the same tick.
const PERCEPTION_TICKS: i64 = 3;
/// So far it sees an enemy.
const VISION_RANGE: f64 = 4500.0;
/// Seconds it remembers one that it does not see.
const MEMORY_TIME: f64 = 4.0;
/// So far it hears shots. tf_bot_notice_gunfire_range is 3000.
const HEAR_GUNFIRE_RANGE: f64 = 1800.0;
/// Seconds it knows a Spy for one (tf_bot_suspect_spy_forget_cooldown).
const SPY_SUSPECT_TIME: f64 = 5.0;
/// Seconds between two looks at what there is to do.
const GOAL_INTERVAL: f64 = 0.4;
/// Seconds it stands in one place of what it holds.
const HOLD_SHUFFLE: f64 = 6.0;
/// Seconds between two things it says.
const VOICE_COOLDOWN: f64 = 8.0;
/// How long ago what has never been is.
const NEVER: f64 = -1000.0;

pub(super) const D2R: f64 = std::f64::consts::PI / 180.0;
pub(super) const R2D: f64 = 180.0 / std::f64::consts::PI;

pub(super) const PRIMARY: i32 = 0;
pub(super) const SECONDARY: i32 = 1;
pub(super) const MELEE: i32 = 2;

/// For tests and to look at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BotStats {
    pub shots: u32,
    pub goal: &'static str,
    pub distance_moved: f64,
}

/// What a bot knows of a player.
#[derive(Clone, Copy)]
pub(super) struct Known {
    pub seen_at: f32,
    pub heard_at: f32,
    first_seen_at: f32,
    suspect_until: f32,
    /// Where it was last.
    pub last: [f32; 3],
    pub visible: bool,
}

impl Known {
    const NOTHING: Self = Self {
        seen_at: NEVER as f32,
        heard_at: NEVER as f32,
        first_seen_at: NEVER as f32,
        suspect_until: NEVER as f32,
        last: [0.0; 3],
        visible: false,
    };
    fn put(&mut self, p: Vec3) {
        self.last = [p.x as f32, p.y as f32, p.z as f32];
    }
}

/// Whom or what a bot fights: a player, or a Sentry Gun.
#[derive(Clone, Copy)]
pub(super) struct Target {
    /// None for a building.
    pub player: Option<i32>,
    pub origin: Vec3,
    pub velocity: Vec3,
    pub ducked: bool,
    pub on_ground: bool,
    pub view_offset: f64,
}

impl Target {
    pub fn player(who: &Body) -> Self {
        Self {
            player: Some(who.id),
            origin: who.origin,
            velocity: who.velocity,
            ducked: who.ducked,
            on_ground: who.move_flags & FL_ONGROUND != 0,
            view_offset: who.view_offset,
        }
    }
    fn building(it: &Building) -> Self {
        let (velocity, view_offset) = (Vec3::ZERO, 0.0);
        Self { player: None, origin: it.origin, velocity, ducked: false, on_ground: false, view_offset }
    }
}

/// A bot's tick: the world, what the bots share, and the bot's own player as it is now.
pub(super) struct Tick<'a> {
    pub world: &'a mut dyn BotWorld,
    pub mgr: &'a mut BotManager,
    pub me: Body,
    pub now: f64,
}

impl Tick<'_> {
    /// After something that may have changed the player at once: another class, a tool in its hands.
    pub fn look_again(&mut self) {
        self.me = self.world.body(self.me.id).unwrap_or(self.me);
    }
    pub fn gun(&self, slot: i32) -> Option<Gun> {
        self.world.gun(self.me.id, usize::try_from(slot).ok()?)
    }
    pub fn ammo(&self, kind: usize) -> i32 {
        self.world.ammo(self.me.id, kind).0
    }
    pub fn has_ammo(&self, gun: Option<Gun>) -> bool {
        gun.is_some_and(|w| w.ammo_type == 0 || w.max_clip >= 0.0 && w.clip > 0.0 || self.ammo(w.ammo_type) > 0)
    }
    /// The bot's own building of a kind, if it stands or is carried.
    pub fn own(&self, kind: BuildingKind) -> Option<Building> {
        let mut all = self.world.buildings().into_iter();
        all.find(|o| o.owner == self.me.id && (!o.placing || o.carried) && o.kind == kind)
    }
    pub fn has_builder_in_hand(&self) -> bool {
        self.world.builder(self.me.id).is_some_and(|tool| tool.active)
    }
}

/// How far two places are from each other, seen from above.
pub(super) fn flat(a: Vec3, b: Vec3) -> f64 {
    js::hypot(&[a.x - b.x, a.y - b.y])
}
pub(super) fn apart(a: Vec3, b: Vec3) -> f64 {
    js::hypot(&[a.x - b.x, a.y - b.y, a.z - b.z])
}

pub struct TfBotBrain {
    pub difficulty: BotDifficulty,
    pub stats: BotStats,
    pub(super) skill: BotSkill,
    pub(super) cmd: UserCmd,
    pub(super) rng: UniformRandomStream,
    pub follower: PathFollower,
    pub(super) intent: MoveIntent,
    pub(super) goal: Goal,
    /// What its class's job does with its feet: whether it stands. None leaves them to its goal.
    pub(super) job: Option<bool>,

    pub(super) known: [Known; MAX_PLAYERS + 1],
    pub(super) threat: Option<i32>,
    pub(super) threat_building: Option<Handle>,
    last_felt: f64,
    pub(super) last_threat_at: f64,

    pub(super) eye: Vec3,
    pub(super) yaw: f64,
    pub(super) pitch: f64,
    pub(super) want_yaw: f64,
    pub(super) want_pitch: f64,
    tracked: Vec3,
    next_track_at: f64,
    err_yaw: f64,
    err_pitch: f64,
    next_err_at: f64,
    /// Turns at once.
    pub(super) snap: bool,
    /// Something in this tick has said where to look.
    pub(super) aims: bool,
    /// sv_gravity by its default, for what a grenade falls.
    pub(super) gravity_scale: f64,

    was_alive: bool,
    class_checked: bool,
    next_goal_at: f64,
    last_pos: Vec3,
    last_voice_at: f64,
    strafe: f64,
    next_strafe_flip: f64,
    pub(super) move_goal: Vec3,
    shuffle_at: f64,
    /// Where it goes in what it holds.
    shuffle_to: Option<Vec3>,
    rocket_jump: u8,
    next_rocket_jump_at: f64,
    pub(super) supply: Option<Supply>,
    /// Places it was at, and until when it does not go there again.
    supplies_had: Vec<(SupplyId, f64)>,

    pub(super) patient: Option<i32>,
    pub(super) medic_fight_until: f64,
    pub(super) next_patient_at: f64,
    pub(super) build_fail: usize,
    pub(super) build_spot: Option<usize>,
    pub(super) build_what: Option<BuildingKind>,
    pub(super) placing_since: f64,
    pub(super) sticky_trap_at: f64,
    pub(super) sticky_charging: u32,
    pub(super) sniper_spot: Option<usize>,
    pub(super) sniper_move_at: f64,
    pub(super) spy_target: Option<i32>,
    /// Whether it saw a rocket in time, by its id.
    pub(super) reflects: HashMap<i32, bool>,
}

impl TfBotBrain {
    /// The bot of a player. Without a seed it has one from the player's id.
    pub fn new(player: i32, difficulty: BotDifficulty, seed: Option<i32>) -> Self {
        let seed = seed.unwrap_or_else(|| player.wrapping_mul(7919).wrapping_add(0x5eed));
        let mut rng = UniformRandomStream::new(seed);
        let mut follower = PathFollower::default();
        follower.repath_interval = 1.6 + rng.random_float(0.0, 0.8);
        Self {
            difficulty,
            stats: BotStats::default(),
            skill: difficulty.skill(),
            cmd: UserCmd::default(),
            rng,
            follower,
            intent: MoveIntent::default(),
            goal: Goal::default(),
            job: None,
            known: [Known::NOTHING; MAX_PLAYERS + 1],
            threat: None,
            threat_building: None,
            last_felt: NEVER,
            last_threat_at: NEVER,
            eye: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            want_yaw: 0.0,
            want_pitch: 0.0,
            tracked: Vec3::ZERO,
            next_track_at: 0.0,
            err_yaw: 0.0,
            err_pitch: 0.0,
            next_err_at: 0.0,
            snap: false,
            aims: false,
            gravity_scale: 1.0,
            was_alive: false,
            class_checked: false,
            next_goal_at: 0.0,
            last_pos: Vec3::ZERO,
            last_voice_at: NEVER,
            strafe: if player & 1 != 0 { 1.0 } else { -1.0 },
            next_strafe_flip: 0.0,
            move_goal: Vec3::ZERO,
            shuffle_at: 0.0,
            shuffle_to: None,
            rocket_jump: 0,
            next_rocket_jump_at: 0.0,
            supply: None,
            supplies_had: Vec::new(),
            patient: None,
            medic_fight_until: 0.0,
            next_patient_at: 0.0,
            build_fail: 0,
            build_spot: None,
            build_what: None,
            placing_since: -1.0,
            sticky_trap_at: NEVER,
            sticky_charging: 0,
            sniper_spot: None,
            sniper_move_at: 0.0,
            spy_target: None,
            reflects: HashMap::new(),
        }
    }

    pub fn skill(&self) -> &BotSkill {
        &self.skill
    }

    /// The bot's keys for this tick.
    pub fn think(&mut self, world: &mut dyn BotWorld, mgr: &mut BotManager, player: i32) -> UserCmd {
        self.cmd = UserCmd::default();
        mgr.update(world);
        self.gravity_scale = world.gravity() / SV_GRAVITY;
        self.job = None;
        let now = world.curtime();
        if let Some(me) = world.body(player).filter(|me| is_playing(me.team)) {
            self.live(&mut Tick { world, mgr, me, now });
        }
        self.cmd.view_angles = vec3(self.pitch, self.yaw, 0.0);
        self.cmd
    }

    fn live(&mut self, t: &mut Tick) {
        if !self.class_checked {
            // It joined as some class. In its spawn room it becomes at once what its team needs.
            self.class_checked = true;
            self.pick_class(t);
        }
        if !t.me.alive {
            if self.was_alive {
                self.on_death(t);
            }
            self.was_alive = false;
            return;
        }
        if !self.was_alive {
            self.on_spawn(t);
        }
        self.was_alive = true;
        let by = t.me.origin - self.last_pos;
        self.stats.distance_moved += (by.x * by.x + by.y * by.y).sqrt();
        self.last_pos = t.me.origin;
        self.eye = t.me.eyes();
        if t.world.is_frozen(t.me.id) {
            return;
        }

        if (t.world.tick_count() + i64::from(t.me.id)) % PERCEPTION_TICKS == 0 {
            self.perceive(t);
        }
        self.choose_threat(t);
        if t.now >= self.next_goal_at {
            self.next_goal_at = t.now + GOAL_INTERVAL + self.rng.random_float(0.0, 0.1);
            self.plan(t);
        }

        self.snap = false;
        let target = self.target(t);
        let busy = match t.me.class {
            TF_CLASS_MEDIC => self.medic(t, target),
            TF_CLASS_ENGINEER => self.engineer(t, target),
            TF_CLASS_SPY => self.spy(t, target),
            TF_CLASS_SNIPER => self.sniper(t, target),
            _ => false,
        };
        match target {
            _ if busy => {}
            Some(target) => self.fight(t, target),
            None => self.idle_weapon(t),
        }
        if t.me.class == TF_CLASS_PYRO {
            self.airblast(t);
        }
        if t.me.class == TF_CLASS_DEMOMAN {
            self.lay_stickies(t, target.is_some());
        }
        self.walk(t, target, busy);
        self.turn(t);
        if t.world.winner().is_some_and(|won| won != t.me.team) {
            self.cmd.buttons &= !(IN_ATTACK | IN_ATTACK2);
        }
    }

    // Its life.

    fn pick_class(&mut self, t: &mut Tick) {
        let rng = &mut self.rng;
        let mut pick = |n: usize| usize::try_from(rng.random_int(0, n as i32 - 1)).unwrap_or(0);
        let class = t.mgr.choose_class(t.world, &t.me, &self.skill, &mut pick);
        if class != t.me.class && class != t.me.desired_class {
            t.world.request_class(t.me.id, class);
            t.look_again();
        }
    }

    fn on_death(&mut self, t: &mut Tick) {
        self.follower.clear();
        self.threat = None;
        self.threat_building = None;
        self.patient = None;
        self.supply = None;
        // tf_bot_keep_class_after_death is 0. An Engineer mostly goes back to what he has built.
        if t.me.class != TF_CLASS_ENGINEER || self.rng.random_float(0.0, 1.0) < 0.3 {
            self.pick_class(t);
        }
    }

    fn on_spawn(&mut self, t: &mut Tick) {
        self.yaw = t.me.yaw;
        self.pitch = 0.0;
        self.follower.clear();
        self.next_goal_at = 0.0;
        self.build_fail = 0;
        self.build_spot = None;
        self.sniper_spot = None;
        self.spy_target = None;
        self.rocket_jump = 0;
        self.last_pos = t.me.origin;
        for known in &mut self.known {
            (known.seen_at, known.heard_at) = (NEVER as f32, NEVER as f32);
        }
        if t.world.is_running() && self.rng.random_float(0.0, 1.0) < 0.05 {
            self.say(t, "Go! Go! Go!");
        }
    }

    pub(super) fn say(&mut self, t: &mut Tick, line: &'static str) {
        if t.now - self.last_voice_at < VOICE_COOLDOWN {
            return;
        }
        self.last_voice_at = t.now;
        t.world.say(t.me.id, line);
    }

    // What it sees.

    pub(super) fn known(&self, player: i32) -> Option<&Known> {
        usize::try_from(player).ok().and_then(|at| self.known.get(at))
    }

    fn sees(&self, t: &Tick, to: Vec3) -> bool {
        let mut tr = TraceResult::default();
        t.world.trace_world(self.eye, to, MASK_BLOCKLOS, &mut tr);
        tr.fraction >= 1.0
    }

    /// Who hurt it is no secret, and one who is disguised is a Spy.
    fn feel(&mut self, t: &Tick) {
        if t.me.last_damage_time <= self.last_felt {
            return;
        }
        self.last_felt = t.me.last_damage_time;
        let who = t.world.last_attacker(t.me.id, 1.0).and_then(|id| t.world.body(id));
        let Some(who) = who.filter(|who| who.team != t.me.team && who.alive) else { return };
        let Some(known) = usize::try_from(who.id).ok().and_then(|at| self.known.get_mut(at)) else { return };
        known.heard_at = t.now as f32;
        known.put(who.origin);
        if who.class == TF_CLASS_SPY {
            known.suspect_until = (t.now + SPY_SUSPECT_TIME) as f32;
        }
    }

    fn perceive(&mut self, t: &mut Tick) {
        let (now, eye) = (t.now, self.eye);
        let (yaw, pitch) = (self.yaw * D2R, self.pitch * D2R);
        let ahead = vec3(js::cos(pitch) * js::cos(yaw), js::cos(pitch) * js::sin(yaw), -js::sin(pitch));
        let in_view = js::cos(self.skill.fov * 0.5 * D2R);
        let dt = PERCEPTION_TICKS as f64 * t.world.frametime();
        let mesh = t.mgr.mesh();
        let here = t.mgr.area_of(t.me.id);
        self.feel(t);

        for i in 1..=MAX_PLAYERS {
            self.known[i].visible = false;
            let Some(who) = t.world.body(i as i32) else { continue };
            if !who.alive || who.id == t.me.id || who.team == t.me.team || !is_playing(who.team) {
                continue;
            }
            // `notarget`, the console's.
            if who.flags & FL_NOTARGET != 0 {
                continue;
            }
            let by = vec3(who.origin.x - eye.x, who.origin.y - eye.y, who.origin.z + 40.0 - eye.z);
            let d = by.length();
            if who.buttons & IN_ATTACK != 0 && d < HEAR_GUNFIRE_RANGE && !who.stealthed {
                self.known[i].heard_at = now as f32;
                self.known[i].put(who.origin);
            }
            // Only a flicker, fire or a bump gives a cloaked Spy away.
            if who.stealthed && !who.stealth_blink && !who.burning && d > 70.0 {
                continue;
            }
            // One who looks like a friend is one, until the bot has its doubts.
            let disguised = who.disguised && who.disguise_team == t.me.team;
            if disguised && f64::from(self.known[i].suspect_until) < now {
                let until = (now + SPY_SUSPECT_TIME) as f32;
                if d < 60.0 {
                    self.known[i].suspect_until = until;
                } else if d < 500.0 && self.rng.random_float(0.0, 1.0) < self.skill.spy_notice * dt * 4.0 {
                    self.known[i].suspect_until = until;
                    self.say(t, "Spy!");
                }
                if f64::from(self.known[i].suspect_until) < now {
                    continue;
                }
            }
            let along = by.x * ahead.x + by.y * ahead.y + by.z * ahead.z;
            let before_it = d < 150.0 || along / (if d == 0.0 { 1.0 } else { d }) >= in_view;
            // One that it only heard it turns to, and has not seen yet.
            if !before_it || d > VISION_RANGE {
                continue;
            }
            // Most of them need no trace: the map's visibility says no.
            if let (Some(mesh), Some(a), Some(b)) = (&mesh, here, t.mgr.area_of(who.id))
                && !mesh.is_potentially_visible(a, b)
            {
                continue;
            }
            let height = if who.ducked { 30.0 } else { 48.0 };
            if !self.sees(t, vec3(who.origin.x, who.origin.y, who.origin.z + height)) {
                continue;
            }
            self.known[i].visible = true;
            if now - f64::from(self.known[i].seen_at) > 2.0 {
                self.known[i].first_seen_at = now as f32;
                if self.rng.random_float(0.0, 1.0) < 0.04 {
                    self.say(t, "Incoming");
                }
            }
            self.known[i].seen_at = now as f32;
            self.known[i].put(who.origin);
        }

        self.threat_building = None;
        let mut best = 1600.0;
        for o in t.world.buildings() {
            if o.team == t.me.team || o.kind != BuildingKind::Sentry || o.placing || o.carried {
                continue;
            }
            let middle = vec3(o.origin.x, o.origin.y, o.origin.z + 30.0);
            let d = apart(middle, eye);
            if d > best {
                continue;
            }
            if let (Some(mesh), Some(a)) = (&mesh, here)
                && let Some(b) = mesh.area_at(vec3(o.origin.x, o.origin.y, o.origin.z + 4.0))
                && !mesh.is_potentially_visible(a, b)
            {
                continue;
            }
            if self.sees(t, middle) {
                best = d;
                self.threat_building = Some(o.id);
            }
        }
    }

    /// The most dangerous of those it has seen for long enough (CTFBot::SelectTargetPoint).
    fn choose_threat(&mut self, t: &Tick) {
        let mut best = None;
        let mut best_score = f64::INFINITY;
        for i in 1..=MAX_PLAYERS {
            let known = &mut self.known[i];
            if !known.visible || t.now - f64::from(known.first_seen_at) < self.skill.reaction_time {
                continue;
            }
            let Some(who) = t.world.body(i as i32).filter(|who| who.alive) else {
                known.visible = false;
                continue;
            };
            let mut score = apart(who.origin, t.me.origin);
            if self.threat == Some(who.id) {
                score -= 250.0;
            }
            if who.class == TF_CLASS_MEDIC {
                score -= 150.0;
            }
            if who.has_flag {
                score -= 400.0;
            }
            if who.invulnerable {
                score += 1500.0;
            }
            if t.world.last_attacker(t.me.id, 2.0) == Some(who.id) {
                score -= 300.0;
            }
            if score < best_score {
                (best, best_score) = (Some(who.id), score);
            }
        }
        self.threat = best;
        if best.is_some() {
            self.last_threat_at = t.now;
        }
    }

    pub(super) fn sentry_in_sight(&self, t: &Tick) -> Option<Building> {
        let id = self.threat_building?;
        t.world.buildings().into_iter().find(|o| o.id == id)
    }

    fn target(&self, t: &Tick) -> Option<Target> {
        let who = self.threat.and_then(|id| t.world.body(id)).filter(|who| who.alive);
        match who {
            Some(who) => Some(Target::player(&who)),
            None => self.sentry_in_sight(t).as_ref().map(Target::building),
        }
    }

    /// The nearest enemy it knew of so many seconds ago or less, and where that was.
    pub(super) fn recent_enemy(&self, t: &Tick, max_age: f64) -> Option<(i32, Vec3)> {
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for (i, known) in self.known.iter().enumerate().skip(1) {
            let at = js::max(f64::from(known.seen_at), f64::from(known.heard_at));
            if t.now - at > max_age {
                continue;
            }
            let id = i as i32;
            if t.world.body(id).is_none_or(|who| !who.alive || who.team == t.me.team) {
                continue;
            }
            let last = Vec3::from_f32(&known.last);
            let d = flat(last, t.me.origin);
            if d < best_d {
                (best, best_d) = (Some((id, last)), d);
            }
        }
        best
    }

    // Where it goes.

    /// What it is to do, or first health or ammunition (CTFBotGetHealth, CTFBotGetAmmo).
    fn plan(&mut self, t: &mut Tick) {
        self.goal = find_goal(t.world, t.mgr, &t.me, &self.goal);
        self.stats.goal = self.goal.label;
        let goal = self.goal;
        let hurt = t.me.health < t.me.max_health * self.skill.retreat_health && !t.me.is_healed;
        let empty = needs_ammo(t);
        let capturing = goal.doing == Doing::Capture && in_zone(t.world, &goal, &t.me);
        // So near to the enemy's intelligence there is no turning back.
        let closing = goal.doing == Doing::Touch && flat(goal.pos, t.me.origin) < 900.0;
        if (hurt || empty) && !(goal.urgent && capturing) && !closing && !t.me.has_flag {
            let nearest = self.nearest_supply(t, hurt, empty);
            if nearest.is_some() {
                self.supply = nearest;
                if hurt && self.rng.random_float(0.0, 1.0) < 0.5 {
                    self.say(t, "Medic!");
                }
                return;
            }
        }
        self.supply = None;
    }

    pub(super) fn nearest_supply(&self, t: &Tick, health: bool, ammo: bool) -> Option<Supply> {
        let mut best = None;
        let mut best_d = 2500.0;
        let me = &t.me;
        for s in &t.mgr.supplies {
            if s.team != 0 && s.team != me.team || health && !s.health || !health && ammo && !s.ammo {
                continue;
            }
            if self.supplies_had.iter().any(|(id, until)| *id == s.id && *until > t.now) {
                continue;
            }
            let d = js::hypot(&[s.pos.x - me.origin.x, s.pos.y - me.origin.y, (s.pos.z - me.origin.z) * 2.0]);
            if d < best_d {
                (best, best_d) = (Some(*s), d);
            }
        }
        for o in t.world.buildings() {
            if o.team != me.team || o.kind != BuildingKind::Dispenser || o.building || o.placing || o.carried {
                continue;
            }
            let d = flat(o.origin, me.origin);
            if d < best_d {
                best_d = d;
                best = Some(Supply {
                    id: SupplyId::Entity(o.id),
                    pos: o.origin,
                    health: true,
                    ammo: true,
                    team: me.team,
                    is_dispenser: true,
                });
            }
        }
        best
    }

    /// Goes to its supply. Whether it stands still.
    fn go_to_supply(&mut self, t: &Tick, mut supply: Supply) -> bool {
        let place = match supply.id {
            SupplyId::Entity(id) => t.world.place_of(id),
            SupplyId::Cabinet(_) => Some(supply.pos),
        };
        supply.pos = place.unwrap_or(supply.pos);
        self.supply = Some(supply);
        self.move_goal = supply.pos;
        let d = flat(supply.pos, t.me.origin);
        if d < 40.0 || place.is_none() {
            self.supplies_had.retain(|(id, until)| *until > t.now && *id != supply.id);
            self.supplies_had.push((supply.id, t.now + 12.0));
            self.supply = None;
        }
        supply.is_dispenser && d < 90.0
    }

    /// Finds where to go in this tick. Whether it stands still.
    fn choose_place(&mut self, t: &mut Tick, target: Option<Target>, busy: bool) -> bool {
        if busy {
            return true;
        }
        if let Some(supply) = self.supply {
            return self.go_to_supply(t, supply);
        }
        let goal = self.goal;
        let me = t.me;
        // It runs after an enemy when there is nothing more pressing.
        if let Some(target) = target.filter(|target| target.player.is_some())
            && !matches!(goal.doing, Doing::Capture | Doing::Touch)
            && flat(target.origin, me.origin) > preferred_range(me.class) * 1.3
            && self.skill.aggression > bot_hash(me.id, 21)
        {
            self.move_goal = target.origin;
            return false;
        }
        match goal.doing {
            Doing::Capture => {
                if in_zone(t.world, &goal, &me) {
                    // Now and then to another place in it: that is harder to hit.
                    let walks = goal.entity.is_none() && t.mgr.mesh().is_some();
                    return !walks || self.shuffle(t, None);
                }
                self.move_goal = goal.entity.and_then(|it| it.place(t.world)).unwrap_or(goal.pos);
                false
            }
            Doing::Follow => {
                let p = goal.entity.and_then(|it| it.place(t.world)).unwrap_or(goal.pos);
                self.move_goal = p;
                flat(p, me.origin) < goal.radius && (p.z - me.origin.z).abs() < 120.0
            }
            Doing::Defend => {
                self.move_goal = goal.pos;
                flat(goal.pos, me.origin) < goal.radius
                    && t.mgr.mesh().is_some()
                    && self.shuffle(t, Some((goal.pos, goal.radius * 0.6)))
            }
            Doing::Touch => {
                self.move_goal = goal.pos;
                false
            }
            Doing::Roam | Doing::Nothing => {
                let enemy = self.recent_enemy(t, 10.0).map(|(_, last)| last);
                self.move_goal = enemy.unwrap_or_else(|| t.mgr.spawn_center(enemy_team(me.team)));
                false
            }
        }
    }

    /// Holds its ground: stands, and every few seconds goes to another place in the zone, or `around` a place. Whether
    /// it stands still.
    fn shuffle(&mut self, t: &mut Tick, around: Option<(Vec3, f64)>) -> bool {
        let now = t.now;
        if let Some(to) = self.shuffle_to {
            if flat(to, t.me.origin) > 32.0 && now < self.shuffle_at + 4.0 {
                self.move_goal = to;
                return false;
            }
            self.shuffle_to = None;
            self.shuffle_at = now + HOLD_SHUFFLE + self.rng.random_float(0.0, HOLD_SHUFFLE * 0.6);
            return true;
        }
        let Some(mesh) = t.mgr.mesh().filter(|_| now >= self.shuffle_at) else { return true };
        let next = match (around, self.goal.zone.filter(|_| self.goal.zone_is_point)) {
            (Some((c, radius)), _) => {
                let x = c.x + self.rng.random_float(-radius, radius);
                let y = c.y + self.rng.random_float(-radius, radius);
                mesh.nearest_area(vec3(x, y, c.z), 300.0)
            }
            (None, Some(zone)) => {
                let all = t.mgr.capture_areas_of(t.world, zone);
                if all.is_empty() {
                    None
                } else {
                    usize::try_from(self.rng.random_int(0, all.len() as i32 - 1))
                        .ok()
                        .and_then(|at| all.get(at))
                        .copied()
                }
            }
            (None, None) => None,
        };
        let Some(area) = next else {
            self.shuffle_at = now + HOLD_SHUFFLE;
            return true;
        };
        let to = mesh.center(area);
        self.shuffle_to = Some(to);
        self.shuffle_at = now;
        self.move_goal = to;
        false
    }

    fn walk(&mut self, t: &mut Tick, target: Option<Target>, busy: bool) {
        let me = t.me;
        let stand = match self.job {
            Some(stand) => stand,
            None => self.choose_place(t, target, busy),
        };
        let mut it = MoveIntent::default();
        let mesh = t.mgr.mesh();
        if !stand {
            if let Some(host) = t.mgr.host() {
                let world: &dyn crate::path::PathWorld = t.world;
                self.follower.set_goal(host, world, me.origin, self.move_goal, me.team, 1.0);
                let who = Walker { pos: me.origin, flags: me.move_flags, water_level: me.water_level };
                it = self.follower.update(host, world, who).unwrap_or_default();
            } else {
                // While the mesh is made: straight ahead.
                let to = self.move_goal;
                let d = flat(to, me.origin);
                if d > 32.0 {
                    it.dir_x = (to.x - me.origin.x) / d;
                    it.dir_y = (to.y - me.origin.y) / d;
                    it.speed = 1.0;
                    it.look = vec3(to.x, to.y, to.z + 60.0);
                }
            }
        } else if let Some(mesh) = mesh {
            // Where one has to duck, one who stands has to as well.
            let here = mesh.area_at(vec3(me.origin.x, me.origin.y, me.origin.z + 4.0));
            it.duck = here.is_some_and(|a| mesh.attrs(a) & NAV_CROUCH != 0);
        }

        if let Some(target) = target {
            let aiming_heavy = me.class == TF_CLASS_HEAVYWEAPONS && me.aiming && stand;
            if me.class != TF_CLASS_SNIPER && !aiming_heavy {
                self.sidestep(t, target, stand, &mut it);
            }
        } else if !self.aims {
            if it.speed > 0.0 {
                self.look_at(it.look);
            } else if let Some((_, last)) = self.recent_enemy(t, MEMORY_TIME) {
                self.look_at(vec3(last.x, last.y, last.z + 50.0));
            }
        }
        self.aims = false;

        if self.rocket_jump > 0 {
            it.jump = self.rocket_jump == 2;
            it.duck = true;
        }
        self.intent = it;
        it.apply(self.yaw, &mut self.cmd);
        self.maybe_rocket_jump(t, target.is_some());
    }

    /// In a fight it goes from side to side, and keeps the distance its class is good at.
    fn sidestep(&mut self, t: &Tick, target: Target, stand: bool, it: &mut MoveIntent) {
        let me = &t.me;
        if t.now >= self.next_strafe_flip {
            self.next_strafe_flip = t.now + self.rng.random_float(0.4, 1.4);
            self.strafe = if self.rng.random_float(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
        }
        let (tx, ty) = (target.origin.x - me.origin.x, target.origin.y - me.origin.y);
        let away = js::hypot(&[tx, ty]);
        let tl = if away == 0.0 { 1.0 } else { away };
        let (px, py) = (-ty / tl, tx / tl);
        let strafe = match me.class {
            TF_CLASS_SCOUT => 1.0,
            TF_CLASS_HEAVYWEAPONS => 0.3,
            _ => 0.7,
        };
        let mut mx = it.dir_x * it.speed + px * self.strafe * strafe;
        let mut my = it.dir_y * it.speed + py * self.strafe * strafe;
        let want = preferred_range(me.class);
        if tl < want * 0.5 && me.class != TF_CLASS_PYRO && me.active_slot != MELEE {
            mx -= (tx / tl) * 0.6;
            my -= (ty / tl) * 0.6;
        } else if tl > want && (stand || it.speed == 0.0) {
            mx += (tx / tl) * 0.5;
            my += (ty / tl) * 0.5;
        }
        let ml = js::hypot(&[mx, my]);
        if ml > 0.05 {
            it.dir_x = mx / ml;
            it.dir_y = my / ml;
            it.speed = js::min(1.0, ml);
        }
        let on_ground = me.move_flags & FL_ONGROUND != 0;
        if me.class == TF_CLASS_SCOUT && on_ground && self.rng.random_float(0.0, 1.0) < 0.02 {
            it.jump = true;
        }
    }

    /// A good Soldier blasts himself toward a far goal.
    fn maybe_rocket_jump(&mut self, t: &Tick, fights: bool) {
        let me = &t.me;
        if me.class != TF_CLASS_SOLDIER || !self.skill.rocket_jumps {
            return;
        }
        if self.rocket_jump == 2 {
            // Down and behind it, as its feet leave the ground.
            self.pitch = 75.0;
            self.cmd.buttons |= IN_ATTACK | IN_JUMP | IN_DUCK;
            self.rocket_jump = 1;
            return;
        }
        if self.rocket_jump == 1 {
            self.rocket_jump = 0;
            return;
        }
        let on_ground = me.move_flags & FL_ONGROUND != 0;
        if fights || t.now < self.next_rocket_jump_at || me.health < 150.0 || !on_ground {
            return;
        }
        if me.active_slot != PRIMARY || t.gun(PRIMARY).is_none_or(|w| w.clip < 2.0) {
            return;
        }
        if self.intent.speed < 0.9 || self.follower.remaining_distance(me.origin) < 1500.0 {
            return;
        }
        self.next_rocket_jump_at = t.now + self.rng.random_float(8.0, 20.0);
        if self.rng.random_float(0.0, 1.0) >= 0.5 {
            self.rocket_jump = 2;
        }
    }

    // Where it looks.

    pub(super) fn look_at(&mut self, p: Vec3) {
        let by = p - self.eye;
        if by.x * by.x + by.y * by.y < 1.0 {
            return;
        }
        self.want_yaw = js::atan2(by.y, by.x) * R2D;
        self.want_pitch = -js::atan2(by.z, js::hypot(&[by.x, by.y])) * R2D;
    }

    /// Aims at a place as well as it can: it looks only now and then at where the place is, and is off by a little.
    pub(super) fn aim_at(&mut self, now: f64, p: Vec3, precise: bool, error_scale: f64) {
        if now >= self.next_track_at || precise {
            self.tracked = p;
            self.next_track_at = now + self.skill.aim_track_interval;
        }
        if now >= self.next_err_at {
            self.next_err_at = now + self.rng.random_float(0.3, 0.9);
            let s = self.skill.aim_error;
            let mut both = || self.rng.random_float(-1.0, 1.0) + self.rng.random_float(-1.0, 1.0);
            self.err_yaw = both() * s * 0.7;
            self.err_pitch = both() * s * 0.4;
        }
        let by = self.tracked - self.eye;
        let off = |error: f64| if precise { 0.0 } else { error * error_scale };
        self.want_yaw = js::atan2(by.y, by.x) * R2D + off(self.err_yaw);
        self.want_pitch = -js::atan2(by.z, js::hypot(&[by.x, by.y])) * R2D + off(self.err_pitch);
        self.aims = true;
    }

    fn turn(&mut self, t: &Tick) {
        let most = if self.snap { 1e9 } else { self.skill.turn_rate * t.world.frametime() };
        let dy = angle_diff(self.want_yaw, self.yaw);
        let dp = self.want_pitch - self.pitch;
        let len = js::hypot(&[dy, dp]);
        let k = if len > most { most / len } else { 1.0 };
        self.yaw = normalize_yaw(self.yaw + dy * k);
        self.pitch = (self.pitch + dp * k).clamp(-89.0, 89.0);
    }

    /// Whether it looks where it wants to, but for so many degrees.
    pub(super) fn on_target(&self, tolerance: f64) -> bool {
        angle_diff(self.want_yaw, self.yaw).abs() < tolerance && (self.want_pitch - self.pitch).abs() < tolerance
    }
}

fn is_playing(team: i32) -> bool {
    team == TF_TEAM_RED || team == TF_TEAM_BLUE
}

fn needs_ammo(t: &Tick) -> bool {
    if t.me.class == TF_CLASS_ENGINEER {
        return t.ammo(super::jobs::METAL) < 60 && t.own(BuildingKind::Sentry).is_none();
    }
    let Some(gun) = t.gun(PRIMARY).filter(|gun| gun.ammo_type != 0) else { return false };
    let (reserve, most) = t.world.ammo(t.me.id, gun.ammo_type);
    let clip = if gun.clip > 0.0 { gun.clip } else { 0.0 };
    f64::from(reserve) + clip <= js::max(1.0, (f64::from(most) * 0.1).floor())
}

/// How far from its target a class likes to be.
fn preferred_range(class: i32) -> f64 {
    match class {
        TF_CLASS_SCOUT => 300.0,
        TF_CLASS_PYRO => 150.0,
        TF_CLASS_DEMOMAN => 600.0,
        TF_CLASS_ENGINEER | TF_CLASS_MEDIC => 400.0,
        TF_CLASS_SNIPER => 1500.0,
        TF_CLASS_SPY => 60.0,
        _ => 500.0,
    }
}

pub(super) fn normalize_yaw(a: f64) -> f64 {
    let a = a % 360.0;
    if a > 180.0 {
        a - 360.0
    } else if a < -180.0 {
        a + 360.0
    } else {
        a
    }
}
