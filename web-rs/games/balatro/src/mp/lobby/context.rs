//! What the roles and the session runtime share (`lobby/context.ts`): the seams, the settings and the role interface.

// Callbacks are spelled out where they are taken.
#![allow(clippy::type_complexity)]

use std::ops::Deref;
use std::rc::Rc;

use serde::Serialize;

use super::super::bridge_protocol::{NemesisLayout, TimerSound};
use super::super::history::KeyValue;
use super::super::optional_packs::OptionalPackStore;
use super::super::rejoin::rejoin_store::SnapshotStore;
use super::super::seams::{BridgeLike, FsLike, HubLike, PeerConnector, Scheduler};
use super::super::types::{Id, LobbyState, MpStake, RefCheckpoint, StartedMatch, Team};
use super::super::value::Value;
use super::super::wire::WireMsg;
use super::lobby_host::LobbyHost;
use super::lobby_member::LobbyMember;

pub use super::super::types::GameEvent;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MpSettings {
    pub avatar_joker: String,
    pub blind_col: u32,
    pub timer_sound: TimerSound,
    pub chat: bool,
    pub nemesis_layout: NemesisLayout,
    pub show_mp_content: bool,
    pub muted: Vec<String>,
}

impl Default for MpSettings {
    fn default() -> Self {
        Self {
            avatar_joker: "j_joker".to_owned(),
            blind_col: 1,
            timer_sound: TimerSound::Always,
            chat: true,
            nemesis_layout: NemesisLayout::Standard,
            show_mp_content: false,
            muted: Vec::new(),
        }
    }
}

/// The blocked user ids, or none on any failure.
pub type BlockedIds = Rc<dyn Fn(Box<dyn FnOnce(Vec<String>)>)>;

#[derive(Clone)]
pub struct RuntimeDeps {
    pub bridge: Rc<dyn BridgeLike>,
    pub hub: Rc<dyn HubLike>,
    pub connector: Rc<dyn PeerConnector>,
    pub sched: Rc<dyn Scheduler>,
    pub fs: Option<Rc<dyn FsLike>>,
    pub kv: Option<Rc<dyn KeyValue>>,
    pub snapshots: Option<Rc<dyn SnapshotStore>>,
    /// `<core sha12><mp sha12>-v<protocol>`
    pub content_hash: String,
    /// Test builds accept the test-only `seatGraceMs`.
    pub test_build: bool,
    /* CSPRNG hooks (tests inject deterministic ones). */
    pub random_id: Rc<dyn Fn() -> String>,
    pub random_seed: Rc<dyn Fn() -> String>,
    pub random_int: Rc<dyn Fn() -> i64>,
    /// A line, and whether it is an error.
    pub log: Rc<dyn Fn(&str, bool)>,
    /// The ids this account blocked on the site: chat starts with them muted.
    pub blocked_ids: Option<BlockedIds>,
    /// Optional content packs; None means this peer can fetch none.
    pub packs: Option<Rc<dyn OptionalPackStore>>,
}

/// What a fresh boot or a promotion carries into a role.
pub struct MatchMemory {
    pub match_: StartedMatch,
    pub checkpoint: Option<RefCheckpoint>,
    pub last_hs: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleKind {
    Host,
    Member,
}

/// What a role offers the runtime (the match client calls through these).
pub trait Role {
    fn kind(&self) -> RoleKind;
    fn code(&self) -> Option<String>;
    fn lobby(&self) -> Option<LobbyState>;
    fn send_game(&self, e: GameEvent);
    /// A peer message (or a `log`); `to` is `*` or a player id.
    fn send_peer(&self, msg: WireMsg, to: &str);
    fn chat(&self, text: &str);
    fn ready(&self, on: bool);
    fn set_team(&self, team: Team);
    fn player_info(&self);
    fn vote(&self, step_id: &str, option: &str);
    fn draft(&self, step_id: &str, key: &str);
    /// Lua's lobby intents only the host may act on; members ignore them.
    fn host_intent(&self, i: HostIntent);
    /// Lua says the run is live again (first flags after a rejoin restore).
    fn caught_up(&self);
    /// This tab was hidden or shown (the peers see a display-only "away").
    fn set_hidden(&self, hidden: bool);
    fn leave(&self);
    fn stop(&self);
}

#[derive(Clone)]
pub enum RoleRef {
    Host(Rc<LobbyHost>),
    Member(Rc<LobbyMember>),
}

impl Deref for RoleRef {
    type Target = dyn Role;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Host(h) => &**h,
            Self::Member(m) => &**m,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostIntent {
    SetOption { key: String, value: Value },
    SetDeck { deck: String, stake: u32, mp_stake: Option<MpStake>, challenge: Option<String> },
    Start,
    Kick { user_id: Id },
    ReturnLobby,
}
