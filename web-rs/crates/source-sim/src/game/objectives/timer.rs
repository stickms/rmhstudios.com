//! `sim/entities/round-timer.ts`: team_round_timer.

use super::*;
use crate::events::RoundEvent;
use crate::game::rules::{GR_STATE_RND_RUNNING, GR_STATE_TEAM_WIN};
use crate::game::text::atoi;

pub const RT_STATE_SETUP: i32 = 0;
pub const RT_STATE_NORMAL: i32 = 1;
const THINK_INTERVAL: f64 = 0.05;
const NET_ROUND_TIMER: u32 = 193;
const TIME_EPS: f64 = 1e-6;

/// Seconds left, the output, and whether setup warns too.
const WARNINGS: [(f64, &str, bool); 12] = [
    (300.0, "On5MinRemain", false),
    (240.0, "On4MinRemain", false),
    (180.0, "On3MinRemain", false),
    (120.0, "On2MinRemain", false),
    (60.0, "On1MinRemain", true),
    (30.0, "On30SecRemain", true),
    (10.0, "On10SecRemain", true),
    (5.0, "On5SecRemain", true),
    (4.0, "On4SecRemain", true),
    (3.0, "On3SecRemain", true),
    (2.0, "On2SecRemain", true),
    (1.0, "On1SecRemain", true),
];

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Timer {
    pub paused: bool,
    pub time_remaining: f64,
    pub end_time: f64,
    max_length: f64,
    pub disabled: bool,
    pub show_in_hud: bool,
    length: f64,
    initial_length: f64,
    auto_countdown: bool,
    setup_length: f64,
    pub state: i32,
    start_paused: bool,
    show_time_remaining: bool,
    reset_time_on_round_start: bool,
    pub koth_team: i32,
    time_after_setup: f64,
    pause_due_to_win: bool,
    fire_finished: bool,
    fire_warning: [bool; 12],
    last_time: f64,
    setup_at: Option<f64>,
    normal_at: Option<f64>,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            paused: false,
            time_remaining: 0.0,
            end_time: 0.0,
            max_length: 0.0,
            disabled: false,
            show_in_hud: false,
            length: 0.0,
            initial_length: 0.0,
            auto_countdown: true,
            setup_length: 0.0,
            state: RT_STATE_NORMAL,
            start_paused: true,
            show_time_remaining: true,
            reset_time_on_round_start: false,
            koth_team: 0,
            time_after_setup: 0.0,
            pause_due_to_win: false,
            fire_finished: true,
            fire_warning: [true; 12],
            last_time: 0.0,
            setup_at: None,
            normal_at: None,
        }
    }
}

impl Timer {
    pub fn time_remaining_at(&self, now: f64) -> f64 {
        let t = if self.paused { self.time_remaining } else { self.end_time - now };
        if t < 0.0 { 0.0 } else { t }
    }
}

fn timer(world: &mut World, id: i32) -> Option<&mut Timer> {
    world.objectives.timers.get_mut(&id)
}

fn remaining(world: &World, id: i32) -> f64 {
    world.objectives.timers.get(&id).map_or(0.0, |t| t.time_remaining_at(world.curtime))
}

fn rearm(world: &mut World, id: i32) {
    let Some(t) = world.objectives.timers.get(&id) else { return };
    let next =
        [t.setup_at, t.normal_at].into_iter().flatten().fold(-1.0, |m: f64, at| if m < 0.0 || at < m { at } else { m });
    if let Some(e) = world.entity_mut(id) {
        e.next_think = next;
    }
}

fn set_thinks(world: &mut World, id: i32, setup: bool) {
    let at = Some(world.curtime + THINK_INTERVAL);
    if let Some(t) = timer(world, id) {
        (t.setup_at, t.normal_at) = if setup { (at, None) } else { (None, at) };
    }
    rearm(world, id);
}

pub(super) fn set_state(world: &mut World, rules: &mut GameRules, id: i32, state: i32, fire_output: bool) {
    let Some(t) = timer(world, id) else { return };
    t.state = state;
    let setup = state == RT_STATE_SETUP;
    rules.set_setup(world, setup);
    set_thinks(world, id, setup);
    if fire_output {
        fire(world, id, if setup { "OnSetupStart" } else { "OnRoundStart" });
    }
}

