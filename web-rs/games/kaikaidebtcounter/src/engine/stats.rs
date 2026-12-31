//! `lib/kaikai-debt/stats.ts`: what `/api/kaikai-debt/stats` answers, and the sums the charts make of it.

use serde::Deserialize;

use super::debt::{
    ANNUAL_INTEREST_RATE, CATEGORIES, EPOCH_MS, Entry, Person, SECONDS_PER_YEAR, accrual_factor, civil, days_from,
    format_compact,
};

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Agg {
    pub count: f64,
    pub principal_cents: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Totals {
    pub count: f64,
    pub principal_cents: f64,
    pub basis_cents: f64,
    pub member_principal_cents: f64,
    pub member_entry_count: f64,
    pub contributor_count: f64,
    pub creditor_count: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Category {
    pub category: String,
    pub count: f64,
    pub principal_cents: f64,
    pub basis_cents: f64,
    pub max_cents: f64,
    pub member_count: f64,
    pub member_principal_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Month {
    pub start_ms: f64,
    pub count: f64,
    pub principal_cents: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Bucket {
    pub index: usize,
    pub lo_cents: f64,
    pub count: f64,
    pub principal_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cell {
    pub start_ms: f64,
    pub category: String,
    pub count: f64,
    pub principal_cents: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Rhythm {
    pub weekday: u32,
    pub hour: u32,
    pub count: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PersonStat {
    pub person: Person,
    pub count: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Source {
    pub source: String,
    pub count: f64,
    pub basis_cents: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Moments {
    pub p50_cents: f64,
    pub p99_cents: f64,
    pub mean_cents: f64,
    pub stdev_cents: f64,
    pub gini: f64,
    pub hhi: f64,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Span {
    pub oldest_ms: f64,
    pub newest_ms: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub as_of_ms: f64,
    pub totals: Totals,
    pub categories: Vec<Category>,
    pub timeline: Vec<Month>,
    pub grid: Vec<Cell>,
    pub distribution: Vec<Bucket>,
    pub rhythm: Vec<Rhythm>,
    pub creditors: Vec<PersonStat>,
    pub contributors: Vec<PersonStat>,
    pub largest: Vec<Entry>,
    pub moments: Moments,
    pub sources: Vec<Source>,
    pub span: Span,
}

pub const EDGES: [f64; 14] = [
    1.0,
    100.0,
    250.0,
    500.0,
    1_000.0,
    2_500.0,
    5_000.0,
    10_000.0,
    25_000.0,
    50_000.0,
    100_000.0,
    500_000.0,
    1_000_000.0,
    10_000_000.0,
];

/// What the charts draw before, or without, an answer.
pub fn empty(as_of_ms: f64) -> Stats {
    Stats {
        as_of_ms,
        categories: CATEGORIES.iter().map(|c| Category { category: (*c).into(), ..Category::default() }).collect(),
        distribution: EDGES
            .iter()
            .enumerate()
            .map(|(index, lo)| Bucket { index, lo_cents: *lo, ..Bucket::default() })
            .collect(),
        span: Span { oldest_ms: as_of_ms, newest_ms: as_of_ms },
        ..Stats::default()
    }
}

pub fn value_now(basis: f64, at_ms: f64) -> f64 {
    basis * accrual_factor(at_ms)
}

pub fn distribution_label(index: usize) -> String {
    let lo = EDGES.get(index).copied().unwrap_or(0.0);
    match EDGES.get(index + 1) {
        Some(hi) => [format_compact(lo), "–".into(), format_compact(*hi)].concat(),
        None => [format_compact(lo), "+".into()].concat(),
    }
}

/// The last instant of the UTC month `start` is in.
pub fn end_of_month(start_ms: f64) -> f64 {
    let (year, month, _) = civil((start_ms / 86_400_000.0).floor() as i64);
    let (year, month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    days_from(year, month, 1) as f64 * 86_400_000.0 - 1.0
}

/// When the debt reaches `target`. None if it is behind, or never.
pub fn time_to_reach(basis: f64, target: f64) -> Option<f64> {
    if !(basis > 0.0 && target > 0.0) {
        return None;
    }
    let seconds = (target / basis).ln() / ANNUAL_INTEREST_RATE * SECONDS_PER_YEAR;
    (seconds > 0.0).then_some(EPOCH_MS + seconds * 1000.0)
}

pub fn linear(d0: f64, d1: f64, r0: f64, r1: f64) -> impl Fn(f64) -> f64 {
    let span = d1 - d0;
    move |value| if span == 0.0 { f64::midpoint(r0, r1) } else { r0 + (value - d0) / span * (r1 - r0) }
}

pub fn log_scale(d0: f64, d1: f64, r0: f64, r1: f64) -> impl Fn(f64) -> f64 {
    let lo = d0.max(1.0).log10();
    let hi = d1.max(10.0).log10();
    let span = hi - lo;
    move |value| if span == 0.0 { f64::midpoint(r0, r1) } else { r0 + (value.max(1.0).log10() - lo) / span * (r1 - r0) }
}

pub fn nice_ticks(min: f64, max: f64, count: f64) -> Vec<f64> {
    if !min.is_finite() || !max.is_finite() || max <= min {
        return vec![min];
    }
    let raw = (max - min) / count.max(1.0);
    let magnitude = 10_f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    let step = if normalized >= 5.0 {
        10.0
    } else if normalized >= 2.0 {
        5.0
    } else if normalized >= 1.0 {
        2.0
    } else {
        1.0
    } * magnitude;
    let mut out = Vec::new();
    let mut v = (min / step).ceil() * step;
    while v <= max + step * 0.001 {
        out.push(v);
        v += step;
    }
    out
}

pub fn log_ticks(min: f64, max: f64) -> Vec<f64> {
    let lo = min.max(1.0).log10().floor() as i32;
    let hi = max.max(10.0).log10().ceil() as i32;
    (lo..=hi).map(|e| 10_f64.powi(e)).collect()
}

/// `M x y L x y …`
pub fn line_path(points: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&super::debt::n(*x));
        d.push(' ');
        d.push_str(&super::debt::n(*y));
    }
    d
}

/// The line, closed down to `base` between `from` and `to`.
pub fn closed(line: &str, to: f64, from: f64, base: f64) -> String {
    let n = super::debt::n;
    [line, "L", &n(to), " ", &n(base), "L", &n(from), " ", &n(base), "Z"].concat()
}

pub fn nearest(xs: &[f64], x: f64) -> Option<usize> {
    if xs.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (0, xs.len() - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if xs[mid] < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(if (xs[lo] - x).abs() <= (xs[hi] - x).abs() { lo } else { hi })
}

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The squarified treemap (Bruls, Huizing and van Wijk).
pub fn squarify(values: &[f64], width: f64, height: f64) -> Vec<Tile> {
    let mut items: Vec<(f64, usize)> =
        values.iter().enumerate().filter(|(_, v)| **v > 0.0).map(|(i, v)| (*v, i)).collect();
    kit::js::sort_by(&mut items, |a, b| b.0.total_cmp(&a.0));
    let total: f64 = items.iter().map(|i| i.0).sum();
    if total <= 0.0 || width <= 0.0 || height <= 0.0 {
        return Vec::new();
    }
    let scale = width * height / total;
    let (mut x, mut y, mut w, mut h) = (0.0, 0.0, width, height);
    let mut out = Vec::new();
    let mut row: Vec<(f64, usize)> = Vec::new();
    let worst = |row: &[(f64, usize)], next: Option<f64>, side: f64| -> f64 {
        if row.is_empty() && next.is_none() || side <= 0.0 {
            return f64::INFINITY;
        }
        let areas = row.iter().map(|i| i.0).chain(next).map(|v| v * scale);
        let (mut sum, mut min, mut max) = (0.0_f64, f64::INFINITY, 0.0_f64);
        for area in areas {
            sum += area;
            min = min.min(area);
            max = max.max(area);
        }
        let (s2, sum2) = (side * side, sum * sum);
        (s2 * max / sum2).max(sum2 / (s2 * min))
    };
    let mut flush = |row: &mut Vec<(f64, usize)>, x: &mut f64, y: &mut f64, w: &mut f64, h: &mut f64| {
        if row.is_empty() {
            return;
        }
        let side = w.min(*h);
        let depth = row.iter().map(|i| i.0 * scale).sum::<f64>() / side;
        let mut offset = 0.0;
        for item in row.iter() {
            let length = item.0 * scale / depth;
            out.push(if *w >= *h {
                Tile { index: item.1, x: *x, y: *y + offset, w: depth, h: length }
            } else {
                Tile { index: item.1, x: *x + offset, y: *y, w: length, h: depth }
            });
            offset += length;
        }
        if *w >= *h {
            *x += depth;
            *w -= depth;
        } else {
            *y += depth;
            *h -= depth;
        }
        row.clear();
    };
    for item in items {
        let side = w.min(h);
        if !row.is_empty() && worst(&row, Some(item.0), side) > worst(&row, None, side) {
            flush(&mut row, &mut x, &mut y, &mut w, &mut h);
        }
        row.push(item);
    }
    flush(&mut row, &mut x, &mut y, &mut w, &mut h);
    out
}

/// The (month × category) grid, filled out: month by month, eight kinds in each.
#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub months: Vec<f64>,
    pub cells: Vec<Cell>,
    pub max_count: f64,
    pub max_basis: f64,
}

pub fn grid(cells: &[Cell]) -> Grid {
    let mut months: Vec<f64> = cells.iter().map(|c| c.start_ms).collect();
    kit::js::sort_by(&mut months, f64::total_cmp);
    months.dedup();
    let mut out = Grid { months, ..Grid::default() };
    for &start_ms in &out.months {
        for category in CATEGORIES {
            let cell = cells
                .iter()
                .rev()
                .find(|c| c.start_ms == start_ms && c.category == category)
                .cloned()
                .unwrap_or_else(|| Cell { start_ms, category: category.into(), ..Cell::default() });
            out.max_count = out.max_count.max(cell.count);
            out.max_basis = out.max_basis.max(cell.basis_cents);
            out.cells.push(cell);
        }
    }
    out
}

/// All 168 hours of a week.
pub fn rhythm(cells: &[Rhythm]) -> Vec<Rhythm> {
    let mut out: Vec<Rhythm> =
        (0..168).map(|i| Rhythm { weekday: i / 24, hour: i % 24, ..Rhythm::default() }).collect();
    for cell in cells {
        if let Some(at) = out.get_mut((cell.weekday * 24 + cell.hour) as usize) {
            *at = *cell;
        }
    }
    out
}
