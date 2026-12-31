//! `lib/rmhcalculator/plot-geometry.ts`: where what the model returned goes on the page. No mathematics about the
//! functions; nothing is interpolated or resampled.

use serde::{Deserialize, Serialize};

use super::types::{Point, View};
use super::{js, math};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RunPoint {
    pub i: usize,
    pub x: f64,
    pub y: f64,
}

fn finite(point: &Point) -> Option<(f64, f64)> {
    let (x, y) = *point;
    y.filter(|y| y.is_finite() && x.is_finite()).map(|y| (x, y))
}

/// The stretches the pen draws without lifting.
pub fn runs(points: &[Point]) -> Vec<Vec<RunPoint>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (i, point) in points.iter().enumerate() {
        match finite(point) {
            Some((x, y)) => run.push(RunPoint { i, x, y }),
            None if run.is_empty() => {}
            None => runs.push(std::mem::take(&mut run)),
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The linear map from the model's window to the plot rectangle.
#[derive(Debug, Clone, Copy)]
pub struct Scale {
    pub x0: f64,
    pub y0: f64,
    pub w: f64,
    pub h: f64,
    view: View,
    x_span: f64,
    y_span: f64,
}

impl Scale {
    pub fn new(view: View, frame: Frame) -> Self {
        let span = |from: f64, to: f64| if to - from == 0.0 { 1.0 } else { to - from };
        Self {
            x0: frame.left,
            y0: frame.top,
            w: (frame.width - frame.left - frame.right).max(1.0),
            h: (frame.height - frame.top - frame.bottom).max(1.0),
            view,
            x_span: span(view.x_min, view.x_max),
            y_span: span(view.y_min, view.y_max),
        }
    }

    pub fn sx(&self, x: f64) -> f64 {
        self.x0 + (x - self.view.x_min) / self.x_span * self.w
    }

    pub fn sy(&self, y: f64) -> f64 {
        self.y0 + (self.view.y_max - y) / self.y_span * self.h
    }
}

pub fn run_path(run: &[RunPoint], scale: &Scale) -> String {
    let mut out = String::new();
    for (k, p) in run.iter().enumerate() {
        if k > 0 {
            out.push(' ');
        }
        out.push(if k == 0 { 'M' } else { 'L' });
        out.push_str(&js::fixed(scale.sx(p.x), 2));
        out.push(' ');
        out.push_str(&js::fixed(scale.sy(p.y), 2));
    }
    out
}

/// The model's ticks inside the window, sorted and without repeats.
pub fn ticks_in_view(ticks: &[f64], min: f64, max: f64) -> Vec<f64> {
    let mut out: Vec<f64> = ticks.iter().copied().filter(|t| t.is_finite() && *t >= min && *t <= max).collect();
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

/// Five equal parts between the model's ticks, carried on to the window's edges.
pub fn minor_ticks(ticks: &[f64], min: f64, max: f64) -> Vec<f64> {
    const PARTS: u32 = 5;
    const CAP: usize = 400;
    let major = ticks_in_view(ticks, min, max);
    let mut out = Vec::new();
    let n = major.len();
    if n < 2 {
        return out;
    }
    let mut k = 0;
    while k < n - 1 && out.len() < CAP {
        let a = major[k];
        let step = (major[k + 1] - a) / f64::from(PARTS);
        out.extend((1..PARTS).map(|d| a + f64::from(d) * step));
        k += 1;
    }
    let first = (major[1] - major[0]) / f64::from(PARTS);
    let last = (major[n - 1] - major[n - 2]) / f64::from(PARTS);
    let mut v = major[0] - first;
    while v >= min && out.len() < CAP {
        out.push(v);
        v -= first;
    }
    v = major[n - 1] + last;
    while v <= max && out.len() < CAP {
        out.push(v);
        v += last;
    }
    out.sort_by(f64::total_cmp);
    out
}

/// The order of the numbers, equal ones as they came (script's sort is stable).
fn order(by: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..by.len()).collect();
    order.sort_by(|&a, &b| by[a].partial_cmp(&by[b]).unwrap_or(std::cmp::Ordering::Equal));
    order
}

/// Which labels fit along an axis.
pub fn fitting_labels(positions: &[f64], sizes: &[f64], gap: f64) -> Vec<usize> {
    let mut kept = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for i in order(positions) {
        if positions[i] - sizes[i] / 2.0 >= end + gap {
            kept.push(i);
            end = positions[i] + sizes[i] / 2.0;
        }
    }
    kept.sort_unstable();
    kept
}

/// Moves tags apart so no two are closer than `min_gap`, in order and inside `[lo, hi]`.
pub fn nudge_apart(wanted: &[f64], min_gap: f64, lo: f64, hi: f64) -> Vec<f64> {
    let order = order(wanted);
    // The members of each cluster, and its centre.
    let mut clusters: Vec<(Vec<usize>, f64)> = Vec::new();
    for &i in &order {
        clusters.push((vec![i], wanted[i]));
        while clusters.len() >= 2 {
            let n = clusters.len();
            let half = |members: &[usize]| (members.len() - 1) as f64 * min_gap / 2.0;
            let a_end = clusters[n - 2].1 + half(&clusters[n - 2].0);
            let b_start = clusters[n - 1].1 - half(&clusters[n - 1].0);
            if b_start - a_end >= min_gap {
                break;
            }
            let (b, _) = clusters.pop().unwrap_or_default();
            let (a, centre) = &mut clusters[n - 2];
            a.extend(b);
            *centre = a.iter().fold(0.0, |sum, &m| sum + wanted[m]) / a.len() as f64;
        }
    }
    let mut out = vec![0.0; wanted.len()];
    let span = (hi - lo).max(0.0);
    let gap = if wanted.len() > 1 { min_gap.min(span / (wanted.len() - 1) as f64) } else { min_gap };
    let mut floor = lo;
    for (members, centre) in &clusters {
        let size = (members.len() - 1) as f64 * gap;
        let start = floor.max(centre - size / 2.0);
        for (k, &m) in members.iter().enumerate() {
            out[m] = start + k as f64 * gap;
        }
        floor = start + size + gap;
    }
    let mut ceil = hi;
    for &m in order.iter().rev() {
        if out[m] > ceil {
            out[m] = ceil;
        }
        ceil = out[m] - gap;
    }
    out
}

fn inside(view: View, x: f64, y: f64) -> bool {
    x >= view.x_min && x <= view.x_max && y >= view.y_min && y <= view.y_max
}

pub fn last_in_view(points: &[Point], view: View) -> Option<RunPoint> {
    points.iter().enumerate().rev().find_map(|(i, point)| {
        let (x, y) = finite(point)?;
        inside(view, x, y).then_some(RunPoint { i, x, y })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub delay: f64,
    pub dur: f64,
}

/// Whether the pen draws on the eased curve (one run), and when each run starts and how long it takes.
pub fn timings(runs: &[Vec<RunPoint>], view: View, draw: f64, draw_runs: f64) -> (bool, Vec<Timing>) {
    if runs.len() <= 1 {
        return (true, runs.iter().map(|_| Timing { delay: 0.0, dur: draw }).collect());
    }
    let span = view.x_max - view.x_min;
    let at = |x: f64| if span > 0.0 { ((x - view.x_min) / span).clamp(0.0, 1.0) } else { 0.0 };
    let timing = |run: &Vec<RunPoint>| {
        let start = at(run.iter().fold(f64::INFINITY, |least, p| least.min(p.x)));
        let end = at(run.iter().fold(f64::NEG_INFINITY, |most, p| most.max(p.x)));
        Timing { delay: math::round(draw_runs * start), dur: math::round(draw_runs * (end - start)).max(1.0) }
    };
    (false, runs.iter().map(timing).collect())
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub s: usize,
    pub i: usize,
    pub x: f64,
    pub y: f64,
    pub px: f64,
    pub py: f64,
}

/// Every returned point the reticle may read, per series: finite and inside the window.
pub fn placed<'a>(series: impl Iterator<Item = &'a [Point]>, view: View, scale: &Scale) -> Vec<Vec<Placed>> {
    let one = |(s, points): (usize, &[Point])| {
        points
            .iter()
            .enumerate()
            .filter_map(|(i, point)| {
                let (x, y) = finite(point)?;
                inside(view, x, y).then(|| Placed { s, i, x, y, px: scale.sx(x), py: scale.sy(y) })
            })
            .collect()
    };
    series.enumerate().map(one).collect()
}

/// The returned point nearest the pointer: the nearest x of any series, then the nearest y among those at it.
pub fn nearest(placed: &[Vec<Placed>], px: f64, py: f64) -> Option<(usize, usize)> {
    let best_dx = placed.iter().flatten().fold(f64::INFINITY, |best, p| best.min((p.px - px).abs()));
    if !best_dx.is_finite() {
        return None;
    }
    let mut best = None;
    let mut best_dy = f64::INFINITY;
    for (si, series) in placed.iter().enumerate() {
        for (k, p) in series.iter().enumerate() {
            if ((p.px - px).abs() - best_dx).abs() > 0.5 {
                continue;
            }
            let dy = (p.py - py).abs();
            if dy < best_dy {
                best_dy = dy;
                best = Some((si, k));
            }
        }
    }
    best
}

/// The keyboard's next point.
pub fn step(placed: &[Vec<Placed>], (s, k): (usize, usize), key: &str) -> Option<(usize, usize)> {
    let here = placed.get(s).filter(|here| !here.is_empty())?;
    let last = here.len() - 1;
    let jump = math::round(here.len() as f64 / 10.0).max(1.0) as usize;
    let k = k.min(last);
    Some(match key {
        "ArrowRight" => (s, (k + 1).min(last)),
        "ArrowLeft" => (s, k.saturating_sub(1)),
        "PageDown" => (s, (k + jump).min(last)),
        "PageUp" => (s, k.saturating_sub(jump)),
        "Home" => (s, 0),
        "End" => (s, last),
        "ArrowDown" | "ArrowUp" => {
            let down = key == "ArrowDown";
            let x = here[k].x;
            let mut t = s;
            loop {
                t = if down { t + 1 } else { t.wrapping_sub(1) };
                let Some(other) = placed.get(t) else { return Some((s, k)) };
                if other.is_empty() {
                    continue;
                }
                let mut best = 0;
                for (i, p) in other.iter().enumerate() {
                    if (p.x - x).abs() < (other[best].x - x).abs() {
                        best = i;
                    }
                }
                return Some((t, best));
            }
        }
        _ => return None,
    })
}

const MINUS: &str = "\u{2212}";

/// A tick label: short, with the true minus sign.
pub fn format_tick(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let magnitude = n.abs();
    let text = if magnitude >= 1e4 || magnitude < 1e-3 {
        js::exponential(n, 1).replacen("e+", "e", 1)
    } else {
        js::number(math::round(n * 1000.0) / 1000.0)
    };
    text.replace('-', MINUS)
}

/// A value the reticle or the points table reads out: up to six significant figures.
pub fn format_value(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let magnitude = n.abs();
    let text = if magnitude >= 1e6 || magnitude < 1e-4 {
        js::exponential(n, 3).replacen("e+", "e", 1)
    } else {
        js::number(js::precision(n, 6).parse().unwrap_or(n))
    };
    text.replace('-', MINUS)
}
