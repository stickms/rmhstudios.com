//! The shapes of the game's data (`tables.ts` writes them). A field the TypeScript gains stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub id: Text,
    pub name: Text,
    pub tagline: Text,
    pub verb: Text,
    pub icon: Text,
    pub base_cost: f64,
    pub base_jps: f64,
    pub minigame: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceCount {
    pub id: Text,
    pub count: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceFactor {
    pub id: Text,
    pub factor: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Synergy {
    pub boosted: Text,
    pub from: Text,
    pub factor: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unlock {
    pub source: Option<SourceCount>,
    pub joy: Option<f64>,
    pub lifetime_joy: Option<f64>,
    pub trophies: Option<f64>,
    pub touches: Option<f64>,
    pub requires: Option<Text>,
    pub rapture: Option<f64>,
    pub ascensions: Option<f64>,
    pub source_levels: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Blessing {
    pub id: Text,
    pub name: Text,
    pub flavor: Text,
    pub icon: Text,
    pub kind: Text,
    pub cost: f64,
    pub unlock: Unlock,
    pub source_multiplier: Option<SourceFactor>,
    pub global_multiplier: Option<f64>,
    pub touch_flat: Option<f64>,
    pub touch_multiplier: Option<f64>,
    #[serde(rename = "touchShareOfJps")]
    pub touch_share_of_jps: Option<f64>,
    pub acolyte_from_congregation: Option<f64>,
    pub devotion_factor: Option<f64>,
    pub synergy: Option<Synergy>,
    pub halo_potency: Option<f64>,
    pub halo_frequency: Option<f64>,
    pub halo_patience: Option<f64>,
    pub sinner_yield: Option<f64>,
    pub sinner_appetite: Option<f64>,
    pub rapture_stage: Option<f64>,
    pub manna_speed: Option<f64>,
    pub vigil_efficiency: Option<f64>,
    pub vigil_hours: Option<f64>,
    pub grace_share: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Legacy {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub icon: Text,
    pub cost: f64,
    pub tier: u32,
    pub requires: Option<List<Text>>,
    pub global_multiplier: Option<f64>,
    pub touch_multiplier: Option<f64>,
    pub grace_share: Option<f64>,
    pub kept_blessings: Option<f64>,
    pub kept_globes: Option<f64>,
    pub starting_joy: Option<f64>,
    pub starting_acolytes: Option<f64>,
    pub vigil_efficiency: Option<f64>,
    pub vigil_hours: Option<f64>,
    pub manna_speed: Option<f64>,
    pub halo_frequency: Option<f64>,
    pub halo_potency: Option<f64>,
    pub keeps_minigames: Option<bool>,
    pub grace_gain: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trophy {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub flavor: Text,
    pub secret: Option<bool>,
    pub shadow: Option<bool>,
    /// Counts toward Devotion.
    pub devout: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Globe {
    pub index: u32,
    pub name: Text,
    pub tagline: Text,
    pub cost: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timed {
    pub multiplier: f64,
    pub seconds: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Gift {
    pub joy_share: f64,
    pub rate_seconds: f64,
    pub flat: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Congregation {
    pub per_source: f64,
    pub seconds: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Toll {
    pub joy_share: f64,
    pub rate_seconds: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub id: Text,
    pub name: Text,
    pub icon: Text,
    pub note: Text,
    pub weight: f64,
    pub kind: Text,
    pub jps: Option<Timed>,
    pub touch: Option<Timed>,
    pub gift: Option<Gift>,
    pub storm: Option<u32>,
    pub congregation: Option<Congregation>,
    pub toll: Option<Toll>,
    pub manna: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlantEffect {
    pub jps_multiplier: Option<f64>,
    pub touch_multiplier: Option<f64>,
    pub halo_frequency: Option<f64>,
    pub manna_speed: Option<f64>,
    pub sinner_yield: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crossbreed {
    pub from: List<Text>,
    pub chance: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Seed {
    pub id: Text,
    pub name: Text,
    pub icon: Text,
    pub description: Text,
    pub tick_seconds: f64,
    pub cost_seconds: f64,
    pub yield_seconds: f64,
    pub effect: Option<PlantEffect>,
    pub crossbreed: Option<List<Crossbreed>>,
    pub starter: Option<bool>,
    pub bane: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Soil {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub icon: Text,
    pub speed: f64,
    pub fertility: f64,
    #[serde(rename = "yield")]
    pub harvest: f64,
    pub requires_level: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaintEffect {
    pub description: Text,
    pub jps_multiplier: Option<f64>,
    pub touch_multiplier: Option<f64>,
    pub halo_frequency: Option<f64>,
    pub halo_potency: Option<f64>,
    pub manna_speed: Option<f64>,
    pub sinner_yield: Option<f64>,
    pub garden_speed: Option<f64>,
    pub grace_gain: Option<f64>,
    pub jps_penalty: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saint {
    pub id: Text,
    pub name: Text,
    pub epithet: Text,
    pub icon: Text,
    pub effects: List<SaintEffect>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Good {
    pub id: Text,
    pub name: Text,
    pub symbol: Text,
    pub source: Text,
    pub base_price: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Prayer {
    pub id: Text,
    pub name: Text,
    pub icon: Text,
    pub description: Text,
    pub cost_flat: f64,
    pub cost_share: f64,
    pub backfire: f64,
    pub requires_level: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MannaKind {
    pub id: Text,
    pub name: Text,
    pub icon: Text,
    pub note: Text,
    #[serde(rename = "yield")]
    pub loaves: f64,
    pub weight: f64,
    pub duration: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlessingKind {
    pub id: Text,
    pub label: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VigilRung {
    pub efficiency: f64,
    pub hours: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct World {
    pub globes: List<Globe>,
    pub halos: List<Outcome>,
    pub seeds: List<Seed>,
    pub soils: List<Soil>,
    pub saints: List<Saint>,
    pub stall_share: List<f64>,
    pub stall_names: List<Text>,
    pub goods: List<Good>,
    pub prayers: List<Prayer>,
    pub manna: List<MannaKind>,
    pub blessing_kinds: List<BlessingKind>,
    pub own_tiers: List<f64>,
    pub joy_tiers: List<f64>,
    /// `LEGACY_VIGIL` of `tick.ts`, by rung.
    pub vigil: kit::data::Map<VigilRung>,
}
