//! `convert.ts`: a project as a MIDI file and back, and pattern flattening (which the mix also plays).

use serde::{Deserialize, Serialize};

use super::smf::{SMF_PPQ, SmfEvent, SmfFile, SmfMessage};
use crate::engine::constants::PAD_NOTES;
use crate::engine::grid::js_round;
use crate::engine::types::*;

/// General MIDI percussion (channel 10, zero-based 9).
pub const DRUM_CHANNEL: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatNote {
    pub pitch: i32,
    /// From the clip's start.
    pub start_beat: f64,
    pub duration_beats: f64,
    /// 1 to 127.
    pub velocity: f64,
}

/// Step velocity is kept 0 to 127; a value of 1 or less is a fraction.
fn step_velocity(v: f64) -> f64 {
    let scaled = if v > 0.0 && v <= 1.0 { v * 127.0 } else { v };
    js_round(scaled).clamp(1.0, 127.0)
}

fn drum_pitch(instrument_id: &str, pitch: Option<i32>) -> i32 {
    if let Some(pitch) = pitch {
        return pitch.clamp(0, 127);
    }
    let pad = instrument_id
        .strip_prefix("drum-")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| PAD_NOTES.get(n.parse::<usize>().ok()?));
    pad.copied().unwrap_or(PAD_NOTES[0])
}

// A comparison with NaN is false, as in the TypeScript.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
/// The notes a pattern plays over `clip_beats`, looping when the clip is longer.
pub fn flatten_pattern(pattern: &Pattern, clip_beats: f64) -> Vec<FlatNote> {
    let mut out = Vec::new();
    let spb = f64::from(pattern.steps_per_beat.max(1));
    let length = pattern.length_beats;
    if !(length > 0.0) || !(clip_beats > 0.0) {
        return out;
    }
    let step_beats = 1.0 / spb;
    let note_length = step_beats.min(0.25);
    for turn in 0..(clip_beats / length).ceil() as u64 {
        for lane in &pattern.tracks {
            let count = lane.steps.len().min(js_round(length * spb) as usize);
            for (i, step) in lane.steps[..count].iter().enumerate() {
                if !step.active {
                    continue;
                }
                let start_beat = turn as f64 * length + i as f64 * step_beats;
                if start_beat >= clip_beats {
                    continue;
                }
                out.push(FlatNote {
                    pitch: drum_pitch(&lane.instrument_id, step.pitch),
                    start_beat,
                    duration_beats: note_length,
                    velocity: step_velocity(step.velocity),
                });
            }
        }
    }
    out
}

fn ticks(beats: f64) -> u64 {
    js_round(beats * f64::from(SMF_PPQ)).max(0.0) as u64
}

fn note_events(notes: &[FlatNote], offset: f64, channel: u8, into: &mut Vec<SmfEvent>) {
    for n in notes {
        let on = ticks(offset + n.start_beat);
        let off = (on + 1).max(ticks(offset + n.start_beat + n.duration_beats));
        let note = n.pitch.clamp(0, 127) as u8;
        let velocity = js_round(n.velocity).clamp(0.0, 127.0) as u8;
        into.push(SmfEvent { tick: on, message: SmfMessage::NoteOn { channel, note, velocity } });
        into.push(SmfEvent { tick: off, message: SmfMessage::NoteOff { channel, note, velocity: 0 } });
    }
}

/// Melodic channels in turn, past the percussion one.
fn melodic_channel(index: usize) -> u8 {
    let slot = (index % 15) as u8;
    if slot >= DRUM_CHANNEL { slot + 1 } else { slot }
}

fn named(name: &str, mut events: Vec<SmfEvent>) -> Vec<SmfEvent> {
    events.insert(0, SmfEvent { tick: 0, message: SmfMessage::TrackName(name.into()) });
    events
}

