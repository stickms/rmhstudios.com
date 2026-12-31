//! References for real papers in five styles and three export formats (`lib/rmh-research/cite.ts`), from the record kept
//! with a saved paper (`cite-record.ts`). Titles are printed as the source gave them; a fact the source left out is left
//! out. The site's page says the same references, so a change there is a change here.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

use crate::js;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Biblio {
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub first_page: Option<String>,
    pub last_page: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ids {
    pub doi: Option<String>,
    pub pmid: Option<String>,
    pub pmcid: Option<String>,
    pub arxiv: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CiteRecord {
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    #[serde(default)]
    pub more_authors: bool,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub venue: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    pub biblio: Biblio,
    pub ids: Ids,
    #[serde(default)]
    pub url: Option<String>,
}

// ── text, as the JavaScript's expressions have it ────────────────────────

/// `.replace(/\s+/g, ' ').trim()`.
pub fn one_line(text: &str) -> String {
    text.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn tidy(text: Option<&str>) -> Option<String> {
    text.map(one_line).filter(|text| !text.is_empty())
}

fn upper_letter(c: char) -> bool {
    c.general_category() == GeneralCategory::UppercaseLetter
}

fn has_lower(text: &str) -> bool {
    text.chars().any(|c| c.general_category() == GeneralCategory::LowercaseLetter)
}

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn strip_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

// ── names ────────────────────────────────────────────────────────────────

const PARTICLES: [&str; 17] =
    ["van", "von", "de", "da", "del", "della", "der", "di", "du", "le", "la", "ten", "ter", "dos", "das", "bin", "al"];

#[derive(Clone)]
struct Name {
    family: String,
    given: String,
    literal: bool,
    suffix: Option<String>,
}

fn literal(text: &str) -> Name {
    Name { family: text.to_owned(), given: String::new(), literal: true, suffix: None }
}

fn plain(family: String, given: String) -> Name {
    Name { family, given, literal: false, suffix: None }
}

fn is_suffix(text: &str) -> bool {
    let bare = text.strip_suffix('.').unwrap_or(text);
    ["jr", "sr"].iter().any(|s| bare.eq_ignore_ascii_case(s))
        || ["ii", "iii", "iv"].iter().any(|s| text.eq_ignore_ascii_case(s))
}

fn with_suffix(name: Name, suffix: Option<&str>) -> Name {
    let Some(suffix) = suffix else { return name };
    let bare = suffix.strip_suffix('.').unwrap_or(suffix).to_lowercase();
    let suffix = match bare.as_str() {
        "jr" => "Jr.".to_owned(),
        "sr" => "Sr.".to_owned(),
        _ => bare.to_uppercase(),
    };
    Name { suffix: Some(suffix), ..name }
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}')
}

const BODIES: [&str; 13] = [
    "consortium",
    "group",
    "organisation",
    "organization",
    "committee",
    "society",
    "association",
    "institute",
    "network",
    "initiative",
    "council",
    "agency",
    "investigators",
];

/// Whether a byline names a body of people.
fn is_organisation(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let two = ["task force", "working party"].iter().any(|phrase| {
        lower.match_indices(phrase).any(|(at, _)| {
            !lower[..at].chars().next_back().is_some_and(word_char)
                && !lower[at + phrase.len()..].chars().next().is_some_and(word_char)
        })
    });
    two || lower.split(|c: char| !word_char(c)).any(|word| BODIES.contains(&word) || word.starts_with("collaborat"))
}

/// Initials as PubMed writes them after a family name: `JA`, `J.A.`, `J-P`, up to three.
fn is_initial_run(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    let mut count = 0;
    while chars.peek().is_some() {
        if count > 0 {
            chars.next_if_eq(&'-');
        }
        if !chars.next().is_some_and(upper_letter) {
            return false;
        }
        chars.next_if_eq(&'.');
        count += 1;
    }
    (1..=3).contains(&count)
}

/// `JA` to `J. A.`.
fn expand_initials(run: &str) -> String {
    let segment = |seg: &str| seg.chars().map(|c| format!("{c}.")).collect::<Vec<_>>().join(" ");
    run.replace('.', "").split('-').map(segment).collect::<Vec<_>>().join("-")
}

/// `Family, Given`, `Family, Given, Jr.`, `Family, Jr., Given` and `Given Family, Jr.`.
fn from_inverted(text: &str) -> Name {
    let parts: Vec<&str> = text.split(',').map(js::trim).filter(|p| !p.is_empty()).collect();
    let Some((family, tail)) = parts.split_first().filter(|(_, tail)| !tail.is_empty()) else {
        return literal(text);
    };
    let suffix = tail.iter().copied().find(|p| is_suffix(p));
    let given: Vec<&str> = tail.iter().copied().filter(|p| !is_suffix(p)).collect();
    if given.is_empty() {
        let inner = split_name(family);
        return if inner.literal { literal(text) } else { with_suffix(inner, suffix) };
    }
    let joined = given.join(" ");
    let mut words: Vec<&str> = joined.split(' ').collect();
    let mut trailing = None;
    if suffix.is_none() && words.len() > 1 && words.last().is_some_and(|w| is_suffix(w)) {
        trailing = words.pop();
    }
    let mut given = words.join(" ");
    if is_initial_run(&given) && has_lower(family) {
        given = expand_initials(&given);
    }
    with_suffix(plain((*family).to_owned(), given), suffix.or(trailing))
}

fn split_name(name: &str) -> Name {
    let text = one_line(name);
    if text.is_empty() {
        return plain(String::new(), String::new());
    }
    if text.chars().any(is_cjk) {
        // Chinese, Japanese and Korean names in their own script put the family name first.
        return match text.split_once(' ') {
            Some((family, rest)) => plain(family.to_owned(), rest.to_owned()),
            None => literal(&text),
        };
    }
    if text.chars().any(|c| c.is_ascii_digit()) || is_organisation(&text) {
        return literal(&text);
    }
    if text.contains(',') {
        return from_inverted(&text);
    }
    let mut words: Vec<&str> = text.split(' ').collect();
    let mut suffix = None;
    let last = words.last().copied().unwrap_or("");
    // Jr. and Sr. are never initials, but a lone II or IV after one word may be PubMed's initials.
    let never_initials = strip_ci(last, "jr").is_some() || strip_ci(last, "sr").is_some();
    if words.len() > 1 && is_suffix(last) && (never_initials || words.len() > 2) {
        suffix = words.pop();
    }
    if words.len() < 2 {
        return literal(&text);
    }
    let end = words.last().copied().unwrap_or("");
    let before = words[..words.len() - 1].join(" ");
    if is_initial_run(end) && has_lower(&before) {
        return with_suffix(plain(before, expand_initials(end)), suffix);
    }
    let mut start = words.len() - 1;
    // Particles join the family name; the first word always stays a given name.
    while start > 1 && PARTICLES.contains(&words[start - 1].to_lowercase().as_str()) {
        start -= 1;
    }
    with_suffix(plain(words[start..].join(" "), words[..start].join(" ")), suffix)
}

/// `shortName` of a saved paper's byline (`library/model.ts`): the first initial and the family name.
pub(crate) fn short_name(name: &str) -> String {
    let name = split_name(name);
    if name.literal || name.given.is_empty() {
        return name.family;
    }
    match initial_groups(&name.given).first() {
        Some(first) => format!("{} {}", stopped(std::slice::from_ref(first), ""), name.family),
        None => name.family,
    }
}

/// Each given name as a group of initials.
fn initial_groups(given: &str) -> Vec<Vec<String>> {
    let mut groups = Vec::new();
    for word in given.split(js::is_space).filter(|w| !w.is_empty()) {
        if is_initial_run(word) && !word.contains('-') {
            groups.extend(word.chars().filter(|c| *c != '.').map(|c| vec![c.to_string()]));
            continue;
        }
        let letter = |seg: &str| {
            let first = seg.chars().find(|c| c.general_category_group() == GeneralCategoryGroup::Letter);
            first.map(|c| c.to_uppercase().collect::<String>())
        };
        let group: Vec<String> = word.split('-').filter_map(letter).collect();
        if !group.is_empty() {
            groups.push(group);
        }
    }
    groups
}

fn stopped(groups: &[Vec<String>], between: &str) -> String {
    let group = |g: &Vec<String>| g.iter().map(|c| format!("{c}.")).collect::<Vec<_>>().join("-");
    groups.iter().map(group).collect::<Vec<_>>().join(between)
}

fn suffixed(n: &Name) -> String {
    n.suffix.as_ref().map_or_else(String::new, |s| format!(", {s}"))
}

fn inverted(n: &Name) -> String {
    if n.literal || n.given.is_empty() {
        return n.family.clone();
    }
    format!("{}, {}{}", n.family, n.given, suffixed(n))
}

fn natural(n: &Name) -> String {
    if n.literal || n.given.is_empty() {
        return n.family.clone();
    }
    format!("{} {}{}", n.given, n.family, suffixed(n))
}

fn apa_name(n: &Name) -> String {
    if n.literal || n.given.is_empty() {
        return n.family.clone();
    }
    format!("{}, {}{}", n.family, stopped(&initial_groups(&n.given), " "), suffixed(n))
}

fn harvard_name(n: &Name) -> String {
    if n.literal {
        return n.family.clone();
    }
    let given = stopped(&initial_groups(&n.given), "");
    if given.is_empty() { n.family.clone() } else { format!("{}, {given}{}", n.family, suffixed(n)) }
}

fn vancouver_name(n: &Name) -> String {
    if n.literal {
        return n.family.clone();
    }
    let given: String = initial_groups(&n.given).concat().concat();
    let suffix = n.suffix.as_ref().map_or_else(String::new, |s| format!(" {}", s.strip_suffix('.').unwrap_or(s)));
    if given.is_empty() { format!("{}{suffix}", n.family) } else { format!("{} {given}{suffix}", n.family) }
}

// ── the facts every style reads ──────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Article,
    Preprint,
    Book,
    Chapter,
    Paper,
    Thesis,
    Other,
}

const NOT_PAPERS: [&str; 20] = [
    "dataset",
    "database",
    "component",
    "supplementary-materials",
    "paratext",
    "libguides",
    "reference-entry",
    "report",
    "report-component",
    "report-series",
    "standard",
    "grant",
    "peer-review",
    "journal",
    "journal-issue",
    "journal-volume",
    "proceedings",
    "proceedings-series",
    "book-series",
    "book-set",
];

fn kind_of(kind: Option<&str>, venue: bool) -> Kind {
    match kind.unwrap_or("") {
        "article" | "review" | "letter" | "editorial" | "journal-article" | "journal article" => Kind::Article,
        "preprint" | "posted-content" => Kind::Preprint,
        "book" | "monograph" | "edited-book" | "reference-book" => Kind::Book,
        "book-chapter" | "book-section" | "book-part" => Kind::Chapter,
        "proceedings-article" => Kind::Paper,
        "dissertation" => Kind::Thesis,
        "other" => Kind::Other,
        other if NOT_PAPERS.contains(&other) => Kind::Other,
        _ if venue => Kind::Article,
        _ => Kind::Other,
    }
}

struct Facts {
    names: Vec<Name>,
    more: bool,
    title: String,
    kind: Kind,
    year: Option<i64>,
    date_parts: Option<Vec<i64>>,
    venue: Option<String>,
    volume: Option<String>,
    issue: Option<String>,
    first_page: Option<String>,
    last_page: Option<String>,
    publisher: Option<String>,
    doi: Option<String>,
    link: Option<String>,
    pmid: Option<String>,
    pmcid: Option<String>,
    arxiv: Option<String>,
}

const DASHES: [char; 5] = ['-', '‐', '‑', '–', '—'];

/// `/^(\S+?)\s*[-‐‑–—]+\s*(\S+)$/` on a tidied text: a whole range in the first-page field.
fn page_range(text: &str) -> Option<(String, String)> {
    let mut cuts = text.char_indices().map(|(at, _)| at).skip(1).collect::<Vec<_>>();
    cuts.push(text.len());
    for at in cuts {
        let head = &text[..at];
        if head.contains(' ') {
            return None;
        }
        let rest = text[at..].trim_start_matches(' ');
        let dashes: Vec<usize> =
            rest.char_indices().take_while(|(_, c)| DASHES.contains(c)).map(|(i, c)| i + c.len_utf8()).collect();
        for end in dashes.into_iter().rev() {
            let tail = rest[end..].trim_start_matches(' ');
            if !tail.is_empty() && !tail.contains(' ') {
                return Some((head.to_owned(), tail.to_owned()));
            }
        }
    }
    None
}

const MARKUP: [&str; 11] = ["i", "b", "em", "strong", "sup", "sub", "scp", "sc", "span", "u", "math"];

/// The length of a `TITLE_MARKUP` tag at the start of `text`.
fn markup(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('<')?;
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let word = |t: &str| t.find(|c| !word_char(c)).unwrap_or(t.len());
    let named = match strip_ci(rest, "mml:") {
        Some(after) => {
            let end = word(after);
            end > 0 && after[..end].bytes().all(|b| b.is_ascii_alphabetic())
        }
        None => MARKUP.iter().any(|name| rest[..word(rest)].eq_ignore_ascii_case(name)),
    };
    if !named {
        return None;
    }
    Some(text.find('>')? + 1)
}

fn without_markup(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut rest = title;
    // Once there is no `>` left, no tag can end.
    let last = title.rfind('>');
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let offset = title.len() - rest.len();
        match last.filter(|last| *last > offset).and_then(|_| markup(rest)) {
            Some(length) => rest = &rest[length..],
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// `/^(\d{4})(?:-(\d{1,2})(?:-(\d{1,2}))?)?/`.
fn date_parts(date: &str) -> Option<Vec<i64>> {
    let digits = |t: &str, most: usize| t.bytes().take(most).take_while(u8::is_ascii_digit).count();
    if digits(date, 4) != 4 {
        return None;
    }
    let mut parts = vec![date[..4].parse().ok()?];
    let mut rest = &date[4..];
    while parts.len() < 3 {
        let Some(after) = rest.strip_prefix('-') else { break };
        let length = digits(after, 2);
        if length == 0 {
            break;
        }
        parts.push(after[..length].parse().ok()?);
        rest = &after[length..];
    }
    Some(parts)
}

fn facts(rec: &CiteRecord) -> Facts {
    let kind = rec.kind.as_deref().map(|k| js::trim(k).to_lowercase());
    let venue = tidy(rec.venue.as_deref());
    let kind = kind_of(kind.as_deref(), venue.is_some());
    let mut first_page = tidy(rec.biblio.first_page.as_deref());
    let mut last_page = tidy(rec.biblio.last_page.as_deref());
    if last_page.is_none()
        && let Some((first, last)) = first_page.as_deref().and_then(page_range)
    {
        (first_page, last_page) = (Some(first), Some(last));
    }
    if last_page == first_page {
        last_page = None;
    }
    let dated = rec.date.as_deref().and_then(date_parts);
    let year = rec.year.or_else(|| dated.as_ref().and_then(|p| p.first().copied()));
    let doi = tidy(rec.ids.doi.as_deref()).map(|doi| {
        let hosts = ["https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "http://dx.doi.org/"];
        match hosts.iter().find_map(|host| strip_ci(&doi, host)) {
            Some(rest) => rest.to_owned(),
            None => match strip_ci(&doi, "doi:") {
                Some(rest) => rest.trim_start_matches(js::is_space).to_owned(),
                None => doi,
            },
        }
    });
    let doi = doi.filter(|doi| !doi.is_empty());
    let link = doi.as_ref().map(|doi| format!("https://doi.org/{doi}")).or_else(|| tidy(rec.url.as_deref()));
    let date_parts = match dated {
        Some(parts) if parts.first().copied() == year => Some(parts),
        _ => year.filter(|y| *y != 0).map(|y| vec![y]),
    };
    Facts {
        names: rec
            .authors
            .iter()
            .map(|a| split_name(a))
            .filter(|n| !n.family.is_empty() || !n.given.is_empty())
            .collect(),
        more: rec.more_authors,
        title: tidy(Some(&without_markup(&rec.title))).unwrap_or_default(),
        kind,
        year,
        date_parts,
        venue,
        volume: tidy(rec.biblio.volume.as_deref()),
        issue: tidy(rec.biblio.issue.as_deref()),
        first_page,
        last_page,
        publisher: tidy(rec.publisher.as_deref()),
        doi,
        link,
        pmid: tidy(rec.ids.pmid.as_deref()),
        pmcid: tidy(rec.ids.pmcid.as_deref()),
        arxiv: tidy(rec.ids.arxiv.as_deref()).map(|a| strip_ci(&a, "arxiv:").map_or(a.clone(), str::to_owned)),
    }
}

fn pages(f: &Facts, dash: &str) -> Option<String> {
    let first = f.first_page.as_ref()?;
    Some(f.last_page.as_ref().map_or_else(|| first.clone(), |last| format!("{first}{dash}{last}")))
}

/// NLM drops the leading digits the last page shares with the first: 1258-65.
fn nlm_pages(f: &Facts) -> Option<String> {
    let (Some(first), Some(last)) = (&f.first_page, &f.last_page) else { return f.first_page.clone() };
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    if digits(first) && digits(last) && first.len() == last.len() && last > first {
        let same = first.bytes().zip(last.bytes()).take_while(|(a, b)| a == b).count();
        return Some(format!("{first}-{}", &last[same..]));
    }
    Some(format!("{first}-{last}"))
}

fn is_bookish(f: &Facts) -> bool {
    matches!(f.kind, Kind::Book | Kind::Thesis)
}

fn is_in_book(f: &Facts) -> bool {
    matches!(f.kind, Kind::Chapter | Kind::Paper) && f.venue.is_some()
}

fn ends_sentence(text: &str) -> bool {
    text.ends_with(['.', '?', '!'])
}

/// A book's publisher, or the institution that awarded a thesis.
fn publisher_of(f: &Facts) -> Option<&str> {
    f.publisher.as_deref().or(if f.kind == Kind::Thesis { f.venue.as_deref() } else { None })
}

fn thesis_archive(f: &Facts) -> Option<&str> {
    let (Some(publisher), Some(venue)) = (&f.publisher, &f.venue) else { return None };
    (f.kind == Kind::Thesis && venue.to_lowercase() != publisher.to_lowercase()).then_some(venue.as_str())
}

// ── the five styles ──────────────────────────────────────────────────────

#[derive(Clone, Copy)]
pub enum Style {
    Apa,
    Mla,
    Chicago,
    Harvard,
    Vancouver,
}

/// The reference so far, as plain text: the italics of the page's version say nothing in a file.
#[derive(Default)]
struct Writer(String);

impl Writer {
    fn add(&mut self, text: impl AsRef<str>) -> &mut Self {
        self.0.push_str(text.as_ref());
        self
    }

    fn space(&mut self) -> &mut Self {
        if !self.0.is_empty() {
            self.0.push(' ');
        }
        self
    }

    fn stop(&mut self) -> &mut Self {
        if !self.0.is_empty() && !ends_sentence(&self.0) {
            self.0.push('.');
        }
        self
    }
}

fn quoted(title: &str) -> String {
    format!("“{title}{}”", if ends_sentence(title) { "" } else { "." })
}

fn year_or(f: &Facts, none: &str) -> String {
    f.year.map_or_else(|| none.to_owned(), |y| y.to_string())
}

/// The year where `f.year` is asked as a condition: 0 is no year there.
fn real_year(f: &Facts) -> Option<i64> {
    f.year.filter(|y| *y != 0)
}

fn apa(f: &Facts, w: &mut Writer) {
    let date = format!("({}).", year_or(f, "n.d."));
    let title = |w: &mut Writer| {
        w.add(&f.title);
        if f.kind == Kind::Preprint {
            w.add(" [Preprint]");
        }
        if f.kind == Kind::Thesis {
            match publisher_of(f) {
                Some(school) => w.add(format!(" [Doctoral dissertation, {school}]")),
                None => w.add(" [Doctoral dissertation]"),
            };
        }
        w.stop();
    };
    if !f.names.is_empty() {
        let names: Vec<String> = f.names.iter().map(apa_name).collect();
        let first = |most: usize| names[..names.len().min(most)].join(", ");
        let n = names.len();
        let authors = if f.more {
            format!("{}, et al.", first(19))
        } else if n == 1 {
            names[0].clone()
        } else if n <= 20 {
            format!("{}, & {}", names[..n - 1].join(", "), names[n - 1])
        } else {
            format!("{}, . . . {}", first(19), names[n - 1])
        };
        w.add(authors).stop().add(format!(" {date}"));
        if !f.title.is_empty() {
            w.space();
            title(w);
        }
    } else if !f.title.is_empty() {
        title(w);
        w.add(format!(" {date}"));
    } else {
        w.add(date);
    }
    let range = pages(f, "–");
    if f.kind == Kind::Thesis {
        if let Some(archive) = thesis_archive(f) {
            w.add(format!(" {archive}")).stop();
        }
    } else if f.kind == Kind::Book {
        if let Some(publisher) = &f.publisher {
            w.add(format!(" {publisher}")).stop();
        }
    } else if f.kind == Kind::Preprint {
        if let Some(venue) = &f.venue {
            w.add(format!(" {venue}")).stop();
        }
    } else if let Some(venue) = f.venue.as_ref().filter(|_| is_in_book(f)) {
        w.add(" In ").add(venue);
        if let Some(range) = &range {
            w.add(format!(" (pp. {range})"));
        }
        w.stop();
        if let Some(publisher) = &f.publisher {
            w.add(format!(" {publisher}")).stop();
        }
    } else if let Some(venue) = &f.venue {
        w.add(" ").add(venue);
        if let Some(volume) = &f.volume {
            w.add(", ").add(volume);
            if let Some(issue) = &f.issue {
                w.add(format!("({issue})"));
            }
        }
        if let Some(range) = &range {
            w.add(format!(", {range}"));
        }
        w.stop();
    }
    if let Some(link) = &f.link {
        w.add(format!(" {link}"));
    }
}

fn mla(f: &Facts, w: &mut Writer) {
    if let Some(first) = f.names.first() {
        let authors = match f.names.get(1) {
            _ if f.names.len() >= 3 || f.more => format!("{}, et al.", inverted(first)),
            Some(second) => format!("{}, and {}", inverted(first), natural(second)),
            None => inverted(first),
        };
        w.add(authors).stop();
    }
    if !f.title.is_empty() {
        w.space();
        if is_bookish(f) {
            w.add(&f.title).stop();
        } else {
            w.add(quoted(&f.title));
        }
    }
    if f.kind == Kind::Thesis {
        if let Some(year) = real_year(f) {
            w.space().add(year.to_string()).stop();
        }
        match publisher_of(f) {
            Some(school) => w.space().add(format!("{school}, PhD dissertation")),
            None => w.space().add("PhD dissertation"),
        };
        w.stop();
        let archive = thesis_archive(f);
        if let Some(archive) = archive {
            w.add(" ").add(archive);
        }
        if let Some(link) = &f.link {
            w.add(if archive.is_some() { ", " } else { " " }).add(link);
        }
        if archive.is_some() || f.link.is_some() {
            w.stop();
        }
        return;
    }
    let mut items: Vec<String> = Vec::new();
    items.extend(f.venue.clone().filter(|_| !is_bookish(f)));
    items.extend(f.volume.as_ref().map(|v| format!("vol. {v}")));
    items.extend(f.issue.as_ref().map(|i| format!("no. {i}")));
    items.extend(f.publisher.clone().filter(|_| f.kind == Kind::Book || is_in_book(f)));
    items.extend(real_year(f).map(|y| y.to_string()));
    let label = if f.last_page.is_some() { "pp." } else { "p." };
    items.extend(pages(f, "–").map(|range| format!("{label} {range}")));
    items.extend(f.link.clone());
    if !items.is_empty() {
        w.space().add(items.join(", ")).stop();
    }
}

fn chicago(f: &Facts, w: &mut Writer) {
    let year = real_year(f).map_or_else(|| "n.d.".to_owned(), |y| format!("{y}."));
    let title = |w: &mut Writer| {
        if f.kind == Kind::Book {
            w.add(&f.title).stop();
        } else {
            w.add(quoted(&f.title));
        }
    };
    if !f.names.is_empty() {
        let names: Vec<String> =
            f.names.iter().enumerate().map(|(i, n)| if i == 0 { inverted(n) } else { natural(n) }).collect();
        let n = names.len();
        let authors = if f.more || n > 10 {
            format!("{}, et al.", names[..n.min(7)].join(", "))
        } else if n == 1 {
            names[0].clone()
        } else {
            format!("{}, and {}", names[..n - 1].join(", "), names[n - 1])
        };
        w.add(authors).stop().add(format!(" {year}"));
        if !f.title.is_empty() {
            w.space();
            title(w);
        }
    } else if !f.title.is_empty() {
        title(w);
        w.add(format!(" {year}"));
    } else {
        w.add(year);
    }
    let range = pages(f, "–");
    if f.kind == Kind::Thesis {
        match publisher_of(f) {
            Some(school) => w.add(format!(" PhD diss., {school}")),
            None => w.add(" PhD diss."),
        };
        w.stop();
    } else if f.kind == Kind::Book {
        if let Some(publisher) = &f.publisher {
            w.add(format!(" {publisher}")).stop();
        }
    } else if f.kind == Kind::Preprint {
        w.add(" Preprint");
        if let Some(venue) = &f.venue {
            w.add(format!(", {venue}"));
        }
        w.stop();
    } else if let Some(venue) = f.venue.as_ref().filter(|_| is_in_book(f)) {
        w.add(" In ").add(venue);
        if let Some(range) = &range {
            w.add(format!(", {range}"));
        }
        w.stop();
        if let Some(publisher) = &f.publisher {
            w.add(format!(" {publisher}")).stop();
        }
    } else if let Some(venue) = &f.venue {
        w.add(" ").add(venue);
        if let Some(volume) = &f.volume {
            w.add(format!(" {volume}"));
        }
        if let Some(issue) = &f.issue {
            match &f.volume {
                Some(_) => w.add(format!(" ({issue})")),
                None => w.add(format!(", no. {issue}")),
            };
        }
        if let Some(range) = &range {
            let lead = if f.volume.is_some() || f.issue.is_some() { ": " } else { ", " };
            w.add(lead).add(range);
        }
        w.stop();
    }
    if let Some(link) = &f.link {
        w.add(format!(" {link}")).stop();
    }
}

fn harvard(f: &Facts, w: &mut Writer) {
    let year = format!("({})", year_or(f, "no date"));
    let title = |w: &mut Writer| {
        if is_bookish(f) {
            w.add(&f.title);
        } else {
            w.add(format!("‘{}’", f.title));
        }
    };
    if !f.names.is_empty() {
        let names: Vec<String> = f.names.iter().map(harvard_name).collect();
        let n = names.len();
        let authors = if f.more || n >= 4 {
            format!("{} et al.", names[0])
        } else if n == 1 {
            names[0].clone()
        } else {
            format!("{} and {}", names[..n - 1].join(", "), names[n - 1])
        };
        w.add(authors).add(format!(" {year}"));
        if !f.title.is_empty() {
            w.space();
            title(w);
        }
    } else if !f.title.is_empty() {
        title(w);
        w.add(format!(" {year}"));
    } else {
        w.add(year);
    }
    let lead = if !f.names.is_empty() && !f.title.is_empty() { ", " } else { " " };
    let label = if f.last_page.is_some() { "pp." } else { "p." };
    let pp = pages(f, "–").map(|range| format!("{label} {range}"));
    if is_bookish(f) {
        w.stop();
        if f.kind == Kind::Thesis {
            w.add(" PhD thesis.");
        }
        if let Some(publisher) = publisher_of(f) {
            w.add(format!(" {publisher}")).stop();
        }
    } else if f.kind == Kind::Preprint {
        if let Some(venue) = &f.venue {
            w.add(format!("{lead}{venue}"));
        }
        w.add(" [Preprint].");
    } else if let Some(venue) = f.venue.as_ref().filter(|_| is_in_book(f)) {
        w.add(format!("{lead}in ")).add(venue).stop();
        let tail = f.publisher.iter().chain(&pp).cloned().collect::<Vec<_>>().join(", ");
        if !tail.is_empty() {
            w.add(format!(" {tail}")).stop();
        }
    } else if let Some(venue) = &f.venue {
        w.add(lead).add(venue);
        if let Some(volume) = &f.volume {
            let issue = f.issue.as_ref().map_or_else(String::new, |i| format!("({i})"));
            w.add(format!(", {volume}{issue}"));
        }
        if let Some(pp) = &pp {
            w.add(format!(", {pp}"));
        }
        w.stop();
    } else {
        w.stop();
    }
    if let Some(link) = &f.link {
        w.add(format!(" Available at: {link}")).stop();
    }
}

fn vancouver(f: &Facts, w: &mut Writer) {
    if !f.names.is_empty() {
        let names: Vec<String> = f.names.iter().map(vancouver_name).collect();
        let authors = if f.more || names.len() > 6 {
            format!("{}, et al.", names[..names.len().min(6)].join(", "))
        } else {
            names.join(", ")
        };
        w.add(authors).stop();
    }
    if !f.title.is_empty() {
        w.space().add(&f.title);
        if f.kind == Kind::Preprint {
            w.add(" [Preprint]");
        }
        if f.kind == Kind::Thesis {
            w.add(" [dissertation]");
        }
        w.stop();
    }
    let year = real_year(f);
    let date = year.map_or_else(|| "[date unknown]".to_owned(), |y| y.to_string());
    let publication = |w: &mut Writer, who: Option<&str>| {
        if let Some(who) = who {
            w.space().add(format!("{who}; {date}")).stop();
        } else if year.is_some() {
            w.space().add(&date).stop();
        }
    };
    let range = nlm_pages(f);
    if is_bookish(f) {
        publication(w, publisher_of(f));
    } else if f.kind == Kind::Preprint {
        publication(w, f.venue.as_deref());
    } else if let Some(venue) = f.venue.as_ref().filter(|_| is_in_book(f)) {
        w.space().add(format!("In: {venue}")).stop();
        publication(w, f.publisher.as_deref());
        if let Some(range) = &range {
            w.add(format!(" p. {range}."));
        }
    } else if let Some(venue) = &f.venue {
        w.space().add(venue).stop().add(format!(" {date}"));
        if let Some(volume) = &f.volume {
            w.add(format!(";{volume}"));
        }
        if let Some(issue) = &f.issue {
            match &f.volume {
                Some(_) => w.add(format!("({issue})")),
                None => w.add(format!(";({issue})")),
            };
        }
        if let Some(range) = &range {
            w.add(format!(":{range}"));
        }
        w.stop();
    } else if year.is_some() {
        w.space().add(&date).stop();
    }
    if let Some(doi) = &f.doi {
        w.add(format!(" doi:{doi}")).stop();
    } else if let Some(link) = &f.link {
        w.space().add(format!("Available from: {link}"));
    }
    if let Some(pmid) = &f.pmid {
        w.space().add(format!("PMID: {pmid}."));
    }
}

/// `formatCitation`.
pub fn format(rec: &CiteRecord, style: Style) -> String {
    let (f, mut w) = (facts(rec), Writer::default());
    match style {
        Style::Apa => apa(&f, &mut w),
        Style::Mla => mla(&f, &mut w),
        Style::Chicago => chicago(&f, &mut w),
        Style::Harvard => harvard(&f, &mut w),
        Style::Vancouver => vancouver(&f, &mut w),
    }
    w.0
}

// ── BibTeX ───────────────────────────────────────────────────────────────

fn latex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '{' | '}' | '&' | '%' | '$' | '#' | '_' => out.extend(['\\', c]),
            _ => out.push(c),
        }
    }
    out
}

/// `url` and `doi` are read raw, so only braces and backslashes are percent-encoded.
fn verbatim(text: &str) -> String {
    text.replace('\\', "%5C").replace('{', "%7B").replace('}', "%7D")
}

/// Lower-case ASCII letters and digits only, with accents dropped.
fn fold(text: &str) -> String {
    let plain: String = text.nfkd().filter(|c| c.general_category_group() != GeneralCategoryGroup::Mark).collect();
    let mut out = String::new();
    for c in plain.to_lowercase().chars() {
        match c {
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'ø' => out.push('o'),
            'ł' => out.push('l'),
            'đ' | 'ð' => out.push('d'),
            'þ' => out.push_str("th"),
            'ı' => out.push('i'),
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => out.push(c),
            _ => {}
        }
    }
    out
}

/// First author's family name, year, first word of the title that says something.
fn base_key(f: &Facts) -> String {
    let author = f.names.first().map_or_else(String::new, |n| {
        fold(if n.literal { n.family.split(' ').next().unwrap_or("") } else { &n.family })
    });
    let cut = |c: char| js::is_space(c) || "-‐–—:;,./()[]'\"“”‘’?!".contains(c);
    let word =
        f.title.split(cut).map(fold).find(|t| !t.is_empty() && !["a", "an", "the", "on", "of"].contains(&t.as_str()));
    let year = f.year.map_or_else(String::new, |y| y.to_string());
    let key = format!("{author}{year}{}", word.unwrap_or_default());
    if key.is_empty() { "ref".to_owned() } else { key }
}

/// a, b, … z, aa, ab.
fn key_suffix(mut i: i64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from(b'a' + (i % 26) as u8));
        i = i / 26 - 1;
        if i < 0 {
            break;
        }
    }
    out.iter().rev().collect()
}

