//! The engine is the TypeScript one: `pnpm games:traces versecraft 4000` plays that many games in both.

use std::path::Path;

use serde::Deserialize;
use versecraft::engine::generate::{bible, dedupe, fallback, ledger, outline, personalize, world};
use versecraft::engine::json::{number, raw};
use versecraft::engine::persistence::format_playtime;
use versecraft::engine::progress;
use versecraft::engine::rng::{make_seed_code, normalize_seed};
use versecraft::engine::store::{Effect, Store, Turn};

/// A turn of the game, or a function of the engine asked for its own sake.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Act {
    Probe { probe: String, text: String, custom: String, number: f64 },
    Turn(Turn),
}

fn probe(store: &Store, probe: &str, text: &str, custom: &str, figure: f64) -> Store {
    let state = &store.state;
    let world = state.world.clone().unwrap_or_else(|| fallback::world(text, text, "You", "they/them"));
    let chapters: Vec<&world::GenChapter> = state.generated_chapters.iter().map(|(_, c)| c).collect();
    let value = match probe {
        "outline" => raw(&outline::detailed(&world)),
        "ledger" => {
            let mut entries = state.ledger.clone();
            entries.extend(chapters.iter().map(|c| ledger::fallback_entry(&world, c)));
            raw(&ledger::render(&entries))
        }
        "bible" => raw(&bible::render(&world)),
        "dedupe" => {
            let mut scenes: Vec<world::GenScene> = chapters.iter().flat_map(|c| c.scenes.clone()).collect();
            let again: Vec<world::GenScene> = scenes.iter().take(2).cloned().collect();
            scenes.extend(again);
            raw(&dedupe::drop_duplicate_nodes(&scenes))
        }
        "personalize" => {
            let settings = &state.settings;
            let name = if settings.player_name.is_empty() { "You" } else { &settings.player_name };
            let set = personalize::pronoun_set(&settings.player_pronouns, custom);
            raw(&personalize::personalize(text, name, &set))
        }
        "words" => raw(&[
            normalize_seed(text),
            make_seed_code(text),
            world::normalize_emotion(text).to_owned(),
            format_playtime(figure),
        ]),
        "progress" => {
            let mut local = progress::local(state);
            local.total_playtime = 0.0;
            raw(&progress::percentage(&local))
        }
        other => panic!("no probe {other}, {}", number(figure)),
    };
    let mut next = store.clone();
    next.out = vec![Effect::Store { key: "probe".to_owned(), value }];
    next
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |store: &Store, act: &Act| match act {
        Act::Probe { probe: name, text, custom, number } => Some(probe(store, name, text, custom, *number)),
        Act::Turn(turn) => store.after(turn),
    });
}
