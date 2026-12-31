//! `console/sp-server.ts`: the developer console's server half in single player, and the part of the command
//! table (`tf2-game/console/server-commands.ts`) these two games have. The player is always the host, so
//! `sv_cheats` is theirs to set. Toggles outlive a level: [`SpServerConsole::bind`] sets them on the next world.

use crate::constants::SpGame;
use crate::entities::base::{Kind, state};
use crate::math::{js_number_to_string, js_to_fixed};
use crate::player::Portalgun;
use crate::portal;
use crate::world::SpWorld;
use source_formats::keyvalues::js_trim;
use source_formats::math::{Vec3, angle_vectors, js, vec3};
use source_sim::constants::{FL_NOTARGET, MASK_SHOT, MOVETYPE_NOCLIP, MOVETYPE_WALK};
use source_sim::game::entity::{DAMAGE_NO, DAMAGE_YES};
use source_sim::game::text::atof;
use source_sim::types::TraceResult;

const MAX_COORD: f64 = 16384.0;
/// The most arguments a command has, and the longest text of one.
const MAX_ARGS: usize = 8;
const ARG_MAX: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintLevel {
    Info,
    Warn,
    Error,
    Success,
}

/// What the console asks of its host.
pub trait SpConsoleHooks {
    fn print(&mut self, text: &str, level: PrintLevel);
    /// A cvar's value for the client's console.
    fn cvar(&mut self, name: &str, value: &str);
    /// Loads a level; false when it can't.
    fn change_level(&mut self, map: &str) -> bool;
    /// The published maps.
    fn maps(&self) -> Vec<String>;
    /// The view snaps (setang).
    fn set_view_angles(&mut self, _angles: Vec3) {}
}

/// An argument as the client sends it.
#[derive(Clone, Debug, PartialEq)]
pub enum RawArg {
    Number(f64),
    Bool(bool),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
enum Arg {
    Number(f64),
    Word(String),
}

impl Arg {
    fn number(&self) -> f64 {
        match self {
            Arg::Number(n) => *n,
            Arg::Word(w) => source_formats::keyvalues::js_number(w),
        }
    }

