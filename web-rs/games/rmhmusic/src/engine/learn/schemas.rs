//! `learn/schemas.ts`: the words and bodies of the learn endpoints (the server validates them).

use serde::{Deserialize, Serialize};

pub use crate::engine::srs::schedule::Grade;

kit::names!(Instrument { Piano = "piano", Guitar = "guitar", Voice = "voice" });
kit::names!(VoiceRange { Soprano = "soprano", Alto = "alto", Tenor = "tenor", Bass = "bass" });
kit::names!(LearnInput { Screen = "screen", Keys = "keys", Midi = "midi", Mic = "mic" });

pub const INSTRUMENTS: [Instrument; 3] = [Instrument::Piano, Instrument::Guitar, Instrument::Voice];
pub const VOICE_RANGES: [VoiceRange; 4] = [VoiceRange::Soprano, VoiceRange::Alto, VoiceRange::Tenor, VoiceRange::Bass];
pub const INPUTS: [LearnInput; 4] = [LearnInput::Screen, LearnInput::Keys, LearnInput::Midi, LearnInput::Mic];
pub const GRADES: [Grade; 4] = [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy];

impl Instrument {
    pub fn parse(word: &str) -> Option<Self> {
        INSTRUMENTS.into_iter().find(|i| i.word() == word)
    }
}
impl VoiceRange {
    pub fn parse(word: &str) -> Option<Self> {
        VOICE_RANGES.into_iter().find(|r| r.word() == word)
    }
}

/// At most this many reviews in one `POST /api/rmhmusic/learn/cards`.
pub const MAX_REVIEWS_PER_BATCH: usize = 50;

/// Body of `PUT /api/rmhmusic/learn/profile`. An optional field that is left out leaves the stored choice alone;
/// `sound` and `voice_range` may also be sent as null (`Some(None)`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInput {
    pub instrument: Instrument,
    pub input: LearnInput,
    pub latency_ms: i32,
    pub daily_goal: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_range: Option<Option<VoiceRange>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_gain: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_auto: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_gate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mic_hum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retention: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_per_day: Option<i32>,
}

/// Body of `POST /api/rmhmusic/learn/lesson-complete`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonCompleteInput {
    pub lesson_id: String,
    pub stars: u8,
    pub score: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInput {
    pub card_id: String,
    pub grade: Grade,
}

/// Body of `POST /api/rmhmusic/learn/cards`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewBatch {
    pub reviews: Vec<ReviewInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}
