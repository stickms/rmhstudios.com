//! The shapes of `data/*.json`, which `tables.ts` writes from the TypeScript engine.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Sun {
    pub color: Text,
    pub size: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Visuals {
    pub sky_top: Text,
    pub sky_bottom: Text,
    pub horizon: Text,
    pub sun: Option<Sun>,
    pub road_color: Text,
    pub lane_color: Text,
    pub lane_glow: f64,
    pub shoulder_color: Text,
    pub guardrail_color: Text,
    pub fog_color: Text,
    pub fog_near: f64,
    pub fog_far: f64,
    pub ambient: f64,
    pub key_light: f64,
    pub key_color: Text,
    pub roadside: Text,
    pub accent: Text,
    pub accent2: Text,
    pub neon: f64,
    pub stars: bool,
    pub rain: f64,
    pub wetness: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Level {
    pub id: u8,
    pub name: Text,
    pub subtitle: Text,
    pub lanes: i32,
    pub base_spawn_rate: f64,
    pub max_spawn_rate: f64,
    #[serde(rename = "minTTI")]
    pub min_tti: f64,
    pub close_call_radius_multiplier: f64,
    pub hp: i32,
    pub grip_enabled: bool,
    pub headlights_enabled: bool,
    pub visuals: Visuals,
}

kit::names! {
    /// `ObstacleType`.
    #[derive(Default)]
    Kind {
        #[default]
        Cone = "cone",
        Barrier = "barrier",
        TrafficSlow = "traffic_slow",
        TrafficLaneChange = "traffic_lane_change",
        TrafficAggressive = "traffic_aggressive",
        TrafficTruck = "traffic_truck",
        Puddle = "puddle",
        HydroStrip = "hydro_strip",
        Debris = "debris",
        BoostPad = "boost_pad",
        AbilitySlowdown = "ability_slowdown",
    }
}

kit::names! {
    /// `TrafficBehavior`.
    #[derive(Default)]
    Behavior {
        #[default]
        KeepLane = "keep_lane",
        Drift = "drift",
        SignalAndChange = "signal_and_change",
        ChaseBias = "chase_bias",
        Weave = "weave",
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Template {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub width: f64,
    pub height: f64,
    pub length: f64,
    pub color: Text,
    pub damage: i32,
    pub is_traffic: bool,
    pub behavior: Behavior,
    pub speed_factor: f64,
    pub grip_penalty: f64,
    pub drift_impulse: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Entry {
    pub key: Text,
    pub weight: f64,
    #[serde(default)]
    pub min_distance: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paints {
    pub traffic: List<Text>,
    pub truck: List<Text>,
}

/// The React page's icons as markup, with `@class@` where the class goes.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Icons {
    pub arrow_left: Text,
    pub camera: Text,
    pub check: Text,
    pub compass: Text,
    pub copy: Text,
    pub crown: Text,
    pub download: Text,
    pub eye: Text,
    pub ghost: Text,
    pub glasses: Text,
    pub link: Text,
    pub lock: Text,
    pub log_out: Text,
    pub palette: Text,
    pub pause: Text,
    pub play: Text,
    pub rotate: Text,
    pub send: Text,
    pub share: Text,
    pub trophy: Text,
    pub users: Text,
    pub x: Text,
}
