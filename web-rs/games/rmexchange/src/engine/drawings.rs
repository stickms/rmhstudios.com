//! Chart drawings as data (`ui/chart/drawings.ts`): what a drawing is, how it is kept, and the geometry. A drawing is
//! anchored in (time, price), so it stays put through zoom, pan, live bars and an interval change.

use kit::json::{Raw, read, write};
use serde::{Deserialize, Serialize};

use super::decimal::number;
use super::types::Candle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Trend,
    Ray,
    Hline,
    Rect,
    Fib,
    Text,
}

impl Kind {
    /// Anchors it needs.
    pub fn points(self) -> usize {
        match self {
            Kind::Hline | Kind::Text => 1,
            _ => 2,
        }
    }
}

pub const FIB_LEVELS: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];
pub const TEXT_MAX: usize = 200;
/// Read at most; see [`parse`].
pub const DRAWINGS_MAX: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    /// Epoch ms.
    pub t: f64,
    pub p: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub id: String,
    pub kind: Kind,
    pub points: Vec<Anchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Serialize)]
struct Kept<'a> {
    v: u8,
    drawings: &'a [Drawing],
}

pub fn serialize(drawings: &[Drawing]) -> String {
    write(&Kept { v: 1, drawings }).unwrap_or_default()
}

/// `String.prototype.slice(0, n)`, without cutting a pair in two.
pub fn slice(text: &str, most: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= most
        })
        .collect()
}

#[derive(Deserialize)]
struct File {
    v: Raw,
    drawings: Vec<Raw>,
}

#[derive(Deserialize)]
struct Item {
    id: Raw,
    kind: Kind,
    points: Vec<Anchor>,
    #[serde(default)]
    text: Option<Raw>,
}

/// Reads what [`serialize`] wrote; anything malformed is dropped.
pub fn parse(raw: Option<&str>) -> Vec<Drawing> {
    let Some(file) = raw.and_then(read::<File>) else { return Vec::new() };
    if read::<f64>(&file.v.0) != Some(1.0) {
        return Vec::new();
    }
    file.drawings
        .iter()
        .take(DRAWINGS_MAX)
        .filter_map(|raw| {
            let item: Item = read(&raw.0)?;
            let id: String = read(&item.id.0)?;
            if item.points.len() != item.kind.points()
                || !item.points.iter().all(|a| a.t.is_finite() && a.p.is_finite())
            {
                return None;
            }
            let text = (item.kind == Kind::Text).then(|| {
                let said = item.text.map(|t| read::<String>(&t.0).unwrap_or(t.0)).unwrap_or_default();
                slice(&said, TEXT_MAX)
            });
            Some(Drawing { id, kind: item.kind, points: item.points, text })
        })
        .collect()
}

/// The bar index a time falls at, fractional between bars; `times` are bar open times, ascending.
pub fn time_to_logical(times: &[f64], t: f64, step: f64) -> f64 {
    let n = times.len();
    if n == 0 {
        return f64::NAN;
    }
    if t <= times[0] {
        return (t - times[0]) / step;
    }
    if t >= times[n - 1] {
        return (n - 1) as f64 + (t - times[n - 1]) / step;
    }
    let (mut lo, mut hi) = (0, n - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) >> 1;
        if times[mid] <= t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo as f64 + (t - times[lo]) / (times[hi] - times[lo])
}

pub fn logical_to_time(times: &[f64], logical: f64, step: f64) -> f64 {
    let n = times.len();
    if n == 0 {
        return f64::NAN;
    }
    if logical <= 0.0 {
        return times[0] + logical * step;
    }
    if logical >= (n - 1) as f64 {
        return times[n - 1] + (logical - (n - 1) as f64) * step;
    }
    let i = logical.floor() as usize;
    times[i] + (logical - i as f64) * (times[i + 1] - times[i])
}

/// Magnet: the nearest bar's open time and whichever of its open, high, low or close is closest to `p`.
pub fn snap(candles: &[Candle], logical: f64, p: f64) -> Option<Anchor> {
    let last = candles.len().checked_sub(1)?;
    let c = &candles[((logical + 0.5).floor().max(0.0) as usize).min(last)];
    let prices = [&c.o, &c.h, &c.l, &c.c].map(|s| number(s));
    let mut best = prices[0];
    for x in prices {
        if (x - p).abs() < (best - p).abs() {
            best = x;
        }
    }
    Some(Anchor { t: c.t.0, p: best })
}

/// Level 0 at the second anchor, level 1 at the first.
pub fn fib_price(points: &[Anchor], level: f64) -> f64 {
    let (a, b) = (points[0], points[points.len() - 1]);
    b.p + (a.p - b.p) * level
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

/// A drawing on the screen: one point per anchor.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Projected {
    pub id: String,
    pub kind: Kind,
    pub text: String,
    pub pts: Vec<Pt>,
    /// Fib only: the y of each level.
    #[serde(default)]
    pub levels: Vec<f64>,
}

fn to_segment(p: Pt, a: Pt, b: Pt, ray: bool) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx * dx + dy * dy;
    let mut u = if len == 0.0 { 0.0 } else { ((p.x - a.x) * dx + (p.y - a.y) * dy) / len };
    u = if ray { u.max(0.0) } else { u.clamp(0.0, 1.0) };
    (p.x - (a.x + u * dx)).hypot(p.y - (a.y + u * dy))
}

/// The box of a text note: x, y, width, height.
pub fn text_box(at: Pt, text: &str) -> (f64, f64, f64, f64) {
    let length = text.encode_utf16().count() as f64;
    (at.x, at.y - 16.0, (length * 7.0).max(24.0) + 8.0, 20.0)
}

/// The topmost drawing under `p` within `tol` px, and which handle when `p` is on an anchor of the selected one.
pub fn hit_test(items: &[Projected], p: Pt, tol: f64, selected: Option<&str>) -> Option<(String, Option<usize>)> {
    if let Some(sel) = selected.and_then(|id| items.iter().find(|i| i.id == id))
        && let Some(h) = sel.pts.iter().position(|q| (q.x - p.x).hypot(q.y - p.y) <= tol)
    {
        return Some((sel.id.clone(), Some(h)));
    }
    items.iter().rev().find_map(|item| {
        let a = *item.pts.first()?;
        let b = *item.pts.last()?;
        let within_x = p.x >= a.x.min(b.x) - tol && p.x <= a.x.max(b.x) + tol;
        let hit = match item.kind {
            Kind::Trend => to_segment(p, a, b, false) <= tol,
            Kind::Ray => to_segment(p, a, b, true) <= tol,
            Kind::Hline => (p.y - a.y).abs() <= tol,
            Kind::Rect => within_x && p.y >= a.y.min(b.y) - tol && p.y <= a.y.max(b.y) + tol,
            Kind::Fib => within_x && item.levels.iter().any(|y| (p.y - y).abs() <= tol),
            Kind::Text => {
                let (x, y, w, h) = text_box(a, &item.text);
                p.x >= x - tol && p.x <= x + w + tol && p.y >= y - tol && p.y <= y + h + tol
            }
        };
        hit.then(|| (item.id.clone(), None))
    })
}
