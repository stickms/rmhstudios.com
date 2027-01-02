//! What of a stylesheet a page can use. A first visit gets its stylesheets in the page (docs/critical-css.md), and most
//! of their rules are for other pages: a rule is left out when each of its selectors names a class that the page does
//! not have. The whole sheet follows and takes this part's place. When in doubt a rule stays.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;

/// A stylesheet, read once when the server starts.
pub struct Sheet {
    css: String,
    rules: Vec<Rule>,
}

enum Rule {
    /// Stays whatever the page is.
    Always(Range<usize>),
    /// One of these sets of classes has to be there.
    Style(Range<usize>, Vec<Vec<String>>),
    /// `@media` and its like: what opens it, and what is in it.
    Group(Range<usize>, Vec<Rule>),
}

/// The classes a page has or is about to get.
pub struct Classes<'a> {
    page: HashSet<Cow<'a, str>>,
    scripts: &'a Names,
}

/// What the scripts that run before the first paint may name: words, and the starts of names they put together
/// (`"style-" + name`).
#[derive(Default)]
pub struct Names {
    words: HashSet<String>,
    starts: Vec<String>,
}

impl Names {
    pub fn read(&mut self, script: &str) {
        for word in script.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
            if word.len() > 2 && word.ends_with('-') && !word.starts_with('-') {
                self.starts.push(word.to_owned());
            } else if !word.is_empty() {
                self.words.insert(word.to_owned());
            }
        }
        self.starts.sort();
        self.starts.dedup();
    }

    fn may_name(&self, class: &str) -> bool {
        self.words.contains(class) || self.starts.iter().any(|start| class.starts_with(start.as_str()))
    }
}

impl<'a> Classes<'a> {
    pub fn of(html: &[&'a str], scripts: &'a Names) -> Self {
        let mut page = HashSet::new();
        for (html, at) in html.iter().flat_map(|html| html.match_indices("class=\"").map(move |(at, _)| (html, at))) {
            let value = html[at + "class=\"".len()..].split('"').next().unwrap_or_default();
            page.extend(value.split_ascii_whitespace().map(unescaped));
        }
        Self { page, scripts }
    }

    fn has(&self, class: &str) -> bool {
        self.page.contains(class) || self.scripts.may_name(class)
    }
}

/// An attribute's text as it was before it was written into HTML.
fn unescaped(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return text.into();
    }
    let pairs = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#x27;", "'"), ("&#39;", "'"), ("&amp;", "&")];
    pairs.iter().fold(text.to_owned(), |text, (from, to)| text.replace(from, to)).into()
}

impl Sheet {
    pub fn read(css: String) -> Self {
        let rules = rules(&css, 0..css.len());
        Self { css, rules }
    }

    pub fn whole(&self) -> &str {
        &self.css
    }

    /// The part of it that a page with these classes can use.
    pub fn part(&self, classes: &Classes<'_>) -> String {
        let mut out = String::with_capacity(self.css.len() / 2);
        self.write(&self.rules, classes, &mut out);
        out
    }

    fn write(&self, rules: &[Rule], classes: &Classes<'_>, out: &mut String) {
        for rule in rules {
            match rule {
                Rule::Always(text) => out.push_str(&self.css[text.clone()]),
                Rule::Style(text, any) => {
                    if any.iter().any(|all| all.iter().all(|class| classes.has(class))) {
                        out.push_str(&self.css[text.clone()]);
                    }
                }
                Rule::Group(opening, within) => {
                    let before = out.len();
                    out.push_str(&self.css[opening.clone()]);
                    let empty = out.len();
                    self.write(within, classes, out);
                    // An empty layer still has its place among the layers.
                    if out.len() == empty && !self.css[opening.clone()].trim_start().starts_with("@layer") {
                        out.truncate(before);
                    } else {
                        out.push('}');
                    }
                }
            }
        }
    }
}

/// Where the text from `at` that is a string, a comment or an escape ends. None where it is none of them.
fn skipped(css: &[u8], at: usize, end: usize) -> Option<usize> {
    match css[at] {
        b'\\' => Some((at + 2).min(end)),
        quote @ (b'"' | b'\'') => {
            let mut i = at + 1;
            while i < end && css[i] != quote {
                i += if css[i] == b'\\' { 2 } else { 1 };
            }
            Some((i + 1).min(end))
        }
        b'/' if css.get(at + 1) == Some(&b'*') => {
            let close = css[at + 2..end].windows(2).position(|two| two == b"*/");
            Some(close.map_or(end, |close| at + 2 + close + 2))
        }
        _ => None,
    }
}

