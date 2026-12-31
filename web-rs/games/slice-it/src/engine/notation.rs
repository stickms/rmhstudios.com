//! Reading a chart as notation (`notation.ts`): how many flags a note carries, and which notes are beamed.

use super::constants::SliceType;
use super::types::Slice;

/// The flags of a note of this subdivision, and whether it is a triplet's. An unknown one is a quarter.
pub fn flags_for_quant(quant: Option<f64>) -> (u32, bool) {
    match quant {
        Some(2.0) => (1, false),
        Some(3.0) => (1, true),
        Some(4.0) => (2, false),
        _ => (0, false),
    }
}

/// How far the beam search walks for a partner.
pub const BEAM_SCAN_LIMIT: usize = 12;

/// The next (`forward`) or previous note this one is beamed to.
pub fn beam_neighbour(slices: &[Slice], index: usize, forward: bool, beat_seconds: f64) -> Option<usize> {
    let note = slices.get(index)?;
    let quant = note.quant?;
    if quant.is_nan() || quant < 2.0 || beat_seconds.is_nan() || beat_seconds <= 0.0 {
        return None;
    }
    let subdivision = beat_seconds / quant;
    let limit = subdivision * 1.35;
    let group = |time: f64| ((time / subdivision + 0.5).floor() / quant).floor();
    let mut at = index;
    for _ in 0..BEAM_SCAN_LIMIT {
        at = if forward { at + 1 } else { at.checked_sub(1)? };
        let other = slices.get(at)?;
        // The other lane is another voice: stepped over.
        if other.lane != note.lane {
            continue;
        }
        let joined = other.kind == SliceType::Standard
            && other.quant == Some(quant)
            && (other.time - note.time).abs() <= limit
            && group(other.time) == group(note.time);
        return joined.then_some(at);
    }
    None
}
