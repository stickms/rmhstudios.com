//! RMHbox's server (`server/rmhbox`). A minigame ([`game::Minigame`]) is a state that hears inputs and its own timers and
//! says what is to be sent; it has no clock, socket or database of its own, so it can be played in a test against the
//! TypeScript one ([`replay`]). The platform around it ([`hub::Hub`]) has none either; [`server`] gives it all three.

pub mod auth;
pub mod config;
pub mod db;
pub mod game;
pub mod games;
pub mod hub;
pub mod instances;
pub mod limit;
pub mod log;
pub mod packs;
pub mod replay;
pub mod schema;
pub mod server;
pub mod store;
