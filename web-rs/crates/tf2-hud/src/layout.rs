//! Where panels stand, as the engine reckons it. Every number of a file is on a screen of 640 by 480 and grows with the
//! height; a letter before it says what it is measured from, and `pin_to_sibling` measures from another panel. Sums are
//! cut to whole pixels where the engine cuts them.

use serde::Serialize;

use crate::js::{parse_float, round, show, trim};
use crate::props::Props;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn moved(self, dx: f64, dy: f64) -> Self {
        Self { x: self.x + dx, y: self.y + dy, ..self }
    }
    pub fn holds(self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Screen {
    pub w: f64,
    pub h: f64,
}

impl Screen {
    pub fn scale(self) -> f64 {
        self.h / 480.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// Whose size a number is a share of.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Of {
    /// The panel's own: `cs-0.5` puts it in the middle.
    #[serde(rename = "self")]
    Own,
    Parent,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dim {
    pub value: f64,
    pub align: Align,
    /// `f`: what is left of the parent.
    pub fill: bool,
    pub of: Option<Of>,
    /// `o1.6`: so many times the panel's other side.
    pub of_other: bool,
    /// The rest of a chain (`c-34+273`), to add or to take away.
    pub more: Option<(f64, Box<Dim>)>,
}

/// `[-+]?\d*\.?\d+` at the start, as long as it can be.
fn number_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |from: usize| bytes[from..].iter().take_while(|b| b.is_ascii_digit()).count();
    let sign = usize::from(text.starts_with(['+', '-']));
    let whole = digits(sign);
    let point = sign + whole;
    if bytes.get(point) == Some(&b'.') {
        let after = digits(point + 1);
        if after > 0 {
            return point + 1 + after;
        }
    }
    if whole > 0 { point } else { 0 }
}

/// The two letters a number may have before it, and how long they are.
fn letters(text: &str, first: &str, second: &str) -> (char, char, usize) {
    let mut at = 0;
    let mut take = |of: &str| {
        let c = text[at..].chars().next().map_or(' ', |c| c.to_ascii_lowercase());
        if of.contains(c) {
            at += 1;
            c
        } else {
            ' '
        }
    };
    let (a, b) = (take(first), take(second));
    (a, b, at)
}

impl Dim {
    pub fn read(raw: Option<&str>) -> Self {
        Self::chain(raw.unwrap_or_default(), 0)
    }

    fn chain(raw: &str, deep: usize) -> Self {
        let text = trim(raw);
        let (prefix, of, start) = letters(text, "rcfo", "sp");
        let end = start + number_end(&text[start..]);
        let rest = &text[end..];
        let more = if deep < 8 && end > start && rest.starts_with(['+', '-']) {
            let sign = if rest.starts_with('-') { -1.0 } else { 1.0 };
            Some((sign, Box::new(Self::chain(&rest[1..], deep + 1))))
        } else {
            None
        };
        Self {
            value: parse_float(&text[start..end]).unwrap_or(0.0),
            align: match prefix {
                'r' => Align::End,
                'c' => Align::Center,
                _ => Align::Start,
            },
            fill: prefix == 'f',
            of: match of {
                's' => Some(Of::Own),
                'p' => Some(Of::Parent),
                _ => None,
            },
            of_other: prefix == 'o',
            more,
        }
    }

    /// Where a panel of size `own` begins in a parent of size `parent`.
    pub fn place(&self, parent: f64, scale: f64, own: f64) -> f64 {
        let v = match self.of {
            Some(Of::Own) => (own * self.value).trunc(),
            Some(Of::Parent) => (parent * self.value).trunc(),
            None => scaled(self.value, scale),
        };
        let at = match self.align {
            Align::End => parent - v,
            Align::Center => (parent / 2.0).trunc() + v,
            Align::Start => v,
        };
        at + self.more.as_ref().map_or(0.0, |(sign, term)| sign * term.place(parent, scale, own))
    }

    pub fn size(&self, parent: f64, scale: f64) -> f64 {
        let v = if self.of == Some(Of::Parent) { (parent * self.value).trunc() } else { scaled(self.value, scale) };
        (if self.fill { parent - v } else { v }).max(0.0)
    }
}

/// A number of the file in whole pixels, cut towards zero. What a sum of floating numbers loses is given back first.
pub fn scaled(value: f64, scale: f64) -> f64 {
    let nudge = if value == 0.0 { 0.0 } else { value.signum() * 1e-9 };
    (value * scale + nudge).trunc()
}

/// What a panel is measured from instead of its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub sibling: String,
    /// The corner of this panel that is placed, and that of the sibling it is measured from (`vgui_controls/Panel.h`).
    pub own: f64,
    pub target: f64,
}

impl Pin {
    pub fn of(props: &Props) -> Option<Self> {
        let sibling = props.get("pin_to_sibling").filter(|name| !name.is_empty())?.to_owned();
        let corner = |key| props.num(key, 0.0);
        Some(Self { sibling, own: corner("pin_corner_to_sibling"), target: corner("pin_to_sibling_corner") })
    }
}

/// How far along each side a corner is. The four corners, then the middles of the sides, clockwise.
fn corner(id: f64) -> (f64, f64) {
    const CORNERS: [(f64, f64); 8] =
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)];
    let at = (0..CORNERS.len()).find(|at| *at as f64 == id);
    CORNERS[at.unwrap_or(0)]
}

