//! `bots/cs-bot-brain.ts`: how a bot plays Counter-Strike, on the navigation mesh and paths of `source-bots`.
//!
//! It buys by its money in the freeze time. The Terrorists take one site together, plant, and hold the bomb; the
//! Counter-Terrorists split over the sites, go to the bomb when it is down and defuse it. Each bot leaves after its own
//! delay, by its own way, to its own spot, and now and then a Terrorist lurks at the other site. In deathmatch it hunts
//! who is near, or roams.
//!
//! What it knows of the match is the world. [`Crew`] is what the bots of a match share.

use source_bots::brain::{BotDifficulty, BotSkill};
use source_bots::nav::generate::{NAV_HULL_CS, NavGenOptions, NavGenerator};
use source_bots::nav::{NAV_CROUCH, NAV_DEEP_WATER, NAV_WATER, NavMesh};
use source_bots::path::{FollowerHost, MoveIntent, PathFollower, Pathfinder, Walker};
use source_cs::constants::*;
use source_cs::data::{Category, GrenadeKind};
use source_cs::entities::DroppedWeapon;
use source_cs::player::{self, buy, can_reach_bomb, cs_player, cs_player_mut, eye_position};
use source_cs::rules::in_buy_time;
use source_cs::weapons::CsWeapon;
use source_cs::weapons::grenades::smoke_blocks_line;
use source_cs::world::{CsMode, bomb_targets, cs, in_bomb_target, is_enemy};
use source_formats::bsp::BspFile;
use source_formats::math::{angle_normalize, js, vec3, vector_angles};
use source_server::host::BotDriver;
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::game::rules::{GR_STATE_PREROUND, GR_STATE_RND_RUNNING};
use source_sim::game::weapon::{SLOT_PDA, SLOT_PDA2, SLOT_PRIMARY, SLOT_SECONDARY};
use source_sim::game::world::{Map, World};
use source_sim::random::UniformRandomStream;
use source_sim::types::{TraceResult, UserCmd};
use std::collections::BTreeMap;
use std::sync::Arc;

/// How much of the aim punch it pulls down against, by difficulty.
const SPRAY_CONTROL: [f64; 4] = [0.0, 0.5, 0.8, 0.95];
/// Shots until it pauses.
const BURST: [i32; 4] = [3, 5, 8, 30];
/// How often it aims at the head.
const HEAD_AIM: [f64; 4] = [0.1, 0.3, 0.6, 0.85];
/// How likely it throws a grenade in a second.
const GRENADE_CHANCE: f64 = 0.15;
/// It looks around in every so manieth tick.
const PERCEPTION_TICKS: i64 = 3;
const HALF_WIDTH: f64 = 16.0;
/// Seconds until an enemy out of sight is forgotten.
const MEMORY: f64 = 3.0;
/// How far from a site or the bomb its own spot is.
const HOLD_MIN: f64 = 60.0;
const HOLD_MAX: f64 = 250.0;
/// How much longer than the straight line its way may be.
const T_DETOUR: f64 = 1.2;
const CT_DETOUR: f64 = 1.5;
/// Seconds to reach the place its way goes through.
const VIA_TIMEOUT: f64 = 25.0;
/// Deathmatch: it goes for an enemy this near.
const HUNT_RANGE: f64 = 1500.0;

/// Paths that may be found in a tick, and traces for a mesh that is being made.
const SEARCHES: u32 = 3;
const NAV_TRACES: u64 = 1500;

fn flat(a: Vec3, b: Vec3) -> f64 {
    js::hypot(&[a.x - b.x, a.y - b.y])
}

fn rifle(team: i32) -> &'static str {
    if team == CS_TEAM_T { "weapon_ak47" } else { "weapon_m4a1" }
}
fn smg(team: i32) -> &'static str {
    if team == CS_TEAM_T { "weapon_mac10" } else { "weapon_mp9" }
}

/// The mesh, the paths over it and where people died, for all bots of a match.
#[derive(Default)]
pub struct Crew {
    host: Option<FollowerHost>,
    making: Option<NavGenerator>,
    last_tick: Option<i64>,
    was_alive: Vec<bool>,
}

