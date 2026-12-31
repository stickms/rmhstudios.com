//! `machines/play-chord.ts`: a few chords to play, each asked by name. Right when the notes are exactly the chord's
//! pitch classes. Fewer than three distinct pitch classes is not graded.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::shuffle;
use crate::engine::theory::chords::{ChordQuality, is_chord_attempt, matches_chord, triads_of};
use crate::engine::theory::scales::{SpelledNote, pitch_class};

use super::session;

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub root: i32,
    pub quality: ChordQuality,
    /// The root as it is written, where the lesson names the chord by its spelling.
    pub spelled: Option<SpelledNote>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub midis: Vec<i32>,
}

pub type State = session::State<Question, Answer>;
pub type Event = session::Event<Answer>;

pub fn is_right(q: &Question, a: &Answer) -> bool {
    matches_chord(&a.midis, q.root, q.quality)
}

pub fn step(s: &mut State, event: Event) -> Vec<session::Effect> {
    if let Event::Answer { answer } = &event
        && matches!(s, State::Asking { .. })
        && !is_chord_attempt(&answer.midis)
    {
        return Vec::new();
    }
    s.step(event, false, is_right)
}

fn keyed(lesson_id: &str) -> Option<&'static [ChordQuality]> {
    match lesson_id {
        "chords-play-major-minor" => Some(&[ChordQuality::Major, ChordQuality::Minor]),
        "chords-play-dim-aug" => Some(&[ChordQuality::Diminished, ChordQuality::Augmented]),
        _ => None,
    }
}

/// Whether the lesson asks for chords by their spelled names.
pub fn is_keyed_chord_lesson(lesson_id: &str) -> bool {
    keyed(lesson_id).is_some()
}

/// The chords a lesson asks for, in order.
pub fn questions(lesson_id: &str, rand: &mut dyn FnMut() -> f64) -> Vec<Question> {
    let Some(qualities) = keyed(lesson_id) else {
        return [60, 65, 67].map(|root| Question { root, quality: ChordQuality::Major, spelled: None }).into();
    };
    let mut all: Vec<Question> = triads_of(qualities)
        .iter()
        .map(|t| Question { root: 60 + pitch_class(t.root), quality: t.quality, spelled: Some(t.root) })
        .collect();
    shuffle(&mut all, rand);
    all
}
