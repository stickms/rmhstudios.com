//! `console/tf2-server.ts`: TF2's half of the developer console at the match. Who may run what and with which words is
//! [`source_console::server`]'s table; here it is checked again and done.
//!
//! - A dedicated room has no admin: `sv_cheats` stays 0, and host commands and variables are refused (a room that
//!   names an owner lets that player change the match's settings, never cheats).
//! - A listen server is its host's: only they set variables, add bots and restart; with `sv_cheats 1` all may cheat.
//!
//! `sv_gravity` is not here (the simulation moves every player by TF2's own gravity): [`ServerConsole::handle`]
//! answers false for it, as for any unknown name.

use source_console::server::{self, Access, CommandSpec, CvarSpec, Value};
use source_server::host::Tf2MatchHost;
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::events::{ConsoleEvent, Recipients, SimEvent};
use source_sim::game::damage_info::{DMG_PREVENT_PHYSICS_FORCE, DamageInfo};

use source_sim::game::player;
use source_sim::game::rules::GR_STATE_PREROUND;
use source_sim::game::world::World;
use source_sim::net::lobby::ExtraCommand;
use std::collections::{BTreeMap, HashMap};
use tf2_client::Game;
use world::{ent_fire, set_noclip, stuck};

/// Commands a player may run at once, and how fast they come back.
pub const RATE_BURST: f64 = 20.0;
pub const RATE_PER_SECOND: f64 = 8.0;
/// Pickups that may be `give`n before the oldest goes.
pub const GIVE_MAX_ENTITIES: usize = 16;

const INFO: i32 = 0;
const WARN: i32 = 1;
const ERROR: i32 = 2;
const SUCCESS: i32 = 3;

/// What the simulation cannot do.
const LACKING: [&str; 1] = ["sv_gravity"];

/// Who administers the match, by the id a player was added with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// A listen server; else a dedicated room, which never has cheats.
    pub listen: bool,
    pub owner: Option<i32>,
}

/// What a checkpoint carries of the console.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ConsoleState {
    values: Vec<(String, String)>,
    restart_at: Option<f64>,
    fixed_classes: Vec<(i32, i32)>,
    given: Vec<i32>,
}

#[derive(Debug)]
pub struct ServerConsole {
    pub policy: Policy,
    values: BTreeMap<&'static str, String>,
    /// (tokens, when) by player.
    buckets: HashMap<i32, (f64, f64)>,
    restart_at: Option<f64>,
    fixed_classes: BTreeMap<i32, i32>,
    given: Vec<i32>,
}

/// A line in a player's console, or in everyone's; `setang` turns the client's view.
fn say(w: &mut World, to: Option<i32>, text: &str, level: i32, setang: Option<Vec3>) {
    let text = text.chars().take(500).collect();
    let recipients = Recipients { to, ..Default::default() };
    w.events.push(SimEvent::Console(ConsoleEvent { recipients, text, level, setang }));
}

fn replicate(w: &mut World, name: &str, value: &str, to: Option<i32>) {
    // The event is for everyone; one for a joiner alone names them.
    match to {
        None => w.events.push(SimEvent::Cvar { name: name.into(), value: value.into() }),
        Some(to) => {
            use source_sim::net::event_codec::{Value as Field, WireEvent};
            let fields = vec![
                ("to".to_owned(), Field::Num(f64::from(to))),
                ("name".to_owned(), Field::Str(name.into())),
                ("value".to_owned(), Field::Str(value.into())),
            ];
            w.events.push(SimEvent::Other(Box::new(WireEvent { kind: "cvar".into(), fields })));
        }
    }
}

