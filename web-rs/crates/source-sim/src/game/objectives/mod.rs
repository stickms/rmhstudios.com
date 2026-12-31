//! `sim/entities/objectives.ts`: what the control points, capture areas, rounds and timers share.
//!
//! Unlike the other entities, an objective's state is not in its class but here in [`Objectives`], by entity id:
//! a point, its areas, the master and the timers call into one another in the middle of their own thinks, and a
//! class is out of its slot while it runs. The classes only hand the world's calls on.
//!
//! Flags are in [`super::flags`], the payload's train and watcher in [`super::train`].

pub(crate) mod area;
pub(crate) mod logic;
pub(crate) mod point;
pub(crate) mod timer;

pub(crate) use area::death_may_block;
pub use area::{Area, AreaTeam, CaptureArea};
pub use logic::{ArenaLogic, KothLogic, RoundWin, RulesProxy};
pub use point::calc_num_rounds_remaining;
pub use point::{Master, Point, PointTeam, Round};
pub use timer::Timer;

use super::entity::*;
use super::rules::{GR_STATE_INIT, GR_STATE_PREGAME, GR_STATE_STALEMATE, GR_STATE_STARTGAME, GameRules};
use super::v::js;
use super::world::{Factory, World};
use crate::constants::*;
use crate::events::{Recipients, SimEvent, SoundEvent};
use crate::net::snapshot::NetValue;
use std::any::Any;
use std::collections::HashMap;

pub const MAX_CONTROL_POINTS: usize = 8;
pub const MAX_PREVIOUS_POINTS: usize = 3;
pub const MAX_CONTROL_POINT_GROUPS: usize = 8;
pub const TEAM_INVALID: i32 = -1;
pub const MP_CAPSTYLE: i32 = 1;
pub const MP_BLOCKSTYLE: i32 = 1;
pub const MP_CAPDETERIORATE_TIME: f64 = 90.0;
const NET_OBJECTIVE: u32 = 196;

/// A mode's name (an alias, so that serde does not take it to be borrowed from a checkpoint).
pub type GameType = &'static str;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Objectives {
    /// The points, areas, masters, rounds and timers, each in the order they spawned.
    pub point_ids: Vec<i32>,
    pub area_ids: Vec<i32>,
    pub master_ids: Vec<i32>,
    pub round_ids: Vec<i32>,
    pub timer_ids: Vec<i32>,
    pub points: HashMap<i32, Point>,
    pub areas: HashMap<i32, Area>,
    pub masters: HashMap<i32, Master>,
    pub rounds: HashMap<i32, Round>,
    pub timers: HashMap<i32, Timer>,
    /// The master's points by their index.
    pub sorted: Vec<i32>,
    pub playing_mini_rounds: bool,
    pub base_control_point: [i32; 4],
    pub timer_in_hud: Option<i32>,
    pub koth_timers: [Option<i32>; 4],
    cap_in_progress_buffer: f64,
    pub ctf_overtime_allowed: bool,
    pub ctf_capture_bonus_time: f64,
    original_wave_times: [f64; 4],
    /// "", "ctf", "cp", "cp_ad", "koth", "pl" or "arena".
    #[serde(with = "crate::game::checkpoint::game_type")]
    pub game_type: GameType,
    pub is_koth: bool,
    pub is_arena: bool,
    pub arena_cap_enable_time: f64,
    pub stalemate_on_timelimit: bool,
    pub team_goal: [String; 4],
    pub team_role: [f64; 4],
    pub required_observer_target: i32,
    pub cap_layout: String,
    control_spawns: [[bool; MAX_CONTROL_POINTS]; 4],
    resource: Option<Handle>,
    /// The name of the mini-round played last.
    last_played_round: String,
}

impl Objectives {
    pub fn new() -> Self {
        Self {
            base_control_point: [-1; 4],
            ctf_overtime_allowed: true,
            ctf_capture_bonus_time: -1.0,
            original_wave_times: [-1.0; 4],
            required_observer_target: -1,
            ..Self::default()
        }
    }

    pub fn master(&self) -> Option<i32> {
        self.master_ids.first().copied()
    }

    pub fn point_by_index(&self, index: i32) -> Option<&Point> {
        let id = *self.sorted.get(usize::try_from(index).ok()?)?;
        self.points.get(&id)
    }