impl Crew {
    pub fn with_mesh(mesh: Arc<NavMesh>) -> Self {
        Self { host: Some(FollowerHost::new(Pathfinder::new(mesh, true))), ..Self::default() }
    }
    /// For a map that comes without one: it is made while they play.
    pub fn with_map(bsp: Arc<BspFile>) -> Self {
        let options = NavGenOptions { hull: NAV_HULL_CS, ..NavGenOptions::default() };
        Self { making: Some(NavGenerator::new(bsp, options)), ..Self::default() }
    }
    pub fn mesh(&self) -> Option<Arc<NavMesh>> {
        self.host.as_ref().map(|h| h.pathfinder.mesh.clone())
    }

    /// Once a tick, by the first living bot that thinks.
    fn update(&mut self, w: &mut World) {
        if self.last_tick == Some(w.tick_count) {
            return;
        }
        self.last_tick = Some(w.tick_count);
        if let (Some(making), Map::Brushes(map)) = (&mut self.making, &mut w.map)
            && making.step(map.as_mut(), NAV_TRACES)
            && let Some(mesh) = self.making.take().and_then(NavGenerator::result)
        {
            self.host = Some(FollowerHost::new(Pathfinder::new(Arc::new(mesh), true)));
        }
        if let Some(host) = &mut self.host {
            host.searches_left = Some(SEARCHES);
        }
        self.was_alive.resize(MAX_PLAYERS + 1, false);
        for id in 1..=MAX_PLAYERS {
            let who = w.entity(id as i32).map(|e| (e.team, e.origin));
            let alive = who.is_some() && w.is_alive(id as i32);
            // Where one of a team dies, it is dangerous for the others.
            if self.was_alive[id]
                && !alive
                && let (Some((team, at)), Some(host)) = (who, &mut self.host)
                && let Some(a) = host.pathfinder.mesh.nearest_area(vec3(at.x, at.y, at.z + 4.0), 200.0)
            {
                host.pathfinder.danger.add(team, a, 1.0, w.curtime);
            }
            self.was_alive[id] = alive;
        }
    }
}

fn line_clear(w: &World, a: Vec3, b: Vec3) -> bool {
    let mut tr = TraceResult::default();
    w.trace_line_world_only(a, b, MASK_BLOCKLOS, &mut tr);
    tr.fraction >= 1.0 && !smoke_blocks_line(w, a, b)
}

/// The middle of an area where one can stand, which `ok` takes.
fn random_spot(rng: &mut UniformRandomStream, mesh: Option<&NavMesh>, ok: impl Fn(Vec3) -> bool) -> Option<Vec3> {
    let mesh = mesh.filter(|m| !m.is_empty())?;
    for _ in 0..96 {
        let a = rng.random_int(0, mesh.len() as i32 - 1) as usize;
        if mesh.attrs(a) & (NAV_CROUCH | NAV_WATER | NAV_DEEP_WATER) != 0 || mesh.area_size(a) < 24.0 * 24.0 {
            continue;
        }
        let at = mesh.center(a);
        if ok(at) {
            return Some(at);
        }
    }
    None
}

/// The bomb on the ground.
fn dropped_bomb(w: &World) -> Option<Vec3> {
    let is_bomb =
        |id: &i32| w.class::<DroppedWeapon>(*id).is_some_and(|d| d.weapon.as_ref().is_some_and(CsWeapon::is_c4));
    w.ids().into_iter().find(is_bomb).and_then(|id| w.entity(id)).map(|e| e.origin)
}

fn has_c4(w: &World, id: i32) -> bool {
    cs_player(w, id).is_some_and(player::CsPlayer::has_c4)
}

fn players(w: &World) -> impl Iterator<Item = i32> + '_ {
    (1..=MAX_PLAYERS as i32).filter(|id| cs_player(w, *id).is_some())
}

/// In every other round one Terrorist without the bomb, another one each time.
fn is_lurker(w: &World, id: i32) -> bool {
    let round = w.rules().map_or(0, |r| r.rounds_played as usize);
    if w.entity(id).is_none_or(|e| e.team != CS_TEAM_T) || has_c4(w, id) || round.is_multiple_of(2) {
        return false;
    }
    let on_t = |o: &i32| w.entity(*o).is_some_and(|e| e.team == CS_TEAM_T) && w.is_alive(*o) && !has_c4(w, *o);
    let ts: Vec<i32> = players(w).filter(on_t).collect();
    ts.len() >= 3 && ts[(round * 5) % ts.len()] == id
}

