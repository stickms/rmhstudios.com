//! A passage typed in a field, as the solo and room pages count it (`RmhTypeSoloPage.handleTyping`).

use super::run::{Stat, Stats, auto_indent, backspace_indent, build_samples};
use super::{char_at, len, round, units};

/// The run on the page: its passage, what the field holds, and what has been counted.
#[derive(Clone, Debug, Default)]
pub struct Field {
    pub passage: Vec<u16>,
    pub typed: String,
    /// `Date.now()` of the first keystroke.
    pub start: Option<f64>,
    /// `Date.now()` when the passage came.
    pub run_start: f64,
    marks: Vec<(f64, f64)>,
    pub stats: Stats,
    /// `performance.now()` of the last keystroke.
    last_key: Option<f64>,
    pub finished: bool,
}

/// What one change of the field comes to.
#[derive(Debug, Default)]
pub struct Change {
    /// How far the field has got, and how many of those are wrong: what a room is told and a finish sends.
    pub position: f64,
    pub errors: f64,
    /// Once the passage is full.
    pub done: Option<Done>,
}

#[derive(Clone, Debug)]
pub struct Done {
    pub samples: Vec<f64>,
    pub stats: Vec<Stat>,
    /// The figures of a run of the reader's own text, which the page works out itself.
    pub wpm: f64,
    pub accuracy: f64,
    pub time_ms: f64,
}

/// `[...value].filter((c, i) => c !== passage[i]).length`: characters by code point, held to the passage's units.
pub fn errors(value: &str, passage: &[u16]) -> usize {
    value
        .chars()
        .enumerate()
        .filter(|(i, c)| {
            let mut pair = [0; 2];
            let own = c.encode_utf16(&mut pair);
            own.len() != 1 || passage.get(*i) != Some(&own[0])
        })
        .count()
}

impl Field {
    pub fn new(passage: &str, now_date: f64) -> Self {
        Self { passage: units(passage), run_start: now_date, ..Self::default() }
    }

    /// The field now holds `value`. None when it takes nothing more.
    pub fn input(&mut self, value: &str, code_like: bool, now: f64, date: f64) -> Option<Change> {
        if self.passage.is_empty() || self.finished {
            return None;
        }
        let mut value = value.to_owned();
        if code_like {
            value = backspace_indent(&self.passage, &self.typed, &value);
            value = auto_indent(&self.passage, &value);
        }
        self.start.get_or_insert(date);
        let had = len(&self.typed);
        if len(&value) == had + 1 && value.starts_with(&self.typed) {
            let expected = char_at(&self.passage, had);
            let last = units(&value).last().copied();
            let correct = last.is_some_and(|unit| self.passage.get(had) == Some(&unit));
            self.stats.record(&expected, self.last_key.map_or(0.0, |at| now - at), correct);
        }
        self.last_key = Some(now);
        self.typed = value;
        let length = len(&self.typed);
        let elapsed = date - self.run_start;
        self.marks.push((elapsed, length as f64));
        let mut change =
            Change { position: length as f64, errors: errors(&self.typed, &self.passage) as f64, done: None };
        if length >= self.passage.len() {
            self.finished = true;
            let time_ms = (date - self.start.unwrap_or(date)).max(1.0);
            let correct = change.position - change.errors;
            change.done = Some(Done {
                samples: build_samples(&self.marks, elapsed),
                stats: self.stats.0.clone(),
                wpm: (round(correct / 5.0 / (time_ms / 60000.0) * 10.0) / 10.0).min(300.0),
                accuracy: round(correct / change.position.max(1.0) * 1000.0) / 10.0,
                time_ms,
            });
        }
        Some(change)
    }
}
