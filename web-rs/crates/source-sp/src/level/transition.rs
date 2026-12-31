//! `level/transition.ts`: what a map hands to the next one (CChangeLevel). The player and the entities in the
//! landmark's transition volume keep their place relative to the landmark. Plain data in the TypeScript's
//! JSON, so that a level started in one edition goes on in the other.

use serde::{Deserialize, Serialize};
use source_formats::math::Vec3;
use std::collections::BTreeMap;

/// A vector as the TypeScript writes it.
pub(crate) mod xyz {
    use super::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Default, Deserialize, Serialize)]
    #[serde(default)]
    struct Xyz {
        x: f64,
        y: f64,
        z: f64,
    }

    pub fn serialize<S: Serializer>(v: &Vec3, s: S) -> Result<S::Ok, S::Error> {
        Xyz { x: v.x, y: v.y, z: v.z }.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
        Xyz::deserialize(d).map(|v| Vec3::new(v.x, v.y, v.z))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CarriedGun {
    pub can_fire1: bool,
    pub can_fire2: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CarriedPlayer {
    /// origin − landmark.origin in the old map.
    #[serde(with = "xyz")]
    pub offset: Vec3,
    #[serde(with = "xyz")]
    pub velocity: Vec3,
    #[serde(with = "xyz")]
    pub eye_angles: Vec3,
    pub ducked: bool,
    pub health: f64,
    pub armor: f64,
    pub has_suit: bool,
    pub suit_power: f64,
    pub flashlight: bool,
    /// Portal's gun and which portals it fires.
    pub portalgun: Option<CarriedGun>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CarriedEntity {
    pub classname: String,
    pub targetname: String,
    pub globalname: String,
    pub model: String,
    #[serde(with = "xyz")]
    pub offset: Vec3,
    #[serde(with = "xyz")]
    pub angles: Vec3,
    #[serde(with = "xyz")]
    pub velocity: Vec3,
    #[serde(with = "xyz")]
    pub angular_velocity: Vec3,
    pub skin: f64,
    /// The lump's keys, outputs too, to make it again.
    pub keyvalues: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TransitionData {
    pub from_map: String,
    pub to_map: String,
    pub landmark: String,
    pub player: CarriedPlayer,
    pub entities: Vec<CarriedEntity>,
    pub globals: BTreeMap<String, f64>,
}
