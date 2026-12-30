//! The lines of a page that can be changed: its own text, and what was read from its picture (`use-pdf.ts`).

use serde::{Deserialize, Serialize};

use super::{Edits, Family, Item, Page, Point, Replaces, Text, Value, inside, pt, corners_of, Rect};

/// A line of the page's own text, as the engine found it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextLine {
    pub name: String,
    pub family: Family,
    pub bold: bool,
    pub italic: bool,
    pub glyphs: Vec<u32>,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub angle: f64,
    pub size: f64,
    pub stretch: f64,
    pub width: f64,
    pub tracking: f64,
    pub word_gap: Option<f64>,
    pub color: String,
    pub rtl: bool,
    /// The words a scanner put behind its picture.
    pub hidden: bool,
    /// The next piece of the same line, when it follows close behind.
    pub next: Option<usize>,
}

/// In points of the page's frame: the middle of a read line, its size along and across it, and its turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReadBox {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub id: String,
    pub name: String,
    /// text, area, check, radio or choice.
    pub kind: String,
    pub rect: Rect,
    pub value: Value,
    /// What a radio button stands for.
    #[serde(default)]
    pub option: String,
    #[serde(default)]
    pub options: Vec<Choice>,
    #[serde(default)]
    pub max_length: Option<u32>,
}

/// What the file says of a page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub lines: Vec<TextLine>,
    /// One picture fills it, and it has no text to be seen.
    pub scan: bool,
    /// Its pictures take up enough of it to have words worth reading.
    pub pictures: bool,
    pub fields: Vec<Field>,
}

/// The box around a line of the page's own text.
pub fn corners_of_line(l: &TextLine) -> Vec<Point> {
    let (sin, cos) = l.angle.sin_cos();
    let at = |x: f64, y: f64| pt(l.x + x * cos - y * sin, l.y + x * sin + y * cos);
    let from = if l.rtl { -l.width } else { 0.0 };
    let (top, bottom) = (-0.85 * l.size, 0.25 * l.size);
    vec![at(from, top), at(from + l.width, top), at(from + l.width, bottom), at(from, bottom)]
}

pub fn corners_of_box(b: &ReadBox) -> Vec<Point> {
    let rect = Rect { x: b.x - b.width / 2.0, y: b.y - b.height / 2.0, width: b.width, height: b.height };
    corners_of(rect, b.angle)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub key: String,
    pub text: String,
    pub corners: Vec<Point>,
    /// Which of the page's own lines it is.
    pub own: Option<usize>,
    /// How its picture is found, for one that is a picture of text.
    pub found: Option<ReadBox>,
}

/// The box around a line of hidden text, for its picture to be looked at.
fn box_around(l: &TextLine) -> ReadBox {
    let c = corners_of_line(l);
    ReadBox {
        text: l.text.clone(),
        x: (c[0].x + c[2].x) / 2.0,
        y: (c[0].y + c[2].y) / 2.0,
        width: l.width * 1.02,
        height: l.size * 1.3,
        angle: l.angle,
    }
}

pub fn lines_for(facts: &Facts, read: &[ReadBox]) -> Vec<Line> {
    let own = facts.lines.iter().enumerate().map(|(i, l)| Line {
        key: format!("t{i}"),
        text: l.text.clone(),
        corners: corners_of_line(l),
        own: Some(i),
        found: l.hidden.then(|| box_around(l)),
    });
    let read = read.iter().enumerate().map(|(i, b)| Line {
        key: format!("r{i}"),
        text: b.text.clone(),
        corners: corners_of_box(b),
        own: None,
        found: Some(b.clone()),
    });
    own.chain(read).collect()
}

/// The pieces of the page's own line `at` that are made into texts together: it, and what follows close behind.
/// Those already taken (`page`) are left out.
pub fn chain(lines: &[TextLine], at: usize, page: &Page) -> Vec<usize> {
    let Some(first) = lines.get(at) else { return Vec::new() };
    let mut all = vec![at];
    let mut l = first;
    while let Some(next) = l.next.filter(|_| !first.rtl) {
        let Some(following) = lines.get(next).filter(|_| !all.contains(&next)) else { break };
        all.push(next);
        l = following;
    }
    all.retain(|i| {
        let key = format!("t{i}");
        !page.items.iter().any(|item| item.text().is_some_and(|t| t.line.as_deref() == Some(&key)))
    });
    all
}

