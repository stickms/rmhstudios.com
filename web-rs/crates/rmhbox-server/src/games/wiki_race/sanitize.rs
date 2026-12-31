//! `lib/rmhbox/wiki-race/sanitize.ts`, with the part of node-html-parser it stands on. What comes out is built from the
//! tree, never copied from the page: only the tags and attributes named here, every text and value escaped again.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use super::pattern::{CDATA, MARKUP};

const TEXT_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "header",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "hgroup",
    "main",
    "section",
    "blockquote",
    "dd",
    "div",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "ul",
    "a",
    "abbr",
    "b",
    "bdi",
    "bdo",
    "br",
    "cite",
    "code",
    "data",
    "dfn",
    "em",
    "i",
    "kbd",
    "mark",
    "q",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "s",
    "samp",
    "small",
    "span",
    "strong",
    "sub",
    "sup",
    "time",
    "u",
    "var",
    "wbr",
    "caption",
    "col",
    "colgroup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "tr",
    "img",
];
const VOID_TAGS: &[&str] = &["br", "hr", "img", "wbr", "col"];
/// Dropped together with their content.
const DROPPED: &[&str] = &["script", "style", "textarea", "option", "noscript", "nav", "footer"];
/// What the parser takes to have no content.
const PARSER_VOID: &[&str] =
    &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];

fn allowed(tag: &str) -> &'static [&'static str] {
    match tag {
        "a" => &["data-wiki-target", "class"],
        "img" => &["src", "alt", "width", "height"],
        "span" => &["class"],
        "td" | "th" => &["colspan", "rowspan"],
        _ => &[],
    }
}

/// Deeper than any article, and shallow enough to walk on a thread's stack.
const DEPTH: usize = 512;
/// Larger than any article.
pub const MOST: usize = 8 << 20;

#[allow(clippy::expect_used)]
static PLAIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(MARKUP).expect("the pattern compiles"));
#[allow(clippy::expect_used)]
static WITH_CDATA: LazyLock<Regex> = LazyLock::new(|| {
    let at = MARKUP.find("<(\\/?)").expect("the pattern has a tag");
    let pattern = [&MARKUP[..at], CDATA, &MARKUP[at..]].concat();
    Regex::new(&pattern).expect("the pattern compiles")
});
#[allow(clippy::expect_used)]
static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(=[^\t\n\x0C\r />=]*|[^\t\n\x0C\r />=]+)(?:[\t\n\x0C\r ]*=[\t\n\x0C\r ]*((?:'[^']*')|(?:"[^"]*")|[^\t\n\x0C\r ]*))?"#)
        .expect("the pattern compiles")
});

enum Kind {
    Text(String),
    Element { tag: String, attributes: String },
}

struct Node {
    kind: Kind,
    parent: Option<usize>,
    children: Vec<usize>,
}

pub struct Tree {
    nodes: Vec<Node>,
    /// Nested past [`DEPTH`]: given up, before the mending of unclosed tags takes the square of their number.
    too_deep: bool,
}

impl Tree {
    fn add(&mut self, parent: usize, kind: Kind) -> usize {
        let at = self.nodes.len();
        self.nodes.push(Node { kind, parent: Some(parent), children: Vec::new() });
        self.nodes[parent].children.push(at);
        at
    }

    fn tag(&self, at: usize) -> &str {
        match &self.nodes[at].kind {
            Kind::Element { tag, .. } => tag,
            Kind::Text(_) => "",
        }
    }
}

/// Is `tag` one of `names`, written all small or all capital, as the parser's tables list them.
fn one_of(tag: &str, names: &[&str]) -> bool {
    names.iter().any(|n| tag == *n || tag == n.to_ascii_uppercase())
}

