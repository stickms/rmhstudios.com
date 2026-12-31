//! `lib/studio/export/`: what an export covers, the WAV file and the dialogs' state.

use serde::{Deserialize, Serialize};

use super::grid::js_round;
use super::types::*;

pub const MAX_EXPORT_SECONDS: f64 = 600.0;
pub const TAIL_SECONDS: f64 = 2.0;
pub const WAV_HEADER_BYTES: f64 = 44.0;
pub const EXPORT_CHANNELS: u32 = 2;
/// The weekly challenge's upload limit (`challenge/shared.ts`).
pub const CHALLENGE_AUDIO_MAX_BYTES: f64 = 8.0 * 1024.0 * 1024.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportMode {
    #[default]
    Song,
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RangeRefusal {
    Empty,
    NoLoop,
    TooLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRange {
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_seconds: f64,
    /// The audio's length, a song's tail included.
    pub duration_seconds: f64,
}

pub fn beats_to_seconds(beats: f64, bpm: f64) -> f64 {
    beats * 60.0 / bpm
}

/// Muted tracks are out; when any is soloed only soloed ones are in.
pub fn audible_tracks(tracks: &[Track]) -> Vec<&Track> {
    let solo = tracks.iter().any(|t| t.soloed);
    tracks.iter().filter(|t| if solo { t.soloed } else { !t.muted }).collect()
}

// A comparison with NaN is false, as in the TypeScript.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub fn song_bounds(tracks: &[Track], clips: &Clips) -> Option<(f64, f64)> {
    let mut start = f64::INFINITY;
    let mut end = f64::NEG_INFINITY;
    for track in audible_tracks(tracks) {
        for clip in track.clip_ids.iter().filter_map(|id| clips.get(id)) {
            if clip.kind == ClipType::Automation || !(clip.duration_beats > 0.0) {
                continue;
            }
            start = start.min(clip.start_beat);
            end = end.max(clip.start_beat + clip.duration_beats);
        }
    }
    (start.is_finite() && end > start).then_some((start.max(0.0), end))
}

// A comparison with NaN is false, as in the TypeScript.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
/// The range, or why not, with the length it would have had.
pub fn export_range(
    mode: ExportMode,
    bpm: f64,
    tracks: &[Track],
    clips: &Clips,
    loop_start: f64,
    loop_end: f64,
) -> Result<ExportRange, (RangeRefusal, f64)> {
    let bpm = bpm.max(1.0);
    let (start_beat, end_beat, tail) = match mode {
        ExportMode::Loop => {
            if !(loop_end > loop_start) {
                return Err((RangeRefusal::NoLoop, 0.0));
            }
            (loop_start, loop_end, 0.0)
        }
        ExportMode::Song => {
            let (start, end) = song_bounds(tracks, clips).ok_or((RangeRefusal::Empty, 0.0))?;
            (start, end, TAIL_SECONDS)
        }
    };
    let duration_seconds = beats_to_seconds(end_beat - start_beat, bpm) + tail;
    if duration_seconds > MAX_EXPORT_SECONDS {
        return Err((RangeRefusal::TooLong, duration_seconds));
    }
    Ok(ExportRange { start_beat, end_beat, start_seconds: beats_to_seconds(start_beat, bpm), duration_seconds })
}

/// The size of the WAV file in bytes.
pub fn wav_bytes(duration_seconds: f64, sample_rate: f64, bit_depth: u32, channels: u32) -> f64 {
    let frames = (duration_seconds * sample_rate).ceil();
    WAV_HEADER_BYTES + frames * f64::from(channels) * f64::from(bit_depth / 8)
}

/// The size of a 16-bit render and whether an entry may be that large.
pub fn challenge_fit(duration_seconds: f64, sample_rate: f64) -> (f64, bool) {
    let bytes = wav_bytes(duration_seconds, sample_rate, 16, 2);
    (bytes, bytes <= CHALLENGE_AUDIO_MAX_BYTES)
}

pub fn wav_header(sample_rate: u32, channels: u16, bit_depth: u16, frames: u32) -> [u8; 44] {
    let block = channels * bit_depth / 8;
    let data = frames * u32::from(block);
    let mut out = [0; 44];
    let mut at = 0;
    let mut put = |bytes: &[u8]| {
        out[at..at + bytes.len()].copy_from_slice(bytes);
        at += bytes.len();
    };
    put(b"RIFF");
    put(&(36 + data).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    put(&1u16.to_le_bytes());
    put(&channels.to_le_bytes());
    put(&sample_rate.to_le_bytes());
    put(&(sample_rate * u32::from(block)).to_le_bytes());
    put(&block.to_le_bytes());
    put(&bit_depth.to_le_bytes());
    put(b"data");
    put(&data.to_le_bytes());
    out
}

/// One sample as a signed integer, clipped first; NaN is silence.
pub fn quantize_sample(sample: f64, bit_depth: u16) -> i32 {
    let s = if sample.is_nan() { 0.0 } else { sample.clamp(-1.0, 1.0) };
    let scale: f64 = if bit_depth == 16 { 32768.0 } else { 8_388_608.0 };
    js_round(if s < 0.0 { s * scale } else { s * (scale - 1.0) }) as i32
}

/// Planar channels as a WAV file.
pub fn encode_wav(channels: &[Vec<f32>], sample_rate: u32, bit_depth: u16) -> Vec<u8> {
    let frames = channels.iter().map(Vec::len).max().unwrap_or(0);
    let bytes = usize::from(bit_depth / 8);
    let mut out = Vec::with_capacity(44 + frames * channels.len() * bytes);
    out.extend(wav_header(sample_rate, channels.len() as u16, bit_depth, frames as u32));
    for i in 0..frames {
        for channel in channels {
            let v = quantize_sample(channel.get(i).copied().unwrap_or(0.0).into(), bit_depth);
            out.extend_from_slice(&v.to_le_bytes()[..bytes]);
        }
    }
    out
}

/// `m:ss`.
pub fn format_clock(seconds: f64) -> String {
    let total = js_round(seconds).max(0.0) as u64;
    let pad = if total % 60 < 10 { "0" } else { "" };
    format!("{}:{pad}{}", total / 60, total % 60)
}

/// A file name that is safe on every system, without extension (`lib/shared/download.ts`).
pub fn safe_file_name(name: &str) -> String {
    let printable: String = name.chars().filter(|c| *c > '\u{1f}' && *c != '\u{7f}').collect();
    let kept: String = printable.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    let one_spaced = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let cleaned = one_spaced.trim_start_matches('.').trim_end_matches(['.', ' ']);
    let cut = super::project::cut(cleaned, 80);
    if cut.is_empty() { "project".into() } else { cut }
}

/// The mix export the dialog and the challenge button watch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MixState {
    #[default]
    Idle,
    Rendering {
        fraction: f64,
        elapsed_ms: f64,
        total_ms: f64,
    },
    Done,
    Cancelled,
    /// None: the render itself failed.
    Error(Option<RangeRefusal>),
}
