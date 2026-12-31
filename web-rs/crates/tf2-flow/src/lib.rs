//! The screens of TF2 around a match, made from the HUD's own files as the game's classes fill them: the main menu, the
//! dashboard with its queue, what the menu's buttons open, the loading screen, and what is shown on joining. Each
//! becomes a scene (`tf2_hud::scene`) with its buttons as targets, and a press is a command or a step of the state.
//!
//! What an account would fill (rank, friends, items owned, prices) is a sample, so that an author sees it: a browser
//! cannot read a Steam account. Nothing here knows of a page or draws.

mod common;
mod scene;

pub mod dashboard;
pub mod dialog;
pub mod explain;
pub mod flow;
pub mod holiday;
pub mod join;
pub mod listing;
pub mod loading;
pub mod main_menu;
pub mod maps;
pub mod menus;
pub mod others;
pub mod players;
pub mod popup;
pub mod rank;
pub mod stats;

pub use common::Common;
pub use scene::{Action, Made, Request, Scroll, Target};

/// Every file these screens are made from.
pub fn files() -> Vec<&'static str> {
    let mut out = Vec::new();
    for part in [
        &dashboard::FILES[..],
        &explain::FILES,
        &rank::FILES,
        &join::FILES,
        &main_menu::FILES,
        &loading::FILES,
        &others::FILES,
        &players::FILES,
        &menus::FILES,
    ] {
        out.extend(part);
    }
    out
}
