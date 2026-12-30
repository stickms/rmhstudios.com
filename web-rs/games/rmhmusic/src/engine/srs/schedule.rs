//! `srs/schedule.ts`: the spaced-repetition scheduler on FSRS-6. Times are epoch ms.

use super::fsrs::{Memory, Rating, clamp, interval_for, next_memory, retrievability};
use super::practice_settings::clamp_retention;

kit::names!(Grade { Again = "again", Hard = "hard", Good = "good", Easy = "easy" });

impl Grade {
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Again, Self::Hard, Self::Good, Self::Easy].into_iter().find(|g| g.word() == word)
    }

    pub fn rating(self) -> Rating {
        match self {
            Self::Again => Rating::Again,
            Self::Hard => Rating::Hard,
            Self::Good => Rating::Good,
            Self::Easy => Rating::Easy,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardState {
    pub due: f64,
    /// Days. 0 until the first successful review.
    pub stability: f64,
    /// 1 (easy) to 10 (hard).
    pub difficulty: f64,
    pub reps: f64,
    pub lapses: f64,
    pub last: Option<f64>,
}

pub const DAY_MS: f64 = 86_400_000.0;
pub const MIN_INTERVAL_DAYS: f64 = 10.0 / 1440.0;
pub const MAX_INTERVAL_DAYS: f64 = 365.0;
pub const CLOCK_SKEW_TOLERANCE_MS: f64 = DAY_MS;

const DEFAULT_DIFFICULTY: f64 = 5.0;
const MIN_DIFFICULTY: f64 = 1.0;
const MAX_DIFFICULTY: f64 = 10.0;
const LAPSE_STABILITY_DAYS: f64 = 1.0;
const MIN_PASS_INTERVAL_DAYS: f64 = 1.0;

fn count(n: f64) -> f64 {
    if n.is_finite() { n.floor().max(0.0) } else { 0.0 }
}

/// Make a stored state safe to compute with, whatever was persisted.
fn sanitize(s: &CardState) -> CardState {
    let fin = f64::is_finite;
    CardState {
        due: if fin(s.due) { s.due } else { 0.0 },
        stability: if fin(s.stability) { clamp(s.stability, 0.0, MAX_INTERVAL_DAYS, 0.0) } else { 0.0 },
        difficulty: if fin(s.difficulty) {
            clamp(s.difficulty, MIN_DIFFICULTY, MAX_DIFFICULTY, MIN_DIFFICULTY)
        } else {
            DEFAULT_DIFFICULTY
        },
        reps: count(s.reps),
        lapses: count(s.lapses),
        last: s.last.filter(|l| l.is_finite()),
    }
}

/// The due time to compare against `now`.
fn effective_due(s: &CardState, now: f64) -> f64 {
    let c = sanitize(s);
    match c.last {
        Some(last) if c.reps != 0.0 && last - now <= CLOCK_SKEW_TOLERANCE_MS => c.due.min(last + MAX_INTERVAL_DAYS * DAY_MS),
        _ => now,
    }
}

pub fn new_card(now: f64) -> CardState {
    CardState { due: now, stability: 0.0, difficulty: DEFAULT_DIFFICULTY, reps: 0.0, lapses: 0.0, last: None }
}

/// The card after a review at `now`, with the learner's retention target (`DEFAULT_RETENTION` if none).
pub fn review(s: &CardState, grade: Grade, now: f64, retention: f64) -> CardState {
    let rating = grade.rating();
    let c = sanitize(s);
    let elapsed_days = c.last.map_or(0.0, |last| (now - last).max(0.0) / DAY_MS);
    let prev = (c.stability > 0.0).then_some(Memory { stability: c.stability, difficulty: c.difficulty });
    let memory = next_memory(prev, elapsed_days, rating);
    let stability = clamp(memory.stability, 0.0, MAX_INTERVAL_DAYS, 0.0);
    let lapsed = grade == Grade::Again && c.stability >= LAPSE_STABILITY_DAYS;
    let days = if grade == Grade::Again {
        MIN_INTERVAL_DAYS
    } else {
        let whole = (interval_for(stability, clamp_retention(retention)) + 0.5).floor();
        clamp(whole, MIN_PASS_INTERVAL_DAYS, MAX_INTERVAL_DAYS, MIN_PASS_INTERVAL_DAYS)
    };
    CardState {
        due: now + days * DAY_MS,
        stability,
        difficulty: memory.difficulty,
        reps: c.reps + 1.0,
        lapses: if lapsed { c.lapses + 1.0 } else { c.lapses },
        last: Some(now),
    }
}

/// The chance the learner would recall the card at `now`, or None for a card never remembered.
pub fn recall_chance(s: &CardState, now: f64) -> Option<f64> {
    let c = sanitize(s);
    let last = c.last?;
    if c.reps == 0.0 || c.stability <= 0.0 {
        return None;
    }
    Some(retrievability((now - last).max(0.0) / DAY_MS, c.stability))
}

pub fn is_due(s: &CardState, now: f64) -> bool {
    effective_due(s, now) <= now
}

/// The cards due at `now`, most overdue first, at most `limit`.
pub fn due_cards<T>(cards: Vec<T>, state: impl Fn(&T) -> &CardState, now: f64, limit: usize) -> Vec<T> {
    if limit == 0 {
        return Vec::new();
    }
    let mut due: Vec<(f64, T)> = cards
        .into_iter()
        .map(|card| (effective_due(state(&card), now), card))
        .filter(|(due, _)| *due <= now)
        .collect();
    due.sort_by(|a, b| a.0.total_cmp(&b.0));
    due.into_iter().take(limit).map(|(_, card)| card).collect()
}
