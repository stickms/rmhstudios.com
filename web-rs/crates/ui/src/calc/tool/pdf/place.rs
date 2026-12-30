//! Where things put on a page are, and how a drag or a key changes that (`geometry.ts`, `place.ts`).

use super::{Erase, Ink, Item, Picture, Point, Rect, Shape, Text, pt};

/// How far apart lines of added text are, in ems.
pub const LEADING: f64 = 1.2;
/// Above its line and below it, text takes up about this much, in ems.
const ABOVE: f64 = 0.92;
const BELOW: f64 = 0.26;
const SMALLEST: f64 = 4.0;

/// A page's size in its file's own points, and the turn the file gives it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Size {
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub turn: u16,
}

/// From a place on the page as it is shown to one on the page as the file has it, both from the top left.
pub fn from_shown(p: Point, turn: u16, size: Size) -> Point {
    match turn {
        90 => pt(p.y, size.height - p.x),
        180 => pt(size.width - p.x, size.height - p.y),
        270 => pt(size.width - p.y, p.x),
        _ => p,
    }
}

/// The angle of something that is level on the page as it is shown.
pub fn level_on(turn: u16) -> f64 {
    if turn == 0 { 0.0 } else { -f64::from(turn) * std::f64::consts::PI / 180.0 }
}

pub fn bounds_of<'a>(points: impl IntoIterator<Item = &'a Point>) -> Rect {
    let (mut l, mut t, mut r, mut b) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        (l, t, r, b) = (l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y));
    }
    if l > r {
        return Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
    }
    Rect { x: l, y: t, width: r - l, height: b - t }
}

/// A rectangle's corners, in order around it, turned by `angle` (clockwise where y points down) about its middle.
pub fn corners_of(rect: Rect, angle: f64) -> Vec<Point> {
    let (cx, cy) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let (sin, cos) = angle.sin_cos();
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(i, j)| {
            let (dx, dy) = (i * rect.width / 2.0, j * rect.height / 2.0);
            pt(cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
        })
        .collect()
}

fn side(p: Point, a: Point, b: Point) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Whether `p` is in the four-cornered shape `quad`, whose corners go round it either way.
pub fn inside(p: Point, quad: &[Point]) -> bool {
    let mut sign = 0.0;
    for i in 0..quad.len() {
        let s = side(p, quad[i], quad[(i + 1) % quad.len()]);
        if s != 0.0 {
            if sign != 0.0 && s.signum() != sign {
                return false;
            }
            sign = s.signum();
        }
    }
    true
}

/// The corners of the box around something, from its own top left. `width_of` is how wide a text's lines are.
pub fn outline_of(item: &Item, width_of: &dyn Fn(&Text) -> f64) -> Vec<Point> {
    match item {
        Item::Ink(ink) => {
            let b = bounds_of(ink.strokes.iter().flatten());
            let pad = ink.width / 2.0;
            let around =
                Rect { x: b.x - pad, y: b.y - pad, width: b.width + 2.0 * pad, height: b.height + 2.0 * pad };
            corners_of(around, 0.0)
        }
        Item::Picture(p) => corners_of(Rect { x: p.x, y: p.y, width: p.width, height: p.height }, p.angle),
        Item::Erase(e) => corners_of(Rect { x: e.x, y: e.y, width: e.width, height: e.height }, e.angle),
        Item::Text(t) => {
            let width = width_of(t).max(t.size * 0.3);
            let lines = t.text.split('\n').count() as f64;
            let (sin, cos) = t.angle.sin_cos();
            let at = |x: f64, y: f64| pt(t.x + x * cos - y * sin, t.y + x * sin + y * cos);
            let from = if t.rtl { -width } else { 0.0 };
            let (top, bottom) = (-ABOVE * t.size, (BELOW + (lines - 1.0) * LEADING) * t.size);
            vec![at(from, top), at(from + width, top), at(from + width, bottom), at(from, bottom)]
        }
    }
}

