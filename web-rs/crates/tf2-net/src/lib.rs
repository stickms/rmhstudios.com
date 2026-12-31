//! TF2's connections, as state machines: what `lib/tf2-game/client/net`, `lib/tf2-game/net/p2p` and the loading half of
//! `client/game-client.ts` decide, with no page, no socket and no renderer.
//!
//! Something that happens is a call with the time, in milliseconds of one clock that never goes back. What is to be
//! done about it is a list, in order: what to send where, and what to say to whom. A machine that has to do something
//! later says when (`wake_at`) and is called then (`wake`). Whoever holds the sockets, the timers and the
//! `RTCPeerConnection`s carries the lists out.
//!
//! - [`host::Host`] opens this page's match to others, [`join::Joining`] plays in somebody else's. Both speak through
//!   [`signal`] with the hub, [`direct`] with the browser's WebRTC, and [`link`] with each other.
//! - [`listen::Listen`] runs a match in this browser, on the clock of [`runner`].
//! - [`snapshots`], [`interp`], [`input`] and [`predict`] are the client of a match, wherever it runs.
//! - [`hub`] is the connection to the hub and its list of rooms, [`load`] the way into a match.
//!
//! Everything that arrives is a stranger's. It is read with a limit on each part, and what is not as it should be is
//! counted and dropped.

pub mod control;
pub mod direct;
pub mod host;
pub mod hub;
pub mod input;
pub mod interp;
pub mod join;
pub mod json;
pub mod link;
pub mod listen;
pub mod load;
pub mod member;
pub mod meter;
pub mod predict;
pub mod runner;
pub mod session;
pub mod signal;
pub mod sim;
pub mod snapshots;
pub mod wire;
pub mod words;
