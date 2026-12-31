//! The shapes of `data/scene.json`, which `build.rs` reads too.

use kit::data::{List, Text};
use serde::Deserialize;

pub type V = [f64; 3];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hips {
    pub rot: Option<V>,
    pub pos: Option<V>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limb {
    pub upper: Option<V>,
    pub lower: Option<V>,
    pub foot: Option<V>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pose {
    pub hips: Option<Hips>,
    pub spine: Option<V>,
    pub chest: Option<V>,
    pub neck: Option<V>,
    pub head: Option<V>,
    #[serde(rename = "shoulderL")]
    pub shoulder_l: Option<V>,
    #[serde(rename = "shoulderR")]
    pub shoulder_r: Option<V>,
    #[serde(rename = "armL")]
    pub arm_l: Option<Limb>,
    #[serde(rename = "armR")]
    pub arm_r: Option<Limb>,
    #[serde(rename = "legL")]
    pub leg_l: Option<Limb>,
    #[serde(rename = "legR")]
    pub leg_r: Option<Limb>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub t: f64,
    pub pose: Pose,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipDef {
    pub key: Text,
    pub file: Text,
    #[serde(rename = "loop")]
    pub loops: bool,
    pub fade: f64,
    pub duration: f64,
    pub frames: List<Frame>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beat {
    pub attacker: u8,
    pub punch: Text,
    pub reaction: Text,
    pub length: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub state: Text,
    pub punch: Option<Text>,
    pub length: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub clips: List<ClipDef>,
    pub glyphs: List<List<[i32; 4]>>,
    pub duel: List<Beat>,
    pub preview: List<Segment>,
    pub builder: u32,
}
