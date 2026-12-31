//! File names from tags and tags from file names, with one pattern for both: `{track} {title}`
//! (`lib/toolbox/metadata/patterns.ts`). A pattern's own text must match the name; each field takes as little as it
//! can, and the last takes the rest.

use super::session::{Fields, to_int};
use crate::calc::tool::pictures::archive::safe_entry_name;

/// The fields a pattern may name.
pub const PATTERN_FIELDS: &[&str] = &[
    "title",
    "artist",
    "album",
    "albumArtist",
    "track",
    "disc",
    "date",
    "genre",
    "composer",
    "show",
    "season",
    "episode",
    "series",
    "seriesIndex",
    "volume",
    "publisher",
];

/// Fields that are whole numbers in a name, padded to two digits when one is made.
fn is_number(field: &str) -> bool {
    matches!(field, "track" | "disc" | "season" | "episode" | "seriesIndex" | "volume")
}

#[derive(Clone, PartialEq, Debug)]
pub enum Piece {
    Text(String),
    /// A field's name, or `skip`.
    Field(String),
}

/// The pattern in pieces, or None when it names something that is not a field.
pub fn parse(pattern: &str) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let mut rest = pattern;
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('{') {
            let end = inside.find(['{', '}'])?;
            let name = &inside[..end];
            if !inside[end..].starts_with('}') || !(name == "skip" || PATTERN_FIELDS.contains(&name)) {
                return None;
            }
            out.push(Piece::Field(name.to_owned()));
            rest = &inside[end + 1..];
        } else {
            let end = rest.find(['{', '}']).unwrap_or(rest.len());
            // A closing brace with no opening one.
            if end == 0 {
                return None;
            }
            out.push(Piece::Text(rest[..end].to_owned()));
            rest = &rest[end..];
        }
    }
    Some(out)
}

fn extension_at(name: &str) -> usize {
    match name.rfind('.') {
        Some(dot) => {
            let after = &name[dot + 1..];
            let n = after.chars().count();
            if (1..=8).contains(&n) && !after.contains(['/', '\\']) { dot } else { name.len() }
        }
        None => name.len(),
    }
}

pub fn extension(name: &str) -> &str {
    &name[extension_at(name)..]
}

/// What the pattern asks for next.
enum Step {
    Char(char),
    /// One or more spaces, as `\s+`.
    Space,
    Number,
    Date,
    Lazy,
    Greedy,
}

/// Matches `steps` against all of `text` but for spaces at the end, giving what each capture took.
fn matches(steps: &[Step], text: &[char], at: usize, took: &mut Vec<(usize, usize)>, budget: &mut u32) -> bool {
    // A name is short; a pattern made to backtrack for ever is stopped.
    *budget = budget.saturating_sub(1);
    if *budget == 0 {
        return false;
    }
    let Some(step) = steps.first() else { return text[at..].iter().all(|c| c.is_whitespace()) };
    let rest = &steps[1..];
    let digits = |from: usize| text[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    let capture = |ends: &mut dyn Iterator<Item = usize>, took: &mut Vec<(usize, usize)>, budget: &mut u32| {
        for end in ends {
            took.push((at, end));
            if matches(rest, text, end, took, budget) {
                return true;
            }
            took.pop();
        }
        false
    };
    match step {
        Step::Char(c) => {
            let same = text.get(at).is_some_and(|t| t.to_lowercase().eq(c.to_lowercase()));
            same && matches(rest, text, at + 1, took, budget)
        }
        Step::Space => {
            let n = text[at..].iter().take_while(|c| c.is_whitespace()).count();
            (1..=n).rev().any(|n| matches(rest, text, at + n, took, budget))
        }
        Step::Number => {
            let whole = digits(at);
            let mut ends = Vec::new();
            if whole > 0 && text.get(at + whole) == Some(&'.') {
                let part = digits(at + whole + 1);
                ends.extend((1..=part).rev().map(|n| at + whole + 1 + n));
            }
            ends.extend((1..=whole).rev().map(|n| at + n));
            capture(&mut ends.into_iter(), took, budget)
        }
        Step::Date => {
            if digits(at) < 4 {
                return false;
            }
            let group = |from: usize| text.get(from) == Some(&'-') && text.len() >= from + 3 && digits(from + 1) >= 2;
            let mut ends = vec![at + 4];
            if group(at + 4) {
                ends.insert(0, at + 7);
                if group(at + 7) {
                    ends.insert(0, at + 10);
                }
            }
            capture(&mut ends.into_iter(), took, budget)
        }
        Step::Lazy => capture(&mut (at + 1..=text.len()), took, budget),
        Step::Greedy => capture(&mut (at + 1..=text.len()).rev(), took, budget),
    }
}

/// The fields a file name holds by `pattern`, or None when the name does not fit it.
pub fn from_name(name: &str, pattern: &str) -> Option<Fields> {
    let pieces = parse(pattern)?;
    if !pieces.iter().any(|p| matches!(p, Piece::Field(_))) {
        return None;
    }
    let mut names = Vec::new();
    let mut steps = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(text) => {
                for c in text.chars() {
                    if !c.is_whitespace() {
                        steps.push(Step::Char(c));
                    } else if !matches!(steps.last(), Some(Step::Space)) {
                        steps.push(Step::Space);
                    }
                }
            }
            Piece::Field(field) => {
                names.push(field.as_str());
                steps.push(match field.as_str() {
                    f if is_number(f) => Step::Number,
                    "date" => Step::Date,
                    _ if i == pieces.len() - 1 => Step::Greedy,
                    _ => Step::Lazy,
                });
            }
        }
    }
    let stem = &name[..extension_at(name)];
    // Underscores stand for spaces in names made by older programs, unless the pattern uses them itself.
    let stem = if pattern.contains('_') || stem.contains(' ') { stem.to_owned() } else { stem.replace('_', " ") };
    let text: Vec<char> = stem.trim_start().chars().collect();
    let mut took = Vec::new();
    if !matches(&steps, &text, 0, &mut took, &mut 200_000) {
        return None;
    }
    let mut out = Fields::new();
    for (field, (from, to)) in names.into_iter().zip(took) {
        let value: String = text[from..to].iter().collect();
        let mut value = value.trim();
        if field == "skip" || value.is_empty() {
            continue;
        }
        if is_number(field) {
            while value.len() > 1 && value.starts_with('0') && value.as_bytes()[1].is_ascii_digit() {
                value = &value[1..];
            }
        }
        out.insert(field.to_owned(), value.to_owned());
    }
    Some(out)
}

