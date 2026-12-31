//! `lib/studio/record.ts` and `record-commit.ts`: a take from timestamped note events in transport seconds.

use serde::{Deserialize, Serialize};

use super::grid::js_round;
use super::history::Label;
use super::store::{RecordPhase, Store};
use super::types::*;

pub const QUANTIZE_VALUES: [Quantize; 4] = [Quantize::Off, Quantize::Quarter, Quantize::Eighth, Quantize::Sixteenth];
pub const MAX_INPUT_LATENCY_MS: f64 = 200.0;
/// The shortest note a take keeps with quantize off, in beats.
pub const MIN_NOTE_BEATS: f64 = 1.0 / 32.0;

pub fn grid_beats(q: Quantize) -> Option<f64> {
    match q {
        Quantize::Quarter => Some(1.0),
        Quantize::Eighth => Some(0.5),
        Quantize::Sixteenth => Some(0.25),
        Quantize::Off => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecordEvent {
    /// Down, not up.
    pub on: bool,
    pub pitch: i32,
    pub velocity: f64,
    /// Transport seconds.
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeOptions {
    pub bpm: f64,
    pub beats_per_bar: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub latency_ms: f64,
    pub quantize: Quantize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Take {
    /// The bar line where recording started.
    pub start_beat: f64,
    /// A whole number of bars, at least one.
    pub duration_beats: f64,
    /// Relative to `start_beat`, ordered by start.
    pub notes: Vec<MidiNote>,
}

struct Raw {
    pitch: i32,
    start: f64,
    end: f64,
    velocity: f64,
}

/// None when no note was played.
pub fn build_take(events: &[RecordEvent], o: &TakeOptions, mut new_id: impl FnMut() -> String) -> Option<Take> {
    let bpm = if o.bpm > 0.0 { o.bpm } else { 120.0 };
    let per_bar = js_round(o.beats_per_bar).max(1.0);
    let latency = if o.latency_ms.is_finite() { o.latency_ms.clamp(0.0, MAX_INPUT_LATENCY_MS) } else { 0.0 } / 1000.0;
    let grid = grid_beats(o.quantize);
    let beats = |seconds: f64| seconds * bpm / 60.0;
    let start_beat = beats(o.start_seconds);
    let end_beat = beats(o.end_seconds);
    let bar_start = (start_beat / per_bar + 1e-9).floor() * per_bar;

    let mut open: Vec<(i32, f64, f64)> = Vec::new();
    let mut raw: Vec<Raw> = Vec::new();
    let close = |open: &mut Vec<(i32, f64, f64)>, raw: &mut Vec<Raw>, pitch: i32, at: f64| {
        if let Some(i) = open.iter().position(|(p, ..)| *p == pitch) {
            let (_, start, velocity) = open.remove(i);
            raw.push(Raw { pitch, start, end: start.max(at), velocity });
        }
    };
    let mut ordered = events.to_vec();
    ordered.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    for e in ordered {
        if e.seconds > o.end_seconds || !e.seconds.is_finite() || !(0..=127).contains(&e.pitch) {
            continue;
        }
        let at = start_beat.max(beats(e.seconds - latency));
        close(&mut open, &mut raw, e.pitch, at);
        if e.on {
            open.push((e.pitch, at, js_round(e.velocity).clamp(1.0, 127.0)));
        }
    }
    let finish = end_beat.max(start_beat);
    let held: Vec<i32> = open.iter().map(|(p, ..)| *p).collect();
    for pitch in held {
        close(&mut open, &mut raw, pitch, finish);
    }
    if raw.is_empty() {
        return None;
    }
    for n in &mut raw {
        if let Some(grid) = grid {
            n.start = start_beat.max(js_round(n.start / grid) * grid);
            n.end = (n.start + grid).max(js_round(n.end / grid) * grid);
        } else {
            n.end = (n.start + MIN_NOTE_BEATS).max(n.end);
        }
    }
    raw.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    let notes: Vec<MidiNote> = raw
        .into_iter()
        .map(|n| MidiNote {
            id: new_id(),
            pitch: n.pitch,
            start_beat: n.start - bar_start,
            duration_beats: n.end - n.start,
            velocity: n.velocity,
        })
        .collect();
    let last = notes.iter().fold(0.0_f64, |m, n| m.max(n.start_beat + n.duration_beats));
    let bars = (last / per_bar - 1e-9).ceil().max(1.0);
    Some(Take { start_beat: bar_start, duration_beats: bars * per_bar, notes })
}

/// What the recorder watches of the store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watch {
    pub is_recording: bool,
    pub is_playing: bool,
    pub loop_enabled: bool,
    pub record_phase: RecordPhase,
}

impl Watch {
    pub fn of(s: &Store) -> Self {
        Self {
            is_recording: s.is_recording,
            is_playing: s.is_playing,
            loop_enabled: s.loop_enabled,
            record_phase: s.record_phase,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reaction {
    Begin,
    End,
    /// The transport stopped, or the loop was switched on, under a running take.
    StopTake,
    /// Play was pressed during the count-in bar.
    CancelCountIn,
}

pub fn reaction(s: Watch, prev: Watch) -> Option<Reaction> {
    if s.is_recording && !prev.is_recording {
        return Some(Reaction::Begin);
    }
    if !s.is_recording && prev.is_recording {
        return Some(Reaction::End);
    }
    if !s.is_recording {
        return None;
    }
    if s.record_phase == RecordPhase::CountIn && s.is_playing && !prev.is_playing {
        return Some(Reaction::CancelCountIn);
    }
    let recording = s.record_phase == RecordPhase::Recording;
    if recording && (prev.is_playing && !s.is_playing || s.loop_enabled && !prev.loop_enabled) {
        return Some(Reaction::StopTake);
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoArmedTrack,
    LoopOn,
}

/// Why a take cannot start now.
pub fn refusal(s: &Store) -> Option<Refusal> {
    if !s.tracks.iter().any(|t| t.kind == TrackType::Midi && t.armed) {
        return Some(Refusal::NoArmedTrack);
    }
    s.loop_enabled.then_some(Refusal::LoopOn)
}

/// One clip per track; none when no note was played. `tracks` is each track's id and colour.
pub fn take_clips(
    tracks: &[(String, String)],
    events: &[RecordEvent],
    options: &TakeOptions,
    clip_name: &str,
    mut new_id: impl FnMut() -> String,
) -> Vec<Clip> {
    let mut clips = Vec::new();
    for (track_id, color) in tracks {
        let Some(take) = build_take(events, options, &mut new_id) else { continue };
        clips.push(Clip {
            id: new_id(),
            track_id: track_id.clone(),
            kind: ClipType::Midi,
            name: clip_name.into(),
            start_beat: take.start_beat,
            duration_beats: take.duration_beats,
            color: color.clone(),
            notes: Some(take.notes),
            ..Clip::default()
        });
    }
    clips
}

/// Adds the clips as the step "Record take". False when there was nothing to add.
pub fn commit_take_clips(s: &mut Store, clips: Vec<Clip>) -> bool {
    if clips.is_empty() {
        return false;
    }
    s.run_step(Label::RecordTake, |s| {
        for clip in clips {
            s.add_clip(clip);
        }
    });
    true
}
