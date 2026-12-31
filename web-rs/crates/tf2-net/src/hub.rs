//! The connection to the games hub, apart from the socket: what is said while it is gone, what of the hub's answers is
//! taken, and how far away it is. Matches run in browsers, so the hub has only the list of rooms, a host's door, and
//! the signals of [`crate::host`] and [`crate::join`].

use std::collections::VecDeque;

use serde_json::Value;
use source_sim::net::lobby::RoomAdmin;

use crate::json::{self, int, maybe, object, one_of, short, text, whole};
use crate::signal::{Emit, event};
use crate::words::{MAX_PLAYERS, NAME_MAX, ROOM_GAMES, ROOM_MODES, ROOM_NAME_MAX, words};

/// What is kept while there is no connection. The oldest go first.
const KEPT_MAX: usize = 32;
/// Relayed packets that may be lost are dropped while more frames than this wait to be written.
const RELAY_BACKLOG: usize = 16;
/// Rooms in one page of the list.
const PAGE_MAX: usize = 100;
const PINGS_MAX: usize = 16;

const ROOMS: &str = "tf2:rooms";
const PONG: &str = "tf2:pong";
const DETAILS: &str = "tf2:room:details";

words!(RoomState {
    Loading = "loading",
    Running = "running",
});

/// The round as the list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundInfo {
    pub state: String,
    pub time_left: Option<f64>,
}

/// One room of the list. It is always in a player's browser.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomEntry {
    pub code: String,
    pub name: String,
    pub game: &'static str,
    pub map: String,
    pub mode: &'static str,
    /// People, without the bots.
    pub players: i32,
    pub bots: i32,
    pub max_players: i32,
    pub state: RoomState,
    /// The host's account name.
    pub host: Option<String>,
    pub locked: bool,
    pub passworded: bool,
    /// RED, BLU.
    pub scores: Option<[i32; 2]>,
    pub round: Option<RoundInfo>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rooms {
    pub rooms: Vec<RoomEntry>,
    /// All there are, not only on this page.
    pub total: f64,
    pub offset: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RosterRow {
    pub name: String,
    pub team: i32,
    pub class: i32,
    pub score: f64,
    pub bot: bool,
}

/// What the hub said that is for a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Rooms(Rooms),
    /// A room and who is in it, or nothing when the hub has no such room.
    Details {
        code: String,
        room: Option<(RoomEntry, Vec<RosterRow>)>,
    },
    /// What was refused, and which event it was.
    Error {
        code: String,
        event: Option<String>,
    },
    /// The round trip to the hub, or `None` when it did not answer.
    Trip(Option<f64>),
}

fn flag(of: &Value, name: &str) -> Option<bool> {
    maybe(of, name, Value::as_bool).map(|v| v == Some(true))
}

fn round(value: &Value) -> Option<Option<RoundInfo>> {
    if value.is_null() {
        return Some(None);
    }
    let time_left = match value.get("timeLeft")? {
        Value::Null => None,
        left => Some(left.as_f64()?),
    };
    Some(Some(RoundInfo { state: text(value, "state", 32)?.into(), time_left }))
}

impl RoomEntry {
    fn read(of: &Value) -> Option<Self> {
        let most = MAX_PLAYERS as i32;
        let scores = |v: &Value| {
            let [red, blu] = v.as_array()?.as_slice() else { return None };
            let one = |v| whole(v, 0.0, 10_000.0).map(|n| n as i32);
            Some([one(red)?, one(blu)?])
        };
        Some(Self {
            code: json::code(of)?,
            name: text(of, "name", ROOM_NAME_MAX * 2)?.into(),
            game: maybe(of, "game", |v| one_of(v, &ROOM_GAMES))?.unwrap_or("tf2"),
            map: text(of, "map", 64)?.into(),
            mode: one_of(of.get("mode")?, &ROOM_MODES)?,
            players: int(of, "players", 0, most)?,
            bots: int(of, "bots", 0, most)?,
            max_players: int(of, "maxPlayers", 0, most)?,
            state: RoomState::read(of.get("state")?)?,
            host: maybe(of, "host", |v| short(v, NAME_MAX).map(str::to_owned))?,
            locked: flag(of, "locked")?,
            passworded: flag(of, "passworded")?,
            scores: maybe(of, "teamScores", scores)?,
            round: maybe(of, "round", round)?.flatten(),
        })
    }
}

impl RosterRow {
    fn read(of: &Value) -> Option<Self> {
        Some(Self {
            name: text(of, "name", NAME_MAX)?.into(),
            team: int(of, "team", 0, 3)?,
            class: int(of, "cls", 0, 9)?,
            score: whole(of.get("score")?, -1e6, 1e6)?,
            bot: json::flag(of, "bot")?,
        })
    }
}

