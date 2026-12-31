//! The minigames. None of them until it is written: a lobby can only start those `create` knows.

pub mod category_crash;
pub mod emoji_cinema;
pub mod fact_or_friction;
pub mod human_keyboard;
pub mod identity_crisis;
pub mod minimalist_masterpiece;
pub mod ranking_file;
pub mod rhyme_time;
pub mod sequence_sam;
pub mod undercover_agent;
pub mod undercover_editor;
pub mod wiki_race;
pub mod wit_war;

use std::path::Path;

use crate::game::Minigame;

/// `MINIGAME_SERVER_REGISTRY`. `data` is the repository's `data/rmhbox`.
pub fn create(id: &str, data: &Path) -> Option<Box<dyn Minigame>> {
    match id {
        "rhyme-time" => rhyme_time::create(data),
        "undercover-agent" => undercover_agent::create(data),
        "category-crash" => category_crash::create(data),
        "wiki-race" => wiki_race::create(data),
        "minimalist-masterpiece" => minimalist_masterpiece::create(data),
        "emoji-cinema" => emoji_cinema::create(data),
        "wit-war" => wit_war::create(data),
        "fact-or-friction" => fact_or_friction::create(data),
        "undercover-editor" => undercover_editor::create(data),
        "ranking-file" => ranking_file::create(data),
        "sequence-sam" => sequence_sam::create(data),
        "identity-crisis" => identity_crisis::create(data),
        "human-keyboard" => human_keyboard::create(data),
        _ => None,
    }
}
