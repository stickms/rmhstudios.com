//! The pure parts of RMH Type: `lib/rmhtype/{passages,sources,run-check,ghost,challenges}.ts`. The passages and code
//! snippets are `rmhtype.json`, written from `passages.ts` and `sources.ts`.

use std::sync::LazyLock;

use serde_json::Value;
use site_api::js;

use super::shared::{pick, random};

pub const MAX_WPM: f64 = 250.0;
const STEP_MS: f64 = 250.0;
const MAX_SAMPLES: usize = 2400;
const PER_STEP: i64 = 6;

#[derive(Clone)]
pub struct Passage {
    pub id: String,
    pub text: String,
    pub difficulty: &'static str,
    pub words: usize,
}

struct Data {
    passages: Vec<Passage>,
    snippets: Vec<(String, String)>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    let raw: Value = serde_json::from_str(include_str!("rmhtype.json")).unwrap_or_default();
    let rows = |key: &str| raw[key].as_array().cloned().unwrap_or_default();
    let field = |row: &Value, key: &str| row[key].as_str().unwrap_or_default().to_owned();
    Data {
        passages: rows("passages")
            .iter()
            .map(|p| Passage {
                id: field(p, "id"),
                text: field(p, "text"),
                difficulty: difficulty(p["difficulty"].as_str()),
                words: p["wordCount"].as_u64().unwrap_or(0) as usize,
            })
            .collect(),
        snippets: rows("snippets").iter().map(|s| (field(s, "id"), field(s, "text"))).collect(),
    }
});

pub fn difficulty(name: Option<&str>) -> &'static str {
    match name {
        Some("easy") => "easy",
        Some("hard") => "hard",
        _ => "medium",
    }
}

pub fn length(name: Option<&str>) -> &'static str {
    match name {
        Some("short") => "short",
        Some("long") => "long",
        _ => "medium",
    }
}

/// `selectPassage`.
pub fn select(difficulty: &str, length: &str) -> Passage {
    let by: Vec<&Passage> = DATA.passages.iter().filter(|p| p.difficulty == difficulty).collect();
    let mut kept: Vec<&Passage> = by
        .iter()
        .copied()
        .filter(|p| match length {
            "short" => p.words < 30,
            "medium" => (30..=80).contains(&p.words),
            _ => p.words > 80,
        })
        .collect();
    if kept.is_empty() {
        kept = by;
    }
    if kept.is_empty() {
        kept = DATA.passages.iter().collect();
    }
    kept[pick(kept.len())].clone()
}

pub fn snippet() -> (&'static str, &'static str) {
    let (id, text) = &DATA.snippets[pick(DATA.snippets.len())];
    (id, text)
}

/// `challengePassage`, and whether it is code.
pub fn challenge_passage(id: &str) -> Option<(Passage, bool)> {
    if let Some(name) = id.strip_prefix("code-") {
        let (_, text) = DATA.snippets.iter().find(|s| s.0 == name)?;
        let words = text.split(js::is_space).count();
        return Some((Passage { id: id.to_owned(), text: text.clone(), difficulty: "medium", words }, true));
    }
    DATA.passages.iter().find(|p| p.id == id).map(|p| (p.clone(), false))
}

/// `passageTitle`.
pub fn title(id: &str) -> String {
    let Some((passage, code)) = challenge_passage(id) else { return id.to_owned() };
    if code {
        return id["code-".len()..].to_owned();
    }
    let all: Vec<&str> = passage.text.split(js::is_space).filter(|w| !w.is_empty()).collect();
    let words = all.iter().take(4).copied().collect::<Vec<_>>().join(" ");
    if all.len() > 4 { format!("{words}…") } else { words }
}

/// `Math.round(x * 100) / 100`.
pub fn round2(value: f64) -> f64 {
    (value * 100.0 + 0.5).floor() / 100.0
}

