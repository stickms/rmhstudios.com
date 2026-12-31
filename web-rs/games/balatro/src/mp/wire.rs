//! The P2P wire catalogue (`mp/wire.ts`). A control frame is an envelope as JSON; framing is the transport's. Decoding
//! and its checks are in [`super::wire_codec`].

use serde::{Deserialize, Serialize};

use super::types::*;
use super::value::{Record, Value, to_value};

pub use super::wire_codec::{DecodeError, decode_envelope, make_envelope, validate_envelope};
pub use crate::net::limits::MP_PROTOCOL_VERSION as WIRE_PROTOCOL;

pub mod limits {
    /// Above this a control frame is fragmented.
    pub const FRAGMENT_BYTES: usize = 16 * 1024;
    /// The largest reassembled control message.
    pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;
    pub const CHAT_MAX_CHARS: usize = 500;
    pub const LOG_BATCH_MAX: usize = 50;
    pub const DECK_RES_MAX_CHARS: usize = 8 * 1024;
}

/* ─── Data per kind ──────────────────────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub avatar_joker: String,
    pub blind_col: u32,
    pub lang: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub packs: Option<Vec<OptionalPack>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejoinRef {
    pub run_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub content_hash: String,
    pub protocol: u64,
    pub info: PlayerInfo,
    pub rejoin: Option<RejoinRef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Welcome {
    pub you: Id,
    pub lobby: LobbyState,
    #[serde(rename = "match")]
    pub started: Option<StartedMatch>,
    pub checkpoint: Option<RefCheckpoint>,
    pub lives: Record<u64>,
    pub tail: Record<Vec<HandResult>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logs: Option<Vec<ReplayBatch>>,
    /// A crash rejoin: where the rejoiner's replay recorder continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_next: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LobbyMsg {
    pub version: u64,
    pub state: LobbyState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    pub ready: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetTeam {
    pub team: Team,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetupMsg {
    pub step: SetupView,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteCast {
    pub step_id: String,
    pub option: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftChoose {
    pub step_id: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reseed {
    pub run_id: String,
    pub seed: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    pub text: String,
    /// Only ever true, and only from the host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub e: GameEvent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    pub o: RefMsg,
    pub hs: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointMsg {
    pub run_id: String,
    pub version: u64,
    pub blob: RefCheckpoint,
    pub lobby: LobbyState,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NemesisInfo {
    pub score: ScoreStr,
    pub hands_left: u64,
    pub skips: u64,
    pub lives: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub loc: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerOp {
    Start,
    Pause,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub op: TimerOp,
    pub time: f64,
    #[serde(rename = "isPvP")]
    pub is_pvp: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncKind {
    Sync,
    Phantom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sync {
    pub obj: String,
    pub kind: SyncKind,
    pub data: Record<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OppCtxData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_spent_in_shop: Option<f64>,
    /// Only ever true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_selling_card: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OppCtx {
    pub ctx: OppCtxData,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrapPlant {
    pub card: SafeCard,
    pub owner: Id,
    pub uid: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeldCard {
    pub uid: String,
    pub key: String,
    pub owner: Id,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrapHeld {
    pub cards: Vec<HeldCard>,
    pub fired: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrapFired {
    pub owner: Id,
    pub key: String,
    pub uid: String,
    pub payload: Record<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeckRes {
    /// `suit-rank-enh-edition-seal;…`
    pub cards: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StatsRes {
    pub reroll_count: u64,
    pub reroll_cost_total: f64,
    pub vouchers: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Log {
    pub run_id: String,
    pub batch: Vec<ReplayEvent>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceStatus {
    Away,
    Back,
    CatchingUp,
    CaughtUp,
    Left,
    Forfeited,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub id: Id,
    pub status: PresenceStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grace_ms_left: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visibility {
    pub hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostChangedFrom {
    Migration,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostChangedMsg {
    pub host_id: Id,
    pub from: HostChangedFrom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bye {
    pub reason: String,
}

/* ─── Kinds ──────────────────────────────────────────────────────────────── */

