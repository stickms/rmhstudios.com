//! Multi-song session modes: what plays after this song ends (`session.ts`).

use kit::js::mulberry32;
use serde::{Deserialize, Serialize};

use super::chart::seed_state;

kit::names!(SessionMode { Warmup = "warmup", Endless = "endless", Marathon = "marathon", TimeAttack = "timeAttack" });
kit::names!(SessionEnd { Failed = "failed", Time = "time", Stopped = "stopped" });

#[derive(Clone, Copy, Debug)]
pub struct SessionRun {
    pub accuracy: f64,
    pub cleared: bool,
    pub score: f64,
    /// Seconds of audio played.
    pub duration: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub mode: SessionMode,
    pub history: Vec<String>,
    pub score: f64,
    pub target_rating: f64,
    pub drain_multiplier: f64,
    pub elapsed: f64,
    pub ended: Option<SessionEnd>,
}

fn clamp_rating(rating: f64) -> f64 {
    if rating.is_finite() { rating.clamp(1.0, 20.0) } else { 5.0 }
}

pub fn start_session(mode: SessionMode, start_rating: f64) -> SessionState {
    SessionState {
        mode,
        history: Vec::new(),
        score: 0.0,
        target_rating: clamp_rating(start_rating),
        drain_multiplier: 1.0,
        elapsed: 0.0,
        ended: None,
    }
}

pub fn next_rating(current: f64, run: &SessionRun) -> f64 {
    if !run.cleared {
        clamp_rating(current - 1.2)
    } else if run.accuracy > 0.97 {
        clamp_rating(current + 0.8)
    } else if run.accuracy > 0.9 {
        clamp_rating(current + 0.4)
    } else {
        clamp_rating(current)
    }
}

/// `(targetRating, drainMultiplier)`.
pub fn endless_step(songs_cleared: usize, base_rating: f64) -> (f64, f64) {
    let rating = clamp_rating(base_rating + (songs_cleared as f64 + 1.0).log2() * 1.5);
    (rating, 1.0 + songs_cleared as f64 * 0.08)
}

/// `time_limit` is of a time attack alone.
pub fn advance_session(
    state: &SessionState,
    chart_id: &str,
    run: &SessionRun,
    time_limit: Option<f64>,
) -> SessionState {
    let mut next = state.clone();
    if state.ended.is_some() {
        return next;
    }
    next.history.push(chart_id.to_owned());
    next.score += run.score.max(0.0);
    next.elapsed += run.duration.max(0.0);
    match state.mode {
        SessionMode::Warmup => next.target_rating = next_rating(state.target_rating, run),
        SessionMode::Endless => {
            if run.cleared {
                (next.target_rating, next.drain_multiplier) = endless_step(next.history.len(), state.target_rating);
            } else {
                next.ended = Some(SessionEnd::Failed);
            }
        }
        SessionMode::TimeAttack => {
            if time_limit.is_some_and(|limit| next.elapsed >= limit) {
                next.ended = Some(SessionEnd::Time);
            }
        }
        SessionMode::Marathon => {}
    }
    next
}

pub fn stop_session(mut state: SessionState) -> SessionState {
    state.ended = state.ended.or(Some(SessionEnd::Stopped));
    state
}

/// The next of `(id, rating)`, never one already played.
pub fn pick_next_chart<'a>(state: &SessionState, pool: &[(&'a str, Option<f64>)], seed: &str) -> Option<&'a str> {
    let fresh: Vec<_> = pool.iter().filter(|(id, _)| !state.history.iter().any(|had| had == id)).collect();
    if fresh.is_empty() {
        return None;
    }
    let mut rng = seed_state(&[seed, ":", &state.history.len().to_string()].concat());
    if matches!(state.mode, SessionMode::Marathon | SessionMode::TimeAttack) {
        return Some(fresh[(mulberry32(&mut rng) * fresh.len() as f64).floor() as usize].0);
    }
    let mut scored: Vec<(&str, f64)> = fresh
        .iter()
        .map(|(id, rating)| (*id, rating.map_or(f64::INFINITY, |r| (r - state.target_rating).abs())))
        .collect();
    scored.sort_by(|a, b| a.1.total_cmp(&b.1));
    let band = scored.len().div_ceil(3).clamp(1, 5);
    Some(scored[(mulberry32(&mut rng) * band as f64).floor() as usize].0)
}

/// The week's two fixed modifiers, the same for everybody.
pub fn weekly_modifier_keys(week_key: &str) -> Vec<&'static str> {
    let mut pool = ["bombs", "switching", "spin", "strictTiming", "oneTrack", "sRandom"];
    let mut rng = seed_state(&["slice-weekly:", week_key].concat());
    for i in (1..pool.len()).rev() {
        let j = (mulberry32(&mut rng) * (i + 1) as f64).floor() as usize;
        pool.swap(i, j);
    }
    let mut two = vec![pool[0], pool[1]];
    two.sort_unstable();
    two
}

/// `2026-W32` for the day `clock_ms` (`Date.now()`) falls in, in UTC.
pub fn week_key_of(clock_ms: f64) -> String {
    let day = (clock_ms / 86_400_000.0).floor() as i64;
    // 1 January 1970 was a Thursday; Monday is 1.
    let weekday = (day + 3).rem_euclid(7) + 1;
    let thursday = day + 4 - weekday;
    let (year, of_year) = year_of(thursday);
    format!("{year}-W{:02}", of_year / 7 + 1)
}

/// The year of a day since 1970, and the day within it from 0.
fn year_of(day: i64) -> (i64, i64) {
    let leap = |y: i64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let (mut year, mut left) = (1970, day);
    loop {
        let length = 365 + i64::from(leap(year));
        if left < 0 {
            year -= 1;
            left += 365 + i64::from(leap(year));
        } else if left >= length {
            left -= length;
            year += 1;
        } else {
            return (year, left);
        }
    }
}