    fn forget(&mut self, id: i32) {
        for list in
            [&mut self.point_ids, &mut self.area_ids, &mut self.master_ids, &mut self.round_ids, &mut self.timer_ids]
        {
            list.retain(|&i| i != id);
        }
        self.points.remove(&id);
        self.areas.remove(&id);
        self.masters.remove(&id);
        self.rounds.remove(&id);
        self.timers.remove(&id);
        if self.timer_in_hud == Some(id) {
            self.timer_in_hud = None;
        }
        for t in &mut self.koth_timers {
            if *t == Some(id) {
                *t = None;
            }
        }
        self.sorted.retain(|&i| i != id);
    }
}

pub(crate) fn team_index(team: i32) -> Option<usize> {
    usize::try_from(team).ok().filter(|&t| t < 4)
}

/// 1 for red's outputs, 2 for blue's.
pub(crate) fn team_output_index(team: i32) -> usize {
    match team {
        TF_TEAM_RED => 1,
        TF_TEAM_BLUE => 2,
        _ => 0,
    }
}

/// Fires the team's own of two outputs.
pub(crate) fn fire_for_team(world: &mut World, id: i32, team: i32, red: &str, blue: &str) {
    let name = match team_output_index(team) {
        1 => red,
        2 => blue,
        _ => return,
    };
    fire(world, id, name);
}

pub(crate) fn fire(world: &mut World, id: i32, output: &str) {
    let me = world.entity(id).map(EntityCore::handle);
    world.fire_output(id, output, me, "", 0.0);
}

pub(crate) fn sound(world: &mut World, name: &str, entity: i32) {
    world.emit_sound(SoundEvent { name: name.into(), entity, ..SoundEvent::default() });
}

pub(crate) fn team_sound(world: &mut World, name: &str, entity: i32, team: i32) {
    world.events.push(SimEvent::Sound(SoundEvent {
        name: name.into(),
        entity,
        recipients: Recipients { team: Some(team), ..Recipients::default() },
        ..SoundEvent::default()
    }));
}

pub fn in_waiting_for_players(rules: &GameRules) -> bool {
    matches!(rules.state, GR_STATE_INIT | GR_STATE_PREGAME | GR_STATE_STARTGAME)
}

pub fn should_score_per_round(world: &World) -> bool {
    let o = &world.objectives;
    !o.master().and_then(|m| o.masters.get(&m)).is_some_and(|m| m.score_per_capture)
}

fn find_point_by_name(world: &World, name: &str) -> Option<i32> {
    let lower = name.to_lowercase();
    world.objectives.point_ids.iter().copied().find(|&p| world.entity(p).is_some_and(|e| e.targetname_lower() == lower))
}

/// The team spawns: their ids, and the point each is tied to.
fn team_spawns(world: &World) -> Vec<(i32, String)> {
    world
        .find_by_classname("info_player_teamspawn")
        .into_iter()
        .filter_map(|s| Some((s, world.class::<super::spawn::TeamSpawn>(s)?.control_point_name.clone())))
        .collect()
}

pub fn farthest_owned_control_point(world: &World, team: i32, with_spawnpoints: bool) -> i32 {
    let o = &world.objectives;
    let Some(t) = team_index(team) else { return -1 };
    let owned_end = o.base_control_point[t];
    if owned_end == -1 {
        return -1;
    }
    let n = o.sorted.len() as i32;
    let (walk, enemy_end) = if owned_end != 0 { (-1, 0) } else { (1, n - 1) };
    let mut farthest = owned_end;
    let mut p = owned_end;
    while p != enemy_end {
        if o.point_by_index(p).is_none_or(|pt| pt.owner_team != team) {
            break;
        }
        let spawns = usize::try_from(p).ok().and_then(|p| o.control_spawns[t].get(p)).copied().unwrap_or(false);
        if !with_spawnpoints || spawns {
            farthest = p;
        }
        p += walk;
    }
    farthest
}

/// The points before this one, in the mode's order, are the team's.
pub fn team_may_capture_point(world: &World, rules: &GameRules, team: i32, point_index: i32) -> bool {
    let o = &world.objectives;
    let Some(point) = o.point_by_index(point_index) else { return false };
    let needed = point.previous_point_index(world, team, 0);
    if needed == point_index {
        return true;
    }
    if point.locked {
        return false;
    }
    if needed == -1 {
        if o.is_arena {
            return rules.state == GR_STATE_STALEMATE && o.arena_cap_enable_time <= world.curtime;
        }
        if !o.playing_mini_rounds {
            let farthest = farthest_owned_control_point(world, team, false);
            return (farthest - point_index).abs() <= 1;
        }
        return true;
    }
    (0..MAX_PREVIOUS_POINTS).all(|i| {
        let needed = point.previous_point_index(world, team, i);
        needed == -1 || o.point_by_index(needed).is_some_and(|p| p.owner_team == team)
    })
}