/// `k` and `d`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", content = "d", rename_all = "snake_case")]
pub enum WireMsg {
    Hello(Hello),
    Welcome(Box<Welcome>),
    Lobby(Box<LobbyMsg>),
    PlayerInfo(PlayerInfo),
    Ready(Ready),
    SetTeam(SetTeam),
    Kick {},
    Leave {},
    Setup(SetupMsg),
    VoteCast(VoteCast),
    DraftChoose(DraftChoose),
    StartGame(Box<StartedMatch>),
    Reseed(Reseed),
    Chat(Chat),
    Game(Game),
    Outcome(Outcome),
    Checkpoint(Box<CheckpointMsg>),
    NemesisInfo(NemesisInfo),
    Location(Location),
    Timer(Timer),
    Sync(Sync),
    OppCtx(OppCtx),
    TrapPlant(TrapPlant),
    TrapHeld(TrapHeld),
    TrapFired(TrapFired),
    PlayerResult(PlayerResult),
    DeckReq {},
    DeckRes(DeckRes),
    StatsReq {},
    StatsRes(StatsRes),
    Log(Log),
    Presence(Presence),
    Visibility(Visibility),
    HostChanged(HostChangedMsg),
    Bye(Bye),
}

macro_rules! peers {
    (data: $($d:ident),*; empty: $($e:ident),*) => {
        /// The peer-to-peer kinds the bridge's `peer` message carries.
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(tag = "k", content = "d", rename_all = "snake_case")]
        pub enum PeerMsg {
            $($d($d),)*
            $($e {},)*
        }

        impl From<PeerMsg> for WireMsg {
            fn from(msg: PeerMsg) -> WireMsg {
                match msg {
                    $(PeerMsg::$d(d) => WireMsg::$d(d),)*
                    $(PeerMsg::$e {} => WireMsg::$e {},)*
                }
            }
        }

        impl WireMsg {
            pub fn into_peer(self) -> Option<PeerMsg> {
                Some(match self {
                    $(WireMsg::$d(d) => PeerMsg::$d(d),)*
                    $(WireMsg::$e {} => PeerMsg::$e {},)*
                    _ => return None,
                })
            }
        }
    };
}

peers!(data: NemesisInfo, Location, Timer, Sync, OppCtx, TrapPlant, TrapHeld, TrapFired, PlayerResult, DeckRes,
    StatsRes; empty: DeckReq, StatsReq);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    MemberToHost,
    HostToAll,
    HostToTargets,
    HostToAllOrTargets,
    PeerToTargets,
    PeerToAll,
    PeerToTargetsOrAll,
    Any,
}

#[derive(Clone, Copy, Debug)]
pub struct Meta {
    pub kind: &'static str,
    pub dir: Direction,
    pub host_only: bool,
}

/// `WIRE_META`, in its order (the order of [`WireMsg`]'s variants).
pub const WIRE_META: [Meta; 35] = {
    use Direction::*;
    const fn m(kind: &'static str, dir: Direction, host_only: bool) -> Meta {
        Meta { kind, dir, host_only }
    }
    [
        m("hello", MemberToHost, false),
        m("welcome", HostToTargets, true),
        m("lobby", HostToAll, true),
        m("player_info", MemberToHost, false),
        m("ready", MemberToHost, false),
        m("set_team", MemberToHost, false),
        m("kick", MemberToHost, false),
        m("leave", MemberToHost, false),
        m("setup", HostToAll, true),
        m("vote_cast", MemberToHost, false),
        m("draft_choose", MemberToHost, false),
        m("start_game", HostToAll, true),
        m("reseed", HostToAll, true),
        m("chat", PeerToAll, false),
        m("game", MemberToHost, false),
        m("outcome", HostToAllOrTargets, true),
        m("checkpoint", HostToAll, true),
        m("nemesis_info", PeerToAll, false),
        m("location", PeerToAll, false),
        m("timer", PeerToTargets, false),
        m("sync", PeerToTargetsOrAll, false),
        m("opp_ctx", PeerToAll, false),
        m("trap_plant", PeerToTargets, false),
        m("trap_held", PeerToAll, false),
        m("trap_fired", PeerToTargets, false),
        m("player_result", PeerToAll, false),
        m("deck_req", PeerToTargets, false),
        m("deck_res", PeerToTargets, false),
        m("stats_req", PeerToTargets, false),
        m("stats_res", PeerToTargets, false),
        m("log", PeerToAll, false),
        m("presence", HostToAll, true),
        m("visibility", MemberToHost, false),
        m("host_changed", HostToAll, true),
        m("bye", Any, false),
    ]
};

