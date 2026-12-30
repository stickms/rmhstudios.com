//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use kit::names;
use serde::Deserialize;

names!(LessonMode {
    StaffFlashcards = "staff-flashcards",
    KeyboardMap = "keyboard-map",
    Fretboard = "fretboard",
    RhythmBasics = "rhythm-basics",
    RhythmReading = "rhythm-reading",
    PlayNote = "play-note",
    MatchNote = "match-note",
    EarInterval = "ear-interval",
    EarChord = "ear-chord",
    PlayChord = "play-chord",
    SingInterval = "sing-interval",
    PlayScale = "play-scale",
    KeySignature = "key-signature",
    StaffIntervals = "staff-intervals",
    GrandStaffFind = "grand-staff-find",
    StaffChords = "staff-chords",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lesson {
    pub id: Text,
    /// Id of the unit this lesson belongs to.
    pub unit: Text,
    pub title: Text,
    pub summary: Text,
    pub mode: LessonMode,
    /// False until the lesson's activity ships.
    pub available: bool,
    #[serde(default)]
    pub deck: Option<Text>,
    #[serde(default)]
    pub practice_when_done: bool,
    #[serde(default)]
    pub pool: Option<List<Text>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: Text,
    pub title: Text,
    pub lessons: List<Lesson>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paths {
    pub guitar: List<Unit>,
    pub piano: List<Unit>,
    pub voice: List<Unit>,
}
