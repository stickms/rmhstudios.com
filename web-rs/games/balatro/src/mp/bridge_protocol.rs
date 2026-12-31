//! The Lua mailbox's vocabulary (`mp/bridge-protocol.ts`): paths, limits and the messages of each direction.
//! [`super::bridge_codec`] checks and frames them.

use serde::{Deserialize, Serialize};

use super::types::*;
use super::value::{Record, Value, present};
use super::wire::{DeckRes, PeerMsg, Presence, StatsRes};
use crate::net::events::{LateResult, QueueCounts, SpectateLobby};

pub mod paths {
    /// Lua writes here, then renames to `OUT`.
    pub const OUT_TMP: &str = "/rmh/net/out.tmp";
    pub const OUT: &str = "/rmh/net/out";
    pub const IN: &str = "/rmh/net/in";
    /// Written non-empty whenever `IN` is: Lua checks its size each frame.
    pub const IN_SIG: &str = "/rmh/net/in.sig";
    /// Holds the version once the MP pack's files are in place.
    pub const MP_READY: &str = "/rmh/mp/ready";
    /// Written during preRun when MP must start at boot.
    pub const MP_AUTOLOAD: &str = "/rmh/mp/autoload";
    pub const MP_RUN: &str = "/rmh/mp/run.jkr";
    pub const MP_SNAP_MARKER: &str = "/rmh/mp/snap";
    pub const MP_STATE: &str = "/rmh/mp/state.json";
    pub const GLYPHS: &str = "/Balatro/rmh_mp/glyphs.bin";
}

pub mod limits {
    pub const LINE_MAX_BYTES: usize = 64 * 1024;
    pub const BATCH_MAX_BYTES: usize = 256 * 1024;
}

/// Absent stays absent, and `null` is a value.
fn some<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(from).map(Some)
}

macro_rules! words {
    ($($name:ident: $($variant:ident = $word:literal),*;)*) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $word)] $variant,)*
        }
    )*};
}