/// Where a panel is in its parent.
pub fn place(props: &Props, parent: Rect, scale: f64, sibling: Option<Rect>) -> Rect {
    let read = |key| Dim::read(props.get(key));
    let (wide, tall, x, y) = (read("wide"), read("tall"), read("xpos"), read("ypos"));
    let (mut w, mut h) = (wide.size(parent.w, scale), tall.size(parent.h, scale));
    match (wide.of_other, tall.of_other) {
        (true, true) => (w, h) = (0.0, 0.0),
        (true, false) => w = (h * wide.value).trunc().max(0.0),
        (false, true) => h = (w * tall.value).trunc().max(0.0),
        _ => {}
    }
    if let (Some(pin), Some(to)) = (Pin::of(props), sibling) {
        let (target, own) = (corner(pin.target), corner(pin.own));
        return Rect {
            x: to.x + to.w * target.0 + scaled(x.value, scale) - w * own.0,
            y: to.y + to.h * target.1 + scaled(y.value, scale) - h * own.1,
            w,
            h,
        };
    }
    Rect { x: x.place(parent.w, scale, w), y: y.place(parent.h, scale, h), w, h }
}

// A drag, back into what the file says: the number changes, and what it is measured from stays.

fn whole(n: f64) -> String {
    show(round(n))
}

/// `raw` so that the panel is `by` further right, or down.
pub fn shift(raw: Option<&str>, by: f64) -> String {
    let dim = Dim::read(raw);
    // The rest of a chain stays.
    let text = trim(raw.unwrap_or_default());
    let tail = if dim.more.is_some() {
        let start = letters(text, "rc", "sp").2;
        let end = number_end(&text[start..]);
        if end > 0 { &text[start + end..] } else { "" }
    } else {
        ""
    };
    match dim.align {
        Align::End => ["r", &whole(dim.value - by), tail].concat(),
        Align::Center => ["c", &whole(dim.value + by), tail].concat(),
        Align::Start => [&whole(dim.value + by), tail].concat(),
    }
}

/// `raw` so that the panel is `by` larger.
pub fn grow(raw: Option<&str>, by: f64) -> String {
    let dim = Dim::read(raw);
    if dim.fill { ["f", &whole(dim.value - by)].concat() } else { whole((dim.value + by).max(0.0)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };

    fn at(pairs: &[(&str, &str)]) -> [f64; 4] {
        let r = place(&Props::from_pairs(pairs.iter().copied()), SCREEN, 2.25, None);
        [r.x, r.y, r.w, r.h]
    }

    #[test]
    fn numbers_and_what_they_are_measured_from() {
        assert_eq!(
            at(&[("xpos", "r120"), ("ypos", "c-50"), ("wide", "f20"), ("tall", "33")]),
            [1650.0, 428.0, 1875.0, 74.0]
        );
        assert_eq!(at(&[("xpos", "cs-0.5"), ("wide", "100"), ("tall", "o1.5")]), [848.0, 0.0, 225.0, 337.0]);
        assert_eq!(
            at(&[("xpos", "c-34+273"), ("ypos", "rs1-18"), ("wide", "p0.5"), ("tall", "10")]),
            [1498.0, 1018.0, 960.0, 22.0]
        );
        assert_eq!(scaled(-288.0, 2.25), -648.0);
    }

    #[test]
    fn a_pinned_panel() {
        let pinned = Props::from_pairs([
            ("pin_to_sibling", "A"),
            ("pin_corner_to_sibling", "1"),
            ("pin_to_sibling_corner", "6"),
            ("xpos", "4"),
            ("wide", "20"),
            ("tall", "10"),
        ]);
        let to = Rect { x: 100.0, y: 50.0, w: 40.0, h: 30.0 };
        assert_eq!(place(&pinned, SCREEN, 1.0, Some(to)), Rect { x: 104.0, y: 80.0, w: 20.0, h: 10.0 });
    }

    #[test]
    fn a_drag_keeps_what_a_number_is_measured_from() {
        let moved = ["r120", "c-40", "7", "c-34+273", ""].map(|raw| shift(Some(raw), 10.0));
        assert_eq!(moved, ["r110", "c-30", "17", "c-24+273", "10"]);
        assert_eq!([grow(Some("f20"), 5.0), grow(Some("3"), -9.0), grow(None, 2.4)], ["f15", "0", "2"]);
    }
}
