//! Custom HUDs of Team Fortress 2: their files, what they put on the screen, and the changes an author makes to them.
//! Nothing here knows of a page. The editor (`games/tf2-hud-editor`) stands on it, and the game in the browser draws a
//! player's HUD with it.
//!
//! It is `lib/tf2-hud` of the TypeScript, and is held to it over every file of the game's own HUD (`tests/compare.rs`).

pub mod ai;
pub mod anim;
pub mod assets;
pub mod blocks;
pub mod color;
pub mod color_vars;
pub mod completions;
pub mod cond;
pub mod drafts;
pub mod gate;
pub mod js;
pub mod json;
pub mod kv;
pub mod language;
pub mod layout;
pub mod pages;
pub mod panel_edit;
pub mod placeholders;
pub mod play;
pub mod project;
pub mod props;
pub mod scene;
pub mod scheme;
pub mod state;
pub mod tables;
pub mod validate;
pub mod view;
pub mod zip;
