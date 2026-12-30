//! Edits made to many files at once (`lib/toolbox/metadata/batch.ts`): numbering a list into discs, sorting it, titles
//! from a pasted list, and text tools.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::fields::Layout;
use super::session::{Fields, to_int};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Numbering {
    /// The first number.
    pub start: u32,
    /// Start again at each disc; otherwise count on across them.
    pub restart: bool,
    /// Write how many there are, too.
    pub totals: bool,
}

pub const DEFAULT_NUMBERING: Numbering = Numbering { start: 1, restart: true, totals: true };

fn part_of(fields: &Fields, part: Option<&str>) -> u32 {
    part.and_then(|p| to_int(fields.get(p))).filter(|n| *n > 0).unwrap_or(1)
}

/// The number fields each file in `list` should have, by its place in the list. A value of `""` removes a field.
pub fn number_list(list: &[&Fields], by: &Layout, o: Numbering) -> Vec<Fields> {
    let parts: Vec<u32> = list.iter().map(|f| part_of(f, by.part)).collect();
    let discs = parts.iter().copied().max().unwrap_or(1).max(1);
    let several = discs > 1;
    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    let mut sizes: BTreeMap<u32, u32> = BTreeMap::new();
    for p in &parts {
        *sizes.entry(*p).or_default() += 1;
    }
    let Some(order) = by.order else { return vec![Fields::new(); list.len()] };
    let mut out = Vec::with_capacity(list.len());
    for (f, p) in list.iter().zip(&parts) {
        let count = counts.entry(if o.restart { *p } else { 0 }).or_default();
        let mut one = Fields::new();
        one.insert(order.to_owned(), (o.start + *count).to_string());
        *count += 1;
        if let Some(total) = by.total {
            let many = if o.restart { sizes[p] } else { list.len() as u32 };
            let value = if o.totals { (i64::from(o.start) - 1 + i64::from(many)).to_string() } else { String::new() };
            one.insert(total.to_owned(), value);
        }
        let has = |field: &str| f.get(field).is_some_and(|v| !v.is_empty());
        // One disc needs no number, unless the file already gives it one.
        if let Some(part) = by.part
            && (several || has(part))
        {
            one.insert(part.to_owned(), p.to_string());
            if let Some(total) = by.part_total {
                one.insert(total.to_owned(), if o.totals { discs.to_string() } else { String::new() });
            }
        } else if let Some(total) = by.part_total
            && has(total)
            && !several
        {
            one.insert(total.to_owned(), String::new());
        }
        out.push(one);
    }
    out
}

/// The disc of every file after the one at `index` starts a new disc: it and all after it move up one.
pub fn start_part(parts: &[u32], index: usize) -> Vec<u32> {
    parts.iter().enumerate().map(|(i, p)| if i >= index { p + 1 } else { *p }).collect()
}

/// The file at `index`, which starts a disc, joins the one before: it and all after it move back.
pub fn join_part(parts: &[u32], index: usize) -> Vec<u32> {
    let at = i64::from(parts.get(index).copied().unwrap_or(1));
    let before = index.checked_sub(1).and_then(|i| parts.get(i)).map_or(at, |p| i64::from(*p));
    let step = at - before;
    parts.iter().enumerate().map(|(i, p)| if i >= index { (i64::from(*p) - step).max(1) as u32 } else { *p }).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SortBy {
    Number,
    Name,
    Title,
}

/// A file as sorting sees it.
pub struct Item<'a> {
    pub name: &'a str,
    pub fields: Fields,
}

/// `collate` compares text the way people count (`Intl.Collator` in the browser).
pub fn compare_files(
    a: &Item,
    b: &Item,
    by: SortBy,
    layout: &Layout,
    collate: &dyn Fn(&str, &str) -> Ordering,
) -> Ordering {
    let name = || collate(a.name, b.name);
    let title = || {
        let of = |x: &Item| x.fields.get("title").cloned().unwrap_or_else(|| x.name.to_owned());
        collate(&of(a), &of(b)).then_with(name)
    };
    let Some(order) = layout.order else {
        return if by == SortBy::Title { title() } else { name() };
    };
    match by {
        SortBy::Name => name(),
        SortBy::Title => title(),
        SortBy::Number => {
            let number = |x: &Fields| {
                let text = x.get(order).map(|v| v.trim_start()).unwrap_or_default();
                let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
                text[..end].parse::<f64>().unwrap_or(f64::MAX)
            };
            part_of(&a.fields, layout.part)
                .cmp(&part_of(&b.fields, layout.part))
                .then_with(|| number(&a.fields).total_cmp(&number(&b.fields)))
                .then_with(name)
        }
    }
}

/// `text` after `^\(?\d{1,3}\s*[.)\]:–-]*\s+`, a leading number.
fn after_number(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('(').unwrap_or(text);
    let digits = rest.chars().take(3).take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = &rest[digits..];
    let spaced = rest.trim_start();
    let marked = spaced.trim_start_matches(['.', ')', ']', ':', '–', '-']);
    let end = marked.trim_start();
    let parted = end.len() < marked.len() || (marked.len() == spaced.len() && spaced.len() < rest.len());
    parted.then_some(end)
}

