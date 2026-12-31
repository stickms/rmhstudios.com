//! What the arcade's and the battle pass's endpoints check against, as the build knows it (`scripts/web-rs/arcade-lists.ts`).

use std::collections::HashMap;

use crate::js::Json;

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArcadeLists {
    /// The challenges a day picks three of (`POOL`).
    pub challenges: Vec<Challenge>,
    /// The games a seeded run can be of, in the order the daily mutator takes them.
    pub seeded: Vec<Seeded>,
    /// The most one sorted garment of Laundry Sort can be worth.
    pub laundry_ceiling: f64,
    /// The assists a game honours, where it does not honour all (`HONOURED_SETTINGS`).
    pub honoured_assists: HashMap<String, Vec<String>>,
    pub paths: Vec<GamePath>,
    pub battle_pass: BattlePass,
}

#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattlePass {
    pub min_scale: f64,
    pub max_scale: f64,
    /// The XP each tier costs before the season's scale.
    pub costs: Vec<f64>,
    pub seasons: Vec<Season>,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    pub id: String,
    pub number: i64,
    pub name: String,
    pub starts_at: crate::js::At,
    pub ends_at: crate::js::At,
    pub premium_price: i64,
    pub rewards: Vec<Rewards>,
}

#[derive(Clone, serde::Deserialize)]
pub struct Rewards {
    pub free: Json,
    pub premium: Json,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Challenge {
    pub game: String,
    pub title: String,
    pub metric: String,
    pub target: f64,
    pub xp: i64,
    pub coins: i64,
}

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seeded {
    pub id: String,
    pub max_score: i64,
    pub min_duration_ms: i64,
    pub modifiers: Vec<Modifier>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Modifier {
    pub id: String,
    pub label: String,
    pub options: Json,
}

#[derive(Clone, serde::Deserialize)]
pub struct GamePath {
    pub id: String,
    pub href: String,
}