pub struct CsBot {
    skill: BotSkill,
    follower: PathFollower,
    intent: MoveIntent,
    rng: UniformRandomStream,
    /// Pitch and yaw.
    view: Vec3,
    view_set: bool,
    /// -1 for nobody.
    target: i32,
    seen_at: f64,
    first_seen_at: f64,
    last_seen: Vec3,
    aim_head: bool,
    aim_err: (f64, f64),
    next_aim: f64,
    shots: i32,
    pause_until: f64,
    /// The round it bought in.
    bought: i32,
    /// The site of this round, 0 or 1.
    site: usize,
    site_round: i32,
    via: Option<Vec3>,
    hold: Option<Vec3>,
    hold_around: Vec3,
    lurk: bool,
    depart_at: f64,
    via_until: f64,
    roam: Option<Vec3>,
    roam_until: f64,
    grenade_until: f64,
    grenade_stage: i32,
    goal: Vec3,
    sweep_phase: f64,
}

impl CsBot {
    pub fn new(id: i32, difficulty: BotDifficulty) -> Self {
        let mut follower = PathFollower::default();
        follower.half_width = HALF_WIDTH;
        Self {
            skill: difficulty.skill(),
            follower,
            intent: MoveIntent::default(),
            rng: UniformRandomStream::new(0x5eed + id * 977),
            view: Vec3::ZERO,
            view_set: false,
            target: -1,
            seen_at: -1000.0,
            first_seen_at: -1000.0,
            last_seen: Vec3::ZERO,
            aim_head: false,
            aim_err: (0.0, 0.0),
            next_aim: 0.0,
            shots: 0,
            pause_until: 0.0,
            bought: -1,
            site: 0,
            site_round: -1,
            via: None,
            hold: None,
            hold_around: Vec3::ZERO,
            lurk: false,
            depart_at: 0.0,
            via_until: 0.0,
            roam: None,
            roam_until: 0.0,
            grenade_until: -1.0,
            grenade_stage: 0,
            goal: Vec3::ZERO,
            sweep_phase: 0.0,
        }
    }

    /// Its command for the next tick, without a number.
    pub fn think(&mut self, w: &mut World, crew: &mut Crew, id: i32) -> UserCmd {
        let mut cmd = UserCmd::default();
        let alive = w.is_alive(id);
        let Some(angles) = cs_player(w, id).map(|p| p.eye_angles) else { return cmd };
        if !self.view_set || !alive {
            self.view = vec3(angles.x, angles.y, 0.0);
            self.view_set = true;
        }
        if !alive {
            self.follower.clear();
            self.target = -1;
            cmd.view_angles = self.view;
            return cmd;
        }
        crew.update(w);
        let t = w.curtime;
        let (state, buy_time) = w.rules().map_or((0, false), |r| (r.state, in_buy_time(w, r)));
        if state == GR_STATE_PREROUND || buy_time && self.bought != cs(w).round_serial {
            self.buy(w, id);
        }
        if w.tick_count % PERCEPTION_TICKS == i64::from(id) % PERCEPTION_TICKS {
            self.perceive(w, id, t);
        }
        let engaged = self.target >= 0 && w.is_alive(self.target) && t - self.seen_at < 0.3;
        let mut walks = true;
        if engaged {
            walks = self.fight(w, id, self.target, &mut cmd, t);
        } else {
            self.shots = 0;
            if self.target >= 0 && t - self.seen_at > MEMORY {
                self.target = -1;
            }
            self.reload(w, id, &mut cmd);
        }
        if state == GR_STATE_RND_RUNNING || cs(w).mode == CsMode::Dm {
            if !engaged {
                walks = self.objective(w, crew, id, &mut cmd, t);
            }
        } else {
            walks = false;
        }
        if let Some(host) = crew.host.as_mut().filter(|_| walks) {
            let (Some(e), Some(p)) = (w.entity(id), cs_player(w, id)) else { return cmd };
            let who = Walker { pos: e.origin, flags: p.mv.flags, water_level: p.mv.water_level };
            self.follower.set_goal(host, w, who.pos, self.goal, e.team, 1.0);
            let look = self.intent.look;
            self.intent =
                self.follower.update(host, w, who).unwrap_or(MoveIntent { look, ..MoveIntent::default() });
            if !engaged {
                self.look_along(who.pos);
            }
            self.intent.apply(self.view.y, &mut cmd);
        } else if !engaged {
            self.sweep_phase += TICK_INTERVAL;
            self.turn(0.0, self.view.y + js::sin(self.sweep_phase * 0.8 + t * 0.1) * 2.0);
        }
        cmd.view_angles = self.view;
        cmd
    }

