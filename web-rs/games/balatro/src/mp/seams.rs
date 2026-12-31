//! What the session runtime touches outside itself (`mp/transport/types.ts`): the whole runtime runs natively on a fake
//! clock, an in-memory hub and in-memory channels.

use std::rc::Rc;

use super::bridge_protocol::{J2L, L2J};
use crate::net::events::{C2S, S2C};

pub use crate::p2p::connector::{
    Cancel, PeerAttempt, PeerConnectOptions, PeerConnector, PeerSignalIn, Scheduler, SignalOut,
};
pub use crate::p2p::ice::IceServerConfig;
#[cfg(target_arch = "wasm32")]
pub use crate::p2p::real_scheduler;
pub use crate::p2p::{ChannelLike, ChannelPair};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubStatus {
    Connected,
    Connecting,
    Offline,
}

/// The signed-in account: its id is this player's id everywhere, and the hub vouches for it.
#[derive(Clone, Debug, PartialEq)]
pub struct HubAccount {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
}

/// The status, whether this is a connect after an earlier one, and why.
pub type OnS2c = Rc<dyn Fn(&S2C)>;
/// A Lua to JS message and its seq.
pub type OnL2j = Rc<dyn Fn(&L2J, u64)>;
pub type OnStatus = Rc<dyn Fn(HubStatus, bool, Option<&str>)>;

/// The hub over socket.io.
pub trait HubLike {
    fn status(&self) -> HubStatus;
    fn emit(&self, msg: C2S);
    /// One event of [`crate::net::events::S2C_EVENTS`], already checked.
    fn on(&self, event: &'static str, f: OnS2c) -> Cancel;
    fn on_status(&self, f: OnStatus) -> Cancel;
    /// None when signed out.
    fn account(&self, done: Box<dyn FnOnce(Option<HubAccount>)>);
    fn destroy(&self);
}

/// The slice of the mailbox the runtime uses.
pub trait BridgeLike {
    /// The message's seq, or -1 when refused.
    fn send(&self, msg: &J2L) -> i64;
    /// `t` is the message's type as on the wire (`ui_ready`); the second argument is its seq.
    fn on(&self, t: &str, f: OnL2j) -> Cancel;
}

/// The slice of Emscripten's FS the runtime uses (snapshots, glyphs).
pub trait FsLike {
    fn read_file(&self, path: &str) -> Option<Vec<u8>>;
    fn write_file(&self, path: &str, data: &[u8]) -> bool;
    fn exists(&self, path: &str) -> bool;
    fn mkdir(&self, path: &str) -> bool;
}
