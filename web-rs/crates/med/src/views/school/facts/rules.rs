//! The rules the Facts and Secondaries tabs share with `features/medschools/engine/`: deep links to a source's words
//! (`text-fragment.ts`), the MD-PhD bar (`mdphd.ts`), and which class-profile qualifiers say something
//! (`school-facts.ts`, `headline-figures.ts`).

use std::collections::HashSet;

const EDGE_WORDS: usize = 4;

/// `encodeURIComponent`, and `-` too, which the text-fragment syntax gives a meaning to.
fn encode_term(term: &str) -> String {
    let mut out = String::new();
    for byte in term.bytes() {
        if byte.is_ascii_alphanumeric() || b"_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn normalise_quote(quote: &str) -> String {
    let text = quote.split_whitespace().collect::<Vec<_>>().join(" ");
    text.trim_start_matches(['"', '\'', '“', '‘']).trim_end_matches(['"', '\'', '”', '’']).trim().to_owned()
}

fn without_hash(url: &str) -> &str {
    url.split_once('#').map_or(url, |(base, _)| base)
}

/// `text=…` for one quote; None for an empty one.
fn directive(quote: &str) -> Option<String> {
    let text = normalise_quote(quote);
    if text.is_empty() {
        return None;
    }
    let words: Vec<&str> = text.split(' ').collect();
    Some(if words.len() <= EDGE_WORDS * 2 + 1 {
        format!("text={}", encode_term(&text))
    } else {
        let first = words[..EDGE_WORDS].join(" ");
        let last = words[words.len() - EDGE_WORDS..].join(" ");
        format!("text={},{}", encode_term(&first), encode_term(&last))
    })
}

pub fn fragment_url(url: &str, quote: &str) -> String {
    fragments_url(url, &[quote])
}

pub fn fragments_url(url: &str, quotes: &[&str]) -> String {
    let mut seen = HashSet::new();
    let directives: Vec<String> =
        quotes.iter().filter_map(|q| directive(q)).filter(|d| seen.insert(d.clone())).collect();
    if directives.is_empty() { url.to_owned() } else { format!("{}#:~:{}", without_hash(url), directives.join("&")) }
}

pub fn is_pdf(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.match_indices(".pdf").any(|(at, _)| matches!(url[at + 4..].chars().next(), None | Some('?' | '#')))
}

pub fn pdf_page_url(url: &str, page: Option<u32>) -> String {
    match page {
        Some(page) if page >= 1 => format!("{}#page={page}", without_hash(url)),
        _ => url.to_owned(),
    }
}

/// `profileQualifierNote`: the page's scope for a figure, or None when it only restates the figure or is an import note.
pub fn qualifier_note(qualifier: Option<&str>) -> Option<String> {
    // Words that only restate what the tile's own label already says.
    const RESTATING: &[&str] = &[
        "average",
        "mean",
        "median",
        "overall",
        "total",
        "mcat",
        "gpa",
        "science",
        "cumulative",
        "score",
        "scores",
        "class",
        "of",
        "the",
        "for",
        "entering",
        "matriculants",
        "matriculant",
        "matriculated",
        "students",
        "student",
        "applicants",
        "applications",
        "applicant",
        "interviewed",
        "interviews",
        "size",
        "enrolled",
        "first-year",
        "first",
        "year",
        "md",
        "profile",
        "percentage",
        "percent",
        "number",
        "admissions",
        "admission",
        "data",
        "a",
        "in",
    ];
    let mut q = qualifier?.to_owned();
    // "(page 3)" and "; page says ..." are the import's own notes.
    while let Some(start) = q.to_ascii_lowercase().find("(page ") {
        let Some(end) = q[start..].find(')') else { break };
        let head = q[..start].trim_end().len();
        q.replace_range(head..start + end + 1, "");
    }
    let lower = q.to_ascii_lowercase();
    if let Some(at) =
        lower.match_indices(';').map(|(at, _)| at).find(|at| lower[at + 1..].trim_start().starts_with("page says"))
    {
        q.truncate(at);
    }
    let q = q.trim();
    let lower = q.to_ascii_lowercase();
    if q.is_empty() || ["labelled", "labeled", "pdf label", "row "].iter().any(|p| lower.starts_with(p)) {
        return None;
    }
    let restates = lower.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).filter(|w| !w.is_empty()).all(|w| {
        RESTATING.contains(&w) || (w.len() == 4 && w.starts_with("20") && w.bytes().all(|b| b.is_ascii_digit()))
    });
    (!restates).then(|| q.to_owned())
}