    // ── Buying ──────────────────────────────────────────────────────────

    fn buy(&mut self, w: &mut World, id: i32) {
        let serial = cs(w).round_serial;
        let may = |w: &World| w.rules().is_some_and(|r| in_buy_time(w, r));
        if self.bought == serial || !player::in_buy_zone(w, id) || !may(w) {
            return;
        }
        self.bought = serial;
        if cs(w).mode == CsMode::Dm {
            return;
        }
        let table = cs(w).weapons.clone();
        let price = |name: &str| table.get(name).map_or(f64::INFINITY, |i| i.price);
        let team = w.entity(id).map_or(0, |e| e.team);
        let get = |w: &mut World, name: &str| {
            let _ = w.with_rules(|w, rules| buy(w, rules, id, name));
        };
        let money = |w: &World| cs_player(w, id).map_or(0.0, |p| p.money);
        let primary = |w: &World| {
            cs_player(w, id).and_then(|p| p.weapons[SLOT_PRIMARY as usize].as_ref()).map(|x| x.info.category)
        };
        let had = primary(w);
        if !matches!(had, Some(Category::Rifle | Category::Sniper)) {
            let has = money(w);
            if self.skill.level >= 2 && has >= price("weapon_awp") + 1000.0 && self.rng.random_float(0.0, 1.0) < 0.2 {
                get(w, "weapon_awp");
            } else if has >= price(rifle(team)) + 650.0 {
                get(w, rifle(team));
            } else if had.is_none() && has >= price(smg(team)) + 650.0 && has >= 2000.0 {
                get(w, smg(team));
            }
        }
        let armor = |w: &World| cs_player(w, id).map_or((0.0, false), |p| (p.armor, p.helmet));
        let (vest, helmet) = armor(w);
        if (vest < 100.0 || !helmet) && money(w) >= 1000.0 && primary(w).is_some() {
            get(w, "vesthelm");
        } else if vest < 100.0 && money(w) >= 650.0 {
            get(w, "vest");
        }
        if team == CS_TEAM_CT && money(w) >= 400.0 + 300.0 && cs_player(w, id).is_some_and(|p| !p.defuser) {
            get(w, "defuser");
        }
        if money(w) >= 300.0 {
            get(w, "hegrenade");
        }
        if money(w) >= 200.0 && self.rng.random_float(0.0, 1.0) < 0.5 {
            get(w, "flashbang");
        }
        if team == CS_TEAM_T && money(w) >= 300.0 && self.rng.random_float(0.0, 1.0) < 0.3 {
            get(w, "smokegrenade");
        }
    }

    // ── Seeing ──────────────────────────────────────────────────────────

    fn perceive(&mut self, w: &World, id: i32, t: f64) {
        let Some(p) = cs_player(w, id) else { return };
        if t - p.flash_at < p.flash_duration * 0.7 && p.flash_alpha > 100.0 {
            return;
        }
        let eye = eye_position(w, id);
        let rad = |d: f64| d * std::f64::consts::PI / 180.0;
        let cos_half = js::cos(rad(self.skill.fov / 2.0));
        let (yaw, pitch) = (rad(self.view.y), rad(self.view.x));
        let fwd = vec3(js::cos(pitch) * js::cos(yaw), js::cos(pitch) * js::sin(yaw), -js::sin(pitch));
        let mut best: Option<(i32, Vec3)> = None;
        let mut best_dist = f64::INFINITY;
        let keep = self.target;
        for other in players(w) {
            let (Some(o), Some(e)) = (cs_player(w, other), w.entity(other)) else { continue };
            if !w.is_alive(other) || !is_enemy(w, id, other) {
                continue;
            }
            let c = vec3(e.origin.x, e.origin.y, e.origin.z + if o.mv.ducked { 40.0 } else { 56.0 });
            let by = c - eye;
            let d = js::hypot(&[by.x, by.y, by.z]);
            if d < 1.0 {
                continue;
            }
            let heard = t - o.last_noise_at < 0.5 && d < o.noise_range;
            let in_cone = (fwd.x * by.x + fwd.y * by.y + fwd.z * by.z) / d >= cos_half || d < 120.0;
            if !(in_cone || heard && other == keep) {
                if heard && best.is_none() && self.target < 0 {
                    self.last_seen = c;
                }
                continue;
            }
            if !line_clear(w, eye, c) {
                continue;
            }
            if d < best_dist || other == keep {
                best = Some((other, e.origin));
                best_dist = if other == keep { -1.0 } else { d };
            }
        }
        if let Some((seen, at)) = best {
            if seen != self.target || t - self.seen_at > 1.0 {
                self.first_seen_at = t;
                self.aim_head = self.rng.random_float(0.0, 1.0) < HEAD_AIM[self.skill.level];
                self.shots = 0;
            }
            self.target = seen;
            self.seen_at = t;
            self.last_seen = at;
        }
    }

