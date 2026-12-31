//! The seams every peer session shares: a [`Scheduler`] (so a runtime runs on a fake clock in tests) and the
//! [`PeerConnector`] (one host and member connection attempt). The browser's are in `webrtc`.

use std::rc::Rc;

use super::channel::ChannelPair;
use super::ice::IceServerConfig;

/// Cancels a timer. Dropping it uncalled leaves the timer running.
pub type Cancel = Box<dyn FnOnce()>;

pub trait Scheduler {
    /// Wall-clock ms: referee times, `startedAt`; comparable across peers.
    fn now(&self) -> f64;
    /// Monotonic ms: timers and link liveness; keeps counting in hidden tabs.
    fn mono(&self) -> f64;
    /// Runs `f` once after `ms`.
    fn after(&self, ms: f64, f: Box<dyn FnOnce()>) -> Cancel;
    /// Runs `f` every `ms`.
    fn every(&self, ms: f64, f: Box<dyn FnMut()>) -> Cancel;
    /// Runs `f` as a microtask: after the current call returns.
    fn soon(&self, f: Box<dyn FnOnce()>) {
        drop(self.after(0.0, f));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Host,
    Member,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdpType {
    Offer,
    Answer,
}

impl SdpType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Offer => "offer",
            Self::Answer => "answer",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionDescriptionLike {
    pub kind: SdpType,
    pub sdp: String,
}

/// `None` is both absent and null.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IceCandidateLike {
    pub candidate: String,
    pub sdp_mid: Option<String>,
    pub sdp_m_line_index: Option<u16>,
    pub username_fragment: Option<String>,
}

/// One signal: a description or a candidate. `candidate: Some(None)` is the end of candidates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignalOut {
    pub description: Option<SessionDescriptionLike>,
    pub candidate: Option<Option<IceCandidateLike>>,
}

pub type PeerSignalIn = SignalOut;

/// What carries a connection that formed: TURN when a TURN server is on either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Direct,
    Turn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    Timeout,
    Failed,
}

/// Knobs for tests only.
#[derive(Clone, Debug, Default)]
pub struct P2pTestHooks {
    /// Overrides the ICE servers.
    pub ice_servers: Option<Vec<IceServerConfig>>,
    /// Drops every local candidate (a direct path can never form).
    pub block_candidates: bool,
    /// Only TURN candidates: proves the TURN path.
    pub relay_only: bool,
    pub direct_timeout_ms: Option<f64>,
}

pub struct PeerConnectOptions {
    pub role: Role,
    pub ice: Vec<IceServerConfig>,
    pub signal: Rc<dyn Fn(SignalOut)>,
    pub on_channels: Rc<dyn Fn(ChannelPair, PathKind)>,
    /// No direct or TURN path: fall back to the hub relay.
    pub on_failed: Rc<dyn Fn(Failed)>,
}

/// Keep it for as long as its channels are used.
pub trait PeerAttempt {
    fn handle(&self, signal: PeerSignalIn);
    fn close(&self);
}

pub trait PeerConnector {
    fn connect(&self, opts: PeerConnectOptions) -> Rc<dyn PeerAttempt>;
}
