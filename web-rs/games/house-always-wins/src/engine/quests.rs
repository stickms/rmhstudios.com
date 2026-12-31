//! `quests.ts`: the chain of objectives.

use super::data::WORDS;
use super::save::Run;

pub fn done(id: &str, run: &Run) -> bool {
    match id {
        "meetDealer" => run.flag("talkedDealer"),
        "luckyCoin" => run.abilities.double_jump,
        "key1" => run.flag("key:key1"),
        "dash" => run.abilities.dash,
        "key2" => run.flag("key:key2"),
        "grip" => run.abilities.wall_grip,
        "key3" => run.flag("key:key3"),
        "vault" => run.flag("ending"),
        _ => false,
    }
}

/// The first that is not done.
pub fn current(run: &Run) -> &'static str {
    let next = WORDS.objectives.0.iter().find(|objective| !done(&objective.id, run));
    next.map_or("Escape the Mirage Royale. You're free.", |objective| objective.text.0)
}
