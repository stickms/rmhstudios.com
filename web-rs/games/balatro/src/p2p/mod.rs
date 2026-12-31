//! The peer transport (`lib/shared/p2p`): framing, the hub relay's header and channels, ICE, the reliable link and the
//! seams a session runtime takes ([`Scheduler`], [`PeerConnector`]). Everything but [`webrtc`] runs natively.

pub mod channel;
pub mod connector;
#[cfg(test)]
pub mod fake_channel;
pub mod ice;
pub mod relay;
pub mod reliable_link;
#[cfg(target_arch = "wasm32")]
pub mod webrtc;
pub mod wire;

pub use channel::{ChannelLike, ChannelPair, Handlers, OnEvent, OnMessage, ReadyState, SendError};
pub use connector::{
    Cancel, Failed, IceCandidateLike, P2pTestHooks, PathKind, PeerAttempt, PeerConnectOptions, PeerConnector,
    PeerSignalIn, Role, Scheduler, SdpType, SessionDescriptionLike, SignalOut,
};
pub use ice::IceServerConfig;
pub use relay::{RelayChannel, RelayPair, decode_relay, encode_relay, relay_pair, relay_slot_of};
pub use reliable_link::{CloseReason, ReliableLink, ReliableLinkOptions, ReliableLinkStats};
#[cfg(target_arch = "wasm32")]
pub use webrtc::{real_scheduler, webrtc_connector};
