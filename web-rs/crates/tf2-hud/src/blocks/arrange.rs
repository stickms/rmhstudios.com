//! Panels moved and brought into order.
//!
//! A tool says how far each panel goes on the screen. [`plan`] takes from that how far each is moved in its file: a
//! panel that is in another, or pinned to it, goes along when that one is moved, and must not go twice. [`write`] puts
//! it in the files, and keeps what each panel is measured from.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::apply::{Texts, key_to_write};
use super::{Named, Read};
use crate::layout::{Rect, shift};
use crate::props::Reading;
use crate::scene::Panel;

/// How far each panel goes, in pixels, by its id.
pub type Moves = BTreeMap<String, (f64, f64)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    /// One above the other, in the middle.
    CenterX,
    /// Beside each other, in the middle.
    CenterY,
}

/// What they all are in.
pub fn bounds(panels: &[&Panel]) -> Rect {
    let least = |of: fn(&Rect) -> f64| panels.iter().map(|panel| of(&panel.rect)).fold(f64::INFINITY, f64::min);
    let most = |of: fn(&Rect) -> f64| panels.iter().map(|panel| of(&panel.rect)).fold(f64::NEG_INFINITY, f64::max);
    let (x, y) = (least(|r| r.x), least(|r| r.y));
    Rect { x, y, w: most(|r| r.x + r.w) - x, h: most(|r| r.y + r.h) - y }
}

fn moves(panels: &[&Panel], by: impl Fn(&Rect) -> (f64, f64)) -> Moves {
    panels.iter().map(|panel| (panel.id.clone(), by(&panel.rect))).collect()
}

pub fn by(panels: &[&Panel], dx: f64, dy: f64) -> Moves {
    moves(panels, |_| (dx, dy))
}

pub fn align(panels: &[&Panel], mode: Align) -> Moves {
    if panels.len() < 2 {
        return Moves::new();
    }
    let b = bounds(panels);
    moves(panels, |r| match mode {
        Align::Left => (b.x - r.x, 0.0),
        Align::Right => (b.x + b.w - (r.x + r.w), 0.0),
        Align::CenterX => (b.x + b.w / 2.0 - (r.x + r.w / 2.0), 0.0),
        Align::Top => (0.0, b.y - r.y),
        Align::Bottom => (0.0, b.y + b.h - (r.y + r.h)),
        Align::CenterY => (0.0, b.y + b.h / 2.0 - (r.y + r.h / 2.0)),
    })
}

impl Axis {
    /// Where a panel begins along it, and how long it is.
    fn of(self, rect: &Rect) -> (f64, f64) {
        if self == Self::X { (rect.x, rect.w) } else { (rect.y, rect.h) }
    }
}

/// Puts them one after the other from where the first is, with what `gap` says between them.
fn in_a_row(panels: &[&Panel], axis: Axis, gap: impl Fn(&[&Panel]) -> f64) -> Moves {
    let mut sorted = panels.to_vec();
    kit::js::sort_by(&mut sorted, |a, b| {
        axis.of(&a.rect).0.partial_cmp(&axis.of(&b.rect).0).unwrap_or(Ordering::Equal)
    });
    let gap = gap(&sorted);
    let Some(mut at) = sorted.first().map(|panel| axis.of(&panel.rect).0) else { return Moves::new() };
    let mut out = Moves::new();
    for panel in sorted {
        let (start, len) = axis.of(&panel.rect);
        let by = at - start;
        out.insert(panel.id.clone(), if axis == Axis::X { (by, 0.0) } else { (0.0, by) });
        at += len + gap;
    }
    out
}

/// The same room between them all. The first and the last stay.
pub fn distribute(panels: &[&Panel], axis: Axis) -> Moves {
    if panels.len() < 3 {
        return Moves::new();
    }
    in_a_row(panels, axis, |sorted| {
        let (Some(first), Some(last)) = (sorted.first(), sorted.last()) else { return 0.0 };
        let (start, (end, len)) = (axis.of(&first.rect).0, axis.of(&last.rect));
        let filled = sorted.iter().fold(0.0, |sum, panel| sum + axis.of(&panel.rect).1);
        (end + len - start - filled) / (sorted.len() - 1) as f64
    })
}

