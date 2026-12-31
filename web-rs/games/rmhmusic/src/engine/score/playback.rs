//! `lib/rmhmusic/score/playback.ts`: what a score sounds like in time.

use serde::Serialize;

use super::melody::{event_beats, head_midi};
use super::schema::{Clef, Kind, ScoreDoc};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TimelineNote {
    pub midi: i32,
    /// Quarter-note beats the note rings, a tie's whole length.
    pub beats: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEntry {
    pub at_beat: f64,
    pub beats: f64,
    pub notes: Vec<TimelineNote>,
    pub measure: usize,
    pub event: usize,
}

pub fn build_timeline(doc: &ScoreDoc) -> Vec<TimelineEntry> {
    let shift = if doc.meta.clef == Clef::Treble8 { -12 } else { 0 };
    let mut out: Vec<TimelineEntry> = Vec::new();
    // Notes tied forward: by pitch, the entry and place of the sounding note the next note event may continue.
    let mut open: Vec<(i32, usize, usize)> = Vec::new();
    let mut at = 0.0;
    for (measure, m) in doc.measures.iter().enumerate() {
        for (event, e) in m.events.iter().enumerate() {
            let beats = event_beats(e);
            let here = out.len();
            out.push(TimelineEntry { at_beat: at, beats, notes: Vec::new(), measure, event });
            if e.kind == Kind::Rest {
                open.clear();
            } else {
                let mut next: Vec<(i32, usize, usize)> = Vec::new();
                for h in &e.heads {
                    let midi = head_midi(h) + shift;
                    let (entry, place) = match open.iter().find(|(held, _, _)| *held == midi) {
                        Some(&(_, entry, place)) => {
                            out[entry].notes[place].beats += beats;
                            (entry, place)
                        }
                        None => {
                            out[here].notes.push(TimelineNote { midi, beats });
                            (here, out[here].notes.len() - 1)
                        }
                    };
                    if h.tied() {
                        next.retain(|(held, _, _)| *held != midi);
                        next.push((midi, entry, place));
                    }
                }
                open = next;
            }
            at += beats;
        }
    }
    out
}

pub fn total_beats(tl: &[TimelineEntry]) -> f64 {
    tl.last().map_or(0.0, |last| last.at_beat + last.beats)
}

/// Milliseconds in one quarter-note beat at `bpm`, played at `scale` times the written speed.
pub fn beat_ms(bpm: f64, scale: f64) -> f64 {
    60000.0 / (bpm * scale)
}

/// The entry for an event, or the first after it when it has none (an empty measure).
pub fn index_of_event(tl: &[TimelineEntry], measure: usize, event: usize) -> Option<usize> {
    tl.iter()
        .position(|t| t.measure == measure && t.event == event)
        .or_else(|| tl.iter().position(|t| t.measure > measure || (t.measure == measure && t.event > event)))
}

/// The entries of one measure, both ends included, or None when it has no events.
pub fn measure_range(tl: &[TimelineEntry], measure: usize) -> Option<(usize, usize)> {
    let from = tl.iter().position(|t| t.measure == measure)?;
    let mut to = from;
    while tl.get(to + 1).is_some_and(|t| t.measure == measure) {
        to += 1;
    }
    Some((from, to))
}
