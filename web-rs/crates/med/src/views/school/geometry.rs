//! Chart geometry and zoom (`engine/chart-geometry.ts`, `engine/chart-zoom.ts`): the d3 scales, ticks and paths the
//! React charts use, as plain arithmetic. A `YYYY-MM-DD` is a UTC calendar day.

use std::fmt::Write;

use site_ui::dates::Moment;

/// One drawing's geometry. A chart is drawn in all three and CSS shows one.
#[derive(Clone, Copy, PartialEq)]
pub struct Geometry {
    pub id: &'static str,
    pub w: f64,
    pub h: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
    pub x_ticks: usize,
    pub y_ticks: f64,
    pub font: f64,
    /// Which viewport widths show this drawing.
    pub shown: &'static str,
}

pub const PHONE: Geometry = Geometry {
    id: "phone",
    w: 252.0,
    h: 230.0,
    left: 38.0,
    right: 240.0,
    top: 12.0,
    bottom: 196.0,
    x_ticks: 3,
    y_ticks: 3.0,
    font: 12.0,
    shown: "block min-[30rem]:hidden",
};
pub const MID: Geometry = Geometry {
    id: "mid",
    w: 420.0,
    h: 240.0,
    left: 40.0,
    right: 408.0,
    top: 12.0,
    bottom: 206.0,
    x_ticks: 4,
    y_ticks: 4.0,
    font: 12.0,
    shown: "hidden min-[30rem]:block sm:hidden",
};
pub const WIDE: Geometry = Geometry {
    id: "wide",
    w: 640.0,
    h: 250.0,
    left: 44.0,
    right: 628.0,
    top: 12.0,
    bottom: 216.0,
    x_ticks: 5,
    y_ticks: 4.0,
    font: 12.0,
    shown: "hidden sm:block",
};
pub const GEOMETRIES: [Geometry; 3] = [PHONE, MID, WIDE];

pub fn round2(n: f64) -> f64 {
    (n * 100.0).round() / 100.0
}

/* ------------------------- days ------------------------- */

/// Days since 1970 of a `YYYY-MM-DD`.
pub fn day_number(date: &str) -> Option<i64> {
    Moment::read(&format!("{date}T00:00:00Z")).map(|m| m.ms().div_euclid(86_400_000))
}

pub fn date_of(day: i64) -> String {
    Moment::from_ms(day * 86_400_000).iso()[..10].to_owned()
}

pub fn add_days(from: &str, day: i64) -> String {
    day_number(from).map(|d| date_of(d + day)).unwrap_or_default()
}

/// Whole days from `day_zero` to `date`.
pub fn day_of_cycle(date: &str, day_zero: &str) -> i64 {
    day_number(date).unwrap_or(0) - day_number(day_zero).unwrap_or(0)
}

/// Zero-filled, ascending, inclusive. An inverted range is empty.
pub fn fill_days(days: &[(String, f64)], from: &str, to: &str) -> Vec<(String, f64)> {
    let (Some(start), Some(end)) = (day_number(from), day_number(to)) else { return Vec::new() };
    let mut by_date = std::collections::HashMap::<&str, f64>::new();
    for (date, count) in days {
        *by_date.entry(date.as_str()).or_default() += count;
    }
    (start..=end)
        .map(|d| {
            let date = date_of(d);
            let count = by_date.get(date.as_str()).copied().unwrap_or_default();
            (date, count)
        })
        .collect()
}

/* ------------------------- d3's ticks ------------------------- */

/// `d3-array`'s `tickSpec`: the first and last tick in units of the step, and the step (negative: its inverse).
fn tick_spec(start: f64, stop: f64, count: f64) -> (f64, f64, f64) {
    let step = (stop - start) / count.max(0.0);
    let power = step.log10().floor();
    let error = step / 10f64.powf(power);
    let factor = if error >= 50f64.sqrt() {
        10.0
    } else if error >= 10f64.sqrt() {
        5.0
    } else if error >= 2f64.sqrt() {
        2.0
    } else {
        1.0
    };
    let (mut i1, mut i2, inc);
    if power < 0.0 {
        let inv = 10f64.powf(-power) / factor;
        i1 = (start * inv).round();
        i2 = (stop * inv).round();
        if i1 / inv < start {
            i1 += 1.0;
        }
        if i2 / inv > stop {
            i2 -= 1.0;
        }
        inc = -inv;
    } else {
        inc = 10f64.powf(power) * factor;
        i1 = (start / inc).round();
        i2 = (stop / inc).round();
        if i1 * inc < start {
            i1 += 1.0;
        }
        if i2 * inc > stop {
            i2 -= 1.0;
        }
    }
    if i2 < i1 && (0.5..2.0).contains(&count) {
        return tick_spec(start, stop, count * 2.0);
    }
    (i1, i2, inc)
}