/// A page of the list. A room that is not what a room is does not take the others with it.
fn rooms(of: &Value) -> Option<Rooms> {
    // An older hub answers with the rooms alone.
    let all = of.as_array().or_else(|| of.get("rooms")?.as_array())?;
    let count = |name: &str| whole(of.get(name)?, 0.0, f64::INFINITY);
    Some(Rooms {
        rooms: all.iter().take(PAGE_MAX).filter_map(RoomEntry::read).collect(),
        total: if of.is_array() { all.len() as f64 } else { count("total").unwrap_or(all.len() as f64) },
        offset: count("offset").unwrap_or(0.0),
    })
}

fn details(of: &Value) -> Option<Say> {
    let code = text(of, "code", 16)?.to_owned();
    let room = of.get("room").filter(|room| !room.is_null()).and_then(|room| {
        let roster = room.get("roster")?.as_array()?;
        Some((RoomEntry::read(room)?, roster.iter().take(MAX_PLAYERS).filter_map(RosterRow::read).collect()))
    });
    Some(Say::Details { code, room })
}

#[derive(Debug, Default)]
pub struct Hub {
    connected: bool,
    signed_in: bool,
    kept: VecDeque<Emit>,
    /// When each ping left, and when to stop waiting for it.
    pings: Vec<(f64, f64)>,
}

impl Hub {
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// The socket is open. What waited goes out now, and only then does anybody ask for a room again.
    pub fn connected(&mut self, signed_in: bool) -> Vec<Emit> {
        self.connected = true;
        self.signed_in = signed_in;
        self.kept.drain(..).collect()
    }

    pub fn lost(&mut self) {
        self.connected = false;
    }

    /// Whether somebody who has signed in since should connect anew: the account goes with the first message of a
    /// connection. One that had an account stays, since a new one would lose its place in a room.
    pub fn should_reconnect(&self) -> bool {
        self.connected && !self.signed_in
    }

    /// The event, if it goes out now. One that is kept goes when there is a connection, any other is lost without one.
    pub fn emit(&mut self, emit: Emit) -> Option<Emit> {
        if self.connected {
            return Some(emit);
        }
        if emit.kept {
            if self.kept.len() >= KEPT_MAX {
                self.kept.pop_front();
            }
            self.kept.push_back(emit);
        }
        None
    }

    /// Whether a relayed packet goes out, with so many frames waiting in the socket. After a new connection the hub no
    /// longer knows whom to relay it to, so none is kept.
    pub fn may_relay(&self, reliable: bool, frames_waiting: usize) -> bool {
        self.connected && (reliable || frames_waiting <= RELAY_BACKLOG)
    }

    /// Asks how far away the hub is. The answer is a [`Say::Trip`]; there is none to wait for without a connection.
    pub fn ping(&mut self, now: f64, wait_ms: f64) -> Option<Emit> {
        if !self.connected || self.pings.len() >= PINGS_MAX {
            return None;
        }
        self.pings.push((now, now + wait_ms));
        Some(Emit::now("tf2:ping", object().number("t", now).done()))
    }

    pub fn wake_at(&self) -> Option<f64> {
        self.pings.iter().map(|(_, until)| *until).min_by(f64::total_cmp)
    }

    pub fn wake(&mut self, now: f64) -> Vec<Say> {
        let before = self.pings.len();
        self.pings.retain(|(_, until)| *until > now);
        vec![Say::Trip(None); before - self.pings.len()]
    }

    pub fn on_hub(&mut self, name: &str, data: &Value, now: f64) -> Option<Say> {
        match name {
            ROOMS => rooms(data).map(Say::Rooms),
            DETAILS => details(data),
            event::ERROR => Some(Say::Error {
                code: text(data, "code", 64)?.to_owned(),
                event: maybe(data, "event", |v| short(v, 64).map(str::to_owned))?,
            }),
            PONG => {
                let sent = json::number(data, "t")?;
                let at = self.pings.iter().position(|(at, _)| *at == sent)?;
                self.pings.remove(at);
                Some(Say::Trip(Some(now - sent)))
            }
            _ => None,
        }
    }
}

/// Asks for a page of a game's rooms.
pub fn list_rooms(offset: u32, game: &str) -> Emit {
    let of = object().number("offset", offset);
    Emit::now("tf2:rooms:list", of.when((game != "tf2").then_some(game), |of, game| of.text("game", game)).done())
}

pub fn room_details(code: &str) -> Emit {
    Emit::now(DETAILS, object().text("code", code).done())
}

/// A host's door: who comes in, and with what password.
pub fn room_admin(ask: &RoomAdmin) -> Emit {
    let of = match ask {
        RoomAdmin::Lock { locked } => object().text("action", "lock").flag("locked", *locked),
        RoomAdmin::Password { password } => object().text("action", "password").text("password", password),
    };
    Emit::kept("tf2:room:admin", of.done())
}