fn bib_name(n: &Name) -> String {
    if n.literal || n.given.is_empty() {
        return format!("{{{}}}", latex(&n.family));
    }
    match &n.suffix {
        Some(suffix) => format!("{}, {}, {}", latex(&n.family), latex(suffix), latex(&n.given)),
        None => format!("{}, {}", latex(&n.family), latex(&n.given)),
    }
}

fn bib_entry(f: &Facts, rec: &CiteRecord, key: &str) -> String {
    let kind = match f.kind {
        Kind::Article => "article",
        Kind::Preprint | Kind::Other => "misc",
        Kind::Book => "book",
        Kind::Chapter => "incollection",
        Kind::Paper => "inproceedings",
        Kind::Thesis => "phdthesis",
    };
    let mut fields: Vec<(&str, String)> = Vec::new();
    let mut put = |name, value: Option<String>| {
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            fields.push((name, value));
        }
    };
    if !f.names.is_empty() {
        let mut names: Vec<String> = f.names.iter().map(bib_name).collect();
        if f.more {
            names.push("others".to_owned());
        }
        put("author", Some(names.join(" and ")));
    }
    if !f.title.is_empty() {
        put("title", Some(format!("{{{}}}", latex(&f.title))));
    }
    let venue = f.venue.as_deref().map(latex);
    match kind {
        "article" => put("journal", venue),
        "incollection" | "inproceedings" => put("booktitle", venue),
        "phdthesis" => put("school", publisher_of(f).map(latex)),
        "misc" => put("howpublished", venue),
        _ => {}
    }
    put("year", real_year(f).map(|y| y.to_string()));
    put("volume", f.volume.as_deref().map(latex));
    put("number", f.issue.as_deref().map(latex));
    put("pages", pages(f, "--").as_deref().map(latex));
    if kind != "article" && kind != "phdthesis" {
        put("publisher", f.publisher.as_deref().map(latex));
    }
    if f.kind == Kind::Preprint
        && let Some(arxiv) = f.arxiv.as_deref().filter(|a| !a.is_empty())
    {
        put("eprint", Some(verbatim(arxiv)));
        put("archivePrefix", Some("arXiv".to_owned()));
    }
    put("doi", f.doi.as_deref().map(verbatim));
    // The record's link is the DOI link when there is a DOI, which the doi field already carries.
    if let Some(url) = tidy(rec.url.as_deref()) {
        let same =
            f.doi.as_ref().is_some_and(|doi| url.to_lowercase() == format!("https://doi.org/{doi}").to_lowercase());
        if !same {
            put("url", Some(verbatim(&url)));
        }
    }
    put("note", f.pmid.as_deref().map(|pmid| format!("PMID: {}", latex(pmid))));
    let fields = fields.iter().map(|(k, v)| format!("  {k} = {{{v}}}")).collect::<Vec<_>>().join(",\n");
    format!("@{kind}{{{key},\n{fields}\n}}")
}