/// The file and how many notes it holds.
pub fn project_to_smf(
    bpm: f64,
    time_signature: [u32; 2],
    tracks: &[Track],
    clips: &Clips,
    patterns: &[Pattern],
) -> (SmfFile, usize) {
    let conductor = named(
        "Tempo",
        vec![
            SmfEvent { tick: 0, message: SmfMessage::Tempo(js_round(60_000_000.0 / bpm.max(1.0)) as u32) },
            SmfEvent {
                tick: 0,
                message: SmfMessage::TimeSignature { numerator: time_signature[0], denominator: time_signature[1] },
            },
        ],
    );
    let mut out = vec![conductor];
    let mut note_count = 0;
    let mut melodic = 0;
    for track in tracks.iter().filter(|t| t.kind == TrackType::Midi) {
        let mut tune = Vec::new();
        let mut drums = Vec::new();
        for clip in track.clip_ids.iter().filter_map(|id| clips.get(id)) {
            if clip.kind == ClipType::Midi && clip.notes.is_some() {
                let flat: Vec<FlatNote> = clip
                    .notes()
                    .iter()
                    .map(|n| FlatNote {
                        pitch: n.pitch,
                        start_beat: n.start_beat,
                        duration_beats: n.duration_beats.max(1.0 / f64::from(SMF_PPQ)),
                        velocity: js_round(n.velocity).clamp(1.0, 127.0),
                    })
                    .collect();
                note_events(&flat, clip.start_beat, melodic_channel(melodic), &mut tune);
                note_count += flat.len();
            } else if clip.kind == ClipType::Pattern {
                let Some(pattern) = patterns.iter().find(|p| Some(&p.id) == clip.pattern_id.as_ref()) else { continue };
                let flat = flatten_pattern(pattern, clip.duration_beats);
                note_events(&flat, clip.start_beat, DRUM_CHANNEL, &mut drums);
                note_count += flat.len();
            }
        }
        let had_tune = !tune.is_empty();
        if had_tune {
            out.push(named(&track.name, tune));
            melodic += 1;
        }
        if !drums.is_empty() {
            let name = if had_tune { format!("{} (drums)", track.name) } else { track.name.clone() };
            out.push(named(&name, drums));
        }
    }
    (SmfFile { format: 1, ppq: SMF_PPQ, tracks: out }, note_count)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedNote {
    pub pitch: i32,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub velocity: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedTrack {
    pub name: String,
    pub channel: u8,
    pub notes: Vec<ImportedNote>,
    /// Where the last note ends, in beats.
    pub length_beats: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmfImport {
    pub tracks: Vec<ImportedTrack>,
    pub note_count: usize,
    /// The first tempo, to 0.01 BPM.
    pub bpm: Option<f64>,
    pub time_signature: Option<[u32; 2]>,
}

/// The times and velocities of one pitch's notes that are down, by channel and pitch.
type Down = ((u8, u8), Vec<(u64, u8)>);

pub fn smf_to_import(file: &SmfFile) -> SmfImport {
    let mut bpm = None;
    let mut time_signature = None;
    let mut first_tempo = u64::MAX;
    let mut first_signature = u64::MAX;
    let mut result = Vec::new();
    let ppq = f64::from(file.ppq);
    for track in &file.tracks {
        let mut name = String::new();
        // Notes down, by channel and pitch, in the order first seen.
        let mut open: Vec<Down> = Vec::new();
        let mut by_channel: Vec<Vec<ImportedNote>> = vec![Vec::new(); 16];
        let mut emit = |channel: u8, note: u8, start: u64, end: u64, velocity: u8| {
            by_channel[usize::from(channel & 15)].push(ImportedNote {
                pitch: note.into(),
                start_beat: start as f64 / ppq,
                duration_beats: (end.saturating_sub(start)).max(1) as f64 / ppq,
                velocity: velocity.into(),
            });
        };
        let mut last_tick = 0;
        let mut ordered: Vec<&SmfEvent> = track.iter().collect();
        ordered.sort_by_key(|e| e.tick);
        for e in ordered {
            last_tick = last_tick.max(e.tick);
            match &e.message {
                SmfMessage::TrackName(n) if name.is_empty() => name = n.trim().to_owned(),
                SmfMessage::Tempo(micros) if e.tick < first_tempo && *micros > 0 => {
                    first_tempo = e.tick;
                    bpm = Some(js_round(60_000_000.0 / f64::from(*micros) * 100.0) / 100.0);
                }
                SmfMessage::TimeSignature { numerator, denominator } if e.tick < first_signature => {
                    first_signature = e.tick;
                    time_signature = Some([(*numerator).max(1), (*denominator).max(1)]);
                }
                SmfMessage::NoteOn { channel, note, velocity } => {
                    let key = (*channel, *note);
                    match open.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, stack)) => stack.push((e.tick, *velocity)),
                        None => open.push((key, vec![(e.tick, *velocity)])),
                    }
                }
                SmfMessage::NoteOff { channel, note, .. } => {
                    if let Some((_, stack)) = open.iter_mut().find(|(k, _)| *k == (*channel, *note))
                        && !stack.is_empty()
                    {
                        let (start, velocity) = stack.remove(0);
                        emit(*channel, *note, start, e.tick, velocity);
                    }
                }
                _ => {}
            }
        }
        // A note never switched off lasts to the end of its track.
        for ((channel, note), starts) in open {
            for (start, velocity) in starts {
                emit(channel, note, start, last_tick.max(start + 1), velocity);
            }
        }
        // One Studio track for each channel of a track that has several.
        let split = by_channel.iter().filter(|n| !n.is_empty()).count() > 1;
        for (channel, mut notes) in by_channel.into_iter().enumerate().filter(|(_, n)| !n.is_empty()) {
            notes.sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat).then(a.pitch.cmp(&b.pitch)));
            let label = if split {
                let base = if name.is_empty() { "Track" } else { &name };
                format!("{base} {}", channel + 1)
            } else {
                name.clone()
            };
            let length_beats = notes.iter().fold(0.0_f64, |m, n| m.max(n.start_beat + n.duration_beats));
            result.push(ImportedTrack { name: label, channel: channel as u8, notes, length_beats });
        }
    }
    let note_count = result.iter().map(|t: &ImportedTrack| t.notes.len()).sum();
    SmfImport { tracks: result, note_count, bpm, time_signature }
}

