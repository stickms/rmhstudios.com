//! A post's words (`components/feed/RMHarkContent.tsx`, `lib/feed/first-link.ts`, `components/ui/TwemojiProvider.tsx`):
//! spoilers, inline markdown, mentions, hashtags, links and emoji. The patterns are React's, with JavaScript's ASCII
//! `\w` written `(?-u:\w)`.

use std::sync::LazyLock;

use leptos::prelude::*;
use regex::Regex;

use crate::link::{link_state, localized};

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("a constant pattern")
}

static TOKEN: LazyLock<Regex> = LazyLock::new(|| pattern(r#"@(?-u:\w)+|#(?-u:\w)+|(?i:https?)://[^\s<>"']+"#));
static SPOILER: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)\|\|(.+?)\|\|"));
static MARKDOWN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\*\*([^*]+?)\*\*|~~([^~]+?)~~|\*([^*\s][^*]*?)\*|_([^_\s][^_]*?)_"));
static URL: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?i)https?://[^\s<>"']+"#));
static EMOJI: LazyLock<Regex> = LazyLock::new(|| pattern(include_str!("emoji.regex")));

/// The first link of `text`, without the punctuation a sentence leaves on it. A closing bracket stays when the link
/// opened one itself.
pub fn first_url(text: &str) -> Option<&str> {
    let mut url = URL.find(text)?.as_str();
    while let Some(last) = url.chars().last() {
        let open = match last {
            ')' => Some('('),
            ']' => Some('['),
            _ => None,
        };
        let stray = ".,;:!?'\"".contains(last)
            || open.is_some_and(|open| url.matches(open).count() < url.matches(last).count());
        if !stray {
            break;
        }
        url = &url[..url.len() - last.len_utf8()];
    }
    (url.len() > "https://".len()).then_some(url)
}

/// `text` without a lone link that ends it: the card below carries it.
pub fn without_link<'a>(text: &'a str, url: &str) -> &'a str {
    let trimmed = text.trim_end();
    match trimmed.strip_suffix(url) {
        Some(head) if !URL.is_match(head) => head.trim_end(),
        _ => text,
    }
}

#[derive(Debug, PartialEq)]
pub enum Node {
    Text(String),
    /// A `<span>`: React wraps every plain run in one.
    Span(Vec<Node>),
    Mention(String),
    Tag(String),
    Url(String),
    Strong(Vec<Node>),
    Del(Vec<Node>),
    Em(Vec<Node>),
    Spoiler(Vec<Node>),
}

fn tokens(text: &str) -> Vec<Node> {
    let found: Vec<_> = TOKEN.find_iter(text).collect();
    if found.is_empty() {
        return vec![Node::Text(text.to_owned())];
    }
    let plain = |part: &str| Node::Span(vec![Node::Text(part.to_owned())]);
    let (mut out, mut at) = (Vec::new(), 0);
    for token in found {
        out.push(plain(&text[at..token.start()]));
        let part = token.as_str().to_owned();
        out.push(match part.as_bytes()[0] {
            b'@' => Node::Mention(part),
            b'#' => Node::Tag(part),
            _ => Node::Url(part),
        });
        at = token.end();
    }
    out.push(plain(&text[at..]));
    out
}

fn inline(mut rest: &str) -> Vec<Node> {
    let mut out = Vec::new();
    while !rest.is_empty() {
        let Some(found) = MARKDOWN.captures(rest) else {
            out.push(Node::Span(tokens(rest)));
            break;
        };
        let whole = found.get_match();
        if whole.start() > 0 {
            out.push(Node::Span(tokens(&rest[..whole.start()])));
        }
        out.push(match (found.get(1), found.get(2), found.get(3).or(found.get(4))) {
            (Some(bold), ..) => Node::Strong(inline(bold.as_str())),
            (_, Some(struck), _) => Node::Del(inline(struck.as_str())),
            (.., italic) => Node::Em(inline(italic.map_or("", |m| m.as_str()))),
        });
        rest = &rest[whole.end()..];
    }
    out
}

pub fn parse(text: &str) -> Vec<Node> {
    let (mut out, mut last) = (Vec::new(), 0);
    for found in SPOILER.captures_iter(text) {
        let whole = found.get_match();
        if whole.start() > last {
            out.push(Node::Span(inline(&text[last..whole.start()])));
        }
        out.push(Node::Spoiler(inline(found.get(1).map_or("", |m| m.as_str()))));
        last = whole.end();
    }
    if last < text.len() {
        out.push(Node::Span(inline(&text[last..])));
    }
    out
}

pub(super) const EMOJI_BASE: &str = "https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.2/assets/svg/";

/// The picture's file name for an emoji, as twemoji's `grabTheRightIcon` names it. None stays the reader's own glyph.
pub(super) fn emoji_file(glyph: &str) -> Option<String> {
    let joined = glyph.contains('\u{200d}');
    let name = glyph
        .chars()
        .filter(|c| joined || *c != '\u{fe0f}')
        .map(|c| format!("{:x}", u32::from(c)))
        .collect::<Vec<_>>()
        .join("-");
    // The arrows of formulas look wrong as pictures (`SKIP`).
    (!name.is_empty() && name != "21aa" && name != "21a9").then_some(name)
}