fn calculate_output_messages(t: &mut Timer, now: f64) {
    let left = t.time_remaining_at(now);
    t.fire_finished = left > 0.0;
    for (i, w) in WARNINGS.iter().enumerate() {
        t.fire_warning[i] = left >= w.0;
    }
}

pub(super) fn set_time_remaining(world: &mut World, id: i32, seconds: f64) {
    let now = world.curtime;
    let Some(t) = timer(world, id).filter(|t| !t.disabled) else { return };
    let s = if t.max_length > 0.0 { js::min(seconds, t.max_length) } else { seconds };
    t.time_remaining = s;
    t.end_time = now + s;
    t.length = s;
    calculate_output_messages(t, now);
}

pub(super) fn pause(world: &mut World, id: i32) {
    let now = world.curtime;
    let Some(t) = timer(world, id).filter(|t| !t.disabled) else { return };
    if !t.paused {
        t.paused = true;
        t.time_remaining = t.end_time - now;
    }
    t.pause_due_to_win = false;
}

pub(super) fn resume(world: &mut World, id: i32) {
    let now = world.curtime;
    let Some(t) = timer(world, id).filter(|t| !t.disabled) else { return };
    if t.paused {
        t.paused = false;
        t.end_time = now + t.time_remaining;
    }
}

pub(super) fn add_seconds(world: &mut World, rules: &mut GameRules, id: i32, seconds: f64, team_responsible: i32) {
    let now = world.curtime;
    if rules.in_stalemate() || (rules.state != GR_STATE_RND_RUNNING && rules.state != GR_STATE_TEAM_WIN) {
        return;
    }
    let Some(t) = timer(world, id).filter(|t| !t.disabled) else { return };
    let mut add = seconds;
    if t.max_length > 0.0 && t.time_remaining_at(now) + add > t.max_length {
        add = t.max_length - t.time_remaining_at(now);
    }
    if t.paused {
        t.time_remaining += add;
    } else {
        t.end_time += add;
    }
    t.length += add;
    calculate_output_messages(t, now);
    let show = t.show_in_hud;
    let o = &world.objectives;
    let koth = o.is_koth;
    if o.timer_in_hud == Some(id) || koth {
        if !rules.in_stalemate() && rules.state != GR_STATE_TEAM_WIN && !koth {
            if team_responsible >= 2 {
                for team in [2, 3] {
                    let name = if team == team_responsible {
                        "Announcer.TimeAwardedForTeam"
                    } else {
                        "Announcer.TimeAddedForEnemy"
                    };
                    team_sound(world, name, 0, team);
                }
            } else {
                sound(world, "Announcer.TimeAdded", 0);
            }
        }
        if show {
            timer_event(world, rules, add);
        }
    }
}

fn timer_event(world: &mut World, rules: &GameRules, time: f64) {
    let e = RoundEvent { kind: "timer", state: rules.state, time: Some(time), ..RoundEvent::default() };
    world.events.push(SimEvent::Round(e));
}

pub(super) fn set_active_timer(world: &mut World, newly: Option<i32>) {
    let mut chosen = newly;
    for t in world.objectives.timer_ids.clone() {
        if newly == Some(t) {
            continue;
        }
        if let Some(timer) = timer(world, t)
            && !timer.disabled
            && timer.show_in_hud
        {
            if chosen.is_some() {
                timer.show_in_hud = false;
            } else {
                chosen = Some(t);
            }
        }
    }
    world.objectives.timer_in_hud = chosen;
}

fn warn(world: &mut World, id: i32, left: f64, setup: bool) {
    let Some(t) = timer(world, id) else { return };
    let found = WARNINGS.iter().enumerate().find(|(i, w)| (!setup || w.2) && left <= w.0 && t.fire_warning[*i]);
    if let Some((i, w)) = found {
        t.fire_warning[i] = false;
        fire(world, id, w.1);
    }
}

