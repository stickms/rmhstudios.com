//! RMHbox's messages, tables and rules, as `lib/rmhbox` has them. The server (`crates/rmhbox-server`) and the page
//! (`games/rmhbox`) both stand on this, so that they cannot say different things.

#[rustfmt::skip]
pub mod generated;
pub mod games;
pub mod rng;
pub mod types;

pub use generated::{MINIGAMES, c2s, constants, s2c};

pub fn minigame(id: &str) -> Option<&'static types::Minigame> {
    MINIGAMES.iter().find(|game| game.id == id)
}
