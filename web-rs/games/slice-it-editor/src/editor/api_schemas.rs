//! The chart API's shapes (`api-schemas.ts`). The bounds are applied by the server.

use serde::{Deserialize, Serialize};

use super::types::{Difficulty, Slice, SvPoint, TimingPoint};

pub const MAX_LANE: i32 = 5;
pub const MAX_NOTES_PER_CHART: usize = 18_000;
pub const REVISION_LABEL_MAX: usize = 120;
pub const MAX_SONG_DURATION_SEC: f64 = 900.0;

kit::names!(RevisionKind { Autosave = "autosave", Manual = "manual", Publish = "publish" });

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartDto {
    pub id: String,
    pub song_id: String,
    pub author_id: String,
    pub difficulty: Difficulty,
    pub keys: i32,
    pub name: String,
    pub status: String,
    pub rating: Option<f64>,
    pub is_generated: bool,
    pub generator_version: Option<f64>,
    pub chart_hash: String,
    pub updated_at: String,
    pub notes: Option<Vec<Slice>>,
    pub timing_points: Option<Vec<TimingPoint>>,
    pub sv_points: Option<Vec<SvPoint>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MissBucket {
    /// Seconds.
    pub from: f64,
    pub to: f64,
    pub attempts: f64,
    pub misses: f64,
    pub rate: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MissNote {
    pub note_ms: f64,
    pub rate: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartMissesDto {
    pub chart_hash: String,
    pub sampled_runs: f64,
    pub buckets: Vec<MissBucket>,
    pub notes: Vec<MissNote>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartRevisionDto {
    pub id: String,
    pub kind: String,
    pub label: Option<String>,
    pub note_count: f64,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartRevisionDetailDto {
    pub id: String,
    pub kind: String,
    pub label: Option<String>,
    pub created_at: String,
    pub notes: Vec<Slice>,
}
