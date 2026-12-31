//! The assistant's side that needs nobody else: what it is told, and what becomes of what it proposes.
//!
//! It never writes a file. It proposes to set a key or to take one out, in files it was shown, and [`apply`] does that
//! with the editor's own edits. A file that would be read worse after it stays as it was. What the player is told is
//! what did change, not what was said to.
//!
//! What it is told is made from the player's own files, so it is short, without control characters, and sent as data.

use kit::json::{Raw, read};
use serde::{Deserialize, Serialize};

use crate::color_vars;
use crate::js::{show, trim, units};
use crate::kv::{self, Doc};
use crate::props::Props;
use crate::scheme::Scheme;

pub const SCHEME_PATH: &str = "resource/clientscheme.res";

/// Lengths are in UTF-16 units, as the server counts them.
pub mod limits {
    pub const CONTEXT: usize = 1200;
    pub const MESSAGE: usize = 600;
    pub const HISTORY: usize = 6;
    pub const HISTORY_CHARS: usize = 600;
    /// Files that are shown at once.
    pub const FILES: usize = 4;
    pub const FILE_CHARS: usize = 14_000;
    /// Of all files together.
    pub const TOTAL_CHARS: usize = 48_000;
    pub const PATHS: usize = 400;
    pub const CHANGES: usize = 60;
    pub const VALUE_CHARS: usize = 200;
    pub const KEY_CHARS: usize = 80;
    pub const PATH_DEPTH: usize = 8;
}

/// The first `most` UTF-16 units, or one less where a character would be cut in two.
pub fn cut(text: &str, most: usize) -> &str {
    let mut left = most;
    let end = text.char_indices().find(|(_, c)| match left.checked_sub(c.len_utf16()) {
        Some(less) => {
            left = less;
            false
        }
        None => true,
    });
    end.map_or(text, |(at, _)| &text[..at])
}

fn is_control(c: char) -> bool {
    c.is_ascii_control()
}

/// On one line and no longer than `most`.
fn clean(text: &str, most: usize) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in text.chars() {
        let control = is_control(c);
        if !(control && gap) {
            out.push(if control { ' ' } else { c });
        }
        gap = control;
    }
    cut(trim(&out), most).to_owned()
}

/// What the assistant is told of where the player looks.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Context {
    /// For the player.
    pub label: String,
    /// For the assistant.
    pub notes: String,
    /// The files an answer needs, so that it need not ask for them.
    pub files: Vec<String>,
}

pub struct About<'a> {
    pub name: &'a str,
    pub control: &'a str,
    pub file: &'a str,
    pub key_path: &'a [String],
    pub props: &'a Props,
    /// The block it is one of: its name, and how many panels are in it.
    pub block: Option<(&'a str, usize)>,
}

pub fn panel_context(panel: &About, scheme: &Scheme) -> Context {
    let props = panel.props;
    let path: Vec<_> = panel.key_path.iter().map(|key| clean(key, 80)).collect();
    let mut notes = [
        &["Selected panel: ", &clean(panel.name, 80), " (", &clean(panel.control, 80), ") in "].concat(),
        &*clean(panel.file, 120),
        "\nKey path: ",
        &path.join(" / "),
    ]
    .concat();
    let layout = ["xpos", "ypos", "wide", "tall", "zpos"].into_iter();
    let layout = layout.filter_map(|key| Some([key, " ", &clean(props.get(key)?, 16)].concat()));
    let layout = layout.collect::<Vec<_>>().join(", ");
    if !layout.is_empty() {
        notes.extend(["\nLayout (640x480 units): ", &layout]);
    }
    if let Some(text) = props.get("labeltext").or_else(|| props.get("text")).filter(|text| !text.is_empty()) {
        notes.extend(["\nText: \"", &clean(text, 60), "\""]);
    }
    if let Some(font) = props.get("font").filter(|font| !font.is_empty()) {
        notes.extend(["\nFont: ", &clean(font, 40)]);
    }
    let slots = color_vars::slots(props, scheme);
    let colored = !slots.is_empty();
    for slot in slots.iter().take(6) {
        notes.extend(["\nColour ", &slot.key, " = "]);
        for hop in &slot.hops {
            notes.extend([&*hop.name, " → "]);
        }
        match slot.rgba {
            Some(c) => notes.push_str(&[c.r, c.g, c.b, c.a].map(show).join(" ")),
            None => notes.push_str("unresolved"),
        }
    }
    if let Some((name, count)) = panel.block {
        let others = show(count as f64 - 1.0);
        notes.extend(["\nPart of the block \"", &clean(name, 40), "\" with ", &others]);
        notes.push_str(" other panels that share its look.");
    }
    let mut files = vec![panel.file.to_owned()];
    // A colour with a name is changed in the scheme, for every panel that has it.
    if colored && panel.file != SCHEME_PATH {
        files.push(SCHEME_PATH.to_owned());
    }
    Context { label: clean(panel.name, 60), notes: cut(&notes, limits::CONTEXT).to_owned(), files }
}