/// `text` before `[\s([]+\d{1,2}(?::\d\d){1,2}[\])]?$`, a trailing length.
fn before_length(text: &str) -> Option<&str> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut at = chars.len();
    let back = |at: usize, is: &dyn Fn(char) -> bool| at > 0 && is(chars[at - 1].1);
    let digit = |c: char| c.is_ascii_digit();
    if back(at, &|c| c == ']' || c == ')') {
        at -= 1;
    }
    let mut groups = 0;
    while groups < 2 && at >= 3 && back(at, &digit) && back(at - 1, &digit) && back(at - 2, &|c| c == ':') {
        at -= 3;
        groups += 1;
    }
    let lead = usize::from(back(at, &digit)) + usize::from(at > 1 && back(at, &digit) && back(at - 1, &digit));
    if groups == 0 || lead == 0 {
        return None;
    }
    at -= lead;
    let open = |c: char| c.is_whitespace() || c == '(' || c == '[';
    if !back(at, &open) {
        return None;
    }
    while back(at, &open) {
        at -= 1;
    }
    Some(&text[..chars.get(at).map_or(text.len(), |c| c.0)])
}

/// Titles from pasted lines, one per file. A leading number and a trailing length are dropped when every line has them,
/// so a list copied from a shop needs no cleaning, and "99 Problems" alone stays whole.
pub fn parse_titles(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let mut out = String::new();
            let mut tab = false;
            for c in line.chars() {
                if c == '\t' {
                    if !tab {
                        out.push(' ');
                    }
                    tab = true;
                } else {
                    tab = false;
                    out.push(c);
                }
            }
            out.trim().to_owned()
        })
        .filter(|line| !line.is_empty())
        .collect();
    for cut in [after_number, before_length] {
        if lines.len() > 1 && lines.iter().all(|l| cut(l).is_some_and(|left| !left.trim().is_empty())) {
            lines = lines.iter().map(|l| cut(l).unwrap_or(l).trim().to_owned()).collect();
        }
    }
    let quoted = |l: &str| l.chars().count() > 1 && l.starts_with(['"', '“']) && l.ends_with(['"', '”']);
    if lines.len() > 1 && lines.iter().all(|l| quoted(l)) {
        for l in &mut lines {
            let mut chars = l.chars();
            chars.next();
            chars.next_back();
            *l = chars.as_str().trim().to_owned();
        }
    }
    lines
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Case {
    Title,
    Sentence,
    Upper,
    Lower,
}

/// Words English titles leave small, unless they come first or last.
const SMALL: &[&str] = &[
    "a", "an", "and", "as", "at", "but", "by", "for", "from", "in", "nor", "of", "on", "or", "the", "to", "vs", "via",
    "with",
];

fn capital(word: &str) -> String {
    let mut done = false;
    let mut out = String::with_capacity(word.len());
    for c in word.chars() {
        if !done && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            done = true;
        } else {
            out.push(c);
        }
    }
    out
}

/// The text in runs: words and the spaces between them, in turn, beginning with a word (which may be empty).
fn runs(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut from, mut spaces) = (0, false);
    for (at, c) in text.char_indices() {
        if c.is_whitespace() != spaces {
            out.push(&text[from..at]);
            from = at;
            spaces = !spaces;
        }
    }
    out.push(&text[from..]);
    if spaces {
        out.push("");
    }
    out
}

pub fn change_case(text: &str, style: Case) -> String {
    let lower = text.to_lowercase();
    match style {
        Case::Upper => text.to_uppercase(),
        Case::Lower => lower,
        Case::Sentence => capital(&lower),
        Case::Title => {
            let words = runs(&lower);
            let last = words.len() - 1;
            words
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let after_stop = i >= 2 && words[i - 2].ends_with([':', '.', '-', '–', '(']);
                    if !i.is_multiple_of(2) || (i > 0 && i != last && SMALL.contains(w) && !after_stop) {
                        (*w).to_owned()
                    } else {
                        capital(w)
                    }
                })
                .collect()
        }
    }
}

/// `find` in `text`, replaced everywhere it occurs, as typed or without regard to case.
pub fn replace_text(text: &str, find: &str, replace: &str, match_case: bool) -> String {
    if find.is_empty() {
        return text.to_owned();
    }
    if match_case {
        return text.replace(find, replace);
    }
    let fold = |c: char| c.to_lowercase().next().unwrap_or(c);
    let wanted: Vec<char> = find.chars().map(fold).collect();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        if chars.len() - at >= wanted.len() && wanted.iter().zip(&chars[at..]).all(|(w, c)| *w == fold(*c)) {
            out.push_str(replace);
            at += wanted.len();
        } else {
            out.push(chars[at]);
            at += 1;
        }
    }
    out
}

/// Without spaces at the ends, doubled spaces, or underscores where the text has no spaces at all.
pub fn tidy_text(text: &str) -> String {
    let spaced = if text.trim().contains(' ') { text.to_owned() } else { text.replace('_', " ") };
    let mut single = String::new();
    let mut space = false;
    for c in spaced.chars() {
        if matches!(c, ' ' | '\t' | '\u{a0}') {
            if !space {
                single.push(' ');
            }
            space = true;
        } else {
            space = false;
            single.push(c);
        }
    }
    let lines: Vec<&str> = single.split('\n').collect();
    let last = lines.len() - 1;
    let lines: Vec<&str> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let l = if i > 0 { l.trim_start_matches(' ') } else { l };
            if i < last { l.trim_end_matches(' ') } else { l }
        })
        .collect();
    lines.join("\n").trim().to_owned()
}