/// The patterns tried on names the editor has not seen, most telling first.
const NAME_PATTERNS: &[&str] = &[
    "{disc}-{track} {title}",
    "{track} - {artist} - {title}",
    "{track}. {artist} - {title}",
    "{track} - {title}",
    "{track}. {title}",
    "{track} {title}",
    "{show} S{season}E{episode} {title}",
    "{show} - S{season}E{episode} - {title}",
    "{artist} - {title}",
    "{series} {seriesIndex} - {title}",
    "{title}",
];

/// The first known pattern every name fits.
pub fn guess(names: &[&str], allowed: impl Fn(&str) -> bool) -> String {
    let usable = |p: &&&str| {
        parse(p).is_some_and(|pieces| {
            pieces.iter().all(|x| match x {
                Piece::Field(f) => f == "skip" || allowed(f),
                Piece::Text(_) => true,
            })
        })
    };
    let fits = |p: &&&str| !names.is_empty() && names.iter().all(|n| from_name(n, p).is_some());
    NAME_PATTERNS.iter().filter(usable).find(fits).map_or("{title}", |p| p).to_owned()
}

const SEPARATORS: [char; 4] = ['-', '–', '.', '_'];
fn separator(c: char) -> bool {
    c.is_whitespace() || SEPARATORS.contains(&c)
}

fn split_folders(pieces: Vec<Piece>) -> Vec<Vec<Piece>> {
    let mut out = vec![Vec::new()];
    for p in pieces {
        match p {
            Piece::Text(text) => {
                for (i, part) in text.split('/').enumerate() {
                    if i > 0 {
                        out.push(Vec::new());
                    }
                    if !part.is_empty() {
                        out.last_mut().into_iter().for_each(|l: &mut Vec<Piece>| l.push(Piece::Text(part.to_owned())));
                    }
                }
            }
            field => out.last_mut().into_iter().for_each(|l| l.push(field.clone())),
        }
    }
    out
}

/// Without the empty brackets a missing value leaves.
fn without_empty_brackets(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let close = match chars[at] {
            '(' => Some(')'),
            '[' => Some(']'),
            _ => None,
        };
        if let Some(close) = close {
            let spaces = chars[at + 1..].iter().take_while(|c| c.is_whitespace()).count();
            if chars.get(at + 1 + spaces) == Some(&close) {
                at += spaces + 2;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// A file name from tags, keeping the original's extension. A `/` makes a folder. Text beside an empty field goes with
/// it, so a track without a number is "Title" and not " - Title". None when every field is empty.
pub fn to_name(original: &str, pattern: &str, fields: &Fields) -> Option<String> {
    let mut any = false;
    let folders: Vec<String> = split_folders(parse(pattern)?)
        .into_iter()
        .map(|parts| {
            let (mut out, mut pending, mut missing) = (String::new(), String::new(), false);
            for p in parts {
                let field = match p {
                    Piece::Text(text) => {
                        pending += if missing && out.is_empty() { text.trim_start_matches(separator) } else { &text };
                        continue;
                    }
                    Piece::Field(field) => field,
                };
                let found = if field == "skip" { None } else { fields.get(&field) };
                let mut value = found.map(|v| v.trim().to_owned()).unwrap_or_default();
                if !value.is_empty() && is_number(&field) && to_int(Some(&value)).is_some() {
                    let digits = value.chars().take_while(char::is_ascii_digit).count();
                    if digits == 1 {
                        value.insert(0, '0');
                    }
                }
                if field == "date" {
                    value = value.chars().take(4).collect();
                }
                if value.is_empty() {
                    // A separator before a missing value is dropped; an opening bracket keeps its place.
                    pending =
                        if out.is_empty() { pending.trim_end_matches(separator).to_owned() } else { String::new() };
                    missing = true;
                    continue;
                }
                any = true;
                out += &pending;
                out += &value.replace(['/', '\\'], "-");
                pending.clear();
            }
            if !pending.chars().all(separator) {
                out += &pending;
            }
            without_empty_brackets(&out).split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .filter(|f| !f.is_empty())
        .collect();
    if !any || folders.is_empty() {
        return None;
    }
    let last = folders.len() - 1;
    let path: Vec<String> = folders
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if i == last {
                safe_entry_name(&[part, extension(original)].concat())
            } else {
                safe_entry_name(part.trim_end_matches('.'))
            }
        })
        .collect();
    Some(path.join("/"))
}
