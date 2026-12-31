//! `attack.ts`: where a sound actually starts.

use super::math::round;
use super::onsets::Onset;

const ENV_HOP_S: f64 = 0.001;
const ENV_WINDOW_S: f64 = 0.003;
const SEARCH_BEFORE_S: f64 = 0.03;
const SEARCH_AFTER_S: f64 = 0.03;
const MAX_SHIFT_S: f64 = 0.025;
const RISE_FRACTION: f64 = 0.2;

pub fn refine_attack_time(samples: &[f32], sample_rate: f64, approx: f64) -> f64 {
    let hop = 1.0f64.max(round(ENV_HOP_S * sample_rate));
    let win = 2.0f64.max(round(ENV_WINDOW_S * sample_rate));
    let from = 0.0f64.max(((approx - SEARCH_BEFORE_S) * sample_rate).floor());
    let to = (samples.len() as f64 - win - 1.0).min(((approx + SEARCH_AFTER_S) * sample_rate).ceil());
    if to - from < hop * 8.0 {
        return approx;
    }
    let count = ((to - from) / hop).floor() as usize;
    let mut env = vec![0.0f32; count];
    let (mut peak, mut peak_index) = (0.0f64, 0);
    for (j, out) in env.iter_mut().enumerate() {
        let start = from as usize + j * hop as usize;
        let sum = samples[start..=start + win as usize]
            .windows(2)
            .fold(0.0f64, |sum, w| sum + (f64::from(w[1]) - f64::from(w[0])).abs());
        let value = sum / win;
        *out = value as f32;
        if value > peak {
            peak = value;
            peak_index = j;
        }
    }
    if peak.is_nan() || peak <= 1e-4 {
        return approx;
    }
    let floor = env[..=peak_index].iter().fold(f64::INFINITY, |m, v| m.min(f64::from(*v)));
    if peak <= floor * 1.8 {
        return approx;
    }
    let threshold = floor + (peak - floor) * RISE_FRACTION;
    let mut j = peak_index;
    while j > 0 && f64::from(env[j - 1]) >= threshold {
        j -= 1;
    }
    let refined = (from + j as f64 * hop + win / 2.0) / sample_rate;
    if (refined - approx).abs() <= MAX_SHIFT_S { refined } else { approx }
}

pub fn refine_onset_times(onsets: &mut [Onset], samples: &[f32], sample_rate: f64) {
    for onset in onsets {
        onset.time = refine_attack_time(samples, sample_rate, onset.time);
    }
}
