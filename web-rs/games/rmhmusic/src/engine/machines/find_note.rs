//! `machines/find-note.ts`: ten target notes, each found on the keys or the fretboard.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::deal_rounds;
use crate::engine::theory::fretboard::{FIRST_FRETS, STANDARD_TUNING, fret_midi, is_position, naturals_in_frets};

use super::session;

pub const TARGET_COUNT: usize = 10;
pub const GRAND_LOW: i32 = 45;
pub const GRAND_HIGH: i32 = 64;

/// One note to find: the pitch it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub midi: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Answer {
    Position {
        string: i32,
        fret: i32,
    },
    /// `tapped`: from the on-screen piano rather than played.
    Midi {
        midi: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tapped: Option<bool>,
    },
}

pub type State = session::State<Target, Answer>;
pub type Event = session::Event<Answer>;

/// The pitch an answer sounds; None for a place that is not on the board.
pub fn answer_midi(answer: &Answer) -> Option<i32> {
    match *answer {
        Answer::Midi { midi, .. } => Some(midi),
        Answer::Position { string, fret } => {
            if is_position(string, fret) {
                fret_midi(string, fret)
            } else {
                None
            }
        }
    }
}

pub fn is_right(target: &Target, answer: &Answer) -> bool {
    answer_midi(answer) == Some(target.midi)
}

pub fn step(s: &mut State, event: Event, learning: bool) -> Vec<session::Effect> {
    s.step(event, learning, is_right)
}

fn naturals_between(low: i32, high: i32) -> Vec<i32> {
    (low..=high).filter(|m| [0, 2, 4, 5, 7, 9, 11].contains(&(m % 12))).collect()
}

/// The sounding pitches a lesson (`keyboard-map`, `fretboard`, `grand-staff-find`) asks for.
pub fn pool(mode: &str, guitar: bool) -> Vec<i32> {
    if mode == "grand-staff-find" {
        return naturals_between(GRAND_LOW, GRAND_HIGH);
    }
    let map = mode == "keyboard-map";
    match (guitar, map) {
        (true, true) => STANDARD_TUNING.to_vec(),
        (true, false) => naturals_in_frets(FIRST_FRETS),
        (false, true) => naturals_between(60, 71),
        (false, false) => naturals_between(48, 71),
    }
}

pub fn deal(pool: &[i32], count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Target> {
    deal_rounds(pool, count, rand).into_iter().map(|midi| Target { midi }).collect()
}
