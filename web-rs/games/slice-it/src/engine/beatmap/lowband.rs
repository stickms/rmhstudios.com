//! `lowband.ts`: the low-passed loudness, one value per spectrogram frame.

use std::f64::consts::PI;

use super::math::exp;
use super::spectrum::{FRAME_SIZE, HOP_SIZE};

const LOW_BAND_CUTOFF_HZ: f64 = 150.0;

pub fn low_band_envelope(samples: &[f32], sample_rate: f64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; frames];
    if frames == 0 || samples.is_empty() {
        return out;
    }
    let alpha = 1.0 - exp((-2.0 * PI * LOW_BAND_CUTOFF_HZ) / sample_rate);
    let (mut y1, mut y2) = (0.0f64, 0.0f64);
    let mut prefix = Vec::with_capacity(samples.len() + 1);
    let mut sum = 0.0f64;
    prefix.push(sum);
    for &sample in samples {
        y1 += alpha * (f64::from(sample) - y1);
        y2 += alpha * (y1 - y2);
        let filtered = f64::from(y2 as f32);
        sum += filtered * filtered;
        prefix.push(sum);
    }
    for (f, value) in out.iter_mut().enumerate() {
        let start = f * HOP_SIZE;
        let end = samples.len().min(start + FRAME_SIZE);
        if end <= start {
            break;
        }
        *value = ((prefix[end] - prefix[start]) / (end - start) as f64).sqrt() as f32;
    }
    out
}
