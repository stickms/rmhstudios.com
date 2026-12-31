//! `TriggerAreaCapture` (`sim/entities/control-points.ts`): trigger_capture_area.

use super::point::{capture_blocked, capture_end, capture_interrupted, capture_start, set_owner};
use super::*;
use crate::Vec3;
use crate::events::CaptureEvent;
use crate::game::conditions::tf_cond;
use crate::game::player::Player;
use crate::game::text::{atof, atoi};
use crate::game::triggers::{SF_TRIGGER_ALLOW_CLIENTS, Trigger, TriggerBase};

pub const AREA_THINK_TIME: f64 = 0.1;
pub const MAX_AREA_CAPPERS: usize = 9;
const TIME_EPS: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AreaTeam {
    pub num_required_to_cap: f64,
    pub can_cap: bool,
    spawn_adjust: f64,
    num_required_to_start_cap: f64,
    num_touching: f64,
    blocked_touching: f64,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Blocker {
    player: i32,
    cap_attempt: u32,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Area {
    cap_point_name: String,
    cap_time: f64,
    pub team_data: [AreaTeam; 4],
    pub point: Option<Handle>,
    /// The point's index as last seen: a removed point still has one.
    point_index: Option<i32>,
    pub capturing: bool,
    pub capturing_team: i32,
    pub owning_team: i32,
    pub team_in_zone: i32,
    pub time_remaining: f64,
    last_reduction_time: f64,
    pub blocked: bool,
    cap_attempt: u32,
    blockers: Vec<Blocker>,
    think_at: Option<f64>,
}

/// Who is in the area, as the class has it.
type Touching = Vec<Handle>;

fn stealthed(p: &Player) -> bool {
    p.cond.has(tf_cond::STEALTHED) || p.cond.has(tf_cond::STEALTHED_BLINK)
}

fn invulnerable(p: &Player) -> bool {
    [
        tf_cond::INVULNERABLE,
        tf_cond::INVULNERABLE_HIDE_UNLESS_DAMAGED,
        tf_cond::INVULNERABLE_USER_BUFF,
        tf_cond::INVULNERABLE_CARD_EFFECT,
    ]
    .into_iter()
    .any(|c| p.cond.has(c))
}

fn may_capture(p: &Player, team: i32) -> bool {
    !(stealthed(p)
        || invulnerable(p)
        || p.cond.has(tf_cond::MEGAHEAL)
        || p.cond.has(tf_cond::PHASE)
        || (p.cond.has(tf_cond::STUNNED) && p.mv.stun_amount >= 1.0)
        || (p.cond.has(tf_cond::DISGUISED) && p.disguise_team != team))
}

fn capture_value(p: &Player) -> f64 {
    if p.player_class != TF_CLASS_SCOUT {
        1.0
    } else if MP_CAPSTYLE == 1 {
        2.0
    } else {
        10.0
    }
}

fn area(world: &mut World, id: i32) -> Option<&mut Area> {
    world.objectives.areas.get_mut(&id)
}

fn point_of(world: &World, id: i32) -> Option<i32> {
    let a = world.objectives.areas.get(&id)?;
    let p = world.get(a.point?)?.id;
    world.objectives.points.contains_key(&p).then_some(p)
}

fn set_area_think(world: &mut World, id: i32, at: f64) {
    if let Some(a) = area(world, id) {
        a.think_at = Some(at);
    }
    if let Some(e) = world.entity_mut(id) {
        e.next_think = at;
    }
}

fn set_cap_time_remaining(world: &mut World, id: i32, t: f64) {
    let Some(a) = area(world, id) else { return };
    a.time_remaining = t;
    let mut pct = 0.0;
    if a.capturing_team != 0 {
        pct = a.time_remaining / a.cap_time;
        if MP_CAPSTYLE == 1 {
            let required = team_index(a.capturing_team).map_or(0.0, |t| a.team_data[t].num_required_to_cap);
            pct = a.time_remaining / (a.cap_time * 2.0 * required);
        }
    }
    let point = a.point;
    if let Some(p) = point.and_then(|h| world.get(h)).map(|e| e.id)
        && let Some(p) = world.objectives.points.get_mut(&p)
    {
        p.cap_percent = pct;
    }
}

fn set_num_cappers(world: &mut World, id: i32, n: f64, blocked: bool) {
    let me = world.entity(id).map(EntityCore::handle);
    world.fire_output(id, "OnNumCappersChanged", me, &format!("{n}"), 0.0);
    let n2 = if blocked { -1.0 } else { n };
    world.fire_output(id, "OnNumCappersChanged2", me, &format!("{n2}"), 0.0);
    crate::game::train::area_cappers(world, id, n2 as i32);
}

fn update_num_players(world: &mut World, id: i32, blocked: bool) {
    let Some(p) = point_of(world, id) else { return };
    let Some(a) = world.objectives.areas.get(&id) else { return };
    let (capturing_team, counts) = (a.capturing_team, a.team_data.map(|d| d.num_touching));
    for i in 0..4 {
        if i >= 2 && i as i32 == capturing_team {
            set_num_cappers(world, id, counts[i], blocked);
        }
        if let Some(point) = world.objectives.points.get_mut(&p) {
            point.num_players[i] = counts[i];
        }
    }
}

fn update_blocked(world: &mut World, id: i32) {
    let Some(p) = point_of(world, id) else { return };
    let blocked = world.objectives.areas.get(&id).is_some_and(|a| a.blocked);
    if let Some(point) = world.objectives.points.get_mut(&p) {
        point.blocked = blocked;
    }
    capture_interrupted(world, p, blocked);
}

fn capping_players(world: &World, team: i32, touching: &Touching) -> Vec<i32> {
    (1..=MAX_PLAYERS as i32)
        .filter(|&i| world.entity(i).is_some_and(|e| e.team == team))
        .filter(|&i| touching.iter().any(|h| h.id == i))
        .take(MAX_AREA_CAPPERS - 1)
        .collect()
}

fn adjust_respawn_times(world: &mut World, rules: &mut GameRules, id: i32, old: i32, new: i32) {
    let Some(a) = world.objectives.areas.get(&id) else { return };
    let data = a.team_data;
    for (team, sign) in [(old, -1.0), (new, 1.0)] {
        if let Some(t) = team_index(team).filter(|&t| t > 1)
            && data[t].spawn_adjust != 0.0
        {
            add_team_respawn_wave_time(world, rules, team, sign * data[t].spawn_adjust);
        }
    }
}

fn break_capture(world: &mut World, id: i32, not_enough_players: bool) {
    let Some(a) = world.objectives.areas.get(&id).filter(|a| a.capturing) else { return };
    let team = a.capturing_team;
    fire_for_team(world, id, team, "OnBreakTeam1", "OnBreakTeam2");
    fire(world, id, "OnBreakCap");
    if let Some(a) = area(world, id) {
        a.capturing = false;
        a.capturing_team = TEAM_UNASSIGNED;
    }
    let point = point_of(world, id);
    if let Some(p) = point.and_then(|p| world.objectives.points.get_mut(&p)) {
        p.capping_team = TEAM_UNASSIGNED;
    }
    if not_enough_players {
        increment_attempt(world, id);
    }
    set_cap_time_remaining(world, id, 0.0);
    if let Some(p) = point {
        capture_end(world, p);
        if let Some(point) = world.objectives.points.get(&p) {
            let e = CaptureEvent {
                kind: "broken",
                point: point.point_index,
                point_name: point.print_name.clone(),
                team,
                cappers: Vec::new(),
            };
            world.events.push(SimEvent::Capture(e));
        }
    }
    set_num_cappers(world, id, 0.0, false);
}

fn increment_attempt(world: &mut World, id: i32) {
    if let Some(a) = area(world, id) {
        a.cap_attempt += 1;
        a.blockers.clear();
    }
}

fn start_capture(world: &mut World, id: i32, team: i32, touching: &Touching) {
    fire_for_team(world, id, team, "OnStartTeam1", "OnStartTeam2");
    fire(world, id, "OnStartCap");
    if let Some(a) = area(world, id) {
        a.capturing_team = team;
    }
    update_num_players(world, id, false);
    let Some(a) = world.objectives.areas.get(&id) else { return };
    let required = team_index(team).map_or(0.0, |t| a.team_data[t].num_required_to_cap);
    let total = if MP_CAPSTYLE == 1 { a.cap_time * 2.0 * required } else { a.cap_time };
    set_cap_time_remaining(world, id, total);
    let now = world.curtime;
    if let Some(a) = area(world, id) {
        a.capturing = true;
        a.blocked = false;
        a.last_reduction_time = now;
    }
    let point = point_of(world, id);
    if let Some(p) = point.and_then(|p| world.objectives.points.get_mut(&p)) {
        p.capping_team = team;
    }
    update_blocked(world, id);
    if let Some(p) = point {
        let cappers = capping_players(world, team, touching);
        capture_start(world, p, team, &cappers);
    }
}

fn end_capture(world: &mut World, rules: &mut GameRules, id: i32, team: i32, touching: &Touching) {
    increment_attempt(world, id);
    fire_for_team(world, id, team, "OnCapTeam1", "OnCapTeam2");
    fire(world, id, "OnEndCap");
    let cappers = capping_players(world, team, touching);
    let old = world.objectives.areas.get(&id).map_or(0, |a| a.owning_team);
    adjust_respawn_times(world, rules, id, old, team);
    if let Some(a) = area(world, id) {
        a.owning_team = team;
        a.capturing = false;
        a.capturing_team = TEAM_UNASSIGNED;
    }
    set_cap_time_remaining(world, id, 0.0);
    if let Some(p) = point_of(world, id) {
        if let Some(point) = world.objectives.points.get_mut(&p) {
            point.capping_team = TEAM_UNASSIGNED;
        }
        set_owner(world, rules, p, team, true, Some(&cappers));
        capture_end(world, p);
    }
    set_num_cappers(world, id, 0.0, false);
}

/// CaptureThink. `in_start_touch` when a player has just walked in.
fn capture_think(world: &mut World, rules: &mut GameRules, id: i32, touching: &Touching, in_start_touch: bool) {
    set_area_think(world, id, world.curtime + AREA_THINK_TIME);
    if !world.objectives.areas.contains_key(&id) {
        return;
    }
    let point = point_of(world, id);
    if let (Some(m), Some(p)) = (world.objectives.master(), point)
        && !super::point::point_is_in_round(world, m, p)
    {
        return;
    }
    if !rules.points_may_be_captured() {
        if world.objectives.areas.get(&id).is_some_and(|a| a.capturing) {
            break_capture(world, id, false);
            update_num_players(world, id, false);
        }
        return;
    }
    let mut num = [0.0; 4];
    let mut blockable = [0.0; 4];
    let mut first: [Option<i32>; 4] = [None; 4];
    if let Some(p) = point {
        let index = world.objectives.points.get(&p).map_or(-1, |p| p.point_index);
        for &h in touching {
            if world.get(h).is_none() || !world.is_alive(h.id) {
                continue;
            }
            let Some(team) = world.entity(h.id).map(|e| e.team).filter(|t| (2..=3).contains(t)) else { continue };
            let Some(player) = world.tf_player(h.id) else { continue };
            if !team_may_capture_point(world, rules, team, index) {
                continue;
            }
            let t = team as usize;
            let counted = if may_capture(player, team) {
                &mut num
            } else if invulnerable(player) {
                &mut blockable
            } else {
                continue;
            };
            let value = capture_value(player);
            counted[t] += value;
            if first[t].is_none() {
                first[t] = Some(h.id);
            }
        }
    }
    let mut teams_in_zone = 0;
    let mut update_players = false;
    let mut in_zone = TEAM_UNASSIGNED;
    let Some(a) = area(world, id) else { return };
    for i in 2..4 {
        let d = &mut a.team_data[i];
        if d.num_touching != num[i] {
            d.num_touching = num[i];
            update_players = true;
        }
        d.blocked_touching = d.num_touching;
        if d.num_touching != 0.0 {
            teams_in_zone += 1;
            in_zone = i as i32;
        }
    }
    if teams_in_zone > 1 {
        in_zone = TEAM_UNASSIGNED;
    } else {
        for (i, &b) in blockable.iter().enumerate().skip(2) {
            if b != 0.0 && in_zone != i as i32 {
                teams_in_zone += 1;
            }
        }
    }
    a.team_in_zone = in_zone;
    let mut blocked = false;
    if MP_BLOCKSTYLE == 1 && a.capturing && teams_in_zone > 1 {
        blocked = true;
        for d in &mut a.team_data[2..4] {
            if d.num_touching != 0.0 {
                d.num_touching = 0.0;
                update_players = true;
            }
        }
    }
    if let Some(p) = point.and_then(|p| world.objectives.points.get_mut(&p)) {
        p.team_in_zone = in_zone;
    }
    if update_players {
        update_num_players(world, id, blocked);
    }
    let Some(a) = world.objectives.areas.get(&id) else { return };
    if a.capturing {
        let (capturing_team, owning_team) = (a.capturing_team, a.owning_team);
        let now = world.curtime;
        if let Some(p) = point.and_then(|p| world.objectives.points.get_mut(&p)) {
            p.last_contested_at = now;
        }
        let Some(a) = area(world, id) else { return };
        let time_delta = now - a.last_reduction_time;
        let mut reduction = time_delta;
        if MP_CAPSTYLE == 1 {
            let n = team_index(a.team_in_zone).map_or(0.0, |t| a.team_data[t].num_touching);
            let mut i = 1.0;
            while i < n {
                reduction += time_delta / (i + 1.0);
                i += 1.0;
            }
        }
        a.last_reduction_time = now;
        let required = team_index(capturing_team).map_or(0.0, |t| a.team_data[t].num_required_to_cap);
        let total = if MP_CAPSTYLE == 1 { a.cap_time * 2.0 * required } else { a.cap_time };
        let (remaining, cap_time, was_blocked) = (a.time_remaining, a.cap_time, a.blocked);
        if teams_in_zone > 1 {
            if !was_blocked {
                a.blocked = true;
                update_blocked(world, id);
            }
            let percent_to_go = if MP_CAPSTYLE == 1 { remaining / total } else { remaining / cap_time };
            if percent_to_go <= 0.5
                && let Some(p) = point
            {
                let blocker = (2..4).filter(|&i| capturing_team != i as i32).find_map(|i| first[i]);
                if let Some(blocker) = blocker {
                    note_blocker(world, id, p, blocker, touching);
                }
            }
            if MP_BLOCKSTYLE == 0 {
                break_capture(world, id, false);
            }
            return;
        }
        if was_blocked {
            a.blocked = false;
            update_blocked(world, id);
        }
        let index = point.and_then(|p| world.objectives.points.get(&p)).map(|p| p.point_index);
        if capturing_team == in_zone {
            set_cap_time_remaining(world, id, remaining - reduction);
        } else if owning_team == TEAM_UNASSIGNED && in_zone != TEAM_UNASSIGNED {
            set_cap_time_remaining(world, id, remaining + reduction);
        } else if index.is_some_and(|i| team_may_capture_point(world, rules, capturing_team, i)) {
            let scale = if MP_CAPSTYLE == 1 { MP_CAPDETERIORATE_TIME } else { total };
            let mut decrease = (total / scale) * time_delta;
            if rules.in_overtime {
                decrease *= 6.0;
            }
            set_cap_time_remaining(world, id, remaining + decrease);
        } else {
            set_cap_time_remaining(world, id, total);
        }
        let remaining = world.objectives.areas.get(&id).map_or(0.0, |a| a.time_remaining);
        if remaining <= 0.0 {
            end_capture(world, rules, id, capturing_team, touching);
            return;
        }
        if !in_start_touch && remaining >= total {
            break_capture(world, id, false);
        }
        return;
    }
    if teams_in_zone > 0 {
        let start = (2..4).find(|&i| {
            let d = a.team_data[i];
            d.can_cap
                && a.owning_team != i as i32
                && d.num_touching != 0.0
                && d.num_touching >= d.num_required_to_start_cap
                && (MP_CAPSTYLE == 1 || d.num_touching >= d.num_required_to_cap)
        });
        if let Some(team) = start {
            start_capture(world, id, team as i32, touching);
        }
    }
}

/// A defender who blocks a capture past half way is credited once an attempt.
fn note_blocker(world: &mut World, id: i32, point: i32, blocker: i32, touching: &Touching) {
    let is_touching = touching.iter().any(|h| h.id == blocker);
    let Some(a) = area(world, id) else { return };
    let attempt = a.cap_attempt;
    let mut repeat = false;
    let mut i = a.blockers.len();
    while i > 0 {
        i -= 1;
        if a.blockers[i].player != blocker {
            continue;
        }
        if a.blockers[i].cap_attempt != attempt || !is_touching {
            a.blockers.remove(i);
            continue;
        }
        repeat = true;
        break;
    }
    if !repeat {
        a.blockers.push(Blocker { player: blocker, cap_attempt: attempt });
        capture_blocked(world, point, blocker, None);
    }
}

/// Whether a death in the area blocked a capture (`checkIfDeathCausesBlock`); true stops the search.
pub(crate) fn death_may_block(world: &mut World, id: i32, victim: i32, killer: i32) -> bool {
    let touching = world.class::<CaptureArea>(id).is_some_and(|c| c.base.touching.iter().any(|h| h.id == victim));
    if !touching {
        return false;
    }
    let team = |e: i32| world.entity(e).map_or(0, |e| e.team);
    let Some(a) = world.objectives.areas.get(&id) else { return false };
    if team(victim) == team(killer) || !a.capturing || team(victim) != a.capturing_team {
        return true;
    }
    let Some(d) = team_index(a.capturing_team).map(|t| a.team_data[t]) else { return true };
    let breaks = if MP_CAPSTYLE == 1 {
        d.blocked_touching - 1.0 <= 0.0
    } else {
        d.blocked_touching - 1.0 < d.num_required_to_cap
    };
    if breaks && let Some(p) = point_of(world, id) {
        capture_blocked(world, p, killer, Some(victim));
    }
    true
}

fn round_spawn(world: &mut World, id: i32) {
    if point_of(world, id).is_some() {
        return;
    }
    let Some(a) = world.objectives.areas.get(&id) else { return };
    let (cap_time, data) = (a.cap_time, a.team_data);
    let found = find_point_by_name(world, &a.cap_point_name);
    let handle = found.and_then(|p| world.entity(p)).map(EntityCore::handle);
    if let Some(a) = area(world, id) {
        a.point = handle;
    }
    let Some(p) = found.and_then(|p| world.objectives.points.get_mut(&p)) else { return };
    for i in 2..4 {
        p.team_data[i].players_required = data[i].num_required_to_cap;
        p.can_cap[i] = data[i].can_cap;
        p.cap_time[i] = if MP_CAPSTYLE == 1 { cap_time * 2.0 * data[i].num_required_to_cap } else { cap_time };
    }
    let (owner, index) = (p.owner_team, p.point_index);
    if let Some(a) = area(world, id) {
        a.owning_team = owner;
        a.point_index = Some(index);
    }
}

/// The trigger_capture_area class: the trigger's own state here, the capture's in `Objectives`.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct CaptureArea {
    pub base: TriggerBase,
    pending: Option<Box<Area>>,
}

impl Trigger for CaptureArea {
    fn base(&mut self) -> &mut TriggerBase {
        &mut self.base
    }
}

impl Class for CaptureArea {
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
    fn wants_toucher(&self, world: &World, id: i32, other: i32) -> bool {
        self.base.wants(world, id, other)
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        let Some(a) = &mut self.pending else { return base_key_value(core, key, value) };
        let team_key = |prefix: &str| key.strip_prefix(prefix).map(|rest| team_index(atoi(rest) as i32));
        if let Some(t) = team_key("team_numcap_") {
            if let Some(t) = t {
                a.team_data[t].num_required_to_cap = atoi(value);
            }
        } else if let Some(t) = team_key("team_cancap_") {
            if let Some(t) = t {
                a.team_data[t].can_cap = atoi(value) != 0.0;
            }
        } else if let Some(t) = team_key("team_spawn_") {
            if let Some(t) = t {
                a.team_data[t].spawn_adjust = atoi(value);
            }
        } else if let Some(t) = team_key("team_startcap_") {
            if let Some(t) = t {
                a.team_data[t].num_required_to_start_cap = atoi(value);
            }
        } else {
            match key {
                "area_cap_point" => value.clone_into(&mut a.cap_point_name),
                "area_time_to_cap" => a.cap_time = atof(value),
                _ => return base_key_value(core, key, value),
            }
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.spawnflags |= SF_TRIGGER_ALLOW_CLIENTS;
        }
        let Some(mut a) = self.pending.take() else { return };
        for d in &mut a.team_data {
            d.num_required_to_cap = js::max(1.0, d.num_required_to_cap);
            d.num_required_to_start_cap = js::max(1.0, d.num_required_to_start_cap);
        }
        world.objectives.area_ids.push(id);
        world.objectives.areas.insert(id, *a);
        set_area_think(world, id, world.curtime + AREA_THINK_TIME);
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        forget(world, id);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime;
        let Some(at) = world.objectives.areas.get(&id).and_then(|a| a.think_at) else { return };
        if at > now + TIME_EPS {
            set_area_think(world, id, at);
            return;
        }
        capture_think(world, rules, id, &self.base.touching, false);
    }

    fn start_touch(&mut self, world: &mut World, rules: &mut GameRules, id: i32, other: i32) {
        self.base.start_touch(world, rules, id, other);
        if !self.base.passes(world, Some(rules), id, other) {
            return;
        }
        let Some(p) = point_of(world, id) else { return };
        let Some((owner, index)) = world.objectives.points.get(&p).map(|p| (p.owner_team, p.point_index)) else {
            return;
        };
        if let Some(a) = area(world, id) {
            a.owning_team = owner;
            a.point_index = Some(index);
        }
        if let Some(player) = world.tf_player_mut(other) {
            player.cap_area = index;
        }
        capture_think(world, rules, id, &self.base.touching, true);
    }

    fn end_touch(&mut self, world: &mut World, _: Option<&mut GameRules>, id: i32, other: i32) {
        self.base.end_touch(world, id, other);
        let index = point_of(world, id)
            .and_then(|p| world.objectives.points.get(&p))
            .map(|p| p.point_index)
            .or_else(|| world.objectives.areas.get(&id).and_then(|a| a.point_index));
        if let (Some(index), Some(p)) = (index, world.tf_player_mut(other))
            && p.cap_area == index
        {
            p.cap_area = -1;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "roundspawn" => round_spawn(world, id),
            "setteamcancap" => {
                let mut parts = input.value.split_whitespace().map(atoi);
                if let (Some(team), Some(can)) = (parts.next(), parts.next())
                    && let Some(t) = team_index(team as i32)
                {
                    let point = point_of(world, id);
                    if let Some(a) = area(world, id) {
                        a.team_data[t].can_cap = can != 0.0;
                    }
                    if let Some(p) = point.and_then(|p| world.objectives.points.get_mut(&p)) {
                        p.can_cap[t] = can != 0.0;
                    }
                }
            }
            "setcontrolpoint" => {
                break_capture(world, id, false);
                if let Some(a) = area(world, id) {
                    input.value.clone_into(&mut a.cap_point_name);
                    a.point = None;
                }
                round_spawn(world, id);
                for h in self.base.touching.clone() {
                    if world.get(h).is_none() || !world.is_player(h.id) {
                        continue;
                    }
                    Class::end_touch(self, world, Some(rules), id, h.id);
                    Class::start_touch(self, world, rules, id, h.id);
                }
            }
            "capturecurrentcp" => {
                if let Some(team) = world.objectives.areas.get(&id).filter(|a| a.capturing).map(|a| a.capturing_team) {
                    end_capture(world, rules, id, team, &self.base.touching);
                }
            }
            _ => return self.trigger_input(world, rules, id, input),
        }
        true
    }
}

pub(super) const FACTORIES: [(&str, Factory); 1] = [("trigger_capture_area", || {
    Box::new(CaptureArea { base: TriggerBase::default(), pending: Some(Box::default()) })
})];
