//! Replay capture: what the engine judges as the shared schema stores it (`replay.ts`, `lib/game/replay.ts`).

use serde::{Deserialize, Serialize};

use super::chart::chart_seed;
use super::constants::{Difficulty, HitResult};
use super::types::Modifiers;

kit::names!(
    /// The schema's four judgements.
    ReplayJudgment { Perfect = "perfect", Great = "great", Good = "good", Miss = "miss" }
);

/// The cap on a log (`SLICE_IT_MAX_INPUTS`).
pub const REPLAY_MAX_INPUTS: usize = 20_000;

/// None for what is not recorded.
pub fn judgment_of(result: HitResult) -> Option<ReplayJudgment> {
    Some(match result {
        HitResult::Marvelous | HitResult::Perfect => ReplayJudgment::Perfect,
        HitResult::Great => ReplayJudgment::Great,
        HitResult::Good | HitResult::Bad => ReplayJudgment::Good,
        HitResult::Miss => ReplayJudgment::Miss,
        HitResult::None => return None,
    })
}

/// For playback: never MARVELOUS or BAD, which the log does not tell apart.
pub fn hit_result_of(judgment: ReplayJudgment) -> HitResult {
    match judgment {
        ReplayJudgment::Perfect => HitResult::Perfect,
        ReplayJudgment::Great => HitResult::Great,
        ReplayJudgment::Good => HitResult::Good,
        ReplayJudgment::Miss => HitResult::Miss,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayInput {
    /// Milliseconds into the track.
    pub t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    pub judgment: ReplayJudgment,
}

/// The chart and judgement settings a replay carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReplayMods {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bombs: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switching: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub one_track: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict_timing: Option<bool>,
}

/// `SliceItReplay`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Replay {
    pub track: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mods: Option<ReplayMods>,
    pub inputs: Vec<ReplayInput>,
}

/// FNV-1a of the chart's seed, within the schema's range.
pub fn replay_seed(song_id: &str, modifiers: &Modifiers) -> u32 {
    let hash = chart_seed(song_id, modifiers)
        .encode_utf16()
        .fold(0x811c_9dc5u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193));
    hash % 100_000_000
}

pub fn replay_mods(m: &Modifiers) -> ReplayMods {
    ReplayMods {
        difficulty: Some(m.difficulty),
        speed: Some(m.speed),
        bombs: Some(m.bombs),
        switching: Some(m.switching),
        one_track: Some(m.one_track),
        strict_timing: Some(m.strict_timing),
    }
}

/// The set a replay's settings imply; what is cosmetic comes back off.
pub fn mods_from_replay(mods: Option<&ReplayMods>) -> Modifiers {
    let m = mods.copied().unwrap_or_default();
    Modifiers {
        difficulty: m.difficulty.unwrap_or_default(),
        speed: m.speed.unwrap_or(1.0),
        bombs: m.bombs.unwrap_or(false),
        switching: m.switching.unwrap_or(false),
        one_track: m.one_track.unwrap_or(false),
        strict_timing: m.strict_timing.unwrap_or(false),
        ..Modifiers::default()
    }
}
