//! `sim/entities/control-points.ts`: team_control_point, team_control_point_round and
//! team_control_point_master.

use super::*;
use crate::events::CaptureEvent;
use crate::game::rules::{GR_STATE_RND_RUNNING, GR_STATE_TEAM_WIN, WINREASON_ALL_POINTS_CAPTURED, WINREASON_STALEMATE};
use crate::game::text::atoi;

const SF_CAP_POINT_HIDEFLAG: u32 = 1 << 0;
const SF_CAP_POINT_HIDE_MODEL: u32 = 1 << 1;
const SF_CAP_POINT_HIDE_SHADOW: u32 = 1 << 2;
const SF_CAP_POINT_NO_CAP_SOUNDS: u32 = 1 << 3;
const CPM_THINK_TIME: f64 = 0.2;
const UNLOCK_THINK_TIME: f64 = 0.1;
const NET_CONTROL_POINT: u32 = 192;
const TIME_EPS: f64 = 1e-6;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PointTeam {
    cap_sound: String,
    model: String,
    pub timed_points: f64,
    bodygroup: f64,
    icon: String,
    overlay: String,
    previous: [String; MAX_PREVIOUS_POINTS],
    pub players_required: f64,
}

impl Default for PointTeam {
    fn default() -> Self {
        Self {
            cap_sound: String::new(),
            model: String::new(),
            timed_points: 0.0,
            bodygroup: 0.0,
            icon: String::new(),
            overlay: String::new(),
            previous: Default::default(),
            players_required: 1.0,
        }
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub print_name: String,
    group: f64,
    pub default_owner: i32,
    pub point_index: i32,
    warn_on_cap: f64,
    warn_sound: String,
    capture_start_sound: String,
    capture_end_sound: String,
    progress_sound: String,
    interrupted_sound: String,
    pub locked: bool,
    pub unlock_time: f64,
    pub active: bool,
    start_disabled: bool,
    pub owner_team: i32,
    pub team_data: [PointTeam; 4],
    pub last_contested_at: f64,
    pub capping_team: i32,
    pub cap_percent: f64,
    pub team_in_zone: i32,
    pub blocked: bool,
    pub num_players: [f64; 4],
    pub can_cap: [bool; 4],
    pub cap_time: [f64; 4],
    pub in_mini_round: bool,
    /// Where it lies along the payload's track (0 to 1), −1 on none.
    pub track_distance: f64,
    looping_sound: String,
    unlock_at: Option<f64>,
}

impl Default for Point {
    fn default() -> Self {
        Self {
            print_name: String::new(),
            group: 0.0,
            default_owner: TEAM_UNASSIGNED,
            point_index: 0,
            warn_on_cap: 0.0,
            track_distance: -1.0,
            warn_sound: String::new(),
            capture_start_sound: String::new(),
            capture_end_sound: String::new(),
            progress_sound: String::new(),
            interrupted_sound: String::new(),
            locked: false,
            unlock_time: -1.0,
            active: true,
            start_disabled: false,
            owner_team: TEAM_UNASSIGNED,
            team_data: Default::default(),
            last_contested_at: -1.0,
            capping_team: TEAM_UNASSIGNED,
            cap_percent: 0.0,
            team_in_zone: TEAM_UNASSIGNED,
            blocked: false,
            num_players: [0.0; 4],
            can_cap: [true; 4],
            cap_time: [0.0; 4],
            in_mini_round: true,
            looping_sound: String::new(),
            unlock_at: None,
        }
    }
}

impl Point {
    /// The index of the `i`th point a team needs before this one, −1 for none.
    pub fn previous_point_index(&self, world: &World, team: i32, i: usize) -> i32 {
        let Some(t) = team_index(team) else { return -1 };
        let Some(name) = self.team_data[t].previous.get(i).filter(|n| !n.is_empty()) else { return -1 };
        find_point_by_name(world, name).and_then(|p| world.objectives.points.get(&p)).map_or(-1, |p| p.point_index)
    }