    // ── Fighting ────────────────────────────────────────────────────────

    /// Aims and shoots. Whether it goes on walking.
    fn fight(&mut self, w: &mut World, id: i32, enemy: i32, cmd: &mut UserCmd, t: f64) -> bool {
        let (Some(p), Some(me)) = (cs_player(w, id), w.entity(id)) else { return false };
        let (Some(o), Some(foe)) = (cs_player(w, enemy), w.entity(enemy)) else { return false };
        let x = p.active_weapon();
        let gun = x.filter(|x| x.is_gun());
        let slot = |s: i32| p.weapons[s as usize].as_ref();
        let first = slot(SLOT_PRIMARY).or(slot(SLOT_SECONDARY)).map(|x| x.info.slot);
        if gun.is_some_and(|g| g.clip <= 0 && g.reserve <= 0) {
            let from_primary = gun.is_some_and(|g| g.info.slot == SLOT_PRIMARY);
            let pistol = from_primary && slot(SLOT_SECONDARY).is_some();
            cmd.weapon_select = if pistol { SLOT_SECONDARY + 1 } else { 3 };
        } else if gun.is_none() && !(x.is_some_and(CsWeapon::is_pouch) && self.grenade_stage > 0) {
            let knife = x.is_some_and(|x| x.info.category == Category::Knife);
            if let Some(slot) = first.filter(|_| !knife || flat(foe.origin, me.origin) > 150.0) {
                cmd.weapon_select = slot + 1;
            }
        }
        let eye = eye_position(w, id);
        let aim_z = match (self.aim_head, o.mv.ducked) {
            (true, true) => 44.0,
            (true, false) => 62.0,
            (false, true) => 32.0,
            (false, false) => 46.0,
        };
        if t >= self.next_aim {
            self.next_aim = t + self.skill.aim_track_interval;
            let err = self.skill.aim_error * if gun.is_some_and(|g| g.zoom_level > 0) { 0.35 } else { 1.0 };
            let x = self.rng.random_float(-err, err);
            self.aim_err = (x, self.rng.random_float(-err, err));
        }
        let aim = vec3(foe.origin.x - eye.x, foe.origin.y - eye.y, foe.origin.z + aim_z - eye.z);
        let dist = js::hypot(&[aim.x, aim.y, aim.z]);
        let ang = vector_angles(aim);
        let mut pitch = angle_normalize(ang.x) + self.aim_err.0;
        let mut yaw = ang.y + self.aim_err.1;
        let control = SPRAY_CONTROL[self.skill.level];
        pitch -= p.aim_punch.x * WEAPON_RECOIL_SCALE * control;
        yaw -= p.aim_punch.y * WEAPON_RECOIL_SCALE * control;
        struct Out {
            clip: i32,
            reserve: i32,
            zooms: bool,
            next_primary: f64,
            next_secondary: f64,
            auto: bool,
            sniper: bool,
        }
        let gun = gun.map(|g| Out {
            clip: g.clip,
            reserve: g.reserve,
            zooms: g.info.zoom_levels > 0 && g.zoom_level == 0,
            next_primary: g.next_primary_attack,
            next_secondary: g.next_secondary_attack,
            auto: g.info.full_auto,
            sniper: g.info.category == Category::Sniper,
        });
        let err = self.turn(pitch, yaw);
        if self.try_grenade(w, id, dist, cmd, t) {
            return false;
        }
        let reacted = t - self.first_seen_at >= self.skill.reaction_time;
        if gun.as_ref().is_some_and(|g| g.clip <= 0 && g.reserve > 0) {
            cmd.buttons |= IN_RELOAD;
            return true;
        }
        if gun.as_ref().is_some_and(|g| g.zooms && dist > 400.0 && t >= g.next_secondary) {
            cmd.buttons |= IN_ATTACK2;
        }
        let tolerance = js::max(1.5, js::min(8.0, (900.0 / js::max(dist, 50.0)) * 1.5));
        if reacted && err < tolerance && t >= self.pause_until {
            if gun.as_ref().is_none_or(|g| g.auto) || w.tick_count % 2 == 0 {
                cmd.buttons |= IN_ATTACK;
            }
            if gun.as_ref().is_some_and(|g| t >= g.next_primary && g.clip > 0) {
                self.shots += 1;
                if self.shots >= BURST[self.skill.level] && dist > 300.0 {
                    self.shots = 0;
                    self.pause_until = t + 0.25 + 0.15 * (3 - self.skill.level) as f64;
                }
            }
        }
        if dist < 250.0 && self.skill.level >= 1 {
            cmd.side_move = if (t * 1.5).floor() % 2.0 == 0.0 { 250.0 } else { -250.0 };
            return false;
        }
        if self.skill.level >= 2 || gun.is_some_and(|g| g.sniper) {
            return false;
        }
        self.skill.level == 0
    }

