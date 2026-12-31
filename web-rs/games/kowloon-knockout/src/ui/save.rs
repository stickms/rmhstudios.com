//! What this device keeps, under the React page's keys and as it writes them.

use kit::{Cx, Start};
use serde::{Deserialize, Serialize};

use crate::engine::{DEFAULT_MODEL, model};

pub const MODEL: &str = "kk-fighter-model";
/// zustand's `persist`: `{"state":{…},"version":0}`.
pub const GRAPHICS: &str = "kk-graphics";
pub const HAND: &str = "kk-hand";

pub const PRESETS: [(&str, &str, &str); 5] = [
    ("auto", "quality-auto", "Auto"),
    ("ultra", "quality-ultra", "Ultra"),
    ("high", "quality-high", "High"),
    ("medium", "quality-medium", "Medium"),
    ("low", "quality-low", "Low"),
];
pub const MENU_FIGHTERS: [(&str, &str, &str); 4] = [
    ("auto", "menu-fighters-auto", "Auto"),
    ("smooth", "menu-fighters-smooth", "Smooth"),
    ("pixel", "menu-fighters-pixel", "Pixel"),
    ("off", "menu-fighters-off", "Off"),
];

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Graphics {
    pub preference: String,
    pub menu_fighters: String,
}

impl Default for Graphics {
    fn default() -> Self {
        Self { preference: "auto".to_owned(), menu_fighters: "auto".to_owned() }
    }
}

#[derive(Deserialize, Serialize)]
struct Persisted {
    state: Graphics,
    #[serde(default)]
    version: u32,
}

pub fn read_model(start: &Start) -> &'static str {
    &model(start.read(MODEL).as_deref().unwrap_or(DEFAULT_MODEL)).id
}

/// A value that cannot be read is left as it is until the reader chooses anew.
pub fn read_graphics(start: &Start) -> Graphics {
    start.read_json::<Persisted>(GRAPHICS).map(|kept| kept.state).unwrap_or_default()
}

pub fn write_graphics<M>(graphics: &Graphics, cx: &mut Cx<M>) {
    cx.store_json(GRAPHICS, &Persisted { state: graphics.clone(), version: 0 });
}

pub fn read_left(start: &Start) -> bool {
    start.read(HAND).as_deref() == Some("left")
}