fn closed_by_opening(open: &str, next: &str) -> bool {
    const PARAGRAPH: &[&str] = &[
        "address",
        "article",
        "aside",
        "blockquote",
        "details",
        "dialog",
        "div",
        "dl",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "header",
        "hgroup",
        "hr",
        "main",
        "menu",
        "nav",
        "ol",
        "p",
        "pre",
        "search",
        "section",
        "ul",
        "li",
        "dt",
        "dd",
        "center",
        "dir",
        "listing",
        "plaintext",
        "summary",
        "xmp",
    ];
    const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];
    const ROWS: &[&str] = &["tr", "tbody", "tfoot"];
    const CELLS: &[&str] = &["td", "th", "tr", "tbody", "tfoot"];
    let is = |a: &str, b: &str| open == a || open == b;
    let names: &[&str] = if is("li", "LI") {
        &["li"]
    } else if is("p", "P") {
        PARAGRAPH
    } else if is("b", "B") {
        &["div"]
    } else if is("td", "TD") || is("th", "TH") {
        CELLS
    } else if is("tr", "TR") {
        ROWS
    } else if is("thead", "THEAD") || is("tbody", "TBODY") {
        &["tbody", "tfoot"]
    } else if one_of(open, HEADINGS) {
        HEADINGS
    } else if is("dt", "DT") || is("dd", "DD") {
        &["dt", "dd"]
    } else if is("option", "OPTION") {
        &["option", "optgroup"]
    } else if is("optgroup", "OPTGROUP") {
        &["optgroup"]
    } else if is("rt", "RT") || is("rp", "RP") {
        &["rt", "rp"]
    } else {
        &[]
    };
    one_of(next, names)
}

/// `open` is the parent's tag in capitals.
fn closed_by_closing(open: &str, closing: &str) -> bool {
    const TABLE: &[&str] = &["tr", "table", "thead", "tbody", "tfoot"];
    let names: &[&str] = match open {
        "LI" => &["ul", "ol"],
        "A" | "B" | "I" | "P" => &["div"],
        "TD" | "TH" => TABLE,
        "TR" => &["table", "thead", "tbody", "tfoot"],
        "TBODY" | "TFOOT" => &["table"],
        "DT" | "DD" => &["dl", "body", "html"],
        "OPTION" => &["select", "optgroup", "datalist"],
        "OPTGROUP" => &["select"],
        "RT" | "RP" => &["ruby"],
        _ => &[],
    };
    one_of(closing, names)
}

fn ends_unquoted(attributes: &str) -> bool {
    let Some(last) = ATTRIBUTE.captures_iter(attributes).last() else { return false };
    let whole = last.get(0).is_some_and(|m| m.end() == attributes.len());
    whole && last.get(2).is_some_and(|v| !v.as_str().starts_with(['\'', '"']))
}