fn setup_think(world: &mut World, rules: &mut GameRules, id: i32) {
    let now = world.curtime;
    let again = now + THINK_INTERVAL;
    let Some(t) = timer(world, id) else { return };
    let last = t.last_time;
    t.last_time = t.time_remaining_at(now);
    if t.disabled || t.paused {
        t.setup_at = Some(again);
        return;
    }
    let left = t.time_remaining_at(now);
    let (show, fire_finished, last_time, after) = (t.show_in_hud, t.fire_finished, t.last_time, t.time_after_setup);
    rules.set_overtime(world, false);
    if last_time > 0.0 && last.floor() != left.floor() && show {
        timer_event(world, rules, left.floor());
    }
    if left <= 0.0 && fire_finished {
        fire(world, id, "OnSetupFinished");
        if let Some(t) = timer(world, id) {
            t.fire_finished = false;
        }
        set_state(world, rules, id, RT_STATE_NORMAL, true);
        set_time_remaining(world, id, after);
        return;
    }
    warn(world, id, left, true);
    if let Some(t) = timer(world, id) {
        t.setup_at = Some(again);
    }
}

fn normal_think(world: &mut World, rules: &mut GameRules, id: i32) {
    let now = world.curtime;
    let again = Some(now + THINK_INTERVAL);
    let Some(t) = timer(world, id) else { return };
    t.normal_at = again;
    if t.disabled || t.paused {
        return;
    }
    if rules.state == GR_STATE_TEAM_WIN {
        pause(world, id);
        if let Some(t) = timer(world, id) {
            t.pause_due_to_win = true;
        }
        return;
    }
    if t.pause_due_to_win {
        t.pause_due_to_win = false;
        resume(world, id);
    }
    let left = remaining(world, id);
    let Some(t) = world.objectives.timers.get(&id) else { return };
    let (show, fire_finished) = (t.show_in_hud, t.fire_finished);
    if left > 0.0 && show {
        rules.set_overtime(world, false);
    }
    if left <= 0.0 && fire_finished {
        if !timer_may_expire(world) {
            if let Some(t) = timer(world, id) {
                t.end_time = now;
            }
            if show && !rules.in_overtime {
                rules.set_overtime(world, true);
            }
            return;
        }
        fire(world, id, "OnFinished");
        if let Some(t) = timer(world, id) {
            t.fire_finished = false;
        }
    } else {
        warn(world, id, left, false);
    }
}

