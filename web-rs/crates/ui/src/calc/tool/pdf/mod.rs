//! The PDF editor's own logic: what has been done to a document (its pages, what was put on each, what was filled in),
//! undo and redo, where things are on a page, and the lines of a page that can be changed. The same model as
//! `lib/toolbox/pdf/edits.ts` and `place.ts`, and written to JSON in the shape the engine behind the `pdf` widget reads.
//! Reading, drawing and writing files stay with pdf.js and pdf-lib.

mod lines;
mod place;
#[cfg(test)]
mod tests;

pub use lines::*;
pub use place::*;

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl Family {
    pub fn id(self) -> &'static str {
        match self {
            Family::Sans => "sans",
            Family::Serif => "serif",
            Family::Mono => "mono",
        }
    }

    pub fn of(id: &str) -> Option<Self> {
        match id {
            "sans" => Some(Family::Sans),
            "serif" => Some(Family::Serif),
            "mono" => Some(Family::Mono),
            _ => None,
        }
    }
}

/// What a text stands in for: letters of the page by number, or a part of a picture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Replaces {
    pub glyphs: Vec<u32>,
    pub areas: Vec<Vec<Point>>,
}

/// Places are in points from the top left of the page as the file has it, before it is turned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    #[serde(default)]
    pub id: String,
    pub text: String,
    /// Where its first line starts, on the baseline; for text read from the right, its right end.
    pub x: f64,
    pub y: f64,
    /// Clockwise.
    pub angle: f64,
    pub size: f64,
    pub family: Family,
    pub bold: bool,
    pub italic: bool,
    pub color: String,
    /// A font of the file's own, by name. None once another is chosen.
    pub own: Option<String>,
    pub stretch: f64,
    pub tracking: f64,
    /// The space between words in ems, or None for the font's.
    pub word_gap: Option<f64>,
    pub rtl: bool,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub replaces: Option<Replaces>,
    /// The line of the page it stands in for, by its key.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub line: Option<String>,
    /// The pieces after it on its line, which move when it gets longer.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tail: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: f64,
    /// Key of its bytes in the session.
    pub source: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Pen,
    Marker,
    Line,
    Box,
}