/// `parse(html, { comment: false, blockTextElements: {} })`.
pub fn parse(html: &str) -> Tree {
    const FRAME: &str = "documentfragmentcontainer";
    let has_cdata = html.contains("<![CDATA[");
    let mut pattern: &Regex = if has_cdata { &WITH_CDATA } else { &PLAIN };
    let data = format!("<{FRAME}>{html}</{FRAME}>");
    let data_end = data.len() - (FRAME.len() + 3);
    let root = Node {
        kind: Kind::Element { tag: String::new(), attributes: String::new() },
        parent: None,
        children: Vec::new(),
    };
    let mut tree = Tree { nodes: vec![root], too_deep: false };
    let mut stack: Vec<usize> = vec![0];
    let mut current = 0;
    let mut last_text: Option<usize> = None;
    let mut from = 0;
    while from <= data.len() {
        let Some(found) = pattern.captures_at(&data, from) else { break };
        let Some(whole) = found.get(0) else { break };
        let (start, end) = (whole.start(), whole.end());
        from = end;
        let matched = whole.as_str();
        // A CDATA section that never ends is not one: read on from inside it, without them.
        if end == data.len() && matched.starts_with("<![CDATA[") {
            pattern = &PLAIN;
            from = start + 1;
            continue;
        }
        let mut leading = found.get(1).is_some_and(|m| !m.as_str().is_empty());
        let tag = found.get(2).map_or("", |m| m.as_str());
        let mut attributes = found.get(3).map_or("", |m| m.as_str()).to_owned();
        let mut closing = found.get(4).is_some_and(|m| !m.as_str().is_empty());
        if closing
            && !leading
            && !PARSER_VOID.iter().any(|v| tag == *v || tag == v.to_ascii_uppercase())
            && ends_unquoted(&attributes)
        {
            attributes.push('/');
            closing = false;
        }
        if let Some(last) = last_text
            && last < start
        {
            tree.add(current, Kind::Text(data[last..start].to_owned()));
        }
        last_text = Some(end);
        if has_cdata && matched.starts_with("<![CDATA[") {
            tree.add(current, Kind::Text(matched.to_owned()));
            continue;
        }
        if tag == FRAME || matched.as_bytes().get(1) == Some(&b'!') {
            continue;
        }
        if !leading {
            if !closing {
                while current != 0 && closed_by_opening(tree.tag(current), tag) {
                    stack.pop();
                    current = stack.last().copied().unwrap_or(0);
                }
            }
            let rest = attributes.get(attributes.chars().next().map_or(0, char::len_utf8)..).unwrap_or("");
            current = tree.add(current, Kind::Element { tag: tag.to_owned(), attributes: rest.to_owned() });
            stack.push(current);
            if stack.len() > DEPTH {
                tree.too_deep = true;
                return tree;
            }
            if tag.eq_ignore_ascii_case("plaintext") {
                if end < data_end {
                    tree.add(current, Kind::Text(data[end..data_end].to_owned()));
                }
                break;
            }
        }
        let void = PARSER_VOID.iter().any(|v| tag == *v || tag == v.to_ascii_uppercase());
        leading |= closing || void;
        if !leading {
            continue;
        }
        while current != 0 {
            let open = tree.tag(current);
            if open.eq_ignore_ascii_case(tag) {
                stack.pop();
                current = stack.last().copied().unwrap_or(0);
                break;
            }
            if closed_by_closing(&open.to_ascii_uppercase(), tag) {
                stack.pop();
                current = stack.last().copied().unwrap_or(0);
                continue;
            }
            if open.eq_ignore_ascii_case("p") && stack.len() > 1 {
                let above = tree.tag(stack[stack.len() - 2]).to_ascii_lowercase();
                let closing_tag = tag.to_ascii_lowercase();
                let kept = ["a", "audio", "del", "ins", "map", "noscript", "video"].contains(&closing_tag.as_str());
                if !above.is_empty() && above == closing_tag && !kept {
                    stack.pop();
                    current = stack.last().copied().unwrap_or(0);
                    continue;
                }
            }
            break;
        }
    }
    repair(&mut tree, stack);
    tree
}

/// What the parser does with tags that were never closed.
fn repair(tree: &mut Tree, mut stack: Vec<usize>) {
    const KEPT: &[&str] = &[
        "plaintext",
        "textarea",
        "title",
        "iframe",
        "xmp",
        "noembed",
        "noframes",
        "script",
        "style",
        "noscript",
        "template",
        "math",
        "svg",
        "frameset",
    ];
    fn reparent(tree: &mut Tree, from: usize, to: usize) {
        for child in std::mem::take(&mut tree.nodes[from].children) {
            tree.nodes[child].parent = Some(to);
            tree.nodes[to].children.push(child);
        }
    }
    while stack.len() > 1 {
        let Some(last) = stack.pop() else { break };
        let Some(&before) = stack.last() else { break };
        if KEPT.contains(&tree.tag(last).to_ascii_lowercase().as_str()) {
            continue;
        }
        let Some(parent) = tree.nodes[last].parent else { continue };
        let Some(above) = tree.nodes[parent].parent else { continue };
        let _ = above;
        if parent == before && tree.tag(last).eq_ignore_ascii_case(tree.tag(before)) {
            tree.nodes[before].children.retain(|&c| c != last);
            if let Some(outer) = tree.nodes[before].parent {
                reparent(tree, last, outer);
            }
            stack.pop();
        } else {
            tree.nodes[before].children.retain(|&c| c != last);
            reparent(tree, last, before);
        }
    }
}

