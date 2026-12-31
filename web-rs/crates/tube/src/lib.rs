//! The RMHTube hub: `server/rmhtube` in Rust, speaking the same Engine.IO and Socket.IO messages to the same client
//! (docs/rmhtube-rust.md). It is off unless it is switched on; Node's is the default and the way back.
//!
//! Everything the hub holds is behind one lock (`hub::App::hub`) and the process runs on one thread, so a handler's
//! synchronous part happens as one step, as it does in Node. What waits for the database is a task of its own, and
//! checks again what it saw before it waited.

pub mod auth;
pub mod chat;
pub mod config;
pub mod db;
pub mod hub;
pub mod js;
pub mod log;
pub mod metrics;
pub mod party;
pub mod playback;
pub mod probe;
pub mod pure;
pub mod queue;
pub mod redis_bus;
pub mod rooms;
pub mod schema;
pub mod server;
pub mod sio;
pub mod ssrf;
pub mod stats;
pub mod store;
pub mod subtitles;
mod tls;
