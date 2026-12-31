//! `public/dream-rift/manifest.json`: the sheets and tracks that stand in for what is drawn and played by code.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sheet {
    pub url: String,
    pub frame_w: f64,
    pub frame_h: f64,
    #[serde(default)]
    pub idle: Vec<u32>,
    #[serde(default)]
    pub left: Vec<u32>,
    #[serde(default)]
    pub right: Vec<u32>,
    #[serde(default)]
    pub frames: Vec<u32>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Sprites {
    pub players: BTreeMap<String, Sheet>,
    pub bosses: BTreeMap<String, Sheet>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub music: BTreeMap<String, String>,
    pub sprites: Sprites,
}

pub fn read(text: &str) -> Option<Manifest> {
    kit::json::read(text)
}
