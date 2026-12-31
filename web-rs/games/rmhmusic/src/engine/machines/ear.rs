//! `machines/ear.ts`: ten questions, each a sound the learner hears and then names. A question takes no answer until
//! it has played (`State::played`); Replay sounds it again and changes nothing.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::shuffle;
use crate::engine::theory::chords::{ChordQuality, chord_notes};
use crate::engine::theory::intervals::IntervalName;

use super::{session, unit};

pub const QUESTION_COUNT: usize = 10;

const ROOT_MIN: i32 = 48;
const ROOT_MAX: i32 = 72;
const RANGE_MIN: i32 = 36;
const RANGE_MAX: i32 = 84;

/// A question: two notes in turn (an interval) or three together (a chord), and the name that is right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Question {
    /// "interval" or "chord".
    pub kind: String,
    pub notes: Vec<i32>,
    /// An interval's name or a chord quality's.
    pub answer: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub name: String,
}

pub type State = session::State<Question, Answer>;
pub type Event = session::Event<Answer>;

pub fn initial(questions: Vec<Question>) -> State {
    let mut s = State::new(questions);
    if let State::Asking { heard, .. } = &mut s {
        *heard = Some(false);
    }
    s
}

pub fn is_right(q: &Question, a: &Answer) -> bool {
    q.answer == a.name
}

pub fn step(s: &mut State, event: Event, learning: bool) -> Vec<session::Effect> {
    s.step_heard(event, learning, is_right)
}

/// Whether `name` is a name of this kind.
pub fn is_name(chord: bool, name: &str) -> bool {
    if chord { ChordQuality::parse(name).is_some() } else { IntervalName::parse(name).is_some() }
}

fn pick(length: usize, rand: &mut dyn FnMut() -> f64) -> usize {
    (unit(rand()) * length as f64).floor() as usize
}

/// One question from `pool`, whose names are all of the kind, on a root in C3 to C5.
fn question(chord: bool, name: &str, rand: &mut dyn FnMut() -> f64) -> Question {
    // The one-name pool's draw is taken all the same.
    pick(1, rand);
    let (size, quality) = if chord {
        let quality = ChordQuality::parse(name).unwrap_or(ChordQuality::Major);
        (quality.semitones().into_iter().max().unwrap_or(0), Some(quality))
    } else {
        let sizes = IntervalName::parse(name).map_or(&[0][..], |n| n.semitones());
        (sizes[pick(sizes.len(), rand)], None)
    };
    let low = ROOT_MIN + pick((ROOT_MAX - ROOT_MIN + 1) as usize, rand) as i32;
    let start = low.max(RANGE_MIN).min(RANGE_MAX - size);
    Question {
        kind: if chord { "chord" } else { "interval" }.into(),
        notes: quality.map_or_else(|| vec![start, start + size], |q| chord_notes(start, q)),
        answer: name.into(),
    }
}

/// `count` questions: each name of the pool about as often, in a random order.
pub fn deal(chord: bool, pool: &[String], count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Question> {
    if count == 0 || pool.is_empty() {
        return Vec::new();
    }
    let offset = pick(pool.len(), rand);
    let mut names: Vec<&String> = (0..count).map(|i| &pool[(i + offset) % pool.len()]).collect();
    shuffle(&mut names, rand);
    names.into_iter().map(|name| question(chord, name, rand)).collect()
}

/// The names a lesson's buttons offer: its path entry's `pool` of its kind, or the default.
pub fn pool(chord: bool, pool: &[&str]) -> Vec<String> {
    let names: Vec<String> = pool.iter().filter(|n| is_name(chord, n)).map(|n| (*n).to_owned()).collect();
    if !names.is_empty() {
        return names;
    }
    let default: [&str; 2] = if chord { ["major", "minor"] } else { ["second", "third"] };
    default.map(str::to_owned).into()
}