    fn text(&self) -> String {
        match self {
            Arg::Number(n) => js_number_to_string(*n),
            Arg::Word(w) => w.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Player,
    Cheat,
    Host,
}

#[derive(Clone, Copy)]
enum ArgKind {
    Float(f64, f64),
    Int(f64, f64),
    /// A map, an item, a save: `[a-z0-9_]{1,48}`.
    Name,
    /// ent_fire's target: names, `!picker`, wildcards.
    Target,
    Input,
    Text,
}

struct ArgSpec {
    name: &'static str,
    kind: ArgKind,
    optional: bool,
}

const fn arg(name: &'static str, kind: ArgKind) -> ArgSpec {
    ArgSpec { name, kind, optional: false }
}

const fn opt(name: &'static str, kind: ArgKind) -> ArgSpec {
    ArgSpec { name, kind, optional: true }
}

struct Command {
    name: &'static str,
    access: Access,
    args: &'static [ArgSpec],
    portal_only: bool,
}

const fn command(name: &'static str, access: Access, args: &'static [ArgSpec]) -> Command {
    Command { name, access, args, portal_only: false }
}

const COORD: ArgKind = ArgKind::Float(-MAX_COORD, MAX_COORD);
const ANGLE: ArgKind = ArgKind::Float(-360.0, 360.0);

const COMMANDS: &[Command] = &[
    command("kill", Access::Player, &[]),
    command("explode", Access::Player, &[]),
    command("status", Access::Player, &[]),
    command("getpos", Access::Player, &[]),
    command("save", Access::Player, &[opt("name", ArgKind::Name)]),
    command("load", Access::Player, &[opt("name", ArgKind::Name)]),
    command("changelevel", Access::Host, &[arg("map", ArgKind::Name)]),
    command("map", Access::Host, &[arg("map", ArgKind::Name)]),
    command("noclip", Access::Cheat, &[]),
    command("god", Access::Cheat, &[]),
    command("buddha", Access::Cheat, &[]),
    command("notarget", Access::Cheat, &[]),
    command("impulse", Access::Cheat, &[arg("n", ArgKind::Int(0.0, 255.0))]),
    command("give", Access::Cheat, &[arg("item", ArgKind::Name)]),
    command("setpos", Access::Cheat, &[arg("x", COORD), arg("y", COORD), opt("z", COORD)]),
    command("setang", Access::Cheat, &[arg("pitch", ANGLE), arg("yaw", ANGLE), opt("roll", ANGLE)]),
    command("hurtme", Access::Cheat, &[opt("health", ArgKind::Int(-1000.0, 1000.0))]),
    command(
        "ent_fire",
        Access::Cheat,
        &[
            arg("target", ArgKind::Target),
            opt("input", ArgKind::Input),
            opt("value", ArgKind::Text),
            opt("delay", ArgKind::Float(0.0, 600.0)),
        ],
    ),
    Command {
        portal_only: true,
        ..command(
            "portal_place",
            Access::Cheat,
            &[
                arg("portal 0|1", ArgKind::Int(0.0, 1.0)),
                opt("x", COORD),
                opt("y", COORD),
                opt("z", COORD),
                opt("pitch", ANGLE),
                opt("yaw", ANGLE),
                opt("roll", ANGLE),
            ],
        )
    },
];

struct Cvar {
    name: &'static str,
    default: &'static str,
    is_bool: bool,
    cheat: bool,
    portal_only: bool,
    help: &'static str,
}

const CVARS: &[Cvar] = &[
    Cvar {
        name: "sv_cheats",
        default: "0",
        is_bool: true,
        cheat: false,
        portal_only: false,
        help: "Allow cheats on server (the listen server host only; always 0 on dedicated servers).",
    },
    Cvar {
        name: "host_timescale",
        default: "1",
        is_bool: false,
        cheat: true,
        portal_only: false,
        help: "Prescale the clock by this amount (single-player, or a TF2 listen server's host with sv_cheats 1).",
    },
    Cvar {
        name: "sv_portal_placement_never_fail",
        default: "0",
        is_bool: true,
        cheat: true,
        portal_only: true,
        help: "Debug: portals can be placed on any surface.",
    },
];

/// What `give` knows.
pub fn give_items(game: SpGame) -> &'static [&'static str] {
    match game {
        SpGame::Hl2 => &["item_suit", "item_battery", "item_healthkit", "item_healthvial"],
        SpGame::Portal => &["weapon_portalgun", "item_healthkit", "item_healthvial"],
    }
}

fn has(portal_only: bool, game: SpGame) -> bool {
    !portal_only || game == SpGame::Portal
}

/// Short enough, and no control characters.
fn printable(s: &str) -> bool {
    s.encode_utf16().count() <= ARG_MAX && !s.chars().any(|c| c < '\u{20}' || c == '\u{7f}')
}

fn arg_words(raw: &[RawArg]) -> Option<Vec<String>> {
    if raw.len() > MAX_ARGS {
        return None;
    }
    raw.iter()
        .map(|a| match a {
            RawArg::Number(n) => n.is_finite().then(|| js_number_to_string(*n)),
            RawArg::Bool(b) => Some(if *b { "1" } else { "0" }.into()),
            RawArg::Text(t) => printable(t).then(|| t.clone()),
        })
        .collect()
}

/// `/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/`.
fn is_numeric(s: &str) -> bool {
    let sign = |s: &str| s.strip_prefix(['+', '-']).unwrap_or(s).to_owned();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let s = sign(js_trim(s));
    let (mantissa, exponent) = match s.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(sign(e))),
        None => (s.as_str(), None),
    };
    let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    digits(whole) && digits(part) && !(whole.is_empty() && part.is_empty()) && exponent.is_none_or(|e| !e.is_empty() && digits(&e))
}

fn word_ok(w: &str, max: usize, more: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_' || more.contains(c);
    (1..=max).contains(&w.len()) && w.chars().all(ok)
}

fn usage(c: &Command) -> String {
    let args = c.args.iter().map(|a| if a.optional { format!(" [{}]", a.name) } else { format!(" <{}>", a.name) });
    format!("Usage:  {}{}", c.name, args.collect::<String>())
}

