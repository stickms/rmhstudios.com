//! `learn/learner-shape.ts`.

use super::schemas::{Instrument, VoiceRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LearnerShape {
    pub instrument: Instrument,
    pub voice_range: Option<VoiceRange>,
}

pub const DEFAULT_LEARNER_SHAPE: LearnerShape = LearnerShape { instrument: Instrument::Piano, voice_range: None };

/// Narrow the stored strings so a stale value never reaches the UI.
pub fn to_learner_shape(row: Option<(&str, Option<&str>)>) -> LearnerShape {
    let Some((instrument, voice_range)) = row else { return DEFAULT_LEARNER_SHAPE };
    LearnerShape {
        instrument: Instrument::parse(instrument).unwrap_or(DEFAULT_LEARNER_SHAPE.instrument),
        voice_range: voice_range.and_then(VoiceRange::parse),
    }
}