/// One after the other with `gap` pixels between them. The first stays.
pub fn stack(panels: &[&Panel], axis: Axis, gap: f64) -> Moves {
    if panels.len() < 2 { Moves::new() } else { in_a_row(panels, axis, |_| gap) }
}

/// How far each of `panels` is moved in its file so that it goes as far as `wanted` says. `all` is the scene.
pub fn plan(panels: &[&Panel], all: &[Panel], wanted: &Moves, read: Read, reading: Reading) -> Moves {
    let by_id: BTreeMap<&str, &Panel> = all.iter().map(|panel| (panel.id.as_str(), panel)).collect();
    let moving: BTreeSet<&str> = panels.iter().map(|panel| panel.id.as_str()).collect();
    // The first of each name among those that are in one panel and one file.
    let mut named: BTreeMap<(&str, &str, String), &str> = BTreeMap::new();
    for panel in all {
        let parent = panel.parent_id.as_deref().unwrap_or_default();
        let name = panel.key_path.last().map(|key| key.to_lowercase()).unwrap_or_default();
        named.entry((&panel.file, parent, name)).or_insert(&panel.id);
    }
    // The nearest that is moved of a panel and those it is in.
    let rides_on = |id: Option<&str>| {
        let mut at = id.and_then(|id| by_id.get_key_value(id).map(|(id, _)| *id).or_else(|| moving.get(id).copied()));
        for _ in 0..64 {
            let id = at.filter(|id| !id.is_empty())?;
            if moving.contains(id) {
                return Some(id);
            }
            at = by_id.get(id)?.parent_id.as_deref();
        }
        None
    };
    let mut texts = Texts::new(read);
    let mut carrier = |panel: &Panel| {
        let props = if panel.is_frame { None } else { texts.props(&panel.file, &panel.key_path, reading) };
        let pin = props.as_ref().and_then(|props| props.get("pin_to_sibling")).filter(|pin| !pin.is_empty());
        let parent = panel.parent_id.as_deref();
        let to = pin.and_then(|pin| named.get(&(panel.file.as_str(), parent.unwrap_or_default(), pin.to_lowercase())));
        rides_on(to.copied().or(parent))
    };

    let wanted = |id: &str| wanted.get(id).copied().unwrap_or_default();
    let mut out = Moves::new();
    for panel in panels {
        // From a panel to what carries it, and on. Pins that go in a circle end at the first that is on the way: it is
        // held to stand still.
        let mut way = BTreeSet::new();
        let mut at = Some(*panel);
        while let Some(panel) = at.filter(|panel| !out.contains_key(&panel.id)) {
            way.insert(panel.id.as_str());
            let on = carrier(panel).filter(|id| !way.contains(id));
            let (want, with) = (wanted(&panel.id), on.map(wanted).unwrap_or_default());
            out.insert(panel.id.clone(), (want.0 - with.0, want.1 - with.1));
            at = on.and_then(|id| by_id.get(id).copied());
        }
    }
    out
}

/// Writes the moves of `plan` into the files. `scale` is how many pixels a unit of the files is.
pub fn write(panels: &[&Panel], moves: &Moves, scale: f64, read: Read, reading: Reading) -> Named<String> {
    let mut texts = Texts::new(read);
    for panel in panels {
        let Some(&(dx, dy)) = moves.get(&panel.id) else { continue };
        if dx.abs() < 0.5 && dy.abs() < 0.5 {
            continue;
        }
        let Some(props) = texts.props(&panel.file, &panel.key_path, reading) else { continue };
        for (key, by) in [("xpos", dx / scale), ("ypos", dy / scale)] {
            // Less than half a unit is nothing in a file of whole numbers.
            if by.abs() >= 0.5 {
                let key = key_to_write(&props, key, reading.minmode);
                texts.set(&panel.file, &panel.key_path, &key, &shift(props.get(&key), by), reading.env);
            }
        }
        texts.touch(&panel.file);
    }
    texts.done()
}
