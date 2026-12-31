//! `content/path.ts`: the learning path, units of lessons in order. The lessons themselves are a table.

use kit::data::{List, Text};
use kit::table;

pub use super::tables::{Lesson, LessonMode, Paths, Unit};
use crate::engine::learn::schemas::Instrument;

static PATHS: Paths = table!("path");

/// A `staff-flashcards` lesson whose deck is the learner's voice range.
pub const VOICE_RANGE_DECK: &str = "voice-range";
pub const READ_RHYTHMS_UNIT_ID: &str = "read-rhythms";
pub const CHORDS_UNIT_ID: &str = "chords-in-every-key";
pub const BASS_CLEF_UNIT_ID: &str = "bass-clef-grand-staff";

/// `PATH`, the guitar learner's.
pub fn path() -> &'static [Unit] {
    &PATHS.guitar
}
/// `PIANO_PATH`.
pub fn piano_path() -> &'static [Unit] {
    &PATHS.piano
}
/// `VOICE_PATH`.
pub fn voice_path() -> &'static [Unit] {
    &PATHS.voice
}

/// The path a learner sees.
pub fn path_for(instrument: Instrument) -> &'static [Unit] {
    match instrument {
        Instrument::Voice => voice_path(),
        Instrument::Piano => piano_path(),
        Instrument::Guitar => path(),
    }
}

/// Whether a lesson reads or sings in the learner's voice range.
pub fn needs_voice_range(lesson: Option<&Lesson>) -> bool {
    lesson.is_some_and(|lesson| {
        voice_path()
            .iter()
            .filter(|u| u.id.0 != "rhythm-basics" && u.id.0 != READ_RHYTHMS_UNIT_ID)
            .flat_map(|u| u.lessons.iter())
            .any(|l| l.id.0 == lesson.id.0 && l.mode != LessonMode::KeySignature)
    })
}

pub fn get_lesson(id: &str) -> Option<&'static Lesson> {
    [voice_path(), path(), piano_path()]
        .into_iter()
        .flat_map(|units| units.iter().flat_map(|u| u.lessons.0.iter()))
        .find(|l| l.id.0 == id)
}

pub fn is_known_lesson(id: &str) -> bool {
    get_lesson(id).is_some()
}
