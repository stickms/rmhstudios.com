//! `machines/play-scale.ts`: a few scales to play, each asked by name. Its eight notes are one answer, graded note by
//! note.

use serde::{Deserialize, Serialize};

use crate::engine::theory::fretboard::{FretPosition, STANDARD_TUNING, positions_of};
use crate::engine::theory::scales::{Letter, ScaleKind, SpelledNote, parse_note, pitch_class, scale_midis};

use super::session;

/// A scale to play, one octave up from `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub tonic: SpelledNote,
    pub kind: ScaleKind,
    pub start: i32,
    /// True where any octave will do (guitar).
    pub octave_free: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub midis: Vec<i32>,
}

pub const NOTE_COUNT: usize = 8;

pub type State = session::State<Question, Answer>;
pub type Event = session::Event<Answer>;

kit::names!(Mark { Right = "right", Wrong = "wrong" });

/// One mark per note played.
pub fn grade(q: &Question, midis: &[i32]) -> Vec<Mark> {
    let want = scale_midis(q.kind, q.start);
    midis
        .iter()
        .take(NOTE_COUNT)
        .enumerate()
        .map(|(i, &m)| {
            let target = want[i];
            let other = if q.octave_free { m.rem_euclid(12) != target.rem_euclid(12) } else { m != target };
            if other || (i > 0 && m <= midis[i - 1]) { Mark::Wrong } else { Mark::Right }
        })
        .collect()
}

/// Whether the learner has played all the notes the scale needs.
pub fn is_complete(midis: &[i32]) -> bool {
    midis.len() >= NOTE_COUNT
}

pub fn is_right(q: &Question, a: &Answer) -> bool {
    a.midis.len() == NOTE_COUNT && grade(q, &a.midis).iter().all(|&m| m == Mark::Right)
}

/// Only a whole attempt is graded.
pub fn step(s: &mut State, event: Event) -> Vec<session::Effect> {
    if let Event::Answer { answer } = &event
        && matches!(s, State::Asking { .. })
        && answer.midis.len() != NOTE_COUNT
    {
        return Vec::new();
    }
    s.step(event, false, is_right)
}

/// The scales a lesson asks for on an instrument (`guitar` or the piano); none for another lesson.
pub fn questions(lesson_id: &str, guitar: bool) -> Vec<Question> {
    let (kind, tonics): (ScaleKind, &[&str]) = match lesson_id {
        "scales-major-white" => (ScaleKind::Major, &["C", "G", "D", "F"]),
        "scales-major-all" => {
            (ScaleKind::Major, &["C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb"])
        }
        "scales-minor-natural" => (ScaleKind::NaturalMinor, &["A", "E", "D", "G", "C"]),
        _ => return Vec::new(),
    };
    tonics
        .iter()
        .map(|id| {
            let tonic = parse_note(id).unwrap_or(SpelledNote { letter: Letter::C, accidental: 0 });
            Question { tonic, kind, start: start(tonic, guitar), octave_free: guitar }
        })
        .collect()
}

/// Piano: the tonic in the octave of middle C. Guitar: the lowest tonic on the neck.
pub fn start(tonic: SpelledNote, guitar: bool) -> i32 {
    let floor = if guitar { STANDARD_TUNING[0] } else { 60 };
    floor + (pitch_class(tonic) - floor).rem_euclid(12)
}

/// The right-hand fingering of a piano scale, for the white-key majors.
pub fn fingering(q: &Question) -> Option<[u8; 8]> {
    if q.kind != ScaleKind::Major || q.octave_free || q.tonic.accidental != 0 {
        return None;
    }
    Some(if q.tonic.letter == Letter::F { [1, 2, 3, 4, 1, 2, 3, 4] } else { [1, 2, 3, 1, 2, 3, 4, 5] })
}

/// One position on the neck: each note on its lowest string within frets 0 to 5.
pub fn guitar_position(q: &Question) -> Vec<FretPosition> {
    scale_midis(q.kind, q.start).iter().filter_map(|&m| positions_of(m, 5).first().copied()).collect()
}