/// The words against the command's own arguments: numbers read, words lower-case.
fn validate(c: &Command, words: &[String]) -> Result<Vec<Arg>, String> {
    if words.len() > c.args.len() {
        return Err(usage(c));
    }
    let mut out = Vec::new();
    for (i, a) in c.args.iter().enumerate() {
        let Some(w) = words.get(i).filter(|w| !w.is_empty()) else {
            // Optional ones end at the first that is missing.
            if !a.optional || words.iter().skip(i).any(|w| !w.is_empty()) {
                return Err(usage(c));
            }
            break;
        };
        let lower = w.to_lowercase();
        let ok = match a.kind {
            ArgKind::Float(min, max) | ArgKind::Int(min, max) => {
                if !is_numeric(w) {
                    return Err(format!("{}: {} must be a number ({})", c.name, a.name, usage(c)));
                }
                let mut v = atof(js_trim(w));
                if let ArgKind::Int(..) = a.kind {
                    v = v.trunc();
                }
                if v < min || v > max {
                    return Err(format!(
                        "{}: {} must be between {} and {}",
                        c.name,
                        a.name,
                        js_number_to_string(min),
                        js_number_to_string(max)
                    ));
                }
                out.push(Arg::Number(v));
                continue;
            }
            ArgKind::Text => {
                if !printable(w) {
                    return Err(format!("{}: invalid {}", c.name, a.name));
                }
                out.push(Arg::Word(w.clone()));
                continue;
            }
            ArgKind::Name => word_ok(&lower, 48, "") && !lower.bytes().any(|b| b.is_ascii_uppercase()),
            ArgKind::Target => word_ok(&lower, 64, "!*.-"),
            ArgKind::Input => word_ok(&lower, 64, ""),
        };
        if !ok {
            return Err(format!("{}: invalid {} \"{w}\"", c.name, a.name));
        }
        out.push(Arg::Word(lower));
    }
    Ok(out)
}

fn cvar_value(c: &Cvar, word: &str) -> Option<String> {
    if !printable(word) || !is_numeric(word) {
        return None;
    }
    let v = atof(js_trim(word));
    if c.is_bool {
        return Some(if v == 0.0 { "0" } else { "1" }.into());
    }
    let v = js::min(10.0, js::max(0.1, v));
    Some(js_number_to_string(js::round(v * 1e4) / 1e4))
}

pub struct SpServerConsole {
    pub game: SpGame,
    values: Vec<(&'static str, String)>,
    god: bool,
    buddha: bool,
    noclip: bool,
    notarget: bool,
}

const FULL_GUN: Portalgun = Portalgun { can_fire1: true, can_fire2: true, next_fire: 0.0 };

impl SpServerConsole {
    pub fn new(game: SpGame) -> Self {
        let mine = CVARS.iter().filter(|c| has(c.portal_only, game));
        SpServerConsole {
            game,
            values: mine.map(|c| (c.name, c.default.to_owned())).collect(),
            god: false,
            buddha: false,
            noclip: false,
            notarget: false,
        }
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_str())
    }

    pub fn cheats(&self) -> bool {
        self.value("sv_cheats") == Some("1")
    }

    /// host_timescale, 1 as a rule.
    pub fn timescale(&self) -> f64 {
        let v = source_formats::keyvalues::js_number(self.value("host_timescale").unwrap_or("1"));
        if v.is_finite() && v > 0.0 { v } else { 1.0 }
    }

    /// Sets the toggles on a world that was just loaded.
    pub fn bind(&self, w: &mut SpWorld) {
        let p = w.player;
        if self.god {
            w[p].take_damage = DAMAGE_NO;
        }
        if self.buddha {
            w.p_mut().buddha = true;
        }
        if self.noclip {
            w.p_mut().mv.move_type = MOVETYPE_NOCLIP;
        }
        if self.notarget {
            w[p].flags |= FL_NOTARGET;
        }
        self.apply_portal_cheat(Some(w));
    }

    /// Every value, for a console that just opened.
    pub fn replicate_all(&self, hooks: &mut dyn SpConsoleHooks) {
        for (name, v) in &self.values {
            hooks.cvar(name, v);
        }
    }