/// `clampRunCounts`.
pub fn clamp_counts(position: Option<f64>, errors: Option<f64>, passage: usize) -> (i64, i64) {
    let floor = |v: Option<f64>| v.filter(|v| v.is_finite()).unwrap_or(0.0).floor().max(0.0);
    let position = floor(position).min(passage as f64) as i64;
    (position, floor(errors).min(position as f64) as i64)
}

/// `clampProgress`: never backwards, no further than the passage, and no faster than a person types.
pub fn clamp_progress(previous: i64, next: i64, passage: usize, elapsed_ms: u64) -> i64 {
    let ceiling = passage as i64;
    let from = previous.clamp(0, ceiling);
    let allowance = (PER_STEP as f64 * elapsed_ms as f64 / STEP_MS).ceil() as i64;
    next.max(from).min(ceiling).min(from + allowance)
}

/// `isSampleArray`, as the numbers.
pub fn samples(value: Option<&Value>) -> Option<Vec<i64>> {
    let list = value?.as_array()?;
    if list.is_empty() || list.len() > MAX_SAMPLES {
        return None;
    }
    list.iter().map(|v| v.as_f64().filter(|n| n.fract() == 0.0 && *n >= 0.0).map(|n| n as i64)).collect()
}

/// The part `isPlausibleGhost` and `isPlausibleCurve` share: it ends at the end, takes as long as the run did and never
/// goes back or jumps further than `step` in one sample.
pub fn plausible(list: &[i64], passage: usize, time_ms: f64, step: i64) -> bool {
    if passage == 0 || time_ms <= 0.0 || list.last() != Some(&(passage as i64)) {
        return false;
    }
    if (list.len() as f64 * STEP_MS - time_ms).abs() > 500f64.max(time_ms * 0.05) {
        return false;
    }
    let mut before = 0;
    list.iter().all(|&n| {
        let fine = n >= before && n - before <= step;
        before = n;
        fine
    })
}

pub const GHOST_STEP: i64 = PER_STEP;

fn plausible_curve(list: &[i64], passage: usize, time_ms: f64) -> bool {
    const SECOND: i64 = PER_STEP * 4 * 3 / 2;
    plausible(list, passage, time_ms, PER_STEP * 2)
        && list
            .iter()
            .enumerate()
            .all(|(i, &n)| if i >= 3 { n - i.checked_sub(4).map_or(0, |j| list[j]) <= SECOND } else { n <= SECOND })
}

pub struct Figures {
    pub finished: bool,
    pub reason: Option<&'static str>,
    pub wpm: f64,
    pub accuracy: f64,
    pub time_ms: u64,
    pub position: i64,
    pub errors: i64,
}

/// `evaluateFinish`: the one check of a scored run.
pub fn evaluate(passage: usize, position: f64, errors: f64, time_ms: u64, curve: Option<&Value>) -> Figures {
    let (position, errors) = clamp_counts(Some(position), Some(errors), passage);
    if time_ms == 0 || position <= 0 {
        return Figures { finished: false, reason: Some("short"), wpm: 0.0, accuracy: 0.0, time_ms, position, errors };
    }
    let wpm = position as f64 / 5.0 / (time_ms as f64 / 60_000.0);
    let accuracy = (position - errors) as f64 / position as f64 * 100.0;
    let reason = if position != passage as i64 {
        Some("short")
    } else if wpm > MAX_WPM {
        Some("too-fast")
    } else if !samples(curve).is_some_and(|list| plausible_curve(&list, passage, time_ms as f64)) {
        Some("implausible")
    } else {
        None
    };
    Figures { finished: reason.is_none(), reason, wpm, accuracy, time_ms, position, errors }
}

