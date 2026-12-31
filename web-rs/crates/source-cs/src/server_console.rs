//! `console/tf2-server.ts` and the checks of `console/server-commands.ts`, as Counter-Strike's console
//! (`console.ts`) is one: who may run which command, how often, and with what; the replicated cvars; and the shared
//! commands. What Counter-Strike's own do is in [`console`](crate::console).
//!
//! A dedicated room has no admin: nobody sets a cvar, and `sv_cheats` stays 0. A listen server's owner may do both.

use crate::console::{self, ERROR, INFO, SUCCESS, WARN, is_target, say};
use crate::movement::CS_MOVE_PARAMS;
use crate::player::{self, cs_player, cs_player_mut};
use crate::tables::{Command, Cvar, TABLES};
use crate::world::cs_mut;
use source_formats::keyvalues::{js_number, js_parse_float};
use source_server::host::{MatchOptions, Tf2MatchHost};
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::events::SimEvent;
use source_sim::game::damage_info::{DMG_PREVENT_PHYSICS_FORCE, DamageInfo};
use source_sim::game::entity::{EntityCore, collision_group};
use source_sim::game::io::{QueuedEvent, Target};
use source_sim::game::rules::GR_STATE_PREROUND;
use source_sim::game::v::js;
use source_sim::game::world::{EntityFilter, Map, World};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::types::TraceResult;
use std::collections::HashMap;

/// Commands a player may run at once, and how fast they come back.
pub const RATE_BURST: f64 = 20.0;
pub const RATE_PER_SECOND: f64 = 8.0;
const ARG_MAX: usize = 64;
const FCVAR_NOTIFY: u32 = 1 << 8;
const FCVAR_REPLICATED: u32 = 1 << 13;
const FCVAR_CHEAT: u32 = 1 << 14;

/// Who administers the match, by the id a player was added with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// A listen server; else a dedicated room, which never has cheats.
    pub listen: bool,
    pub owner: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    at: f64,
}

/// What a checkpoint carries of the console.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ConsoleState {
    values: Vec<(String, String)>,
    restart_at: f64,
}

#[derive(Debug)]
pub struct ServerConsole {
    pub policy: Policy,
    /// By the place in `TABLES.cvars`.
    values: Vec<String>,
    buckets: HashMap<i32, Bucket>,
    restart_at: f64,
}

/// A checked argument.
#[derive(Clone, Debug, PartialEq)]
enum Checked {
    Num(f64),
    Word(String),
}

impl Checked {
    fn num(&self) -> f64 {
        match self {
            Checked::Num(n) => *n,
            Checked::Word(s) => js_number(s),
        }
    }
    fn text(&self) -> String {
        match self {
            Checked::Num(n) => number_text(*n),
            Checked::Word(s) => s.clone(),
        }
    }
}

/// `String(n)`.
fn number_text(n: f64) -> String {
    let a = n.abs();
    if n == 0.0 {
        "0".into()
    } else if (1e-6..1e21).contains(&a) {
        n.to_string()
    } else {
        let s = format!("{n:e}");
        if s.contains("e-") { s } else { s.replace('e', "e+") }
    }
}

fn length(s: &str) -> usize {
    s.encode_utf16().count()
}

fn printable(s: &str) -> bool {
    s.chars().all(|c| c >= ' ' && c != '\u{7f}')
}

/// The arguments as console words; `None` when one is not usable.
fn arg_words(args: &[Arg]) -> Option<Vec<String>> {
    args.iter()
        .map(|a| match a {
            Arg::Num(n) => n.is_finite().then(|| number_text(*n)),
            Arg::Bool(b) => Some(if *b { "1" } else { "0" }.into()),
            Arg::Str(s) => (length(s) <= ARG_MAX && printable(s)).then(|| s.clone()),
        })
        .collect()
}

