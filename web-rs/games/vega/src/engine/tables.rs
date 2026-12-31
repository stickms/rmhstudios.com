//! The tables' shapes. `build.rs` includes this file too.

use kit::data::{List, Text};
use kit::names;
use serde::Deserialize;

names!(
    /// The instruments, in the order the formulary lists them.
    TowerType {
        Synapse = "SYNAPSE",
        Suppressor = "SUPPRESSOR",
        Cautery = "CAUTERY",
        Centrifuge = "CENTRIFUGE",
        Defibrillator = "DEFIBRILLATOR",
        Lobotomizer = "LOBOTOMIZER",
        Echo = "ECHO",
        Biobank = "BIOBANK",
    }
);

names!(
    /// The specimens, in the order the tables list them.
    EnemyType {
        Anxiety = "ANXIETY",
        Guilt = "GUILT",
        Fragment = "FRAGMENT",
        Depression = "DEPRESSION",
        Manic = "MANIC",
        Doubt = "DOUBT",
        Obsession = "OBSESSION",
        Paranoia = "PARANOIA",
        Dread = "DREAD",
        Patient = "PATIENT",
        Surgeon = "SURGEON",
        Specimen = "SPECIMEN",
    }
);

names!(MapId { Intake = "intake", Vault = "vault", Theatre = "theatre" });
names!(TargetMode { First = "first", Strong = "strong", Last = "last" });
names!(Kind { Kinetic = "kinetic", Chemical = "chemical", Thermal = "thermal", Electric = "electric" });
names!(Attack {
    Pulse = "pulse",
    Aura = "aura",
    Precision = "precision",
    Support = "support",
    Beam = "beam",
    Splash = "splash",
    Chain = "chain",
    Income = "income",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tier {
    pub cost: f64,
    pub range: f64,
    pub damage: f64,
    pub interval: f64,
    pub targets: Option<u32>,
    pub slow: Option<f64>,
    pub slow_time: Option<f64>,
    pub vulnerable: Option<f64>,
    pub burn_dps: Option<f64>,
    pub burn_time: Option<f64>,
    pub splash: Option<f64>,
    pub chains: Option<u32>,
    pub stun: Option<f64>,
    pub buff_damage: Option<f64>,
    pub buff_rate: Option<f64>,
    pub reveal: Option<bool>,
    pub execute: Option<f64>,
    pub income: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TowerDef {
    #[serde(rename = "type")]
    pub is: TowerType,
    pub kind: Option<Kind>,
    pub attack: Attack,
    pub pierce: Option<bool>,
    pub hits_cloaked: Option<bool>,
    pub default_target: TargetMode,
    pub tiers: List<Tier>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heal {
    pub radius: f64,
    pub pct: f64,
    pub every: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    #[serde(rename = "type")]
    pub is: EnemyType,
    pub count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    pub period: f64,
    pub ratio: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Brood {
    #[serde(rename = "type")]
    pub is: EnemyType,
    pub count: u32,
    pub every: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sever {
    pub radius: f64,
    pub time: f64,
    pub every: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Shed {
    pub speed_mul: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyDef {
    #[serde(rename = "type")]
    pub is: EnemyType,
    pub hp: f64,
    pub speed: f64,
    pub armor: f64,
    pub bounty: f64,
    pub leak: f64,
    pub threat: f64,
    pub shield: Option<f64>,
    pub regen: Option<f64>,
    pub cloaked: Option<bool>,
    pub heal: Option<Heal>,
    pub split: Option<Split>,
    pub burst: Option<Burst>,
    pub boss: Option<bool>,
    pub brood: Option<Brood>,
    pub sever: Option<Sever>,
    pub shed: Option<Shed>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub struct Waves {
    pub goal: i32,
    pub cap: i32,
    pub budget_base: f64,
    pub budget_per_wave: f64,
    pub gap: f64,
    pub group_gap: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub struct Economy {
    pub start_serum: f64,
    pub start_integrity: f64,
    pub clear_base: f64,
    pub clear_per_wave: f64,
    pub early_base: f64,
    pub early_per_wave: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MapDef {
    pub id: MapId,
    pub layout: List<Text>,
    pub hp: f64,
    pub score_mul: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE", deny_unknown_fields)]
pub struct Scoring {
    pub per_wave: f64,
    pub perfect_mul: f64,
    pub early_mul: f64,
    pub integrity_bonus: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rules {
    pub towers: List<TowerDef>,
    pub enemies: List<EnemyDef>,
    pub introduced: List<(EnemyType, i32)>,
    pub boss_cycle: List<EnemyType>,
    pub boss_every: i32,
    pub waves: Waves,
    pub hp: List<f64>,
    pub economy: Economy,
    pub maps: List<MapDef>,
    pub score: Scoring,
    pub sell_refund: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Palette {
    pub r#void: Text,
    pub tile: Text,
    pub tile_line: Text,
    pub tick: Text,
    pub label: Text,
    pub mint: Text,
    pub mint_dim: Text,
    pub white: Text,
    pub enamel: Text,
    pub enamel_shade: Text,
    pub ink: Text,
    pub blood: Text,
    pub blood_dark: Text,
    pub tissue: Text,
    pub tissue_edge: Text,
    pub thermal: Text,
    pub electric: Text,
    pub chemical: Text,
    pub sedative: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub body: Text,
    pub edge: Text,
    pub nucleus: Text,
    pub r: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Specimen {
    pub look: Look,
    pub safe: Look,
    pub glyph: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Looks {
    pub palette: Palette,
    pub safe: Palette,
    pub specimens: List<Specimen>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Achievement {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub coins: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Art {
    pub back: Text,
    pub back_hud: Text,
    pub speed: Text,
    pub muted: Text,
    pub sound: Text,
    pub manual: Text,
    pub pause: Text,
    pub close: Text,
    pub close_small: Text,
    pub backdrop: Text,
    pub maps: List<Text>,
    pub achievements: List<Achievement>,
}
