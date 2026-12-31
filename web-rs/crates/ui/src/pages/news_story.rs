//! A news article written for the site, and a Log (`blog.rs`): its Markdown body with footnotes, glossary links and an outline
//! (`components/reading/ArticleBody.tsx` and `lib/reading/{footnotes,glossary,outline}.ts`, `lib/reading-time.ts`).
//! All of it is in the server's html. `browser/story/` works it: the popovers, the ruler, Listen, the highlights.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use icu_normalizer::DecomposingNormalizerBorrowed;
use leptos::prelude::*;
use regex::{Captures, Regex};
use serde::Deserialize;

use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::markdown::{self, escape};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    id: String,
    term: String,
    aliases: Vec<String>,
    definition: String,
    link_url: Option<String>,
}

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("a constant pattern")
}

macro_rules! patterns {
    ($($name:ident = $source:literal;)*) => {
        $(static $name: LazyLock<Regex> = LazyLock::new(|| pattern($source));)*
    };
}

patterns! {
    FENCED = r"```[\s\S]*?```";
    INLINE_CODE = r"`[^`\n]*`";
    IMAGE = r"!\[[^\]]*\]\([^)]*\)";
    LINK = r"\[([^\]]*)\]\([^)]*\)";
    TAG = r"<[^>]+>";
    URL = r"https?://\S+";
    MARKS = r"[#>*_~|-]+";
    DEFINITION = r"^ {0,3}\[\^([A-Za-z0-9_-]{1,40})\]:[ \t]*(.*)$";
    CONTINUED = r"^(?: {2,}|\t)\S";
    REFERENCE = r"\[\^([A-Za-z0-9_-]{1,40})\]";
    CODE = r"```[\s\S]*?```|~~~[\s\S]*?~~~|`[^`\n]*`";
    OPENS = r"^ {0,3}(```|~~~)";
    HEADING = r"^ {0,3}(#{2,3})[ \t]+(.+?)[ \t]*#*[ \t]*$";
    PICTURE_TEXT = r"!\[([^\]]*)\]\([^)]*\)";
    COMBINING = r"\p{M}+";
    NOT_SLUG = r"[^\p{L}\p{N}]+";
    NOTE_LINK = r##"<a href="#rf-fn-(\d+)-(\d+)"[^>]*>[^<]*</a>"##;
    ATTRIBUTES = r#" (?:class|dir)="[^"]*""#;
    HEADING_TAG = r"<h[23]( |>)";
}

/// Whole minutes to read `source`, at 230 words or 400 Chinese, Japanese or Korean characters a minute.
pub fn minutes(source: &str) -> usize {
    let cjk = |c: char| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}');
    let mut text = FENCED.replace_all(source, " ").into_owned();
    for (skip, with) in [(&INLINE_CODE, " "), (&IMAGE, " "), (&LINK, "$1"), (&TAG, " "), (&URL, " "), (&MARKS, " ")] {
        text = skip.replace_all(&text, with).into_owned();
    }
    let characters = text.chars().filter(|&c| cjk(c)).count();
    let words = text.split(|c: char| c.is_whitespace() || cjk(c)).filter(|w| w.chars().any(char::is_alphanumeric));
    let words = words.count();
    if words == 0 && characters == 0 {
        return 0;
    }
    (words as f64 / 230.0 + characters as f64 / 400.0).ceil().max(1.0) as usize
}

struct Note {
    index: usize,
    text: String,
}

/// Lifts the `[^1]: text` lines out and turns each reference into a link whose address says which note and which time.
fn footnotes(source: &str) -> (String, Vec<Note>) {
    let unchanged = || (source.to_owned(), Vec::new());
    if !source.contains("[^") {
        return unchanged();
    }
    let lines: Vec<&str> = source.split('\n').collect();
    let mut definitions: HashMap<&str, String> = HashMap::new();
    let mut kept = Vec::new();
    let mut fence: Option<&str> = None;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        at += 1;
        if let Some(mark) = OPENS.captures(line).map(|c| c.get(1).map_or("", |m| m.as_str())) {
            match fence {
                None => fence = Some(mark),
                Some(open) if open == mark => fence = None,
                Some(_) => {}
            }
            kept.push(line);
            continue;
        }
        let Some(found) = fence.is_none().then(|| DEFINITION.captures(line)).flatten() else {
            kept.push(line);
            continue;
        };
        let (_, [label, first]) = found.extract();
        let mut text = first.to_owned();
        while at < lines.len() && CONTINUED.is_match(lines[at]) {
            text.push(' ');
            text.push_str(lines[at].trim());
            at += 1;
        }
        definitions.insert(label, text.trim().to_owned());
    }
    if definitions.is_empty() {
        return unchanged();
    }
    let mut order: HashMap<String, (usize, usize)> = HashMap::new();
    let mut notes = Vec::new();
    let mut rewrite = |part: &str| {
        REFERENCE
            .replace_all(part, |found: &Captures| {
                let whole = found.get(0).expect("the whole match");
                let label = &found[1];
                let (Some(text), false) = (definitions.get(label), part[whole.end()..].starts_with(':')) else {
                    return whole.as_str().to_owned();
                };
                let next = order.len() + 1;
                let (index, seen) = order.entry(label.to_owned()).or_insert((next, 0));
                if *seen == 0 {
                    notes.push(Note { index: *index, text: text.clone() });
                }
                *seen += 1;
                format!("[{index}](#rf-fn-{index}-{seen})")
            })
            .into_owned()
    };
    let joined = kept.join("\n");
    let mut body = String::new();
    let mut done = 0;
    for code in CODE.find_iter(&joined) {
        body += &rewrite(&joined[done..code.start()]);
        body += code.as_str();
        done = code.end();
    }
    body += &rewrite(&joined[done..]);
    (body, notes)
}