/// A member's words with their emoji as pictures.
pub fn emoji(text: &str) -> AnyView {
    let mut parts = Vec::new();
    let mut at = 0;
    for found in EMOJI.find_iter(text) {
        // U+FE0E asks for the text form.
        if text[found.end()..].starts_with('\u{fe0e}') {
            continue;
        }
        let Some(file) = emoji_file(found.as_str()) else { continue };
        if found.start() > at {
            parts.push(text[at..found.start()].to_owned().into_any());
        }
        at = found.end();
        parts.push(
            view! {
                <img
                    class="emoji"
                    draggable="false"
                    alt=found.as_str().to_owned()
                    src=[EMOJI_BASE, &file, ".svg"].concat()
                    loading="lazy"
                    decoding="async"
                />
            }
            .into_any(),
        );
    }
    if parts.is_empty() {
        // Leptos writes a space for an empty string, which would show.
        return if text.is_empty() { ().into_any() } else { text.to_owned().into_any() };
    }
    if at < text.len() {
        parts.push(text[at..].to_owned().into_any());
    }
    parts.into_any()
}

fn page_link(to: &str, class: &'static str, words: String) -> AnyView {
    let (class, status) = link_state(to, class);
    view! {
        <a class=class href=localized(to) data-status=status aria-current=status.map(|_| "page")>
            {words}
        </a>
    }
    .into_any()
}

fn nodes(list: Vec<Node>, reveal: &'static str) -> AnyView {
    list.into_iter().map(|node| draw(node, reveal)).collect::<Vec<_>>().into_any()
}

fn draw(node: Node, reveal: &'static str) -> AnyView {
    match node {
        Node::Text(text) => emoji(&text),
        Node::Span(inner) => view! { <span>{nodes(inner, reveal)}</span> }.into_any(),
        Node::Mention(part) => page_link(
            &["/u/", &part[1..]].concat(),
            "hit-slop text-site-accent hover:text-site-accent hover:underline",
            part,
        ),
        Node::Tag(part) => page_link(
            &["/tag/", &part[1..]].concat(),
            "hit-slop text-site-accent hover:text-site-accent hover:underline font-medium",
            part,
        ),
        // The browser sends a host that cannot be read through `/out`, as `useSafeHref` does.
        Node::Url(url) => view! {
            <a href=url.clone() target="_blank" rel="noopener noreferrer" class="text-site-accent hover:underline break-all">
                {url.clone()}
            </a>
        }
        .into_any(),
        Node::Strong(inner) => view! { <strong class="font-semibold">{nodes(inner, reveal)}</strong> }.into_any(),
        Node::Del(inner) => view! { <del>{nodes(inner, reveal)}</del> }.into_any(),
        Node::Em(inner) => view! { <em class="italic">{nodes(inner, reveal)}</em> }.into_any(),
        Node::Spoiler(inner) => {
            let revealed = crate::i18n::use_t("feed").s("spoiler-revealed", "Spoiler revealed");
            view! {
                <span
                    role="button"
                    tabindex="0"
                    aria-label=reveal
                    data-spoiler=revealed
                    class="cursor-pointer select-none rounded bg-site-text/15 px-0.5 text-transparent transition-colors hover:bg-site-text/25 [filter:blur(4px)]"
                >
                    {nodes(inner, reveal)}
                </span>
            }
            .into_any()
        }
    }
}

/// `RMHarkContent`.
pub fn content(text: &str, class: &'static str) -> AnyView {
    let reveal = crate::i18n::use_t("feed").s("reveal-spoiler", "Reveal spoiler");
    view! { <p dir="auto" class=class>{nodes(parse(text), reveal)}</p> }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(inner: Vec<Node>) -> Node {
        Node::Span(inner)
    }
    fn text(t: &str) -> Node {
        Node::Text(t.to_owned())
    }

    #[test]
    fn the_first_link_loses_the_sentence_around_it() {
        for (said, link) in [
            ("see https://a.com/x.", "https://a.com/x"),
            ("(https://a.com/x)", "https://a.com/x"),
            ("https://en.wikipedia.org/wiki/A_(b)", "https://en.wikipedia.org/wiki/A_(b)"),
            ("HTTPS://A.com/?q=1!", "HTTPS://A.com/?q=1"),
        ] {
            assert_eq!(first_url(said), Some(link), "{said}");
        }
        assert_eq!(first_url("https://"), None);
        assert_eq!(first_url("none here"), None);
    }

    #[test]
    fn only_a_lone_link_at_the_end_leaves_the_text() {
        assert_eq!(without_link("read https://a.com/x ", "https://a.com/x"), "read");
        assert_eq!(without_link("https://a.com/x", "https://a.com/x"), "");
        assert_eq!(without_link("https://a.com/x is good", "https://a.com/x"), "https://a.com/x is good");
        let two = "https://b.com and https://a.com";
        assert_eq!(without_link(two, "https://a.com"), two);
    }

    #[test]
    fn words_are_read_as_react_reads_them() {
        assert_eq!(parse("plain"), vec![span(vec![span(vec![text("plain")])])]);
        assert_eq!(
            parse("hi @amy!"),
            vec![span(vec![span(vec![
                span(vec![text("hi ")]),
                Node::Mention("@amy".to_owned()),
                span(vec![text("!")]),
            ])])],
        );
        assert_eq!(parse("||**x**||"), vec![Node::Spoiler(vec![Node::Strong(vec![span(vec![text("x")])])])],);
        // As React does, an underscore in a handle opens italics.
        assert!(matches!(&parse("@a_b and #c_d")[0], Node::Span(n) if matches!(n[1], Node::Em(_))));
    }

    #[test]
    fn emoji_are_named_as_twemoji_names_them() {
        let found = |said: &str| EMOJI.find_iter(said).filter_map(|m| emoji_file(m.as_str())).collect::<Vec<_>>();
        assert_eq!(found("😀 ❤️ ©️ ©"), ["1f600", "2764", "a9"]);
        assert_eq!(found("👨‍👩‍👧 🇺🇸 1️⃣"), ["1f468-200d-1f469-200d-1f467", "1f1fa-1f1f8", "31-20e3"]);
        assert_eq!(found("a1 # ↩"), [""; 0]);
    }
}
