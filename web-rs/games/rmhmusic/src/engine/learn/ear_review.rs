//! `learn/ear-review.ts`, with the question generator of `machines/ear.ts` it deals from.

use crate::engine::content::decks::shuffle;
use crate::engine::content::practice::{CardRow, state_from_row};
use crate::engine::learn::schemas::{MAX_REVIEWS_PER_BATCH, ReviewInput};
use crate::engine::srs::grade::{Attempt, EAR_TIMES, grade_attempt};
use crate::engine::srs::items::ear_item_id;
use crate::engine::srs::schedule::{is_due, recall_chance};
use crate::engine::theory::chords::{ChordQuality, chord_notes};
use crate::engine::theory::intervals::IntervalName;

kit::names!(EarKind { Interval = "interval", Chord = "chord" });

/// A name from the answer buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarName {
    Interval(IntervalName),
    Chord(ChordQuality),
}

impl EarName {
    pub fn word(self) -> &'static str {
        match self {
            Self::Interval(n) => n.word(),
            Self::Chord(n) => n.word(),
        }
    }

    pub fn parse(kind: EarKind, word: &str) -> Option<Self> {
        match kind {
            EarKind::Interval => IntervalName::parse(word).map(Self::Interval),
            EarKind::Chord => ChordQuality::parse(word).map(Self::Chord),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub kind: EarKind,
    /// The notes to sound: in turn for an interval, together for a chord.
    pub notes: Vec<i32>,
    pub answer: EarName,
}

const ROOT_MIN: i32 = 48;
const ROOT_MAX: i32 = 72;
const RANGE_MIN: i32 = 36;
const RANGE_MAX: i32 = 84;

fn pick(n: usize, rand: &mut dyn FnMut() -> f64) -> usize {
    let r = rand();
    let unit = if r.is_finite() { r.clamp(0.0, 1.0 - f64::EPSILON) } else { 0.0 };
    (unit * n as f64).floor() as usize
}

/// One question from `pool` (of one kind, and not empty), on a root in C3 to C5 or the given one.
pub fn make_question(kind: EarKind, pool: &[EarName], rand: &mut dyn FnMut() -> f64, root: Option<i32>) -> Question {
    let answer = pool[pick(pool.len(), rand)];
    let size = match answer {
        EarName::Interval(name) => name.semitones()[pick(name.semitones().len(), rand)],
        EarName::Chord(quality) => quality.semitones()[2],
    };
    let low = root.unwrap_or_else(|| ROOT_MIN + pick((ROOT_MAX - ROOT_MIN + 1) as usize, rand) as i32);
    let start = low.max(RANGE_MIN).min(RANGE_MAX - size);
    let notes = match answer {
        EarName::Interval(_) => vec![start, start + size],
        EarName::Chord(quality) => chord_notes(start, quality),
    };
    Question { kind, notes, answer }
}

/// `count` questions: each name of the pool about as often, in a random order.
pub fn deal_questions(kind: EarKind, pool: &[EarName], count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Question> {
    if count < 1 || pool.is_empty() {
        return Vec::new();
    }
    let offset = pick(pool.len(), rand);
    let mut names: Vec<EarName> = (0..count).map(|i| pool[(i + offset) % pool.len()]).collect();
    shuffle(&mut names, rand);
    names.into_iter().map(|name| make_question(kind, &[name], rand, None)).collect()
}

/// The FSRS item a question stands for.
pub fn ear_item_of(q: &Question) -> String {
    ear_item_id(q.kind.word(), q.answer.word())
}

pub fn ms_since_heard(heard_at: Option<f64>, now: f64) -> Option<f64> {
    let at = heard_at.filter(|at| at.is_finite() && now.is_finite())?;
    Some((now - at + 0.5).floor().max(0.0))
}

/// An answered question, by its index in the session's questions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EarAnswered {
    pub index: usize,
    /// Right on the first answer.
    pub right: bool,
}

/// One review per question, in the order asked. `ms_by_index` has the time to the first answer, where trusted.
pub fn ear_reviews(questions: &[Question], answered: &[EarAnswered], ms_by_index: &[Option<f64>]) -> Vec<ReviewInput> {
    answered
        .iter()
        .take(MAX_REVIEWS_PER_BATCH)
        .filter_map(|a| {
            let q = questions.get(a.index)?;
            let ms = ms_by_index.get(a.index).copied().flatten();
            Some(ReviewInput {
                card_id: ear_item_of(q),
                grade: grade_attempt(Attempt { right: a.right, ms }, EAR_TIMES),
            })
        })
        .collect()
}

/// `count` questions from `pool`, the learner's due and weak names first.
pub fn build_ear_session(
    kind: EarKind,
    pool: &[EarName],
    rows: &[CardRow],
    now: f64,
    count: usize,
    rand: &mut dyn FnMut() -> f64,
) -> Vec<Question> {
    if count < 1 || pool.is_empty() {
        return Vec::new();
    }
    let row_of = |name: EarName| {
        let id = ear_item_id(kind.word(), name.word());
        rows.iter().rev().find(|r| r.card_id == id).filter(|r| r.reps > 0.0)
    };
    if !pool.iter().any(|&name| row_of(name).is_some()) || !now.is_finite() {
        return deal_questions(kind, pool, count, rand);
    }
    // (name, tier, due, recall)
    let mut order = pool.to_vec();
    shuffle(&mut order, rand);
    let mut ranked: Vec<(EarName, u8, f64, f64)> = order
        .into_iter()
        .map(|name| match row_of(name) {
            None => (name, 1, f64::INFINITY, 1.0),
            Some(row) => {
                let state = state_from_row(row);
                let recall = recall_chance(&state, now).unwrap_or(1.0);
                // A due date that cannot be read is NaN, which script compares as due and then never orders.
                if is_due(&state, now) && state.due != f64::INFINITY {
                    (name, 0, state.due, recall)
                } else {
                    (name, 2, f64::INFINITY, recall)
                }
            }
        })
        .collect();
    ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| if a.1 == 0 { a.2.total_cmp(&b.2) } else { a.3.total_cmp(&b.3) }));
    let mut names: Vec<EarName> = (0..count).map(|i| ranked[i % ranked.len()].0).collect();
    shuffle(&mut names, rand);
    names.into_iter().map(|name| make_question(kind, &[name], rand, None)).collect()
}
