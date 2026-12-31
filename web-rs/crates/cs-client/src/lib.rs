//! What a player of Counter-Strike: Global Offensive sees and does (lib/csgo-game/client, lib/csgo-game/bots, and what
//! of lib/tf2-game/client CS:GO runs through). It knows of no page and draws on no screen of its own.
//!
//! - [`bots`]: how the bots of a match play;
//! - [`game`]: the match in this browser, for `tf2_net::listen`; [`predict`]: this page's player ahead of it;
//! - [`hud`] and [`buy`]: what the HUD shows and what can be bought; [`events`]: what was said, off the wire;
//! - [`client`]: the game that a page runs; [`net`]: what comes from the match; [`render`] and [`player_model`]: what is
//!   drawn in this game's own way;
//!
//! A room between players' browsers is `source_play::online`.

/// What the hub calls this game's rooms.
pub const GAME: &str = "csgo";

pub mod bots;
pub mod buy;
pub mod client;
pub mod events;
pub mod game;
pub mod hud;
pub mod net;
pub mod player_model;
pub mod predict;
pub mod render;
mod seam;