/// `item` moved on its page.
pub fn moved(item: &Item, dx: f64, dy: f64) -> Item {
    let mut out = item.clone();
    match &mut out {
        Item::Ink(ink) => ink.strokes.iter_mut().flatten().for_each(|p| *p = pt(p.x + dx, p.y + dy)),
        Item::Text(t) => (t.x, t.y) = (t.x + dx, t.y + dy),
        Item::Picture(p) => (p.x, p.y) = (p.x + dx, p.y + dy),
        Item::Erase(e) => (e.x, e.y) = (e.x + dx, e.y + dy),
    }
    out
}

/// Where a rectangle of this size and turn goes for its top left corner to be at `corner`.
fn placed_from(corner: Point, angle: f64, width: f64, height: f64) -> (f64, f64) {
    let (sin, cos) = angle.sin_cos();
    let middle = pt(corner.x + (width * cos - height * sin) / 2.0, corner.y + (width * sin + height * cos) / 2.0);
    (middle.x - width / 2.0, middle.y - height / 2.0)
}

fn stretched(ink: &Ink, from: Point, kx: f64, ky: f64) -> Item {
    let mut out = ink.clone();
    out.strokes.iter_mut().flatten().for_each(|p| *p = pt(from.x + (p.x - from.x) * kx, from.y + (p.y - from.y) * ky));
    Item::Ink(out)
}

/// `item` with the bottom right corner of its box pulled to `to`. Text, pictures and drawings with a shape keep theirs.
pub fn resized(item: &Item, to: Point, width_of: &dyn Fn(&Text) -> f64) -> Item {
    let outline = outline_of(item, width_of);
    let (corner, far) = (outline[0], outline[2]);
    let angle = match item {
        Item::Ink(_) => 0.0,
        Item::Text(t) => t.angle,
        Item::Picture(p) => p.angle,
        Item::Erase(e) => e.angle,
    };
    let (sin, cos) = angle.sin_cos();
    let local = |p: Point| {
        pt((p.x - corner.x) * cos + (p.y - corner.y) * sin, (p.y - corner.y) * cos - (p.x - corner.x) * sin)
    };
    let (old, next) = (local(far), local(to));
    let boxed = match item {
        Item::Erase(_) => true,
        Item::Ink(i) => i.shape == Shape::Box,
        _ => false,
    };
    if boxed {
        let (width, height) = (next.x.max(SMALLEST), next.y.max(SMALLEST));
        let or_one = |n: f64| if n == 0.0 { 1.0 } else { n };
        return match item {
            Item::Erase(e) => {
                let (x, y) = placed_from(corner, e.angle, width, height);
                Item::Erase(Erase { x, y, width, height, ..e.clone() })
            }
            Item::Ink(i) => stretched(i, corner, width / or_one(old.x), height / or_one(old.y)),
            other => other.clone(),
        };
    }
    let least = SMALLEST / old.x.max(old.y).max(1.0);
    let squared = old.x * old.x + old.y * old.y;
    let k = least.max((next.x * old.x + next.y * old.y) / if squared == 0.0 { 1.0 } else { squared });
    match item {
        Item::Ink(i) => stretched(i, corner, k, k),
        Item::Picture(p) => {
            let (width, height) = (p.width * k, p.height * k);
            let (x, y) = placed_from(corner, p.angle, width, height);
            Item::Picture(Picture { x, y, width, height, ..p.clone() })
        }
        Item::Text(t) => {
            let size = (t.size * k).clamp(3.0, 400.0);
            let size = (size * 10.0).round() / 10.0;
            // The top left corner stays where it is, so the line under the letters moves down as they grow.
            let grow = size / t.size;
            let start = local(pt(t.x, t.y));
            let (x, y) = (start.x * grow, start.y * grow);
            Item::Text(Text {
                size,
                x: corner.x + x * cos - y * sin,
                y: corner.y + x * sin + y * cos,
                ..t.clone()
            })
        }
        other => other.clone(),
    }
}

