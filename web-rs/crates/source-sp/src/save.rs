//! `client/sp-save.ts`: "Continue", the last map reached, under `rmh:sp-game:save:<game>` in the browser's
//! storage. It is a level start and no snapshot: the map, and the transition that led into it. The JSON is the
//! TypeScript's in both directions, and a transition is kept as it was read, unknown fields included.

use crate::constants::SpGame;
use crate::level::transition::TransitionData;
use serde_json::{Value, json};

pub const SP_SAVE_VERSION: i64 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct SpSave {
    pub game: SpGame,
    pub map: String,
    /// How the map was entered, `None` for a new game or a chapter's start.
    pub transition: Option<Value>,
    /// Epoch ms.
    pub saved_at: f64,
    /// Autosaves reached in this map.
    pub checkpoints: f64,
}

/// `window.localStorage`, or what stands in for it. Every call may fail (private mode, a full store).
pub trait SaveStorage {
    fn get_item(&self, key: &str) -> Option<String>;
    fn set_item(&mut self, key: &str, value: &str) -> bool;
    fn remove_item(&mut self, key: &str);
}

pub fn save_key(game: SpGame) -> String {
    format!("rmh:sp-game:save:{}", game.id())
}

fn map_name(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// JavaScript has one kind of number: 3.0 is written 3.
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 { json!(n as i64) } else { json!(n) }
}

/// JSON writes a NaN as null, which JavaScript then counts as 0: a missing field does the same here.
fn drop_nulls(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.retain(|_, v| !v.is_null());
            o.values_mut().for_each(drop_nulls);
        }
        Value::Array(a) => a.iter_mut().for_each(drop_nulls),
        _ => {}
    }
}

impl SpSave {
    pub fn new(game: SpGame, map: &str, transition: Option<&TransitionData>, checkpoints: f64, now: f64) -> Self {
        let transition = transition.and_then(|t| serde_json::to_value(t).ok());
        SpSave { game, map: map.into(), transition, saved_at: now, checkpoints }
    }

    /// A stored save, `None` when it is malformed. `maps` are the game's published ones.
    pub fn parse(raw: &Value, game: SpGame, maps: &[&str]) -> Option<SpSave> {
        let raw = raw.as_object()?;
        if raw.get("v")?.as_f64()? != SP_SAVE_VERSION as f64 || raw.get("game")?.as_str()? != game.id() {
            return None;
        }
        let map = raw.get("map")?.as_str()?;
        if !map_name(map) || !maps.contains(&map) {
            return None;
        }
        let num = |k: &str| raw.get(k).and_then(Value::as_f64);
        let transition = raw.get("transition").filter(|t| {
            t.is_object()
                && t["toMap"].as_str() == Some(map)
                && t["landmark"].is_string()
                && t["player"].is_object()
                && t["entities"].is_array()
                && t["globals"].is_object()
        });
        Some(SpSave {
            game,
            map: map.into(),
            transition: transition.cloned(),
            saved_at: num("savedAt").unwrap_or(0.0),
            checkpoints: num("checkpoints").filter(|&n| n >= 0.0).map_or(0.0, f64::floor),
        })
    }

    /// The transition as the world takes it. `None` when there is none, or when what is inside does not read:
    /// the map then starts at its entrance.
    pub fn transition_data(&self) -> Option<TransitionData> {
        let mut t = self.transition.clone()?;
        drop_nulls(&mut t);
        serde_json::from_value(t).ok()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "v": SP_SAVE_VERSION,
            "game": self.game.id(),
            "map": self.map,
            "transition": self.transition,
            "savedAt": number(self.saved_at),
            "checkpoints": number(self.checkpoints),
        })
    }

    pub fn load(game: SpGame, maps: &[&str], storage: Option<&dyn SaveStorage>) -> Option<SpSave> {
        let text = storage?.get_item(&save_key(game)).filter(|t| !t.is_empty())?;
        SpSave::parse(&serde_json::from_str(&text).ok()?, game, maps)
    }

    /// False when the store refused; the game goes on without it.
    pub fn write(&self, storage: Option<&mut dyn SaveStorage>) -> bool {
        storage.is_some_and(|s| s.set_item(&save_key(self.game), &self.to_json().to_string()))
    }

    pub fn clear(game: SpGame, storage: Option<&mut dyn SaveStorage>) {
        if let Some(s) = storage {
            s.remove_item(&save_key(game));
        }
    }
}
