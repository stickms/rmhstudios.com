//! `audio.ts`: folds to mono and decimates to the analysis rate.

use std::borrow::Cow;

pub const ANALYSIS_SAMPLE_RATE: f64 = 22050.0;

/// Fold every channel down to one, averaging.
pub fn to_mono(channels: &[Vec<f32>]) -> Cow<'_, [f32]> {
    let Some((first, others)) = channels.split_first() else { return Cow::Borrowed(&[]) };
    if others.is_empty() {
        return Cow::Borrowed(first);
    }
    let mut out = first.clone();
    for data in others {
        for (sum, sample) in out.iter_mut().zip(data) {
            *sum = (f64::from(*sum) + f64::from(*sample)) as f32;
        }
    }
    let used = channels.len() as f64;
    for sample in &mut out {
        *sample = (f64::from(*sample) / used) as f32;
    }
    Cow::Owned(out)
}

pub fn resample_mono(input: Cow<'_, [f32]>, from_rate: f64, to_rate: f64) -> Cow<'_, [f32]> {
    if from_rate <= to_rate || !from_rate.is_finite() || from_rate <= 0.0 {
        return input;
    }
    let ratio = from_rate / to_rate;
    let length = (input.len() as f64 / ratio).floor() as usize;
    let width = 1.max(ratio.floor() as usize);
    let out = (0..length).map(|i| {
        let start = (i as f64 * ratio).floor() as usize;
        let taken = input.get(start..input.len().min(start + width)).unwrap_or_default();
        let sum = taken.iter().fold(0.0f64, |sum, sample| sum + f64::from(*sample));
        if taken.is_empty() { 0.0 } else { (sum / taken.len() as f64) as f32 }
    });
    Cow::Owned(out.collect())
}

pub struct PreparedAudio<'a> {
    pub samples: Cow<'a, [f32]>,
    pub sample_rate: f64,
    /// Seconds, from the original buffer: decimation rounds.
    pub duration: f64,
}

pub fn prepare_audio(channels: &[Vec<f32>], rate: f64) -> PreparedAudio<'_> {
    let mono = to_mono(channels);
    let source = if rate > 0.0 { rate } else { 44100.0 };
    let duration = mono.len() as f64 / source;
    let samples = resample_mono(mono, source, ANALYSIS_SAMPLE_RATE);
    PreparedAudio { samples, sample_rate: source.min(ANALYSIS_SAMPLE_RATE), duration }
}