/// The words of a qualifier in capitals, joined: what a `\b…\b` pattern over it can be asked of.
fn words(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `isPhdOnlyQualifier`.
pub fn phd_only(qualifier: Option<&str>) -> bool {
    let Some(q) = qualifier else { return false };
    let lower = q.to_ascii_lowercase();
    let flat = lower.replace(['.', ' '], "").replace('/', "-");
    let named = words(&lower).iter().any(|w| w == "mstp")
        || flat.contains("md-phd")
        || flat.contains("mdphd")
        || flat.contains("do-phd")
        || flat.contains("dophd");
    let counts_both = words(&lower).iter().any(|w| w == "and" || w.starts_with("incl")) || q.contains(['&', ',']);
    named && !counts_both
}

#[derive(Clone, Debug)]
pub struct Phase<'a> {
    pub phase: &'a str,
    pub years: Option<f64>,
    pub label: &'a str,
}

/// The typical 2-4-2, drawn only when the program publishes none of its own.
pub const TYPICAL_PATTERN: &str = "2-4-2";
pub const TYPICAL: [Phase<'static>; 3] = [
    Phase { phase: "preclinical", years: Some(2.0), label: "" },
    Phase { phase: "research", years: Some(4.0), label: "" },
    Phase { phase: "clinical", years: Some(2.0), label: "" },
];

fn number_word(word: &str) -> Option<f64> {
    const WORDS: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
    let lower = word.to_ascii_lowercase();
    WORDS
        .iter()
        .position(|w| *w == lower)
        .map(|i| (i + 1) as f64)
        .or_else(|| word.parse::<f64>().ok().filter(|n| n.is_finite()))
}

/// "seven to eight years", "7-9 years": both ends, in order, neither past `max`.
fn range_in(text: &str, max: f64) -> Option<(f64, f64)> {
    let spaced = text.replace(['-', '–'], " - ");
    let tokens: Vec<&str> =
        spaced.split_whitespace().map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '-'))).collect();
    for window in tokens.windows(4) {
        let [a, joiner, b, years] = window else { continue };
        let joins = ["to", "-", "or", "and"].iter().any(|j| joiner.eq_ignore_ascii_case(j));
        if !joins || !(years.eq_ignore_ascii_case("years") || years.eq_ignore_ascii_case("year")) {
            continue;
        }
        if let (Some(lo), Some(hi)) = (number_word(a), number_word(b)) {
            return (lo > 0.0 && hi > lo && hi <= max).then_some((lo, hi));
        }
    }
    None
}

/// One stated length, or a range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Total {
    Years(f64),
    Range(f64, f64),
}

pub fn stated_total(total: Option<f64>, evidence: &str) -> Option<Total> {
    match total {
        Some(years) => Some(Total::Years(years)),
        None => range_in(evidence, 12.0).filter(|r| r.0 >= 5.0).map(|r| Total::Range(r.0, r.1)),
    }
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub phase: &'static str,
    pub years: Option<f64>,
    pub range: Option<(f64, f64)>,
    pub weight: f64,
}

#[derive(Clone, Debug)]
pub struct Bar {
    pub segments: Vec<Segment>,
    pub extras: Vec<String>,
    pub proportional: bool,
    pub complete: bool,
}

