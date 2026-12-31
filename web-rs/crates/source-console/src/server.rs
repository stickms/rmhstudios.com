//! `server-commands.ts`: the commands and variables that are the server's, who may run each, and the checks both ends
//! use. The server checks everything again: a client is never trusted.
//!
//! - [`Access::Player`]: anyone in the match.
//! - [`Access::Cheat`]: with the server's `sv_cheats 1`.
//! - [`Access::Host`]: the listen server's host. A dedicated room has no admin, and `sv_cheats` stays 0 there.

mod table;

use source_sim::net::lobby::{Arg, EXTRA_COMMAND_MAX_ARGS};
use tf2_client::Game;

use crate::cvar::{atof, format_number};
use crate::tokenize::length;

pub use table::{COMMANDS, CVARS};

/// coordsize.h `MAX_COORD_FLOAT`.
pub const MAX_COORD: f64 = 16384.0;
/// The longest argument the extra channel carries.
pub const ARG_MAX: usize = 64;

pub const CLASS_WORDS: [&str; 9] =
    ["scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer"];
pub const DIFFICULTY_WORDS: [&str; 4] = ["easy", "normal", "hard", "expert"];
pub const PICKUPS: [&str; 6] = [
    "item_healthkit_small",
    "item_healthkit_medium",
    "item_healthkit_full",
    "item_ammopack_small",
    "item_ammopack_medium",
    "item_ammopack_full",
];

/// What `give` knows in Half-Life 2 and Portal.
pub fn sp_give_items(game: Game) -> &'static [&'static str] {
    match game {
        Game::Hl2 => &["item_suit", "item_battery", "item_healthkit", "item_healthvial"],
        Game::Portal => &["weapon_portalgun", "item_healthkit", "item_healthvial"],
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Player,
    Cheat,
    Host,
}

/// Which words a word argument takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern {
    /// `^[a-z0-9_]{1,48}$`
    Name,
    /// `^[!*\w.-]{1,64}$`
    Target,
    /// `^\w{1,64}$`
    Input,
    OneOf(&'static [&'static str]),
}

