//! Which notes of a chart could be on screen now (`visible-window.ts`). The range may be too wide, never too narrow.

// `!(a > b)` is meant: a NaN is refused, as it is in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::types::Slice;

#[derive(Clone, Copy, Debug)]
pub struct ViewGeometry {
    pub pixels_per_second: f64,
    /// Length of the scroll axis: the canvas's height in portrait, else its width.
    pub axis_length: f64,
    /// Where the judgement line is along it.
    pub cursor_position: f64,
    /// Portrait scrolls down, landscape leftwards.
    pub vertical: bool,
    /// The chart's longest hold, seconds (`longest_hold_seconds`, asked once for each prepared list).
    pub longest_hold: f64,
}

/// The first index whose time is `t` or later.
pub fn lower_bound_by_time(slices: &[Slice], t: f64) -> usize {
    let (mut lo, mut hi) = (0, slices.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if slices[mid].time < t {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

pub fn max_ahead_seconds(geom: &ViewGeometry) -> f64 {
    let travel =
        if geom.vertical { geom.cursor_position + 100.0 } else { geom.axis_length + 100.0 - geom.cursor_position };
    travel.max(0.0) / geom.pixels_per_second
}

pub fn max_behind_seconds(geom: &ViewGeometry) -> f64 {
    geom.longest_hold + geom.axis_length / geom.pixels_per_second + 1.0
}

/// `[from, to)` of the notes to consider this frame.
pub fn visible_slice_range(slices: &[Slice], current_time: f64, geom: &ViewGeometry) -> (usize, usize) {
    if !(geom.pixels_per_second > 0.0) {
        return (0, slices.len());
    }
    (
        lower_bound_by_time(slices, current_time - max_behind_seconds(geom)),
        lower_bound_by_time(slices, current_time + max_ahead_seconds(geom) + 1e-6),
    )
}

pub fn longest_hold_seconds(slices: &[Slice]) -> f64 {
    slices.iter().filter_map(|slice| slice.duration).fold(0.0, |longest, d| if d > longest { d } else { longest })
}
