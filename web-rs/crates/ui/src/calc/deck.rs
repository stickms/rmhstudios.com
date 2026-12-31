//! A deck's cards without a browser: the rules a card is held to (`lib/study/card-types.ts`), the files a deck goes
//! out as (`lib/study/export.ts`) and the word diff of a suggested change (`lib/feed/word-diff.ts`).

use serde::{Deserialize, Serialize};

use super::review::{ClozeError, Segment, cloze, cloze_checked};

pub const SIDE_MAX: usize = 500;
pub const CLOZE_MAX: usize = 1000;
pub const DECK_MAX: usize = 2000;
pub const IMPORT_MAX: usize = 500;
pub const IMPORT_BYTES: usize = 1024 * 1024;

/// How long a text is to the browser and the server, which count UTF-16.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum CardError {
    FrontRequired,
    BackRequired,
    FrontTooLong,
    BackTooLong,
    ClozeTooLong,
    Cloze(ClozeError),
    NoMasks,
    TooManyMasks,
    MaskLabel,
    MaskOutside,
    MaskSmall,
}

/// A card ready to be sent: its sides trimmed, or why it cannot be.
pub fn validate(kind: &str, front: &str, back: &str) -> Result<(String, String), CardError> {
    let (front, back) = (front.trim(), back.trim());
    // A prompt and a note, both optional; its masks are checked beside it (`deck_masks::check`).
    if kind == "occlusion" {
        if units(front) > SIDE_MAX {
            return Err(CardError::FrontTooLong);
        }
        if units(back) > SIDE_MAX {
            return Err(CardError::BackTooLong);
        }
        return Ok((front.to_owned(), back.to_owned()));
    }
    if front.is_empty() {
        return Err(CardError::FrontRequired);
    }
    if kind == "cloze" {
        if units(front) > CLOZE_MAX {
            return Err(CardError::ClozeTooLong);
        }
        cloze_checked(front).map_err(CardError::Cloze)?;
        return Ok((front.to_owned(), String::new()));
    }
    if units(front) > SIDE_MAX {
        return Err(CardError::FrontTooLong);
    }
    if back.is_empty() {
        return Err(CardError::BackRequired);
    }
    if units(back) > SIDE_MAX {
        return Err(CardError::BackTooLong);
    }
    Ok((front.to_owned(), back.to_owned()))
}