    fn key_value(&mut self, key: &str, value: &str) -> bool {
        let team_key = |prefix: &str| key.strip_prefix(prefix).map(|rest| team_index(atoi(rest) as i32));
        let text = |s: &mut String| value.clone_into(s);
        if let Some(t) = team_key("team_capsound_") {
            if let Some(t) = t {
                text(&mut self.team_data[t].cap_sound);
            }
        } else if let Some(t) = team_key("team_model_") {
            if let Some(t) = t {
                text(&mut self.team_data[t].model);
            }
        } else if let Some(t) = team_key("team_timedpoints_") {
            if let Some(t) = t {
                self.team_data[t].timed_points = atoi(value);
            }
        } else if let Some(t) = team_key("team_bodygroup_") {
            if let Some(t) = t {
                self.team_data[t].bodygroup = atoi(value);
            }
        } else if let Some(t) = team_key("team_icon_") {
            if let Some(t) = t {
                text(&mut self.team_data[t].icon);
            }
        } else if let Some(t) = team_key("team_overlay_") {
            if let Some(t) = t {
                text(&mut self.team_data[t].overlay);
            }
        } else if let Some(rest) = key.strip_prefix("team_previouspoint_") {
            let mut parts = rest.split('_').map(atoi);
            let t = parts.next().and_then(|t| team_index(t as i32));
            let i = parts.next().unwrap_or(0.0) as usize;
            if let Some(t) = t
                && let Some(slot) = self.team_data[t].previous.get_mut(i)
            {
                text(slot);
            }
        } else {
            match key {
                "point_printname" => text(&mut self.print_name),
                "point_group" => self.group = atoi(value),
                "point_default_owner" => self.default_owner = atoi(value) as i32,
                "point_index" => self.point_index = atoi(value) as i32,
                "point_warn_on_cap" => self.warn_on_cap = atoi(value),
                "point_warn_sound" => text(&mut self.warn_sound),
                "point_capture_start_sound" => text(&mut self.capture_start_sound),
                "point_capture_end_sound" => text(&mut self.capture_end_sound),
                "point_capture_progress_sound" => text(&mut self.progress_sound),
                "point_capture_interrupted_sound" => text(&mut self.interrupted_sound),
                "random_owner_on_restart" => {}
                "point_start_locked" => self.locked = atoi(value) != 0.0,
                "startdisabled" => self.start_disabled = atoi(value) != 0.0,
                _ => return false,
            }
        }
        true
    }
}

fn point_mut(world: &mut World, id: i32) -> Option<&mut Point> {
    world.objectives.points.get_mut(&id)
}

fn capture_event(world: &mut World, id: i32, kind: &'static str, team: i32, cappers: Vec<i32>) {
    let Some(p) = world.objectives.points.get(&id) else { return };
    let e = CaptureEvent { kind, point: p.point_index, point_name: p.print_name.clone(), team, cappers };
    world.events.push(SimEvent::Capture(e));
}

fn set_active(world: &mut World, id: i32, active: bool) {
    if let Some(p) = point_mut(world, id) {
        p.active = active;
    }
    if let Some(e) = world.entity_mut(id) {
        if active {
            e.effects &= !EF_NODRAW;
        } else {
            e.effects |= EF_NODRAW;
        }
    }
}

fn handle_scoring(world: &mut World, rules: &mut GameRules, id: i32, team: i32) {
    if should_score_per_round(world) || team < 2 {
        return;
    }
    rules.add_team_score(team, 1.0);
    if let Some(master) = world.objectives.master()
        && !would_new_owner_win(world, master, id, team)
    {
        if world.objectives.game_type == "pl" {
            sound(world, "Hud.EndRoundScored", id);
        } else {
            team_sound(world, "Hud.EndRoundScored", id, team);
        }
    }
}

/// SetOwner, from a capture.
pub fn set_owner(
    world: &mut World,
    rules: &mut GameRules,
    id: i32,
    team: i32,
    make_sound: bool,
    cappers: Option<&[i32]>,
) {
    if !rules.points_may_be_captured() {
        return;
    }
    handle_scoring(world, rules, id, team);
    internal_set_owner(world, rules, id, team, make_sound, cappers);
    recalculate_control_point_state(world);
}

pub fn force_owner(world: &mut World, rules: &mut GameRules, id: i32, team: i32) {
    internal_set_owner(world, rules, id, team, false, None);
    recalculate_control_point_state(world);
}

fn internal_set_owner(
    world: &mut World,
    rules: &mut GameRules,
    id: i32,
    team: i32,
    make_sound: bool,
    cappers: Option<&[i32]>,
) {
    let Some(p) = point_mut(world, id) else { return };
    p.owner_team = team;
    let data = p.team_data[team_index(team).unwrap_or(0)].clone();
    if let Some(e) = world.entity_mut(id) {
        e.team = team;
    }
    if make_sound && !data.cap_sound.is_empty() {
        sound(world, &data.cap_sound, id);
    }
    if let Some(e) = world.entity_mut(id) {
        if !data.model.is_empty() {
            data.model.clone_into(&mut e.model);
        }
        e.body = f64::from(team);
        e.skin = if team == TEAM_UNASSIGNED { 2.0 } else { f64::from(team - 2) };
    }
    if team == TEAM_UNASSIGNED {
        fire(world, id, "OnCapReset");
    } else {
        fire_for_team(world, id, team, "OnCapTeam1", "OnCapTeam2");
    }
    if make_sound {
        fire_for_team(world, id, team, "OnOwnerChangedToTeam1", "OnOwnerChangedToTeam2");
        if team != TEAM_UNASSIGNED
            && let Some(cappers) = cappers.filter(|c| !c.is_empty())
        {
            send_cap_string(world, id, team, cappers);
        }
    }
    for m in world.objectives.master_ids.clone() {
        if world.objectives.masters.get(&m).is_none_or(|m| m.disabled) {
            continue;
        }
        check_win_conditions(world, rules, m);
        let now = world.curtime;
        if let Some(m) = world.objectives.masters.get_mut(&m) {
            m.last_ownership_change_time = now;
        }
    }
}

fn send_cap_string(world: &mut World, id: i32, team: i32, cappers: &[i32]) {
    for &c in cappers {
        if let Some(p) = world.tf_player_mut(c) {
            p.stats.captures += 1.0;
        }
    }
    if world.objectives.points.get(&id).is_none_or(|p| p.print_name.is_empty()) {
        return;
    }
    capture_event(world, id, "captured", team, cappers.iter().copied().take(8).collect());
}

pub(super) fn capture_start(world: &mut World, id: i32, team: i32, cappers: &[i32]) {
    capture_event(world, id, "start", team, cappers.iter().copied().take(8).collect());
}

fn stop_looping_sounds(world: &mut World, id: i32) {
    let Some(p) = point_mut(world, id) else { return };
    if p.looping_sound.is_empty() {
        return;
    }
    let name = std::mem::take(&mut p.looping_sound);
    if world.options.is_server {
        world.events.push(SimEvent::Sound(SoundEvent {
            name,
            entity: id,
            channel: 6,
            stop: true,
            ..SoundEvent::default()
        }));
    }
}

fn silent(world: &World, id: i32) -> bool {
    world.entity(id).is_some_and(|e| e.has_spawn_flags(SF_CAP_POINT_NO_CAP_SOUNDS))
}

pub(super) fn capture_end(world: &mut World, id: i32) {
    stop_looping_sounds(world, id);
    if !silent(world, id)
        && let Some(p) = world.objectives.points.get(&id)
    {
        let name = p.capture_end_sound.clone();
        sound(world, &name, id);
    }
}

pub(super) fn capture_interrupted(world: &mut World, id: i32, blocked: bool) {
    stop_looping_sounds(world, id);
    if silent(world, id) {
        return;
    }
    let Some(p) = world.objectives.points.get(&id) else { return };
    let start = p.capture_start_sound.clone();
    let looping = if blocked { p.interrupted_sound.clone() } else { p.progress_sound.clone() };
    if !blocked {
        sound(world, &start, id);
    }
    if !looping.is_empty() {
        if let Some(p) = point_mut(world, id) {
            looping.clone_into(&mut p.looping_sound);
        }
        world.emit_sound(SoundEvent { name: looping, entity: id, channel: 6, ..SoundEvent::default() });
    }
}

pub(super) fn capture_blocked(world: &mut World, id: i32, blocker: i32, victim: Option<i32>) {
    let team = world.entity(blocker).map_or(0, |e| e.team);
    if let Some(p) = world.tf_player_mut(blocker) {
        p.stats.defenses += 1.0;
    }
    if world.objectives.points.get(&id).is_none_or(|p| p.print_name.is_empty()) {
        return;
    }
    capture_event(world, id, "blocked", team, std::iter::once(blocker).chain(victim).collect());
}

fn rearm_point(world: &mut World, id: i32) {
    let at = world.objectives.points.get(&id).and_then(|p| p.unlock_at).unwrap_or(-1.0);
    if let Some(e) = world.entity_mut(id) {
        e.next_think = at;
    }
}

fn set_unlock_think(world: &mut World, id: i32, at: Option<f64>) {
    if let Some(p) = point_mut(world, id) {
        p.unlock_at = at;
    }
    rearm_point(world, id);
}

pub(super) fn set_locked(world: &mut World, id: i32, locked: bool) {
    let Some(p) = world.objectives.points.get(&id) else { return };
    let (was, owner) = (p.locked, p.owner_team);
    if locked != was {
        capture_event(world, id, if locked { "locked" } else { "unlocked" }, owner, Vec::new());
    }
    if let Some(p) = point_mut(world, id) {
        p.locked = locked;
        if !locked {
            p.unlock_time = -1.0;
        }
    }
    if !locked {
        fire(world, id, "OnUnlocked");
        set_unlock_think(world, id, None);
    }
}

/// The inputs SetLocked and SetUnlockTime, which KOTH also sends.
pub(super) fn lock_input(world: &mut World, rules: &GameRules, id: i32, unlock_in: bool, value: &str) {
    if in_waiting_for_players(rules) {
        return;
    }
    let t = atoi(value);
    if !unlock_in {
        set_locked(world, id, t > 0.0);
    } else if t <= 0.0 {
        set_locked(world, id, false);
    } else {
        let now = world.curtime;
        if let Some(p) = point_mut(world, id) {
            p.unlock_time = now + t;
        }
        set_unlock_think(world, id, Some(now + UNLOCK_THINK_TIME));
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct PointClass(Option<Box<Point>>);

impl Class for PointClass {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        self.0.as_mut().is_some_and(|p| p.key_value(key, value)) || base_key_value(core, key, value)
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let Some(mut p) = self.0.take() else { return };
        if p.default_owner < 0 || p.default_owner >= 4 {
            p.default_owner = TEAM_UNASSIGNED;
        }
        for (sound, fallback) in [
            (&mut p.capture_start_sound, "Hologram.Start"),
            (&mut p.capture_end_sound, "Hologram.Stop"),
            (&mut p.progress_sound, "Hologram.Move"),
            (&mut p.interrupted_sound, "Hologram.Interrupted"),
        ] {
            if sound.is_empty() {
                fallback.clone_into(sound);
            }
        }
        let (owner, disabled) = (p.default_owner, p.start_disabled);
        world.objectives.point_ids.push(id);
        world.objectives.points.insert(id, *p);
        internal_set_owner(world, rules, id, owner, false, None);
        recalculate_control_point_state(world);
        set_active(world, id, !disabled);
        if let Some(e) = world.entity_mut(id) {
            if e.spawnflags & SF_CAP_POINT_HIDE_MODEL != 0 {
                e.effects |= EF_NODRAW;
            }
            if e.spawnflags & SF_CAP_POINT_HIDE_SHADOW != 0 {
                e.effects |= EF_NOSHADOW;
            }
        }
        if let Some(p) = point_mut(world, id) {
            p.last_contested_at = -1.0;
        }
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        stop_looping_sounds(world, id);
        forget(world, id);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime;
        let Some(p) = world.objectives.points.get(&id) else { return };
        if p.unlock_at.is_none_or(|at| at > now + TIME_EPS) {
            rearm_point(world, id);
            return;
        }
        let due = p.unlock_time > 0.0 && p.unlock_time < now && rules.state == GR_STATE_RND_RUNNING;
        if let Some(p) = point_mut(world, id) {
            p.unlock_at = None;
        }
        if due {
            set_locked(world, id, false);
        } else {
            set_unlock_think(world, id, Some(now + UNLOCK_THINK_TIME));
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "setowner" => {
                let team = atoi(input.value) as i32;
                let owner = world.objectives.points.get(&id).map(|p| p.owner_team);
                if !(0..4).contains(&team) || owner == Some(team) || !rules.points_may_be_captured() {
                    return true;
                }
                handle_scoring(world, rules, id, team);
                let caller = input.caller.and_then(|h| world.get(h)).map(|e| e.id).filter(|&c| world.is_player(c));
                match caller {
                    Some(c) => internal_set_owner(world, rules, id, team, true, Some(&[c])),
                    None => internal_set_owner(world, rules, id, team, false, None),
                }
                recalculate_control_point_state(world);
            }
            "showmodel" | "hidemodel" => {
                if let Some(e) = world.entity_mut(id) {
                    if input.name == "showmodel" {
                        e.effects &= !EF_NODRAW;
                    } else {
                        e.effects |= EF_NODRAW;
                    }
                }
            }
            "roundactivate" => {
                let Some((owner, locked)) = world.objectives.points.get(&id).map(|p| (p.owner_team, p.locked)) else {
                    return true;
                };
                fire_for_team(world, id, owner, "OnRoundStartOwnedByTeam1", "OnRoundStartOwnedByTeam2");
                set_locked(world, id, locked);
            }
            "setlocked" => lock_input(world, rules, id, false, input.value),
            "setunlocktime" => lock_input(world, rules, id, true, input.value),
            "roundspawn" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CONTROL_POINT)
    }

    fn net_field_in(&self, world: &World, rules: Option<&GameRules>, core: &EntityCore, name: &str) -> NetValue {
        let Some(p) = world.objectives.points.get(&core.id) else { return base_net_field(core, name) };
        let n = NetValue::Num;
        let t = |v: i32| NetValue::Num(f64::from(v));
        let b = NetValue::Bool;
        let text = |s: &str| NetValue::Str(s.into());
        let (red, blue) = (TF_TEAM_RED as usize, TF_TEAM_BLUE as usize);
        let look = team_index(p.owner_team).map(|t| &p.team_data[t]);
        let may = |team: i32| b(rules.is_some_and(|r| team_may_capture_point(world, r, team, p.point_index)));
        match name {
            "pointIndex" => t(p.point_index),
            "ownerTeam" => t(p.owner_team),
            "defaultOwner" => t(p.default_owner),
            "cappingTeam" => t(p.capping_team),
            "capPercent" => n(p.cap_percent),
            "teamInZone" => t(p.team_in_zone),
            "blocked" => b(p.blocked),
            "locked" => b(p.locked),
            "unlockTime" => n(p.unlock_time),
            "numRed" => n(p.num_players[red]),
            "numBlue" => n(p.num_players[blue]),
            "requiredRed" => n(p.team_data[red].players_required),
            "requiredBlue" => n(p.team_data[blue].players_required),
            "capTimeRed" => n(p.cap_time[red]),
            "capTimeBlue" => n(p.cap_time[blue]),
            "canCapRed" => b(p.can_cap[red]),
            "canCapBlue" => b(p.can_cap[blue]),
            "inMiniRound" => b(p.in_mini_round),
            "visible" => b(p.active && core.spawnflags & SF_CAP_POINT_HIDEFLAG == 0),
            "printName" => text(&p.print_name),
            "group" => n(p.group),
            "warnOnCap" => n(p.warn_on_cap),
            "trackDistance" => n(p.track_distance),
            "icon" => text(look.map_or("", |l| &l.icon)),
            "overlay" => text(look.map_or("", |l| &l.overlay)),
            "mayCapRed" => may(TF_TEAM_RED),
            "mayCapBlue" => may(TF_TEAM_BLUE),
            _ => base_net_field(core, name),
        }
    }
}

// ── Mini-rounds ──────────────────────────────────────────────────────────

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Round {
    pub disabled: bool,
    cp_names: String,
    pub priority: f64,
    pub invalid_cap_winner: f64,
    print_name_key: String,
    pub control_points: Vec<i32>,
}

/// Who owns every group of these points, `TEAM_UNASSIGNED` for nobody.
fn team_owns_all(world: &World, points: &[i32], override_point: Option<i32>, override_team: i32) -> i32 {
    let mut winning = [TEAM_INVALID; MAX_CONTROL_POINT_GROUPS];
    for &id in points {
        let Some(p) = world.objectives.points.get(&id) else { continue };
        let group = if p.group >= 0.0 && (p.group as usize) < MAX_CONTROL_POINT_GROUPS { p.group as usize } else { 0 };
        let owner = if override_point == Some(id) { override_team } else { p.owner_team };
        if winning[group] == TEAM_INVALID {
            winning[group] = owner;
        } else if winning[group] != TEAM_UNASSIGNED && owner != winning[group] {
            winning[group] = TEAM_UNASSIGNED;
        }
    }
    winning.into_iter().find(|&w| w >= 2).unwrap_or(TEAM_UNASSIGNED)
}

/// In KOTH the clock has to run out too.
fn koth_win_blocked(world: &mut World, winners: i32) -> bool {
    if !world.objectives.is_koth {
        return false;
    }
    let timer = team_index(winners).and_then(|t| world.objectives.koth_timers[t]);
    let Some(t) = timer.and_then(|t| world.objectives.timers.get(&t)) else { return false };
    t.time_remaining_at(world.curtime) > 0.0 || !timer_may_expire(world)
}

fn find_round_points(world: &mut World, id: i32) {
    let Some(r) = world.objectives.rounds.get(&id) else { return };
    let names: Vec<String> = r.cp_names.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let mut found = Vec::new();
    for &p in &world.objectives.point_ids {
        if world.entity(p).is_some_and(|e| names.iter().any(|n| n == e.targetname_lower())) {
            found.insert(0, p);
        }
    }
    if let Some(r) = world.objectives.rounds.get_mut(&id) {
        r.control_points = found;
    }
}

fn round_is_playable(world: &World, id: i32) -> bool {
    let Some(r) = world.objectives.rounds.get(&id) else { return false };
    let winners = team_owns_all(world, &r.control_points, None, TEAM_UNASSIGNED);
    r.invalid_cap_winner == 1.0 || !(winners >= 2 && f64::from(winners) != r.invalid_cap_winner)
}

fn round_check_win(world: &mut World, id: i32) -> Option<i32> {
    let r = world.objectives.rounds.get(&id)?;
    let invalid = r.invalid_cap_winner;
    let winners = team_owns_all(world, &r.control_points, None, TEAM_UNASSIGNED);
    if invalid != 1.0 && winners >= 2 && f64::from(winners) != invalid {
        if koth_win_blocked(world, winners) {
            return None;
        }
        fire_for_team(world, id, winners, "OnWonByTeam1", "OnWonByTeam2");
        return Some(winners);
    }
    None
}

fn round_selected_to_play(world: &mut World, id: i32) {
    let Some(r) = world.objectives.rounds.get(&id) else { return };
    let points = r.control_points.clone();
    let name = world.entity(id).map_or_else(String::new, |e| e.targetname_lower().to_owned());
    setup_spawn_points_for_round(world, &name, &points);
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct RoundClass(Option<Box<Round>>);

impl Class for RoundClass {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        let Some(r) = &mut self.0 else { return base_key_value(core, key, value) };
        match key {
            "startdisabled" => r.disabled = atoi(value) != 0.0,
            "cpr_cp_names" => value.clone_into(&mut r.cp_names),
            "cpr_priority" => r.priority = atoi(value),
            "cpr_restrict_team_cap_win" => r.invalid_cap_winner = atoi(value),
            "cpr_printname" => value.clone_into(&mut r.print_name_key),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(r) = self.0.take() {
            world.objectives.round_ids.push(id);
            world.objectives.rounds.insert(id, *r);
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        find_round_points(world, id);
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        forget(world, id);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" | "disable" => {
                if let Some(r) = world.objectives.rounds.get_mut(&id) {
                    r.disabled = input.name == "disable";
                }
            }
            "roundspawn" => find_round_points(world, id),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

// ── The master ───────────────────────────────────────────────────────────

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Master {
    pub disabled: bool,
    cap_layout: String,
    invalid_cap_winner: f64,
    pub score_per_capture: bool,
    pub control_points: Vec<i32>,
    pub rounds: Vec<i32>,
    /// −1 for none.
    pub current_round_index: i32,
    pub first_round_after_restart: bool,
    pub last_ownership_change_time: f64,
    pub round_end_pending: bool,
    think_at: Option<f64>,
}

impl Master {
    pub fn invalid_cap_winner(&self) -> f64 {
        self.invalid_cap_winner
    }

    pub fn current_round(&self) -> Option<i32> {
        usize::try_from(self.current_round_index).ok().and_then(|i| self.rounds.get(i)).copied()
    }
}

fn find_control_points(world: &mut World, id: i32) -> bool {
    let mut list: Vec<(i32, i32)> = Vec::new();
    for p in world.objectives.point_ids.clone() {
        let Some(point) = world.objectives.points.get(&p).filter(|p| p.active) else { continue };
        let index = point.point_index;
        if list.iter().any(|&(i, _)| i == index) {
            world.remove(p);
            continue;
        }
        list.push((index, p));
    }
    list.sort_by_key(|&(i, _)| i);
    let ids: Vec<i32> = list.iter().map(|&(_, p)| p).collect();
    for (i, &p) in ids.iter().enumerate() {
        if let Some(p) = point_mut(world, p) {
            p.point_index = i as i32;
        }
    }
    world.objectives.sorted.clone_from(&ids);
    let found = !ids.is_empty();
    if let Some(m) = world.objectives.masters.get_mut(&id) {
        m.control_points = ids;
    }
    found
}

fn is_in_round(world: &World, master: &Master, point: i32) -> bool {
    match master.current_round().and_then(|r| world.objectives.rounds.get(&r)) {
        Some(r) => r.control_points.contains(&point),
        None => true,
    }
}

pub(super) fn point_is_in_round(world: &World, master: i32, point: i32) -> bool {
    world.objectives.masters.get(&master).is_none_or(|m| is_in_round(world, m, point))
}

fn base_control_point_of(world: &World, m: &Master, team: i32) -> i32 {
    let (mut lowest, mut highest) = (999, -1);
    let (mut lowest_point, mut highest_point) = (None, None);
    let mini = !m.rounds.is_empty();
    for &p in &m.control_points {
        let Some(point) = world.objectives.points.get(&p) else { continue };
        if mini && !(is_in_round(world, m, p) && team > 1) {
            continue;
        }
        let v = point.point_index;
        if v > highest {
            highest = v;
            highest_point = Some(point.default_owner);
        }
        if v < lowest {
            lowest = v;
            lowest_point = Some(point.default_owner);
        }
    }
    if let (Some(low), Some(high)) = (lowest_point, highest_point) {
        if high == team {
            return highest;
        }
        if low == team {
            return lowest;
        }
    }
    -1
}

fn set_base_control_points(world: &mut World, id: i32) {
    let Some(m) = world.objectives.masters.get(&id) else { return };
    let base = std::array::from_fn(|t| base_control_point_of(world, m, t as i32));
    world.objectives.base_control_point = base;
}

fn find_control_point_rounds(world: &mut World, id: i32) {
    let o = &world.objectives;
    let mut rounds: Vec<i32> = o.round_ids.iter().rev().copied().collect();
    let priority = |r: &i32| o.rounds.get(r).map_or(0.0, |r| r.priority);
    rounds.sort_by(|a, b| priority(b).partial_cmp(&priority(a)).unwrap_or(std::cmp::Ordering::Equal));
    let found = !rounds.is_empty();
    let layout = o.masters.get(&id).map_or_else(String::new, |m| m.cap_layout.clone());
    if let Some(m) = world.objectives.masters.get_mut(&id) {
        m.rounds = rounds;
    }
    world.objectives.playing_mini_rounds = found;
    world.objectives.cap_layout = layout;
}

pub(super) fn would_new_owner_win(world: &World, master: i32, point: i32, owner: i32) -> bool {
    world
        .objectives
        .masters
        .get(&master)
        .is_some_and(|m| team_owns_all(world, &m.control_points, Some(point), owner) == owner)
}

/// CTFGameRules::PlayTrainCaptureAlert: whether taking the point would win.
pub(crate) fn is_final_point(world: &World, point: i32) -> bool {
    let o = &world.objectives;
    let (Some(master), Some(p)) = (o.master(), o.points.get(&point)) else { return false };
    let Some(m) = o.masters.get(&master) else { return false };
    let wins = |of: &[i32]| (2..4).any(|t| p.can_cap[t as usize] && team_owns_all(world, of, Some(point), t) == t);
    if m.rounds.is_empty() {
        wins(&m.control_points)
    } else if playable_rounds(world, master) == 1 {
        m.current_round().and_then(|r| o.rounds.get(&r)).is_some_and(|r| wins(&r.control_points))
    } else {
        false
    }
}

fn playable_rounds(world: &World, m: i32) -> usize {
    world.objectives.masters.get(&m).map_or(0, |m| m.rounds.iter().filter(|&&r| round_is_playable(world, r)).count())
}

/// How many more mini-rounds the team needs to take every point.
pub fn calc_num_rounds_remaining(world: &World, team: i32) -> i32 {
    let o = &world.objectives;
    let Some(m) = o.master().and_then(|m| o.masters.get(&m)) else { return 0 };
    if m.rounds.is_empty() {
        return 0;
    }
    let owner = |p: &i32| o.points.get(p).map_or(TEAM_UNASSIGNED, |p| p.owner_team);
    let mut owned: std::collections::HashSet<i32> =
        m.control_points.iter().copied().filter(|p| owner(p) == team).collect();
    let mut remaining = 0;
    while owned.len() < m.control_points.len() {
        let next = m.rounds.iter().filter_map(|r| o.rounds.get(r)).find(|r| {
            let owners: std::collections::HashSet<i32> =
                r.control_points.iter().map(|p| if owned.contains(p) { team } else { owner(p) }).collect();
            let of = if owners.len() == 1 { owners.iter().next().copied().unwrap_or(-1) } else { -1 };
            of < TF_TEAM_RED || r.invalid_cap_winner == 1.0 || f64::from(of) == r.invalid_cap_winner
        });
        let before = owned.len();
        if let Some(r) = next {
            owned.extend(r.control_points.iter().copied());
        }
        if owned.len() == before {
            break;
        }
        remaining += 1;
    }
    remaining
}

fn control_point_round_to_play(world: &mut World, id: i32) {
    let Some(m) = world.objectives.masters.get(&id) else { return };
    let rounds = m.rounds.clone();
    let set = |world: &mut World, i: i32| {
        if let Some(m) = world.objectives.masters.get_mut(&id) {
            m.current_round_index = i;
        }
    };
    let Some(first) = rounds.iter().position(|&r| round_is_playable(world, r)) else {
        set(world, -1);
        return;
    };
    let priority = world.objectives.rounds.get(&rounds[first]).map_or(0.0, |r| r.priority);
    let last = world.objectives.last_played_round.clone();
    let mut last_index = None;
    let mut candidates: Vec<usize> = Vec::new();
    for (i, &r) in rounds.iter().enumerate() {
        if round_is_playable(world, r) && world.objectives.rounds.get(&r).is_some_and(|r| r.priority == priority) {
            if world.entity(r).is_some_and(|e| e.targetname_lower() == last) {
                last_index = Some(i);
            }
            candidates.insert(0, i);
        }
    }
    if candidates.is_empty() {
        set(world, -1);
        return;
    }
    if candidates.len() > 1
        && let Some(last) = last_index
    {
        candidates.retain(|&i| i != last);
    }
    let pick = if candidates.len() > 1 { world.random.random_int(0, candidates.len() as i32 - 1) } else { 0 };
    let index = candidates[pick as usize];
    set(world, index as i32);
    let round = rounds[index];
    round_selected_to_play(world, round);
    fire(world, round, "OnStart");
    set_base_control_points(world, id);
    let name = world.entity(round).map_or_else(String::new, |e| e.targetname_lower().to_owned());
    world.objectives.last_played_round = name;
    if let Some(m) = world.objectives.masters.get_mut(&id) {
        m.first_round_after_restart = false;
    }
}

pub(super) fn check_win_conditions(world: &mut World, rules: &mut GameRules, id: i32) {
    let Some(m) = world.objectives.masters.get(&id) else { return };
    if m.disabled || rules.state == GR_STATE_TEAM_WIN {
        return;
    }
    let invalid = m.invalid_cap_winner;
    if !m.rounds.is_empty() {
        let Some(r) = m.current_round() else { return };
        let Some(winners) = round_check_win(world, r) else { return };
        let force_map_reset = playable_rounds(world, id) == 0;
        let dont_add = !should_score_per_round(world);
        rules.set_winning_team(world, winners, WINREASON_ALL_POINTS_CAPTURED, force_map_reset, dont_add);
        if let Some(m) = world.objectives.masters.get_mut(&id) {
            m.round_end_pending = true;
        }
        fire_for_team(world, id, winners, "OnWonByTeam1", "OnWonByTeam2");
        return;
    }
    let winners = team_owns_all(world, &m.control_points, None, TEAM_UNASSIGNED);
    if invalid != 1.0 && winners >= 2 && f64::from(winners) != invalid {
        if koth_win_blocked(world, winners) {
            return;
        }
        let dont_add = !should_score_per_round(world);
        rules.set_winning_team(world, winners, WINREASON_ALL_POINTS_CAPTURED, true, dont_add);
        fire_for_team(world, id, winners, "OnWonByTeam1", "OnWonByTeam2");
    }
}

fn internal_set_winner(world: &mut World, rules: &mut GameRules, id: i32, team: i32) {
    let Some(m) = world.objectives.masters.get(&id) else { return };
    let force_map_reset = m.rounds.is_empty() || playable_rounds(world, id) == 0;
    if team == TEAM_UNASSIGNED {
        rules.set_stalemate(world, WINREASON_STALEMATE, force_map_reset);
        return;
    }
    let dont_add = !should_score_per_round(world);
    rules.set_winning_team(world, team, WINREASON_ALL_POINTS_CAPTURED, force_map_reset, dont_add);
    if !force_map_reset && let Some(m) = world.objectives.masters.get_mut(&id) {
        m.round_end_pending = true;
    }
    fire_for_team(world, id, team, "OnWonByTeam1", "OnWonByTeam2");
}

fn set_master_think(world: &mut World, id: i32, at: f64) {
    if let Some(m) = world.objectives.masters.get_mut(&id) {
        m.think_at = Some(at);
    }
    if let Some(e) = world.entity_mut(id) {
        e.next_think = at;
    }
}

fn master_round_spawn(world: &mut World, id: i32) {
    let Some(m) = world.objectives.masters.get_mut(&id) else { return };
    if std::mem::take(&mut m.round_end_pending)
        && let Some(r) = m.current_round()
    {
        m.current_round_index = -1;
        fire(world, r, "OnEnd");
    }
    if find_control_points(world, id) {
        set_master_think(world, id, world.curtime + 0.1);
    }
    find_control_point_rounds(world, id);
    set_base_control_points(world, id);
    let Some(m) = world.objectives.masters.get(&id) else { return };
    for p in m.control_points.clone() {
        if let Some(p) = point_mut(world, p) {
            p.capping_team = TEAM_UNASSIGNED;
            p.cap_percent = 0.0;
            p.team_in_zone = TEAM_UNASSIGNED;
            p.blocked = false;
            p.num_players = [0.0; 4];
        }
    }
}

fn master_round_activate(world: &mut World, id: i32) {
    let Some(m) = world.objectives.masters.get(&id) else { return };
    if !m.rounds.is_empty() && m.current_round().is_none() {
        control_point_round_to_play(world, id);
    }
    let Some(m) = world.objectives.masters.get(&id) else { return };
    let round = m.current_round().and_then(|r| world.objectives.rounds.get(&r)).map(|r| r.control_points.clone());
    let mini = !m.rounds.is_empty();
    if mini && round.is_none() {
        return;
    }
    for p in m.control_points.clone() {
        let inside = !mini || round.as_ref().is_some_and(|r| r.contains(&p));
        if let Some(p) = point_mut(world, p) {
            p.in_mini_round = inside;
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct MasterClass(Option<Box<Master>>);

impl Class for MasterClass {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        let Some(m) = &mut self.0 else { return base_key_value(core, key, value) };
        if key.starts_with("team_base_icon_") {
            return true;
        }
        match key {
            "startdisabled" => m.disabled = atoi(value) != 0.0,
            "caplayout" => value.clone_into(&mut m.cap_layout),
            "cpm_restrict_team_cap_win" => m.invalid_cap_winner = atoi(value),
            // The rules here do not swap the teams.
            "switch_teams" => {}
            "score_style" => m.score_per_capture = atoi(value) != 0.0,
            "play_all_rounds" | "partial_cap_points_rate" | "custom_position_x" | "custom_position_y" => {}
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(mut m) = self.0.take() {
            m.current_round_index = -1;
            m.first_round_after_restart = true;
            m.last_ownership_change_time = -1.0;
            world.objectives.master_ids.push(id);
            world.objectives.masters.insert(id, *m);
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        find_control_points(world, id);
        find_control_point_rounds(world, id);
        set_base_control_points(world, id);
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        forget(world, id);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime;
        let Some(m) = world.objectives.masters.get(&id) else { return };
        if m.think_at.is_none_or(|at| at > now + TIME_EPS) {
            let at = m.think_at.unwrap_or(-1.0);
            if let Some(e) = world.entity_mut(id) {
                e.next_think = at;
            }
            return;
        }
        if let Some(m) = world.objectives.masters.get_mut(&id) {
            m.think_at = None;
        }
        if rules.points_may_be_captured() {
            check_win_conditions(world, rules, id);
        }
        set_master_think(world, id, world.curtime + CPM_THINK_TIME);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "enable" | "disable" => {
                if let Some(m) = world.objectives.masters.get_mut(&id) {
                    m.disabled = input.name == "disable";
                }
            }
            "setwinner" => internal_set_winner(world, rules, id, atoi(input.value) as i32),
            "setwinnerandforcecaps" => {
                let team = atoi(input.value) as i32;
                let mini = world.objectives.playing_mini_rounds;
                let points = world.objectives.masters.get(&id).map_or_else(Vec::new, |m| m.control_points.clone());
                for p in points {
                    if !mini || world.objectives.points.get(&p).is_some_and(|p| p.in_mini_round) {
                        force_owner(world, rules, p, team);
                    }
                }
                internal_set_winner(world, rules, id, team);
            }
            "roundspawn" => master_round_spawn(world, id),
            "roundactivate" => master_round_activate(world, id),
            "setcaplayout" => {
                if let Some(m) = world.objectives.masters.get_mut(&id) {
                    input.value.clone_into(&mut m.cap_layout);
                }
                input.value.clone_into(&mut world.objectives.cap_layout);
            }
            "setcaplayoutcustompositionx" | "setcaplayoutcustompositiony" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

pub(super) const FACTORIES: [(&str, Factory); 3] = [
    ("team_control_point", || Box::new(PointClass(Some(Box::default())))),
    ("team_control_point_round", || Box::new(RoundClass(Some(Box::default())))),
    ("team_control_point_master", || Box::new(MasterClass(Some(Box::default())))),
];