    /// Runs one command. False when it is none of this game's.
    pub fn execute(
        &mut self,
        world: Option<&mut SpWorld>,
        hooks: &mut dyn SpConsoleHooks,
        name: &str,
        args: &[RawArg],
    ) -> bool {
        use PrintLevel::{Error, Info, Warn};
        let n = name.to_lowercase();
        let command = COMMANDS.iter().find(|c| c.name == n && has(c.portal_only, self.game));
        let cvar = CVARS.iter().find(|c| c.name == n && has(c.portal_only, self.game));
        if command.is_none() && cvar.is_none() {
            return false;
        }
        let Some(words) = arg_words(args) else {
            hooks.print(&format!("{name}: invalid arguments"), Error);
            return true;
        };
        let refusal = |what: &str, name: &str| {
            format!("Can't use cheat {what} {name} in multiplayer, unless the server has sv_cheats set to 1.")
        };
        if let Some(c) = cvar {
            let Some(word) = words.first() else {
                let now = self.value(c.name).unwrap_or("");
                hooks.print(&format!("\"{}\" = \"{now}\" ( def. \"{}\" )\n - {}", c.name, c.default, c.help), Info);
                return true;
            };
            if c.cheat && !self.cheats() {
                hooks.print(&refusal("cvar", c.name), Error);
            } else if let Some(v) = cvar_value(c, word) {
                self.set(world, hooks, c.name, &v);
            } else {
                hooks.print(&format!("{}: invalid value \"{word}\"", c.name), Error);
            }
            return true;
        }
        let Some(c) = command else { return false };
        if c.access == Access::Cheat && !self.cheats() {
            hooks.print(&refusal("command", c.name), Error);
            return true;
        }
        match validate(c, &words) {
            Ok(args) => self.run(world, hooks, c.name, &args),
            Err(e) => hooks.print(&e, Warn),
        }
        true
    }

    fn set(&mut self, mut world: Option<&mut SpWorld>, hooks: &mut dyn SpConsoleHooks, name: &str, value: &str) {
        let Some(own) = self.values.iter_mut().find(|(n, v)| *n == name && v != value) else { return };
        value.clone_into(&mut own.1);
        hooks.cvar(name, value);
        if name == "sv_cheats" {
            hooks.print(&format!("Server cvar 'sv_cheats' changed to {value}"), PrintLevel::Info);
            if value == "0" {
                // The toggles end, and the cheats' cvars go back.
                self.god = false;
                self.buddha = false;
                self.notarget = false;
                if self.noclip {
                    self.set_noclip(world.as_deref_mut(), hooks, false);
                }
                if let Some(w) = world.as_deref_mut() {
                    let p = w.player;
                    w[p].take_damage = DAMAGE_YES;
                    w[p].flags &= !FL_NOTARGET;
                    w.p_mut().buddha = false;
                }
                for c in CVARS.iter().filter(|c| c.cheat) {
                    self.set(world.as_deref_mut(), hooks, c.name, c.default);
                }
            }
        }
        if name == "sv_portal_placement_never_fail" {
            self.apply_portal_cheat(world);
        }
    }

    fn apply_portal_cheat(&self, world: Option<&mut SpWorld>) {
        if let Some(w) = world.filter(|_| self.game == SpGame::Portal) {
            w.portals.never_fail = self.value("sv_portal_placement_never_fail") == Some("1");
        }
    }

    fn set_noclip(&mut self, world: Option<&mut SpWorld>, hooks: &mut dyn SpConsoleHooks, on: bool) {
        self.noclip = on;
        let Some(w) = world else { return };
        w.p_mut().mv.move_type = if on { MOVETYPE_NOCLIP } else { MOVETYPE_WALK };
        hooks.print(if on { "noclip ON" } else { "noclip OFF" }, PrintLevel::Info);
    }