pub struct Section {
    pub(super) id: String,
    pub(super) text: String,
    pub(super) level: usize,
}

fn slug(text: &str) -> String {
    let apart = DecomposingNormalizerBorrowed::new_nfkd().normalize(text);
    let plain = COMBINING.replace_all(&apart, "").to_lowercase();
    let slug = NOT_SLUG.replace_all(&plain, "-");
    let slug = slug.trim_matches('-');
    if slug.is_empty() { "section".to_owned() } else { slug.to_owned() }
}

/// The `##` and `###` headings of the source, each with its id.
pub fn outline(source: &str) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut fence: Option<&str> = None;
    for line in source.split('\n') {
        if let Some(found) = OPENS.captures(line) {
            let mark = found.get(1).map_or("", |m| m.as_str());
            match fence {
                None => fence = Some(mark),
                Some(open) if open == mark => fence = None,
                Some(_) => {}
            }
            continue;
        }
        let Some(found) = fence.is_none().then(|| HEADING.captures(line)).flatten() else { continue };
        let mut text = found[2].to_owned();
        for (skip, with) in [(&PICTURE_TEXT, "$1"), (&LINK, "$1"), (&TAG, "")] {
            text = skip.replace_all(&text, with).into_owned();
        }
        text.retain(|c| !matches!(c, '`' | '*' | '_' | '~'));
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            continue;
        }
        let base = slug(&text);
        let before = seen.entry(base.clone()).or_insert(0);
        let id = if *before == 0 { base } else { format!("{base}-{}", *before + 1) };
        *before += 1;
        sections.push(Section { id, text, level: found[1].len() });
    }
    sections
}

