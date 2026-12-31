//! `lib/rmhmusic/score/editor-keys.ts`: the editor's keyboard.

use super::editor::{Action, duration_key};
use super::schema::Letter;

/// The action a key press means, or None when the key is not ours.
pub fn key_to_action(key: &str, shift: bool, ctrl: bool, meta: bool, alt: bool) -> Option<Action> {
    if alt {
        return None;
    }
    if ctrl || meta {
        return match key.to_lowercase().as_str() {
            "z" => Some(if shift { Action::Redo } else { Action::Undo }),
            "y" => Some(Action::Redo),
            _ => None,
        };
    }
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && let Some(letter) = Letter::ALL.into_iter().find(|l| l.name().starts_with(c.to_ascii_uppercase()))
    {
        return Some(Action::InsertNote { letter });
    }
    if let Some(dur) = duration_key(key) {
        return Some(Action::SetDuration { dur });
    }
    Some(match key {
        "r" | "R" => Action::InsertRest,
        "t" | "T" => Action::ToggleTie,
        "." => Action::ToggleDot,
        "#" | "+" => Action::SetAccidental { alter: 1 },
        "-" => Action::SetAccidental { alter: -1 },
        "Backspace" | "Delete" => Action::DeleteEvent,
        "ArrowLeft" => Action::MoveCursor { delta: -1 },
        "ArrowRight" => Action::MoveCursor { delta: 1 },
        "ArrowUp" => Action::ShiftPitch { semitones: if shift { 12 } else { 1 } },
        "ArrowDown" => Action::ShiftPitch { semitones: if shift { -12 } else { -1 } },
        "PageUp" => Action::ShiftOctave { by: 1 },
        "PageDown" => Action::ShiftOctave { by: -1 },
        "m" | "M" => Action::AddMeasure,
        _ => return None,
    })
}
