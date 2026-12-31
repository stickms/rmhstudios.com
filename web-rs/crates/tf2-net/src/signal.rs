//! What the games hub says and hears about hosted rooms. The hub carries no game for them: it lists rooms, vouches for
//! accounts, passes offers and candidates between a host and one member, and relays for a member that has no path of its
//! own. What it passes on is checked here again, since it comes from a stranger.

use serde_json::Value;

use crate::control::Summary;
use crate::json::{self, code, flag, int, list, made_up, maybe, object, one_of, short, text, whole};
use crate::words::{
    MAX_PLAYERS, MIN_PLAYERS, NAME_MAX, PEER_MAX_PLAYERS, ROOM_GAMES, ROOM_MODES, ROOM_NAME_MAX, USER_ID_MAX, words,
};

const PEER_ID: usize = 12;
const TOKEN: usize = 24;
const SDP_MAX: usize = 16_384;
const CANDIDATE_MAX: usize = 512;

/// The names of the events, the same for asking and answering where the hub has it so.
pub mod event {
    pub const HOST: &str = "tf2:p2p:host";
    pub const UPDATE: &str = "tf2:p2p:update";
    pub const CLOSE: &str = "tf2:p2p:close";
    pub const JOIN: &str = "tf2:p2p:join";
    pub const LEAVE: &str = "tf2:p2p:leave";
    pub const ADMIT: &str = "tf2:p2p:admit";
    pub const KICK: &str = "tf2:p2p:kick";
    pub const SIGNAL: &str = "tf2:p2p:signal";
    pub const RELAY_START: &str = "tf2:p2p:relay:start";
    pub const RELAY: &str = "tf2:p2p:relay";
    pub const SUCCESSOR: &str = "tf2:p2p:successor";

    pub const HOSTED: &str = "tf2:p2p:hosted";
    pub const JOIN_REQUEST: &str = "tf2:p2p:join-request";
    pub const ADMITTED: &str = "tf2:p2p:admitted";
    pub const PEER_LEFT: &str = "tf2:p2p:peer-left";
    pub const RELAY_READY: &str = "tf2:p2p:relay:ready";
    pub const CLOSED: &str = "tf2:p2p:closed";
    pub const PROMOTED: &str = "tf2:p2p:promoted";
    pub const MIGRATING: &str = "tf2:p2p:migrating";
    pub const ERROR: &str = "tf2:error";
}

/// An event for the hub. One that is `kept` still means something a few seconds later: it waits for the connection.
#[derive(Clone, Debug, PartialEq)]
pub struct Emit {
    pub event: &'static str,
    pub data: String,
    pub kept: bool,
}

impl Emit {
    pub fn kept(event: &'static str, data: String) -> Self {
        Self { event, data, kept: true }
    }
    pub fn now(event: &'static str, data: String) -> Self {
        Self { event, data, kept: false }
    }
}

// ── ICE ─────────────────────────────────────────────────────────────────────────────────────────────────────────────

/// A STUN or TURN server. A TURN server's credential is the hub's, made for this account and short-lived: none is ever
/// in the bundle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IceServer {
    pub urls: Vec<String>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

const MOST_SERVERS: usize = 8;

fn ice_url(value: &Value) -> Option<String> {
    let url = value.as_str()?;
    let (scheme, rest) = url.split_once(':')?;
    // Script's `\s`.
    let blank = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    let known = matches!(scheme, "stun" | "stuns" | "turn" | "turns");
    (known && (1..=250).contains(&json::units(rest)) && !rest.contains(blank)).then(|| url.to_owned())
}

fn ice_server(of: &Value) -> Option<IceServer> {
    let urls = match of.get("urls")? {
        Value::Array(all) if (1..=8).contains(&all.len()) => all.iter().map(ice_url).collect::<Option<_>>()?,
        one => vec![ice_url(one)?],
    };
    let word = |name| maybe(of, name, |v| short(v, 256).map(str::to_owned));
    Some(IceServer { urls, username: word("username")?, credential: word("credential")? })
}

pub fn ice_servers(value: &Value) -> Option<Vec<IceServer>> {
    value.as_array().filter(|all| all.len() <= MOST_SERVERS)?.iter().map(ice_server).collect()
}

/// Whether there is a TURN server to try.
pub fn has_turn(servers: &[IceServer]) -> bool {
    servers.iter().flat_map(|s| &s.urls).any(|url| url.starts_with("turn:") || url.starts_with("turns:"))
}

