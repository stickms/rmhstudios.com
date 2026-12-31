//! `content/routing.ts`: which lessons the lesson screen can run.

use super::decks::deck;
use super::path::{Lesson, LessonMode, VOICE_RANGE_DECK};
use super::rhythm_patterns::rhythm_reading_patterns;
use crate::engine::theory::staff_intervals::staff_interval_lesson;

/// The lessons `machines/rhythm.ts` has an activity for (`rhythmActivity`).
const RHYTHM_BASICS: [&str; 3] = ["rhythm-note-values", "rhythm-44-vs-34", "rhythm-tap-the-beat"];
/// The lessons `machines/staff-chords.ts` has settings for (`staffChordsLesson`).
const STAFF_CHORDS: [&str; 2] = ["chords-read-root-position", "chords-read-inversions"];

/// Whether the lesson has shipped and its activity is wired. Every mode has one (`ROUTED_MODES`).
pub fn is_playable(lesson: Option<&Lesson>) -> bool {
    let Some(lesson) = lesson.filter(|l| l.available) else { return false };
    let id = lesson.id.0;
    match lesson.mode {
        LessonMode::RhythmBasics => RHYTHM_BASICS.contains(&id),
        LessonMode::RhythmReading => rhythm_reading_patterns(id).is_some(),
        LessonMode::StaffIntervals => staff_interval_lesson(id).is_some(),
        LessonMode::StaffChords => STAFF_CHORDS.contains(&id),
        LessonMode::StaffFlashcards => {
            lesson.deck.is_some_and(|name| deck(name.0).is_some() || name.0 == VOICE_RANGE_DECK)
        }
        _ => true,
    }
}