/// No capture in progress holds the round open.
pub fn timer_may_expire(world: &mut World) -> bool {
    let now = world.curtime;
    let o = &mut world.objectives;
    if o.sorted.iter().any(|p| o.points.get(p).is_some_and(|p| p.capping_team != TEAM_UNASSIGNED)) {
        o.cap_in_progress_buffer = now + 0.1;
        return false;
    }
    if o.cap_in_progress_buffer >= now {
        return false;
    }
    !(o.ctf_overtime_allowed && super::flags::any_flag_away(world)) && super::train::timers_may_expire(world)
}

/// Each team spawns at its farthest point.
pub fn recalculate_control_point_state(world: &mut World) {
    let o = &world.objectives;
    if o.master_ids.is_empty() || o.playing_mini_rounds {
        return;
    }
    for team in [TF_TEAM_RED, TF_TEAM_BLUE] {
        let farthest = farthest_owned_control_point(world, team, true);
        if farthest == -1 {
            continue;
        }
        for (s, name) in team_spawns(world) {
            if name.is_empty() || world.entity(s).is_none_or(|e| e.team != team) {
                continue;
            }
            let Some(cp) = find_point_by_name(world, &name) else { continue };
            let off = world.objectives.points.get(&cp).is_some_and(|p| p.point_index != farthest);
            if let Some(c) = world.class_mut::<super::spawn::TeamSpawn>(s) {
                c.disabled = off;
            }
        }
    }
}

pub fn setup_control_spawns(world: &mut World) {
    if world.objectives.playing_mini_rounds {
        return;
    }
    world.objectives.control_spawns = Default::default();
    for (s, name) in team_spawns(world) {
        if name.is_empty() {
            continue;
        }
        let Some(cp) = find_point_by_name(world, &name) else { continue };
        let index = world.objectives.points.get(&cp).map(|p| p.point_index);
        if let (Some(t), Some(i)) = (
            world.entity(s).and_then(|e| team_index(e.team)),
            index.and_then(|i| usize::try_from(i).ok()).filter(|&i| i < MAX_CONTROL_POINTS),
        ) {
            world.objectives.control_spawns[t][i] = true;
        }
        if let Some(c) = world.class_mut::<super::spawn::TeamSpawn>(s) {
            c.disabled = true;
        }
    }
    recalculate_control_point_state(world);
}

pub fn set_team_respawn_wave_time(world: &mut World, rules: &mut GameRules, team: i32, value: f64) {
    let Some(t) = team_index(team) else { return };
    let v = if value < 0.0 { 0.0 } else { value };
    if world.objectives.original_wave_times[t] < 0.0 {
        world.objectives.original_wave_times[t] = v;
    }
    rules.set_team_respawn_wave_time(team, v);
}

pub fn add_team_respawn_wave_time(world: &mut World, rules: &mut GameRules, team: i32, value: f64) {
    let Some(t) = team_index(team) else { return };
    let mut current = rules.team_respawn_wave_times[t];
    if current < 0.0 {
        current = rules.options.respawn_wave_time;
    }
    if world.objectives.original_wave_times[t] < 0.0 {
        world.objectives.original_wave_times[t] = current;
    }
    rules.set_team_respawn_wave_time(team, js::max(0.0, current + value));
}

pub fn restore_original_wave_times(world: &mut World, rules: &mut GameRules) {
    let times = world.objectives.original_wave_times;
    for (t, v) in times.into_iter().enumerate() {
        if v >= 0.0 {
            rules.set_team_respawn_wave_time(t as i32, v);
        }
    }
}

/// SetupSpawnPointsForRound: a mini-round's spawns.
pub(crate) fn setup_spawn_points_for_round(world: &mut World, round: &str, points: &[i32]) {
    for (s, control_point) in team_spawns(world) {
        let Some((blue, red)) = world
            .class::<super::spawn::TeamSpawn>(s)
            .map(|c| (c.round_blue_spawn.to_lowercase(), c.round_red_spawn.to_lowercase()))
        else {
            continue;
        };
        let lower = control_point.to_lowercase();
        let in_round = points.iter().copied().find(|&p| world.entity(p).is_some_and(|e| e.targetname_lower() == lower));
        let team = if !control_point.is_empty() && in_round.is_some() {
            Some(
                find_point_by_name(world, &control_point)
                    .and_then(|p| world.objectives.points.get(&p))
                    .map_or(TEAM_UNASSIGNED, |p| p.owner_team),
            )
        } else if !blue.is_empty() && blue == round {
            Some(TF_TEAM_BLUE)
        } else if !red.is_empty() && red == round {
            Some(TF_TEAM_RED)
        } else {
            None
        };
        if let Some(c) = world.class_mut::<super::spawn::TeamSpawn>(s) {
            c.disabled = team.is_none();
        }
        if let (Some(team), Some(e)) = (team, world.entity_mut(s)) {
            e.team = team;
        }
    }
}

