//! `tempo.ts`: the tempo, the beat tracker and the grid fit.

use super::math::{exp, ln, log2, round};

const MIN_BPM: f64 = 60.0;
const MAX_BPM: f64 = 210.0;
const PRIOR_CENTRE_BPM: f64 = 125.0;
const PRIOR_WIDTH: f64 = 0.9;
const COMB: [(usize, f64); 4] = [(1, 1.0), (2, 0.6), (3, 0.4), (4, 0.25)];
const TRANSITION_TIGHTNESS: f64 = 320.0;
const GRID_FIT_TOLERANCE_S: f64 = 0.012;
const MIN_BEATS_FOR_FIT: usize = 16;

pub struct TempoEstimate {
    pub bpm: f64,
    pub period_frames: f64,
    pub confidence: f64,
}

fn autocorrelate(signal: &[f32], min_lag: usize, max_lag: usize) -> Vec<f64> {
    let mut out = vec![0.0f64; max_lag + 1];
    let n = signal.len();
    let mean = signal.iter().fold(0.0f64, |sum, v| sum + f64::from(*v)) / n.max(1) as f64;
    for (lag, value) in out.iter_mut().enumerate().skip(min_lag) {
        if n <= lag {
            continue;
        }
        let mut sum = 0.0f64;
        for (a, b) in signal[..n - lag].iter().zip(&signal[lag..]) {
            sum += (f64::from(*a) - mean) * (f64::from(*b) - mean);
        }
        *value = sum / (n - lag) as f64;
    }
    out
}

pub fn estimate_tempo(odf: &[f32], frame_duration: f64) -> TempoEstimate {
    let min_lag = 2.0f64.max((60.0 / MAX_BPM / frame_duration).floor()) as usize;
    let max_lag = (min_lag + 1).max((60.0 / MIN_BPM / frame_duration).ceil() as usize);
    if odf.len() < max_lag * 2 {
        return TempoEstimate { bpm: 120.0, period_frames: 60.0 / 120.0 / frame_duration, confidence: 0.0 };
    }
    let acf = autocorrelate(odf, min_lag, (odf.len() - 1).min(max_lag * 4));

    let (mut best_lag, mut best) = (min_lag, f64::NEG_INFINITY);
    let (mut score_sum, mut score_count) = (0.0f64, 0u32);
    for lag in min_lag..=max_lag {
        let mut score = 0.0;
        for (harmonic, weight) in COMB {
            let at = lag * harmonic;
            if at >= acf.len() {
                break;
            }
            let mut peak = acf[at];
            if at > 0 {
                peak = peak.max(acf[at - 1]);
            }
            if at + 1 < acf.len() {
                peak = peak.max(acf[at + 1]);
            }
            score += weight * peak;
        }
        let bpm = 60.0 / (lag as f64 * frame_duration);
        let octaves = log2(bpm / PRIOR_CENTRE_BPM) / PRIOR_WIDTH;
        score *= exp(-0.5 * (octaves * octaves));
        score_sum += score;
        score_count += 1;
        if score > best {
            best = score;
            best_lag = lag;
        }
    }
    let mean = if score_count > 0 { score_sum / f64::from(score_count) } else { 0.0 };
    let confidence = if best > 0.0 && mean > 0.0 { 1.0f64.min(1.0 - mean / best) } else { 0.0 };
    TempoEstimate { bpm: 60.0 / (best_lag as f64 * frame_duration), period_frames: best_lag as f64, confidence }
}