/// Kinds a receiver never accepts from the wire.
pub const LOCAL_ONLY_KINDS: [&str; 1] = ["kick"];

pub const PEER_KINDS: [&str; 13] = [
    "nemesis_info",
    "location",
    "timer",
    "sync",
    "opp_ctx",
    "trap_plant",
    "trap_held",
    "trap_fired",
    "player_result",
    "deck_req",
    "deck_res",
    "stats_req",
    "stats_res",
];

pub fn meta(kind: &str) -> Option<&'static Meta> {
    WIRE_META.iter().find(|m| m.kind == kind)
}

pub fn is_host_only(kind: &str) -> bool {
    meta(kind).is_some_and(|m| m.host_only)
}

pub fn is_local_only(kind: &str) -> bool {
    LOCAL_ONLY_KINDS.contains(&kind)
}

pub fn is_peer_kind(kind: &str) -> bool {
    PEER_KINDS.contains(&kind)
}

impl WireMsg {
    pub fn kind(&self) -> &'static str {
        let at = match self {
            Self::Hello(_) => 0,
            Self::Welcome(_) => 1,
            Self::Lobby(_) => 2,
            Self::PlayerInfo(_) => 3,
            Self::Ready(_) => 4,
            Self::SetTeam(_) => 5,
            Self::Kick {} => 6,
            Self::Leave {} => 7,
            Self::Setup(_) => 8,
            Self::VoteCast(_) => 9,
            Self::DraftChoose(_) => 10,
            Self::StartGame(_) => 11,
            Self::Reseed(_) => 12,
            Self::Chat(_) => 13,
            Self::Game(_) => 14,
            Self::Outcome(_) => 15,
            Self::Checkpoint(_) => 16,
            Self::NemesisInfo(_) => 17,
            Self::Location(_) => 18,
            Self::Timer(_) => 19,
            Self::Sync(_) => 20,
            Self::OppCtx(_) => 21,
            Self::TrapPlant(_) => 22,
            Self::TrapHeld(_) => 23,
            Self::TrapFired(_) => 24,
            Self::PlayerResult(_) => 25,
            Self::DeckReq {} => 26,
            Self::DeckRes(_) => 27,
            Self::StatsReq {} => 28,
            Self::StatsRes(_) => 29,
            Self::Log(_) => 30,
            Self::Presence(_) => 31,
            Self::Visibility(_) => 32,
            Self::HostChanged(_) => 33,
            Self::Bye(_) => 34,
        };
        WIRE_META[at].kind
    }
}

/// `{v:1,k,s,f?,to?,d}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    /// The sender's sequence number.
    pub s: u64,
    /// The original sender, set only by the host when it relays.
    pub f: Option<Id>,
    /// A user id, or `*`.
    pub to: Option<String>,
    pub msg: WireMsg,
}

impl Envelope {
    pub fn to_value(&self) -> Value {
        let mut msg = match to_value(&self.msg) {
            Value::Obj(o) => o,
            _ => Record::new(),
        };
        let mut out = vec![("v".to_owned(), Value::Num(1.0))];
        out.extend(msg.remove("k").map(|k| ("k".to_owned(), k)));
        out.push(("s".to_owned(), Value::Num(self.s as f64)));
        out.extend(self.f.iter().map(|f| ("f".to_owned(), Value::Str(f.clone()))));
        out.extend(self.to.iter().map(|to| ("to".to_owned(), Value::Str(to.clone()))));
        out.extend(msg.remove("d").map(|d| ("d".to_owned(), d)));
        Value::Obj(Record::from_pairs(out))
    }
}

/// The payload of a control frame.
pub fn encode_envelope(env: &Envelope) -> String {
    env.to_value().to_json()
}
