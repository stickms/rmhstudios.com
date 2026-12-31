//! `sim/entities/logic.ts`: game_round_win, tf_gamerules' objective inputs, tf_logic_koth and tf_logic_arena.

use super::point::lock_input;
use super::timer::{add_seconds, pause, resume, set_time_remaining};
use super::*;
use crate::game::entities::GameRulesProxy;
use crate::game::rules::{GR_STATE_STALEMATE, WINREASON_DEFEND_UNTIL_TIME_LIMIT, WINREASON_STALEMATE};
use crate::game::text::{atof, atoi};

/// game_round_win.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RoundWin {
    force_map_reset: bool,
    win_reason: f64,
}

impl Default for RoundWin {
    fn default() -> Self {
        Self { force_map_reset: false, win_reason: f64::from(WINREASON_DEFEND_UNTIL_TIME_LIMIT) }
    }
}

impl Class for RoundWin {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "force_map_reset" => self.force_map_reset = atoi(value) != 0.0,
            // The rules here do not swap the teams.
            "switch_teams" => {}
            "win_reason" => self.win_reason = atoi(value),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "roundwin" => {
                let team = world.entity(id).map_or(0, |e| e.team);
                if team > 1 {
                    let dont_add = !should_score_per_round(world);
                    rules.set_winning_team(world, team, self.win_reason as i32, self.force_map_reset, dont_add);
                    let o = &mut world.objectives;
                    if !self.force_map_reset
                        && let Some(m) = o.master().and_then(|m| o.masters.get_mut(&m))
                    {
                        m.round_end_pending = true;
                    }
                } else {
                    rules.set_stalemate(world, WINREASON_STALEMATE, self.force_map_reset);
                }
                fire(world, id, "OnRoundWin");
            }
            "setteam" => {
                if let Some(e) = world.entity_mut(id) {
                    e.team = atoi(input.value) as i32;
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// tf_gamerules: the map's handle on the rules, with the objectives' inputs.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct RulesProxy {
    base: GameRulesProxy,
}

impl Class for RulesProxy {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        self.base.key_value(core, key, value)
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.spawn(world, rules, id);
        if let Some(e) = world.entity(id)
            && e.kv.as_ref().is_some_and(|kv| kv.get("ctf_overtime").is_some())
        {
            world.objectives.ctf_overtime_allowed = e.kv_bool("ctf_overtime", true);
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.activate(world, rules, id);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        self.base.think(world, rules, id);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let value = input.value;
        let v = atof(value);
        let (red, blue) = (TF_TEAM_RED as usize, TF_TEAM_BLUE as usize);
        let koth = world.objectives.koth_timers;
        match input.name {
            "setredteamrespawnwavetime" => set_team_respawn_wave_time(world, rules, TF_TEAM_RED, v),
            "setblueteamrespawnwavetime" => set_team_respawn_wave_time(world, rules, TF_TEAM_BLUE, v),
            "addredteamrespawnwavetime" => add_team_respawn_wave_time(world, rules, TF_TEAM_RED, v),
            "addblueteamrespawnwavetime" => add_team_respawn_wave_time(world, rules, TF_TEAM_BLUE, v),
            "setredkothclockactive" | "setbluekothclockactive" => {
                let (stop, run) = if input.name == "setredkothclockactive" { (blue, red) } else { (red, blue) };
                // The TypeScript touches blue's clock first.
                if stop == blue {
                    if let Some(t) = koth[blue] {
                        pause(world, t);
                    }
                    if let Some(t) = koth[run] {
                        resume(world, t);
                    }
                } else {
                    if let Some(t) = koth[blue] {
                        resume(world, t);
                    }
                    if let Some(t) = koth[stop] {
                        pause(world, t);
                    }
                }
            }
            "setredteamgoalstring" => value.clone_into(&mut world.objectives.team_goal[red]),
            "setblueteamgoalstring" => value.clone_into(&mut world.objectives.team_goal[blue]),
            "setredteamrole" => world.objectives.team_role[red] = atoi(value),
            "setblueteamrole" => world.objectives.team_role[blue] = atoi(value),
            "setstalemateontimelimit" => world.objectives.stalemate_on_timelimit = atoi(value) != 0.0,
            "setctfcapturebonustime" => world.objectives.ctf_capture_bonus_time = v,
            "setrequiredobservertarget" => {
                let found =
                    (!value.is_empty()).then(|| world.find_by_name(value, None, None, None).first().copied()).flatten();
                world.objectives.required_observer_target = found.unwrap_or(-1);
            }
            "playvo" => {
                if !value.is_empty() {
                    sound(world, value, 0);
                }
            }
            "playvored" | "playvoblue" => {
                if !value.is_empty() {
                    let team = if input.name == "playvored" { TF_TEAM_RED } else { TF_TEAM_BLUE };
                    team_sound(world, value, 0, team);
                }
            }
            "setroundrespawnfreezeenabled"
            | "handlemapevent"
            | "setcustomupgradesfile"
            | "setmapforcedtruceduringbossfight" => {}
            _ => return self.base.accept_input(world, rules, id, input),
        }
        true
    }
}

/// tf_logic_koth: makes the two teams' clocks.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct KothLogic {
    timer_length: f64,
    unlock_point: f64,
    red: Option<i32>,
    blue: Option<i32>,
}

impl Default for KothLogic {
    fn default() -> Self {
        Self { timer_length: 180.0, unlock_point: 30.0, red: None, blue: None }
    }
}

impl KothLogic {
    fn make(&self, world: &mut World, rules: &mut GameRules, team: i32, name: &str) -> i32 {
        let id = world.add("team_round_timer");
        if let Some(e) = world.entity_mut(id) {
            e.set_targetname(name);
        }
        world.dispatch_spawn(rules, id);
        if let Some(t) = world.objectives.timers.get_mut(&id) {
            t.koth_team = team;
            t.show_in_hud = true;
        }
        set_time_remaining(world, id, self.timer_length);
        pause(world, id);
        world.objectives.koth_timers[team as usize] = Some(id);
        id
    }
}

impl Class for KothLogic {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "timer_length" => self.timer_length = atoi(value),
            "unlock_point" => self.unlock_point = atoi(value),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let koth = world.objectives.is_koth;
        match input.name {
            "roundspawn" => {
                if koth {
                    self.blue = Some(self.make(world, rules, TF_TEAM_BLUE, "zz_blue_koth_timer"));
                    self.red = Some(self.make(world, rules, TF_TEAM_RED, "zz_red_koth_timer"));
                }
            }
            "roundactivate" => {
                let o = &world.objectives;
                if koth && let Some(m) = o.master().and_then(|m| o.masters.get(&m)) {
                    let v = format!("{}", self.unlock_point);
                    for p in m.control_points.clone() {
                        lock_input(world, rules, p, false, &v);
                        if self.unlock_point > 0.0 {
                            lock_input(world, rules, p, true, &v);
                        }
                    }
                }
            }
            "setredtimer" | "setbluetimer" | "addredtimer" | "addbluetimer" => {
                let t = if input.name.contains("red") { self.red } else { self.blue };
                if koth && let Some(t) = t {
                    if input.name.starts_with("set") {
                        set_time_remaining(world, t, atoi(input.value));
                    } else {
                        add_seconds(world, rules, t, atoi(input.value), TEAM_UNASSIGNED);
                    }
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// tf_logic_arena: when the arena's point unlocks.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct ArenaLogic {
    enable_delay: f64,
    fired: bool,
}

impl Default for ArenaLogic {
    fn default() -> Self {
        Self { enable_delay: 60.0, fired: false }
    }
}

impl ArenaLogic {
    pub(crate) fn round_start(&mut self, world: &mut World, id: i32) {
        self.fired = false;
        fire(world, id, "OnArenaRoundStart");
        world.objectives.arena_cap_enable_time = world.curtime + self.enable_delay;
        sound(world, "Announcer.AM_RoundStartRandom", 0);
    }
}

impl Class for ArenaLogic {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        if key == "capenabledelay" {
            self.enable_delay = atof(value);
            return true;
        }
        base_key_value(core, key, value)
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let now = world.curtime;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = now;
        }
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let next = world.curtime + 0.1;
        if let Some(e) = world.entity_mut(id) {
            e.next_think = next;
        }
        if rules.state == GR_STATE_STALEMATE && world.objectives.arena_cap_enable_time <= world.curtime && !self.fired {
            self.fired = true;
            fire(world, id, "OnCapEnabled");
        }
    }
}

pub(super) const FACTORIES: [(&str, Factory); 4] = [
    ("game_round_win", || Box::<RoundWin>::default()),
    ("tf_gamerules", || Box::<RulesProxy>::default()),
    ("tf_logic_koth", || Box::<KothLogic>::default()),
    ("tf_logic_arena", || Box::<ArenaLogic>::default()),
];