    fn try_grenade(&mut self, w: &mut World, id: i32, dist: f64, cmd: &mut UserCmd, t: f64) -> bool {
        if self.grenade_stage == 0 {
            let has = cs_player(w, id)
                .and_then(|p| p.weapons[SLOT_PDA as usize].as_ref())
                .is_some_and(CsWeapon::is_pouch);
            if !has || !(300.0..=1200.0).contains(&dist) {
                return false;
            }
            let chance = GRENADE_CHANCE * TICK_INTERVAL * (1 + self.skill.level) as f64;
            if self.rng.random_float(0.0, 1.0) > chance {
                return false;
            }
            let pouch = cs_player_mut(w, id)
                .and_then(|p| p.weapons[SLOT_PDA as usize].as_mut())
                .and_then(CsWeapon::pouch_mut);
            let Some(pouch) = pouch else { return false };
            if ![GrenadeKind::He, GrenadeKind::Flashbang].into_iter().any(|k| pouch.select(k)) {
                return false;
            }
            self.grenade_stage = 1;
            self.grenade_until = t + 2.5;
        }
        if t > self.grenade_until {
            self.grenade_stage = 0;
            return false;
        }
        let Some(p) = cs_player(w, id) else { return false };
        if p.active_slot != SLOT_PDA {
            cmd.weapon_select = SLOT_PDA + 1;
            return true;
        }
        let Some((x, pouch)) = p.active_weapon().and_then(|x| Some((x, x.pouch()?))) else { return true };
        // A little high, the pin held for a moment, and let go.
        self.view.x = js::max(-89.0, self.view.x - 6.0);
        if self.grenade_stage == 1 && t >= x.next_primary_attack {
            cmd.buttons |= IN_ATTACK;
            if pouch.throw_state == 1 {
                self.grenade_stage = 2;
            }
            return true;
        }
        if self.grenade_stage == 2 {
            self.grenade_stage = 3;
            return true;
        }
        if self.grenade_stage == 3 && pouch.throw_state == 2 {
            self.grenade_stage = 0;
            if let Some(gun) = first_gun(p) {
                cmd.weapon_select = gun + 1;
            }
        }
        true
    }

    fn reload(&mut self, w: &World, id: i32, cmd: &mut UserCmd) {
        let Some(p) = cs_player(w, id) else { return };
        let x = p.active_weapon();
        if let Some(g) = x.filter(|x| x.is_gun()) {
            if f64::from(g.clip) < f64::from(g.info.clip_size) * 0.4 && g.reserve > 0 && !g.in_reload {
                cmd.buttons |= IN_RELOAD;
            }
        } else if !x.is_some_and(CsWeapon::is_c4)
            && let Some(gun) = first_gun(p)
            && cmd.weapon_select == 0
        {
            cmd.weapon_select = gun + 1;
        }
    }

