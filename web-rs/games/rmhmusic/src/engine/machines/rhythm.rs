//! `machines/rhythm.ts`: the two question lessons of the rhythm unit: how long a note value lasts, and 4/4 or 3/4.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::shuffle;

use super::session;

/// What a `rhythm-basics` lesson does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Values,
    Meter,
    Tap,
}

pub fn activity(lesson_id: &str) -> Option<Activity> {
    match lesson_id {
        "rhythm-note-values" => Some(Activity::Values),
        "rhythm-44-vs-34" => Some(Activity::Meter),
        "rhythm-tap-the-beat" => Some(Activity::Tap),
        _ => None,
    }
}

/// The note values, longest first, and how many beats each lasts.
pub const VALUES: [(&str, f64); 4] = [("whole", 4.0), ("half", 2.0), ("quarter", 1.0), ("eighth", 0.5)];
pub const METER_QUESTIONS: usize = 5;

pub fn beats_of(value: &str) -> f64 {
    VALUES.iter().find(|v| v.0 == value).map_or(0.0, |v| v.1)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValueQuestion {
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValueAnswer {
    pub beats: f64,
}

pub type ValueState = session::State<ValueQuestion, ValueAnswer>;
pub type ValueEvent = session::Event<ValueAnswer>;

pub fn value_step(s: &mut ValueState, event: ValueEvent, learning: bool) -> Vec<session::Effect> {
    s.step(event, learning, |q, a| beats_of(&q.value) == a.beats)
}

pub fn deal_values(rand: &mut dyn FnMut() -> f64) -> Vec<ValueQuestion> {
    let mut values: Vec<ValueQuestion> = VALUES.iter().map(|v| ValueQuestion { value: v.0.into() }).collect();
    shuffle(&mut values, rand);
    values
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    pub beats_per_bar: u32,
}

pub type MeterState = session::State<Meter, Meter>;
pub type MeterEvent = session::Event<Meter>;

pub fn meter_initial(questions: Vec<Meter>) -> MeterState {
    let mut s = MeterState::new(questions);
    if let MeterState::Asking { heard, .. } = &mut s {
        *heard = Some(false);
    }
    s
}

pub fn meter_step(s: &mut MeterState, event: MeterEvent, learning: bool) -> Vec<session::Effect> {
    s.step_heard(event, learning, |q, a| q.beats_per_bar == a.beats_per_bar)
}

/// `count` questions, the two meters going round, in a random order.
pub fn deal_meters(count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Meter> {
    if count == 0 {
        return Vec::new();
    }
    let r = rand();
    let first = if r.is_finite() && r >= 0.5 { 4 } else { 3 };
    let mut meters: Vec<Meter> =
        (0..count).map(|i| Meter { beats_per_bar: if (i % 2 == 1) == (first == 3) { 4 } else { 3 } }).collect();
    shuffle(&mut meters, rand);
    meters
}