fn ticks(start: f64, stop: f64, count: f64) -> Vec<f64> {
    let (i1, i2, inc) = tick_spec(start, stop, count);
    let n = (i2 - i1 + 1.0).max(0.0) as usize;
    (0..n).map(|i| if inc < 0.0 { (i1 + i as f64) / -inc } else { (i1 + i as f64) * inc }).collect()
}

/// A round upper bound for a y axis that starts at 0 (`scaleLinear().nice(4)`). Never 0.
pub fn nice_max(max: f64) -> f64 {
    let mut top = if max.is_finite() && max > 0.0 { max } else { 1.0 };
    let mut before = None;
    for _ in 0..10 {
        let step = tick_spec(0.0, top, 4.0).2;
        if before == Some(step) {
            break;
        }
        if step > 0.0 {
            top = (top / step).ceil() * step;
        } else if step < 0.0 {
            top = (top * step).floor() / step;
        } else {
            break;
        }
        before = Some(step);
    }
    if top > 0.0 { top } else { 1.0 }
}

/* ------------------------- scales ------------------------- */

fn linear(v: f64, (a, b): (f64, f64), (r0, r1): (f64, f64)) -> f64 {
    r0 + (v - a) / (b - a) * (r1 - r0)
}

/// A one-point domain is centred.
fn open((a, b): (f64, f64)) -> (f64, f64) {
    if b > a { (a, b) } else { (a - 0.5, a + 0.5) }
}

pub fn plot_x(x: f64, domain: (f64, f64), g: &Geometry) -> f64 {
    round2(linear(x, open(domain), (g.left, g.right)))
}

pub fn plot_y(v: f64, top: f64, g: &Geometry) -> f64 {
    round2(linear(v, (0.0, if top > 0.0 { top } else { 1.0 }), (g.bottom, g.top)))
}

/// Y ticks for `[0, top]`: value and pixel.
pub fn y_ticks(top: f64, g: &Geometry) -> Vec<(f64, f64)> {
    let top = if top > 0.0 { top } else { 1.0 };
    ticks(0.0, top, g.y_ticks).into_iter().map(|v| (v, plot_y(v, top, g))).collect()
}

/// `count` evenly spaced whole ticks across the domain: value and pixel.
pub fn x_ticks((a, b): (f64, f64), count: usize, g: &Geometry) -> Vec<(i64, f64)> {
    if b <= a || count < 2 {
        return vec![(a.round() as i64, plot_x(a, (a, b), g))];
    }
    let mut out: Vec<(i64, f64)> = Vec::new();
    for i in 0..count {
        let v = (a + (b - a) * i as f64 / (count - 1) as f64).round();
        if out.iter().all(|(seen, _)| *seen != v as i64) {
            out.push((v as i64, plot_x(v, (a, b), g)));
        }
    }
    out
}

/// One bar: x, y, width, height.
pub type Bar = (f64, f64, f64, f64);

/// Bars on `scaleBand().padding(0.15)` against `[0, top]`.
pub fn bars(counts: &[f64], top: f64, g: &Geometry) -> Vec<Bar> {
    let step = (g.right - g.left) / (counts.len() as f64 + 0.15).max(1.0);
    let start = g.left + (g.right - g.left - step * (counts.len() as f64 - 0.15)) * 0.5;
    counts
        .iter()
        .enumerate()
        .map(|(i, count)| {
            let y = linear(*count, (0.0, top), (g.bottom, g.top));
            (round2(start + step * i as f64), round2(y), round2(step * 0.85), round2(g.bottom - y))
        })
        .collect()
}

/// A path in plot pixels, straight or stepping after each point (`d3-shape`'s `curveStepAfter`).
pub fn line_path(points: &[(f64, f64)], domain: (f64, f64), top: f64, step: bool, g: &Geometry) -> String {
    let mut d = String::new();
    let mut before = 0.0;
    for (i, (x, v)) in points.iter().enumerate() {
        let (x, y) = (plot_x(*x, domain, g), plot_y(*v, top, g));
        if i == 0 {
            let _ = write!(d, "M{x},{y}");
        } else {
            if step {
                let _ = write!(d, "L{x},{before}");
            }
            let _ = write!(d, "L{x},{y}");
        }
        before = y;
    }
    if points.len() == 1 {
        d.push('Z');
    }
    d
}