/// The hub's servers when it has any, else the page's own: the two public STUN servers unless it says otherwise. A STUN
/// server sees the player's address and nothing else.
pub fn servers_to_use(hub: Option<&Vec<IceServer>>, own: Option<&Vec<IceServer>>) -> Vec<IceServer> {
    let public = || {
        let urls = ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"];
        vec![IceServer { urls: urls.map(str::to_owned).into(), ..Default::default() }]
    };
    hub.filter(|all| !all.is_empty()).or(own).cloned().unwrap_or_else(public)
}

// ── Offers and candidates ───────────────────────────────────────────────────────────────────────────────────────────

words!(Description {
    Offer = "offer",
    Answer = "answer",
});

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidate {
    pub candidate: String,
    /// The inner `None` is a null that was sent.
    pub sdp_mid: Option<Option<String>>,
    pub sdp_line: Option<Option<i32>>,
    pub username_fragment: Option<Option<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Signal {
    Description(Description, String),
    /// `None` when there are no more of them.
    Candidate(Option<Candidate>),
}

fn nullable<T>(of: &Value, name: &str, read: impl FnOnce(&Value) -> Option<T>) -> Option<Option<Option<T>>> {
    maybe(of, name, |v| if v.is_null() { Some(None) } else { read(v).map(Some) })
}

impl Signal {
    fn read(of: &Value) -> Option<Signal> {
        let all = of.as_object()?;
        match (all.get("description"), all.get("candidate")) {
            (Some(of), None) => {
                let sdp = text(of, "sdp", SDP_MAX).filter(|sdp| !sdp.is_empty())?;
                Some(Signal::Description(Description::read(of.get("type")?)?, sdp.to_owned()))
            }
            (None, Some(Value::Null)) => Some(Signal::Candidate(None)),
            (None, Some(of)) => {
                let word = |name, most| nullable(of, name, |v| short(v, most).map(str::to_owned));
                Some(Signal::Candidate(Some(Candidate {
                    candidate: text(of, "candidate", CANDIDATE_MAX)?.to_owned(),
                    sdp_mid: word("sdpMid", 32)?,
                    sdp_line: nullable(of, "sdpMLineIndex", |v| whole(v, 0.0, 16.0).map(|n| n as i32))?,
                    username_fragment: word("usernameFragment", 64)?,
                })))
            }
            _ => None,
        }
    }

    /// As the hub passes it on. A host names the member it is for.
    pub fn emit(&self, to: Option<&str>) -> Emit {
        let of = match self {
            Signal::Description(kind, sdp) => {
                object().raw("description", &object().text("type", kind.word()).text("sdp", sdp).done())
            }
            Signal::Candidate(None) => object().raw("candidate", "null"),
            Signal::Candidate(Some(c)) => {
                let word = |name: &'static str| {
                    move |of: json::Object, v: &Option<String>| match v {
                        Some(v) => of.text(name, v),
                        None => of.raw(name, "null"),
                    }
                };
                let c = object()
                    .text("candidate", &c.candidate)
                    .when(c.sdp_mid.as_ref(), word("sdpMid"))
                    .when(c.sdp_line, |of, line| match line {
                        Some(line) => of.number("sdpMLineIndex", line),
                        None => of.raw("sdpMLineIndex", "null"),
                    })
                    .when(c.username_fragment.as_ref(), word("usernameFragment"));
                object().raw("candidate", &c.done())
            }
        };
        Emit::kept(event::SIGNAL, of.when(to, |of, to| of.text("to", to)).done())
    }
}

/// A signal that came through the hub, from `host` or a member's id.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalIn {
    pub code: String,
    pub from: String,
    pub signal: Signal,
}

fn peer_id(of: &Value) -> Option<String> {
    made_up(of.get("peerId")?, PEER_ID)
}

fn words_of(of: &Value, name: &str, most: usize) -> Option<String> {
    text(of, name, most).map(str::to_owned)
}

fn user_id(of: &Value, name: &str) -> Option<String> {
    words_of(of, name, USER_ID_MAX).filter(|id| !id.is_empty())
}

impl SignalIn {
    pub fn read(of: &Value) -> Option<Self> {
        let from = of.get("from")?;
        let from = if from == "host" { "host".to_owned() } else { made_up(from, PEER_ID)? };
        Some(Self { code: code(of)?, from, signal: Signal::read(of)? })
    }
}

// ── The host's side ─────────────────────────────────────────────────────────────────────────────────────────────────