/// Ellis's dynamic-programming tracker. Beat times in seconds.
pub fn track_beats(odf: &[f32], frame_duration: f64, period_frames: f64) -> Vec<f64> {
    let n = odf.len();
    if n == 0 || period_frames < 2.0 {
        return Vec::new();
    }
    let peak = odf.iter().fold(0.0f64, |m, v| m.max(f64::from(*v)));
    if peak <= 0.0 {
        return Vec::new();
    }
    let search_start = round(-2.0 * period_frames) as i64;
    let search_end = round(-period_frames / 2.0) as i64;
    let transition: Vec<f64> = (search_start..=search_end)
        .map(|offset| {
            let log = ln(-offset as f64 / period_frames);
            -TRANSITION_TIGHTNESS * (log * log)
        })
        .collect();

    let mut cumulative = vec![0.0f64; n];
    let mut backlink = vec![None::<usize>; n];
    for i in 0..n {
        let mut best = f64::NEG_INFINITY;
        let mut best_index = None;
        for (k, cost) in transition.iter().enumerate() {
            let j = i as i64 + search_start + k as i64;
            if j < 0 {
                continue;
            }
            let j = j as usize;
            if j >= i {
                break;
            }
            let score = cumulative[j] + cost;
            if score > best {
                best = score;
                best_index = Some(j);
            }
        }
        let local = f64::from(odf[i]) / peak;
        cumulative[i] = if best_index.is_some() { local + best } else { local };
        backlink[i] = best_index;
    }

    let mut end = n - 1;
    let mut end_score = f64::NEG_INFINITY;
    let tail = (n as f64 - round(period_frames * 2.0)).max(0.0) as usize;
    for (i, &score) in cumulative.iter().enumerate().skip(tail) {
        if score > end_score {
            end_score = score;
            end = i;
        }
    }

    let mut beats = Vec::new();
    let mut cursor = Some(end);
    while let Some(at) = cursor {
        beats.push(at as f64 * frame_duration);
        cursor = backlink[at];
    }
    beats.reverse();
    beats
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

pub fn bpm_from_beats(beats: &[f64], fallback: f64) -> f64 {
    if beats.len() < 4 {
        return fallback;
    }
    let intervals: Vec<f64> = beats.windows(2).map(|w| w[1] - w[0]).filter(|&d| d > 0.2 && d < 2.0).collect();
    if intervals.is_empty() {
        return fallback;
    }
    let bpm = 60.0 / median(intervals);
    if bpm.is_finite() && bpm > 0.0 { bpm } else { fallback }
}

pub fn synthetic_beats(duration: f64, bpm: f64) -> Vec<f64> {
    let interval = 60.0 / if bpm > 0.0 { bpm } else { 120.0 };
    let mut beats = Vec::new();
    let mut t = 0.0;
    while t < duration {
        beats.push(t);
        t += interval;
    }
    beats
}

/// The grid of a track made to a click, and its BPM; None where the tracked beats are not a straight line.
pub fn fit_constant_tempo(beats: &[f64], duration: f64) -> Option<(Vec<f64>, f64)> {
    if beats.len() < MIN_BEATS_FOR_FIT {
        return None;
    }
    let rough = median(beats.windows(2).map(|w| w[1] - w[0]).collect());
    if !(rough > 0.2 && rough < 2.0) {
        return None;
    }
    let mut index = vec![0.0f64];
    for w in beats.windows(2) {
        let previous = index[index.len() - 1];
        index.push(previous + 1.0f64.max(round((w[1] - w[0]) / rough)));
    }
    let step = 4.max(beats.len() / 8);
    let slopes: Vec<f64> =
        (0..beats.len() - step).map(|i| (beats[i + step] - beats[i]) / (index[i + step] - index[i])).collect();
    let period = median(slopes);
    if !(period > 0.2 && period < 2.0) {
        return None;
    }
    let origin = median(beats.iter().zip(&index).map(|(t, i)| t - i * period).collect());
    let error = median(beats.iter().zip(&index).map(|(t, i)| (t - (origin + i * period)).abs()).collect());
    if error > GRID_FIT_TOLERANCE_S {
        return None;
    }
    let mut grid = Vec::new();
    let mut k = (-origin / period).ceil();
    while origin + k * period <= duration + period {
        grid.push(origin + k * period);
        k += 1.0;
    }
    (grid.len() >= 4).then_some((grid, 60.0 / period))
}

/// Shifts the grid by the median of how far the onsets near its beats are from them.
pub fn align_beats_to_onsets(beats: &[f64], onset_times: impl Iterator<Item = f64>) -> Vec<f64> {
    const MAX_OFFSET: f64 = 0.06;
    const MAX_SHIFT: f64 = 0.05;
    if beats.len() < 2 {
        return beats.to_vec();
    }
    let mut votes = Vec::new();
    for t in onset_times {
        let (mut lo, mut hi) = (0, beats.len() - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if beats[mid] < t {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let nearest =
            if lo > 0 && (beats[lo - 1] - t).abs() < (beats[lo] - t).abs() { beats[lo - 1] } else { beats[lo] };
        let offset = t - nearest;
        if offset.abs() <= MAX_OFFSET {
            votes.push(offset);
        }
    }
    if votes.len() < 8 {
        return beats.to_vec();
    }
    let shift = median(votes);
    if shift.abs() > MAX_SHIFT {
        return beats.to_vec();
    }
    beats.iter().map(|t| t + shift).collect()
}
