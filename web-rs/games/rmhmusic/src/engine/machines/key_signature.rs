//! `machines/key-signature.ts`: ten staff cards, each a key signature, and four buttons naming keys.

use serde::{Deserialize, Serialize};

use crate::engine::theory::clef::Clef;
use crate::engine::theory::key_signatures::{Key, KeyMode, key_id, major_keys, minor_keys};

use super::session;

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub key: Key,
    pub clef: Clef,
    /// The four keys on the buttons, the answer among them.
    pub choices: Vec<Key>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub id: String,
}

pub type State = session::State<Question, Answer>;
pub type Event = session::Event<Answer>;

pub fn is_right(q: &Question, a: &Answer) -> bool {
    a.id == key_id(q.key)
}

pub fn step(s: &mut State, event: Event) -> Vec<session::Effect> {
    s.step(event, false, is_right)
}

pub const QUESTION_COUNT: usize = 10;

pub fn lesson_mode(lesson_id: &str) -> KeyMode {
    if lesson_id == "key-signatures-minor" { KeyMode::Minor } else { KeyMode::Major }
}

/// Three wrong keys, the nearest on the circle of fifths first.
fn distractors(answer: Key, pool: &[Key], rand: &mut dyn FnMut() -> f64) -> Vec<Key> {
    // Position on the circle: sharps count up, flats down.
    let pos = |k: Key| {
        let i = pool.iter().position(|p| key_id(*p) == key_id(k)).map_or(-1, |i| i as i32);
        if i <= 7 { i } else { -(i - 7) }
    };
    let at = pos(answer);
    let mut others: Vec<(i32, f64, Key)> =
        pool.iter().filter(|p| key_id(**p) != key_id(answer)).map(|&k| ((pos(k) - at).abs(), rand(), k)).collect();
    others.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    others.into_iter().take(3).map(|o| o.2).collect()
}

/// Ten questions for a lesson: ten different keys, each on a random clef.
pub fn questions(lesson_id: &str, rand: &mut dyn FnMut() -> f64) -> Vec<Question> {
    let pool = if lesson_mode(lesson_id) == KeyMode::Minor { minor_keys() } else { major_keys() };
    let mut keys = pool.clone();
    super::shuffle_raw(&mut keys, rand);
    keys.truncate(QUESTION_COUNT);
    keys.into_iter()
        .map(|key| {
            let clef = if rand() < 0.5 { Clef::Treble } else { Clef::Bass };
            let mut choices = vec![key];
            choices.extend(distractors(key, &pool, rand));
            super::shuffle_raw(&mut choices, rand);
            Question { key, clef, choices }
        })
        .collect()
}
