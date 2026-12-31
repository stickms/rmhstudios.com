//! Party lobbies (`party.ts`): a P2P lobby of kind `party` whose host queues everyone as one ticket, remembered for the
//! "Return to lobby" row.

use super::super::types::{Id, LobbyKind, LobbyState, PlayerRole, QueueMode};
use crate::net::limits::balatro::PARTY_MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyBlock {
    NotParty,
    NotHost,
    Started,
    TooMany,
    NotReady,
    Disconnected,
}

impl PartyBlock {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotParty => "not-party",
            Self::NotHost => "not-host",
            Self::Started => "started",
            Self::TooMany => "too-many",
            Self::NotReady => "not-ready",
            Self::Disconnected => "disconnected",
        }
    }
}

/// Why this party cannot queue now (None: it can).
pub fn party_queue_block(s: Option<&LobbyState>, me: &str) -> Option<PartyBlock> {
    let Some(s) = s.filter(|s| s.kind == LobbyKind::Party) else { return Some(PartyBlock::NotParty) };
    if s.host_id != me {
        return Some(PartyBlock::NotHost);
    }
    if s.started.is_some() {
        return Some(PartyBlock::Started);
    }
    let players = || s.players.iter().filter(|p| p.role == PlayerRole::Player);
    if players().count() > PARTY_MAX {
        return Some(PartyBlock::TooMany);
    }
    if players().any(|p| !p.connected || p.away) {
        return Some(PartyBlock::Disconnected);
    }
    if players().any(|p| p.id != s.host_id && !p.ready) {
        return Some(PartyBlock::NotReady);
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartyMemory {
    /// The party room's code when it was queued.
    pub code: String,
    pub host_id: Id,
    pub members: Vec<Id>,
    pub queue_mode: QueueMode,
    pub at: f64,
    /// The party host's hub resume token (host only): re-hosting the same code.
    pub token: Option<String>,
}

/// What the player remembers about the party it queued with.
pub fn remember_party(s: &LobbyState, at: f64, token: Option<String>) -> PartyMemory {
    PartyMemory {
        token,
        code: s.code.clone(),
        host_id: s.host_id.clone(),
        members: s.players.iter().filter(|p| p.role == PlayerRole::Player).map(|p| p.id.clone()).collect(),
        queue_mode: s.queue_mode,
        at,
    }
}
