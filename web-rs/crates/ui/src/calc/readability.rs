//! The writing meter under a long draft (`lib/creator/readability.ts`): reading time, a grade for English, and the
//! sentences worth splitting.

pub const LONG_SENTENCE: usize = 30;

pub struct Readability {
    pub words: usize,
    pub minutes: usize,
    /// Flesch-Kincaid; none outside English.
    pub grade: Option<f64>,
    /// Sentences of `LONG_SENTENCE` words or more: how many words, and the sentence cut short.
    pub long: Vec<(usize, String)>,
}

/// Markdown without what is not prose: code, addresses, pictures and marks.
fn prose(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            out.push('\n');
            continue;
        }
        if fenced {
            continue;
        }
        let line = line.trim_start_matches('#').trim_start();
        let mut rest = line;
        let mut code = false;
        while let Some(c) = rest.chars().next() {
            let picture = rest.starts_with("![");
            if c == '`' {
                code = !code;
            } else if !code
                && (picture || c == '[')
                && let Some((label, after)) = link(&rest[if picture { 2 } else { 1 }..])
            {
                if !picture {
                    out.push_str(label);
                }
                rest = after;
                continue;
            } else if !code {
                out.push(if matches!(c, '*' | '_' | '~' | '>' | '|') { ' ' } else { c });
            }
            rest = &rest[c.len_utf8()..];
        }
        out.push('\n');
    }
    out
}

/// `label](address)` at the start of `text`: the label and what follows.
fn link(text: &str) -> Option<(&str, &str)> {
    let (label, after) = text.split_once("](")?;
    let (_, after) = after.split_once(')')?;
    (!label.contains('[')).then_some((label, after))
}

/// Good to one either way on most English words.
fn syllables(word: &str) -> usize {
    let mut w: Vec<u8> = word.bytes().map(|b| b.to_ascii_lowercase()).filter(u8::is_ascii_lowercase).collect();
    if w.is_empty() {
        return 0;
    }
    if w.len() <= 3 {
        return 1;
    }
    let vowel = |b: u8| b"aeiouy".contains(&b);
    let before = |n: usize| w.len() > n && !b"laeiouy".contains(&w[w.len() - n - 1]);
    let cut = match () {
        () if w.ends_with(b"es") && before(2) => 3,
        () if w.ends_with(b"ed") || (w.ends_with(b"e") && before(1)) => 2,
        () => 0,
    };
    w.truncate(w.len() - cut);
    let w = w.strip_prefix(b"y").unwrap_or(&w);
    let (mut groups, mut run) = (0, 0);
    for &b in w {
        run = if vowel(b) { run + 1 } else { 0 };
        if run % 2 == 1 {
            groups += 1;
        }
    }
    groups.max(1)
}

fn words_of(sentence: &str) -> impl Iterator<Item = &str> {
    sentence
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '’' | '-')))
        .filter(|w| w.chars().next().is_some_and(char::is_alphanumeric))
}

pub fn measure(markdown: &str, english: bool) -> Readability {
    let text = prose(markdown);
    let (mut sentences, mut words, mut said) = (0usize, 0usize, 0usize);
    let mut long = Vec::new();
    let mut start = 0;
    let mut ends = false;
    let cut = |sentence: &str, sentences: &mut usize, words: &mut usize, said: &mut usize, long: &mut Vec<_>| {
        let found: Vec<&str> = words_of(sentence).collect();
        if found.is_empty() {
            return;
        }
        *sentences += 1;
        *words += found.len();
        if english {
            *said += found.iter().map(|w| syllables(w)).sum::<usize>();
        }
        if found.len() >= LONG_SENTENCE {
            let plain = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            let shown = match plain.char_indices().nth(140) {
                Some(_) => plain.chars().take(137).chain(['…']).collect(),
                None => plain,
            };
            long.push((found.len(), shown));
        }
    };
    for (at, c) in text.char_indices() {
        let stop = matches!(c, '.' | '!' | '?');
        if c == '\n' || (ends && !stop) {
            cut(&text[start..at], &mut sentences, &mut words, &mut said, &mut long);
            start = at;
        }
        ends = stop;
    }
    cut(&text[start..], &mut sentences, &mut words, &mut said, &mut long);
    let grade = (english && words > 0 && sentences > 0).then(|| {
        let level = 0.39 * (words as f64 / sentences as f64) + 11.8 * (said as f64 / words as f64) - 15.59;
        ((level * 10.0).round() / 10.0).max(0.0)
    });
    Readability { words, minutes: if words == 0 { 0 } else { words.div_ceil(238).max(1) }, grade, long }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_prose_and_leaves_code() {
        let r = measure("# Rules\n\nBe [kind](https://a.example) here. `no words` No spam!\n```\nx y z\n```", true);
        assert_eq!((r.words, r.minutes), (6, 1));
        assert!(r.long.is_empty() && r.grade.is_some());
        let long = measure(&["word "; 31].concat(), false);
        assert_eq!((long.long[0].0, long.grade), (31, None));
    }
}
