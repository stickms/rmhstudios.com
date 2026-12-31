//! The beat grid, and time to beat in both directions (`snap.ts`).

use serde::Serialize;

use super::types::TimingPoint;
use crate::engine::beatmap::math::round;

/// Beat number at a time, across tempo changes.
pub fn beat_at(time: f64, points: &[TimingPoint]) -> f64 {
    let mut beats = 0.0;
    for (i, point) in points.iter().enumerate() {
        if let Some(next) = points.get(i + 1).filter(|next| next.time <= time) {
            beats += (next.time - point.time) * point.bpm / 60.0;
            continue;
        }
        return beats + (time - point.time) * point.bpm / 60.0;
    }
    beats
}

/// The time of a beat.
pub fn time_at_beat(beat: f64, points: &[TimingPoint]) -> f64 {
    let mut acc = 0.0;
    for (i, point) in points.iter().enumerate() {
        if let Some(next) = points.get(i + 1) {
            let span = (next.time - point.time) * point.bpm / 60.0;
            // `<`: a beat on the boundary belongs to the segment that starts there.
            if acc + span < beat {
                acc += span;
                continue;
            }
        }
        return point.time + (beat - acc) * 60.0 / point.bpm;
    }
    points.first().map_or(0.0, |point| point.time)
}

/// The nearest subdivision of the beat.
pub fn snap_time(time: f64, division: u32, points: &[TimingPoint]) -> f64 {
    let division = f64::from(division);
    time_at_beat(round(beat_at(time, points) * division) / division, points)
}

kit::names!(GridWeight { Measure = "measure", Beat = "beat", Sub = "sub" });

pub fn grid_weight(beat: f64, meter: f64) -> GridWeight {
    let meter = if meter > 0.0 { meter } else { 4.0 };
    if (beat - round(beat / meter) * meter).abs() < 1e-6 {
        GridWeight::Measure
    } else if (beat - round(beat)).abs() < 1e-6 {
        GridWeight::Beat
    } else {
        GridWeight::Sub
    }
}

/// The meter in force at a time.
pub fn meter_at(time: f64, points: &[TimingPoint]) -> f64 {
    let mut meter = 4.0;
    for point in points {
        if point.time > time {
            break;
        }
        meter = if point.meter > 0.0 { point.meter } else { 4.0 };
    }
    meter
}

pub const QUANT_DIVISIONS: [u32; 6] = [1, 2, 3, 4, 6, 8];

/// Which subdivision a note sits on; 16 is off the grid.
pub fn quantization_of(time: f64, points: &[TimingPoint]) -> u32 {
    let beat = beat_at(time, points);
    QUANT_DIVISIONS.into_iter().find(|&d| (beat * f64::from(d) - round(beat * f64::from(d))).abs() < 0.02).unwrap_or(16)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BarBeat {
    /// 1-based.
    pub bar: f64,
    /// 1-based within the bar.
    pub beat: f64,
    pub fraction: f64,
}

pub fn bar_beat_at(time: f64, points: &[TimingPoint]) -> BarBeat {
    let beat = beat_at(time, points);
    let meter = meter_at(time, points);
    let bar = (beat / meter).floor();
    let within = beat - bar * meter;
    let index = within.floor();
    BarBeat { bar: bar + 1.0, beat: index + 1.0, fraction: within - index }
}

/// One snap unit in seconds at a time.
pub fn snap_step_seconds(time: f64, division: u32, points: &[TimingPoint]) -> f64 {
    let next = time_at_beat(beat_at(time, points) + 1.0 / f64::from(division), points);
    (next - time).max(1e-4)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GridLine {
    pub time: f64,
    pub beat: f64,
    pub weight: GridWeight,
}

pub const MAX_GRID_LINES: f64 = 2000.0;

/// Every grid line in the range; past `max_lines` only bar lines, and past that none.
pub fn grid_lines(start: f64, end: f64, division: u32, points: &[TimingPoint], max_lines: f64) -> Vec<GridLine> {
    let mut out = Vec::new();
    if end <= start {
        return out;
    }
    let (first, last) = (beat_at(start, points), beat_at(end, points));
    if !first.is_finite() || !last.is_finite() {
        return out;
    }
    let meter = meter_at(start, points);
    let mut step = 1.0 / f64::from(division);
    if (last - first) / step > max_lines {
        step = meter;
    }
    if (last - first) / step > max_lines {
        return out;
    }
    let mut beat = (first / step - 1e-9).ceil() * step;
    while beat <= last + 1e-9 {
        // Rounded again: adding `step` drifts.
        let exact = round(beat / step) * step;
        out.push(GridLine { time: time_at_beat(exact, points), beat: exact, weight: grid_weight(exact, meter) });
        beat += step;
    }
    out
}
