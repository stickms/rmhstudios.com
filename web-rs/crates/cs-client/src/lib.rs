//! What a player of Counter-Strike: Global Offensive sees and does (lib/csgo-game/client, lib/csgo-game/bots, and what
//! of lib/tf2-game/client CS:GO runs through). It knows of no page and draws on no screen of its own.
//!
//! - [`bots`]: how the bots of a match play;
//! - [`game`]: the match in this browser, for `tf2_net::listen`; [`predict`]: this page's player ahead of it;
//! - [`hud`] and [`buy`]: what the HUD shows and what can be bought; [`events`]: what was said, off the wire.

pub mod bots;
pub mod buy;
pub mod events;
pub mod game;
pub mod hud;
pub mod predict;
