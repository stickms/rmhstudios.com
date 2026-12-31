//! `rmh-live`: the hub for calls, group voice calls and live rooms, as `server/socket-server` serves them, for the
//! connections that ask for it (server/CLAUDE.md, "In Rust"). The games stay with Node.
//!
//! It runs on one thread. Between two waits nothing else happens, so what is checked and what is written in one run
//! belong together, as in the Node hub.

mod auth;
mod calls;
mod config;
mod discord;
mod games;
mod groups;
mod hub;
mod limit;
pub mod log;
mod outside;
mod rules;
mod slow;
mod spaces;
mod store;

pub use config::Config;
pub use hub::serve;
