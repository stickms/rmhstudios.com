//! `lib/rmhmusic/learn/input/events.ts`: the one note-event contract, whatever was played on.

use serde::{Deserialize, Serialize};

/// Where a note came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    Mic,
    Midi,
    /// The computer keyboard.
    Keys,
    /// The keys or fretboard drawn on the page.
    Screen,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoteEvent {
    /// Down (true) or let go.
    pub on: bool,
    /// MIDI note number (60 is middle C).
    pub midi: i32,
    /// Strike strength, 0..1.
    pub velocity: f64,
    /// Milliseconds on the `performance.now()` clock, which is `Cx::now`'s.
    pub time: f64,
    pub source: Source,
    /// Cents from `midi`; the microphone only.
    pub cents: Option<f64>,
}
