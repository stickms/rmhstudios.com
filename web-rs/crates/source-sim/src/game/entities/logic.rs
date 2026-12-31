//! `sim/logic.ts` and `sim/entities/logic.ts`: the entities a map counts, times and branches with.
//! `game_round_win`, the arena and KOTH logic and tf_gamerules' objective inputs are in `game::objectives`.

use crate::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use crate::events::{HudEvent, Recipients, SimEvent};
use crate::game::entity::*;
use crate::game::rules::{GR_STATE_GAME_OVER, GR_STATE_PREROUND, GR_STATE_TEAM_WIN, GameRules};
use crate::game::text::{atof, atoi, format_float};
use crate::game::v::js;
use crate::game::world::{Factory, World};
use source_formats::keyvalues::js_parse_float;
use std::any::Any;

macro_rules! any {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

fn think_at(world: &mut World, id: i32, at: f64) {
    if let Some(e) = world.entity_mut(id) {
        e.next_think = at;
    }
}

fn me(world: &World, id: i32) -> Option<Handle> {
    world.entity(id).map(EntityCore::handle)
}

fn has_flag(world: &World, id: i32, flag: u32) -> bool {
    world.entity(id).is_some_and(|e| e.has_spawn_flags(flag))
}

const SF_REMOVE_ON_FIRE: u32 = 0x001;
const SF_ALLOW_FAST_RETRIGGER: u32 = 0x002;
const SF_AUTO_FIREONCE: u32 = 0x01;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicRelay {
    pub disabled: bool,
    pub wait_for_refire: bool,
}

impl LogicRelay {
    fn trigger(&mut self, world: &mut World, id: i32, activator: Option<Handle>) {
        if self.disabled || self.wait_for_refire {
            return;
        }
        let max_delay = world
            .entity(id)
            .and_then(|e| e.output("OnTrigger"))
            .map_or(0.0, |o| o.actions.iter().fold(0.0, |m, a| js::max(m, a.delay)));
        world.fire_output(id, "OnTrigger", activator, "", 0.0);
        if has_flag(world, id, SF_REMOVE_ON_FIRE) {
            world.remove(id);
        } else if !has_flag(world, id, SF_ALLOW_FAST_RETRIGGER) {
            self.wait_for_refire = true;
            let from = me(world, id);
            world.add_event_to(id, "EnableRefire", "", max_delay + 0.001, from);
        }
    }
}

impl Class for LogicRelay {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        self.disabled = world.entity(id).is_some_and(|e| e.kv_bool("StartDisabled", false));
    }

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_activate(rules, id);
        if world.entity(id).is_some_and(|e| e.connected("OnSpawn")) {
            think_at(world, id, world.curtime + 0.01);
        }
    }

    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        let from = me(world, id);
        world.fire_output(id, "OnSpawn", from, "", 0.0);
        if has_flag(world, id, SF_REMOVE_ON_FIRE) {
            world.remove(id);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "trigger" => self.trigger(world, id, input.activator),
            "enable" => self.disabled = false,
            "disable" => self.disabled = true,
            "toggle" => self.disabled = !self.disabled,
            "enablerefire" => self.wait_for_refire = false,
            "cancelpending" => {
                if let Some(h) = me(world, id) {
                    world.queue.cancel_from(h);
                }
                self.wait_for_refire = false;
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// logic_auto: fires 0.2 s after (re)spawn. No global state is ever on, so one that asks never fires.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicAuto;

impl Class for LogicAuto {
    any!();

    fn activate(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        if world.entity(id).is_some_and(|e| !e.kv_string("globalstate", "").is_empty()) {
            think_at(world, id, -1.0);
            return;
        }
        world.base_activate(rules, id);
        think_at(world, id, world.curtime + 0.2);
    }

    fn think(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.fire_output(id, "OnNewGame", None, "", 0.0);
        world.fire_output(id, "OnMapSpawn", None, "", 0.0);
        let round = if rules.state == GR_STATE_PREROUND { "OnMultiNewRound" } else { "OnMultiNewMap" };
        world.fire_output(id, round, None, "", 0.0);
        if has_flag(world, id, SF_AUTO_FIREONCE) {
            world.remove(id);
        }
    }
}

/// tf_gamerules: the map's handle on the rules.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GameRulesProxy;

impl Class for GameRulesProxy {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.preserved = true;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let v = js_parse_float(input.value);
        let v = if v.is_nan() { 0.0 } else { v };
        let add = |rules: &mut GameRules, team| {
            let time = js::max(0.0, rules.respawn_wave_base(team) + v);
            rules.set_team_respawn_wave_time(team, time);
        };
        match input.name {
            "setredteamrespawnwavetime" => rules.set_team_respawn_wave_time(TF_TEAM_RED, v),
            "setblueteamrespawnwavetime" => rules.set_team_respawn_wave_time(TF_TEAM_BLUE, v),
            "addredteamrespawnwavetime" => add(rules, TF_TEAM_RED),
            "addblueteamrespawnwavetime" => add(rules, TF_TEAM_BLUE),
            "addredteamscore" => rules.add_team_score(TF_TEAM_RED, v),
            "addblueteamscore" => rules.add_team_score(TF_TEAM_BLUE, v),
            "setstalemateontimelimit"
            | "setredteamgoalstring"
            | "setblueteamgoalstring"
            | "setredteamrole"
            | "setblueteamrole"
            | "playvo"
            | "playvored"
            | "playvoblue"
            | "roundspawn"
            | "roundactivate" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

const MAX_LOGIC_CASES: usize = 16;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicCase {
    pub cases: [String; MAX_LOGIC_CASES],
}

fn case_output(i: usize) -> String {
    format!("OnCase{:02}", i + 1)
}

impl Class for LogicCase {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        if let Some(n) = key.strip_prefix("case").filter(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit())) {
            if let Some(slot) = (atoi(n) as usize).checked_sub(1).and_then(|i| self.cases.get_mut(i)) {
                value.clone_into(slot);
            }
            return true;
        }
        base_key_value(core, key, value)
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "invalue" => {
                let v = input.value.to_lowercase();
                match self.cases.iter().position(|c| !c.is_empty() && c.to_lowercase() == v) {
                    Some(i) => world.fire_output(id, &case_output(i), input.activator, "", 0.0),
                    None => world.fire_output(id, "OnDefault", input.activator, input.value, 0.0),
                }
            }
            "pickrandom" | "pickrandomshuffle" => {
                let connected: Vec<usize> = (0..MAX_LOGIC_CASES)
                    .filter(|&i| world.entity(id).is_some_and(|e| e.connected(&case_output(i))))
                    .collect();
                if !connected.is_empty() {
                    let i = connected[world.random.random_int(0, connected.len() as i32 - 1) as usize];
                    world.fire_output(id, &case_output(i), input.activator, "", 0.0);
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicCompare {
    pub in_value: f64,
    pub compare_value: f64,
}

impl LogicCompare {
    fn compare(&self, world: &mut World, id: i32, activator: Option<Handle>) {
        let value = self.in_value;
        let s = format_float(value);
        if value == self.compare_value {
            world.fire_output(id, "OnEqualTo", activator, &s, 0.0);
        } else {
            world.fire_output(id, "OnNotEqualTo", activator, &s, 0.0);
            let side = if value > self.compare_value { "OnGreaterThan" } else { "OnLessThan" };
            world.fire_output(id, side, activator, &s, 0.0);
        }
    }
}

impl Class for LogicCompare {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "initialvalue" => self.in_value = atof(value),
            "comparevalue" => self.compare_value = atof(value),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "setvalue" => self.in_value = atof(input.value),
            "setvaluecompare" => {
                self.in_value = atof(input.value);
                self.compare(world, id, input.activator);
            }
            "setcomparevalue" => self.compare_value = atof(input.value),
            "compare" => self.compare(world, id, input.activator),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicBranch {
    pub value: bool,
}

impl LogicBranch {
    fn test(&self, world: &mut World, id: i32, activator: Option<Handle>) {
        world.fire_output(id, if self.value { "OnTrue" } else { "OnFalse" }, activator, "", 0.0);
    }
}

impl Class for LogicBranch {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        if key == "initialvalue" {
            self.value = atoi(value) != 0.0;
            return true;
        }
        base_key_value(core, key, value)
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "setvalue" => self.value = atoi(input.value) != 0.0,
            "setvaluetest" => {
                self.value = atoi(input.value) != 0.0;
                self.test(world, id, input.activator);
            }
            "toggle" => self.value = !self.value,
            "toggletest" => {
                self.value = !self.value;
                self.test(world, id, input.activator);
            }
            "test" => self.test(world, id, input.activator),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct LogicMultiCompare {
    values: Vec<f64>,
    should_compare_to_value: bool,
    pub compare_value: f64,
}

impl Class for LogicMultiCompare {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "integervalue" => {
                self.compare_value = atoi(value);
                self.should_compare_to_value = true;
            }
            "shouldcomparetovalue" => self.should_compare_to_value = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "invalue" => {
                if self.values.len() < 32 {
                    self.values.push(atoi(input.value));
                }
            }
            "compareintegers" => {
                let reference =
                    if self.should_compare_to_value { Some(self.compare_value) } else { self.values.first().copied() };
                let equal = !self.values.is_empty() && self.values.iter().all(|&v| Some(v) == reference);
                let output = if equal { "OnEqual" } else { "OnNotEqual" };
                world.fire_output(id, output, input.activator, "", 0.0);
                self.values.clear();
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct MathCounter {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub disabled: bool,
    hit_min: bool,
    hit_max: bool,
}

impl MathCounter {
    fn bounded(&self) -> bool {
        self.min != 0.0 || self.max != 0.0
    }

    fn clamped(&self, v: f64) -> f64 {
        js::max(self.min, js::min(self.max, v))
    }

    fn update(&mut self, world: &mut World, id: i32, activator: Option<Handle>, v: f64) {
        let mut v = v;
        if self.bounded() {
            if v >= self.max {
                if !self.hit_max {
                    self.hit_max = true;
                    world.fire_output(id, "OnHitMax", activator, "", 0.0);
                }
            } else {
                self.hit_max = false;
            }
            if v <= self.min {
                if !self.hit_min {
                    self.hit_min = true;
                    world.fire_output(id, "OnHitMin", activator, "", 0.0);
                }
            } else {
                self.hit_min = false;
            }
            v = self.clamped(v);
        }
        self.value = v;
        world.fire_output(id, "OutValue", activator, &format_float(v), 0.0);
    }
}

impl Class for MathCounter {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "startvalue" => self.value = atoi(value),
            "min" => self.min = atof(value),
            "max" => self.max = atof(value),
            "startdisabled" => self.disabled = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if self.min > self.max {
            std::mem::swap(&mut self.min, &mut self.max);
        }
        if self.bounded() {
            self.value = self.clamped(self.value);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let v = atof(input.value);
        let a = input.activator;
        let next = match input.name {
            "add" => Some(self.value + v),
            "subtract" => Some(self.value - v),
            "multiply" => Some(self.value * v),
            "divide" => Some(if v != 0.0 { self.value / v } else { self.value }),
            "setvalue" => Some(v),
            "setvaluenofire" => {
                if !self.disabled {
                    self.value = if self.bounded() { self.clamped(v) } else { v };
                }
                return true;
            }
            "sethitmax" => {
                self.max = v;
                if self.max < self.min {
                    self.min = self.max;
                }
                self.update(world, id, a, self.value);
                return true;
            }
            "sethitmin" => {
                self.min = v;
                if self.max < self.min {
                    self.max = self.min;
                }
                self.update(world, id, a, self.value);
                return true;
            }
            "getvalue" => {
                world.fire_output(id, "OnGetValue", a, &format_float(self.value), 0.0);
                return true;
            }
            "enable" => {
                self.disabled = false;
                return true;
            }
            "disable" => {
                self.disabled = true;
                return true;
            }
            _ => return world.base_accept_input(rules, id, input),
        };
        if let Some(next) = next
            && !self.disabled
        {
            self.update(world, id, a, next);
        }
        true
    }
}

const SF_MATH_REMAP_IGNORE_OUT_OF_RANGE: u32 = 1;
const SF_MATH_REMAP_CLAMP_OUTPUT_TO_RANGE: u32 = 2;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct MathRemap {
    pub in_min: f64,
    pub in_max: f64,
    pub out1: f64,
    pub out2: f64,
    pub enabled: bool,
}

impl Default for MathRemap {
    fn default() -> Self {
        Self { in_min: 0.0, in_max: 1.0, out1: 0.0, out2: 1.0, enabled: true }
    }
}

impl Class for MathRemap {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "in1" => self.in_min = atof(value),
            "in2" => self.in_max = atof(value),
            "out1" => self.out1 = atof(value),
            "out2" => self.out2 = atof(value),
            "startdisabled" => self.enabled = atoi(value) == 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "invalue" => {
                let v = atof(input.value);
                let clamped = js::max(self.in_min, js::min(self.in_max, v));
                if clamped == v || !has_flag(world, id, SF_MATH_REMAP_IGNORE_OUT_OF_RANGE) {
                    let mut r = self.out1 + ((v - self.in_min) * (self.out2 - self.out1)) / (self.in_max - self.in_min);
                    if has_flag(world, id, SF_MATH_REMAP_CLAMP_OUTPUT_TO_RANGE) {
                        let lo = js::min(self.out1, self.out2);
                        let hi = js::max(self.out1, self.out2);
                        r = js::max(lo, js::min(hi, r));
                    }
                    if self.enabled {
                        world.fire_output(id, "OutValue", input.activator, &format_float(js::fround(r)), 0.0);
                    }
                }
            }
            "enable" => self.enabled = true,
            "disable" => self.enabled = false,
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

const SF_TIMER_UPDOWN: u32 = 1;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct LogicTimer {
    pub refire_time: f64,
    pub lower_random: f64,
    pub upper_random: f64,
    pub use_random_time: bool,
    pub disabled: bool,
    pub up_down_state: bool,
    /// The context think's time, −1 when idle.
    at: f64,
}

impl Default for LogicTimer {
    fn default() -> Self {
        Self {
            refire_time: 0.0,
            lower_random: 0.0,
            upper_random: 0.0,
            use_random_time: false,
            disabled: false,
            up_down_state: false,
            at: -1.0,
        }
    }
}

impl LogicTimer {
    fn set(&mut self, world: &mut World, id: i32, at: f64) {
        self.at = at;
        think_at(world, id, if at >= 0.0 { at } else { -1.0 });
    }

    fn reset(&mut self, world: &mut World, id: i32) {
        let interval = if self.use_random_time {
            world.random.random_float(self.lower_random, self.upper_random)
        } else {
            self.refire_time
        };
        let at = world.curtime + interval;
        self.set(world, id, at);
    }
}

impl Class for LogicTimer {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "refiretime" => self.refire_time = atof(value),
            "lowerrandombound" => self.lower_random = atof(value),
            "upperrandombound" => self.upper_random = atof(value),
            "userandomtime" => self.use_random_time = atoi(value) != 0.0,
            "startdisabled" => self.disabled = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if !self.use_random_time && self.refire_time < 0.01 {
            self.refire_time = 0.01;
        }
        if !self.disabled {
            self.reset(world, id);
        }
    }

    fn think(&mut self, world: &mut World, _: &mut GameRules, id: i32) {
        // The TypeScript's context thinks allow float noise in the comparison.
        if !(self.at >= 0.0 && self.at <= world.curtime + 1e-6) {
            think_at(world, id, self.at);
            return;
        }
        self.at = -1.0;
        if !self.disabled {
            let from = me(world, id);
            if has_flag(world, id, SF_TIMER_UPDOWN) {
                let output = if self.up_down_state { "OnTimerHigh" } else { "OnTimerLow" };
                world.fire_output(id, output, from, "", 0.0);
                self.up_down_state = !self.up_down_state;
            } else {
                world.fire_output(id, "OnTimer", from, "", 0.0);
            }
            self.reset(world, id);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let name = match input.name {
            "toggle" if self.disabled => "enable",
            "toggle" => "disable",
            other => other,
        };
        match name {
            "enable" => {
                self.disabled = false;
                self.reset(world, id);
            }
            "disable" => {
                self.disabled = true;
                self.set(world, id, -1.0);
            }
            "firetimer" => {
                world.fire_output(id, "OnTimer", input.activator, "", 0.0);
                self.reset(world, id);
            }
            "refiretime" => {
                self.refire_time = atof(input.value);
                self.reset(world, id);
            }
            "resettimer" => self.reset(world, id),
            "lowerrandombound" => self.lower_random = atof(input.value),
            "upperrandombound" => self.upper_random = atof(input.value),
            "addtotimer" => {
                if self.at >= 0.0 {
                    let at = self.at + atof(input.value);
                    self.set(world, id, at);
                }
            }
            "subtractfromtimer" => {
                if self.at >= 0.0 {
                    let at = js::max(world.curtime, self.at - atof(input.value));
                    self.set(world, id, at);
                }
            }
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// game_end: ends the match.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GameEnd;

impl Class for GameEnd {
    any!();

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if input.name != "endgame" {
            return world.base_accept_input(rules, id, input);
        }
        rules.game_over = true;
        if rules.state != GR_STATE_TEAM_WIN && !rules.options.loop_forever {
            rules.transition(world, GR_STATE_GAME_OVER);
        }
        true
    }
}

const SF_ENVTEXT_ALLPLAYERS: u32 = 0x0001;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GameText {
    pub message: String,
}

impl Class for GameText {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        if key == "message" {
            value.clone_into(&mut self.message);
            return true;
        }
        base_key_value(core, key, value)
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "display" => {
                let Some(e) = world.entity(id) else { return true };
                let hold = e.kv_number("holdtime", 2.0) + e.kv_number("fadein", 0.0) + e.kv_number("fadeout", 0.0);
                let all = e.has_spawn_flags(SF_ENVTEXT_ALLPLAYERS);
                let to = input
                    .activator
                    .and_then(|h| world.get(h))
                    .map(|a| a.id)
                    .filter(|&a| !all && crate::game::rules::RulesWorld::player(world, a).is_some());
                world.events.push(SimEvent::Hud(HudEvent {
                    recipients: Recipients { to, ..Recipients::default() },
                    kind: "text",
                    key: self.message.replace("\\n", "\n"),
                    hold_time: Some(hold),
                    ..HudEvent::default()
                }));
            }
            "settext" => input.value.clone_into(&mut self.message),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct GameTextTf;

impl Class for GameTextTf {
    any!();

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if input.name != "display" {
            return world.base_accept_input(rules, id, input);
        }
        let Some(e) = world.entity(id) else { return true };
        let team = e.kv_number("display_to_team", 0.0);
        let team = (team == f64::from(TF_TEAM_RED) || team == f64::from(TF_TEAM_BLUE)).then_some(team as i32);
        let event = HudEvent {
            recipients: Recipients { team, ..Recipients::default() },
            kind: "announce",
            key: e.kv_string("message", "").to_owned(),
            params: vec![e.kv_string("icon", "").to_owned()],
            hold_time: None,
        };
        world.events.push(SimEvent::Hud(event));
        true
    }
}

fn make<T: Class + Default>() -> Box<dyn Class> {
    Box::<T>::default()
}

pub(super) const FACTORIES: [(&str, Factory); 15] = [
    ("logic_relay", make::<LogicRelay>),
    ("logic_auto", make::<LogicAuto>),
    ("tf_gamerules", make::<GameRulesProxy>),
    ("info_target", make::<PointEntity>),
    ("info_teleport_destination", make::<PointEntity>),
    ("logic_case", make::<LogicCase>),
    ("logic_compare", make::<LogicCompare>),
    ("logic_branch", make::<LogicBranch>),
    ("logic_multicompare", make::<LogicMultiCompare>),
    ("math_counter", make::<MathCounter>),
    ("math_remap", make::<MathRemap>),
    ("logic_timer", make::<LogicTimer>),
    ("game_end", make::<GameEnd>),
    ("game_text", make::<GameText>),
    ("game_text_tf", make::<GameTextTf>),
];