// ── The objective resource ───────────────────────────────────────────────

/// tf_objective_resource: what every client's HUD reads of the objectives.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ObjectiveResource;

impl Class for ObjectiveResource {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let h = world.entity_mut(id).map(|e| {
            e.preserved = true;
            e.handle()
        });
        world.objectives.resource = h;
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_OBJECTIVE)
    }

    fn net_field_in(&self, world: &World, rules: Option<&GameRules>, _: &EntityCore, name: &str) -> NetValue {
        let o = &world.objectives;
        let n = |v: i32| NetValue::Num(f64::from(v));
        let id = |e: Option<i32>| n(e.unwrap_or(-1));
        let text = |s: &str| NetValue::Str(s.into());
        let caps = |t: i32| NetValue::Num(rules.map_or(0.0, |r| r.flag_captures[t as usize]));
        let (red, blue) = (TF_TEAM_RED as usize, TF_TEAM_BLUE as usize);
        match name {
            "gameType" => text(o.game_type),
            "numPoints" => n(o.sorted.len() as i32),
            "playingMiniRounds" => NetValue::Bool(o.playing_mini_rounds),
            "timerInHud" => id(o.timer_in_hud),
            "redKothTimer" => id(o.koth_timers[red]),
            "blueKothTimer" => id(o.koth_timers[blue]),
            "redFlagCaps" => caps(TF_TEAM_RED),
            "blueFlagCaps" => caps(TF_TEAM_BLUE),
            "flagCapLimit" => n(if o.game_type == "ctf" { 3 } else { 0 }),
            "redBasePoint" => n(o.base_control_point[red]),
            "blueBasePoint" => n(o.base_control_point[blue]),
            "capLayout" => text(&o.cap_layout),
            "redGoal" => text(&o.team_goal[red]),
            "blueGoal" => text(&o.team_goal[blue]),
            "redRole" => NetValue::Num(o.team_role[red]),
            "blueRole" => NetValue::Num(o.team_role[blue]),
            "arenaCapEnableAt" => NetValue::Num(o.arena_cap_enable_time),
            "requiredObserverTarget" => n(o.required_observer_target),
            "redZone" => NetValue::Bool(zone_of(world, TF_TEAM_RED).is_some()),
            "blueZone" => NetValue::Bool(zone_of(world, TF_TEAM_BLUE).is_some()),
            "redZoneX" => NetValue::Num(zone_of(world, TF_TEAM_RED).map_or(0.0, |z| z.x)),
            "redZoneY" => NetValue::Num(zone_of(world, TF_TEAM_RED).map_or(0.0, |z| z.y)),
            "blueZoneX" => NetValue::Num(zone_of(world, TF_TEAM_BLUE).map_or(0.0, |z| z.x)),
            "blueZoneY" => NetValue::Num(zone_of(world, TF_TEAM_BLUE).map_or(0.0, |z| z.y)),
            _ => NetValue::Num(0.0),
        }
    }
}

/// The centre of the team's last enabled capture zone, for its carrier's compass.
fn zone_of(world: &World, team: i32) -> Option<crate::Vec3> {
    world.find_by_classname("func_capturezone").into_iter().rev().find_map(|z| {
        let zone = world.class::<super::flags::CaptureZone>(z)?;
        let e = world.entity(z)?;
        (e.team == team && !zone.base.disabled).then(|| e.world_space_center())
    })
}

pub fn ensure_objective_resource(world: &mut World, rules: &mut GameRules) {
    if world.objectives.resource.is_some_and(|h| world.get(h).is_some()) {
        return;
    }
    world.spawn_entity(rules, "tf_objective_resource", |_| {});
}

/// An objective leaving the world takes its state with it.
pub(crate) fn forget(world: &mut World, id: i32) {
    world.objectives.forget(id);
}

pub fn factories() -> impl Iterator<Item = (&'static str, Factory)> {
    let own: [(&str, Factory); 1] = [("tf_objective_resource", || Box::new(ObjectiveResource))];
    own.into_iter().chain(point::FACTORIES).chain(area::FACTORIES).chain(timer::FACTORIES).chain(logic::FACTORIES)
}
