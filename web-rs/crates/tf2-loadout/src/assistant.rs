//! The page's part of the loadout assistant: what it asks to be put on is held to the catalog and put on, and when it
//! cannot be reached the player's own words are looked for in the names of items. What the model is told is the
//! server's (`ai-core.ts`).

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogItem, Index, ItemSlot, TfClass};
use crate::loadout::{LoadoutEntry, LoadoutSlots, MAX_COSMETIC_SLOTS, TAUNT_SLOTS, accepts, cosmetic_key, taunt_key};
use crate::rules;

/// Characters of a question, how many messages before it go with it, and characters of each.
pub const MAX_MESSAGE: usize = 500;
pub const MAX_HISTORY: usize = 6;
pub const MAX_HISTORY_TEXT: usize = 600;
const MAX_ACTIONS: usize = 12;

/// An item for a slot, checked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Action {
    pub slot: String,
    pub item: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paint: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<i32>,
}

/// The same as anyone may have written it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wish {
    pub slot: Option<String>,
    pub item: Option<i32>,
    pub paint: Option<i32>,
    pub effect: Option<i32>,
}

/// Words that say nothing about an item.
const STOP: &str = " the and for with that this make give want some like please loadout class build set any can you \
    what should use best good cosmetic cosmetics weapon weapons items item wear equip theme themed against counter \
    team enemy from about something suggest ";

/// The words of a question worth looking for, each once.
pub fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())) {
        if word.len() >= 3 && !out.iter().any(|had| had == word) && !STOP.contains(&[" ", word, " "].concat()) {
            out.push(word.to_owned());
        }
    }
    out
}

/// A word that is a word of the name counts more than one inside another.
fn score(name: &str, words: &[String]) -> u32 {
    let name = name.to_lowercase();
    let whole = |word: &String| name.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|had| had == word);
    words.iter().filter(|word| name.contains(word.as_str())).map(|word| if whole(word) { 3 } else { 2 }).sum()
}

fn is_slot(key: &str) -> bool {
    let digits = |rest: &str, most: usize| {
        (1..=most).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit())
    };
    if let Some(rest) = key.strip_prefix("cosmetic") {
        digits(rest, 2)
    } else if let Some(rest) = key.strip_prefix("taunt") {
        digits(rest, 1) && !matches!(rest, "0" | "9")
    } else {
        key == "action" || ItemSlot::WEAPONS.iter().any(|slot| slot.word() == key)
    }
}

/// What of `wishes` can be put on, and how many were dropped. `current` is the loadout it goes in: one that names no slot
/// goes in the next free one, over nothing.
pub fn check(index: &Index, class: TfClass, wishes: &[Wish], current: &LoadoutSlots) -> (Vec<Action>, usize) {
    let mut out: Vec<Action> = Vec::new();
    let mut dropped = 0;
    for wish in wishes.iter().take(MAX_ACTIONS) {
        let found = wish.item.and_then(|id| index.item(id)).and_then(|item| Some((item, item.slot_for(class)?)));
        let used = |key: &String| current.get(key.as_str()).is_some() || out.iter().any(|had| had.slot == *key);
        let placed = found.and_then(|(item, own)| {
            let asked = wish.slot.as_ref().filter(|key| is_slot(key) && accepts(key, own)).cloned();
            let slot = asked.or_else(|| match own {
                ItemSlot::Head | ItemSlot::Misc => {
                    (1..=MAX_COSMETIC_SLOTS).map(cosmetic_key).find(|key| !used(key))
                }
                ItemSlot::Taunt => (1..=TAUNT_SLOTS).map(taunt_key).find(|key| !used(key)),
                _ => Some(own.word().to_owned()),
            });
            Some((item, own, slot?))
        });
        let Some((item, own, slot)) = placed else {
            dropped += 1;
            continue;
        };
        let action = Action {
            item: item.id,
            paint: wish.paint.filter(|id| item.paintable && index.paint(*id).is_some()),
            effect: wish.effect.filter(|id| index.effect(*id).is_some_and(|effect| effect.fits(item, own))),
            slot,
        };
        match out.iter_mut().find(|had| had.slot == action.slot) {
            Some(had) => *had = action,
            None => out.push(action),
        }
    }
    (out, dropped)
}

/// With no assistant: the items whose names have the most of the player's words, a weapon for each slot and up to three
/// cosmetics that go together. Nothing when no name has any.
pub fn suggest(index: &Index, class: TfClass, message: &str, current: &LoadoutSlots) -> Vec<Action> {
    let words = words(message);
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(u32, ItemSlot, &CatalogItem)> = index
        .catalog
        .items
        .iter()
        .filter_map(|item| Some((item.slot_for(class)?, item)))
        .map(|(slot, item)| (score(&item.name, &words), slot, item))
        .filter(|(score, ..)| *score > 0)
        .collect();
    found.sort_by_key(|(score, _, item)| (u32::MAX - score, item.id));
    let mut wishes = Vec::new();
    let mut filled = Vec::new();
    let mut worn: Vec<&CatalogItem> = Vec::new();
    for (_, slot, item) in found {
        let fits = if slot.cosmetic() {
            let free = worn.len() < 3
                && !item.regions.iter().any(|region| worn.iter().any(|had| had.regions.contains(region)));
            if free {
                worn.push(item);
            }
            free
        } else {
            let free = slot != ItemSlot::Taunt && !filled.contains(&slot);
            filled.push(slot);
            free
        };
        if fits {
            wishes.push(Wish { item: Some(item.id), ..Wish::default() });
        }
    }
    check(index, class, &wishes, current).0
}

/// Puts `actions` on. Whatever was in their slots is gone, and nothing else is.
pub fn apply(index: &Index, slots: &LoadoutSlots, actions: &[Action]) -> LoadoutSlots {
    let mut next = slots.clone();
    for action in actions {
        let Some(item) = index.item(action.item) else { continue };
        next = rules::equip(index, &next, &action.slot, item, true).0;
        let entry = LoadoutEntry { paint: action.paint, effect: action.effect, ..LoadoutEntry::plain(item.id) };
        next.set(action.slot.as_str(), entry);
    }
    next
}