pub fn bibtex(records: &[CiteRecord]) -> String {
    let mut used = HashSet::new();
    // How far each repeated key has come, so a library of one paper a thousand times is not a million lookups.
    let mut tried = std::collections::HashMap::new();
    let mut entries = Vec::new();
    for rec in records {
        let f = facts(rec);
        let base = base_key(&f);
        let mut key = base.clone();
        let next = tried.entry(base.clone()).or_insert(0_i64);
        while used.contains(&key) {
            key = format!("{base}{}", key_suffix(*next));
            *next += 1;
        }
        used.insert(key.clone());
        entries.push(bib_entry(&f, rec, &key));
    }
    if entries.is_empty() { String::new() } else { format!("{}\n", entries.join("\n\n")) }
}

// ── RIS ──────────────────────────────────────────────────────────────────

fn ris_record(rec: &CiteRecord) -> String {
    let f = facts(rec);
    let mut lines = Vec::new();
    let mut put = |tag: &str, value: Option<&str>| {
        if let Some(value) = tidy(value) {
            lines.push(format!("{tag}  - {value}"));
        }
    };
    let kind = match f.kind {
        Kind::Article => "JOUR",
        Kind::Preprint => "UNPB",
        Kind::Book => "BOOK",
        Kind::Chapter => "CHAP",
        Kind::Paper => "CPAPER",
        Kind::Thesis => "THES",
        Kind::Other => "GEN",
    };
    put("TY", Some(kind));
    for name in &f.names {
        put("AU", Some(&inverted(name)));
    }
    put("TI", Some(&f.title));
    put("T2", f.venue.as_deref());
    put("PY", real_year(&f).map(|y| y.to_string()).as_deref());
    if let Some([y, m, rest @ ..]) = f.date_parts.as_deref()
        && *y != 0
        && *m != 0
    {
        let day = rest.first().filter(|d| **d != 0).map_or_else(String::new, |d| format!("/{d:02}"));
        put("DA", Some(&format!("{y:04}/{m:02}{day}")));
    }
    put("VL", f.volume.as_deref());
    put("IS", f.issue.as_deref());
    put("SP", f.first_page.as_deref());
    put("EP", f.last_page.as_deref());
    put("PB", f.publisher.as_deref());
    put("DO", f.doi.as_deref());
    put("UR", tidy(rec.url.as_deref()).as_deref().or(f.link.as_deref()));
    put("AN", f.pmid.as_deref());
    put("ID", Some(&rec.id));
    lines.push("ER  - ".to_owned());
    lines.join("\r\n")
}

