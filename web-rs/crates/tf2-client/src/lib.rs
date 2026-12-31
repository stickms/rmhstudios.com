//! The player's side of the TF2 game (`lib/tf2-game/client`): settings and input, the menus, and the HUD in a match,
//! a player's own files included. It knows of no page and draws on no screen of its own. Half-Life 2, Portal and
//! CS:GO have their settings and keys here too, for one page plays all four.

mod words;

pub mod cvars;
pub mod hud;
pub mod input;
pub mod menus;
pub mod panels;
pub mod quality;
pub mod scene;
pub mod settings;
pub mod tables;

pub use tables::Game;

impl Game {
    pub const ALL: [Self; 4] = [Self::Tf2, Self::Hl2, Self::Portal, Self::Csgo];

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|game| game.word() == word)
    }
}
