//! The options: Source's own pages, and one each for a controller and for touch. A control stands for a variable of the
//! console, and goes through it ([`crate::cvars`]), so that the two never say different things. Its words are those of
//! the game's own dialog, where that file is there.

use kit::data::{List, Map, Text};
use kit::table;
use tf2_hud::cond::Env;
use tf2_hud::js::{number, show, trim};
use tf2_hud::kv::Node;
use tf2_hud::props::{Props, Reading};
use tf2_hud::scene::{Read, read_cached};

use super::advanced::{self, Item};
use crate::settings::Settings;
pub use crate::tables::{Choice, Control, ControlKind, Format, InFile, Tab, Words};
use crate::tables::{Entry, Options, TabName};
use crate::{Game, cvars};

pub static OPTIONS: Options = table!("options");

fn is_for(games: Option<List<Game>>, game: Game) -> bool {
    games.is_none_or(|games| games.contains(&game))
}

impl Choice {
    pub fn is_for(&self, game: Game) -> bool {
        is_for(self.games, game)
    }
}

/// The controls of a page, or those behind its "Advanced" button.
pub fn controls(game: Game, tab: Tab, advanced: bool) -> Vec<&'static Control> {
    let all = OPTIONS.controls.iter().filter(|control| control.tab == tab && control.advanced == advanced);
    let there = |control: &&Control| {
        is_for(control.games, game)
            && (control.kind == ControlKind::Unavailable || cvars::find(game, &control.cvar).is_some())
    };
    all.filter(there).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    On(bool),
    Number(f64),
    Word(String),
}

/// What a control does to its variable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knob<'a> {
    pub cvar: &'a str,
    pub kind: ControlKind,
    pub on: &'a str,
    pub off: &'a str,
    pub negate: bool,
    pub magnitude: bool,
}

impl Control {
    pub fn knob(&self) -> Knob<'static> {
        Knob {
            cvar: self.cvar.0,
            kind: self.kind,
            on: self.on.map_or("1", |on| on.0),
            off: self.off.map_or("0", |off| off.0),
            negate: self.negate,
            magnitude: self.magnitude,
        }
    }
    /// Its own range, or its variable's.
    pub fn range(&self, game: Game) -> (f64, f64) {
        let (min, max) = cvars::find(game, &self.cvar).and_then(|cvar| cvar.range).unwrap_or((0.0, 1.0));
        (self.min.unwrap_or(min), self.max.unwrap_or(max))
    }
}

/// `Number(text)`, 0 for nothing.
fn as_number(text: &str) -> f64 {
    number(text).unwrap_or(f64::NAN)
}

impl Knob<'_> {
    /// What it shows.
    pub fn read(&self, game: Game, s: &Settings) -> Value {
        let raw = || cvars::read(game, s, self.cvar).unwrap_or_default();
        match self.kind {
            ControlKind::Unavailable => Value::On(false),
            ControlKind::Toggle if self.negate => Value::On(as_number(&raw()) < 0.0),
            ControlKind::Toggle => Value::On(raw() == self.on),
            ControlKind::Slider => {
                let n = as_number(&raw());
                Value::Number(if self.magnitude { n.abs() } else { n })
            }
            ControlKind::Select => Value::Word(raw()),
        }
    }

    pub fn write(&self, game: Game, s: &mut Settings, value: &Value) {
        let had = as_number(&cvars::read(game, s, self.cvar).unwrap_or_default());
        let text = match (self.kind, value) {
            (ControlKind::Toggle, Value::On(on)) if self.negate => show(if *on { -had.abs() } else { had.abs() }),
            (ControlKind::Toggle, Value::On(on)) => if *on { self.on } else { self.off }.to_owned(),
            (ControlKind::Slider, Value::Number(n)) if n.is_finite() => {
                show(if self.magnitude { n.abs().copysign(if had < 0.0 { -1.0 } else { 1.0 }) } else { *n })
            }
            (ControlKind::Select, Value::Word(word)) => word.clone(),
            _ => return,
        };
        cvars::write(game, s, self.cvar, &text);
    }
}