words! {
    Intent: Menu = "menu", Join = "join", Rejoin = "rejoin", Invite = "invite";
    LogLevel: Debug = "debug", Info = "info", Warn = "warn", Error = "error";
    CreateKind: Private = "private", Party = "party";
    QueueOp: Join = "join", Leave = "leave";
    NemesisLayout: Standard = "standard", Mirrored = "mirrored", Classic = "classic";
    TimerSound: Always = "always", Once = "once", Off = "off";
    ReplayViewOp: List = "list", Open = "open", Speed = "speed", Seek = "seek", Pov = "pov", Close = "close";
    SeatOp: Rejoin = "rejoin", Abandon = "abandon";
    TimerInputOp: Press = "press", Skip = "skip", HandPlayed = "hand_played", OppSkip = "opp_skip", Preview = "preview";
    MatchLeftHow: Leave = "leave", ContinueSp = "continue_sp", ReturnLobby = "return_lobby";
    TimerModelMode: Ante = "ante", Pvp = "pvp", Speedlatro = "speedlatro";
    TimerColor: Normal = "normal", Orange = "orange", Important = "important";
    MatchOutcome: Win = "win", Lose = "lose", Draw = "draw";
    PackStatus: Loading = "loading", Ready = "ready", Error = "error";
    HubState: Connected = "connected", Connecting = "connecting", Offline = "offline";
    QueueViewState: Idle = "idle", Searching = "searching", Matched = "matched", Cancelled = "cancelled";
    ChatKind: In = "in", Own = "own", System = "system";
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    /// The `G.STATE` name.
    pub state: String,
    pub on_pvp: bool,
    pub ready: bool,
    pub countdown: bool,
    pub anim_busy: bool,
    pub paused: bool,
    pub in_shop: bool,
    pub round_eval: bool,
    pub hands_left: u64,
    pub ante: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blind_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    pub value: f64,
    pub mode: TimerModelMode,
    pub ticking: bool,
    pub being_timered: bool,
    pub timering: bool,
    pub pressable: bool,
    pub auto: bool,
    pub color: TimerColor,
    /// `>>` or null.
    pub display: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayListItem {
    pub id: String,
    pub at: f64,
    pub queue_mode: QueueMode,
    pub ruleset: String,
    pub players: Vec<String>,
    pub result: Option<MatchOutcome>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PeerIn {
    pub from: Id,
    #[serde(flatten)]
    pub msg: PeerMsg,
}

/// Lua to JS: `t` and `d`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "snake_case")]
pub enum L2J {
    MpOpen {
        intent: Intent,
    },
    MpLog {
        level: LogLevel,
        msg: String,
    },
    UiCreateLobby {
        #[serde(rename = "queueMode")]
        queue_mode: QueueMode,
        kind: CreateKind,
    },
    UiJoin {
        code: String,
    },
    UiJoinClipboard {},
    UiCopyCode {},
    UiInvite {},
    UiLeave {},
    UiReady {
        ready: bool,
    },
    UiSetOption {
        /// One of `LOBBY_OPTION_KEYS`.
        key: String,
        value: Value,
    },
    UiSetTeam {
        team: Team,
    },
    UiSetDeck {
        deck: String,
        stake: u32,
        #[serde(rename = "mpStake", default, skip_serializing_if = "Option::is_none")]
        mp_stake: Option<MpStake>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        challenge: Option<String>,
    },
    UiStart {},
    UiKick {
        #[serde(rename = "userId")]
        user_id: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
    UiMute {
        #[serde(rename = "userId")]
        user_id: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<bool>,
    },
    UiQueue {
        op: QueueOp,
        #[serde(rename = "queueMode")]
        queue_mode: QueueMode,
    },
    UiPartyQueue {
        #[serde(rename = "queueMode")]
        queue_mode: QueueMode,
    },
    UiQueueCounts {},
    UiVote {
        #[serde(rename = "stepId")]
        step_id: String,
        option: String,
    },
    UiDraft {
        #[serde(rename = "stepId")]
        step_id: String,
        key: String,
    },
    UiChat {
        text: String,
    },
    UiPractice {
        ruleset: String,
        deck: String,
        stake: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seed: Option<String>,
    },
    UiSettings {
        #[serde(rename = "avatarJoker", default, skip_serializing_if = "Option::is_none")]
        avatar_joker: Option<String>,
        #[serde(rename = "blindCol", default, skip_serializing_if = "Option::is_none")]
        blind_col: Option<u32>,
        #[serde(rename = "nemesisLayout", default, skip_serializing_if = "Option::is_none")]
        nemesis_layout: Option<NemesisLayout>,
        #[serde(rename = "timerSound", default, skip_serializing_if = "Option::is_none")]
        timer_sound: Option<TimerSound>,
        #[serde(rename = "showMpContent", default, skip_serializing_if = "Option::is_none")]
        show_mp_content: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chat: Option<bool>,
    },
    UiReturnLobby {},
    UiContinueSp {},
    UiSpectate {
        code: String,
    },
    UiSpectateList {},
    UiReplay {
        op: ReplayViewOp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        /// A number or a string.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Value>,
    },
    UiSeat {
        op: SeatOp,
    },
    Ev {
        e: GameEvent,
    },
    Peer(PeerMsg),
    Flags(Flags),
    TimerInput {
        op: TimerInputOp,
    },
    Snapshot {
        #[serde(rename = "runId")]
        run_id: String,
    },
    Log {
        batch: Vec<ReplayEvent>,
    },
    MatchLeft {
        how: MatchLeftHow,
    },
    DeckResLocal(DeckRes),
    StatsLocal(StatsRes),
    TestRes {
        id: String,
        ok: bool,
        #[serde(default, deserialize_with = "some", skip_serializing_if = "Option::is_none")]
        data: Option<Value>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchStart {
    #[serde(flatten)]
    pub started: StartedMatch,
    pub me: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_next: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    pub id: String,
    pub pov: Id,
    pub pos: f64,
    pub len: f64,
}

/// JS to Lua: `t` and `d`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "d", rename_all = "snake_case")]
pub enum J2L {
    MpPack {
        status: PackStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    NetStatus {
        hub: HubState,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        account: Account,
    },
    LobbyView {
        state: Box<LobbyState>,
        me: Id,
        #[serde(rename = "isHost")]
        is_host: bool,
        #[serde(rename = "canStart")]
        can_start: bool,
        #[serde(rename = "startBlockReason", default, skip_serializing_if = "Option::is_none")]
        start_block_reason: Option<String>,
    },
    LobbyError {
        code: String,
    },
    Toast {
        key: String,
        /// Strings and numbers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        vars: Option<Record<Value>>,
    },
    SetupView(Box<SetupView>),
    QueueView {
        state: QueueViewState,
        #[serde(rename = "queueMode")]
        queue_mode: QueueMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waiting: Option<u64>,
    },
    QueueCounts(QueueCounts),
    ChatLine {
        from: Id,
        name: String,
        text: String,
        kind: ChatKind,
    },
    VoteProgress {
        kind: VoteKind,
        k: u64,
        n: u64,
    },
    MatchStart(Box<MatchStart>),
    PracticeStart {
        resolved: Box<ResolvedRuleset>,
        deck: String,
        stake: u32,
        seed: Option<String>,
    },
    LateResult(LateResult),
    Outcome {
        o: RefMsg,
        hs: u64,
    },
    Peer(PeerIn),
    TimerState(TimerState),
    TimerCue {},
    Presence(Presence),
    HostChanged {
        #[serde(rename = "hostId")]
        host_id: Id,
    },
    RejoinRestore {
        #[serde(rename = "runId")]
        run_id: String,
        /// Always [`paths::MP_RUN`].
        #[serde(rename = "snapshotPath")]
        snapshot_path: String,
        /// Always [`paths::MP_STATE`].
        #[serde(rename = "statePath")]
        state_path: String,
    },
    Tail {
        id: Id,
        results: Vec<HandResult>,
    },
    EndData {
        players: Record<PlayerResult>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deck: Option<DeckRes>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stats: Option<StatsRes>,
    },
    ReplayView {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        list: Option<Vec<ReplayListItem>>,
        /// Absent leaves it, `null` stops.
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        playing: Option<Option<Playing>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        speed: Option<f64>,
    },
    ReplayFeed {
        pov: Id,
        events: Vec<ReplayEvent>,
    },
    SpectateView {
        lobbies: Vec<SpectateLobby>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    History {
        wins: u64,
        losses: u64,
        games: u64,
        #[serde(rename = "pvpGames")]
        pvp_games: u64,
        streak: u64,
        days: u64,
    },
    Glyphs {
        #[serde(rename = "fontKey")]
        font_key: String,
        /// Always [`paths::GLYPHS`].
        path: String,
    },
    TestCmd {
        id: String,
        cmd: String,
        args: Vec<Value>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct L2JMessage {
    pub s: u64,
    pub msg: L2J,
}

#[derive(Clone, Debug, PartialEq)]
pub struct J2LMessage {
    pub s: u64,
    pub msg: J2L,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchHeader {
    pub ack: u64,
    /// Lua's frame number.
    pub fr: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    /// `json`, `too-large`, `line`, `unknown-type` or `data`.
    pub error: &'static str,
    pub t: Option<String>,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DroppedLine {
    pub line: usize,
    pub error: ParseError,
}

#[derive(Clone, Debug, Default)]
pub struct LuaBatch {
    pub header: Option<BatchHeader>,
    pub messages: Vec<L2JMessage>,
    pub dropped: Vec<DroppedLine>,
}
