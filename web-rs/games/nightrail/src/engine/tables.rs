//! The shapes of `data/*.json`. `build.rs` reads them, so this file names nothing of the crate.

use kit::data::{List, Text};
use kit::names;
use serde::Deserialize;

names! {
    /// What a thing on the track does when the train reaches it.
    FeatureKind {
        Barrier = "barrier",
        Gap = "gap",
        Freight = "freight",
        Ceiling = "ceiling",
        Grindrail = "grindrail",
        Kicker = "kicker",
        Charm = "charm",
        Boostpad = "boostpad",
        Checkpoint = "checkpoint",
    }
}

names! {
    /// The eight trick inputs.
    Direction {
        Up = "up",
        Down = "down",
        Left = "left",
        Right = "right",
        UpLeft = "upLeft",
        UpRight = "upRight",
        DownLeft = "downLeft",
        DownRight = "downRight",
    }
}

names! {
    /// The scenery built along a line.
    Scenery {
        Harbor = "harbor",
        City = "city",
        Viaduct = "viaduct",
        Tunnel = "tunnel",
        Skybridge = "skybridge",
    }
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize)]
pub struct Spin {
    pub pitch: f64,
    pub yaw: f64,
    pub roll: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrickDef {
    pub direction: Direction,
    pub name: Text,
    pub points: f64,
    /// Seconds of air it needs.
    pub duration: f64,
    pub spin: Spin,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub length: f64,
    /// Radians per metre; negative is left.
    pub curvature: f64,
    pub grade: f64,
    pub bank: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FeatureDef {
    pub id: u32,
    pub kind: FeatureKind,
    pub s: f64,
    pub length: f64,
    /// Empty means every rail.
    pub rails: List<u32>,
    pub clearance: f64,
    pub closing_speed: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Visuals {
    pub sky_top: Text,
    pub sky_bottom: Text,
    pub horizon: Text,
    pub fog_color: Text,
    pub fog_near: f64,
    pub fog_far: f64,
    pub rail_color: Text,
    pub sleeper_color: Text,
    pub structure_color: Text,
    pub accent: Text,
    pub accent2: Text,
    pub neon: f64,
    pub ambient: f64,
    pub key_light: f64,
    pub key_color: Text,
    pub stars: bool,
    pub rain: f64,
    pub wetness: f64,
    pub scenery: Scenery,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Level {
    pub id: u8,
    pub name: Text,
    pub subtitle: Text,
    pub rails: u32,
    pub target_speed: f64,
    pub max_speed: f64,
    pub cargo: i32,
    pub par_time: f64,
    pub rank_thresholds: [f64; 4],
    pub segments: List<Segment>,
    pub features: List<FeatureDef>,
    pub visuals: Visuals,
}