/// The deletion numbers of a cloze text, in order.
pub fn indices(text: &str) -> Vec<u32> {
    let mut found: Vec<u32> = cloze(text)
        .unwrap_or_default()
        .iter()
        .filter_map(|s| match s {
            Segment::Deletion { index, .. } => Some(*index),
            Segment::Text(_) => None,
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

pub fn answers(text: &str, of: u32) -> Vec<String> {
    cloze(text)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| match s {
            Segment::Deletion { index, answer, .. } if index == of => Some(answer),
            _ => None,
        })
        .collect()
}

/// The text with every answer written out.
pub fn plain(text: &str) -> String {
    match cloze(text) {
        None => text.to_owned(),
        Some(segments) => segments
            .into_iter()
            .map(|s| match s {
                Segment::Text(text) => text,
                Segment::Deletion { answer, .. } => answer,
            })
            .collect(),
    }
}

/// What a card is called (`cardLabel`).
pub fn label(kind: &str, front: &str, masks: &[String]) -> String {
    match kind {
        "cloze" => plain(front),
        "occlusion" if front.trim().is_empty() => masks.join(", "),
        _ => front.to_owned(),
    }
}

/// The rows a card takes of the deck's room: itself and the cards generated from it.
pub fn rows(kind: &str, front: &str, masks: usize) -> usize {
    1 + match kind {
        "reversible" => 1,
        "cloze" => indices(front).len(),
        "occlusion" => masks,
        _ => 0,
    }
}

/// The next number a deletion can take.
fn next_index(text: &str) -> u64 {
    let mut max = 0;
    for piece in text.split("{{c").skip(1) {
        let digits: String = piece.chars().take_while(char::is_ascii_digit).collect();
        if piece[digits.len()..].starts_with("::") {
            max = max.max(digits.parse().unwrap_or(0));
        }
    }
    max + 1
}

/// The byte where the UTF-16 offset `at` falls.
fn byte_at(text: &str, at: usize) -> usize {
    let mut seen = 0;
    for (i, c) in text.char_indices() {
        if seen >= at {
            return i;
        }
        seen += c.len_utf16();
    }
    text.len()
}

fn deletions(text: &str) -> Vec<Segment> {
    cloze(text).unwrap_or_default().into_iter().filter(|s| matches!(s, Segment::Deletion { .. })).collect()
}

/// The selection made a deletion (`wrapDeletion`): the new text and the selection in it, counted as a textarea counts.
pub fn wrap(text: &str, start: usize, end: usize) -> Option<(String, usize, usize)> {
    let (from, to) = (byte_at(text, start.min(end)), byte_at(text, start.max(end)));
    if to <= from || text[from..to].trim().is_empty() {
        return None;
    }
    let index = next_index(text);
    let open = format!("{{{{c{index}::");
    let next = [&text[..from], &open, &text[from..to], "}}", &text[to..]].concat();
    if units(&next) > CLOZE_MAX {
        return None;
    }
    cloze_checked(&next).ok()?;
    // A selection that starts or ends inside a deletion would break it and still parse.
    let kept: Vec<Segment> = deletions(&next)
        .into_iter()
        .filter(|s| !matches!(s, Segment::Deletion { index: i, .. } if u64::from(*i) == index))
        .collect();
    if kept != deletions(text) {
        return None;
    }
    let sel = units(&text[..from]) + open.len();
    Some((next, sel, sel + units(&text[from..to])))
}

// ─── The files (`lib/study/export.ts`) ──────────────────────────────────

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Picture {
    pub url: String,
    #[serde(default)]
    pub alt: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Masks {
    pub mode: String,
    pub masks: Vec<serde_json::Value>,
}

impl Masks {
    pub fn labels(&self) -> Vec<String> {
        self.masks.iter().filter_map(|m| m["label"].as_str().map(str::to_owned)).collect()
    }
}

/// An authored card, as far as a file or a row's editor needs it.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub front: String,
    pub back: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_image: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_image: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occlusion: Option<Masks>,
}

fn quote(cell: &str) -> String {
    ["\"", &cell.replace('"', "\"\""), "\""].concat()
}

fn csv_cell(cell: &str) -> String {
    // A cell a spreadsheet would run is written as text.
    let safe = if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) { ["'", cell].concat() } else { cell.to_owned() };
    if safe.contains(['"', ',', '\r', '\n']) { quote(&safe) } else { safe }
}

fn tsv_cell(cell: &str) -> String {
    if cell.contains(['\t', '\r', '\n', '"']) { quote(cell) } else { cell.to_owned() }
}

fn kind_of(note: &Note) -> &str {
    if note.kind.is_empty() { "basic" } else { &note.kind }
}

fn typed(notes: &[Note]) -> bool {
    notes.iter().any(|n| kind_of(n) != "basic")
}

/// Picture-occlusion cards are masks over a picture: only the JSON file can carry them.
pub fn skipped(notes: &[Note]) -> usize {
    notes.iter().filter(|n| kind_of(n) == "occlusion").count()
}

fn lines(all: &[Note]) -> (impl Iterator<Item = &Note>, bool) {
    let with = all.iter().any(|n| kind_of(n) != "occlusion" && kind_of(n) != "basic");
    (all.iter().filter(|n| kind_of(n) != "occlusion"), with)
}

pub fn tsv(all: &[Note]) -> String {
    let (notes, with) = lines(all);
    notes
        .map(|n| {
            let kind = if with { ["\t", kind_of(n)].concat() } else { String::new() };
            [&tsv_cell(&n.front), "\t", &tsv_cell(&n.back), &kind, "\n"].concat()
        })
        .collect()
}

pub fn csv(all: &[Note]) -> String {
    let (notes, with) = lines(all);
    let mut out = if with { "front,back,type\r\n" } else { "front,back\r\n" }.to_owned();
    for n in notes {
        out += &[&csv_cell(&n.front), ",", &csv_cell(&n.back)].concat();
        if with {
            out += &[",", &csv_cell(kind_of(n))].concat();
        }
        out += "\r\n";
    }
    out
}

pub fn json(title: &str, description: &str, notes: &[Note]) -> String {
    #[derive(Serialize)]
    struct Row<'a> {
        front: &'a str,
        back: &'a str,
        #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
        kind: Option<&'a str>,
        #[serde(rename = "frontImage", skip_serializing_if = "Option::is_none")]
        front_image: Option<&'a Picture>,
        #[serde(rename = "backImage", skip_serializing_if = "Option::is_none")]
        back_image: Option<&'a Picture>,
        #[serde(skip_serializing_if = "Option::is_none")]
        occlusion: Option<&'a Masks>,
    }
    #[derive(Serialize)]
    struct File<'a> {
        title: &'a str,
        description: &'a str,
        cards: Vec<Row<'a>>,
    }
    let with = typed(notes);
    let cards = notes
        .iter()
        .map(|n| Row {
            front: &n.front,
            back: &n.back,
            kind: with.then(|| kind_of(n)),
            front_image: n.front_image.as_ref(),
            back_image: n.back_image.as_ref(),
            occlusion: n.occlusion.as_ref().filter(|_| kind_of(n) == "occlusion"),
        })
        .collect();
    serde_json::to_string_pretty(&File { title, description, cards }).unwrap_or_default()
}