/// The room to be announced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub game: Option<&'static str>,
    pub map: String,
    pub mode: Option<String>,
    pub max_players: i32,
    pub bot_count: i32,
    pub bot_difficulty: String,
    pub name: String,
    pub private: Option<bool>,
    pub instant_respawn: Option<bool>,
}

impl Room {
    /// `resume` is the code and the token of a room that this host had before its connection to the hub dropped.
    pub fn emit(&self, resume: Option<(&str, &str)>) -> Emit {
        let of = object()
            .when(self.game, |of, game| of.text("game", game))
            .text("map", &self.map)
            .when(self.mode.as_ref(), |of, mode| of.text("mode", mode))
            .number("maxPlayers", self.max_players)
            .number("botCount", self.bot_count)
            .text("botDifficulty", &self.bot_difficulty)
            .text("name", &self.name)
            .when(self.private, |of, private| of.flag("private", private))
            .when(self.instant_respawn, |of, instant| of.flag("instantRespawn", instant))
            .when(resume, |of, (code, token)| {
                of.raw("resume", &object().text("code", code).text("token", token).done())
            });
        Emit::kept(event::HOST, of.done())
    }
}

/// The room is announced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hosted {
    pub code: String,
    /// Gets the room back after the connection to the hub dropped. It is for nobody else.
    pub token: String,
    pub host_name: String,
    pub host_user_id: String,
    pub resumed: bool,
    pub ice: Option<Vec<IceServer>>,
}

impl Hosted {
    pub fn read(of: &Value) -> Option<Self> {
        let relay = of.get("relay")?;
        whole(relay.get("maxPeers")?, 0.0, f64::INFINITY)?;
        whole(relay.get("bytesPerSec")?, 0.0, f64::INFINITY)?;
        Some(Self {
            code: code(of)?,
            token: made_up(of.get("token")?, TOKEN)?,
            host_name: words_of(of, "hostName", NAME_MAX)?,
            host_user_id: user_id(of, "hostUserId")?,
            resumed: flag(of, "resumed")?,
            ice: maybe(of, "ice", ice_servers)?,
        })
    }
}

/// Somebody asks to join. The account is the hub's word, never the member's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JoinRequest {
    pub code: String,
    pub peer_id: String,
    pub user_id: String,
    pub name: String,
    pub spectate: bool,
    /// Whether this browser may take the match over.
    pub can_host: bool,
}

impl JoinRequest {
    pub fn read(of: &Value) -> Option<Self> {
        Some(Self {
            code: code(of)?,
            peer_id: peer_id(of)?,
            user_id: user_id(of, "userId")?,
            name: words_of(of, "name", NAME_MAX)?,
            spectate: maybe(of, "spectate", Value::as_bool)? == Some(true),
            can_host: maybe(of, "canHost", Value::as_bool)? != Some(false),
        })
    }
}

words!(
    /// Why a host turns somebody away.
    Refusal {
        Full = "full",
        Kicked = "kicked",
        Refused = "refused",
    }
);

pub fn admit(peer_id: &str, refused: Option<Refusal>) -> Emit {
    let of = object().text("peerId", peer_id).flag("accept", refused.is_none());
    Emit::kept(event::ADMIT, of.when(refused, |of, why| of.text("reason", why.word())).done())
}

pub fn kick(peer_id: &str) -> Emit {
    Emit::kept(event::KICK, object().text("peerId", peer_id).done())
}

pub fn successor(peer_id: Option<&str>) -> Emit {
    let of = match peer_id {
        Some(id) => object().text("peerId", id),
        None => object().raw("peerId", "null"),
    };
    Emit::kept(event::SUCCESSOR, of.done())
}

/// `migrate`: the named successor goes on with the match.
pub fn close(migrate: bool) -> Emit {
    Emit::now(event::CLOSE, object().when(migrate.then_some(true), |of, yes| of.flag("migrate", yes)).done())
}

/// A member asks for itself, a host for the member it names.
pub fn relay_start(peer_id: Option<&str>) -> Emit {
    Emit::kept(event::RELAY_START, object().when(peer_id, |of, id| of.text("peerId", id)).done())
}

