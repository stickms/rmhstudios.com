//! `envelope.ts`: the waveform peaks the editor draws.

use serde::Serialize;

use super::math::round;
use crate::engine::nested_chart::to_base64;

const ENVELOPE_RATE: f64 = 200.0;

#[derive(Clone, Debug, Default, Serialize)]
pub struct PeakEnvelope {
    pub rate: f64,
    pub data: String,
}

pub fn compute_envelope(samples: &[f32], sample_rate: f64) -> PeakEnvelope {
    let per_bucket = 1.0f64.max(round(sample_rate / ENVELOPE_RATE));
    let rate = if sample_rate > 0.0 && sample_rate.is_finite() { sample_rate / per_bucket } else { ENVELOPE_RATE };
    let bytes: Vec<u8> = samples
        .chunks(per_bucket as usize)
        .map(|bucket| {
            let peak = bucket.iter().fold(0.0f32, |peak, v| if v.abs() > peak { v.abs() } else { peak });
            if peak >= 1.0 { 255 } else { round(f64::from(peak) * 255.0) as u8 }
        })
        .collect();
    PeakEnvelope { rate, data: to_base64(&bytes) }
}