/// A file name from the deck's title. Accents go with the letters the browser gives them already composed.
pub fn filename(title: &str, extension: &str) -> String {
    let words: Vec<String> =
        title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let base: String = words.join("-").chars().take(60).collect();
    let base = if base.is_empty() { "deck" } else { &base };
    [base, ".", extension].concat()
}

// ─── The word diff ──────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Op {
    Equal,
    Insert,
    Delete,
}

fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (i, c) in text.char_indices() {
        if space.is_some_and(|s| s != c.is_whitespace()) {
            out.push(&text[start..i]);
            start = i;
        }
        space = Some(c.is_whitespace());
    }
    if start < text.len() {
        out.push(&text[start..]);
    }
    out
}

pub fn diff(before: &str, after: &str) -> Vec<(Op, String)> {
    let (a, b) = (tokens(before), tokens(after));
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<(Op, String)> = Vec::new();
    let mut push = |op: Op, value: &str| {
        if value.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, run)) if *last == op => run.push_str(value),
            _ => out.push((op, value.to_owned())),
        }
    };
    push(Op::Equal, &a[..head].concat());
    let (n, m) = (mid_a.len(), mid_b.len());
    if n > 600 || m > 600 {
        push(Op::Delete, &mid_a.concat());
        push(Op::Insert, &mid_b.concat());
    } else {
        let width = m + 1;
        let mut table = vec![0u32; (n + 1) * width];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                table[i * width + j] = if mid_a[i] == mid_b[j] {
                    table[(i + 1) * width + j + 1] + 1
                } else {
                    table[(i + 1) * width + j].max(table[i * width + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if mid_a[i] == mid_b[j] {
                push(Op::Equal, mid_a[i]);
                (i, j) = (i + 1, j + 1);
            } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
                push(Op::Delete, mid_a[i]);
                i += 1;
            } else {
                push(Op::Insert, mid_b[j]);
                j += 1;
            }
        }
        mid_a[i..].iter().for_each(|t| push(Op::Delete, t));
        mid_b[j..].iter().for_each(|t| push(Op::Insert, t));
    }
    push(Op::Equal, &a[a.len() - tail..].concat());
    out
}

/// The words changed: the more of those added and those taken away.
pub fn changed(parts: &[(Op, String)]) -> usize {
    let count = |op: Op| parts.iter().filter(|p| p.0 == op).map(|p| p.1.split_whitespace().count()).sum::<usize>();
    count(Op::Insert).max(count(Op::Delete))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_held_to_the_sites_rules() {
        assert_eq!(validate("basic", " a ", ""), Err(CardError::BackRequired));
        assert_eq!(validate("basic", "", "b"), Err(CardError::FrontRequired));
        assert_eq!(validate("cloze", "no gap", ""), Err(CardError::Cloze(ClozeError::NoDeletions)));
        assert_eq!(validate("cloze", "{{c1::a", ""), Err(CardError::Cloze(ClozeError::Unterminated)));
        assert_eq!(validate("cloze", "{{c1::a}}", "kept out"), Ok(("{{c1::a}}".into(), String::new())));
        assert_eq!(validate("basic", &"é".repeat(501), "b"), Err(CardError::FrontTooLong));
        assert_eq!(rows("cloze", "{{c2::a}} {{c1::b}} {{c2::c}}", 0), 3);
    }

    #[test]
    fn a_selection_becomes_the_next_deletion() {
        assert_eq!(wrap("a bé c", 2, 4), Some(("a {{c1::bé}} c".into(), 8, 10)));
        assert_eq!(wrap("{{c1::a}} b", 10, 11).map(|w| w.0), Some("{{c1::a}} {{c2::b}}".into()));
        assert_eq!(wrap("{{c1::ab}} c", 7, 12), None);
        assert_eq!(wrap("a b", 1, 2), None);
    }

    #[test]
    fn files_read_as_the_sites() {
        let note = |front: &str, back: &str, kind: &str| Note {
            front: front.into(),
            back: back.into(),
            kind: kind.into(),
            ..Note::default()
        };
        assert_eq!(csv(&[note("=1", "a,b", "basic")]), "front,back\r\n'=1,\"a,b\"\r\n");
        assert_eq!(tsv(&[note("a", "b", "reversible")]), "a\tb\treversible\n");
        assert_eq!(filename("Les Verbes: 1!", "csv"), "les-verbes-1.csv");
        assert_eq!(filename("!!", "tsv"), "deck.tsv");
    }

    #[test]
    fn a_changed_word_is_marked() {
        let parts = diff("the cat sat", "the dog sat");
        assert_eq!(parts[1], (Op::Delete, "cat".into()));
        assert_eq!(parts[2], (Op::Insert, "dog".into()));
        assert_eq!(changed(&parts), 1);
    }
}