pub fn ris(records: &[CiteRecord]) -> String {
    records.iter().map(|rec| format!("{}\r\n", ris_record(rec))).collect::<Vec<_>>().join("\r\n")
}

// ── CSL-JSON ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct CslName {
    #[serde(skip_serializing_if = "Option::is_none")]
    family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    given: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suffix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    literal: Option<String>,
}

fn csl_name(n: &Name) -> CslName {
    let literal = n.literal || n.given.is_empty();
    CslName {
        family: (!literal).then(|| n.family.clone()),
        given: (!literal).then(|| n.given.clone()),
        suffix: n.suffix.clone().filter(|_| !literal),
        literal: literal.then(|| n.family.clone()),
    }
}

#[derive(Serialize)]
struct Issued {
    #[serde(rename = "date-parts")]
    date_parts: [Vec<i64>; 1],
}

/// In the order `put` adds them; a thesis has only the last two of the middle group.
#[derive(Serialize)]
struct CslItem {
    id: String,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    author: Vec<CslName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issued: Option<Issued>,
    #[serde(rename = "container-title", skip_serializing_if = "Option::is_none")]
    container: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    volume: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issue: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    publisher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    archive: Option<String>,
    #[serde(rename = "DOI", skip_serializing_if = "Option::is_none")]
    doi: Option<String>,
    #[serde(rename = "URL", skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(rename = "PMID", skip_serializing_if = "Option::is_none")]
    pmid: Option<String>,
    #[serde(rename = "PMCID", skip_serializing_if = "Option::is_none")]
    pmcid: Option<String>,
}

