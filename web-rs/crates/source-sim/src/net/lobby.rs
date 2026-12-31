//! `net/lobby-schema.ts`: what the hub's browser and door, and a peer-to-peer host, accept from a client.
//! Each answers `None` for what zod refuses; keys that are not named are dropped. `tf2:loadout`'s
//! payload is checked by the loadout catalog, which is not here: refuse it until it is.

use serde_json::{Map, Value};

pub const ROOM_PASSWORD_MAX_LENGTH: usize = 32;
pub const CHAT_MAX_LENGTH: usize = 127;
pub const EXTRA_COMMAND_MAX_ARGS: usize = 8;
pub const TEAM_CHOICES: [&str; 4] = ["red", "blue", "spectator", "auto"];
pub const CLASS_CHOICES: [&str; 10] =
    ["scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer", "random"];

/// Lengths are JavaScript's, in UTF-16 units.
fn length(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A whole number in a range.
fn int(v: &Value, min: f64, max: f64) -> Option<i64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && n >= min && n <= max).then_some(n as i64)
}

fn one_of<'a>(v: Option<&'a Value>, list: &[&str]) -> Option<&'a str> {
    v?.as_str().filter(|s| list.contains(s))
}

/// A six-letter code of the hub's alphabet.
pub fn is_room_code(code: &str) -> bool {
    code.len() == 6 && code.bytes().all(|c| matches!(c, b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'2'..=b'9'))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListRooms {
    pub offset: Option<i64>,
    pub game: Option<String>,
}

/// Anything else, or nothing, lists the first page.
pub fn list_rooms(v: &Value) -> ListRooms {
    let parse = || {
        let o = v.as_object()?;
        let offset = match o.get("offset") {
            None => None,
            Some(n) => Some(int(n, 0.0, 100_000.0)?),
        };
        let game = match o.get("game") {
            None => None,
            game => Some(one_of(game, &["tf2", "csgo"])?.to_owned()),
        };
        Some(ListRooms { offset, game })
    };
    parse().unwrap_or_default()
}

/// `tf2:room:details`: the code.
pub fn room_details(v: &Value) -> Option<&str> {
    v.get("code")?.as_str().filter(|c| is_room_code(c))
}

#[derive(Clone, Debug, PartialEq)]
pub enum RoomAdmin {
    Lock {
        locked: bool,
    },
    /// '' clears it.
    Password {
        password: String,
    },
}

/// `tf2:room:admin`.
pub fn room_admin(v: &Value) -> Option<RoomAdmin> {
    match v.get("action")?.as_str()? {
        "lock" => Some(RoomAdmin::Lock { locked: v.get("locked")?.as_bool()? }),
        "password" => {
            let p = v.get("password")?.as_str()?;
            let printable = !p.chars().any(|c| c < ' ' || c == '\u{7f}');
            (length(p) <= ROOM_PASSWORD_MAX_LENGTH && printable).then(|| RoomAdmin::Password { password: p.into() })
        }
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    pub text: String,
    pub team_only: Option<bool>,
}

pub fn chat(v: &Value) -> Option<Chat> {
    let o = v.as_object()?;
    let text = o.get("text")?.as_str()?;
    let team_only = match o.get("teamOnly") {
        None => None,
        Some(b) => Some(b.as_bool()?),
    };
    (1..=CHAT_MAX_LENGTH * 2).contains(&length(text)).then(|| Chat { text: text.into(), team_only })
}

pub fn team(v: &Value) -> Option<&str> {
    one_of(v.get("team"), &TEAM_CHOICES)
}

pub fn class(v: &Value) -> Option<&str> {
    one_of(v.get("cls"), &CLASS_CHOICES)
}

/// A voice menu line: (menu, item).
pub fn voice(v: &Value) -> Option<(i64, i64)> {
    let o: &Map<String, Value> = v.as_object()?;
    Some((int(o.get("menu")?, 0.0, 2.0)?, int(o.get("item")?, 0.0, 7.0)?))
}

pub fn ping(v: &Value) -> Option<f64> {
    v.get("t")?.as_f64().filter(|t| t.is_finite())
}

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Num(f64),
    Str(String),
    Bool(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtraCommand {
    pub command: String,
    pub args: Vec<Arg>,
}

/// A game command: a verb and console-style arguments.
pub fn extra_command(v: &Value) -> Option<ExtraCommand> {
    let command = v.get("command")?.as_str()?;
    let mut bytes = command.bytes();
    let named = bytes.next().is_some_and(|c| c.is_ascii_lowercase())
        && command.len() <= 32
        && bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
    let args = v.get("args")?.as_array()?;
    if !named || args.len() > EXTRA_COMMAND_MAX_ARGS {
        return None;
    }
    let args = args
        .iter()
        .map(|a| match a {
            Value::Number(n) => n.as_f64().filter(|n| n.is_finite()).map(Arg::Num),
            Value::String(s) if length(s) <= 64 => Some(Arg::Str(s.clone())),
            Value::Bool(b) => Some(Arg::Bool(*b)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(ExtraCommand { command: command.into(), args })
}