/// The text item that stands in for the page's own line `at`. `own`: the file's font can draw it.
pub fn item_of_line(l: &TextLine, at: usize, id: String, own: bool) -> Text {
    Text {
        id,
        text: l.text.clone(),
        x: l.x,
        y: l.y,
        angle: l.angle,
        size: l.size,
        family: l.family,
        bold: l.bold,
        italic: l.italic,
        color: l.color.clone(),
        own: own.then(|| l.name.clone()),
        stretch: l.stretch,
        tracking: l.tracking,
        word_gap: l.word_gap,
        rtl: l.rtl,
        replaces: Some(Replaces { glyphs: l.glyphs.clone(), areas: Vec::new() }),
        line: Some(format!("t{at}")),
        tail: None,
    }
}

/// Whether any part of a read line's middle is in `area`.
pub fn touches(b: &ReadBox, area: &[Point]) -> bool {
    let (sin, cos) = b.angle.sin_cos();
    let steps = ((b.width / b.height.max(1.0)).ceil() * 2.0).max(2.0) as u32;
    (0..=steps).any(|i| {
        let d = (f64::from(i) / f64::from(steps) - 0.5) * b.width;
        inside(pt(b.x + d * cos, b.y + d * sin), area)
    })
}

/// The read lines of a page that are still all there under `items`: words are left out when any of the line was taken
/// off, since what is left cannot be told apart.
pub fn words_left(read: &[ReadBox], items: &[Item]) -> Vec<ReadBox> {
    let gone: Vec<Vec<Point>> = items
        .iter()
        .flat_map(|i| match i {
            Item::Text(t) => t.replaces.as_ref().map(|r| r.areas.clone()).unwrap_or_default(),
            Item::Erase(e) => {
                vec![corners_of(Rect { x: e.x, y: e.y, width: e.width, height: e.height }, e.angle)]
            }
            _ => Vec::new(),
        })
        .collect();
    read.iter().filter(|b| !gone.iter().any(|area| touches(b, area))).cloned().collect()
}

/// Whether text on an added box, with nothing replaced, is taken to be read from the right as it is typed.
pub fn typed(t: &Text, text: String) -> Text {
    let rtl = if t.replaces.is_some() { t.rtl } else { super::is_rtl(&text) };
    Text { text, rtl, ..t.clone() }
}

/// Text that gets longer moves what follows on its line.
pub fn put_item(edits: &mut Edits, page: &str, item: Item, width_of: &dyn Fn(&Text) -> f64) {
    let Some(p) = edits.page_mut(page) else { return };
    let before = p.item(item.id()).and_then(Item::text).cloned();
    p.put(item.clone());
    let (Some(before), Item::Text(t)) = (before, item) else { return };
    let Some(tail) = t.tail.as_ref().filter(|tail| !tail.is_empty()) else { return };
    if t.rtl || before.x != t.x || before.y != t.y {
        return;
    }
    let by = width_of(&t) - width_of(&before);
    if by.abs() <= 0.01 {
        return;
    }
    let (sin, cos) = t.angle.sin_cos();
    for id in tail {
        if let Some(Item::Text(other)) = p.items.iter_mut().find(|i| i.id() == id) {
            (other.x, other.y) = (other.x + by * cos, other.y + by * sin);
        }
    }
}

/// Takes `id` off a page. A line of the page is taken off it by standing in for it with nothing.
pub fn remove_item(edits: &mut Edits, page: &str, id: &str) {
    let Some(p) = edits.page_mut(page) else { return };
    match p.items.iter_mut().find(|i| i.id() == id) {
        Some(Item::Text(t)) if t.replaces.is_some() => t.text.clear(),
        _ => p.items.retain(|i| i.id() != id),
    }
}
