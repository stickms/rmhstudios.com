//! `content/rhythm-patterns.ts`: the forty rhythms of "Read rhythms".

use std::sync::LazyLock;

use crate::engine::theory::rhythm::{Meter, RhythmNote, RhythmPattern, RhythmValue, pattern_problem};

pub const RHYTHM_READ_BPM: f64 = 72.0;
pub const PATTERNS_PER_LESSON: usize = 8;

pub struct RhythmReadingLesson {
    pub id: &'static str,
    pub patterns: Vec<RhythmPattern>,
}

/// Each bar is its notes in turn: `w h q e`, `d` before one for dotted, `r` for a rest, `~` after one for a tie; a
/// bar that begins with `3` is in 3/4.
const LESSONS: [(&str, [&str; 8]); 5] = [
    ("rhythm-read-quarters-halves", ["q q q q", "h q q", "q q h", "h h", "q h q", "w", "h q q", "q q q q"]),
    (
        "rhythm-read-eighths",
        [
            "q q e e q",
            "e e e e q q",
            "q e e q q",
            "e e q e e q",
            "q q e e e e",
            "e e e e e e e e",
            "h e e q",
            "e e q h",
        ],
    ),
    (
        "rhythm-read-rests",
        ["q q qr q", "q qr q q", "qr q q q", "q q hr", "hr q q", "q hr q", "e e qr e e q", "qr e e q qr"],
    ),
    ("rhythm-read-dotted", ["dh q", "q dh", "dq e q q", "q dq e q", "dq e dq e", "q q dq e", "h dq e", "dq e h"]),
    (
        "rhythm-read-ties-34",
        ["q h~ q", "q e e~ q q", "q q~ q q", "e e h~ q", "3 q q q", "3 q e e q", "3 q q~ q", "3 dq e q"],
    ),
];

fn bar(said: &str) -> RhythmPattern {
    let mut meter = Meter::FourFour;
    let mut notes = Vec::new();
    for word in said.split(' ') {
        if word == "3" {
            meter = Meter::ThreeFour;
            continue;
        }
        let value = if word.contains('w') {
            RhythmValue::Whole
        } else if word.contains('h') {
            RhythmValue::Half
        } else if word.contains('q') {
            RhythmValue::Quarter
        } else {
            RhythmValue::Eighth
        };
        notes.push(RhythmNote {
            value,
            dotted: word.starts_with('d'),
            rest: word.contains('r'),
            tie_to_next: word.ends_with('~'),
        });
    }
    RhythmPattern { meter, notes }
}

pub static RHYTHM_READING_LESSONS: LazyLock<Vec<RhythmReadingLesson>> = LazyLock::new(|| {
    LESSONS
        .iter()
        .map(|(id, bars)| RhythmReadingLesson { id, patterns: bars.iter().map(|b| bar(b)).collect() })
        .collect()
});

/// The lesson ids of the unit, in order.
pub fn rhythm_reading_lesson_ids() -> [&'static str; 5] {
    LESSONS.map(|(id, _)| id)
}

/// The eight patterns of a Read rhythms lesson; None for an id that is not one.
pub fn rhythm_reading_patterns(lesson_id: &str) -> Option<&'static [RhythmPattern]> {
    RHYTHM_READING_LESSONS.iter().find(|l| l.id == lesson_id).map(|l| l.patterns.as_slice())
}

/// Every pattern whose notes do not add up, named; empty when all forty are good.
pub fn bad_patterns() -> Vec<String> {
    let mut out = Vec::new();
    for lesson in RHYTHM_READING_LESSONS.iter() {
        if lesson.patterns.len() != PATTERNS_PER_LESSON {
            out.push(lesson.id.to_string());
        }
        for (i, p) in lesson.patterns.iter().enumerate() {
            if let Some(problem) = pattern_problem(p) {
                out.push(format!("{} #{}: {problem}", lesson.id, i + 1));
            }
        }
    }
    out
}
