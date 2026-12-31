//! Multiplayer (`features/balatro/engine/mp`): the same messages, mailbox lines and stored state as the TypeScript, so a
//! member on either client shares a lobby.
//!
//! What comes from a peer, the hub or Lua is read as a [`value::Value`], checked against [`schema`] and only then turned
//! into a type. Use [`value::read`] for any type here: `kit::json` alone cannot read the tagged enums.

pub mod bridge;
pub mod bridge_codec;
pub mod bridge_protocol;
pub mod ratelimit;
pub mod rng;
pub mod schema;
mod schema_gen;
pub mod seams;
pub mod session;
pub mod types;
pub mod value;
pub mod wire;
pub mod wire_codec;

pub mod referee;
pub mod rulesets;
pub mod setup;
pub mod timer;

pub mod chat;
pub mod history;
pub mod hub_gate;
pub mod identity;
pub mod invites;
pub mod lobby;
pub mod match_;
pub mod migration;
pub mod optional_packs;
pub mod rejoin;
pub mod spectate;
pub mod transport;

pub mod queue;
pub mod replay;
