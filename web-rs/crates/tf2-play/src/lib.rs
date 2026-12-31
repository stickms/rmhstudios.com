//! TF2 in one page (`lib/tf2-game/client/tf2-client.ts`, the offline half): the match runs here with its bots, and
//! each frame takes the player's hands to it and what it says to the picture and the HUD. There are no game files, so
//! the level is a test map that is made here ([`map`]) and the players are drawn as boxes.

#[cfg(target_arch = "wasm32")]
mod bodies;
pub mod client;
#[path = "../../cs-client/src/events.rs"]
mod events;
pub mod game;
pub mod map;
mod net;
pub mod rooms;

pub use client::{Room, Tf2Client};
