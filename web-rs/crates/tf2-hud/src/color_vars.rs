//! What the colours of a panel hang on. A key holds numbers, or the name of a colour of the scheme, which may be a name
//! for another (`TanDark`, `Tan`, `235 227 203 255`). So to change a colour can mean to change this panel's, or that of
//! everything with the same name. Here is which there are, who else it would change, and which would go in a circle.

use serde::Serialize;

use crate::js::{compare, trim};
use crate::kv::Doc;
use crate::props::Props;
use crate::scheme::{ColorKind, Rgba, Scheme};

/// In the order a person would look for them.
const FIRST: [&str; 13] = [
    "fgcolor",
    "fgcolor_override",
    "defaultfgcolor_override",
    "bgcolor_override",
    "defaultbgcolor_override",
    "drawcolor",
    "fillcolor",
    "armedfgcolor_override",
    "armedbgcolor_override",
    "depressedfgcolor_override",
    "depressedbgcolor_override",
    "selectedfgcolor_override",
    "selectedbgcolor_override",
];

/// Whether a key holds a colour. Its `_minmode` and `_lodef` kinds go along with it and are not counted.
pub fn is_color(key: &str) -> bool {
    let key = key.to_lowercase();
    let key = key.strip_suffix("_override").unwrap_or(&key);
    key.ends_with("color") || key.ends_with("colour")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Colors,
    /// `BaseSettings`.
    Base,
}

/// A name on the way to a colour, which can be changed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hop {
    pub name: String,
    #[serde(rename = "source")]
    pub section: Section,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SlotKind {
    /// Numbers.
    Literal,
    /// The name of a colour.
    Variable,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Slot {
    pub key: String,
    /// As it is written.
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rgba: Option<Rgba>,
    pub kind: SlotKind,
    /// The names it goes through, the panel's own first.
    pub hops: Vec<Hop>,
}

pub fn describe(scheme: &Scheme, key: &str, value: &str) -> Slot {
    let found = scheme.color_chain(Some(value));
    let mut slot = Slot {
        key: key.to_owned(),
        value: value.to_owned(),
        rgba: found.rgba,
        kind: SlotKind::Literal,
        hops: Vec::new(),
    };
    if found.kind == ColorKind::Literal {
        return slot;
    }
    let hop = |name: String| {
        let key = trim(&name).to_lowercase();
        if scheme.colors.has(&key) {
            let name = scheme.color_names.get(&key).cloned().unwrap_or(name);
            return Some(Hop { name, section: Section::Colors });
        }
        scheme.base.has(&key).then_some(Hop { name, section: Section::Base })
    };
    if found.kind != ColorKind::Unknown {
        slot.hops = found.chain.into_iter().filter_map(hop).collect();
    }
    slot.kind = if slot.hops.is_empty() { SlotKind::Unknown } else { SlotKind::Variable };
    slot
}

/// The colours a panel has, the most useful first.
pub fn slots(props: &Props, scheme: &Scheme) -> Vec<Slot> {
    let mut keys: Vec<_> = props.keys().into_iter().filter(|key| is_color(key)).collect();
    let rank = |key: &str| FIRST.iter().position(|first| *first == key).unwrap_or(FIRST.len());
    kit::js::sort_by(&mut keys, |a, b| rank(a).cmp(&rank(b)).then_with(|| compare(a, b, false)));
    keys.into_iter().map(|key| describe(scheme, key, props.get(key).unwrap_or_default())).collect()
}

/// The key to offer for a panel without a colour, by what kind of panel it is.
pub fn suggested(kind: &str) -> &'static str {
    match kind {
        "image" => "drawcolor",
        "panel" => "bgcolor_override",
        _ => "fgcolor",
    }
}

fn same(name: &str, small: &str) -> bool {
    trim(name).to_lowercase() == small
}

/// Whether the colour `name` would lead back to itself if it were `target`.
pub fn would_cycle(scheme: &Scheme, name: &str, target: &str) -> bool {
    let me = trim(name).to_lowercase();
    same(target, &me) || scheme.color_chain(Some(target)).chain.iter().any(|hop| same(hop, &me))
}

/// Who else changes with a colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Usage {
    /// Entries of the scheme: other names for it, and borders.
    pub scheme: usize,
    /// Keys of panels.
    pub panels: usize,
    /// The files those are in.
    pub files: usize,
}

pub fn usage<'a>(name: &str, scheme: Option<&str>, panels: impl IntoIterator<Item = &'a str>) -> Usage {
    let want = trim(name).to_lowercase();
    let count = |doc: &Doc, counts: &dyn Fn(&str) -> bool| {
        let mut n = 0;
        doc.top().walk(
            &mut |node, _| {
                n += usize::from(node.value().is_some_and(|value| same(value, &want)) && counts(node.key()));
                true
            },
            0,
        );
        n
    };
    let mut out = Usage::default();
    if let Some(doc) = scheme.map(Doc::read)
        && doc.roots().any(|root| root.key().eq_ignore_ascii_case("scheme"))
    {
        out.scheme = count(&doc, &|key| key.to_lowercase() != want);
    }
    for text in panels {
        let n = count(&Doc::read(text), &is_color);
        out.panels += n;
        out.files += usize::from(n > 0);
    }
    out
}