fn csl_item(rec: &CiteRecord) -> CslItem {
    let f = facts(rec);
    let thesis = f.kind == Kind::Thesis;
    let journal = |value: &Option<String>| value.clone().filter(|_| !thesis);
    CslItem {
        id: rec.id.clone(),
        kind: match f.kind {
            Kind::Article => "article-journal",
            Kind::Preprint => "article",
            Kind::Book => "book",
            Kind::Chapter => "chapter",
            Kind::Paper => "paper-conference",
            Kind::Thesis => "thesis",
            Kind::Other => "document",
        },
        title: Some(f.title.clone()).filter(|t| !t.is_empty()),
        author: f.names.iter().map(csl_name).collect(),
        issued: f.date_parts.clone().map(|parts| Issued { date_parts: [parts] }),
        container: journal(&f.venue),
        volume: journal(&f.volume),
        issue: journal(&f.issue),
        page: pages(&f, "-").filter(|_| !thesis),
        publisher: publisher_of(&f).map(str::to_owned),
        archive: thesis_archive(&f).map(str::to_owned),
        doi: f.doi.clone(),
        url: tidy(rec.url.as_deref()).or_else(|| f.link.clone()),
        pmid: f.pmid.clone(),
        pmcid: f.pmcid.clone(),
    }
}

