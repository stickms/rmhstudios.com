//! `solo/solo-log.ts`.

use serde::{Deserialize, Serialize};

use super::types::Rec;

pub const SOLO_LOG_VERSION: f64 = 1.0;
pub const SEV_INPUT: f64 = 0.0;
pub const SEV_PICK: f64 = 1.0;
pub const SEV_REROLL: f64 = 2.0;
pub const SEV_BANISH: f64 = 3.0;
pub const SEV_VIEWPORT: f64 = 4.0;
pub const MIN_VIEWPORT: f64 = 200.0;
pub const MAX_VIEWPORT: f64 = 6144.0;
pub const KEY_UP: u32 = 1;
pub const KEY_DOWN: u32 = 2;
pub const KEY_LEFT: u32 = 4;
pub const KEY_RIGHT: u32 = 8;
/// Copy `META_STAT_KEYS` here.
pub fn meta_stat_keys() -> &'static [&'static str] {
    todo!()
}

/// `stats` is serialized by `Rec` and read back as pairs: give it a `Deserialize` when porting `check_loadout`.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloLoadout {
    pub rerolls: f64,
    pub banishes: f64,
    pub revival: f64,
    pub extra_choice: bool,
    pub catalyst_affinity: f64,
    pub greed: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<Rec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoloEnd {
    Dead,
    Victory,
    Quit,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloLog {
    pub v: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sim: Option<f64>,
    pub seed: f64,
    pub class_id: String,
    pub double_time: bool,
    pub loadout: SoloLoadout,
    pub vw: f64,
    pub vh: f64,
    pub steps: f64,
    pub end: SoloEnd,
    pub ev: Vec<f64>,
}

#[derive(Clone, Copy, Debug)]
pub enum SoloEventKind {
    Input { mdx: f64, mdy: f64, keys: u32 },
    Pick { choice: usize },
    Reroll,
    Banish { index: usize },
    Viewport { w: f64, h: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct SoloEvent {
    pub tick: u32,
    pub kind: SoloEventKind,
}

pub fn quantise_stick(v: f64) -> f64 {
    todo!()
}
pub fn clamp_viewport(n: f64) -> f64 {
    todo!()
}

#[derive(Clone, Debug, Default)]
pub struct SoloRecorder {
    pub ev: Vec<f64>,
    pub last_vw: f64,
    pub last_vh: f64,
    /// The last input written (add the TypeScript's private fields as needed).
    pub last_input: Option<(f64, f64, u32)>,
}

impl SoloRecorder {
    pub fn new(vw: f64, vh: f64) -> Self {
        todo!()
    }
    pub fn input(&mut self, tick: u32, mdx: f64, mdy: f64, keys: u32) {
        todo!()
    }
    pub fn pick(&mut self, tick: u32, choice: usize) {
        todo!()
    }
    pub fn reroll(&mut self, tick: u32) {
        todo!()
    }
    pub fn banish(&mut self, tick: u32, index: usize) {
        todo!()
    }
    pub fn viewport(&mut self, tick: u32, w: f64, h: f64) {
        todo!()
    }
}

/// `checkSoloLog`, from the JSON. Err is the TypeScript's reason.
pub fn check_solo_log(raw: &str) -> Result<(SoloLog, Vec<SoloEvent>), &'static str> {
    todo!()
}