pub fn problem_context(path: &str, code: &str, message: &str, line: Option<usize>) -> Context {
    let line = line.filter(|line| *line > 0).map(|line| [" (line ", &line.to_string(), ")"].concat());
    let notes = [
        "Problem found by the editor in ",
        &clean(path, 120),
        &line.unwrap_or_default(),
        ": ",
        &clean(message, 300),
        " [",
        &clean(code, 30),
        "]",
    ];
    let is_panel = path.to_ascii_lowercase().ends_with(".res");
    Context {
        label: clean(message, 60),
        notes: cut(&notes.concat(), limits::CONTEXT).to_owned(),
        files: if is_panel { vec![path.to_owned()] } else { Vec::new() },
    }
}

pub fn scheme_context(note: &str) -> Context {
    Context { label: "Scheme colours".into(), notes: clean(note, 300), files: vec![SCHEME_PATH.into()] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    Set,
    Remove,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Proposal {
    pub file: String,
    pub op: Change,
    /// The keys from the file down.
    pub path: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// What did change. None is no key.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Applied {
    pub file: String,
    pub op: Change,
    pub path: Vec<String>,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    UnknownFile,
    BadChange,
    /// The key begins a block.
    NotAValue,
    Missing,
    /// The file would be read worse than before.
    BrokeFile,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rejected {
    pub change: Proposal,
    pub reason: Refusal,
}

/// The files it may choose from: those of panels, the scheme and the layout.
pub fn offered<'a>(all: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let is_offered = |path: &&str| {
        let path = path.to_ascii_lowercase();
        let panel = path.strip_prefix("resource/ui/").and_then(|name| name.strip_suffix(".res"));
        panel.is_some_and(|name| !name.is_empty() && !name.contains('/'))
            || matches!(path.as_str(), SCHEME_PATH | "scripts/hudlayout.res")
    };
    all.into_iter().filter(is_offered).take(limits::PATHS).collect()
}

/// The files it chose, of those it was offered. `json` is its answer.
pub fn read_selection(json: &str, allowed: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let all = read::<Vec<Raw>>(json).unwrap_or_default();
    for path in all.iter().filter_map(|raw| read::<String>(&raw.0)) {
        if out.len() < limits::FILES && allowed(&path) && !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// The changes it proposes, and how many of them make no sense.
pub fn read_changes(json: &str) -> (Vec<Proposal>, usize) {
    #[derive(Deserialize)]
    struct Loose {
        file: String,
        op: Change,
        path: Vec<String>,
        value: Option<Raw>,
    }
    let fits = |raw: &Raw| {
        let Loose { file, op, path, value } = read(&raw.0)?;
        let value = match op {
            Change::Remove => None,
            Change::Set => Some(read::<String>(&value?.0)?),
        };
        let good = (1..=limits::PATH_DEPTH).contains(&path.len())
            && path.iter().all(|key| !key.is_empty() && units(key) <= limits::KEY_CHARS)
            && value.iter().all(|value| units(value) <= limits::VALUE_CHARS && !value.contains(is_control));
        good.then_some(Proposal { file, op, path, value })
    };
    let all = read::<Vec<Raw>>(json).unwrap_or_default();
    let all = &all[..all.len().min(limits::CHANGES)];
    let good: Vec<_> = all.iter().filter_map(fits).collect();
    let bad = all.len() - good.len();
    (good, bad)
}

fn errors(doc: &Doc) -> usize {
    doc.problems.iter().filter(|problem| !problem.warning).count()
}

/// What came of a list of changes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outcome {
    /// The new text of every file that changed.
    pub files: Vec<(String, String)>,
    pub applied: Vec<Applied>,
    pub rejected: Vec<Rejected>,
}

/// Makes the changes in the files that were shown. Trouble with one file is none of the others'.
pub fn apply<'a>(files: &dyn Fn(&str) -> Option<&'a str>, changes: &[Proposal]) -> Outcome {
    let mut out = Outcome::default();
    let mut by_file: Vec<(&str, &str, Vec<&Proposal>)> = Vec::new();
    for change in changes {
        if let Some((.., list)) = by_file.iter_mut().find(|(file, ..)| *file == change.file) {
            list.push(change);
        } else if let Some(text) = files(&change.file) {
            by_file.push((&change.file, text, vec![change]));
        } else {
            out.rejected.push(Rejected { change: change.clone(), reason: Refusal::UnknownFile });
        }
    }
    for (file, original, list) in by_file {
        let mut doc = Doc::read(original);
        let had = errors(&doc);
        let mut done: Vec<Applied> = Vec::new();
        for change in list {
            let node = doc.at(&change.path);
            let before = node.and_then(|node| node.value()).map(str::to_owned);
            let edit = match (&change.value, change.op) {
                (Some(_), Change::Set) if node.is_some() && before.is_none() => Err(Refusal::NotAValue),
                (Some(value), Change::Set) => match kv::set(&doc.text, &change.path, value, None) {
                    same if same == doc.text && before.as_ref() == Some(value) => continue,
                    same if same == doc.text => Err(Refusal::BadChange),
                    text => Ok(text),
                },
                (None, Change::Set) => Err(Refusal::BadChange),
                (_, Change::Remove) if node.is_none() => Err(Refusal::Missing),
                (_, Change::Remove) => Ok(kv::remove(&doc.text, &change.path, None)),
            };
            match edit {
                Err(reason) => out.rejected.push(Rejected { change: change.clone(), reason }),
                Ok(text) => {
                    doc = Doc::read(text);
                    let (op, path) = (change.op, change.path.clone());
                    let after = change.value.clone().filter(|_| op == Change::Set);
                    done.push(Applied { file: file.to_owned(), op, path, before, after });
                }
            }
        }
        if doc.text == original {
            continue;
        }
        if errors(&doc) > had {
            out.rejected.extend(done.into_iter().map(|done| Rejected {
                change: Proposal { file: done.file, op: done.op, path: done.path, value: done.after },
                reason: Refusal::BrokeFile,
            }));
            continue;
        }
        out.files.push((file.to_owned(), doc.text));
        out.applied.extend(done);
    }
    out
}

/// What it is shown of a file. The scheme is mostly fonts and borders, so of that only the colours are.
pub fn excerpt(path: &str, text: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or_default();
    if name.eq_ignore_ascii_case("clientscheme.res") {
        let doc = Doc::read(text);
        let mut out = String::from("// excerpt: the scheme's Colors and BaseSettings");
        let empty = out.len();
        for name in ["Colors", "BaseSettings"] {
            if let Some((start, end)) = doc.at(&["Scheme", name]).and_then(|node| node.braces()) {
                out.extend(["\n", name, "\n", &text[start..end]]);
            }
        }
        if out.len() > empty {
            return cut(&out, limits::FILE_CHARS).to_owned();
        }
    }
    match cut(text, limits::FILE_CHARS) {
        all if all.len() == text.len() => text.to_owned(),
        start => [start, "\n// … (file continues)"].concat(),
    }
}