/// `barModel`: neighbours of the same kind merged, widths by years only when every length is known.
pub fn bar_model(phases: &[Phase]) -> Bar {
    let mut segments: Vec<Segment> = Vec::new();
    let mut extras = Vec::new();
    for p in phases {
        let kind = match p.phase {
            "preclinical" => "preclinical",
            "research" => "research",
            "clinical" => "clinical",
            _ => {
                if !p.label.is_empty() {
                    extras.push(p.label.to_owned());
                }
                continue;
            }
        };
        let range = if p.years.is_none() { range_in(p.label, 8.0) } else { None };
        match segments.last_mut() {
            Some(last) if last.phase == kind => {
                last.years = last.years.zip(p.years).map(|(a, b)| a + b);
                last.range = None;
            }
            _ => segments.push(Segment { phase: kind, years: p.years, range, weight: 1.0 }),
        }
    }
    let proportional = !segments.is_empty() && segments.iter().all(|s| s.years.is_some_and(|y| y > 0.0));
    if proportional {
        for s in &mut segments {
            s.weight = s.years.unwrap_or(1.0);
        }
    }
    let has = |kind| segments.iter().any(|s| s.phase == kind);
    let complete = proportional && has("preclinical") && has("research") && has("clinical");
    Bar { segments, extras, proportional, complete }
}

/// Each segment's share of the bar, in percent to one decimal.
pub fn shares(bar: &Bar) -> Vec<f64> {
    let total: f64 = bar.segments.iter().map(|s| s.weight).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    bar.segments.iter().map(|s| (s.weight / total * 1000.0).round() / 10.0).collect()
}

pub fn drawable(phases: &[Phase]) -> bool {
    let has = |kind| phases.iter().any(|p| p.phase == kind);
    has("research") && (has("preclinical") || has("clinical"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_to_the_words() {
        assert_eq!(
            fragment_url("https://a.edu/x#top", "\u{201c}In-state, only\u{201d}"),
            "https://a.edu/x#:~:text=In%2Dstate%2C%20only"
        );
        assert_eq!(
            fragment_url("u", "one two three four five six seven eight nine ten"),
            "u#:~:text=one%20two%20three%20four,seven%20eight%20nine%20ten"
        );
        assert_eq!(fragments_url("u", &["a", "a", "b", " "]), "u#:~:text=a&text=b");
        assert!(is_pdf("x.PDF?download") && !is_pdf("x.pdfs"));
        assert_eq!(pdf_page_url("u.pdf#a", Some(3)), "u.pdf#page=3");
    }

    #[test]
    fn qualifiers() {
        assert_eq!(qualifier_note(Some("Median MCAT (page 2)")), None);
        assert_eq!(qualifier_note(Some("Class of 2029")), None);
        assert_eq!(qualifier_note(Some("five-year average; page says 2025")).as_deref(), Some("five-year average"));
        assert!(phd_only(Some("MD/PhD (MSTP)")) && phd_only(Some("M.D.-Ph.D. students")));
        assert!(!phd_only(Some("MD & MD/PhD Applicants")) && !phd_only(Some("incl. MD/PhD")));
    }

    #[test]
    fn the_bar() {
        let p = |phase, years, label| Phase { phase, years, label };
        let bar = bar_model(&[
            p("preclinical", Some(1.0), ""),
            p("other", None, "rotation"),
            p("preclinical", Some(1.0), ""),
            p("research", None, "three to five years"),
        ]);
        assert_eq!(bar.segments.len(), 2);
        assert_eq!((bar.segments[0].years, bar.segments[1].range), (Some(2.0), Some((3.0, 5.0))));
        assert!(!bar.proportional && bar.extras == ["rotation"]);
        assert_eq!(shares(&bar_model(&TYPICAL)), [25.0, 50.0, 25.0]);
        assert_eq!(stated_total(None, "takes seven to eight years"), Some(Total::Range(7.0, 8.0)));
        assert_eq!(stated_total(None, "3 to 4 years"), None);
    }
}
