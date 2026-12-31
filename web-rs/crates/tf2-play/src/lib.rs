//! TF2 in one page (`lib/tf2-game/client/tf2-client.ts`): the match runs here with its bots, or in the page of a room's
//! host, and each frame takes the player's hands to it and what it says to the picture, the sound and the HUD. The maps
//! are the published ones; [`map`] makes a test map that needs no files.

pub mod client;
mod data;
#[path = "../../cs-client/src/events.rs"]
mod events;
mod frame;
pub mod game;
pub mod loadout;
pub mod map;
mod net;
pub mod predict;
pub mod rooms;
pub mod server_console;

pub use client::{Room, Tf2Client};