/// `JSON.stringify(items, null, 2)` and a line's end.
pub fn csl_json(records: &[CiteRecord]) -> Result<String, serde_json::Error> {
    let items: Vec<CslItem> = records.iter().map(csl_item).collect();
    Ok(format!("{}\n", serde_json::to_string_pretty(&items)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(raw: &str) -> CiteRecord {
        serde_json::from_str(raw).unwrap()
    }

    const PAPER: &str = r#"{"id":"W1","title":"A <i>study</i> of x","authors":["Jennifer A. Doudna","Charpentier E"],
        "moreAuthors":false,"year":2014,"date":"2014-11-28","type":"article","venue":"Science","publisher":null,
        "biblio":{"volume":"346","issue":"6213","firstPage":"1258096","lastPage":null},
        "ids":{"doi":"10.1126/science.1258096","pmid":"25430774"},"url":"https://doi.org/10.1126/science.1258096"}"#;

    #[test]
    fn writes_each_style() {
        let rec = record(PAPER);
        assert_eq!(
            format(&rec, Style::Apa),
            "Doudna, J. A., & Charpentier, E. (2014). A study of x. Science, 346(6213), 1258096. \
             https://doi.org/10.1126/science.1258096"
        );
        assert_eq!(
            format(&rec, Style::Vancouver),
            "Doudna JA, Charpentier E. A study of x. Science. 2014;346(6213):1258096. \
             doi:10.1126/science.1258096. PMID: 25430774."
        );
    }

    #[test]
    fn keys_and_files() {
        let two = [record(PAPER), record(PAPER)];
        let bib = bibtex(&two);
        assert!(bib.starts_with("@article{doudna2014study,\n  author = {Doudna, Jennifer A. and Charpentier, E.},\n"));
        assert!(bib.contains("@article{doudna2014studya,"));
        assert!(ris(&two).contains("DA  - 2014/11/28\r\n"));
        assert!(csl_json(&two).unwrap().contains("      \"date-parts\": [\n        [\n          2014,"));
        assert_eq!(csl_json(&[]).unwrap(), "[]\n");
    }

    #[test]
    fn cuts_names_and_pages() {
        assert_eq!(apa_name(&split_name("Ludwig van Beethoven")), "van Beethoven, L.");
        assert_eq!(apa_name(&split_name("King, Martin Luther, Jr.")), "King, M. L., Jr.");
        assert!(split_name("The ENCODE Project Consortium").literal);
        assert_eq!(page_range("12 – 19"), Some(("12".into(), "19".into())));
        assert_eq!(page_range("e123"), None);
    }
}