impl Pattern {
    fn takes(self, word: &str) -> bool {
        let all = |most: usize, ok: fn(char) -> bool| (1..=most).contains(&length(word)) && word.chars().all(ok);
        match self {
            Self::Name => all(48, |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            Self::Target => all(64, |c| c.is_ascii_alphanumeric() || "_!*.-".contains(c)),
            Self::Input => all(64, |c| c.is_ascii_alphanumeric() || c == '_'),
            Self::OneOf(list) => list.contains(&word),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Float,
    Int,
    Word(Pattern),
    Text,
}

#[derive(Clone, Copy, Debug)]
pub struct ArgSpec {
    pub kind: Kind,
    pub name: &'static str,
    pub optional: bool,
    pub range: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub games: &'static [Game],
    pub access: Access,
    pub args: &'static [ArgSpec],
    pub help: &'static str,
    /// Arguments in any order, checked by the command itself (`tf_bot_add`).
    pub free: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CvarKind {
    Int,
    Float,
    Bool,
    String(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug)]
pub struct CvarSpec {
    pub name: &'static str,
    pub games: &'static [Game],
    pub kind: CvarKind,
    pub default: &'static str,
    pub range: Option<(f64, f64)>,
    pub flags: u32,
    pub access: Access,
    pub help: &'static str,
}

impl CvarSpec {
    /// Whether it needs `sv_cheats`.
    pub fn is_cheat(&self) -> bool {
        self.access == Access::Cheat || self.flags & crate::cvar::CHEAT != 0
    }
}

pub fn command(name: &str, game: Game) -> Option<&'static CommandSpec> {
    let n = name.to_lowercase();
    COMMANDS.iter().find(|c| c.name == n && c.games.contains(&game))
}

pub fn cvar(name: &str, game: Game) -> Option<&'static CvarSpec> {
    let n = name.to_lowercase();
    CVARS.iter().find(|c| c.name == n && c.games.contains(&game))
}

/// No control characters (C0 or DEL).
pub fn printable(s: &str) -> bool {
    s.chars().all(|c| c >= ' ' && c != '\u{7f}')
}

/// The raw arguments of the extra channel as words; None when anything is unusable.
pub fn arg_words(args: &[Arg]) -> Option<Vec<String>> {
    if args.len() > EXTRA_COMMAND_MAX_ARGS {
        return None;
    }
    args.iter()
        .map(|a| match a {
            Arg::Num(n) => n.is_finite().then(|| format_number_exact(*n)),
            Arg::Bool(b) => Some(if *b { "1" } else { "0" }.into()),
            Arg::Str(s) => (length(s) <= ARG_MAX && printable(s)).then(|| s.clone()),
        })
        .collect()
}

/// `String(n)`.
fn format_number_exact(n: f64) -> String {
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

/// `^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$` of the trimmed text.
pub fn is_numeric(s: &str) -> bool {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let s = s.trim();
    let s = s.strip_prefix(['+', '-']).unwrap_or(s);
    let whole = digits(s);
    let mut rest = &s[whole..];
    let mut fraction = 0;
    if let Some(after) = rest.strip_prefix('.') {
        fraction = digits(after);
        rest = &after[fraction..];
    }
    if whole == 0 && fraction == 0 {
        return false;
    }
    let Some(e) = rest.strip_prefix(['e', 'E']) else { return rest.is_empty() };
    let e = e.strip_prefix(['+', '-']).unwrap_or(e);
    !e.is_empty() && digits(e) == e.len()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Word(String),
}

impl Value {
    pub fn num(&self) -> f64 {
        match self {
            Self::Num(n) => *n,
            Self::Word(s) => atof(s),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Self::Num(n) => format_number_exact(*n),
            Self::Word(s) => s.clone(),
        }
    }
}

/// `Usage:  setpos <x> <y> [z]`.
pub fn usage(spec: &CommandSpec) -> String {
    let arg = |a: &ArgSpec| if a.optional { format!(" [{}]", a.name) } else { format!(" <{}>", a.name) };
    format!("Usage:  {}{}", spec.name, spec.args.iter().map(arg).collect::<String>())
}

/// A command's words against its spec, or what to say.
pub fn check_args(spec: &CommandSpec, words: &[String]) -> Result<Vec<Value>, String> {
    if words.len() > spec.args.len() {
        return Err(usage(spec));
    }
    let mut out = Vec::new();
    for (i, a) in spec.args.iter().enumerate() {
        let Some(w) = words.get(i).filter(|w| !w.is_empty()) else {
            // Optional arguments end at the first missing one.
            if a.optional && words.iter().skip(i).all(String::is_empty) {
                break;
            }
            return Err(usage(spec));
        };
        let name = spec.name;
        match a.kind {
            Kind::Float | Kind::Int => {
                if !is_numeric(w) {
                    return Err(format!("{name}: {} must be a number ({})", a.name, usage(spec)));
                }
                let v = atof(w);
                let v = if a.kind == Kind::Int { v.trunc() } else { v };
                if let Some((min, max)) = a.range.filter(|(min, max)| v < *min || v > *max) {
                    let (min, max) = (format_number(min), format_number(max));
                    return Err(format!("{name}: {} must be between {min} and {max}", a.name));
                }
                out.push(Value::Num(v));
            }
            Kind::Word(pattern) => {
                let lower = w.to_lowercase();
                if !pattern.takes(&lower) {
                    let what = if matches!(pattern, Pattern::OneOf(_)) { "unknown" } else { "invalid" };
                    return Err(format!("{name}: {what} {} \"{w}\"", a.name));
                }
                out.push(Value::Word(lower));
            }
            Kind::Text => {
                if length(w) > ARG_MAX || !printable(w) {
                    return Err(format!("{name}: invalid {}", a.name));
                }
                out.push(Value::Word(w.clone()));
            }
        }
    }
    Ok(out)
}

/// A value the server takes for a variable, within its limits.
pub fn check_value(spec: &CvarSpec, word: &str) -> Option<String> {
    if length(word) > ARG_MAX || !printable(word) {
        return None;
    }
    if let CvarKind::String(values) = spec.kind {
        let w = word.to_lowercase();
        return values.contains(&w.as_str()).then_some(w);
    }
    if !is_numeric(word) {
        return None;
    }
    let mut v = atof(word);
    if let Some((min, max)) = spec.range {
        v = v.clamp(min, max);
    }
    Some(match spec.kind {
        CvarKind::Bool => if v != 0.0 { "1" } else { "0" }.into(),
        CvarKind::Int => format_number(v.trunc()),
        _ => format_number_exact((v * 1e4).round() / 1e4),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct BotAdd {
    pub count: usize,
    pub class: Option<&'static str>,
    /// `red`, `blue` or `auto`.
    pub team: &'static str,
    pub difficulty: Option<usize>,
    pub name: Option<String>,
    pub quota: bool,
}

/// `tf_bot_add`'s arguments in any order: count, class, team, difficulty, name, `noquota`.
pub fn parse_bot_add(words: &[String], most: usize) -> Result<BotAdd, String> {
    let mut r = BotAdd { count: 1, class: None, team: "auto", difficulty: None, name: None, quota: true };
    for raw in words {
        let lower = raw.to_lowercase();
        let w = if lower == "heavyweapons" { "heavy" } else { &lower };
        if let Some(class) = CLASS_WORDS.iter().find(|c| **c == w) {
            r.class = Some(class);
        } else if let Some(team) = ["red", "blue", "auto"].iter().find(|t| **t == w) {
            r.team = team;
        } else if w == "noquota" {
            r.quota = false;
        } else if let Some(d) = DIFFICULTY_WORDS.iter().position(|d| *d == w) {
            r.difficulty = Some(d);
        } else if is_numeric(w) && atof(w) > 0.0 {
            r.count = (atof(w).trunc() as usize).clamp(1, most.max(1));
            r.name = None;
        } else if r.count == 1 && length(raw) <= 32 && printable(raw) && !raw.trim().is_empty() {
            r.name = Some(raw.trim().to_owned());
        } else {
            return Err(format!("tf_bot_add: invalid argument '{raw}'"));
        }
    }
    Ok(r)
}