/// `toFixed(6)`: of two as near the larger, where Rust takes the even one.
fn f6(v: f64) -> String {
    let a = v.abs();
    let halfway = a < 1e6 && (a * 128.0).fract() == 0.0 && (a * 1e6).fract() == 0.5;
    let a = if halfway { (a * 1e6).ceil() / 1e6 } else { a };
    format!("{}{a:.6}", if v < 0.0 { "-" } else { "" })
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn class_index(name: &str) -> i32 {
    CLASS_NAMES.iter().position(|c| !name.is_empty() && *c == name).map_or(0, |i| i as i32)
}

impl ServerConsole {
    /// The match's own settings are the starting values.
    pub fn new(host: &Tf2MatchHost, policy: Policy) -> Self {
        let specs = server::CVARS.iter().filter(|c| c.games.contains(&Game::Tf2) && !LACKING.contains(&c.name));
        let mut values: BTreeMap<_, _> = specs.map(|c| (c.name, c.default.to_owned())).collect();
        let rules = host.world.rules().map(|r| r.options).unwrap_or_default();
        for (name, value) in [
            ("tf_bot_quota", host.options.bot_count.to_string()),
            ("tf_bot_difficulty", host.bot_difficulty.max(0).to_string()),
            ("mp_winlimit", rules.win_limit.to_string()),
            ("mp_timelimit", rules.time_limit.to_string()),
            ("mp_friendlyfire", u8::from(host.world.options.friendly_fire).to_string()),
        ] {
            values.insert(name, value);
        }
        Self {
            policy,
            values,
            buckets: HashMap::new(),
            restart_at: None,
            fixed_classes: BTreeMap::new(),
            given: Vec::new(),
        }
    }

    /// A variable's value as text.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    /// Never on a dedicated room, whatever a checkpoint says.
    pub fn cheats(&self) -> bool {
        self.policy.listen && self.value("sv_cheats") == Some("1")
    }

    pub fn is_host(&self, id: i32) -> bool {
        self.policy.owner == Some(id)
    }

    /// A new admin: a room's owner changed, or a listen server's host moved.
    pub fn set_owner(&mut self, id: Option<i32>) {
        self.policy.owner = id;
    }

    /// `host_timescale`, for whoever paces the ticks (a listen server alone).
    pub fn timescale(&self) -> f64 {
        let v = self.value("host_timescale").and_then(|v| v.parse::<f64>().ok());
        if self.cheats() { v.unwrap_or(1.0).clamp(0.1, 10.0) } else { 1.0 }
    }

    /// `tf_bot_force_class` for the bots' driver, 0 for none.
    pub fn force_class(&self) -> i32 {
        self.value("tf_bot_force_class").map_or(0, class_index)
    }

    /// (entity, class) of the bots that `tf_bot_add` named a class for, for the bots' driver.
    pub fn fixed_classes(&self) -> &BTreeMap<i32, i32> {
        &self.fixed_classes
    }

    pub fn state(&self) -> ConsoleState {
        ConsoleState {
            values: self.values.iter().map(|(n, v)| ((*n).to_owned(), v.clone())).collect(),
            restart_at: self.restart_at,
            fixed_classes: self.fixed_classes.iter().map(|(e, c)| (*e, *c)).collect(),
            given: self.given.clone(),
        }
    }

    pub fn set_state(&mut self, state: ConsoleState) {
        for (name, value) in state.values {
            if let Some(held) = self.values.get_mut(name.as_str()) {
                *held = value;
            }
        }
        self.restart_at = state.restart_at;
        self.fixed_classes = state.fixed_classes.into_iter().collect();
        self.given = state.given;
    }

    /// A player's console learns the replicated values that are not the defaults.
    pub fn joined(&self, w: &mut World, entity: i32) {
        for (name, value) in &self.values {
            let spec = server::cvar(name, Game::Tf2);
            if spec.is_some_and(|c| c.flags & source_console::cvar::REPLICATED != 0 && c.default != value) {
                replicate(w, name, value, Some(entity));
            }
        }
    }

    /// Before the world steps.
    pub fn tick(&mut self, host: &mut Tf2MatchHost) {
        let w = &mut host.world;
        // Entity ids are used again.
        self.fixed_classes.retain(|&e, _| w.tf_player(e).is_some_and(|p| p.is_bot));
        if self.restart_at.is_some_and(|at| w.curtime >= at) {
            self.restart_at = None;
            restart_game(w);
        }
    }

    fn rate_ok(&mut self, id: i32, now: f64) -> bool {
        let (tokens, at) = self.buckets.entry(id).or_insert((RATE_BURST, now));
        *tokens = (*tokens + (now - *at) * RATE_PER_SECOND).min(RATE_BURST);
        *at = now;
        if *tokens < 1.0 {
            return false;
        }
        *tokens -= 1.0;
        true
    }

    fn not_host(&self) -> &'static str {
        if self.policy.listen {
            "only the listen server's host can do that"
        } else {
            "only the server operator can do that, and dedicated servers have none"
        }
    }

    /// Runs a command from a human; false when it is not one of the console's.
    pub fn handle(&mut self, host: &mut Tf2MatchHost, id: i32, cmd: &ExtraCommand) -> bool {
        let Some(me) = host.entity_of(id) else { return false };
        let spec = server::command(&cmd.command, Game::Tf2);
        let cvar = server::cvar(&cmd.command, Game::Tf2).filter(|c| spec.is_none() && !LACKING.contains(&c.name));
        if spec.is_none() && cvar.is_none() {
            return false;
        }
        if !self.rate_ok(id, host.world.curtime) {
            return true;
        }
        let Some(words) = server::arg_words(&cmd.args) else {
            let text = format!("{}: invalid arguments", cmd.command);
            say(&mut host.world, Some(me), &text, ERROR, None);
            return true;
        };
        if let Some(spec) = cvar {
            self.cvar_command(host, id, me, spec, &words);
        } else if let Some(spec) = spec {
            self.command(host, id, me, spec, &words);
        }
        true
    }

    fn command(&mut self, host: &mut Tf2MatchHost, id: i32, me: i32, spec: &CommandSpec, words: &[String]) {
        let w = &mut host.world;
        let name = spec.name;
        if spec.access == Access::Host && !self.is_host(id) {
            say(w, Some(me), &format!("{name}: {}", self.not_host()), ERROR, None);
        } else if spec.access == Access::Cheat && !self.cheats() {
            let why = "in multiplayer, unless the server has sv_cheats set to 1.";
            say(w, Some(me), &format!("Can't use cheat command {name} {why}"), ERROR, None);
        } else if spec.free {
            if words.iter().any(|w| w.encode_utf16().count() > server::ARG_MAX) {
                say(w, Some(me), &format!("{name}: invalid arguments"), ERROR, None);
            } else {
                self.bot_add(host, me, words);
            }
        } else {
            match server::check_args(spec, words) {
                Ok(args) => self.run(host, me, name, &args),
                Err(why) => say(w, Some(me), &why, WARN, None),
            }
        }
    }

    fn cvar_command(&mut self, host: &mut Tf2MatchHost, id: i32, me: i32, spec: &CvarSpec, words: &[String]) {
        let w = &mut host.world;
        let name = spec.name;
        let error = |w: &mut World, text: String| say(w, Some(me), &text, ERROR, None);
        let Some(word) = words.first() else {
            let range = spec.range.map_or(String::new(), |(min, max)| format!(" min. {min} max. {max}"));
            let current = self.value(name).unwrap_or_default();
            let text = format!("\"{name}\" = \"{current}\" ( def. \"{}\" ){range}\n - {}", spec.default, spec.help);
            return say(w, Some(me), &text, INFO, None);
        };
        if name == "sv_cheats" && !self.policy.listen {
            error(w, "sv_cheats is locked to 0 on dedicated servers.".into());
        } else if !self.is_host(id) {
            error(w, format!("Can't change \"{name}\": {}", self.not_host()));
        } else if spec.is_cheat() && !self.cheats() {
            let why = "in multiplayer, unless the server has sv_cheats set to 1.";
            error(w, format!("Can't use cheat cvar {name} {why}"));
        } else {
            match server::check_value(spec, word) {
                Some(value) => self.set_cvar(host, spec, value),
                None => error(w, format!("{name}: invalid value \"{word}\"")),
            }
        }
    }

    /// Sets a variable already permitted, and tells whoever must hear.
    fn set_cvar(&mut self, host: &mut Tf2MatchHost, spec: &CvarSpec, value: String) {
        let Some(held) = self.values.get_mut(spec.name) else { return };
        if *held == value {
            return;
        }
        held.clone_from(&value);
        let n: f64 = value.parse().unwrap_or(0.0);
        match spec.name {
            "mp_timelimit" => host.world.with_rules(|_, rules| rules.options.time_limit = n),
            "mp_winlimit" => host.world.with_rules(|_, rules| rules.options.win_limit = n),
            "mp_friendlyfire" => host.world.options.friendly_fire = n != 0.0,
            "tf_bot_quota" => {
                host.options.bot_count = (n as usize).min(host.options.max_players);
                host.rebalance_bots();
            }
            "tf_bot_difficulty" => host.bot_difficulty = n as i32,
            // The others are read by whoever needs them.
            _ => {}
        }
        let w = &mut host.world;
        if spec.flags & source_console::cvar::NOTIFY != 0 {
            say(w, None, &format!("Server cvar '{}' changed to {value}", spec.name), INFO, None);
        }
        if spec.flags & source_console::cvar::REPLICATED != 0 {
            replicate(w, spec.name, &value, None);
        }
        if spec.name == "sv_cheats" && value == "0" {
            self.end_cheats(host);
        }
    }

    /// Everyone's cheats end, and the cheat variables go back.
    fn end_cheats(&mut self, host: &mut Tf2MatchHost) {
        for id in 1..=MAX_PLAYERS as i32 {
            let w = &mut host.world;
            let Some(move_type) = w.tf_player(id).map(|p| p.mv.move_type) else { continue };
            if move_type == MOVETYPE_NOCLIP {
                set_noclip(w, id, false);
            }
            if let Some(e) = w.entity_mut(id) {
                e.flags &= !(FL_GODMODE | FL_NOTARGET);
            }
            if let Some(p) = w.tf_player_mut(id) {
                p.buddha = false;
            }
        }
        for spec in server::CVARS.iter().filter(|c| c.games.contains(&Game::Tf2) && c.is_cheat()) {
            self.set_cvar(host, spec, spec.default.to_owned());
        }
    }

    fn run(&mut self, host: &mut Tf2MatchHost, me: i32, name: &str, args: &[Value]) {
        let arg = |i: usize| args.get(i).map_or(0.0, Value::num);
        let word = |i: usize| args.get(i).map(Value::text).unwrap_or_default();
        let tell = |w: &mut World, text: &str, level: i32| say(w, Some(me), text, level, None);
        let w = &mut host.world;
        match name {
            "kill" | "explode" => {
                w.with_rules(|w, rules| player::commit_suicide(w, rules, me, name == "explode"));
            }
            "status" => self.status(host, me),
            "ping" => {
                tell(w, "Client ping times:", INFO);
                for (_, entity, rtt) in host.humans() {
                    let name = host.player(entity).map_or(String::new(), |p| p.name);
                    let ms = (rtt * 1000.0).round();
                    tell(&mut host.world, &format!("{ms:>4} ms : {name}"), INFO);
                }
            }
            "getpos" => {
                let Some(o) = w.entity(me).map(|e| e.origin) else { return };
                let a = w.tf_player(me).map_or(Vec3::ZERO, |p| p.eye_angles);
                let text =
                    format!("setpos {} {} {};setang {} {} {}", f6(o.x), f6(o.y), f6(o.z), f6(a.x), f6(a.y), f6(a.z));
                tell(w, &text, INFO);
            }
            "mp_restartgame" => {
                let seconds = arg(0);
                if seconds <= 0.0 {
                    say(w, None, "Restarting the game", INFO, None);
                    restart_game(w);
                } else {
                    self.restart_at = Some(w.curtime + seconds);
                    let unit = if seconds == 1.0 { "second" } else { "seconds" };
                    say(w, None, &format!("Game will restart in {seconds} {unit}"), INFO, None);
                }
            }
            "tf_bot_kick" | "tf_bot_kill" => self.bot_remove(host, me, &word(0), name == "tf_bot_kill"),
            "noclip" => {
                if !w.is_alive(me) {
                    return tell(w, "noclip: you must be alive", WARN);
                }
                let on = w.tf_player(me).is_some_and(|p| p.mv.move_type != MOVETYPE_NOCLIP);
                set_noclip(w, me, on);
            }
            // CC_God_f returns in TF2's multiplayer (SDK client.cpp): it changes nothing, and here we say why.
            "god" => {
                tell(w, "god: has no effect in TF2 multiplayer (as in TF2; buddha keeps you at 1 health instead)", WARN)
            }
            "buddha" => {
                let Some(p) = w.tf_player_mut(me) else { return };
                p.buddha = !p.buddha;
                let text = if p.buddha { "Buddha Mode on..." } else { "Buddha Mode off..." };
                tell(w, text, INFO);
            }
            "notarget" => {
                let Some(e) = w.entity_mut(me) else { return };
                e.flags ^= FL_NOTARGET;
                let text = if e.flags & FL_NOTARGET != 0 { "notarget ON" } else { "notarget OFF" };
                tell(w, text, INFO);
            }
            "impulse" => {
                if arg(0) == 101.0 && w.is_alive(me) {
                    w.with_rules(|w, rules| player::regenerate(w, rules, me, true));
                    tell(w, "impulse 101: health and ammo refilled", SUCCESS);
                }
            }
            "give" => self.give(w, me, &word(0)),
            "setpos" => {
                let Some(z) = w.entity(me).map(|e| e.origin.z) else { return };
                let to = Vec3::new(arg(0), arg(1), if args.len() > 2 { arg(2) } else { z });
                w.teleport_entity(me, to, None, Some(Vec3::ZERO));
                if stuck(w, me) {
                    tell(w, "setpos into world, use noclip to unstick yourself!", WARN);
                }
            }
            "setang" => {
                let to = Vec3::new(arg(0).clamp(-89.0, 89.0), arg(1), arg(2));
                if let Some(p) = w.tf_player_mut(me) {
                    p.eye_angles = to;
                }
                if let Some(e) = w.entity_mut(me) {
                    e.angles.y = to.y;
                }
                // The client owns its view, so it is told to turn.
                say(w, Some(me), &format!("setang {} {} {}", f6(to.x), f6(to.y), f6(to.z)), INFO, Some(to));
            }
            "hurtme" => {
                let damage = if args.is_empty() { 10.0 } else { arg(0) };
                if damage < 0.0 {
                    player::take_health(w, me, -damage, false);
                    return;
                }
                let info = DamageInfo {
                    attacker: me,
                    inflictor: me,
                    damage,
                    damage_type: DMG_PREVENT_PHYSICS_FORCE,
                    position: w.entity(me).map_or(Vec3::ZERO, |e| e.origin),
                    ..Default::default()
                };
                w.with_rules(|w, rules| w.apply_damage(rules, me, &info));
            }
            "ent_fire" => ent_fire(w, me, args),
            _ => {}
        }
    }
}

/// `mp_restartgame`: the scores and the map's clock start over with a new round.
fn restart_game(w: &mut World) {
    w.with_rules(|w, rules| {
        rules.reset_game(w);
        rules.transition(w, GR_STATE_PREROUND);
    });
}

mod bots;
mod world;

#[cfg(test)]
mod tests;