/// The match's digest for the server browser, within what the hub takes.
pub fn update(map: &str, summary: &Summary) -> Emit {
    let players = summary.players.iter().take(MAX_PLAYERS).map(|p| {
        object()
            .text("name", json::cut(&p.name, NAME_MAX))
            .number("team", p.team.clamp(0, 3))
            .number("cls", p.class.clamp(0, 9))
            .number("score", source_formats::math::js::round(p.score).clamp(-1e6, 1e6))
            .flag("bot", p.bot)
            .done()
    });
    let scores = summary.scores.map(|n| json::digits(f64::from(source_formats::math::js::to_int32(n)).clamp(0.0, 1e4)));
    let of = object()
        .text("state", "running")
        .text("map", map)
        .raw("players", &list(players))
        .raw("teamScores", &list(scores));
    let of = match &summary.round {
        None => of.raw("round", "null"),
        Some(round) => {
            let of_round = object().text("state", json::cut(&round.state, 32));
            let of_round = match round.time_left {
                Some(left) => of_round.number("timeLeft", left.clamp(0.0, 86_400.0)),
                None => of_round.raw("timeLeft", "null"),
            };
            of.raw("round", &of_round.done())
        }
    };
    Emit::now(event::UPDATE, of.done())
}

// ── The member's side ───────────────────────────────────────────────────────────────────────────────────────────────

pub struct Join<'a> {
    pub code: &'a str,
    pub spectate: bool,
    pub can_host: bool,
    pub password: Option<&'a str>,
}

impl Join<'_> {
    pub fn emit(&self) -> Emit {
        let of = object()
            .when(self.spectate.then_some(true), |of, yes| of.flag("spectate", yes))
            .flag("canHost", self.can_host)
            .when(self.password.filter(|p| !p.is_empty()), |of, password| of.text("password", password))
            .text("code", &self.code.trim().to_uppercase());
        Emit::kept(event::JOIN, of.done())
    }
}

pub fn leave() -> Emit {
    Emit::now(event::LEAVE, object().done())
}

/// The host lets us in. Its offer follows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Admitted {
    pub code: String,
    pub peer_id: String,
    pub host: String,
    /// None is TF2.
    pub game: Option<&'static str>,
    pub map: String,
    pub mode: &'static str,
    pub name: String,
    pub max_players: i32,
    pub ice: Option<Vec<IceServer>>,
}

impl Admitted {
    pub fn read(of: &Value) -> Option<Self> {
        Some(Self {
            code: code(of)?,
            peer_id: peer_id(of)?,
            host: words_of(of, "host", NAME_MAX)?,
            game: maybe(of, "game", |v| one_of(v, &ROOM_GAMES))?,
            map: words_of(of, "map", 64)?,
            mode: one_of(of.get("mode")?, &ROOM_MODES)?,
            name: words_of(of, "name", ROOM_NAME_MAX * 2)?,
            max_players: int(of, "maxPlayers", MIN_PLAYERS, MAX_PLAYERS as i32)?,
            ice: maybe(of, "ice", ice_servers)?,
        })
    }
}

/// The hub carries a member's packets from now on, under this slot.
#[derive(Clone, Debug, PartialEq)]
pub struct RelayReady {
    pub code: String,
    pub peer_id: String,
    pub slot: u8,
}

impl RelayReady {
    pub fn read(of: &Value) -> Option<Self> {
        Some(Self { code: code(of)?, peer_id: peer_id(of)?, slot: int(of, "slot", 1, 127)? as u8 })
    }
}

/// `tf2:p2p:peer-left`.
pub fn peer_left(of: &Value) -> Option<String> {
    peer_id(of)
}

/// The match is ours now: the host before left.
#[derive(Clone, Debug, PartialEq)]
pub struct Promoted {
    pub hosted: Hosted,
    pub previous_host: String,
}

impl Promoted {
    pub fn read(of: &Value) -> Option<Self> {
        Some(Self {
            hosted: Hosted::read(of.get("hosted")?)?,
            previous_host: words_of(of, "previousHost", NAME_MAX)?,
        })
    }
}

/// The match moves to somebody else's browser: the code, and the new host's name.
pub fn migrating(of: &Value) -> Option<(String, String)> {
    Some((code(of)?, words_of(of, "host", NAME_MAX)?))
}

words!(
    /// Why the hub says a room is over for a member.
    RoomEnd {
        HostLeft = "host-left",
        HostClosed = "host-closed",
        Kicked = "kicked",
        Refused = "refused",
        Full = "full",
        /// The relay could not keep up with what the host sent.
        RelayOverflow = "relay-overflow",
    }
);

pub fn closed(of: &Value) -> Option<(String, RoomEnd)> {
    Some((code(of)?, RoomEnd::read(of.get("reason")?)?))
}

/// The most members a host can have.
pub const MAX_MEMBERS: usize = PEER_MAX_PLAYERS - 1;
