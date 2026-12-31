//! Find in book (`lib/library/find.ts`). Ranges are in UTF-16 units of the original text, as the DOM counts them.

use crate::calc::js_space;

/// One source character in a comparable form: decomposed, its combining marks removed, in lower case unless the case
/// matters. The browser's own `normalize` does the decomposing.
pub type Fold<'a> = &'a dyn Fn(char) -> String;

pub struct Normalised {
    pub text: Vec<char>,
    starts: Vec<usize>,
    ends: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range {
    pub start: usize,
    pub end: usize,
}

/// `[ \t]*\r?\n[ \t]*(?=\p{L})`: how many characters after a hyphen end its line.
fn line_break(rest: &[char]) -> Option<usize> {
    let blank =
        |from: usize| from + rest[from.min(rest.len())..].iter().take_while(|c| matches!(c, ' ' | '\t')).count();
    let mut at = blank(0);
    if rest.get(at) == Some(&'\r') {
        at += 1;
    }
    if rest.get(at) != Some(&'\n') {
        return None;
    }
    let at = blank(at + 1);
    rest.get(at).is_some_and(|c| c.is_alphabetic()).then_some(at)
}

pub fn normalise(text: &str, fold: Fold) -> Normalised {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Normalised { text: Vec::new(), starts: Vec::new(), ends: Vec::new() };
    let mut i = 0;
    let mut offset = 0;
    while i < chars.len() {
        let ch = chars[i];
        let end = offset + ch.len_utf16();
        if ch == '\u{ad}' {
            (i, offset) = (i + 1, end);
            continue;
        }
        if (ch == '-' || ch == '\u{2010}')
            && out.text.last().is_some_and(|c| c.is_alphabetic())
            && let Some(tail) = line_break(&chars[i + 1..])
        {
            offset = end + chars[i + 1..i + 1 + tail].iter().map(|c| c.len_utf16()).sum::<usize>();
            i += 1 + tail;
            continue;
        }
        for part in fold(ch).chars() {
            if js_space(part) {
                if out.text.last() == Some(&' ') {
                    if let Some(last) = out.ends.last_mut() {
                        *last = end;
                    }
                    continue;
                }
                out.text.push(' ');
            } else {
                out.text.push(part);
            }
            out.starts.push(offset);
            out.ends.push(end);
        }
        (i, offset) = (i + 1, end);
    }
    out
}

/// The query as it is compared: normalised and trimmed.
pub fn prepare(query: &str, fold: Fold) -> Vec<char> {
    let mut text = normalise(query, fold).text;
    while text.last() == Some(&' ') {
        text.pop();
    }
    let lead = text.iter().take_while(|c| **c == ' ').count();
    text.split_off(lead)
}

/// Matches that do not overlap, in order.
pub fn find(hay: &Normalised, query: &[char], whole_words: bool) -> Vec<Range> {
    let mut found = Vec::new();
    if query.is_empty() {
        return found;
    }
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let check_start = whole_words && word(query.first());
    let check_end = whole_words && word(query.last());
    let mut at = 0;
    while at + query.len() <= hay.text.len() {
        if hay.text[at..at + query.len()] != *query {
            at += 1;
            continue;
        }
        let stop = at + query.len();
        let bounded =
            !(check_start && at > 0 && word(hay.text.get(at - 1))) && !(check_end && word(hay.text.get(stop)));
        if bounded {
            found.push(Range { start: hay.starts[at], end: hay.ends[stop - 1] });
        }
        at = stop;
    }
    found
}

/// Fewer non-space characters than this on a unit means it has no text layer.
pub fn has_text(text: &str) -> bool {
    text.chars().filter(|c| !js_space(*c)).count() >= 3
}

pub struct Snippet {
    pub before: String,
    pub hit: String,
    pub after: String,
    pub cut_before: bool,
    pub cut_after: bool,
}

fn is_mark(c: char) -> bool {
    matches!(u32::from(c), 0x300..=0x36f | 0x591..=0x5c7 | 0x610..=0x61a | 0x64b..=0x65f | 0x670 | 0x6d6..=0x6ed
        | 0x900..=0x903 | 0x93a..=0x94f | 0xe31 | 0xe34..=0xe3a | 0xe47..=0xe4e | 0x1ab0..=0x1aff | 0x1dc0..=0x1dff
        | 0x20d0..=0x20ff | 0x3099..=0x309a | 0xfe20..=0xfe2f)
}

/// Hyphenation at line ends joined, and every run of space one space.
fn squash(chars: &[char]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '-' | '\u{2010}' | '\u{ad}')
            && out.chars().next_back().is_some_and(char::is_alphabetic)
            && let Some(tail) = line_break(&chars[i + 1..])
        {
            i += 1 + tail;
            continue;
        }
        if js_space(c) {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// About 40 characters of context each side of a match.
pub fn snippet(text: &str, range: Range) -> Snippet {
    const RADIUS: usize = 40;
    let chars: Vec<char> = text.chars().collect();
    let mut units = 0;
    let (mut start, mut end) = (chars.len(), chars.len());
    for (i, c) in chars.iter().enumerate() {
        if units >= range.start && start == chars.len() {
            start = i;
        }
        if units >= range.end {
            end = i;
            break;
        }
        units += c.len_utf16();
    }
    let start = start.min(end);
    let mut from = start.saturating_sub(RADIUS);
    while from > 0 && is_mark(chars[from]) {
        from -= 1;
    }
    let mut to = (end + RADIUS).min(chars.len());
    while to < chars.len() && is_mark(chars[to]) {
        to += 1;
    }
    let before = squash(&chars[from..start]);
    let after = squash(&chars[end..to]);
    Snippet {
        before: if from > 0 { before.trim_start().to_owned() } else { before },
        hit: squash(&chars[start..end]),
        after: if to < chars.len() { after.trim_end().to_owned() } else { after },
        cut_before: from > 0,
        cut_after: to < chars.len(),
    }
}

/// An offset in a unit's text as the text view lays it out: a run of blank lines is one character there.
pub fn paragraph_offset(text: &str, offset: usize) -> usize {
    let (mut removed, mut at, mut run_start, mut run) = (0, 0, 0, 0usize);
    for c in text.chars().chain([' ']) {
        if c == '\n' {
            if run == 0 {
                run_start = at;
                if run_start >= offset {
                    break;
                }
            }
            run += 1;
        } else {
            if run > 1 {
                removed += (run - 1).min(offset - run_start - 1);
            }
            run = 0;
        }
        at += c.len_utf16();
    }
    offset - removed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fold(c: char) -> String {
        match c {
            'é' => "e".into(),
            c => c.to_lowercase().collect(),
        }
    }

    #[test]
    fn a_phrase_that_wraps_still_matches() {
        let text = "An exam-\nple of a Café,  example.";
        let hay = normalise(text, &fold);
        let found = find(&hay, &prepare("  EXAMPLE ", &fold), true);
        assert_eq!(found, [Range { start: 3, end: 12 }, Range { start: 25, end: 32 }]);
        assert_eq!(find(&hay, &prepare("cafe", &fold), false), [Range { start: 18, end: 22 }]);
        assert!(find(&hay, &prepare("exam", &fold), true).is_empty());
        let cut = snippet(text, found[0]);
        assert_eq!((cut.hit.as_str(), cut.before.as_str(), cut.cut_after), ("example", "An ", false));
    }

    #[test]
    fn offsets_skip_blank_lines() {
        assert_eq!(paragraph_offset("ab\n\ncd", 4), 3);
        assert_eq!(paragraph_offset("ab\n\n\n\ncd\n\ne", 10), 6);
        assert_eq!(paragraph_offset("ab\ncd", 3), 3);
    }
}
