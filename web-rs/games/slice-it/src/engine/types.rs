//! The data shapes shared by the engine, the API and the hub (`types.ts`). Field names are the TypeScript's; an
//! optional field is left out when it is not there.

use kit::json::Raw;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use super::constants::{Difficulty, HitResult, SliceType};

/// One note in a chart. `hit` and `hit_time` are of a run, never stored.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Slice {
    pub id: String,
    /// Seconds from the start of the track.
    pub time: f64,
    #[serde(rename = "type")]
    pub kind: SliceType,
    /// LONG notes only: how long it is held, seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// 0 top or left, 1 bottom or right.
    pub lane: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_multiplier: Option<f64>,
    /// Beat subdivision: 1 on the beat, 2 eighth, 3 triplet, 4 sixteenth.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quant: Option<f64>,
    /// `low`, `mid` or `high`: the register of the attack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit: Option<bool>,
    /// `performance.now()` when it was resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hit_time: Option<f64>,
}

/// A chart's notes: one list (old charts), or one for each difficulty, in the order the chart has them.
#[derive(Clone, Debug, PartialEq)]
pub enum Slices {
    Flat(Vec<Slice>),
    Tiers(Vec<(String, Vec<Slice>)>),
}

impl Default for Slices {
    fn default() -> Self {
        Self::Flat(Vec::new())
    }
}

impl Slices {
    pub fn tier(&self, name: &str) -> Option<&Vec<Slice>> {
        match self {
            Self::Flat(_) => None,
            Self::Tiers(all) => all.iter().find(|(had, _)| had == name).map(|(_, list)| list),
        }
    }
}

impl Serialize for Slices {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Flat(list) => list.serialize(to),
            Self::Tiers(all) => to.collect_map(all.iter().map(|(name, list)| (name, list))),
        }
    }
}

/// The notes by difficulty, as they are written.
struct Tiers(Vec<(String, Vec<Slice>)>);

impl<'de> Deserialize<'de> for Tiers {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Tiers;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("notes")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Tiers, A::Error> {
                let mut all = Vec::new();
                while let Some(name) = map.next_key::<String>()? {
                    let list = map.next_value::<Vec<Slice>>()?;
                    all.push((name, list));
                }
                Ok(Tiers(all))
            }
        }
        from.deserialize_map(All)
    }
}

/// The notes as they come from a server or a test: a list or an object. Neither kit's reader nor a derive can tell them
/// apart without reading the value twice.
impl<'de> Deserialize<'de> for Slices {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let raw = Raw::deserialize(from)?;
        let text = raw.0.trim_start();
        let read = if text.starts_with('[') {
            kit::json::read(text).map(Self::Flat)
        } else {
            kit::json::read::<Tiers>(text).map(|tiers| Self::Tiers(tiers.0))
        };
        read.ok_or_else(|| D::Error::custom("notes"))
    }
}

/// A chart. `slices` in either of the two shapes the database has (`resolve_slices` knows the difference).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BeatMap {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incompatible: Option<Vec<Incompatible>>,
    pub id: String,
    pub name: String,
    pub artist: String,
    pub audio_url: String,
    pub bpm: f64,
    pub slices: Slices,
    /// Which analyser made it; none for the old one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis_version: Option<f64>,
}

/// A modifier a chart says it does not survive.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Incompatible {
    pub key: String,
    pub reason: String,
}

/// The run's settings, chosen here and checked by the server. The six optional ones are absent from old blobs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Modifiers {
    pub invisible: bool,
    /// Playback rate. Below 1 is unranked.
    pub speed: f64,
    pub sudden_death: bool,
    pub bombs: bool,
    pub switching: bool,
    pub spin: bool,
    pub strict_timing: bool,
    pub one_track: bool,
    pub health_gauge: bool,
    pub difficulty: Difficulty,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lenient_timing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perfectionist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_fail: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assist: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub s_random: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tap_holds: Option<bool>,
}

/// What a blob that says nothing is: every flag off and no optional one there. `DEFAULT_MODIFIERS` is another thing
/// (`modifiers.rs`), which has them all.
impl Default for Modifiers {
    fn default() -> Self {
        Self {
            invisible: false,
            speed: 1.0,
            sudden_death: false,
            bombs: false,
            switching: false,
            spin: false,
            strict_timing: false,
            one_track: false,
            health_gauge: false,
            difficulty: Difficulty::Normal,
            lenient_timing: None,
            perfectionist: None,
            no_fail: None,
            assist: None,
            s_random: None,
            tap_holds: None,
        }
    }
}

/// How many of each judgement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE", default)]
pub struct Judgements {
    pub marvelous: u32,
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub bad: u32,
    pub miss: u32,
}

impl Judgements {
    pub fn get(&self, result: HitResult) -> u32 {
        match result {
            HitResult::Marvelous => self.marvelous,
            HitResult::Perfect => self.perfect,
            HitResult::Great => self.great,
            HitResult::Good => self.good,
            HitResult::Bad => self.bad,
            HitResult::Miss => self.miss,
            HitResult::None => 0,
        }
    }

    pub fn count(&mut self, result: HitResult) {
        match result {
            HitResult::Marvelous => self.marvelous += 1,
            HitResult::Perfect => self.perfect += 1,
            HitResult::Great => self.great += 1,
            HitResult::Good => self.good += 1,
            HitResult::Bad => self.bad += 1,
            HitResult::Miss => self.miss += 1,
            HitResult::None => {}
        }
    }
}

/// Which fail condition ended a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailReason {
    Health,
    Perfectionist,
}

/// The tally of a run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStats {
    pub score: f64,
    pub max_combo: u32,
    /// 0 to 1.
    pub accuracy: f64,
    pub notes_resolved: u32,
    pub judgements: Judgements,
    pub health: f64,
    pub gauge_broken: bool,
    pub failed: bool,
    pub fail_reason: Option<FailReason>,
    pub is_full_combo: bool,
    pub is_perfect: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Uploader {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

/// A song as the API gives it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SliceSong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub description: Option<String>,
    /// Seconds.
    pub duration: f64,
    pub bpm: f64,
    pub cover_url: Option<String>,
    pub audio_url: String,
    pub uploader: Uploader,
    pub is_owner: bool,
    pub plays: f64,
    pub like_count: f64,
    pub score_count: f64,
    pub comment_count: f64,
    pub is_liked: bool,
    pub user_plays: f64,
    pub lamp: Lamp,
    /// By difficulty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lamp_by_difficulty: Option<LampByDifficulty>,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview_start: Option<f64>,
    /// Only on the single-song read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis_data: Option<BeatMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_token: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LampByDifficulty {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub easy: Option<Lamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal: Option<Lamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hard: Option<Lamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expert: Option<Lamp>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongPage {
    pub songs: Vec<SliceSong>,
    pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LeaderboardEntry {
    pub rank: u32,
    pub user_id: String,
    pub username: String,
    /// None for a guest and for an account with no handle: no player address is built from `username`.
    pub handle: Option<String>,
    pub image: Option<String>,
    pub score: f64,
    pub max_combo: f64,
    pub accuracy: Option<f64>,
    pub speed_mod: f64,
    pub modifiers: Option<Modifiers>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
    /// `none`, `standard` or `challenge`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_pool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_full_combo: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_perfect: Option<bool>,
    pub achieved_at: Option<String>,
    pub is_self: bool,
}

/// The standing on one chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lamp {
    #[default]
    None,
    Failed,
    Cleared,
    Fc,
    Perfect,
}