/// An entry of the advanced options as a control.
#[derive(Clone, Debug, PartialEq)]
pub struct Advanced {
    pub item: Item,
    pub kind: ControlKind,
    pub step: Option<f64>,
    pub format: Option<Format>,
    /// Our own words for it, for when the game's language has none. None is the variable's name.
    pub words: Option<Words>,
}

impl PartialEq for Words {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// Our words for an advanced option, by its variable, or for a category by its token.
pub fn advanced_words(name: &str) -> Option<Words> {
    OPTIONS.labels.get(name).copied()
}

/// The variable must be the game's: [`cvars::find`].
pub fn advanced(game: Game, item: Item) -> Advanced {
    let kind = cvars::find(game, &item.cvar).map(|cvar| cvar.kind);
    let is_number = matches!(kind, Some(cvars::Kind::Float | cvars::Kind::Int));
    let is_slider = is_number || matches!(item.kind, advanced::Kind::Slider | advanced::Kind::Number);
    let whole = kind == Some(cvars::Kind::Int);
    let words = advanced_words(&item.cvar);
    let (kind, step, format) = if item.items.as_ref().is_some_and(|items| !items.is_empty()) {
        (ControlKind::Select, None, None)
    } else if is_slider {
        let step = if whole { 1.0 } else { 0.01 };
        (ControlKind::Slider, Some(step), Some(if whole { Format::Whole } else { Format::Fixed2 }))
    } else {
        (ControlKind::Toggle, None, None)
    };
    Advanced { item, kind, step, format, words }
}

impl Advanced {
    pub fn knob(&self) -> Knob<'_> {
        Knob { cvar: &self.item.cvar, kind: self.kind, on: "1", off: "0", negate: false, magnitude: false }
    }
}

/// The game's list of advanced options, or ours when it is not there.
pub fn advanced_items(text: Option<&str>) -> Vec<Item> {
    let read = text.map(advanced::read).unwrap_or_default();
    if !read.is_empty() {
        return read;
    }
    let own = OPTIONS.advanced.iter().filter_map(|entry| {
        Some(Item {
            cvar: entry.cvar.0.to_owned(),
            kind: advanced::Kind::read(&entry.kind)?,
            prompt: entry.prompt.0.to_owned(),
            tooltip: entry.tooltip.map(|tooltip| tooltip.0.to_owned()),
            min: entry.min,
            max: entry.max,
            items: None,
            usual: None,
        })
    });
    own.collect()
}

const DEEPEST: usize = 8;

/// A panel of a dialog's file, however deep.
fn block<'a>(top: Node<'a>, env: Env, name: &str, deep: usize) -> Option<Node<'a>> {
    top.live(env).filter(Node::is_block).find_map(|child| {
        if child.key().to_lowercase() == name.to_lowercase() {
            return Some(child);
        }
        if deep < DEEPEST { block(child, env, name, deep + 1) } else { None }
    })
}

/// The label and the tooltip that the game's own dialog has for a control, as they are written there: `#Token`s mostly.
pub fn file_words(read: Read, env: Env, of: &InFile) -> (Option<String>, Option<String>) {
    let Some(doc) = read(&of.file).map(read_cached) else { return (None, None) };
    let Some(top) = doc.block() else { return (None, None) };
    let Some(field) = block(top, env, &of.field, 0) else { return (None, None) };
    let props = |node| Props::of(node, Reading { env, minmode: false });
    let text = |props: &Props, key| props.get(key).filter(|text| !trim(text).is_empty()).map(str::to_owned);
    let own = props(field);
    let label = of.label_field.and_then(|name| block(top, env, &name, 0)).map(props);
    (text(label.as_ref().unwrap_or(&own), "labeltext"), text(&own, "tooltiptext"))
}
