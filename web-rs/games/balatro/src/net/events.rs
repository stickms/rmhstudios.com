//! The signalling contract with the hub (`net/events.ts`). What the hub sends is checked as strictly as any peer
//! message; what goes to it is checked there.

use serde::{Deserialize, Serialize};

use super::limits::relay;
use crate::mp::schema::{self, check, find};
use crate::mp::value::{Value, from_value, to_value};
use crate::p2p::ice::IceServerConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueMode {
    PvpNemesis,
    PvpRoyale,
    PvpManhunt,
    PvpTeams,
    PvpSmallworld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LobbyKind {
    Private,
    Casual,
    Party,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    #[default]
    Player,
    Spectator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SdpKind {
    Offer,
    Answer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sdp {
    #[serde(rename = "type")]
    pub kind: SdpKind,
    pub sdp: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub candidate: String,
    pub sdp_mid: Option<String>,
    #[serde(rename = "sdpMLineIndex")]
    pub sdp_m_line_index: Option<u16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdmitReason {
    Full,
    Started,
    VersionMismatch,
    HostRefused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HubErrorCode {
    AuthRequired,
    NotFound,
    Full,
    Started,
    Kicked,
    Forfeited,
    VersionMismatch,
    SeatHeld,
    RateLimited,
    Invalid,
    RoomLimit,
    NotHost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LeftReason {
    Left,
    Kicked,
    Disconnected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClosedReason {
    HostClosed,
    HostLost,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueState {
    Searching,
    Matched,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueueRole {
    Host,
    Member,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LateOutcome {
    Won,
    Draw,
    Lost,
}

/* ─── Client to hub ──────────────────────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resume {
    pub code: String,
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Host {
    pub kind: LobbyKind,
    pub queue_mode: QueueMode,
    pub max_players: u32,
    pub content_hash: String,
    pub spectatable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<Resume>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Join {
    pub code: String,
    pub content_hash: String,
    #[serde(default)]
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Admit {
    pub peer_id: String,
    pub accept: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<AdmitReason>,
}

/// Exactly one of description and candidate.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignalUp {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Sdp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate: Option<Candidate>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub players: u64,
    pub ante: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    pub open: bool,
    pub started: bool,
    pub run_id: Option<String>,
    /// User ids in join order.
    pub members: Vec<String>,
    pub successor: Option<String>,
    pub spectatable: bool,
    pub summary: Summary,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kick {
    pub peer_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForfeitSeat {
    pub user_id: String,
    pub run_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueJoin {
    pub queue_mode: QueueMode,
    pub content_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyQueue {
    pub code: String,
    pub queue_mode: QueueMode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub to_user_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchResult {
    pub run_id: String,
    pub draw: bool,
    pub winners: Vec<String>,
    pub places: crate::mp::value::Record<u32>,
}

/// What this client says to the hub.
#[derive(Clone, Debug, PartialEq)]
pub enum C2S {
    Host(Host),
    Join(Join),
    Admit(Admit),
    Signal(SignalUp),
    RelayStart,
    /// Bytes, not JSON.
    Relay(Vec<u8>),
    State(RoomState),
    Kick(Kick),
    ForfeitSeat(ForfeitSeat),
    Leave,
    Close,
    SeatQuery,
    QueueJoin(QueueJoin),
    QueueLeave,
    PartyQueue(PartyQueue),
    Invite(Invite),
    SpectateList,
    QueueCounts,
    MatchResult(MatchResult),
    MatchPending,
}

impl C2S {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Host(_) => "balatro:p2p:host",
            Self::Join(_) => "balatro:p2p:join",
            Self::Admit(_) => "balatro:p2p:admit",
            Self::Signal(_) => "balatro:p2p:signal",
            Self::RelayStart => "balatro:p2p:relay:start",
            Self::Relay(_) => "balatro:p2p:relay",
            Self::State(_) => "balatro:p2p:state",
            Self::Kick(_) => "balatro:p2p:kick",
            Self::ForfeitSeat(_) => "balatro:p2p:forfeit-seat",
            Self::Leave => "balatro:p2p:leave",
            Self::Close => "balatro:p2p:close",
            Self::SeatQuery => "balatro:seat:query",
            Self::QueueJoin(_) => "balatro:queue:join",
            Self::QueueLeave => "balatro:queue:leave",
            Self::PartyQueue(_) => "balatro:party:queue",
            Self::Invite(_) => "balatro:invite",
            Self::SpectateList => "balatro:spectate:list",
            Self::QueueCounts => "balatro:queue:counts",
            Self::MatchResult(_) => "balatro:match:result",
            Self::MatchPending => "balatro:match:pending",
        }
    }

    /// The payload; `{}` for those that carry nothing. None for the relay, whose payload is its bytes.
    pub fn data(&self) -> Option<Value> {
        Some(match self {
            Self::Host(d) => to_value(d),
            Self::Join(d) => to_value(d),
            Self::Admit(d) => to_value(d),
            Self::Signal(d) => to_value(d),
            Self::State(d) => to_value(d),
            Self::Kick(d) => to_value(d),
            Self::ForfeitSeat(d) => to_value(d),
            Self::QueueJoin(d) => to_value(d),
            Self::PartyQueue(d) => to_value(d),
            Self::Invite(d) => to_value(d),
            Self::MatchResult(d) => to_value(d),
            Self::Relay(_) => return None,
            Self::RelayStart
            | Self::Leave
            | Self::Close
            | Self::SeatQuery
            | Self::QueueLeave
            | Self::SpectateList
            | Self::QueueCounts
            | Self::MatchPending => Value::Obj(Default::default()),
        })
    }
}

/* ─── Hub to client ──────────────────────────────────────────────────────── */

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hosted {
    pub code: String,
    pub token: String,
    pub peer_id: String,
    pub ice: Vec<IceServerConfig>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequest {
    pub peer_id: String,
    pub user_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub role: Role,
    pub rejoin: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joining {
    pub code: String,
    pub peer_id: String,
    pub host_user_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Admitted {
    pub code: String,
    pub ice: Vec<IceServerConfig>,
    pub host_peer_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rejected {
    pub code: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SignalDown {
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Sdp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candidate: Option<Candidate>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberLeft {
    pub peer_id: String,
    pub user_id: String,
    pub reason: LeftReason,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberAway {
    pub peer_id: String,
    pub away: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostChanged {
    pub code: String,
    pub host_peer_id: String,
    pub host_user_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Promote {
    pub code: String,
    pub token: String,
    pub ice: Vec<IceServerConfig>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Closed {
    pub code: String,
    pub reason: ClosedReason,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubError {
    pub event: String,
    pub code: HubErrorCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    pub code: Option<String>,
    pub host_online: bool,
    pub run_id: Option<String>,
    pub started: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatus {
    pub state: QueueState,
    pub queue_mode: QueueMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<QueueRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invited {
    pub code: String,
    pub from_user_id: String,
    pub from_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueCount {
    pub queue_mode: QueueMode,
    pub queued: u32,
    pub in_game: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct QueueCounts {
    pub counts: Vec<QueueCount>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LateResult {
    pub run_id: String,
    pub r: LateOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectateLobby {
    pub code: String,
    pub queue_mode: QueueMode,
    pub players: i64,
    pub ante: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpectateLobbies {
    pub lobbies: Vec<SpectateLobby>,
}

macro_rules! s2c {
    ($($variant:ident($data:ty) $name:literal,)*) => {
        /// What the hub says to this client.
        #[derive(Clone, Debug, PartialEq)]
        pub enum S2C {
            $($variant($data),)*
            Relay(Vec<u8>),
        }

        /// Every event a runtime listens to.
        pub const S2C_EVENTS: &[&str] = &[$($name,)* "balatro:p2p:relay"];

        impl S2C {
            pub fn name(&self) -> &'static str {
                match self {
                    $(Self::$variant(_) => $name,)*
                    Self::Relay(_) => "balatro:p2p:relay",
                }
            }

            pub fn data(&self) -> Option<Value> {
                match self {
                    $(Self::$variant(d) => Some(to_value(d)),)*
                    Self::Relay(_) => None,
                }
            }

            fn typed(event: &str, v: &Value) -> Option<Self> {
                match event {
                    $($name => from_value(v).map(Self::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

s2c! {
    Hosted(Hosted) "balatro:p2p:hosted",
    JoinRequest(JoinRequest) "balatro:p2p:join-request",
    Joining(Joining) "balatro:p2p:joining",
    Admitted(Admitted) "balatro:p2p:admitted",
    Rejected(Rejected) "balatro:p2p:rejected",
    Signal(SignalDown) "balatro:p2p:signal",
    MemberLeft(MemberLeft) "balatro:p2p:member-left",
    MemberAway(MemberAway) "balatro:p2p:member-away",
    HostChanged(HostChanged) "balatro:p2p:host-changed",
    Promote(Promote) "balatro:p2p:promote",
    Closed(Closed) "balatro:p2p:closed",
    Error(HubError) "balatro:p2p:error",
    Seat(Seat) "balatro:seat",
    QueueStatus(QueueStatus) "balatro:queue:status",
    Invited(Invited) "balatro:invited",
    QueueCounts(QueueCounts) "balatro:queue:counts",
    SpectateLobbies(SpectateLobbies) "balatro:spectate:lobbies",
    MatchResult(LateResult) "balatro:match:result",
}

/// A hub payload, checked (`parseS2C`). None when it does not parse, and for the relay: see [`parse_relay`].
pub fn parse_s2c(event: &str, raw: &Value) -> Option<S2C> {
    let i = find(schema::S2C, event)?;
    S2C::typed(event, &check(i, raw, event).ok()?)
}

/// A relay frame, under the packet cap.
pub fn parse_relay(bytes: Vec<u8>) -> Option<S2C> {
    (bytes.len() <= relay::MAX_PACKET_BYTES).then_some(S2C::Relay(bytes))
}