/// Named and numbered references, as the parser's decoder reads them: in a value, one without its `;` stays when a
/// letter, a digit or `=` follows.
fn decode(text: &str, in_attribute: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let taken = numbered(rest, &mut out).or_else(|| named(rest, in_attribute, &mut out));
        match taken {
            Some(taken) => rest = &rest[taken..],
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn numbered(text: &str, out: &mut String) -> Option<usize> {
    const CONTROL: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0x8D, 0x17D,
        0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0x9D,
        0x17E, 0x178,
    ];
    let digits = text.strip_prefix("&#")?;
    let (radix, digits, lead) = match digits.strip_prefix(['x', 'X']) {
        Some(hex) => (16, hex, 3),
        None => (10, digits, 2),
    };
    let count = digits.bytes().take_while(|b| (*b as char).is_digit(radix)).count();
    if count == 0 {
        return None;
    }
    let value = u32::from_str_radix(&digits[..count], radix).unwrap_or(u32::MAX);
    let value = match value {
        0x80..=0x9F => CONTROL[(value - 0x80) as usize],
        0 => 0xFFFD,
        _ => value,
    };
    out.push(char::from_u32(value).unwrap_or('\u{FFFD}'));
    let semicolon = usize::from(digits.as_bytes().get(count) == Some(&b';'));
    Some(lead + count + semicolon)
}

fn named(text: &str, in_attribute: bool, out: &mut String) -> Option<usize> {
    let letters = text[1..].bytes().take_while(u8::is_ascii_alphanumeric).count().min(32);
    let find = |name: &str| entities::ENTITIES.iter().find(|e| e.entity == name);
    if text.as_bytes().get(1 + letters) == Some(&b';')
        && let Some(entity) = find(&text[..letters + 2])
    {
        out.push_str(entity.characters);
        return Some(letters + 2);
    }
    // The old names that need no `;`, the longest first.
    let entity = (2..=letters.min(6) + 1).rev().find_map(|end| find(&text[..end]))?;
    let next = text.as_bytes().get(entity.entity.len());
    if in_attribute && next.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'=') {
        return None;
    }
    out.push_str(entity.characters);
    Some(entity.entity.len())
}

/// `element.attributes`: the first of each name whatever its case, the name as written, the value decoded. The
/// serializer asks for the small names only; a link's address is asked for in any case.
fn attributes(raw: &str) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = Vec::new();
    let mut seen = HashSet::new();
    for found in ATTRIBUTE.captures_iter(raw) {
        let key = found.get(1).map_or("", |m| m.as_str());
        if key == "__proto__" {
            continue;
        }
        if !seen.insert(key.to_ascii_lowercase()) {
            continue;
        }
        let mut value = found.get(2).map_or("", |m| m.as_str());
        if value.starts_with(['\'', '"']) {
            value = value.get(1..value.len() - 1).unwrap_or("");
        }
        list.push((key.to_owned(), decode(value, true)));
    }
    list
}

fn value<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
    list.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = bytes.get(at + 1..at + 3)?;
            if !hex.iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            out.push(u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// `decodeURIComponent`: None where it would throw.
pub fn decode_component(text: &str) -> Option<String> {
    percent_decode(text)
}

/// `./Title`, no fragment, no namespace.
pub fn wiki_link_target(href: &str) -> Option<String> {
    let title = href.strip_prefix("./")?;
    if title.is_empty() || title.contains(['#', ':']) {
        return None;
    }
    percent_decode(title)
}

fn https_src(src: &str) -> Option<String> {
    let src = if let Some(rest) = src.strip_prefix("//") {
        format!("https://{rest}")
    } else if let Some(rest) = src.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        src.to_owned()
    };
    src.get(..8).filter(|s| s.eq_ignore_ascii_case("https://"))?;
    Some(src)
}

