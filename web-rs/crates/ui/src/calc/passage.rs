//! A passage of an article as a link names it (`lib/library/passage-link.ts`), and the article as it is read aloud
//! (`lib/audio/read-aloud.ts`). Offsets are UTF-16, as the reader that resolves them counts.

/// The longest `?p=` a page accepts.
const CODE_MAX: usize = 900;
const EXACT_MAX: usize = 300;
const CONTEXT_MAX: usize = 32;
/// The composer keeps this many characters in all.
const DRAFT_MAX: usize = 500;
const TITLE_MAX: usize = 60;
const QUOTE_MIN: usize = 40;
/// Chrome stops synthesising after about fifteen seconds of one utterance.
const CHUNK_MAX: usize = 180;

/// A selection in an article's text, its ends trimmed of space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Selected {
    pub start: usize,
    pub end: usize,
}

pub fn trimmed(text: &[u16], start: usize, end: usize) -> Option<Selected> {
    let space = |unit: u16| char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace);
    let (mut start, mut end) = (start.min(text.len()), end.min(text.len()));
    while start < end && space(text[start]) {
        start += 1;
    }
    while end > start && space(text[end - 1]) {
        end -= 1;
    }
    (end > start).then_some(Selected { start, end })
}

/// `s` cut to at most `max` UTF-16 units from its start, or its end, without half a character.
fn clip(s: &[u16], max: usize, from_end: bool) -> String {
    let mut part = if s.len() <= max {
        s
    } else if from_end {
        &s[s.len() - max..]
    } else {
        &s[..max]
    };
    if s.len() > max {
        match from_end {
            false if part.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) => part = &part[..part.len() - 1],
            true if part.first().is_some_and(|u| (0xdc00..0xe000).contains(u)) => part = &part[1..],
            _ => {}
        }
    }
    String::from_utf16_lossy(part)
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

/// The `v1.` code of the selection, its quote and context shortened until it fits.
fn encode(text: &[u16], at: Selected, mut exact_max: usize, mut context: usize) -> Option<String> {
    let exact = &text[at.start..at.end];
    let prefix = &text[at.start.saturating_sub(CONTEXT_MAX)..at.start];
    let suffix = &text[at.end..(at.end + CONTEXT_MAX).min(text.len())];
    for _ in 0..40 {
        let parts = serde_json::json!([
            "",
            at.start,
            at.end,
            clip(exact, exact_max, false),
            clip(prefix, context, true),
            clip(suffix, context, false),
        ]);
        let code = ["v1.", &base64url(parts.to_string().as_bytes())].concat();
        if code.len() <= CODE_MAX {
            return Some(code);
        }
        if context > 0 {
            context = context.saturating_sub(8);
        } else {
            exact_max = exact_max * 85 / 100;
        }
        if exact_max < 1 {
            return None;
        }
    }
    None
}

/// "Copy link to passage": this page with `?p=`.
pub fn link(page: &str, text: &[u16], at: Selected) -> Option<String> {
    Some([page, "?p=", &encode(text, at, EXACT_MAX, CONTEXT_MAX)?].concat())
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// "Post this passage": the words and the link for `/share`, the quote cut so that both fit the draft. `quoted` is the
/// translated "“quote” — title".
pub fn share(
    page: &str,
    title: &str,
    text: &[u16],
    at: Selected,
    quoted: impl Fn(&str, &str) -> String,
) -> Option<(String, String)> {
    let title = units(&flat(title));
    let title = if title.len() > TITLE_MAX {
        [clip(&title, TITLE_MAX - 1, false), "…".to_owned()].concat()
    } else {
        String::from_utf16_lossy(&title)
    };
    let quote = units(&flat(&String::from_utf16_lossy(&text[at.start..at.end])));
    for (exact, context) in [(120, 16), (60, 8), (40, 0)] {
        let url = [page, "?p=", &encode(text, at, exact, context)?].concat();
        let room = DRAFT_MAX.checked_sub(url.len() + units(&quoted("", &title)).len() + 2)?;
        if room < QUOTE_MIN.min(quote.len()) {
            continue;
        }
        let shown = if quote.len() > room {
            [clip(&quote, room.saturating_sub(1).max(1), false).trim_end(), "…"].concat()
        } else {
            String::from_utf16_lossy(&quote)
        };
        return Some((quoted(&shown, &title), url));
    }
    None
}

/// What one utterance says, and which block of the article it is from.
#[derive(Debug, PartialEq)]
pub struct Chunk {
    pub block: usize,
    pub text: String,
}

/// A block's text as it is spoken: footnote marks dropped, space closed up.
pub fn spoken(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(open) = rest.find('[') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let mark = after.find(']').filter(|end| {
            let inner = &after[1..*end];
            match inner.strip_prefix('^') {
                Some(label) => {
                    !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                }
                None => (1..=3).contains(&inner.len()) && inner.bytes().all(|b| b.is_ascii_digit()),
            }
        });
        match mark {
            Some(end) => rest = &after[end + 1..],
            None => {
                out.push('[');
                rest = &after[1..];
            }
        }
    }
    out.push_str(rest);
    flat(&out)
}

/// The blocks as utterances: a long one is cut at its sentences.
pub fn chunks(blocks: &[String]) -> Vec<Chunk> {
    let mut out = Vec::new();
    for (block, text) in blocks.iter().enumerate() {
        let mut held = String::new();
        let mut push = |held: &mut String| {
            if !held.trim().is_empty() {
                out.push(Chunk { block, text: held.trim().to_owned() });
            }
            held.clear();
        };
        for sentence in text.split_inclusive(['.', '!', '?', '…']) {
            if !held.is_empty() && held.len() + sentence.len() > CHUNK_MAX {
                push(&mut held);
            }
            held.push_str(sentence);
        }
        push(&mut held);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_the_words_and_what_stands_round_them() {
        let text = units("Before it. The passage here. After it.");
        let at = trimmed(&text, 10, 29).unwrap();
        assert_eq!(at, Selected { start: 11, end: 28 });
        // What `encodePassage` makes of the same anchor.
        let code = link("https://rmhstudios.com/blog/a", &text, at).unwrap();
        assert_eq!(
            code,
            "https://rmhstudios.com/blog/a?p=v1.WyIiLDExLDI4LCJUaGUgcGFzc2FnZSBoZXJlLiIsIkJlZm9yZSBpdC4gIiwiIEFmdGVyIGl0LiJd"
        );
        let (words, url) =
            share("https://rmhstudios.com/blog/a", "A  Log", &text, at, |q, t| ["“", q, "” — ", t].concat()).unwrap();
        assert_eq!(words, "“The passage here.” — A Log");
        assert!(url.starts_with("https://rmhstudios.com/blog/a?p=v1."));
        assert!(trimmed(&text, 10, 11).is_none());
    }

    #[test]
    fn a_long_block_is_said_a_few_sentences_at_a_time_without_its_footnotes() {
        assert_eq!(spoken("One[1] two [^note]  three [x]."), "One two three [x].");
        let long = "A sentence of some length that goes on. ".repeat(10);
        let out = chunks(&[spoken(&long), "Short.".to_owned()]);
        assert!(out.iter().all(|c| c.text.len() <= CHUNK_MAX), "{out:?}");
        assert_eq!(out.last().unwrap(), &Chunk { block: 1, text: "Short.".to_owned() });
    }
}
