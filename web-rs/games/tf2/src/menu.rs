//! The page's own menu: a class, how hard the bots are, what is carried, and the rooms. What was chosen is kept in the
//! browser.

use crate::{CLASSES, LEVELS, Msg, Tf2, t};
use kit::{Cx, Html, Start, act, html};
use serde::{Deserialize, Serialize};
use source_play::files::GameMap;
use std::collections::BTreeMap;

const KEPT: &str = "tf2:menu";

#[derive(Clone, Serialize, Deserialize)]
pub struct Choice {
    pub class: String,
    pub level: usize,
    /// By class word, by slot: the item, where it is not the stock one.
    #[serde(default)]
    pub loadouts: BTreeMap<String, BTreeMap<String, i32>>,
}

impl Default for Choice {
    fn default() -> Self {
        Self { class: "soldier".to_owned(), level: 1, loadouts: BTreeMap::new() }
    }
}

impl Choice {
    pub fn read(start: &Start) -> Self {
        let mut choice: Self = start.read(KEPT).and_then(|text| kit::json::read(&text)).unwrap_or_default();
        choice.level = choice.level.min(LEVELS.len() - 1);
        if !CLASSES.iter().any(|(word, _)| *word == choice.class) {
            choice.class = Self::default().class;
        }
        choice
    }

    pub fn keep(&self, cx: &mut Cx<Msg>) {
        cx.store_json(KEPT, self);
    }
}

pub const BUTTON: &str = "min-h-11 rounded border px-4 py-2";
pub const ON: &str = "border-amber-400 bg-amber-900 font-bold";
pub const OFF: &str = "border-stone-500 bg-stone-800";

pub fn class_name(word: &str) -> &'static str {
    let (t, at) = (t(), CLASSES.iter().position(|(had, _)| *had == word).unwrap_or(0));
    let (key, name) = [
        ("class_scout", CLASSES[0].1),
        ("class_soldier", CLASSES[1].1),
        ("class_pyro", CLASSES[2].1),
        ("class_demoman", CLASSES[3].1),
        ("class_heavy", CLASSES[4].1),
        ("class_engineer", CLASSES[5].1),
        ("class_medic", CLASSES[6].1),
        ("class_sniper", CLASSES[7].1),
        ("class_spy", CLASSES[8].1),
    ][at];
    t.s(key, name)
}

/// The maps the menu offers: the published ones but the HUD editor's `itemtest`.
pub fn maps() -> impl Iterator<Item = &'static GameMap> {
    source_play::files::maps(source_play::Game::Tf2).iter().filter(|map| map.name != "itemtest")
}

fn level_name(at: usize) -> &'static str {
    let t = t();
    match at {
        0 => t.s("bots_easy", LEVELS[0]),
        1 => t.s("bots_normal", LEVELS[1]),
        2 => t.s("bots_hard", LEVELS[2]),
        _ => t.s("bots_expert", LEVELS[3]),
    }
}

pub fn choice_button(msg: &Msg, chosen: bool, label: &str) -> Html {
    html! {
        button type="button" aria-pressed=(if chosen { "true" } else { "false" })
            class={ (BUTTON) " " (if chosen { ON } else { OFF }) } data-do=(act(msg)) {
            @if chosen { "✓ " } (label)
        }
    }
}

impl Tf2 {
    pub(crate) fn menu_view(&self) -> Html {
        let t = t();
        html! {
            div class="mx-auto flex max-w-xl flex-col gap-4 p-6 text-stone-100" {
                h1 class="text-3xl font-bold" { "Team Fortress 2" }
                p { (t.s("rs_about", "A match against bots.")) }
                h2 class="text-lg font-bold" { (t.s("rs_class", "Class")) }
                div class="flex flex-wrap gap-2" {
                    @for (word, _) in CLASSES {
                        (choice_button(&Msg::Class(word.to_owned()), self.choice.class == word, class_name(word)))
                    }
                }
                (self.loadout_view())
                label class="flex items-center gap-2" {
                    span class="w-28 text-lg font-bold" { (t.s("play_map", "Map")) }
                    select class={ "min-h-11 min-w-0 flex-1 rounded border px-2 " (OFF) }
                        data-change=(act(&Msg::Map("$value".into()))) {
                        @for map in maps() {
                            option value=(map.name) selected[self.map == map.name] { (map.title) }
                        }
                    }
                }
                h2 class="text-lg font-bold" { (t.s("rs_bots", "Bots")) }
                div class="flex flex-wrap gap-2" {
                    @for at in 0..LEVELS.len() {
                        (choice_button(&Msg::Level(at), self.choice.level == at, level_name(at)))
                    }
                }
                button type="button" class={ (BUTTON) " " (ON) " text-xl" } data-go data-do=(act(&Msg::Go)) { (t.s("rs_play", "Play")) }
                (self.rooms_view())
            }
        }
    }
}
