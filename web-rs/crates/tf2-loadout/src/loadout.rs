//! A loadout: what a class has in each of its slots, as it is saved, sent and kept in the browser.

use serde::{Deserialize, Serialize};

use crate::catalog::ItemSlot;
use crate::named::Named;

/// What the game has. The builder gives more, and says that the game would not.
pub const COSMETIC_SLOTS: usize = 3;
pub const MAX_COSMETIC_SLOTS: usize = 24;
pub const TAUNT_SLOTS: usize = 8;
/// A war paint's seed is up to this.
pub const MAX_SEED: i32 = 999_999_999;

/// Moves an unusual effect from where the game puts it, in parts of the item's size, and sizes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EffectPlacement {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s: Option<f64>,
}

/// The same with nothing left out.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Placement {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub s: f64,
}

/// Where the model and the effect say, at the size they say.
impl Default for Placement {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0, s: 1.0 }
    }
}

impl Placement {
    pub fn of(saved: Option<&EffectPlacement>) -> Self {
        let saved = saved.copied().unwrap_or_default();
        let fit = |v: Option<f64>, low: f64, high: f64, or: f64| {
            v.filter(|v| v.is_finite()).map_or(or, |v| v.clamp(low, high))
        };
        Self {
            x: fit(saved.x, -2.0, 2.0, 0.0),
            y: fit(saved.y, -2.0, 2.0, 0.0),
            z: fit(saved.z, -2.0, 2.0, 0.0),
            s: fit(saved.s, 0.25, 4.0, 1.0),
        }
    }

    /// Only what was moved, to be saved. None when nothing was.
    pub fn compact(self) -> Option<EffectPlacement> {
        let own = Self::default();
        let moved = |v: f64, own: f64| ((v - own).abs() > 1e-3).then(|| (v * 1000.0 + 0.5).floor() / 1000.0);
        let out = EffectPlacement {
            x: moved(self.x, own.x),
            y: moved(self.y, own.y),
            z: moved(self.z, own.z),
            s: moved(self.s, own.s),
        };
        (out != EffectPlacement::default()).then_some(out)
    }
}

/// What is in one slot. The numbers are the catalog's ids; `style` is a style's key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LoadoutEntry {
    pub item: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paint: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fx: Option<EffectPlacement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<i32>,
    /// A war paint, its wear (1 Factory New to 5 Battle Scarred) and its seed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wear: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub festive: Option<bool>,
    /// A killstreak kit, and its killstreaker, which needs one ([`crate::killstreak`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheen: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub streaker: Option<i32>,
}

impl LoadoutEntry {
    pub fn plain(item: i32) -> Self {
        Self { item, ..Self::default() }
    }
}

/// By slot: `primary`, `cosmetic1`, `taunt8`.
pub type LoadoutSlots = Named<LoadoutEntry>;

/// The first is 1.
pub fn cosmetic_key(number: usize) -> String {
    ["cosmetic", &number.to_string()].concat()
}
pub fn taunt_key(number: usize) -> String {
    ["taunt", &number.to_string()].concat()
}
pub fn taunt_keys() -> impl Iterator<Item = String> {
    (1..=TAUNT_SLOTS).map(taunt_key)
}

/// The cosmetic slots to show: `least`, or as many as the loadout uses, up to the most there are.
pub fn cosmetic_keys(slots: &LoadoutSlots, least: usize) -> Vec<String> {
    let number = |key: &str| {
        let digits = key.strip_prefix("cosmetic")?;
        let is = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        // One too long to read is past the most there are.
        is.then(|| digits.parse().unwrap_or(usize::MAX))
    };
    let highest = slots.iter().filter_map(|(key, _)| number(key)).max().unwrap_or(0);
    (1..=highest.max(least).min(MAX_COSMETIC_SLOTS)).map(cosmetic_key).collect()
}

/// Whether the slot `key` takes what the schema puts in `slot`. Hats and all else that is worn share theirs.
pub fn accepts(key: &str, slot: ItemSlot) -> bool {
    if key.starts_with("cosmetic") {
        slot.cosmetic()
    } else if key.starts_with("taunt") {
        slot == ItemSlot::Taunt
    } else {
        slot.word() == key
    }
}