impl Shape {
    pub fn of(id: &str) -> Self {
        match id {
            "marker" => Shape::Marker,
            "line" => Shape::Line,
            "box" => Shape::Box,
            _ => Shape::Pen,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ink {
    pub id: String,
    pub shape: Shape,
    pub strokes: Vec<Vec<Point>>,
    pub color: String,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Erase {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: f64,
    /// Black out, or leave the paper.
    pub black: bool,
    /// The page's colour there.
    pub paper: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Item {
    Text(Text),
    Picture(Picture),
    Ink(Ink),
    Erase(Erase),
}

impl Item {
    pub fn id(&self) -> &str {
        match self {
            Item::Text(i) => &i.id,
            Item::Picture(i) => &i.id,
            Item::Ink(i) => &i.id,
            Item::Erase(i) => &i.id,
        }
    }

    pub fn text(&self) -> Option<&Text> {
        match self {
            Item::Text(t) => Some(t),
            _ => None,
        }
    }

    /// Whether the page is drawn again without what this takes off it.
    pub fn takes_off(&self) -> bool {
        matches!(self, Item::Erase(_)) || self.text().is_some_and(|t| t.replaces.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    /// The file it came from, and its index there.
    pub source: String,
    pub index: usize,
    /// Added to the turn the file gives it.
    pub turn: u16,
    pub items: Vec<Item>,
}

impl Page {
    pub fn new(id: String, source: String, index: usize) -> Self {
        Page { id, source, index, turn: 0, items: Vec::new() }
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id() == id)
    }

    /// `item` on it, in the place of the one with its id if there is one.
    pub fn put(&mut self, item: Item) {
        match self.items.iter().position(|i| i.id() == item.id()) {
            Some(at) => self.items[at] = item,
            None => self.items.push(item),
        }
    }

    pub fn read_key(&self) -> String {
        format!("{}:{}", self.source, self.index)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Text(String),
    Many(Vec<String>),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Edits {
    pub pages: Vec<Page>,
    /// Form fields of the first file, by name.
    pub fields: BTreeMap<String, Value>,
}

impl Edits {
    pub fn page(&self, id: &str) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    pub fn page_mut(&mut self, id: &str) -> Option<&mut Page> {
        self.pages.iter_mut().find(|p| p.id == id)
    }

    /// Puts the page at `from` at `to`, clamped to the list.
    pub fn move_page(&mut self, id: &str, to: isize) {
        let Some(from) = self.pages.iter().position(|p| p.id == id) else { return };
        let to = to.clamp(0, self.pages.len() as isize - 1) as usize;
        let page = self.pages.remove(from);
        self.pages.insert(to, page);
    }
}

pub fn turned(turn: u16, by: i32) -> u16 {
    (i32::from(turn) + by).rem_euclid(360) as u16
}

const MOST_STEPS: usize = 200;

/// Undo and redo, by whole states.
#[derive(Debug, Default)]
pub struct History {
    past: Vec<Rc<Edits>>,
    pub now: Rc<Edits>,
    next: Vec<Rc<Edits>>,
    /// Changes in a row with one key are one step.
    key: Option<String>,
}

impl History {
    pub fn begin(now: Edits) -> Self {
        History { now: Rc::new(now), ..History::default() }
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.next.is_empty()
    }

    /// Changes the document. False when nothing changed.
    pub fn change(&mut self, key: Option<&str>, to: impl FnOnce(&mut Edits)) -> bool {
        let mut now = (*self.now).clone();
        to(&mut now);
        if now == *self.now {
            return false;
        }
        let before = std::mem::replace(&mut self.now, Rc::new(now));
        if key.is_none() || key != self.key.as_deref() {
            self.past.push(before);
            if self.past.len() > MOST_STEPS {
                self.past.remove(0);
            }
        }
        self.next.clear();
        self.key = key.map(str::to_owned);
        true
    }

    /// Changes the state without a step to undo: what was only made ready to be changed.
    pub fn amend(&mut self, to: impl FnOnce(&mut Edits)) {
        to(Rc::make_mut(&mut self.now));
    }

    /// Ends a run of changes, so the next is its own step.
    pub fn settle(&mut self) {
        self.key = None;
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.past.pop() {
            let now = std::mem::replace(&mut self.now, before);
            self.next.push(now);
        }
        self.key = None;
    }

    pub fn redo(&mut self) {
        if let Some(after) = self.next.pop() {
            let now = std::mem::replace(&mut self.now, after);
            self.past.push(now);
        }
        self.key = None;
    }
}

/// `safeFileName` of `lib/shared/download.ts`.
pub fn safe_file_name(name: &str, fallback: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| *c > '\u{1f}' && *c != '\u{7f}')
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let spaced = kept.split(char::is_whitespace).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let cut: String = spaced.trim_start_matches('.').trim_end_matches(['.', ' ']).chars().take(80).collect();
    if cut.is_empty() { fallback.to_owned() } else { cut }
}

/// The name the changed copy of the file `name` is saved as.
pub fn edited_name(name: &str) -> String {
    let stem = match name.rsplit_once('.') {
        Some((stem, ext)) if !ext.is_empty() => stem,
        _ => name,
    };
    format!("{}.pdf", safe_file_name(&format!("{stem}-edited"), "edited"))
}

const RTL: [(char, char); 3] = [('\u{590}', '\u{8ff}'), ('\u{fb1d}', '\u{fdff}'), ('\u{fe70}', '\u{feff}')];

/// Whether most of the letters are read from the right (`direction.ts`).
pub fn is_rtl(text: &str) -> bool {
    let rtl = text.chars().filter(|c| RTL.iter().any(|(a, b)| (a..=b).contains(&c))).count();
    rtl * 2 > text.chars().filter(|c| c.is_alphabetic()).count()
}