    fn run(&mut self, world: Option<&mut SpWorld>, hooks: &mut dyn SpConsoleHooks, name: &str, args: &[Arg]) {
        use PrintLevel::{Error, Info, Success, Warn};
        let number = |i: usize| args.get(i).map(Arg::number);
        if name == "changelevel" || name == "map" {
            let map = args[0].text();
            let maps = hooks.maps();
            if !maps.contains(&map) {
                hooks.print(&format!("{name}: {map} is not a published map ({})", maps.join(", ")), Warn);
            } else if !hooks.change_level(&map) {
                hooks.print(&format!("{name}: could not load {map}"), Error);
            }
            return;
        }
        let Some(w) = world else {
            return hooks.print(&format!("{name}: no level is running"), Warn);
        };
        let p = w.player;
        match name {
            "kill" | "explode" => {
                if !w.p().dead {
                    w[p].health = 0.0;
                    w.kill_player();
                }
            }
            "status" => {
                let at = |v: f64| js_number_to_string(js::round(v));
                let o = w[p].origin;
                hooks.print(
                    &format!("map     : {} at: {} x, {} y, {} z", w.map_name, at(o.x), at(o.y), at(o.z)),
                    Info,
                );
                let game = if self.game == SpGame::Hl2 { "Half-Life 2" } else { "Portal" };
                let cheats = self.value("sv_cheats").unwrap_or("");
                hooks.print(&format!("server  : single-player ({game}), sv_cheats {cheats}"), Info);
                hooks.print(&format!("players : 1 (time {} s)", js_to_fixed(w.curtime, 1)), Info);
            }
            "getpos" => {
                let three = |v: Vec3| [v.x, v.y, v.z].map(|c| js_to_fixed(c, 6)).join(" ");
                hooks.print(&format!("setpos {};setang {}", three(w[p].origin), three(w.p().eye_angles)), Info);
            }
            "save" => {
                w.save_checkpoint(false);
                hooks.print("Saved the checkpoint.", Success);
            }
            "load" => {
                if w.checkpoint.is_none() {
                    return hooks.print("load: no checkpoint yet", Warn);
                }
                w.reload_after_death();
                self.bind(w);
                hooks.print("Loaded the checkpoint.", Success);
            }
            "noclip" => {
                let on = w.p().mv.move_type != MOVETYPE_NOCLIP;
                self.set_noclip(Some(w), hooks, on);
            }
            "god" => {
                self.god = w[p].take_damage != DAMAGE_NO;
                w[p].take_damage = if self.god { DAMAGE_NO } else { DAMAGE_YES };
                hooks.print(if self.god { "godmode ON" } else { "godmode OFF" }, Info);
            }
            "buddha" => {
                self.buddha = !w.p().buddha;
                w.p_mut().buddha = self.buddha;
                hooks.print(if self.buddha { "Buddha Mode on..." } else { "Buddha Mode off..." }, Info);
            }
            "notarget" => {
                w[p].flags ^= FL_NOTARGET;
                self.notarget = w[p].flags & FL_NOTARGET != 0;
                hooks.print(if self.notarget { "notarget ON" } else { "notarget OFF" }, Info);
            }
            "impulse" if number(0) == Some(101.0) => {
                // CheatImpulseCommands 101.
                let said = if self.game == SpGame::Hl2 {
                    w.p_mut().has_suit = true;
                    w.p_mut().armor = 100.0;
                    "impulse 101: suit, health and armor (the demo has no weapons)"
                } else {
                    w.p_mut().portalgun = Some(FULL_GUN);
                    "impulse 101: the dual portal gun and full health"
                };
                w[p].health = js::max(w[p].health, w[p].max_health);
                hooks.print(said, Success);
            }
            "give" => self.give(w, hooks, &args[0].text()),
            "setpos" => {
                let z = number(2).unwrap_or(w[p].origin.z);
                w.place_player(vec3(args[0].number(), args[1].number(), z), None, None);
            }
            "setang" => {
                let pitch = js::max(-89.0, js::min(89.0, args[0].number()));
                let a = vec3(pitch, args[1].number(), number(2).unwrap_or(0.0));
                w.place_player(w[p].origin, Some(a), Some(w[p].velocity));
                hooks.set_view_angles(a);
            }
            "hurtme" => {
                let n = number(0).unwrap_or(10.0);
                if n < 0.0 {
                    w[p].health = js::min(w[p].max_health, w[p].health - n);
                } else {
                    w.damage(p, n, 0, Some(p), Some(p));
                }
            }
            "ent_fire" => ent_fire(w, hooks, args),
            "portal_place" => portal_place(w, hooks, args),
            _ => {}
        }
    }

