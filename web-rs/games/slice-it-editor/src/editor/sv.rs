//! Scroll velocity (`sv.ts`). Position is the integral of the rate, not a note's distance times it.

use serde::Serialize;

use super::types::SvPoint;

pub const MIN_SV: f64 = 0.1;
pub const MAX_SV: f64 = 8.0;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SvTable {
    /// Ascending; the first is 0.
    pub times: Vec<f64>,
    /// In force from `times[i]`.
    pub rates: Vec<f64>,
    /// The distance at `times[i]`.
    pub cumulative: Vec<f64>,
}

fn by_time(a: &SvPoint, b: &SvPoint) -> std::cmp::Ordering {
    a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal)
}

pub fn build_sv_table(points: &[SvPoint]) -> SvTable {
    let mut sorted: Vec<SvPoint> = points
        .iter()
        .filter(|p| p.time.is_finite() && p.multiplier.is_finite())
        .map(|p| SvPoint { time: p.time.max(0.0), multiplier: p.multiplier.clamp(MIN_SV, MAX_SV) })
        .collect();
    sorted.sort_by(by_time);
    let (mut times, mut rates) = (vec![0.0], vec![1.0]);
    for point in sorted {
        if point.time <= 0.0 {
            rates[0] = point.multiplier;
        } else if point.time == times[times.len() - 1] {
            let last = rates.len() - 1;
            rates[last] = point.multiplier;
        } else {
            times.push(point.time);
            rates.push(point.multiplier);
        }
    }
    let mut cumulative = vec![0.0];
    for i in 1..times.len() {
        cumulative.push(cumulative[i - 1] + rates[i - 1] * (times[i] - times[i - 1]));
    }
    SvTable { times, rates, cumulative }
}

/// The last index whose value is not past `value`.
fn segment(values: &[f64], value: f64) -> usize {
    values.partition_point(|v| *v <= value).saturating_sub(1)
}

pub fn sv_at(table: &SvTable, time: f64) -> f64 {
    table.rates[segment(&table.times, time)]
}

pub fn scroll_distance(table: &SvTable, time: f64) -> f64 {
    let i = segment(&table.times, time);
    table.cumulative[i] + table.rates[i] * (time - table.times[i])
}

/// How far ahead of the playhead a note is drawn.
pub fn scroll_offset(table: &SvTable, time: f64, playhead: f64) -> f64 {
    scroll_distance(table, time) - scroll_distance(table, playhead)
}

/// The time drawn at a distance: the inverse of `scroll_distance`.
pub fn time_at_scroll(table: &SvTable, distance: f64) -> f64 {
    let i = segment(&table.cumulative, distance);
    table.times[i] + (distance - table.cumulative[i]) / table.rates[i]
}

/// Inserts or replaces a marker.
pub fn with_sv_point(points: &[SvPoint], point: SvPoint) -> Vec<SvPoint> {
    let multiplier = point.multiplier.clamp(MIN_SV, MAX_SV);
    let time = point.time.max(0.0);
    let mut next: Vec<SvPoint> = points.iter().filter(|p| (p.time - time).abs() > 1e-4).copied().collect();
    next.push(SvPoint { time, multiplier });
    next.sort_by(by_time);
    next
}

pub fn without_sv_point(points: &[SvPoint], time: f64) -> Vec<SvPoint> {
    points.iter().filter(|p| (p.time - time).abs() > 1e-4).copied().collect()
}
