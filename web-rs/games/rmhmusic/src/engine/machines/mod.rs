//! `lib/rmhmusic/learn/machines/`: the lessons' state machines. A machine is its state; `step` takes one event,
//! changes the state (not at all, when the event does not apply) and says what the screen has to do.

pub mod calibration;
pub mod device_lifecycle;
pub mod ear;
pub mod find_note;
pub mod first_note;
pub mod flashcards;
pub mod input_choice;
pub mod key_holds;
pub mod key_signature;
pub mod learn_data;
pub mod match_note;
pub mod play_chord;
pub mod play_scale;
pub mod rhythm;
pub mod rhythm_reading;
pub mod session;
pub mod staff_chords;
pub mod staff_intervals;
pub mod tap_beat;

pub use learn_data::CompleteOutcome;

/// The Fisher-Yates shuffle of `key-signature.ts`, which does not clamp its draw.
pub(crate) fn shuffle_raw<T>(items: &mut [T], rand: &mut dyn FnMut() -> f64) {
    for i in (1..items.len()).rev() {
        items.swap(i, (rand() * (i + 1) as f64).floor() as usize);
    }
}

pub(crate) fn unit(r: f64) -> f64 {
    if r.is_finite() { r.clamp(0.0, 1.0 - f64::EPSILON) } else { 0.0 }
}
