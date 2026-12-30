//! What this device keeps, under the React page's names and in its forms: preferences, personal bests, the cards a real
//! run has met and how practice at them went.

use std::collections::BTreeMap;

use kit::{Cx, Start, json};
use serde::{Deserialize, Serialize};

use crate::engine::data::{CharId, Difficulty};
use crate::engine::director::{Outcome, Target};
use crate::engine::keys::{BIND_KEY, Bindings};

const PRACTICE_KEY: &str = "dr.practice.v1";

pub struct Prefs {
    pub difficulty: Difficulty,
    pub character: CharId,
    pub music_on: bool,
    pub sfx_on: bool,
    pub music_vol: f64,
    pub sfx_vol: f64,
    pub show_hitbox: bool,
    pub bindings: Bindings,
}

fn word<T: serde::de::DeserializeOwned>(stored: Option<String>) -> Option<T> {
    json::read(&json::write(&stored?)?)
}

impl Prefs {
    pub fn read(start: &Start) -> Self {
        let flag = |key: &str, otherwise: bool| start.read(key).map_or(otherwise, |v| v == "1");
        let volume = |key: &str, otherwise: f64| {
            start.read(key).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(otherwise)
        };
        Self {
            difficulty: word(start.read("dr.difficulty")).unwrap_or(Difficulty::Normal),
            character: word(start.read("dr.char")).unwrap_or(CharId::Bllm),
            music_on: flag("dr.musicOn", true),
            sfx_on: flag("dr.sfxOn", true),
            music_vol: volume("dr.musicVol", 0.6),
            sfx_vol: volume("dr.sfxVol", 0.7),
            show_hitbox: flag("dr.showHitbox", false),
            bindings: Bindings::read(start.read(BIND_KEY).as_deref()),
        }
    }
}

pub fn store_flag<M>(cx: &mut Cx<M>, key: &str, on: bool) {
    cx.store(key, if on { "1" } else { "0" });
}

pub fn store_volume<M>(cx: &mut Cx<M>, key: &str, value: f64) {
    cx.store(key, &kit::js::short(value));
}

pub fn best_key(character: CharId, difficulty: Difficulty) -> String {
    ["dr.hi.", character.word(), ".", difficulty.word()].concat()
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Tries {
    pub attempts: u32,
    pub captures: u32,
}

/// Spell practice's book: a card can be practised once a real run has met it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Practice {
    pub reached: BTreeMap<String, u8>,
    pub stats: BTreeMap<String, Tries>,
}

impl Practice {
    pub fn read(start: &Start) -> Self {
        start.read_json(PRACTICE_KEY).unwrap_or_default()
    }

    pub fn reach<M>(&mut self, target: Target, cx: &mut Cx<M>) {
        if self.reached.insert(target.id(), 1).is_none() {
            cx.store_json(PRACTICE_KEY, self);
        }
    }

    pub fn attempt<M>(&mut self, outcome: Outcome, cx: &mut Cx<M>) {
        let tries = self.stats.entry(outcome.target.id()).or_default();
        tries.attempts += 1;
        tries.captures += u32::from(outcome.captured);
        cx.store_json(PRACTICE_KEY, self);
    }
}