/// `extractLorePassage`: a few whole sentences of an article, as plain typeable text.
pub fn lore(content: &str, length: &str) -> Option<String> {
    let mut text = content.to_owned();
    // Fenced code.
    while let Some(open) = text.find("```")
        && let Some(close) = text[open + 3..].find("```")
    {
        text.replace_range(open..open + close + 6, " ");
    }
    // Tags.
    let mut from = 0;
    while let Some(open) = text[from..].find('<').map(|at| at + from) {
        match text[open + 1..].find('>') {
            Some(close) if close > 0 => text.replace_range(open..open + close + 2, " "),
            Some(_) => {}
            None => break,
        }
        from = open + 1;
    }
    // Links and pictures keep their words.
    let mut from = 0;
    while let Some(open) = text[from..].find('[').map(|at| at + from) {
        let whole = text[open + 1..].find(']').and_then(|label| {
            let after = open + 1 + label + 1;
            let target = text[after..].strip_prefix('(')?.find(')')?;
            Some((text[open + 1..after - 1].to_owned(), after + target + 2))
        });
        match whole {
            Some((label, end)) => {
                let start = if text[..open].ends_with('!') { open - 1 } else { open };
                text.replace_range(start..end, &label);
                from = start + label.len();
            }
            None => from = open + 1,
        }
    }
    let plain: String = text
        .chars()
        .filter(|c| !"#*_>`~|".contains(*c))
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            c => c,
        })
        .filter(|c| (' '..='~').contains(c) || *c == '\n')
        .collect();
    let plain = plain.split(js::is_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let end = |c: char| matches!(c, '.' | '!' | '?');
    let mut usable = Vec::new();
    let mut rest = plain.as_str();
    while !rest.is_empty() {
        rest = rest.trim_start_matches(end);
        let body = rest.find(end).unwrap_or(rest.len());
        let tail = &rest[body..];
        let marks = tail.len() - tail.trim_start_matches(end).len();
        let (sentence, after) = rest.split_at(body + marks);
        if body > 0 && marks > 0 && (after.is_empty() || after.starts_with(' ')) {
            let sentence = sentence.trim();
            if (20..=300).contains(&sentence.len()) {
                usable.push(sentence);
            }
        }
        rest = after;
    }
    if usable.is_empty() {
        return None;
    }
    let target = match length {
        "short" => 140,
        "long" => 420,
        _ => 260,
    };
    let mut out = String::new();
    for sentence in &usable[(random() * usable.len() as f64) as usize % usable.len()..] {
        if out.len() >= target {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(sentence);
    }
    (out.len() >= 60).then_some(out)
}

/// `sanitizeTypingPassage`.
pub fn typeable(raw: &str) -> Option<String> {
    let folded: String = raw
        .chars()
        .map(|c| match c {
            '‘' | '’' | '‛' | 'ʼ' => "'".to_owned(),
            '“' | '”' | '‟' => "\"".to_owned(),
            '–' | '—' | '−' => "-".to_owned(),
            '…' => "...".to_owned(),
            c if js::is_space(c) || c == '\u{2009}' => " ".to_owned(),
            c => c.to_string(),
        })
        .collect();
    let line = folded.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    // A leading or trailing space is one `\s+` left as one space, which the quote does not sit behind.
    let text = if folded.starts_with(' ') { line.as_str() } else { line.strip_prefix(['"', '\'']).unwrap_or(&line) };
    let text = if folded.ends_with(' ') { text } else { text.strip_suffix(['"', '\'']).unwrap_or(text) };
    let text = js::trim(text);
    let printable = !text.is_empty() && text.bytes().all(|b| (b' '..=b'~').contains(&b));
    let words = text.split(' ').filter(|w| !w.is_empty()).count();
    (printable && (10..=160).contains(&words)).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passages_are_the_sites() {
        let theirs = include_str!("../../../../../lib/rmhtype/passages.ts");
        assert!(DATA.passages.len() > 20 && !DATA.snippets.is_empty());
        for p in &DATA.passages {
            assert!(theirs.contains(&format!("'{}'", p.id)), "{}", p.id);
        }
    }

    #[test]
    fn lore_keeps_whole_sentences() {
        let text = "See [the old map](http://x) of pi, 3.14 or so, today. It is <b>long</b> and very, very, very, very detailed indeed, from start to end.";
        let got = lore(text, "long").unwrap_or_default();
        assert!(got.ends_with("start to end."), "{got}");
        assert!(!got.contains('<'));
    }
}
