//! Custom HUDs of Team Fortress 2: their files, what they put on the screen, and the changes an author makes to them.
//! Nothing here knows of a page. The editor (`games/tf2-hud-editor`) stands on it, and the game in the browser draws a
//! player's HUD with it.
//!
//! It is `lib/tf2-hud` of the TypeScript, and is held to it over every file of the game's own HUD (`tests/compare.rs`).

pub mod cond;
pub mod js;
pub mod kv;
pub mod layout;
pub mod pages;
pub mod props;
pub mod scene;
pub mod scheme;
pub mod state;
pub mod tables;
