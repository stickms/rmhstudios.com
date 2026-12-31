//! The analyser (`beatmap/index.ts`): a chart from a track's samples, for a song that has none or an old one. The same
//! samples give the notes the TypeScript gives: `tests/beatmap.rs` holds the two together. What only the server or the
//! editor asks of it (a density bias, a spectrogram made elsewhere, `detectBpm`) is not here.

pub mod math;

mod attack;
mod audio;
mod charter;
mod envelope;
mod fft;
mod lowband;
mod onsets;
mod sections;
mod spectrum;
mod sustain;
mod tempo;

use std::collections::HashSet;

use serde::{Serialize, Serializer};

pub use envelope::PeakEnvelope;
pub use sections::Section;

use super::run::BEATMAP_VERSION;
use super::types::{BeatMap, Slices};
use math::{fixed, round};
use onsets::Onset;

const HINT_TOLERANCE: f64 = 0.04;

/// One detected onset, as stored for the editor.
#[derive(Clone, Debug, Serialize)]
pub struct StoredOnset {
    pub t: f64,
    pub s: f64,
    pub l: f64,
    pub h: f64,
    pub k: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct AnalysisArtefacts {
    pub envelope: PeakEnvelope,
    pub onsets: Vec<StoredOnset>,
    pub sections: Vec<Section>,
}

fn counts<S: Serializer>(all: &[(&'static str, usize)], to: S) -> Result<S::Ok, S::Error> {
    to.collect_map(all.iter().map(|(name, count)| (name, count)))
}

/// What is played and posted back. Written as JSON it is `analysisData`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedBeatmap {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub audio_url: String,
    pub bpm: f64,
    /// Expert, hard, normal, easy.
    pub slices: Slices,
    pub beats: Vec<f64>,
    #[serde(serialize_with = "counts")]
    pub note_counts: Vec<(&'static str, usize)>,
    pub tempo_confidence: f64,
    pub analysis_version: f64,
    pub artefacts: AnalysisArtefacts,
}

impl GeneratedBeatmap {
    /// The part the engine plays.
    pub fn beat_map(&self) -> BeatMap {
        BeatMap {
            id: self.id.clone(),
            name: self.name.clone(),
            artist: self.artist.clone(),
            audio_url: self.audio_url.clone(),
            bpm: self.bpm,
            slices: self.slices.clone(),
            analysis_version: Some(self.analysis_version),
            incompatible: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GenerateOptions {
    pub id: String,
    pub name: String,
    pub artist: String,
    /// The uploader's BPM: taken for its precision where it agrees with the audio at some octave.
    pub bpm_hint: Option<f64>,
}

pub fn reconcile_bpm(detected: f64, hint: Option<f64>) -> f64 {
    let Some(hint) = hint.filter(|h| h.is_finite() && *h > 0.0) else { return detected };
    if !detected.is_finite() || detected <= 0.0 {
        return hint;
    }
    [1.0, 2.0, 0.5, 4.0, 0.25]
        .iter()
        .map(|factor| hint * factor)
        .find(|candidate| (candidate - detected).abs() / detected <= HINT_TOLERANCE)
        .unwrap_or(detected)
}

/// Analyses a decoded track (`AudioBuffer`'s channels and sample rate) into a four-difficulty chart.
pub fn generate_beatmap(channels: &[Vec<f32>], rate: f64, options: GenerateOptions) -> GeneratedBeatmap {
    let prepared = audio::prepare_audio(channels, rate);
    let (samples, sample_rate, duration) = (&prepared.samples[..], prepared.sample_rate, prepared.duration);

    let spec = spectrum::compute_spectrogram(samples, sample_rate);
    let odf = onsets::onset_strength_signal(&spec, 1.0);
    let beat_odf = onsets::onset_strength_signal(&spec, onsets::BEAT_HIGH_WEIGHT);
    let tempo = tempo::estimate_tempo(&beat_odf, spec.frame_duration);

    let mut beats = tempo::track_beats(&beat_odf, spec.frame_duration, tempo.period_frames);
    let mut bpm = reconcile_bpm(tempo::bpm_from_beats(&beats, tempo.bpm), options.bpm_hint);
    if beats.len() < 4 {
        beats = tempo::synthetic_beats(duration, bpm);
    }

    let low = lowband::low_band_envelope(samples, sample_rate, spec.frames);
    let mut found = onsets::detect_onsets(&spec, &odf, (60.0 / bpm) * 4.0, &low);
    attack::refine_onset_times(&mut found, samples, sample_rate);

    let fit = if beats.len() >= 4 { tempo::fit_constant_tempo(&beats, duration) } else { None };
    if let Some((grid, fitted)) = fit {
        beats = grid;
        bpm = reconcile_bpm(fitted, options.bpm_hint);
    }
    if beats.len() >= 4 {
        beats = tempo::align_beats_to_onsets(&beats, found.iter().map(|onset| onset.time));
    }

    let mut quantized = charter::quantize_onsets(&found, &beats);
    // Read from the first quantisation: the grid's own notes below have no frame.
    let kept: HashSet<usize> = quantized.iter().map(|note| note.frame).collect();

    if quantized.len() < 8 {
        let grid: Vec<Onset> = beats[..beats.len().saturating_sub(1)]
            .iter()
            .enumerate()
            .map(|(index, &time)| Onset {
                time,
                strength: if index % 4 == 0 { 1.0 } else { 0.6 },
                low_ratio: if index % 2 == 0 { 1.0 } else { 0.0 },
                high_ratio: if index % 2 == 0 { 0.0 } else { 1.0 },
                ..Onset::default()
            })
            .collect();
        quantized = charter::quantize_onsets(&grid, &beats);
    }

    let sections = sections::detect_sections(&spec, &beats, duration);
    let charts = charter::build_charts(quantized, duration, &options.id, &sections);

    GeneratedBeatmap {
        id: options.id,
        name: options.name,
        artist: options.artist,
        audio_url: String::new(),
        bpm: round(bpm * 100.0) / 100.0,
        slices: Slices::Tiers(charts.slices),
        beats: beats.iter().map(|&t| fixed(t, 1000.0)).collect(),
        note_counts: charts.note_counts,
        tempo_confidence: fixed(tempo.confidence, 1000.0),
        analysis_version: BEATMAP_VERSION,
        artefacts: AnalysisArtefacts {
            envelope: envelope::compute_envelope(samples, sample_rate),
            onsets: found
                .iter()
                .map(|onset| StoredOnset {
                    t: fixed(onset.time, 1000.0),
                    s: fixed(onset.strength, 100.0),
                    l: fixed(onset.low_ratio, 100.0),
                    h: fixed(onset.high_ratio, 100.0),
                    k: kept.contains(&onset.frame),
                })
                .collect(),
            sections,
        },
    }
}