/// Gives the drawn headings the outline's ids, when there are as many of one as of the other.
fn identify(html: &str, sections: &[Section]) -> Option<String> {
    let found: Vec<_> = HEADING_TAG.find_iter(html).collect();
    if found.len() != sections.len() {
        return None;
    }
    let mut out = String::new();
    let mut done = 0;
    for (tag, section) in found.iter().zip(sections) {
        // After `<h2`.
        let at = tag.start() + 3;
        out += &html[done..at];
        out += &format!(r#" id="{}""#, escape(&section.id));
        done = at;
    }
    out += &html[done..];
    Some(out)
}

fn normal(phrase: &str) -> String {
    phrase.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Links the first mention of each known term, outside links, code and headings. `label` names a term's panel,
/// with `{{term}}` for the term.
fn glossary(html: &str, terms: &[Term], label: &str) -> String {
    let mut known: HashMap<String, &Term> = HashMap::new();
    for term in terms {
        for phrase in std::iter::once(&term.term).chain(&term.aliases) {
            let key = normal(&escape(phrase));
            if key.chars().count() >= 2 {
                known.entry(key).or_insert(term);
            }
        }
    }
    if known.is_empty() {
        return html.to_owned();
    }
    // Longest first, so "Lunar Court" wins over "Lunar"; the character after it is part of the match, so that a
    // shorter one is still tried where the longer one runs into a word.
    let mut phrases: Vec<&String> = known.keys().collect();
    phrases.sort_by_key(|phrase| (std::cmp::Reverse(phrase.len()), phrase.as_str()));
    let either: Vec<String> = phrases.iter().map(|p| regex::escape(p).replace(' ', r"\s+")).collect();
    let Ok(matcher) = Regex::new(&format!(r"(?i)({})(?:[^\p{{L}}\p{{N}}_]|$)", either.join("|"))) else {
        return html.to_owned();
    };

    let mut seen: HashSet<&str> = HashSet::new();
    let mut out = String::new();
    // How deep inside an element nothing is linked in.
    let mut skipped = 0;
    let mut rest = html;
    while !rest.is_empty() {
        if rest.starts_with('<') {
            let end = rest.find('>').map_or(rest.len(), |at| at + 1);
            let tag = &rest[..end];
            let name: String =
                tag.trim_start_matches(['<', '/']).chars().take_while(char::is_ascii_alphanumeric).collect();
            if matches!(name.as_str(), "a" | "code" | "pre" | "button" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                if tag.starts_with("</") {
                    skipped -= i32::from(skipped > 0);
                } else {
                    skipped += 1;
                }
            }
            out += tag;
            rest = &rest[end..];
            continue;
        }
        let end = rest.find('<').unwrap_or(rest.len());
        let text = &rest[..end];
        rest = &rest[end..];
        if skipped > 0 {
            out += text;
            continue;
        }
        let (mut done, mut from) = (0, 0);
        while let Some(found) = matcher.captures_at(text, from) {
            let Some(words) = found.get(1) else { break };
            let before = &text[..words.start()];
            let in_word = before.chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
            // `&amp;` holds a word that nobody wrote.
            let in_entity = before.rfind('&').is_some_and(|at| !before[at..].contains([';', ' ']));
            if in_word || in_entity {
                from = words.start() + text[words.start()..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            from = words.end();
            let Some(term) = known.get(&normal(words.as_str())).filter(|t| seen.insert(t.id.as_str())) else {
                continue;
            };
            let named = label.replace("{{term}}", &term.term);
            out += &text[done..words.start()];
            out += &format!(
                r#"<button type="button" class="rf-term" aria-expanded="false" aria-haspopup="dialog" data-label="{}" data-name="{}" data-definition="{}" data-link="{}">{}</button>"#,
                escape(&named),
                escape(&term.term),
                escape(&term.definition),
                escape(term.link_url.as_deref().unwrap_or("")),
                words.as_str(),
            );
            done = words.end();
        }
        out += &text[done..];
    }
    out
}

/// A note's own Markdown, as a run of words: no paragraph around it and no classes.
fn note_html(text: &str) -> String {
    let html = ATTRIBUTES.replace_all(&markdown::render(text), "").into_owned();
    let html = html.trim();
    let html = html.strip_prefix("<p>").and_then(|h| h.strip_suffix("</p>")).unwrap_or(html);
    html.to_owned()
}

/// The article's html, and the outline that links into it.
pub(super) fn article(source: &str, terms: &[Term]) -> (String, Vec<Section>) {
    let t = use_t("f-reading");
    let (body, notes) = footnotes(source);
    let mut sections = outline(&body);
    let mut html = glossary(&markdown::render(&body), terms, t.s("glossary-term", "Glossary: {{term}}"));
    match identify(&html, &sections) {
        Some(marked) => html = marked,
        None => sections.clear(),
    }
    let drawn: HashMap<usize, String> = notes.iter().map(|n| (n.index, note_html(&n.text))).collect();
    html = NOTE_LINK
        .replace_all(&html, |found: &Captures| {
            let (Ok(index), Ok(time)) = (found[1].parse::<usize>(), found[2].parse::<usize>()) else {
                return found[0].to_owned();
            };
            let Some(text) = drawn.get(&index) else { return found[0].to_owned() };
            let label = escape(&t.with("footnote-n", "Footnote {{n}}", &[("n", &index)]));
            let side = if time == 1 {
                format!(
                    r#"<span class="rf-sn" role="note" id="rf-fn-{index}"><span class="rf-sn__n" aria-hidden="true">{index}</span>{text}</span>"#
                )
            } else {
                String::new()
            };
            format!(
                r##"<span class="rf-fn" data-rf-skip=""><a id="rf-ref-{index}-{time}" href="#rf-fnl-{index}" class="rf-fn__ref" aria-label="{label}" aria-expanded="false">{index}</a>{side}</span>"##
            )
        })
        .into_owned();
    if !notes.is_empty() {
        let back = escape(t.s("back-to-text", "Back to the text"));
        html += &format!(
            r#"<section class="rf-footnotes" data-rf-skip="" aria-label="{}"><ol>"#,
            escape(t.s("footnotes", "Footnotes"))
        );
        for note in &notes {
            let (index, text) = (note.index, &drawn[&note.index]);
            html += &format!(
                r##"<li id="rf-fnl-{index}">{text} <a href="#rf-ref-{index}-1" aria-label="{back}">↩</a></li>"##
            );
        }
        html += "</ol></section>";
    }
    (html, sections)
}

/// The strip above the article, the outline, and the article itself (`ReadingToolbar`, `ArticleOutline`, `ArticleBody`).
/// `tools` is the widget that anchors highlights and reads aloud.
pub fn body(slug: &str, source: &str, terms: &[Term], tools: String) -> impl IntoView + use<> {
    let t = use_t("f-reading");
    let (html, sections) = article(source, terms);
    let title = t.s("outline-title", "Contents");
    view! {
        <div data-rf-tools=tools>
            <div
                data-rf-skip=""
                class="np-tools mb-6 flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-2 text-sm text-site-text-muted pointer-coarse:min-h-11"
            >
                <span class="inline-flex flex-wrap items-center gap-x-2 gap-y-1">
                    <span class="inline-flex shrink-0">
                        <button
                            type="button"
                            role="switch"
                            aria-checked="false"
                            data-state="unchecked"
                            data-slot="switch"
                            class=switch_class(false)
                            aria-labelledby="rf-ruler-label"
                            aria-describedby="rf-ruler-hint"
                            data-ruler=""
                        >
                            <span
                                data-slot="switch-thumb"
                                data-state="unchecked"
                                class=thumb_class(false)
                            ></span>
                        </button>
                    </span>
                    <span id="rf-ruler-label">{t.s("ruler-label", "Reading ruler")}</span>
                    <span id="rf-ruler-hint" class="sr-only">
                        {t
                            .s(
                                "ruler-hint",
                                "Dims everything except a line of text. Move it with the up and down arrow keys.",
                            )}
                    </span>
                    <span data-listen=""></span>
                </span>
                <a href="/library?view=reading&tab=highlights" class="text-site-accent underline-offset-4 hover:underline">
                    {t.s("my-highlights-link", "My highlights")}
                </a>
            </div>
            {(sections.len() >= 3)
                .then(|| {
                    view! {
                        <details data-rf-skip="" class="mb-6 border-y border-site-border text-sm">
                            <summary class="flex min-h-11 cursor-pointer list-none items-center gap-2 px-4 py-2 font-semibold text-site-text">
                                {icon(Icon::ListTree, "size-4 text-site-text-muted")}
                                {title}
                                <span class="text-site-text-muted">{format!("({})", sections.len())}</span>
                            </summary>
                            <nav aria-label=title class="px-2 pb-2">
                                <ol class="m-0 list-none p-0">
                                    {sections
                                        .into_iter()
                                        .map(|section| {
                                            let class = if section.level == 3 {
                                                "flex min-h-11 items-center rounded-site-sm px-2 py-2 text-site-text-muted hover:text-site-text ps-6"
                                            } else {
                                                "flex min-h-11 items-center rounded-site-sm px-2 py-2 text-site-text-muted hover:text-site-text"
                                            };
                                            view! {
                                                <li>
                                                    <a href=format!("#{}", section.id) class=class>
                                                        {section.text}
                                                    </a>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ol>
                            </nav>
                        </details>
                    }
                })}
            <div
                class="rf-article spine break-words"
                data-rf-doc=format!("news:{slug}")
                data-sidenotes="off"
                inner_html=html
            ></div>
            <div data-reading-tools=""></div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_numbered_by_first_mention_and_code_is_left_alone() {
        let (body, notes) = footnotes("a[^b] `[^b]` c[^a] d[^b] e[^none]\n\n[^a]: One\n  more\n[^b]: Two\n");
        assert!(body.contains("a[1](#rf-fn-1-1) `[^b]` c[2](#rf-fn-2-1) d[1](#rf-fn-1-2) e[^none]"));
        assert_eq!(notes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["Two", "One more"]);
    }

    #[test]
    fn headings_get_ids_as_react_slugs_them() {
        let found = outline("## Café *au* lait\n```\n## no\n```\n### [Two](/x) ##\n## Café au lait\n");
        let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["cafe-au-lait", "two", "cafe-au-lait-2"]);
    }

    #[test]
    fn a_term_is_linked_once_outside_links_and_words() {
        let term = |name: &str| Term {
            id: name.to_owned(),
            term: name.to_owned(),
            aliases: Vec::new(),
            definition: "d".to_owned(),
            link_url: None,
        };
        let terms = [term("Lunar"), term("Lunar Court"), term("amp")];
        let html = glossary("<p><a>lunar</a> Lunar Courtiers &amp; Lunar  Court, lunar court</p>", &terms, "{{term}}");
        assert_eq!(html.matches("<button").count(), 2);
        assert!(html.contains(">Lunar</button> Courtiers &amp; <button") && html.contains(">Lunar  Court</button>"));
    }

    #[test]
    fn reading_time_counts_words_and_characters() {
        assert_eq!(minutes(""), 0);
        assert_eq!(minutes("one two"), 1);
        assert_eq!(minutes(&"word ".repeat(231)), 2);
    }
}
