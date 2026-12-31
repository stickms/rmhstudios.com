//! `machines/flashcards.ts`: a card is a note on a staff, named or played.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::Card;
use crate::engine::content::spelling::{card_alteration, card_letter, is_spelled_card};
use crate::engine::theory::clef::note_letter;

use super::session;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Answer {
    Letter {
        letter: char,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accidental: Option<i32>,
    },
    Midi {
        midi: i32,
    },
    /// A note played where the octave is not known.
    PitchClass {
        pc: i32,
    },
}

pub type State = session::State<Card, Answer>;
pub type Event = session::Event<Answer>;

/// A letter must be the one the note is written on, with its sign; a played note is judged by what sounds.
pub fn is_right(card: &Card, answer: &Answer) -> bool {
    match *answer {
        Answer::Letter { letter, accidental } => {
            let accidental = accidental.unwrap_or(0);
            if is_spelled_card(card) {
                letter == card_letter(card) && accidental == card_alteration(card)
            } else {
                letter == note_letter(card.midi) && accidental == 0
            }
        }
        Answer::PitchClass { pc } => pc.rem_euclid(12) == card.midi.rem_euclid(12),
        Answer::Midi { midi } => midi == card.midi,
    }
}

pub fn step(s: &mut State, event: Event, learning: bool) -> Vec<session::Effect> {
    s.step(event, learning, is_right)
}
