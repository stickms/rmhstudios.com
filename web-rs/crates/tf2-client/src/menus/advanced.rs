//! TF2's Advanced Options: the game's list of them (`cfg/user_default.scr`, which `CTFAdvancedOptionsDialog` reads).
//!
//! ```text
//! "cl_autoreload" { "#TF_autoreload" "#Tooltip_autoreload" { BOOL } { "0" } }
//! "tf_dingaling_volume" { "#TF_Dingaling_Volume" "#Tooltip" { SLIDER 0 1 } { "0.75" } }
//! ```

use serde::Serialize;
use tf2_hud::js::{is_space, number};

pub const FILE: &str = "cfg/user_default.scr";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bool,
    Number,
    String,
    List,
    Slider,
    Button,
    /// The head of those after it.
    Category,
}

impl Kind {
    pub(super) fn read(word: &str) -> Option<Self> {
        Some(match word.to_lowercase().as_str() {
            "bool" => Self::Bool,
            "number" => Self::Number,
            "string" => Self::String,
            "list" => Self::List,
            "slider" => Self::Slider,
            "button" => Self::Button,
            "category" => Self::Category,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub cvar: String,
    #[serde(rename = "type")]
    pub kind: Kind,
    /// A `#Token`, or words.
    pub prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Of a list: each label, and its value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Vec<(String, String)>>,
    #[serde(rename = "default", skip_serializing_if = "Option::is_none")]
    pub usual: Option<String>,
}

const MOST_TOKENS: usize = 50_000;
const MOST_ITEMS: usize = 1000;

/// Texts in quotes, braces and words, without the comments.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next().filter(|_| out.len() < MOST_TOKENS) {
        if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else if c == '{' || c == '}' {
            out.push(&rest[..1]);
            rest = &rest[1..];
        } else if let Some(inside) = rest.strip_prefix('"') {
            let (token, after) = inside.split_once('"').unwrap_or((inside, ""));
            out.push(token);
            rest = after;
        } else if is_space(c) {
            rest = &rest[c.len_utf8()..];
        } else {
            let end = rest.find(|c: char| is_space(c) || matches!(c, '{' | '}' | '"')).unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
    }
    out
}

fn item(cvar: &str, body: &[&str]) -> Option<Item> {
    let at = |from: usize, token: &str| body.get(from..)?.iter().position(|had| *had == token).map(|at| at + from);
    let open = at(0, "{")?;
    let close = at(open, "}")?;
    let (words, spec) = (&body[..open], &body[open + 1..close]);
    let kind = Kind::read(spec.first()?)?;
    let prompt = words.first().filter(|prompt| !prompt.is_empty())?;
    let text = |word: &&str| (*word).to_owned();
    let bound = |at: usize| spec.get(at).and_then(|word| number(word)).filter(|n| n.is_finite());
    // From -1 to -1 is no range.
    let range = bound(1).zip(bound(2)).filter(|range| *range != (-1.0, -1.0));
    let range = range.filter(|_| matches!(kind, Kind::Slider | Kind::Number));
    let usual = at(close, "{").and_then(|open| body.get(open + 1)).filter(|usual| **usual != "}");
    Some(Item {
        cvar: cvar.to_owned(),
        kind,
        prompt: text(prompt),
        tooltip: words.get(1).filter(|tooltip| !tooltip.is_empty()).map(text),
        min: range.map(|(min, _)| min),
        max: range.map(|(_, max)| max),
        items: (kind == Kind::List)
            .then(|| spec[1..].as_chunks().0.iter().map(|[value, name]| (text(value), text(name))).collect()),
        usual: usual.map(text),
    })
}

/// The entries in their order. One that makes no sense is passed over.
pub fn read(text: &str) -> Vec<Item> {
    let tokens = tokens(text);
    let mut out = Vec::new();
    let Some(start) = tokens.iter().position(|token| token.to_uppercase() == "DESCRIPTION") else { return out };
    let mut at = tokens[start..].iter().position(|token| *token == "{").map_or(tokens.len(), |open| start + open + 1);
    while out.len() < MOST_ITEMS && at < tokens.len() && tokens[at] != "}" {
        let cvar = tokens[at];
        if tokens.get(at + 1) != Some(&"{") {
            at += 1;
            continue;
        }
        // To the brace that ends it.
        let (from, mut deep) = (at + 2, 0);
        let end = tokens[at + 1..].iter().position(|token| {
            deep += i32::from(*token == "{") - i32::from(*token == "}");
            deep == 0
        });
        at = end.map_or(tokens.len(), |end| at + end + 2);
        out.extend(item(cvar, tokens.get(from..at - 1).unwrap_or_default()));
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Group {
    /// None for what comes before any category.
    pub title: Option<String>,
    pub items: Vec<Item>,
}

/// What of it is shown: options whose variable the game `has`, under their categories. A button would open a dialog of
/// Steam's.
pub fn groups(items: Vec<Item>, has: impl Fn(&str) -> bool) -> Vec<Group> {
    let mut out = vec![Group::default()];
    for item in items {
        match item.kind {
            Kind::Category => out.push(Group { title: Some(item.prompt), items: Vec::new() }),
            Kind::Button | Kind::String => {}
            _ if !has(&item.cvar) => {}
            _ => {
                if let Some(group) = out.last_mut() {
                    group.items.push(item);
                }
            }
        }
    }
    out.retain(|group| !group.items.is_empty());
    out
}