fn round_spawn(world: &mut World, rules: &mut GameRules, id: i32) {
    let now = world.curtime;
    let Some(t) = timer(world, id) else { return };
    t.time_after_setup = if !t.reset_time_on_round_start && t.state == RT_STATE_NORMAL {
        t.time_remaining_at(now).trunc()
    } else {
        t.initial_length
    };
    let (setup, after, start_paused) = (t.setup_length, t.time_after_setup, t.start_paused);
    if setup > 0.0 {
        set_state(world, rules, id, RT_STATE_SETUP, true);
        set_time_remaining(world, id, setup);
    } else {
        set_state(world, rules, id, RT_STATE_NORMAL, true);
        set_time_remaining(world, id, after);
    }
    if !start_paused {
        resume(world, id);
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct TimerClass(Option<Box<Timer>>);

impl Class for TimerClass {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        let Some(t) = &mut self.0 else { return base_key_value(core, key, value) };
        match key {
            "timer_length" => t.initial_length = atoi(value),
            "max_length" => t.max_length = atoi(value),
            "show_in_hud" => t.show_in_hud = atoi(value) != 0.0,
            "startdisabled" => t.disabled = atoi(value) != 0.0,
            "auto_countdown" => t.auto_countdown = atoi(value) != 0.0,
            "setup_length" => t.setup_length = atoi(value),
            "reset_time" => t.reset_time_on_round_start = atoi(value) != 0.0,
            "start_paused" => t.start_paused = atoi(value) != 0.0,
            "show_time_remaining" => t.show_time_remaining = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let Some(t) = self.0.take() else { return };
        let (setup, initial, disabled) = (t.setup_length, t.initial_length, t.disabled);
        world.objectives.timer_ids.push(id);
        world.objectives.timers.insert(id, *t);
        let time = if setup > 0.0 {
            set_state(world, rules, id, RT_STATE_SETUP, true);
            setup
        } else {
            set_state(world, rules, id, RT_STATE_NORMAL, true);
            initial
        };
        if let Some(t) = timer(world, id) {
            t.time_after_setup = initial;
            t.disabled = false;
        }
        pause(world, id);
        set_time_remaining(world, id, time);
        if let Some(t) = timer(world, id) {
            t.disabled = disabled;
            t.length = time;
        }
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if world.objectives.timers.get(&id).is_some_and(|t| t.show_in_hud) {
            set_active_timer(world, Some(id));
        }
    }

    fn on_remove(&mut self, world: &mut World, id: i32) {
        forget(world, id);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        let now = world.curtime + TIME_EPS;
        let Some(t) = timer(world, id) else { return };
        if t.setup_at.is_some_and(|at| at <= now) {
            t.setup_at = None;
            setup_think(world, rules, id);
        }
        if let Some(t) = timer(world, id)
            && t.normal_at.is_some_and(|at| at <= now)
        {
            t.normal_at = None;
            normal_think(world, rules, id);
        }
        rearm(world, id);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let value = input.value;
        match input.name {
            "roundspawn" => round_spawn(world, rules, id),
            "pause" => pause(world, id),
            "resume" => resume(world, id),
            "settime" => set_time_remaining(world, id, atoi(value)),
            "addtime" => add_seconds(world, rules, id, atoi(value), TEAM_UNASSIGNED),
            "addteamtime" => {
                let mut parts = value.split_whitespace().map(atoi);
                let team = parts.next().unwrap_or(0.0) as i32;
                let seconds = parts.next().unwrap_or(0.0);
                if seconds != 0.0 {
                    add_seconds(world, rules, id, seconds, team);
                }
            }
            "restart" => {
                let initial = world.objectives.timers.get(&id).map_or(0.0, |t| t.initial_length);
                set_time_remaining(world, id, initial);
            }
            "setmaxtime" => {
                let max = atoi(value);
                if let Some(t) = timer(world, id) {
                    t.max_length = max;
                }
                if max > 0.0 && remaining(world, id) > max {
                    set_time_remaining(world, id, max);
                }
            }
            "showinhud" => {
                let show = atoi(value);
                let Some(t) = world.objectives.timers.get(&id) else { return true };
                let (was, state) = (t.show_in_hud, t.state);
                if was && show == 0.0 {
                    if world.objectives.timer_in_hud == Some(id) {
                        world.objectives.timer_in_hud = None;
                    }
                    set_active_timer(world, None);
                } else if show == 1.0 {
                    set_active_timer(world, Some(id));
                    set_state(world, rules, id, state, false);
                }
                if let Some(t) = timer(world, id) {
                    t.show_in_hud = show == 1.0;
                }
            }
            "autocountdown" => {
                if let Some(t) = timer(world, id) {
                    t.auto_countdown = atoi(value) == 1.0;
                }
            }
            "setsetuptime" => {
                let s = atoi(value);
                let Some(t) = timer(world, id) else { return true };
                if s >= 0.0 {
                    t.setup_length = s;
                }
                let (now, setup) = (!t.disabled && t.state == RT_STATE_SETUP, t.setup_length);
                if now {
                    set_time_remaining(world, id, setup);
                }
            }
            "enable" => {
                let Some(t) = timer(world, id) else { return true };
                t.disabled = false;
                let show = t.show_in_hud;
                resume(world, id);
                if show {
                    set_active_timer(world, Some(id));
                }
            }
            "disable" => {
                pause(world, id);
                let Some(t) = timer(world, id) else { return true };
                t.disabled = true;
                if t.show_in_hud {
                    set_active_timer(world, None);
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_ROUND_TIMER)
    }

    fn net_field_in(&self, world: &World, _: Option<&GameRules>, core: &EntityCore, name: &str) -> NetValue {
        let Some(t) = world.objectives.timers.get(&core.id) else { return base_net_field(core, name) };
        let n = NetValue::Num;
        let b = NetValue::Bool;
        match name {
            "paused" => b(t.paused),
            "timeRemaining" => n(t.time_remaining),
            "endTime" => n(t.end_time),
            "maxLength" => n(t.max_length),
            "disabled" => b(t.disabled),
            "showInHud" => b(t.show_in_hud),
            "timerLength" => n(t.length),
            "initialLength" => n(t.initial_length),
            "autoCountdown" => b(t.auto_countdown),
            "setupLength" => n(t.setup_length),
            "state" => n(f64::from(t.state)),
            "startPaused" => b(t.start_paused),
            "showTimeRemaining" => b(t.show_time_remaining),
            "kothTeam" => n(f64::from(t.koth_team)),
            "active" => b(world.objectives.timer_in_hud == Some(core.id)),
            _ => n(0.0),
        }
    }
}

pub(super) const FACTORIES: [(&str, Factory); 1] =
    [("team_round_timer", || Box::new(TimerClass(Some(Box::default()))))];
