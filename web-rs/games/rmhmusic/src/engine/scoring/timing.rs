//! `scoring/timing.ts`: scoring a run of taps against the beats of a metronome. Every time is ms on one clock.

pub const PERFECT_MS: f64 = 70.0;
pub const ZERO_MS: f64 = 200.0;
pub const DEBOUNCE_MS: f64 = 60.0;
pub const OUTPUT_LATENCY_MS: f64 = 40.0;
pub const MAX_LATENCY_MS: f64 = 500.0;
pub const EXTRA_TAP_COST: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TapScore {
    /// 0..100, whole.
    pub score: f64,
    pub hits: usize,
    pub early: usize,
    pub late: usize,
}

pub(crate) fn finite_sorted(xs: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = xs.iter().copied().filter(|x| x.is_finite()).collect();
    out.sort_by(f64::total_cmp);
    out
}

/// The latency to subtract for a profile's saved `latencyMs`.
pub fn effective_latency_ms(profile_latency_ms: f64) -> f64 {
    if !profile_latency_ms.is_finite() || profile_latency_ms == 0.0 {
        return OUTPUT_LATENCY_MS;
    }
    profile_latency_ms.clamp(-MAX_LATENCY_MS, MAX_LATENCY_MS)
}

/// The taps without key repeats and bounces, with the latency taken off.
pub(crate) fn kept_taps(taps: &[f64], latency_ms: f64) -> Vec<f64> {
    let latency = if latency_ms.is_finite() { latency_ms.clamp(-MAX_LATENCY_MS, MAX_LATENCY_MS) } else { 0.0 };
    let mut kept = Vec::new();
    let mut previous = f64::NEG_INFINITY;
    for tap in finite_sorted(taps) {
        if tap - previous >= DEBOUNCE_MS {
            kept.push(tap - latency);
        }
        previous = tap;
    }
    kept
}

/// The nearest beat not yet answered, and how far off the tap is (negative early).
pub(crate) fn nearest_open(beats: &[f64], answered: &[bool], t: f64) -> Option<(usize, f64)> {
    let mut nearest: Option<usize> = None;
    for i in 0..beats.len() {
        if answered[i] {
            continue;
        }
        if nearest.is_none_or(|n| (t - beats[i]).abs() < (t - beats[n]).abs()) {
            nearest = Some(i);
        }
    }
    nearest.map(|n| (n, t - beats[n]))
}

pub fn tap_score(beat_times: &[f64], taps: &[f64], latency_ms: f64) -> TapScore {
    let beats = finite_sorted(beat_times);
    if beats.is_empty() {
        return TapScore::default();
    }
    let from = beats[0] - ZERO_MS;
    let to = beats[beats.len() - 1] + ZERO_MS;
    let mut answered = vec![false; beats.len()];
    let mut points = 0.0;
    let mut extras = 0;
    let mut out = TapScore::default();
    for t in kept_taps(taps, latency_ms) {
        if t < from || t > to {
            continue;
        }
        let Some((nearest, off)) = nearest_open(&beats, &answered, t).filter(|(_, off)| off.abs() <= ZERO_MS) else {
            extras += 1;
            continue;
        };
        let distance = off.abs();
        answered[nearest] = true;
        points += if distance <= PERFECT_MS { 100.0 } else { 100.0 * (ZERO_MS - distance) / (ZERO_MS - PERFECT_MS) };
        if distance <= PERFECT_MS {
            out.hits += 1;
        } else if off < 0.0 {
            out.early += 1;
        } else {
            out.late += 1;
        }
    }
    let score = (points - f64::from(extras) * EXTRA_TAP_COST * 100.0) / beats.len() as f64;
    out.score = (score + 0.5).floor().clamp(0.0, 100.0);
    out
}
