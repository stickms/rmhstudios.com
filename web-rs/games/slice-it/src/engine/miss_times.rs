//! Which notes a run missed (`miss-times.ts`): what a score carries for the author's heatmap. Checking it is the
//! server's, and drawing it the editor's.

use super::constants::SliceType;
use super::types::Slice;

/// The most missed notes one submission may carry.
pub const MISS_TIMES_MAX: usize = 5000;
/// The most notes a submission may say its chart has.
pub const NOTE_COUNT_MAX: usize = 20_000;

/// A note's time as the heatmap keys it: whole milliseconds.
pub fn note_ms_of(seconds: f64) -> i64 {
    (seconds * 1000.0 + 0.5).floor() as i64
}

/// The times of the notes a player could have hit and did not.
pub fn missed_times_ms(slices: &[Slice]) -> Vec<i64> {
    slices
        .iter()
        .filter(|slice| !matches!(slice.kind, SliceType::Bomb | SliceType::Silent) && slice.hit != Some(true))
        .map(|slice| note_ms_of(slice.time))
        .take(MISS_TIMES_MAX)
        .collect()
}
