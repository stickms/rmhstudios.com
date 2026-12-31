//! `scoring/onsets.ts`: scoring taps against the written onsets of a rhythm.

use super::timing::{EXTRA_TAP_COST, PERFECT_MS, ZERO_MS, finite_sorted, kept_taps, nearest_open};

kit::names!(OnsetState { OnTime = "on-time", Early = "early", Late = "late", Missed = "missed" });

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetNote {
    pub state: OnsetState,
    /// Negative early; None if missed.
    pub offset_ms: Option<f64>,
    pub points: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnsetScore {
    pub score: f64,
    pub notes: Vec<OnsetNote>,
    pub hits: usize,
    pub early: usize,
    pub late: usize,
    pub missed: usize,
    /// Taps that answered no onset.
    pub extras: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetWindow {
    pub from_ms: f64,
    pub to_ms: f64,
}

pub fn onset_score(expected_ms: &[f64], taps_ms: &[f64], latency_ms: f64, window: Option<OnsetWindow>) -> OnsetScore {
    let expected = finite_sorted(expected_ms);
    if expected.is_empty() {
        return OnsetScore::default();
    }
    let from = window.map_or(expected[0] - ZERO_MS, |w| w.from_ms);
    let to = window.map_or(expected[expected.len() - 1] + ZERO_MS, |w| w.to_ms);
    let mut notes = vec![OnsetNote { state: OnsetState::Missed, offset_ms: None, points: 0.0 }; expected.len()];
    let mut answered = vec![false; expected.len()];
    let mut extras = Vec::new();
    for t in kept_taps(taps_ms, latency_ms) {
        if t < from || t > to {
            continue;
        }
        let Some((nearest, off)) = nearest_open(&expected, &answered, t).filter(|(_, off)| off.abs() <= ZERO_MS) else {
            extras.push(t);
            continue;
        };
        let distance = off.abs();
        answered[nearest] = true;
        let on = distance <= PERFECT_MS;
        notes[nearest] = OnsetNote {
            state: if on {
                OnsetState::OnTime
            } else if off < 0.0 {
                OnsetState::Early
            } else {
                OnsetState::Late
            },
            offset_ms: Some(off),
            points: if on { 100.0 } else { 100.0 * (ZERO_MS - distance) / (ZERO_MS - PERFECT_MS) },
        };
    }
    let points = notes.iter().fold(0.0, |sum, n| sum + n.points);
    let raw = (points - extras.len() as f64 * EXTRA_TAP_COST * 100.0) / expected.len() as f64;
    let count = |state| notes.iter().filter(|n| n.state == state).count();
    OnsetScore {
        score: (raw + 0.5).floor().clamp(0.0, 100.0),
        hits: count(OnsetState::OnTime),
        early: count(OnsetState::Early),
        late: count(OnsetState::Late),
        missed: count(OnsetState::Missed),
        notes,
        extras,
    }
}
