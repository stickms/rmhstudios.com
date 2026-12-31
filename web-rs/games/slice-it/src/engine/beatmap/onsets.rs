//! `onsets.ts`: SuperFlux and adaptive peak picking.

use super::math::{expm1, log2, round};
use super::spectrum::Spectrogram;
use super::sustain::measure_sustain_ends;

const LOW_BAND_HZ: f64 = 250.0;
const HIGH_BAND_HZ: f64 = 2000.0;
const BEAT_HIGH_HZ: f64 = 3000.0;
pub const BEAT_HIGH_WEIGHT: f64 = 0.2;
const FLUX_LAG: usize = 3;
const MAX_FILTER_RADIUS: usize = 1;
const PRE_MAX_S: f64 = 0.03;
const POST_MAX_S: f64 = 0.03;
const PRE_AVG_S: f64 = 0.15;
const POST_AVG_S: f64 = 0.1;
const DELTA_SIGMA: f64 = 0.55;
const MIN_ONSET_GAP_S: f64 = 0.03;
const BODY_FRAMES: usize = 3;

#[derive(Clone, Debug, Default)]
pub struct Onset {
    pub time: f64,
    pub strength: f64,
    pub frame: usize,
    pub low_ratio: f64,
    pub high_ratio: f64,
    pub sustain: f64,
    pub centroid: Option<f64>,
    pub hold_end: Option<f64>,
}

/// The detection function, one value per frame. `high_weight` turns down the hats for beat tracking.
pub fn onset_strength_signal(spec: &Spectrogram, high_weight: f64) -> Vec<f32> {
    let (frames, bands) = (spec.frames, spec.bands);
    let mut odf = vec![0.0f32; frames];
    if frames == 0 || bands == 0 {
        return odf;
    }
    let weight: Vec<f32> =
        spec.band_freqs.iter().map(|&hz| if hz >= BEAT_HIGH_HZ { high_weight as f32 } else { 1.0 }).collect();
    let mut filtered = vec![0.0f32; bands];
    for (f, value) in odf.iter_mut().enumerate().skip(FLUX_LAG) {
        let reference = spec.row(f - FLUX_LAG);
        for (b, out) in filtered.iter_mut().enumerate() {
            let near = &reference[b.saturating_sub(MAX_FILTER_RADIUS)..bands.min(b + MAX_FILTER_RADIUS + 1)];
            *out = near.iter().copied().fold(reference[b], f32::max);
        }
        let mut flux = 0.0f64;
        for ((now, before), weight) in spec.row(f).iter().zip(&filtered).zip(&weight) {
            let diff = f64::from(*now) - f64::from(*before);
            if diff > 0.0 {
                flux += diff * f64::from(*weight);
            }
        }
        *value = flux as f32;
    }
    odf
}

fn stats(signal: &[f32]) -> (f64, f64) {
    if signal.is_empty() {
        return (0.0, 0.0);
    }
    let n = signal.len() as f64;
    let mean = signal.iter().fold(0.0f64, |sum, v| sum + f64::from(*v)) / n;
    let variance = signal.iter().fold(0.0f64, |sum, v| {
        let d = f64::from(*v) - mean;
        sum + d * d
    });
    (mean, (variance / n).sqrt())
}

/// `(low, high, centroid)` of the attack's body.
fn body_profile(spec: &Spectrogram, frame: usize) -> (f64, f64, f64) {
    let (mut total, mut low, mut high, mut weighted) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let last = (spec.frames - 1).min(frame + BODY_FRAMES - 1);
    let octaves: Vec<f64> = spec.band_freqs.iter().map(|&hz| log2(hz)).collect();
    for f in frame..=last {
        for (b, &stored) in spec.row(f).iter().enumerate() {
            let value = expm1(f64::from(stored));
            let hz = spec.band_freqs[b];
            total += value;
            weighted += value * octaves[b];
            if hz < LOW_BAND_HZ {
                low += value;
            } else if hz >= HIGH_BAND_HZ {
                high += value;
            }
        }
    }
    if total.is_nan() || total <= 0.0 {
        return (0.0, 0.0, log2(1000.0));
    }
    (low / total, high / total, weighted / total)
}

pub fn detect_onsets(spec: &Spectrogram, odf: &[f32], max_sustain_seconds: f64, low_envelope: &[f32]) -> Vec<Onset> {
    let frames = spec.frames;
    if frames == 0 {
        return Vec::new();
    }
    let (mean, std) = stats(odf);
    let delta = std * DELTA_SIGMA;
    let frames_for = |seconds: f64| 1.0f64.max(round(seconds / spec.frame_duration)) as usize;
    let (pre_max, post_max) = (frames_for(PRE_MAX_S), frames_for(POST_MAX_S));
    let (pre_avg, post_avg) = (frames_for(PRE_AVG_S), frames_for(POST_AVG_S));
    let min_gap = frames_for(MIN_ONSET_GAP_S);

    let mut sorted = odf.to_vec();
    sorted.sort_by(f32::total_cmp);
    let p99 = sorted.get((sorted.len() as f64 * 0.99).floor() as usize).map_or(0.0, |v| f64::from(*v));
    let scale = if p99 > 0.0 { p99 } else { 1.0 };

    let mut onsets: Vec<Onset> = Vec::new();
    let mut last_frame: Option<usize> = None;
    for f in 1..frames {
        let value = f64::from(odf[f]);
        if value <= mean {
            continue;
        }
        let around = &odf[f.saturating_sub(pre_max)..=(frames - 1).min(f + post_max)];
        if around.iter().any(|&v| f64::from(v) > value) {
            continue;
        }
        let window = &odf[f.saturating_sub(pre_avg)..=(frames - 1).min(f + post_avg)];
        let sum = window.iter().fold(0.0f64, |sum, v| sum + f64::from(*v));
        if value < sum / window.len() as f64 + delta {
            continue;
        }
        if last_frame.is_some_and(|last| f - last < min_gap) {
            // The same attack seen twice: keep the higher.
            if onsets.last().is_some_and(|previous| value > previous.strength * scale) {
                onsets.pop();
            } else {
                continue;
            }
        }
        last_frame = Some(f);
        let (low, high, centroid) = body_profile(spec, f);
        onsets.push(Onset {
            time: spec.frame_time(f),
            strength: 1.0f64.min(value / scale),
            frame: f,
            low_ratio: low,
            high_ratio: high,
            sustain: 0.0,
            centroid: Some(centroid),
            hold_end: None,
        });
    }

    let ends = measure_sustain_ends(spec, &onsets, max_sustain_seconds, low_envelope);
    for (onset, end) in onsets.iter_mut().zip(ends) {
        if let Some(end) = end.filter(|&end| end > onset.time) {
            onset.hold_end = Some(end);
            onset.sustain = end - onset.time;
        }
    }
    onsets
}
