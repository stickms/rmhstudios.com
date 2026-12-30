//! What this device keeps: sets made without an account, and the game in play on each set (`bingo-library.ts`). The keys
//! and the shapes are React's, so what it kept is read here.

use serde_json::{Map, Value, json};

use crate::browser::storage;
use crate::browser::toolbox::kit;
use crate::calc::tool::bingo::sync::View;
use crate::calc::tool::bingo::view::Device;
use crate::calc::tool::bingo::{self as cards, Play, Setup};

const SETS_KEY: &str = "rmh.toolbox.bingo.sets";
const GAMES_KEY: &str = "rmh.toolbox.bingo.games";
const DEVICE_MAX: usize = 50;
const GAMES_MAX: usize = 40;
/// The one draft, and the one set opened from a link, that the page kept before it kept sets.
const OLD_KEYS: [&str; 2] = ["rmh.toolbox.bingo.draft", "rmh.toolbox.bingo.link"];

fn stored(key: &str) -> Map<String, Value> {
    storage::read_json::<Map<String, Value>>(key).unwrap_or_default()
}

/// False where this browser keeps nothing.
fn keep(key: &str, value: &Map<String, Value>) -> bool {
    let store = leptos::prelude::window().local_storage().ok().flatten();
    let text = serde_json::to_string(value).ok();
    store.zip(text).is_some_and(|(store, text)| store.set_item(key, &text).is_ok())
}

fn time(value: &Value) -> f64 {
    value.as_f64().filter(|n| n.is_finite()).unwrap_or_default()
}

/// Last changed first.
pub fn sets() -> Vec<Device> {
    let mut out: Vec<Device> = stored(SETS_KEY)
        .iter()
        .filter(|(id, _)| cards::is_device(id))
        .map(|(id, entry)| Device {
            id: id.clone(),
            setup: cards::parse_setup(&entry["setup"]),
            at: time(&entry["at"]),
        })
        .collect();
    out.sort_by(|a, b| b.at.total_cmp(&a.at));
    out
}

pub fn set(id: &str) -> Option<Device> {
    sets().into_iter().find(|set| set.id == id)
}

fn write(id: &str, setup: &Setup, at: f64) -> bool {
    let mut all = stored(SETS_KEY);
    all.insert(id.to_owned(), json!({ "setup": setup, "at": at as i64 }));
    keep(SETS_KEY, &all)
}

/// The new set's id, or None when this device is full or keeps nothing.
pub fn add(setup: &Setup) -> Option<String> {
    if stored(SETS_KEY).len() >= DEVICE_MAX {
        return None;
    }
    let mut words = kit::random_word;
    let id: String = (0..cards::ID_LENGTH)
        .map(|_| cards::ID_ALPHABET[cards::random_int(cards::ID_ALPHABET.len(), &mut words)] as char)
        .collect();
    let id = format!("device-{id}");
    write(&id, &cards::saved(setup), js_sys::Date::now()).then_some(id)
}

pub fn delete(id: &str) {
    let mut all = stored(SETS_KEY);
    all.remove(id);
    keep(SETS_KEY, &all);
}

/// A set already here under another id is not added twice: an old link can be opened again and again.
pub fn import(setup: &Setup) -> Option<String> {
    sets().into_iter().find(|set| cards::same(&set.setup, setup)).map(|set| set.id).or_else(|| add(setup))
}

/// Brings in what the page kept before it kept sets: only work that is nowhere else.
pub fn import_old_drafts() {
    for key in OLD_KEYS {
        let Some(old) = storage::read_json::<Map<String, Value>>(key) else { continue };
        let setup = cards::parse_setup(old.get("setup").unwrap_or(&Value::Null));
        let nowhere = serde_json::to_string(&setup).ok().as_deref() != old.get("clean").and_then(Value::as_str);
        if nowhere && (!cards::trim(&setup.text).is_empty() || !cards::trim(&setup.title).is_empty()) {
            import(&setup);
        }
        storage::remove(key);
    }
}

fn version(at: f64) -> String {
    (at as i64).to_string()
}

/// A device set behind the answers an account's gives. An error is a status.
pub fn read(id: &str, since: &str) -> Result<Option<View>, u16> {
    let set = set(id).ok_or(404u16)?;
    let version = version(set.at);
    if version == since {
        return Ok(None);
    }
    Ok(Some(View {
        setup: set.setup,
        visibility: "PRIVATE".into(),
        role: "owner".into(),
        tag: version.clone(),
        version,
        owner: None,
        member: false,
        shared: false,
        hidden: false,
    }))
}

pub fn save(id: &str, setup: &Setup, base: &str) -> Result<String, u16> {
    let set = set(id).ok_or(404u16)?;
    // Another tab saved it.
    if version(set.at) != base {
        return Err(409);
    }
    let at = js_sys::Date::now().max(set.at + 1.0);
    if write(id, setup, at) { Ok(version(at)) } else { Err(507) }
}

/// The game on one set: the calls and marks, and the card last looked at.
pub fn game(id: &str) -> (Play, usize) {
    let entry = stored(GAMES_KEY).remove(id).unwrap_or_default();
    (cards::parse_play(&entry["play"]), entry["index"].as_u64().unwrap_or_default() as usize)
}

/// Keeps the games played last.
pub fn write_game(id: &str, play: &Play, index: usize) {
    let mut others: Vec<(String, Value)> = stored(GAMES_KEY).into_iter().filter(|(other, _)| other != id).collect();
    others.sort_by(|a, b| time(&b.1["at"]).total_cmp(&time(&a.1["at"])));
    others.truncate(GAMES_MAX - 1);
    let mut all: Map<String, Value> = others.into_iter().collect();
    all.insert(id.to_owned(), json!({ "play": play, "index": index, "at": js_sys::Date::now() as i64 }));
    keep(GAMES_KEY, &all);
}