/// How far a point is from the four-cornered shape around something. 0 inside.
pub fn distance_to(p: Point, corners: &[Point]) -> f64 {
    if inside(p, corners) {
        return 0.0;
    }
    (0..corners.len())
        .map(|i| {
            let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let squared = dx * dx + dy * dy;
            let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / if squared == 0.0 { 1.0 } else { squared }).clamp(0.0, 1.0);
            (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The one of `shapes` under `p`, or the nearest within `reach`, by its place. The last drawn is on top.
pub fn nearest<'a>(p: Point, shapes: impl IntoIterator<Item = &'a [Point]>, reach: f64) -> Option<usize> {
    let mut best = None;
    let mut least = reach;
    for (i, shape) in shapes.into_iter().enumerate() {
        let far = distance_to(p, shape);
        if far <= least {
            (best, least) = (Some(i), far);
        }
    }
    best
}

/// The box a little further out, so its line is not on the letters.
pub fn widened(corners: &[Point], by: f64) -> Vec<Point> {
    let unit = |p: Point, q: Point| {
        let length = (q.x - p.x).hypot(q.y - p.y);
        let length = if length == 0.0 { 1.0 } else { length };
        pt((q.x - p.x) / length * by, (q.y - p.y) / length * by)
    };
    let (along, down) = (unit(corners[0], corners[1]), unit(corners[0], corners[3]));
    corners
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let across = if i == 1 || i == 2 { 1.0 } else { -1.0 };
            let low = if i >= 2 { 1.0 } else { -1.0 };
            pt(p.x + along.x * across + down.x * low, p.y + along.y * across + down.y * low)
        })
        .collect()
}

/// The rectangle between two corners of a drag.
pub fn between(a: Point, b: Point) -> Rect {
    Rect { x: a.x.min(b.x), y: a.y.min(b.y), width: (a.x - b.x).abs(), height: (a.y - b.y).abs() }
}

/// Points closer together than `least` say nothing more about a stroke.
pub fn thinned(points: &[Point], least: f64) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let far = out.last().is_none_or(|last| (p.x - last.x).hypot(p.y - last.y) >= least);
        if far || i == points.len() - 1 {
            out.push(*p);
        }
    }
    out
}

/// Where something of `shape` goes, at most `wide` points across, at `at` (shares of the page as it is shown), level
/// there. The box, and its angle.
pub fn place(shape: (f64, f64), wide: f64, at: Point, turn: u16, size: Size) -> (Rect, f64) {
    let (w, h) = if turn % 180 != 0 { (size.height, size.width) } else { (size.width, size.height) };
    let k = (wide.min(w * 0.6) / shape.0).min(h * 0.5 / shape.1);
    let (width, height) = (shape.0 * k, shape.1 * k);
    let c = from_shown(pt(at.x * w, at.y * h), turn, size);
    (Rect { x: c.x - width / 2.0, y: c.y - height / 2.0, width, height }, level_on(turn))
}

/// Lines drawn on a signing pad, moved into `into`, which is turned by `angle`. With the thickness they get.
pub fn placed_strokes(strokes: &[Vec<Point>], stroke: f64, into: Rect, angle: f64) -> (Vec<Vec<Point>>, f64) {
    let bounds = bounds_of(strokes.iter().flatten());
    let k = into.width / bounds.width.max(1.0);
    let (sin, cos) = angle.sin_cos();
    let turned = |p: &Point| {
        let dx = (p.x - bounds.x - bounds.width / 2.0) * k;
        let dy = (p.y - bounds.y - bounds.height / 2.0) * k;
        pt(into.x + into.width / 2.0 + dx * cos - dy * sin, into.y + into.height / 2.0 + dx * sin + dy * cos)
    };
    (strokes.iter().map(|s| s.iter().map(turned).collect()).collect(), (stroke * k).max(0.6))
}