fn escape_text(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
}

fn escape_attribute(text: &str, out: &mut String) {
    let mut escaped = String::with_capacity(text.len());
    escape_text(text, &mut escaped);
    out.push_str(&escaped.replace('"', "&quot;"));
}

/// The titles every internal link leads to, wherever it stands.
pub fn links(tree: &Tree) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut walk = vec![0];
    while let Some(at) = walk.pop() {
        walk.extend(&tree.nodes[at].children);
        if let Kind::Element { tag, attributes: raw } = &tree.nodes[at].kind
            && tag.eq_ignore_ascii_case("a")
            && let Some((_, href)) = attributes(raw).into_iter().find(|(n, _)| n.eq_ignore_ascii_case("href"))
            && let Some(title) = wiki_link_target(&href)
        {
            found.insert(title);
        }
    }
    found
}

fn serialize(tree: &Tree, at: usize, depth: usize, out: &mut String) -> Option<()> {
    if depth > DEPTH || out.len() > MOST {
        return None;
    }
    let node = &tree.nodes[at];
    let (tag, raw) = match &node.kind {
        Kind::Text(text) => {
            escape_text(&decode(text, false), out);
            return Some(());
        }
        Kind::Element { tag, attributes } => (tag.to_ascii_lowercase(), attributes),
    };
    let children =
        |out: &mut String| node.children.iter().try_for_each(|&child| serialize(tree, child, depth + 1, out));
    if tag.is_empty() {
        return children(out);
    }
    if DROPPED.contains(&tag.as_str()) {
        return Some(());
    }
    let mut tag = tag;
    let mut list = attributes(raw);
    if tag == "a" {
        match value(&list, "href").and_then(wiki_link_target) {
            None => {
                tag = "span".into();
                list = vec![("class".into(), "stripped-link".into())];
            }
            Some(target) => {
                list = vec![("data-wiki-target".into(), target), ("class".into(), "wiki-link".into())];
            }
        }
    } else if tag == "img" {
        let src = https_src(value(&list, "src").unwrap_or(""));
        match src {
            Some(src) => match list.iter_mut().find(|(n, _)| n == "src") {
                Some(entry) => entry.1 = src,
                None => list.push(("src".into(), src)),
            },
            None => list.retain(|(n, _)| n != "src"),
        }
    }
    let names = allowed(&tag);
    list.retain(|(n, _)| names.contains(&n.as_str()));
    let class = value(&list, "class").unwrap_or("");
    // Edit links and reference markers leave with their content.
    if class.contains("mw-editsection") || class.contains("reference") {
        return Some(());
    }
    let is_void = VOID_TAGS.contains(&tag.as_str());
    if !TEXT_TAGS.contains(&tag.as_str()) {
        return if is_void { Some(()) } else { children(out) };
    }
    out.push('<');
    out.push_str(&tag);
    for (name, value) in &list {
        out.push(' ');
        out.push_str(name);
        out.push_str("=\"");
        escape_attribute(value, out);
        out.push('"');
    }
    out.push('>');
    if !is_void {
        children(out)?;
        out.push_str("</");
        out.push_str(&tag);
        out.push('>');
    }
    Some(())
}

/// The markup the board may show. None for a page nested or grown past what an article is.
pub fn sanitize(tree: &Tree) -> Option<String> {
    if tree.too_deep {
        return None;
    }
    let mut out = String::new();
    serialize(tree, 0, 0, &mut out)?;
    Some(out)
}

pub fn clean(html: &str) -> Option<String> {
    sanitize(&parse(html))
}
