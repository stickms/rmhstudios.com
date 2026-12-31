//! `songs/notation.ts`: a note of a song. The text format the built-in tunes were written in stays with their
//! TypeScript fixtures: the page only reads scores.

use serde::{Deserialize, Serialize};

pub use crate::engine::score::schema::Letter;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongNote {
    pub letter: Letter,
    /// -1 flat, 0 natural, 1 sharp.
    pub alter: i32,
    pub octave: i32,
    /// The written pitch, MIDI.
    pub pitch: i32,
    /// Length in beats (a quarter note is one).
    pub beats: f64,
    /// Beats of silence just before this note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest_before: Option<f64>,
}