    /// Turns the view as fast as it can. How far off it still is, in degrees.
    fn turn(&mut self, pitch: f64, yaw: f64) -> f64 {
        let max = self.skill.turn_rate * TICK_INTERVAL;
        let by = |d: f64| js::max(-max, js::min(max, d));
        let dy = angle_normalize(yaw - self.view.y);
        let dp = js::max(-89.0, js::min(89.0, pitch)) - self.view.x;
        self.view.y = angle_normalize(self.view.y + by(dy));
        self.view.x = js::max(-89.0, js::min(89.0, self.view.x + by(dp)));
        js::hypot(&[angle_normalize(yaw - self.view.y), pitch - self.view.x])
    }

    fn look_along(&mut self, at: Vec3) {
        let (dx, dy) = (self.intent.look.x - at.x, self.intent.look.y - at.y);
        if dx * dx + dy * dy >= 16.0 {
            self.turn(0.0, js::atan2(dy, dx) * 180.0 / std::f64::consts::PI);
        }
    }

    // ── Objectives ──────────────────────────────────────────────────────

    /// Sets where to go, and the keys to plant or defuse. Whether to walk there.
    fn objective(&mut self, w: &World, crew: &Crew, id: i32, cmd: &mut UserCmd, t: f64) -> bool {
        let targets = bomb_targets(w);
        if cs(w).mode == CsMode::Dm || targets.is_empty() {
            return self.hunt(w, crew, id);
        }
        let (Some(me), Some(p)) = (w.entity(id), cs_player(w, id)) else { return false };
        let serial = cs(w).round_serial;
        if self.site_round != serial {
            self.site_round = serial;
            // The Terrorists agree on a site by the round, the others split.
            let played = w.rules().map_or(0, |r| r.rounds_played as usize);
            self.site = if me.team == CS_TEAM_T { played * 7 + 3 } else { id as usize } % targets.len();
            self.plan(w, crew, id, &targets);
        }
        if t < self.depart_at {
            return false;
        }
        let middle = |at: usize| w.entity(targets[at]).map_or(Vec3::ZERO, |e| e.world_space_center());
        let site = middle(self.site.min(targets.len() - 1));
        let bomb = cs(w).planted.as_ref().and_then(|b| w.get(b.entity)).map(|e| e.origin);
        if me.team == CS_TEAM_T {
            if p.has_c4() {
                if in_bomb_target(w, id) {
                    if p.active_slot == SLOT_PDA2 {
                        cmd.buttons |= IN_ATTACK;
                    } else {
                        cmd.weapon_select = SLOT_PDA2 + 1;
                    }
                    self.turn(60.0, self.view.y);
                    return false;
                }
                self.route(me.origin, t, site);
                return true;
            }
            if let Some(at) = dropped_bomb(w).filter(|_| bomb.is_none()) {
                self.goal = at;
                return true;
            }
            if let Some(at) = bomb {
                return self.hold_near(crew, me.origin, t, at);
            }
            if self.lurk && targets.len() > 1 {
                return self.hold_near(crew, me.origin, t, middle((self.site + 1) % targets.len()));
            }
            if flat(site, me.origin) < 220.0 {
                return false;
            }
            self.route(me.origin, t, site);
            return true;
        }
        let Some(at) = bomb else { return self.hold_near(crew, me.origin, t, site) };
        if can_reach_bomb(w, id, at, self.view) || flat(at, me.origin) < 40.0 {
            let eye = eye_position(w, id);
            let ang = vector_angles(vec3(at.x - eye.x, at.y - eye.y, at.z + 4.0 - eye.z));
            self.view = vec3(js::max(-89.0, js::min(89.0, angle_normalize(ang.x))), ang.y, 0.0);
            cmd.buttons |= IN_USE;
            return false;
        }
        self.goal = at;
        true
    }

    /// When it leaves, the place its way goes through, and whether it lurks.
    fn plan(&mut self, w: &World, crew: &Crew, id: i32, targets: &[i32]) {
        let Some(me) = w.entity(id) else { return };
        let late = if has_c4(w, id) {
            0.0
        } else {
            self.rng.random_float(0.0, if me.team == CS_TEAM_T { 1.0 } else { 2.5 })
        };
        self.depart_at = js::max(w.curtime, cs(w).freeze_ends_at) + late;
        self.hold = None;
        self.lurk = targets.len() > 1 && is_lurker(w, id);
        let Some(site) = w.entity(targets[self.site.min(targets.len() - 1)]) else { return };
        let (site, from) = (site.world_space_center(), me.origin);
        let d = flat(site, from);
        let detour = if me.team == CS_TEAM_T { T_DETOUR } else { CT_DETOUR };
        self.via = random_spot(&mut self.rng, crew.mesh().as_deref(), |at| {
            let left = flat(site, at);
            left > 0.25 * d && left < 0.75 * d && flat(at, from) + left < detour * d
        });
        self.via_until = self.depart_at + VIA_TIMEOUT;
    }