    fn give(&self, w: &mut SpWorld, hooks: &mut dyn SpConsoleHooks, item: &str) {
        let known = give_items(self.game);
        if !known.contains(&item) {
            let text = format!("give: unknown item \"{item}\" ({})", known.join(", "));
            return hooks.print(&text, PrintLevel::Warn);
        }
        let e = w.player;
        let heal = |w: &mut SpWorld, n: f64| w[e].health = js::min(w[e].max_health, w[e].health + n);
        match item {
            "item_suit" => w.p_mut().has_suit = true,
            "item_battery" => w.p_mut().armor = js::min(100.0, w.p().armor + 15.0),
            "item_healthkit" => heal(w, 25.0),
            "item_healthvial" => heal(w, 10.0),
            _ => w.p_mut().portalgun = Some(FULL_GUN),
        }
        hooks.print(&format!("give: {item}"), PrintLevel::Success);
    }
}

fn ent_fire(w: &mut SpWorld, hooks: &mut dyn SpConsoleHooks, args: &[Arg]) {
    use PrintLevel::{Success, Warn};
    let p = w.player;
    let text = |i: usize, d: &str| args.get(i).map_or_else(|| d.to_owned(), Arg::text);
    let (target, input, value) = (text(0, ""), text(1, "Use"), text(2, ""));
    let delay = args.get(3).map_or(0.0, Arg::number);
    let mut name = target.clone();
    if target == "!picker" {
        let eye = w.eye_position();
        let end = eye.ma(8192.0, angle_vectors(w.p().eye_angles).forward);
        let mut tr = TraceResult::default();
        w.trace_line(eye, end, MASK_SHOT, Some(&|id, _| id != p.id), &mut tr);
        let hit = if tr.entity > 0 { w.entity(tr.entity) } else { None };
        name = hit.map(|e| w[e].targetname().to_owned()).unwrap_or_default();
        if name.is_empty() {
            return hooks.print("ent_fire: nothing named under the crosshair", Warn);
        }
    } else if !target.starts_with('!') && w.find_by_name(&target).is_none() {
        return hooks.print(&format!("ent_fire: no entity named \"{target}\""), Warn);
    }
    w.fire_input(&name, &input, &value, delay, Some(p));
    let with = if value.is_empty() { String::new() } else { format!(" {value}") };
    hooks.print(&format!("ent_fire {target} {input}{with}"), Success);
}

/// portal_place <0|1> [x y z pitch yaw roll]: a gun portal where you look, or exactly there.
fn portal_place(w: &mut SpWorld, hooks: &mut dyn SpConsoleHooks, args: &[Arg]) {
    use PrintLevel::{Success, Warn};
    let n = |i: usize| args[i].number();
    let which = usize::from(n(0) == 1.0);
    let colour = ["blue", "orange"][which];
    if args.len() == 1 {
        return if w.fire_portal(which).is_some() {
            hooks.print(&format!("portal_place: {colour} portal placed"), Success);
        } else {
            hooks.print("portal_place: that surface refuses portals", Warn);
        };
    }
    if args.len() < 7 {
        return hooks.print("Usage:  portal_place <0|1> [x y z pitch yaw roll]", Warn);
    }
    let (origin, angles) = (vec3(n(1), n(2), n(3)), vec3(n(4), n(5), n(6)));
    let mine = |e| match &w[e].kind {
        Kind::PropPortal(s) => s.from_gun && s.which == which && s.linkage == 0.0 && !w[e].removed,
        _ => false,
    };
    let found = w.portals.portals.iter().copied().find(|&e| mine(e));
    let e = found.unwrap_or_else(|| {
        w.spawn_entity("prop_portal", None, |w, e| {
            let s = state!(w, e, PropPortal);
            s.which = which;
            s.linkage = 0.0;
            s.from_gun = true;
        })
    });
    portal::entities::place(w, e, origin, angles);
    w.open_portal(e);
    let at = [origin.x, origin.y, origin.z].map(js_number_to_string).join(" ");
    hooks.print(&format!("portal_place: {colour} portal at {at}"), Success);
}
