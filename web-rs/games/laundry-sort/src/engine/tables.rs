//! The shapes of `data/*.json` (`tables.ts`). The build reads them with these too.

use kit::data::{List, Map, Text};
use kit::names;
use serde::Deserialize;

names! {
    /// How fast the laundry comes.
    Difficulty { Relaxed = "relaxed", Standard = "standard", Frantic = "frantic" }
}
names! {
    /// The mark a wash carries besides its colour.
    Weave { Solid = "solid", Stripe = "stripe", Check = "check", Dot = "dot" }
}
names! { Kind { Shirt = "shirt", Pants = "pants", Towel = "towel", Sock = "sock" } }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Arena {
    pub half_width: f64,
    pub half_depth: f64,
    pub floor_y: f64,
    pub spawn_y: f64,
    pub kill_y: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bin {
    pub count: usize,
    pub outer_width: f64,
    pub height: f64,
    pub depth: f64,
    pub wall_thickness: f64,
    pub gap: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub position: [f64; 3],
    pub target: [f64; 3],
    pub fov: f64,
    pub near: f64,
    pub far: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Wash {
    pub id: Text,
    pub label_key: Text,
    pub hex: Text,
    pub weave: Weave,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Score {
    pub correct: i32,
    pub wrong: i32,
    pub combo_step: f64,
    pub max_combo_steps: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tuning {
    pub id: Difficulty,
    pub start_interval: f64,
    pub end_interval: f64,
    pub start_batch: f64,
    pub end_batch: f64,
}

/// A cut: a grid of `cols` by `rows`, and where of it there is cloth.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cut {
    pub id: Kind,
    pub weight: f64,
    pub cols: usize,
    pub rows: usize,
    pub spacing: f64,
    pub drag: f64,
    pub thickness: f64,
    pub cut: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    pub substeps: usize,
    pub max_ticks_per_frame: i32,
    pub arena: Arena,
    pub bin: Bin,
    pub camera: Camera,
    pub washes: List<Wash>,
    pub score: Score,
    pub durations: List<i32>,
    pub difficulties: List<Tuning>,
    pub max_live_garments: usize,
    pub score_publish_ms: f64,
    pub untimed_schedule_sec: f64,
    pub kinds: List<Cut>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub icons: Map<Text>,
    pub marks: List<Text>,
}