fn rules(css: &str, within: Range<usize>) -> Vec<Rule> {
    let bytes = css.as_bytes();
    let (mut found, mut start, mut at, end) = (Vec::new(), within.start, within.start, within.end);
    while at < end {
        if let Some(next) = skipped(bytes, at, end) {
            at = next;
            continue;
        }
        match bytes[at] {
            b';' => {
                found.push(Rule::Always(start..at + 1));
                start = at + 1;
            }
            b'{' => {
                let close = closing(bytes, at, end);
                found.push(rule(css, start, at, close));
                start = (close + 1).min(end);
                at = start;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    if !css[start..end].trim().is_empty() {
        found.push(Rule::Always(start..end));
    }
    found
}

/// Where the block that opens at `open` closes.
fn closing(css: &[u8], open: usize, end: usize) -> usize {
    let (mut depth, mut at) = (0, open);
    while at < end {
        if let Some(next) = skipped(css, at, end) {
            at = next;
            continue;
        }
        match css[at] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
        at += 1;
    }
    end
}

fn rule(css: &str, start: usize, open: usize, close: usize) -> Rule {
    let whole = start..(close + 1).min(css.len());
    let said = css[start..open].trim_start();
    if said.starts_with('@') {
        let group = ["@media", "@supports", "@layer", "@container"].iter().any(|name| said.starts_with(name));
        return if group { Rule::Group(start..open + 1, rules(css, open + 1..close)) } else { Rule::Always(whole) };
    }
    Rule::Style(whole, needs(said))
}

/// The classes each selector of a list names. What is in brackets (`:is()`, `:not()`, `[...]`) is not looked at.
fn needs(selectors: &str) -> Vec<Vec<String>> {
    let bytes = selectors.as_bytes();
    let (mut all, mut one, mut depth, mut at) = (Vec::new(), Vec::new(), 0usize, 0);
    while at < bytes.len() {
        match bytes[at] {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => all.push(std::mem::take(&mut one)),
            b'.' if depth == 0 => {
                let (class, next) = name(selectors, at + 1);
                one.extend(class);
                at = next;
                continue;
            }
            _ => {
                if let Some(next) = skipped(bytes, at, bytes.len()) {
                    at = next;
                    continue;
                }
            }
        }
        at += 1;
    }
    all.push(one);
    all
}

/// The class name at `at` and where it ends. None for one with a character written by its number.
fn name(text: &str, at: usize) -> (Option<String>, usize) {
    let (mut name, mut plain) = (String::new(), true);
    let mut letters = text[at..].char_indices();
    while let Some((i, c)) = letters.next() {
        match c {
            '\\' => match letters.next() {
                Some((_, c)) if c.is_ascii_hexdigit() => plain = false,
                Some((_, c)) => name.push(c),
                None => break,
            },
            c if c.is_alphanumeric() || c == '-' || c == '_' || !c.is_ascii() => name.push(c),
            _ => return (plain.then_some(name), at + i),
        }
    }
    (plain.then_some(name), text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(css: &str, html: &str) -> String {
        let mut names = Names::default();
        names.read(r#"e.classList.add("style-"+f);t.classList.add("media-reveal")"#);
        Sheet::read(css.to_owned()).part(&Classes::of(&[html], &names))
    }

    #[test]
    fn a_rule_stays_when_the_page_has_what_one_of_its_selectors_names() {
        let html = r#"<p class="a b"><i class="md:w-1/2 [&amp;_p]:x">"#;
        for kept in [
            "p{c:1}",
            ".a .b{c:1}",
            ".z,.a:hover{c:1}",
            ".a:not(.z){c:1}",
            r".md\:w-1\/2{c:1}",
            r".\[\&_p\]\:x{c:1}",
            ".media-reveal .a{c:1}",
            ".style-graphite .a{c:1}",
            r".\31 0{c:1}",
            r#".a[title="}.z{"]{c:1}"#,
            "@font-face{src:url(a)}",
            "@keyframes z{from{c:1}}",
            "@layer one,two;",
            "@media print{.a{c:1}}",
            ".a{&.z{c:1}}",
        ] {
            assert_eq!(part(kept, html), kept);
        }
        for gone in [".z{c:1}", ".a.z{c:1}", ".a .z,.y{c:1}", "@media print{.z{c:1}@supports (c:1){.z{c:1}}}"] {
            assert_eq!(part(gone, html), "");
        }
    }

    #[test]
    fn what_stays_keeps_its_order_and_an_empty_layer_its_place() {
        let css = "@layer one{.z{c:1}}/* .a{ */.a{c:1}.z{c:2}@layer two{.a{c:3}.z{c:4}}.b{c:5}";
        assert_eq!(part(css, r#"<p class="a b">"#), "@layer one{}/* .a{ */.a{c:1}@layer two{.a{c:3}}.b{c:5}");
    }
}