    /// To a place through the one of this round, until that is reached, cannot be, or takes too long.
    fn route(&mut self, at: Vec3, t: f64, to: Vec3) {
        let f = &self.follower;
        let lost =
            |via: Vec3| f.has_path && !f.path.reached_goal && f.goal.x == via.x && f.goal.y == via.y;
        if let Some(via) = self.via.filter(|via| !lost(*via) && t < self.via_until && flat(*via, at) > 160.0) {
            self.goal = via;
            return;
        }
        self.via = None;
        self.goal = to;
    }

    /// To its own spot near a place, and stays there. Whether it is on the way.
    fn hold_near(&mut self, crew: &Crew, at: Vec3, t: f64, around: Vec3) -> bool {
        let hold = match self.hold.filter(|_| flat(around, self.hold_around) <= 64.0) {
            Some(hold) => hold,
            None => {
                self.hold_around = around;
                let near = |p: Vec3| {
                    let r = flat(p, around);
                    r > HOLD_MIN && r < HOLD_MAX && (p.z - around.z).abs() < 160.0
                };
                random_spot(&mut self.rng, crew.mesh().as_deref(), near).unwrap_or(around)
            }
        };
        self.hold = Some(hold);
        if flat(hold, at) < 48.0 {
            self.via = None;
            return false;
        }
        self.route(at, t, hold);
        true
    }

    fn hunt(&mut self, w: &World, crew: &Crew, id: i32) -> bool {
        let Some(at) = w.entity(id).map(|e| e.origin) else { return false };
        let mut best = None;
        let mut best_dist = f64::INFINITY;
        for o in players(w).filter(|o| w.is_alive(*o) && is_enemy(w, id, *o)) {
            let Some(e) = w.entity(o) else { continue };
            let d = js::hypot(&[e.origin.x - at.x, e.origin.y - at.y, e.origin.z - at.z]);
            if d < best_dist {
                (best, best_dist) = (Some(e.origin), d);
            }
        }
        if let Some(to) = best.filter(|_| self.target >= 0 || best_dist < HUNT_RANGE) {
            self.roam = None;
            self.goal = if self.target >= 0 { self.last_seen } else { to };
            return true;
        }
        let t = w.curtime;
        if self.roam.is_none_or(|to| t > self.roam_until || flat(to, at) < 96.0) {
            self.roam = random_spot(&mut self.rng, crew.mesh().as_deref(), |_| true);
            self.roam_until = t + self.rng.random_float(8.0, 16.0);
        }
        let Some(to) = self.roam.or(best) else { return false };
        self.goal = to;
        true
    }
}

fn first_gun(p: &player::CsPlayer) -> Option<i32> {
    let slot = |s: i32| p.weapons[s as usize].as_ref();
    slot(SLOT_PRIMARY).or(slot(SLOT_SECONDARY)).map(|x| x.info.slot)
}

/// All bots of a match behind the host's seam.
pub struct CsBots {
    pub crew: Crew,
    brains: BTreeMap<i32, CsBot>,
}

impl CsBots {
    pub fn new(crew: Crew) -> Self {
        Self { crew, brains: BTreeMap::new() }
    }
}

impl BotDriver for CsBots {
    fn added(&mut self, _: &mut World, entity: i32, difficulty: i32) {
        let level = match difficulty {
            0 => BotDifficulty::Easy,
            2 => BotDifficulty::Hard,
            3 => BotDifficulty::Expert,
            _ => BotDifficulty::Normal,
        };
        self.brains.insert(entity, CsBot::new(entity, level));
    }
    fn left(&mut self, entity: i32) {
        self.brains.remove(&entity);
    }
    /// There is one map, whose mesh stays.
    fn new_level(&mut self, _: &mut World) {
        if let Some(mesh) = self.crew.mesh() {
            self.crew = Crew::with_mesh(mesh);
        }
    }
    fn think(&mut self, w: &mut World, entity: i32) -> UserCmd {
        let Self { crew, brains } = self;
        brains.get_mut(&entity).map_or_else(UserCmd::default, |bot| bot.think(w, crew, entity))
    }
}