/// A track and one MIDI clip for each imported track.
pub fn import_to_studio(
    imported: &[ImportedTrack],
    mut make_id: impl FnMut() -> String,
    first_track_number: usize,
    colors: &[&str],
    track_height: f64,
    bar_beats: f64,
) -> (Vec<Track>, Vec<Clip>) {
    let mut tracks = Vec::new();
    let mut clips = Vec::new();
    for (i, it) in imported.iter().enumerate() {
        let track_id = make_id();
        let clip_id = make_id();
        let color = colors[(first_track_number - 1 + i) % colors.len()].to_owned();
        let name = if it.name.is_empty() { format!("MIDI {}", first_track_number + i) } else { it.name.clone() };
        // Whole bars, so the clip is easy to move and loop.
        let bars = (it.length_beats / bar_beats).ceil().max(1.0);
        tracks.push(Track {
            id: track_id.clone(),
            name: name.clone(),
            color: color.clone(),
            volume: 0.8,
            height: track_height,
            ..Track::default()
        });
        let notes = it
            .notes
            .iter()
            .map(|n| MidiNote {
                id: make_id(),
                pitch: n.pitch,
                start_beat: n.start_beat,
                duration_beats: n.duration_beats,
                velocity: n.velocity,
            })
            .collect();
        clips.push(Clip {
            id: clip_id,
            track_id,
            name,
            duration_beats: bars * bar_beats,
            color,
            notes: Some(notes),
            ..Clip::default()
        });
    }
    (tracks, clips)
}
