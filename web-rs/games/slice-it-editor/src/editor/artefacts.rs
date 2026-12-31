//! The stored analysis a re-chart runs from (`artefacts.ts`). The page asks for the song
//! (`api_client::song_request`), reads it with [`read_analysis`] and builds with [`build_artefacts`]; the store holds
//! the result, so one request serves a session.

use serde::{Deserialize, Serialize};

use super::analysis::charter::{QuantizedNote, quantize_onsets};
use super::analysis::envelope::PeakEnvelope;
use super::analysis::onsets::Onset;
use super::analysis::tempo::synthetic_beats;
use crate::engine::types::{Slice, SliceType, Slices};

/// `ENVELOPE_RATE`.
pub const ENVELOPE_RATE: f64 = 50.0;

/// A detected onset the timeline draws and can make a note of.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GhostOnset {
    pub time: f64,
    pub strength: f64,
    pub lane: i32,
    pub kept: bool,
}

const LOW_LANE_BIAS: f64 = 0.42;
const HIGH_LANE_BIAS: f64 = 0.3;

/// The charter's lane rule for a stored onset.
pub fn suggest_lane(low: f64, high: f64, keys: i32) -> i32 {
    if low < LOW_LANE_BIAS && high >= HIGH_LANE_BIAS { 1.min(keys - 1) } else { 0 }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionMark {
    pub start: f64,
    pub end: f64,
    pub label: String,
    pub energy: f64,
}

#[derive(Debug)]
pub struct EditorArtefacts {
    pub song_id: String,
    pub duration: f64,
    pub beats: Vec<f64>,
    /// What the charter selects from.
    pub pool: Vec<QuantizedNote>,
    /// Peaks, 0 to 255; empty when not stored.
    pub envelope: Vec<u8>,
    pub envelope_rate: f64,
    pub ghosts: Vec<GhostOnset>,
    pub sections: Vec<SectionMark>,
    /// False: no stored analysis, and the densest open chart stood in (`source`).
    pub from_analysis: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawOnset {
    pub t: Option<f64>,
    pub s: Option<f64>,
    pub l: Option<f64>,
    pub h: Option<f64>,
    pub k: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawEnvelope {
    pub rate: Option<f64>,
    pub data: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct RawArtefacts {
    pub envelope: Option<RawEnvelope>,
    pub onsets: Option<Vec<RawOnset>>,
    pub sections: Option<Vec<SectionMark>>,
}

/// `Song.analysisData`, as far as the editor reads it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct StoredAnalysis {
    pub beats: Option<Vec<f64>>,
    pub slices: Slices,
    pub artefacts: Option<RawArtefacts>,
}

/// The analysis of `GET /api/slice-it/songs/{id}`'s answer; None when it has none or cannot be read.
pub fn read_analysis(body: &str) -> Option<StoredAnalysis> {
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Song {
        analysis_data: Option<StoredAnalysis>,
    }
    kit::json::read::<Song>(body)?.analysis_data
}

/// The densest tier of a stored analysis: the nearest to the onset list that is kept.
fn densest_slices(analysis: &StoredAnalysis) -> &[Slice] {
    match &analysis.slices {
        Slices::Flat(list) => list,
        Slices::Tiers(_) => ["expert", "hard", "normal", "easy"]
            .iter()
            .filter_map(|name| analysis.slices.tier(name))
            .find(|list| !list.is_empty())
            .map_or(&[], Vec::as_slice),
    }
}

fn base64_bytes(text: &str) -> Vec<u8> {
    let (mut out, mut held, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

/// The envelope as the analyser writes one.
pub fn decode_envelope(envelope: &PeakEnvelope) -> Vec<u8> {
    base64_bytes(&envelope.data)
}

pub struct ArtefactsInput<'a> {
    pub song_id: &'a str,
    pub duration: f64,
    pub bpm: f64,
    /// The densest open chart, for a song with no stored analysis.
    pub fallback: &'a [Slice],
}

pub fn build_artefacts(input: &ArtefactsInput, analysis: Option<&StoredAnalysis>) -> EditorArtefacts {
    let beats = match analysis.and_then(|a| a.beats.as_ref()).filter(|b| b.len() >= 4) {
        Some(beats) => beats.clone(),
        None => synthetic_beats(input.duration, if input.bpm > 0.0 { input.bpm } else { 120.0 }),
    };
    let stored = analysis.map_or(&[][..], densest_slices);
    let from_analysis = !stored.is_empty();
    let slices = if from_analysis { stored } else { input.fallback };
    let artefacts = analysis.and_then(|a| a.artefacts.as_ref());
    let envelope = artefacts.and_then(|a| a.envelope.as_ref());
    let mut ghosts: Vec<GhostOnset> = artefacts
        .and_then(|a| a.onsets.as_deref())
        .unwrap_or_default()
        .iter()
        .filter_map(|onset| {
            Some(GhostOnset {
                time: onset.t.filter(|t| t.is_finite())?,
                strength: onset.s.unwrap_or(0.5),
                lane: suggest_lane(onset.l.unwrap_or(0.0), onset.h.unwrap_or(0.0), 2),
                kept: onset.k.unwrap_or(false),
            })
        })
        .collect();
    ghosts.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    EditorArtefacts {
        song_id: input.song_id.to_owned(),
        duration: input.duration,
        pool: pool_from_slices(slices, &beats),
        beats,
        envelope: envelope.map_or_else(Vec::new, |e| base64_bytes(&e.data)),
        envelope_rate: envelope.and_then(|e| e.rate).unwrap_or(ENVELOPE_RATE),
        ghosts,
        sections: artefacts.and_then(|a| a.sections.clone()).unwrap_or_default(),
        from_analysis,
    }
}

/// How much a note counts when the budget is tight, by its subdivision.
fn strength_by_quant(quant: f64) -> f64 {
    [(1.0, 1.0), (2.0, 0.86), (3.0, 0.78), (4.0, 0.72), (6.0, 0.64), (8.0, 0.58)]
        .iter()
        .find(|(q, _)| *q == quant)
        .map_or(0.5, |(_, strength)| *strength)
}

/// The charter's input rebuilt from a note list.
pub fn pool_from_slices(slices: &[Slice], beats: &[f64]) -> Vec<QuantizedNote> {
    let onsets: Vec<Onset> = slices
        .iter()
        .map(|slice| Onset {
            time: slice.time,
            strength: strength_by_quant(slice.quant.unwrap_or(16.0)),
            // The lane the generator chose says which way the bias fell.
            low_ratio: if slice.lane == 0 { 1.0 } else { 0.0 },
            high_ratio: if slice.lane == 0 { 0.0 } else { 1.0 },
            sustain: if slice.kind == SliceType::Long { slice.duration.unwrap_or(0.0) } else { 0.0 },
            ..Onset::default()
        })
        .collect();
    quantize_onsets(&onsets, beats)
}
