//! `lib/studio/clipboard.ts`: what a copy puts on the clipboard, how foreign text is refused, where a paste lands.

use serde::{Deserialize, Serialize};

use super::project::{checked_clip, valid_note};
use super::types::*;

pub const CLIPBOARD_MARKER: &str = "rmh-studio-clipboard/1";
const MAX_CLIPBOARD_CHARS: usize = 2_000_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Clips(Vec<Clip>),
    Notes(Vec<MidiNote>),
}

#[derive(Serialize, Deserialize)]
struct Text {
    marker: String,
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clips: Option<Vec<Clip>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<Vec<MidiNote>>,
}

pub fn serialize(payload: &Payload) -> String {
    let (kind, clips, notes) = match payload {
        Payload::Clips(c) => ("clips", Some(c.clone()), None),
        Payload::Notes(n) => ("notes", None, Some(n.clone())),
    };
    let text = Text { marker: CLIPBOARD_MARKER.into(), kind: kind.into(), clips, notes };
    kit::json::write(&text).unwrap_or_default()
}

/// The payload in `text`, or None for anything that is not ours.
pub fn parse(text: &str) -> Option<Payload> {
    if text.is_empty() || text.encode_utf16().count() > MAX_CLIPBOARD_CHARS || !text.contains(CLIPBOARD_MARKER) {
        return None;
    }
    let raw: Text = kit::json::read(text)?;
    if raw.marker != CLIPBOARD_MARKER {
        return None;
    }
    match raw.kind.as_str() {
        "clips" => {
            let clips = raw.clips.filter(|c| (1..=2000).contains(&c.len()))?;
            clips.iter().map(checked_clip).collect::<Option<Vec<_>>>().map(Payload::Clips)
        }
        "notes" => {
            raw.notes.filter(|n| (1..=20_000).contains(&n.len()) && n.iter().all(valid_note)).map(Payload::Notes)
        }
        _ => None,
    }
}

/// Which track a clip can live on.
fn track_type_for(clip: &Clip) -> TrackType {
    match clip.kind {
        ClipType::Audio => TrackType::Audio,
        ClipType::Automation => TrackType::Automation,
        _ => TrackType::Midi,
    }
}

/// The earliest copied clip starts at the playhead and the rest keep their spacing. They go onto the selected track
/// when there is one, otherwise back onto their own. A clip with nowhere to go is left out.
pub fn place_clips(
    clips: &[Clip],
    playhead_beat: f64,
    selected_track_id: Option<&str>,
    tracks: &[Track],
    mut new_id: impl FnMut() -> String,
) -> Vec<Clip> {
    let origin = clips.iter().map(|c| c.start_beat).fold(f64::INFINITY, f64::min);
    let delta = playhead_beat.max(0.0) - origin;
    let selected = tracks.iter().find(|t| Some(t.id.as_str()) == selected_track_id);
    let mut out = Vec::new();
    for c in clips {
        let target = match selected {
            Some(s) if s.kind == track_type_for(c) => Some(s),
            None => tracks.iter().find(|t| t.id == c.track_id),
            Some(_) => tracks.iter().find(|t| t.id == c.track_id && t.kind == track_type_for(c)),
        };
        let Some(target) = target else { continue };
        let mut placed = c.clone();
        placed.id = new_id();
        placed.track_id = target.id.clone();
        placed.start_beat = (c.start_beat + delta).max(0.0);
        if placed.kind == ClipType::Midi
            && let Some(notes) = &mut placed.notes
        {
            for n in notes {
                n.id = new_id();
            }
        }
        out.push(placed);
    }
    out
}

/// Notes paste into the open clip with the earliest at the playhead.
pub fn place_notes(
    notes: &[MidiNote],
    clip_start_beat: f64,
    playhead_beat: f64,
    mut new_id: impl FnMut() -> String,
) -> Vec<MidiNote> {
    let origin = notes.iter().map(|n| n.start_beat).fold(f64::INFINITY, f64::min);
    let delta = (playhead_beat - clip_start_beat).max(0.0) - origin;
    notes
        .iter()
        .map(|n| MidiNote { id: new_id(), start_beat: (n.start_beat + delta).max(0.0), ..n.clone() })
        .collect()
}