/// Holds the last value to the end of the domain.
pub fn extend_step(points: &[(f64, f64)], max: f64) -> Vec<(f64, f64)> {
    let mut out = points.to_vec();
    if let Some(&(x, y)) = points.last()
        && x < max
    {
        out.push((max, y));
    }
    out
}

/// A cumulative line rises from 0 at `start` (or at the first report, if that is earlier).
pub fn zero_start(points: Vec<(f64, f64)>, start: f64) -> Vec<(f64, f64)> {
    let Some(&(first, _)) = points.first() else { return points };
    let mut out = vec![(start.min(first), 0.0)];
    out.extend(points);
    out
}

/// The value of a step series at `x`, or None before its first point.
pub fn value_at(points: &[(f64, f64)], x: f64) -> Option<f64> {
    points.iter().take_while(|p| p.0 <= x).last().map(|p| p.1)
}

/* ------------------------- the History overlay's calendar ------------------------- */

const REFERENCE: &str = "2023-06-01";

/// The reference calendar date of overlay position `x` (days after June 1).
pub fn calendar_date(x: i64) -> String {
    add_days(REFERENCE, x)
}

/// The overlay position of `date` in the cycle that starts in `start_year`: its month and day on the reference calendar.
pub fn calendar_x(date: &str, start_year: i64) -> i64 {
    let (Some(year), Some(month), Some(day)) = (date.get(..4), date.get(5..7), date.get(8..10)) else { return 0 };
    let year = 2023 + year.parse::<i64>().unwrap_or(start_year) - start_year;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let day = if month == "02" && day == "29" && !leap { "28" } else { day };
    day_of_cycle(&format!("{year}-{month}-{day}"), REFERENCE)
}

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
/// The position nearest `target` (ties to the earlier).
pub fn nearest(positions: impl Iterator<Item = f64>, target: f64) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, p) in positions.enumerate() {
        let d = (p - target).abs();
        if best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/* ------------------------- zoom ------------------------- */

pub const MIN_SPAN: f64 = 7.0;
pub const ZOOM_STEP: f64 = 0.7;

fn clamp_view(view: (f64, f64), full: (f64, f64)) -> (f64, f64) {
    let whole = full.1 - full.0;
    let span = (view.1 - view.0).max(MIN_SPAN.min(whole)).min(whole);
    let mut a = view.0.max(full.0);
    if a + span > full.1 {
        a = full.1 - span;
    }
    (a, a + span)
}

/// Zoom by `factor` (under 1 zooms in) about `anchor`, a fraction of the plot's width. None is the whole domain.
pub fn zoom_view(view: Option<(f64, f64)>, full: (f64, f64), factor: f64, anchor: f64) -> Option<(f64, f64)> {
    let cur = view.unwrap_or(full);
    let at = cur.0 + (cur.1 - cur.0) * anchor.clamp(0.0, 1.0);
    let span = (cur.1 - cur.0) * factor;
    if span >= full.1 - full.0 {
        return None;
    }
    let next = clamp_view((at - span * anchor, at - span * anchor + span), full);
    (next.0 > full.0 || next.1 < full.1).then_some(next)
}

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
/// Pan by `fraction` of the view's span, held inside the domain.
pub fn pan_view(view: Option<(f64, f64)>, full: (f64, f64), fraction: f64) -> Option<(f64, f64)> {
    let (a, b) = view?;
    let d = (b - a) * fraction;
    Some(clamp_view((a + d, b + d), full))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_tops_and_ticks_are_d3s() {
        assert_eq!([nice_max(0.0), nice_max(7.0), nice_max(97.0), nice_max(3.0)], [1.0, 8.0, 100.0, 3.0]);
        assert_eq!(y_ticks(100.0, &WIDE).iter().map(|t| t.0).collect::<Vec<_>>(), [0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    }

    #[test]
    fn days_and_the_shared_calendar() {
        assert_eq!(add_days("2024-02-28", 1), "2024-02-29");
        assert_eq!(calendar_x("2025-06-01", 2025), 0);
        assert_eq!(calendar_x("2026-03-01", 2025), calendar_x("2024-03-01", 2023));
        assert_eq!(calendar_x("2025-05-31", 2025), -1);
    }

    #[test]
    fn steps_and_zoom() {
        let g = WIDE;
        assert_eq!(line_path(&[(0.0, 0.0), (1.0, 1.0)], (0.0, 1.0), 1.0, true, &g), "M44,216L628,216L628,12");
        assert_eq!(zoom_view(None, (0.0, 100.0), 0.7, 0.5), Some((15.0, 85.0)));
        assert_eq!(zoom_view(Some((10.0, 80.0)), (0.0, 100.0), 2.0, 0.5), None);
    }
}