fn is_numeric(s: &str) -> bool {
    fn digits(s: &str) -> &str {
        s.trim_start_matches(|c: char| c.is_ascii_digit())
    }
    let s = s.trim();
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let after = digits(s);
    let whole = after.len() < s.len();
    let (rest, fraction) = match after.strip_prefix('.') {
        Some(f) => (digits(f), digits(f).len() < f.len()),
        None => (after, false),
    };
    if !whole && !fraction {
        return false;
    }
    let Some(e) = rest.strip_prefix(['e', 'E']) else { return rest.is_empty() };
    let e = e.strip_prefix(['+', '-']).unwrap_or(e);
    !e.is_empty() && digits(e).is_empty()
}

fn atof(s: &str) -> f64 {
    let v = js_parse_float(s);
    if v.is_finite() { v } else { 0.0 }
}

/// The patterns the table's words have.
fn matches(re: &str, word: &str) -> bool {
    let word_char = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let (most, ok): (usize, &dyn Fn(char) -> bool) = match re {
        r"^[a-z0-9_]{1,48}$" => (48, &|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
        r"^[!*\w.-]{1,64}$" => (64, &|c| word_char(c) || matches!(c, '!' | '*' | '.' | '-')),
        r"^\w{1,64}$" => (64, &word_char),
        _ => return false,
    };
    (1..=most).contains(&length(word)) && word.chars().all(ok)
}

fn usage(spec: &Command) -> String {
    let mut out = format!("Usage:  {}", spec.name);
    for a in &spec.args {
        out += &if a.optional { format!(" [{}]", a.name) } else { format!(" <{}>", a.name) };
    }
    out
}

/// `validateServerArgs`: a command's words against its table entry, or what to say.
fn check_args(spec: &Command, words: &[String]) -> Result<Vec<Checked>, String> {
    if words.len() > spec.args.len() {
        return Err(usage(spec));
    }
    let mut out = Vec::new();
    let bound = |v: Option<f64>, none: &str| v.map_or(none.to_owned(), number_text);
    for (i, a) in spec.args.iter().enumerate() {
        let Some(w) = words.get(i).filter(|w| !w.is_empty()) else {
            // Optional arguments end at the first missing one.
            if a.optional && words.iter().skip(i).all(String::is_empty) {
                break;
            }
            return Err(usage(spec));
        };
        let name = &spec.name;
        match a.kind.as_str() {
            "float" | "int" => {
                if !is_numeric(w) {
                    return Err(format!("{name}: {} must be a number ({})", a.name, usage(spec)));
                }
                let v = atof(w);
                let v = if a.kind == "int" { v.trunc() } else { v };
                if a.min.is_some_and(|m| v < m) || a.max.is_some_and(|m| v > m) {
                    let (min, max) = (bound(a.min, "-∞"), bound(a.max, "∞"));
                    return Err(format!("{name}: {} must be between {min} and {max}", a.name));
                }
                out.push(Checked::Num(v));
            }
            "word" => {
                let lower = w.to_lowercase();
                if a.values.as_ref().is_some_and(|v| !v.contains(&lower)) {
                    return Err(format!("{name}: unknown {} \"{w}\"", a.name));
                }
                if a.re.as_ref().is_some_and(|re| !matches(re, &lower)) {
                    return Err(format!("{name}: invalid {} \"{w}\"", a.name));
                }
                out.push(Checked::Word(lower));
            }
            _ => out.push(Checked::Word(w.clone())),
        }
    }
    Ok(out)
}

/// `validateCvarValue`: a value the server takes, within the cvar's limits.
fn check_value(spec: &Cvar, word: &str) -> Option<String> {
    if length(word) > ARG_MAX || !printable(word) || !is_numeric(word) {
        return None;
    }
    let mut v = atof(word);
    v = spec.min.map_or(v, |m| js::max(m, v));
    v = spec.max.map_or(v, |m| js::min(m, v));
    Some(match spec.kind.as_str() {
        "bool" => if v != 0.0 { "1" } else { "0" }.into(),
        "int" => number_text(v.trunc()),
        _ => number_text(js::round(v * 1e4) / 1e4),
    })
}

fn is_cheat(spec: &Cvar) -> bool {
    spec.access == "cheat" || spec.flags & FCVAR_CHEAT != 0
}

fn cvar_at(name: &str) -> Option<usize> {
    TABLES.cvars.iter().position(|c| c.name == name)
}

/// `toFixed(6)`: the nearest, and of two as near the larger, where Rust takes the even one.
fn f6(v: f64) -> String {
    let a = v.abs();
    // Halves of a millionth that a number can hold are multiples of 1/128, so this is exact.
    let halfway = a < 1e6 && (a * 128.0).fract() == 0.0 && (a * 1e6).fract() == 0.5;
    let a = if halfway { (a * 1e6).ceil() / 1e6 } else { a };
    format!("{}{a:.6}", if v < 0.0 { "-" } else { "" })
}

fn replicate(w: &mut World, name: &str, value: &str, to: Option<i32>) {
    let mut fields = Vec::new();
    if let Some(to) = to {
        fields.push(("to".to_owned(), Value::Num(f64::from(to))));
    }
    fields.push(("name".to_owned(), Value::Str(name.into())));
    fields.push(("value".to_owned(), Value::Str(value.into())));
    w.events.push(SimEvent::Other(Box::new(WireEvent { kind: "cvar".into(), fields })));
}

impl ServerConsole {
    /// The match's own settings are the starting values.
    pub fn new(w: &World, options: &MatchOptions, policy: Policy) -> Self {
        let values = TABLES
            .cvars
            .iter()
            .map(|c| match c.name.as_str() {
                "mp_friendlyfire" => if w.options.friendly_fire { "1" } else { "0" }.into(),
                "bot_quota" => options.bot_count.to_string(),
                name => console::cvar(w, name).unwrap_or_else(|| c.default.clone()),
            })
            .collect();
        Self { policy, values, buckets: HashMap::new(), restart_at: -1.0 }
    }

    /// A cvar's value as text.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.get(cvar_at(name)?).map(String::as_str)
    }

    fn set_value(&mut self, name: &str, value: String) {
        if let Some(at) = cvar_at(name) {
            self.values[at] = value;
        }
    }

    pub fn cheats(&self) -> bool {
        self.value("sv_cheats") == Some("1")
    }

    pub fn state(&self) -> ConsoleState {
        let names = TABLES.cvars.iter().map(|c| c.name.clone());
        ConsoleState { values: names.zip(self.values.iter().cloned()).collect(), restart_at: self.restart_at }
    }

    pub fn set_state(&mut self, state: ConsoleState) {
        for (name, value) in state.values {
            self.set_value(&name, value);
        }
        self.restart_at = state.restart_at;
    }

    /// A player's console learns the replicated values that are not the defaults.
    pub fn joined(&self, w: &mut World, id: i32) {
        for (c, v) in TABLES.cvars.iter().zip(&self.values) {
            if c.flags & FCVAR_REPLICATED != 0 && *v != c.default {
                replicate(w, &c.name, v, Some(id));
            }
        }
    }

    /// Before the world steps: a pending restart, and the gravity.
    pub fn tick(&mut self, w: &mut World) {
        if self.restart_at >= 0.0 && w.curtime >= self.restart_at {
            self.restart_at = -1.0;
            restart_game(w);
        }
        let g = self.value("sv_gravity").map_or(CS_MOVE_PARAMS.gravity, js_number);
        w.gravity = g;
        cs_mut(w).move_params.gravity = g;
    }

    fn rate_ok(&mut self, id: i32, now: f64) -> bool {
        let b = self.buckets.entry(id).or_insert(Bucket { tokens: RATE_BURST, at: now });
        b.tokens = js::min(RATE_BURST, b.tokens + (now - b.at) * RATE_PER_SECOND);
        b.at = now;
        if b.tokens < 1.0 {
            return false;
        }
        b.tokens -= 1.0;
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
        let name = cmd.command.to_lowercase();
        let spec = TABLES.commands.iter().find(|c| c.name == name);
        let cvar = cvar_at(&name);
        if spec.is_none() && cvar.is_none() {
            return false;
        }
        if !self.rate_ok(id, host.world.curtime) {
            return true;
        }
        let w = &mut host.world;
        let error = |w: &mut World, text: String| say(w, Some(me), &text, ERROR, None);
        let Some(words) = arg_words(&cmd.args) else {
            error(w, format!("{}: invalid arguments", cmd.command));
            return true;
        };
        let owner = self.policy.owner == Some(id);
        let Some(spec) = spec else {
            if let Some(at) = cvar {
                self.cvar_command(host, me, owner, at, &words);
            }
            return true;
        };
        if spec.access == "host" && !owner {
            error(w, format!("{name}: {}", self.not_host()));
        } else if spec.access == "cheat" && !self.cheats() {
            let why = "in multiplayer, unless the server has sv_cheats set to 1.";
            error(w, format!("Can't use cheat command {name} {why}"));
        } else {
            match check_args(spec, &words) {
                Ok(args) => self.run(host, me, &name, &args),
                Err(why) => say(w, Some(me), &why, WARN, None),
            }
        }
        true
    }

    fn cvar_command(&mut self, host: &mut Tf2MatchHost, me: i32, owner: bool, at: usize, words: &[String]) {
        let w = &mut host.world;
        let spec = &TABLES.cvars[at];
        let name = &spec.name;
        let error = |w: &mut World, text: String| say(w, Some(me), &text, ERROR, None);
        let Some(word) = words.first() else {
            let bound = |v: Option<f64>| v.map_or(String::new(), number_text);
            let range = if spec.min.is_some() || spec.max.is_some() {
                format!(" min. {} max. {}", bound(spec.min), bound(spec.max))
            } else {
                String::new()
            };
            let text =
                format!("\"{name}\" = \"{}\" ( def. \"{}\" ){range}\n - {}", self.values[at], spec.default, spec.help);
            return say(w, Some(me), &text, INFO, None);
        };
        if name == "sv_cheats" && !self.policy.listen {
            error(w, "sv_cheats is locked to 0 on dedicated servers.".into());
        } else if !owner {
            error(w, format!("Can't change \"{name}\": {}", self.not_host()));
        } else if is_cheat(spec) && !self.cheats() {
            let why = "in multiplayer, unless the server has sv_cheats set to 1.";
            error(w, format!("Can't use cheat cvar {name} {why}"));
        } else {
            match check_value(spec, word) {
                Some(value) => self.set_cvar(host, at, value),
                None => error(w, format!("{name}: invalid value \"{word}\"")),
            }
        }
    }

    /// Sets a cvar already permitted, and tells whoever must hear.
    fn set_cvar(&mut self, host: &mut Tf2MatchHost, at: usize, value: String) {
        let spec = &TABLES.cvars[at];
        if self.values[at] == value {
            return;
        }
        self.values[at].clone_from(&value);
        match spec.name.as_str() {
            "mp_friendlyfire" => host.world.options.friendly_fire = value != "0",
            "bot_quota" => {
                host.options.bot_count = (js_number(&value) as usize).min(host.options.max_players);
                host.rebalance_bots();
            }
            "bot_difficulty" => host.bot_difficulty = js_number(&value) as i32,
            // `CsMatchHost::timescale` tells whoever keeps the clock; the gravity is `tick`'s.
            name => {
                console::set_cvar(&mut host.world, name, &value);
            }
        }
        let w = &mut host.world;
        if spec.flags & FCVAR_NOTIFY != 0 {
            say(w, None, &format!("Server cvar '{}' changed to {value}", spec.name), INFO, None);
        }
        if spec.flags & FCVAR_REPLICATED != 0 {
            replicate(w, &spec.name, &value, None);
        }
        if spec.name == "sv_cheats" && value == "0" {
            self.end_cheats(host);
        }
    }

    /// Everyone's cheats end, and the cheat cvars go back.
    fn end_cheats(&mut self, host: &mut Tf2MatchHost) {
        for id in 1..=MAX_PLAYERS as i32 {
            let w = &mut host.world;
            let Some(p) = cs_player(w, id) else { continue };
            if p.mv.move_type == MOVETYPE_NOCLIP {
                set_noclip(w, id, false);
            }
            if let Some(e) = w.entity_mut(id) {
                e.flags &= !(FL_GODMODE | FL_NOTARGET);
            }
            if let Some(p) = cs_player_mut(w, id) {
                p.buddha = false;
            }
        }
        for (at, c) in TABLES.cvars.iter().enumerate() {
            if is_cheat(c) {
                self.set_cvar(host, at, c.default.clone());
            }
        }
    }

    fn run(&mut self, host: &mut Tf2MatchHost, me: i32, name: &str, args: &[Checked]) {
        let arg = |i: usize| args.get(i).map_or(f64::NAN, Checked::num);
        let word = |i: usize| args.get(i).map(Checked::text);
        let tell = |w: &mut World, text: &str, level: i32| say(w, Some(me), text, level, None);
        let w = &mut host.world;
        match name {
            "bot_add" | "bot_add_t" | "bot_add_ct" => {
                let team = match (name, word(0).as_deref()) {
                    ("bot_add_t", _) | ("bot_add", Some("t")) => "red",
                    ("bot_add_ct", _) | ("bot_add", Some("ct")) => "blue",
                    _ => "auto",
                };
                let most = host.options.max_players;
                if host.player_count() >= most {
                    return tell(&mut host.world, &format!("{name}: the server is full"), WARN);
                }
                host.options.bot_count = most.min(host.bots().len() + 1);
                let difficulty = word(usize::from(name == "bot_add"));
                let named = ["easy", "normal", "hard", "expert"].iter().position(|&d| difficulty.as_deref() == Some(d));
                let added = host.add_bots_to(1, team, named.map_or(host.bot_difficulty, |d| d as i32));
                self.set_value("bot_quota", host.options.bot_count.to_string());
                tell(&mut host.world, &format!("Added {added} bot"), SUCCESS);
            }
            "bot_kick" | "bot_kill" => {
                let who = word(0).unwrap_or_else(|| "all".into()).to_lowercase();
                let targets: Vec<i32> = host.bots().into_iter().filter(|&b| is_target(&host.world, b, &who)).collect();
                for &b in &targets {
                    if name == "bot_kill" {
                        host.world.with_rules(|w, rules| player::commit_suicide(w, rules, b));
                    } else {
                        host.remove_bot(b);
                    }
                }
                if name == "bot_kick" {
                    host.options.bot_count = host.bots().len();
                    self.set_value("bot_quota", host.options.bot_count.to_string());
                }
                let done = if name == "bot_kill" { "Killed" } else { "Kicked" };
                let s = if targets.len() == 1 { "" } else { "s" };
                tell(&mut host.world, &format!("{done} {} bot{s}", targets.len()), SUCCESS);
            }
            "kill" => w.with_rules(|w, rules| player::commit_suicide(w, rules, me)),
            "explode" => w.with_rules(|w, rules| player::explode(w, rules, me)),
            "status" => self.status(host, me),
            "ping" => {
                tell(w, "Client ping times:", INFO);
                for (_, entity, rtt) in host.humans() {
                    let name = host.player(entity).map_or(String::new(), |p| p.name);
                    let ms = js::round(rtt * 1000.0);
                    tell(&mut host.world, &format!("{ms:>4} ms : {name}"), INFO);
                }
            }
            "getpos" => {
                let Some(o) = w.entity(me).map(|e| e.origin) else { return };
                let a = cs_player(w, me).map_or(Vec3::ZERO, |p| p.eye_angles);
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
                    self.restart_at = w.curtime + seconds;
                    let unit = if seconds == 1.0 { "second" } else { "seconds" };
                    say(w, None, &format!("Game will restart in {} {unit}", number_text(seconds)), INFO, None);
                }
            }
            "noclip" => {
                if !w.is_alive(me) {
                    return tell(w, "noclip: you must be alive", WARN);
                }
                let on = cs_player(w, me).is_some_and(|p| p.mv.move_type != MOVETYPE_NOCLIP);
                set_noclip(w, me, on);
            }
            "buddha" => {
                let Some(p) = cs_player_mut(w, me) else { return };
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
            "setpos" => {
                let Some(z) = w.entity(me).map(|e| e.origin.z) else { return };
                let to = Vec3::new(arg(0), arg(1), if args.len() > 2 { arg(2) } else { z });
                w.teleport_entity(me, to, None, Some(Vec3::ZERO));
                if stuck(w, me) {
                    tell(w, "setpos into world, use noclip to unstick yourself!", WARN);
                }
            }
            "setang" => {
                let roll = if args.len() > 2 { arg(2) } else { 0.0 };
                let to = Vec3::new(js::max(-89.0, js::min(89.0, arg(0))), arg(1), roll);
                if let Some(p) = cs_player_mut(w, me) {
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
                    w.take_health(me, -damage, false);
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
            _ => {
                let words: Vec<String> = args.iter().map(Checked::text).collect();
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                console::run(w, me, name, &words);
            }
        }
    }

    fn status(&self, host: &mut Tf2MatchHost, me: i32) {
        let o = host.world.entity(me).map_or(Vec3::ZERO, |e| e.origin);
        let at = |v: f64| number_text(js::round(v));
        let (humans, bots) = (host.humans(), host.bots());
        let options = &host.options;
        let mut lines = vec![
            format!("hostname: {}", options.name),
            "version : RMH CSGO (browser Source engine)".into(),
            format!("map     : {} at: {} x, {} y, {} z", options.map, at(o.x), at(o.y), at(o.z)),
            format!(
                "server  : {}, sv_cheats {}",
                if self.policy.listen { "listen (your browser)" } else { "dedicated (games hub)" },
                self.value("sv_cheats").unwrap_or("0")
            ),
            format!("players : {} humans, {} bots ({} max)", humans.len(), bots.len(), options.max_players),
            "# userid name                             ping state".into(),
        ];
        let people = humans.iter().map(|&(_, e, rtt)| (e, Some(rtt))).chain(bots.iter().map(|&e| (e, None)));
        for (entity, rtt) in people {
            let name = format!("\"{}\"", host.player(entity).map_or(String::new(), |p| p.name));
            let pad = " ".repeat(32usize.saturating_sub(length(&name)));
            let alive = if host.world.is_alive(entity) { "active" } else { "dead" };
            let ping = rtt.map_or("BOT ".to_owned(), |rtt| format!("{:>4}", js::round(rtt * 1000.0)));
            lines.push(format!("# {entity:>6} {name}{pad} {ping} {alive}"));
        }
        for line in lines {
            say(&mut host.world, Some(me), &line, INFO, None);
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

fn set_noclip(w: &mut World, id: i32, on: bool) {
    let to = if on { MOVETYPE_NOCLIP } else { MOVETYPE_WALK };
    if let Some(p) = cs_player_mut(w, id) {
        p.mv.move_type = to;
    }
    if let Some(e) = w.entity_mut(id) {
        e.move_type = to;
    }
    say(w, Some(id), if on { "noclip ON" } else { "noclip OFF" }, INFO, None);
    if !on && stuck(w, id) && !unstick(w, id) {
        say(w, Some(id), "Can't find the world", WARN, None);
    }
}

/// In the map itself, whatever entities are about.
fn stuck(w: &World, id: i32) -> bool {
    let Some(e) = w.entity(id) else { return false };
    let map: &dyn CollisionWorld = match &w.map {
        Map::Still(m) => m.as_ref(),
        Map::Brushes(m) => m.as_ref(),
    };
    let mut tr = TraceResult::default();
    map.trace_hull(e.origin, e.origin, e.mins, e.maxs, MASK_PLAYERSOLID, None, &mut tr);
    tr.start_solid || tr.all_solid
}

/// FindPassableSpace: steps out forward, right, left, up, down and back.
fn unstick(w: &mut World, id: i32) -> bool {
    let Some(start) = w.entity(id).map(|e| e.origin) else { return false };
    let yaw = cs_player(w, id).map_or(0.0, |p| p.eye_angles.y) * std::f64::consts::PI / 180.0;
    let (sin, cos) = (js::sin(yaw), js::cos(yaw));
    let dirs = [
        Vec3::new(cos, sin, 0.0),
        Vec3::new(sin, -cos, 0.0),
        Vec3::new(-sin, cos, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(-cos, -sin, 0.0),
    ];
    for d in dirs {
        for step in 1..=32 {
            let dist = f64::from(step * 4);
            let at = Vec3::new(start.x + d.x * dist, start.y + d.y * dist, start.z + d.z * dist);
            if let Some(e) = w.entity_mut(id) {
                e.origin = at;
            }
            if !stuck(w, id) {
                w.teleport_entity(id, at, None, None);
                return true;
            }
        }
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = start;
    }
    false
}

/// What the player looks at.
fn picked(w: &World, id: i32) -> Option<i32> {
    let eye = player::eye_position(w, id);
    let a = cs_player(w, id)?.eye_angles;
    let (pitch, yaw) = (a.x * std::f64::consts::PI / 180.0, a.y * std::f64::consts::PI / 180.0);
    let end = Vec3::new(
        eye.x + js::cos(pitch) * js::cos(yaw) * 8192.0,
        eye.y + js::cos(pitch) * js::sin(yaw) * 8192.0,
        eye.z - js::sin(pitch) * 8192.0,
    );
    let filter = EntityFilter { pass: Some(id), group: collision_group::NONE, ..Default::default() };
    let f = |other: i32, mask: u32| w.should_hit(&filter, other, mask);
    let mut tr = TraceResult::default();
    w.trace_line(eye, end, MASK_SHOT, Some(&f), &mut tr);
    (tr.entity > 0 && w.entity(tr.entity).is_some()).then_some(tr.entity)
}

fn ent_fire(w: &mut World, me: i32, args: &[Checked]) {
    let text = |i: usize| args.get(i).map(Checked::text);
    let target = text(0).unwrap_or_default();
    let input = text(1).unwrap_or_else(|| "Use".into());
    let value = text(2).unwrap_or_default();
    let delay = args.get(3).map_or(0.0, Checked::num);
    let from = w.entity(me).map(EntityCore::handle);
    let to = if target == "!picker" {
        let Some(found) = picked(w, me).and_then(|e| w.entity(e)).map(EntityCore::handle) else {
            return say(w, Some(me), "ent_fire: nothing under the crosshair", WARN, None);
        };
        Target::Entity(found)
    } else {
        // Names are looked up again when it fires.
        if w.find_by_name(&target, Some(me), from, from).is_empty() && w.find_by_classname(&target).is_empty() {
            return say(w, Some(me), &format!("ent_fire: no entity named \"{target}\""), WARN, None);
        }
        Target::Name(target.clone())
    };
    let fire_time = w.curtime + delay;
    let shown = if value.is_empty() { String::new() } else { format!(" {value}") };
    let done = format!("ent_fire {target} {input}{shown}");
    w.queue.insert(QueuedEvent { fire_time, target: to, input, value, activator: from, caller: from });
    say(w, Some(me), &done, SUCCESS, None);
}
