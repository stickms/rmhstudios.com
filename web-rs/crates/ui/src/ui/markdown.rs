//! A post's markdown as the article surfaces draw it (`components/blog/markdown-components.tsx`): the parts of
//! CommonMark that announcements use (headings, paragraphs, lists, quotes, code, rules, links, pictures, emphasis).
//! Raw HTML stays text, as with react-markdown.

/// `withoutLeadingTitle`: the dialog sets the title itself.
pub fn without_leading_title(text: &str) -> &str {
    let body = text.trim_start();
    match body.strip_prefix('#') {
        Some(rest) if rest.starts_with([' ', '\t']) => {
            rest.split_once('\n').map_or("", |(_, after)| after).trim_start_matches(['\r', '\n'])
        }
        _ => text,
    }
}

/// The html of `text`.
pub fn render(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    let refs = if FULL { definitions(&mut lines) } else { Refs::new() };
    let mut out = String::new();
    blocks(&lines, false, &refs, &mut out);
    out
}

/// The `[label]: url "title"` lines: each label's address and title, as written. The lines go blank.
type Refs<'a> = Vec<(String, &'a str, &'a str)>;

fn label(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

fn definitions<'a>(lines: &mut [&'a str]) -> Refs<'a> {
    let mut refs = Refs::new();
    let mut open: Option<&str> = None;
    // A definition cannot interrupt a paragraph.
    let mut free = true;
    for line in lines {
        let trimmed = line.trim();
        if let Some(mark) = open {
            if trimmed.starts_with(mark) {
                open = None;
            }
        } else if let Some(mark) = fence(line) {
            open = Some(mark);
        } else if let Some((name, target)) = (free && indent(line) < 4)
            .then(|| trimmed.strip_prefix('[')?.split_once("]:"))
            .flatten()
            .filter(|(name, _)| !name.trim().is_empty() && !name.starts_with('^') && !name.contains('['))
        {
            let target = target.trim();
            let (url, title) = target.split_once(char::is_whitespace).unwrap_or((target, ""));
            let title = title.trim();
            let quoted = [('"', '"'), ('\'', '\''), ('(', ')')]
                .iter()
                .find_map(|&(a, b)| title.strip_prefix(a)?.strip_suffix(b));
            if !url.is_empty() && (title.is_empty() || quoted.is_some()) {
                refs.push((label(name), url.trim_start_matches('<').trim_end_matches('>'), quoted.unwrap_or("")));
                *line = "";
                continue;
            }
        }
        free = open.is_none() && (trimmed.is_empty() || heading(line).is_some());
    }
    refs
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A list marker: whether it is numbered, its number, and where the item's text begins.
fn marker(line: &str) -> Option<(bool, &str, usize)> {
    let lead = indent(line);
    let rest = &line[lead..];
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (ordered, width) = if digits > 0 && digits < 10 && rest[digits..].starts_with(['.', ')']) {
        (true, digits + 1)
    } else if rest.starts_with(['-', '*', '+']) {
        (false, 1)
    } else {
        return None;
    };
    let after = &rest[width..];
    (after.is_empty() || after.starts_with(' ')).then(|| (ordered, &rest[..digits], lead + width + 1))
}

fn rule(line: &str) -> bool {
    let line = line.trim();
    ['-', '*', '_']
        .iter()
        .any(|mark| line.chars().filter(|c| c == mark).count() >= 3 && line.chars().all(|c| c == *mark || c == ' '))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_start();
    let level = line.len() - line.trim_start_matches('#').len();
    let rest = &line[level..];
    ((1..=6).contains(&level) && (rest.is_empty() || rest.starts_with(' ')))
        .then(|| (level, rest.trim().trim_end_matches('#').trim_end()))
}

fn starts_block(line: &str) -> bool {
    let trimmed = line.trim_start();
    heading(line).is_some()
        || rule(line)
        || trimmed.starts_with('>')
        || fence(line).is_some()
        || raw_end(trimmed, false).is_some()
        || marker(line).is_some_and(|(ordered, number, start)| (!ordered || number == "1") && line.len() > start)
}

/// What an announcement has no use for (raw HTML blocks, reference links, named characters) is read on the server
/// only: the browser's part is paid for by every member.
const FULL: bool = cfg!(not(target_arch = "wasm32"));

const PRE: &str = r#"<pre class="mb-4 overflow-x-auto rounded-site border border-site-border bg-site-bg-subtle p-4 text-sm text-site-text">"#;
const CODE: &str = "rounded-site-sm bg-site-bg-subtle px-1.5 py-0.5 font-mono text-[0.9em] text-site-text";

/// The fence a line opens: three or more of one mark.
fn fence(line: &str) -> Option<&str> {
    let rest = line.trim_start_matches(' ');
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let run = rest.len() - rest.trim_start_matches(mark).len();
    (indent(line) < 4 && run >= 3 && (mark != '`' || !rest[run..].contains('`'))).then(|| &rest[..run])
}

#[derive(Clone, Copy)]
enum RawEnd {
    Blank,
    Has(&'static str),
}

const HTML_BLOCKS: &str = " address article aside base basefont blockquote body caption center col colgroup dd details dialog dir div dl dt fieldset figcaption figure footer form frame frameset h1 h2 h3 h4 h5 h6 head header hr html iframe legend li link main menu menuitem nav noframes ol optgroup option p param search section summary table tbody td tfoot th thead title tr track ul ";

/// How a block of raw HTML that starts `line` ends (CommonMark's seven kinds). `alone` allows the last one, which
/// cannot interrupt a paragraph.
fn raw_end(line: &str, alone: bool) -> Option<RawEnd> {
    let rest = line.strip_prefix('<').filter(|_| FULL)?;
    if rest.starts_with("!--") {
        return Some(RawEnd::Has("-->"));
    }
    if rest.starts_with('?') {
        return Some(RawEnd::Has("?>"));
    }
    if rest.strip_prefix('!').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic())) {
        return Some(RawEnd::Has(">"));
    }
    let closing = rest.starts_with('/');
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let length = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '-').len();
    let (name, after) = rest.split_at(length);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let name = name.to_ascii_lowercase();
    let ends = after.is_empty() || after.starts_with([' ', '\t', '>']) || after.starts_with("/>");
    for (tag, end) in [("script", "</script>"), ("pre", "</pre>"), ("style", "</style>"), ("textarea", "</textarea>")] {
        if !closing && name == tag && ends {
            return Some(RawEnd::Has(end));
        }
    }
    if ends && HTML_BLOCKS.contains(&[" ", &name, " "].concat()) {
        return Some(RawEnd::Blank);
    }
    // Any other whole tag, with nothing after it.
    (alone && tag_length(line).is_some_and(|used| line[used..].trim().is_empty())).then_some(RawEnd::Blank)
}

/// The length of the tag at the start of `text`, its attributes' quotes honoured.
fn tag_length(text: &str) -> Option<usize> {
    let inner = text.strip_prefix('<')?;
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    if !inner.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut quote = None;
    for (at, c) in text.char_indices().skip(1) {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Some(at + 1),
            None if c == '<' => return None,
            None => {}
        }
    }
    None
}

/// The character references of `text` (the named ones that prose uses).
fn entity(rest: &str) -> Option<(char, usize)> {
    let end = rest.bytes().take(12).position(|b| b == b';').filter(|_| FULL)?;
    let name = rest.get(1..end)?;
    let c = if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        char::from_u32(code).filter(|c| *c != '\0').unwrap_or('\u{fffd}')
    } else {
        NAMED.iter().find(|(known, _)| *known == name)?.1
    };
    Some((c, end + 1))
}

const NAMED: [(&str, char); 22] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("copy", '©'),
    ("reg", '®'),
    ("trade", '™'),
    ("mdash", '—'),
    ("ndash", '–'),
    ("hellip", '…'),
    ("rarr", '→'),
    ("larr", '←'),
    ("times", '×'),
    ("middot", '·'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("deg", '°'),
    ("frac12", '½'),
];

/// `text` with its backslash escapes and character references read, as addresses and titles are.
fn decoded(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let (c, used) = match c {
            '\\' if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) => (char::from(rest.as_bytes()[1]), 2),
            '&' => entity(rest).unwrap_or(('&', 1)),
            _ => (c, c.len_utf8()),
        };
        out.push(c);
        rest = &rest[used..];
    }
    out
}

/// `tight` is inside a list item with no blank lines, where paragraphs have no element of their own.
fn blocks(lines: &[&str], tight: bool, refs: &Refs, out: &mut String) {
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            at += 1;
        } else if let Some(fence) = fence(line) {
            let language = trimmed.trim_start_matches(&fence[..1]).split_whitespace().next();
            out.push_str(PRE);
            match language {
                Some(language) => *out += &[r#"<code class="language-"#, &escape(&decoded(language)), "\">"].concat(),
                // React's `code` element gives a block with no language the inline chip.
                None => *out += &[r#"<code class=""#, CODE, "\">"].concat(),
            }
            let lead = indent(line);
            at += 1;
            while at < lines.len() {
                let line = lines[at];
                at += 1;
                let close = line.trim();
                if indent(line) < 4 && close.starts_with(fence) && close.trim_start_matches(&fence[..1]).is_empty() {
                    break;
                }
                *out += &escape(&line[indent(line).min(lead)..]);
                out.push('\n');
            }
            out.push_str("</code></pre>");
        } else if indent(line) >= 4 {
            let mut code = Vec::new();
            while at < lines.len() && (indent(lines[at]) >= 4 || lines[at].trim().is_empty()) {
                code.push(lines[at].get(4..).unwrap_or(""));
                at += 1;
            }
            while code.last().is_some_and(|line| line.trim().is_empty()) {
                code.pop();
            }
            *out += &[PRE, r#"<code class=""#, CODE, "\">", &escape(&code.join("\n")), "\n</code></pre>"].concat();
        } else if let Some(end) = raw_end(trimmed, true) {
            // Raw HTML is text, and a block of it stands outside any paragraph.
            let start = at;
            while at < lines.len() {
                let done = match end {
                    RawEnd::Blank => lines[at].trim().is_empty(),
                    RawEnd::Has(mark) => lines[at].to_ascii_lowercase().contains(mark),
                };
                if done {
                    at += usize::from(!matches!(end, RawEnd::Blank));
                    break;
                }
                at += 1;
            }
            *out += &escape(&lines[start..at].join("\n"));
            out.push('\n');
        } else if let Some((level, text)) = heading(line) {
            let (tag, class) = match level {
                1 => ("h1", "t-title mt-10 mb-4 first:mt-0"),
                2 => ("h2", "spine-station t-label"),
                3 => ("h3", "t-heading mt-8 mb-2 first:mt-0"),
                4 => ("h4", "t-body mt-6 mb-2 font-semibold first:mt-0"),
                5 => ("h5", ""),
                _ => ("h6", ""),
            };
            open(out, tag, class, level <= 4);
            inline(text, refs, out);
            close(out, tag);
            at += 1;
        } else if rule(line) {
            out.push_str(r#"<hr class="my-8 border-site-border">"#);
            at += 1;
        } else if trimmed.starts_with('>') {
            let mut inner = Vec::new();
            while at < lines.len() {
                let line = lines[at].trim_start();
                if let Some(rest) = line.strip_prefix('>') {
                    inner.push(rest.strip_prefix(' ').unwrap_or(rest));
                } else if !line.is_empty() && !starts_block(line) {
                    inner.push(line);
                } else {
                    break;
                }
                at += 1;
            }
            open(out, "blockquote", "t-prose my-6 border-s border-site-border py-1 ps-4 text-site-text-muted", true);
            blocks(&inner, false, refs, out);
            close(out, "blockquote");
        } else if let Some((ordered, number, _)) = marker(line) {
            at = list(lines, at, ordered, number, refs, out);
        } else {
            let mut text = trimmed.to_owned();
            at += 1;
            let mut underline = None;
            while at < lines.len() && !lines[at].trim().is_empty() {
                let next = lines[at].trim();
                if next.chars().all(|c| c == '=') {
                    underline = Some(("h1", "t-title mt-10 mb-4 first:mt-0"));
                } else if next.chars().all(|c| c == '-') {
                    underline = Some(("h2", "spine-station t-label"));
                }
                if underline.is_some() {
                    at += 1;
                    break;
                }
                if starts_block(lines[at]) {
                    break;
                }
                text.push('\n');
                text.push_str(lines[at].trim_start());
                at += 1;
            }
            if let Some((tag, class)) = underline {
                open(out, tag, class, true);
                inline(text.trim_end(), refs, out);
                close(out, tag);
            } else if tight {
                inline(text.trim_end(), refs, out);
            } else {
                let mut inner = String::new();
                // A figure may not sit in a paragraph.
                let tag = if inline(text.trim_end(), refs, &mut inner) { "div" } else { "p" };
                open(out, tag, "t-prose mb-4 text-site-text", true);
                *out += &inner;
                close(out, tag);
            }
        }
    }
}

fn open(out: &mut String, tag: &str, class: &str, directed: bool) {
    *out += &["<", tag].concat();
    if directed {
        out.push_str(r#" dir="auto""#);
    }
    if !class.is_empty() {
        *out += &[r#" class=""#, class, "\""].concat();
    }
    out.push('>');
}

fn close(out: &mut String, tag: &str) {
    *out += &["</", tag, ">"].concat();
}

fn list(lines: &[&str], mut at: usize, ordered: bool, first: &str, refs: &Refs, out: &mut String) -> usize {
    let lead = indent(lines[at]);
    let mut items: Vec<Vec<&str>> = Vec::new();
    let mut loose = false;
    let mut blank = false;
    let mut content = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            blank = true;
            at += 1;
            continue;
        }
        let item = marker(line).filter(|m| m.0 == ordered && indent(line) < lead + 2 && !rule(line));
        if let Some((_, _, start)) = item {
            loose |= blank && !items.is_empty();
            content = start;
            items.push(vec![line.get(start..).unwrap_or("")]);
        } else if let Some(current) = items.last_mut() {
            if indent(line) > lead + 1 {
                if blank {
                    current.push("");
                    loose |= marker(line).is_none();
                }
                current.push(&line[indent(line).min(content)..]);
            } else if !blank && !starts_block(line) {
                current.push(line.trim_start());
            } else {
                break;
            }
        }
        blank = false;
        at += 1;
    }
    let (tag, class) = if ordered {
        ("ol", "t-prose mb-4 ms-5 list-outside list-decimal space-y-1.5 text-site-text")
    } else {
        ("ul", "t-prose mb-4 ms-5 list-outside list-disc space-y-1.5 text-site-text")
    };
    *out += &["<", tag, r#" dir="auto" class=""#, class, "\""].concat();
    if ordered && first != "1" {
        *out += &[r#" start=""#, first, "\""].concat();
    }
    out.push('>');
    for item in items {
        out.push_str(r#"<li class="ps-1">"#);
        blocks(&item, !loose, refs, out);
        out.push_str("</li>");
    }
    close(out, tag);
    at
}

/// An address a link or picture may have (react-markdown's `defaultUrlTransform`).
fn safe(url: &str) -> &str {
    let scheme = url.split_once(':').map(|(s, _)| s).filter(|s| !s.contains(['/', '?', '#']));
    match scheme {
        Some(s) if !["http", "https", "irc", "ircs", "mailto", "xmpp"].iter().any(|ok| s.eq_ignore_ascii_case(ok)) => {
            ""
        }
        _ => url,
    }
}

/// The end of the code span that starts `rest`, or of its opening ticks when nothing closes them.
fn code_end(rest: &str) -> (usize, bool) {
    let ticks = rest.len() - rest.trim_start_matches('`').len();
    let mut at = ticks;
    while let Some(found) = rest[at..].find('`') {
        let start = at + found;
        let run = rest[start..].len() - rest[start..].trim_start_matches('`').len();
        if run == ticks {
            return (start + run, true);
        }
        at = start + run;
    }
    (ticks, false)
}

/// The `]` that closes the `[` at the start of `rest`, past any code, tag or escape.
fn closing_bracket(rest: &str) -> Option<usize> {
    let mut depth = 0;
    let mut at = 0;
    while let Some(c) = rest[at..].chars().next() {
        at += match c {
            '\\' => 1 + rest[at + 1..].chars().next().map_or(0, char::len_utf8),
            '`' => code_end(&rest[at..]).0,
            '<' => tag_length(&rest[at..]).unwrap_or(1),
            '[' => {
                depth += 1;
                1
            }
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
                1
            }
            _ => c.len_utf8(),
        };
    }
    None
}

struct Link<'a> {
    label: &'a str,
    url: &'a str,
    title: &'a str,
    used: usize,
}

/// `[text](url "title")`, `[text][label]` or `[label]` at the start of `rest`.
fn link<'a>(rest: &'a str, refs: &Refs<'a>) -> Option<Link<'a>> {
    let end = closing_bracket(rest)?;
    inline_link(rest, end).or_else(|| {
        if !FULL {
            return None;
        }
        let after = &rest[end + 1..];
        let (name, used) = match after.strip_prefix('[').and_then(|a| a.split_once(']')) {
            Some((name, _)) if !name.is_empty() => (name, end + name.len() + 3),
            Some(_) => (&rest[1..end], end + 3),
            None => (&rest[1..end], end + 1),
        };
        let name = label(name);
        let (_, url, title) = refs.iter().find(|found| found.0 == name)?;
        Some(Link { label: &rest[1..end], url, title, used })
    })
}

fn inline_link(rest: &str, end: usize) -> Option<Link<'_>> {
    let after = rest[end + 1..].strip_prefix('(')?;
    let inner = after.trim_start();
    let (url, mut tail) = if let Some(angled) = inner.strip_prefix('<') {
        angled.split_once('>')?
    } else {
        let mut depth = 0;
        let mut escaped = false;
        let stop = inner.find(|c: char| {
            let stop = !escaped && (c.is_whitespace() || c == ')' && depth == 0);
            if !escaped {
                depth += i32::from(c == '(') - i32::from(c == ')');
            }
            escaped = !escaped && c == '\\';
            stop
        })?;
        inner.split_at(stop)
    };
    tail = tail.trim_start();
    let mut title = "";
    if let Some(mark) = tail.chars().next().filter(|c| matches!(c, '"' | '\'' | '(')) {
        let close = if mark == '(' { ')' } else { mark };
        let mut escaped = false;
        let stop = tail[1..].find(|c| {
            let stop = !escaped && c == close;
            escaped = !escaped && c == '\\';
            stop
        })?;
        title = &tail[1..=stop];
        tail = tail[stop + 2..].trim_start();
    }
    let tail = tail.strip_prefix(')')?;
    Some(Link { label: &rest[1..end], url, title, used: rest.len() - tail.len() })
}

/// `normalizeUri`: what an address may not hold is percent-encoded.
fn encoded(url: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::new();
    for (at, byte) in url.bytes().enumerate() {
        let kept = byte.is_ascii_alphanumeric()
            || b"!#$&'()*+,-./:;=?@_~".contains(&byte)
            || byte == b'%' && url.as_bytes().get(at + 1..at + 3).is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit));
        if kept {
            out.push(char::from(byte));
        } else {
            out.extend(['%', char::from(HEX[usize::from(byte >> 4)]), char::from(HEX[usize::from(byte & 15)])]);
        }
    }
    out
}

fn anchor(url: &str, title: &str, out: &mut String) {
    let url = encoded(&decoded(url));
    let url = safe(&url);
    *out += &[r#"<a href=""#, &escape(url), r#"" class="font-medium text-site-text underline underline-offset-4""#]
        .concat();
    // Anything that isn't same-document or site-relative leaves the site.
    if !url.is_empty() && !url.starts_with(['/', '#']) {
        out.push_str(r#" target="_blank" rel="noopener noreferrer""#);
    }
    if !title.is_empty() {
        *out += &[r#" title=""#, &escape(&decoded(title)), "\""].concat();
    }
    out.push('>');
}

/// `alt` is already escaped.
fn picture(source: &str, alt: &str, title: &str, out: &mut String) {
    let (source, size) = match source.rsplit_once("#size=") {
        Some((before, size)) => match size.split_once('x') {
            Some((w, h)) if w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok() => (before, Some((w, h))),
            _ => (source, None),
        },
        None => (source, None),
    };
    let source = encoded(&decoded(source));
    let source = escape(safe(&source));
    out.push_str(r#"<figure class="my-6 overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">"#);
    let path = source.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if [".mp4", ".webm", ".mov"].iter().any(|end| path.ends_with(end)) {
        *out +=
            &[r#"<video controls playsinline preload="metadata" src=""#, &source, r#"" class="block h-auto w-full""#]
                .concat();
        if !alt.is_empty() {
            *out += &[r#" aria-label=""#, alt, "\""].concat();
        }
        out.push_str("></video>");
    } else if let Some(id) = youtube(&source) {
        *out += &[
            r#"<div class="aspect-video w-full"><iframe src="https://www.youtube-nocookie.com/embed/"#,
            id,
            r#"" title=""#,
            if alt.is_empty() { "YouTube video" } else { alt },
            r#"" loading="lazy" allowfullscreen allow="encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" class="h-full w-full border-0"></iframe></div>"#,
        ]
        .concat();
    } else {
        *out += &[r#"<img class="h-auto w-full" alt=""#, alt, r#"" src=""#, &source, r#"" loading="lazy""#].concat();
        if !title.is_empty() {
            *out += &[r#" title=""#, &escape(&decoded(title)), "\""].concat();
        }
        if let Some((width, height)) = size {
            *out += &[r#" width=""#, width, r#"" height=""#, height, "\""].concat();
        }
        out.push('>');
    }
    if !alt.is_empty() {
        *out +=
            &[r#"<figcaption class="t-meta border-t border-site-border px-3 py-2">"#, alt, "</figcaption>"].concat();
    }
    out.push_str("</figure>");
}

/// The id of a YouTube address, from its escaped form.
fn youtube(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/')?;
    let id = match host.to_ascii_lowercase().as_str() {
        "youtu.be" => path,
        "youtube.com" | "www.youtube.com" | "m.youtube.com" => path
            .strip_prefix("embed/")
            .or_else(|| path.strip_prefix("shorts/"))
            .or_else(|| path.strip_prefix("watch?")?.split("&amp;").find_map(|pair| pair.strip_prefix("v=")))?,
        _ => return None,
    };
    let id = id.split(['/', '?', '#', '&']).next()?;
    (id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')).then_some(id)
}

/// A run of `*` or `_`: what is left of it, and the elements it turned out to open and close.
#[derive(Default)]
struct Run {
    /// The html before the run.
    before: String,
    mark: u8,
    left: usize,
    length: usize,
    opens: bool,
    closes: bool,
    open_tags: String,
    close_tags: String,
}

/// The html of a paragraph's text. True when a picture stands in it on its own, not inside a link or emphasis.
fn inline(text: &str, refs: &Refs, out: &mut String) -> bool {
    let mut runs: Vec<Run> = Vec::new();
    let mut pending = String::new();
    let mut pictures = Vec::new();
    let mut at = 0;
    let mut plain = 0;
    while at < text.len() {
        let rest = &text[at..];
        let first = rest.as_bytes()[0];
        if matches!(first, b'*' | b'_') {
            let length = rest.len() - rest.trim_start_matches(char::from(first)).len();
            let before = text[..at].chars().next_back();
            let after = rest[length..].chars().next();
            let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
            let punct = |c: Option<char>| c.is_some_and(|c| !c.is_alphanumeric() && !c.is_whitespace());
            let left = !space(after) && (!punct(after) || space(before) || punct(before));
            let right = !space(before) && (!punct(before) || space(after) || punct(after));
            let under = first == b'_';
            pending += &escape(&text[plain..at]);
            runs.push(Run {
                before: std::mem::take(&mut pending),
                mark: first,
                left: length,
                length,
                opens: left && (!under || !right || punct(before)),
                closes: right && (!under || !left || punct(after)),
                ..Run::default()
            });
            at += length;
            plain = at;
            continue;
        }
        let mut done = String::new();
        let used = span(rest, refs, &mut done);
        if used == 0 {
            // A run of ticks that nothing closes is text as a whole.
            at += if first == b'`' { code_end(rest).0 } else { rest.chars().next().map_or(1, char::len_utf8) };
            continue;
        }
        pending += &escape(&text[plain..at]);
        if done.starts_with("<figure") {
            pictures.push(runs.len());
        }
        pending += &done;
        at += used;
        plain = at;
    }
    pending += &escape(&text[plain..]);
    emphasis(&mut runs);
    let mut depth = 0;
    let mut alone = false;
    for (index, run) in runs.iter().enumerate() {
        alone |= depth == 0 && pictures.contains(&index);
        depth += run.open_tags.matches('<').count();
        depth -= run.close_tags.matches('<').count().min(depth);
        *out += &run.before;
        *out += &run.close_tags;
        out.extend(std::iter::repeat_n(char::from(run.mark), run.left));
        *out += &run.open_tags;
    }
    *out += &pending;
    alone || depth == 0 && pictures.contains(&runs.len())
}

/// CommonMark's "process emphasis".
fn emphasis(runs: &mut [Run]) {
    let mut closer = 0;
    while closer < runs.len() {
        let end = &runs[closer];
        if !end.closes || end.left == 0 {
            closer += 1;
            continue;
        }
        let found = (0..closer).rev().find(|&at| {
            let start = &runs[at];
            // The "multiple of three" rule.
            let blocked = (end.opens || start.closes)
                && (start.length + end.length).is_multiple_of(3)
                && (!start.length.is_multiple_of(3) || !end.length.is_multiple_of(3));
            start.opens && start.left > 0 && start.mark == end.mark && !blocked
        });
        let Some(opener) = found else {
            closer += 1;
            continue;
        };
        let size = if runs[opener].left >= 2 && runs[closer].left >= 2 { 2 } else { 1 };
        let (open, close) = if size == 2 {
            (r#"<strong class="font-bold text-site-text">"#, "</strong>")
        } else {
            (r#"<em class="text-site-text italic">"#, "</em>")
        };
        runs[opener].left -= size;
        runs[opener].open_tags.insert_str(0, open);
        runs[closer].left -= size;
        runs[closer].close_tags.push_str(close);
        for between in &mut runs[opener + 1..closer] {
            between.opens = false;
            between.closes = false;
        }
    }
}

/// The text of some html: what a picture's `alt` keeps of its label.
fn text_of(html: &str) -> String {
    let mut inside = false;
    html.chars()
        .filter(|&c| {
            let keep = !inside && c != '<';
            inside = c == '<' || inside && c != '>';
            keep
        })
        .collect()
}

/// The construct at the start of `rest`, and how much of it it took.
fn span(rest: &str, refs: &Refs, out: &mut String) -> usize {
    match rest.as_bytes()[0] {
        b'&' => {
            let Some((c, used)) = entity(rest) else { return 0 };
            *out += &escape(c.encode_utf8(&mut [0; 4]));
            used
        }
        b'\\' => match rest[1..].chars().next() {
            Some('\n') => {
                out.push_str("<br>\n");
                2
            }
            Some(c) if c.is_ascii_punctuation() => {
                *out += &escape(&rest[1..2]);
                2
            }
            _ => 0,
        },
        // Two spaces before a line break.
        b' ' => {
            let spaces = rest.len() - rest.trim_start_matches(' ').len();
            if spaces >= 2 && rest[spaces..].starts_with('\n') {
                out.push_str("<br>\n");
                spaces + 1
            } else {
                0
            }
        }
        b'`' => {
            let (used, closed) = code_end(rest);
            if !closed {
                return 0;
            }
            let ticks = rest.len() - rest.trim_start_matches('`').len();
            let code = rest[ticks..used - ticks].replace('\n', " ");
            let code = code
                .strip_prefix(' ')
                .and_then(|c| c.strip_suffix(' '))
                .filter(|c| !c.trim().is_empty())
                .unwrap_or(&code);
            *out += &[r#"<code class=""#, CODE, "\">", &escape(code), "</code>"].concat();
            used
        }
        b'!' if rest[1..].starts_with('[') => {
            let Some(found) = link(&rest[1..], refs) else { return 0 };
            let mut label = String::new();
            inline(found.label, refs, &mut label);
            picture(found.url, &text_of(&label), found.title, out);
            found.used + 1
        }
        b'[' => {
            let Some(found) = link(rest, refs) else { return 0 };
            anchor(found.url, found.title, out);
            inline(found.label, refs, out);
            out.push_str("</a>");
            found.used
        }
        b'<' => {
            let Some(end) = rest.find('>') else { return 0 };
            let url = &rest[1..end];
            let scheme = url.split_once(':').map_or("", |(scheme, _)| scheme);
            let address = scheme.len() > 1 && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c));
            if address && !url.contains(char::is_whitespace) && !url.contains('<') {
                anchor(url, "", out);
                *out += &escape(url);
                out.push_str("</a>");
                return end + 1;
            }
            if url.split_once('@').is_some_and(|(name, host)| !name.is_empty() && host.contains('.'))
                && !url.contains([' ', ':', '<', '/'])
            {
                anchor(&["mailto:", url].concat(), "", out);
                *out += &escape(url);
                out.push_str("</a>");
                return end + 1;
            }
            // A raw tag or comment is text, whatever marks it holds.
            let used = match rest.strip_prefix("<!--") {
                Some(comment) => comment.find("-->").map_or(0, |at| at + 7),
                None => tag_length(rest).unwrap_or(0),
            };
            *out += &escape(&rest[..used]);
            used
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leading_title_goes() {
        assert_eq!(without_leading_title("# Title\n\nBody"), "Body");
        assert_eq!(without_leading_title("\n#  Title\r\n\r\nBody"), "Body");
        assert_eq!(without_leading_title("## Section\nBody"), "## Section\nBody");
        assert_eq!(without_leading_title("Body\n# Later"), "Body\n# Later");
    }

    #[test]
    fn blocks_and_spans() {
        let p = r#"<p dir="auto" class="t-prose mb-4 text-site-text">"#;
        assert_eq!(
            render("a **b** *c* d_e_f"),
            format!(
                r#"{p}a <strong class="font-bold text-site-text">b</strong> <em class="text-site-text italic">c</em> d_e_f</p>"#
            )
        );
        assert_eq!(render("## Two"), r#"<h2 dir="auto" class="spine-station t-label">Two</h2>"#);
        assert_eq!(
            render("- one\n- two"),
            r#"<ul dir="auto" class="t-prose mb-4 ms-5 list-outside list-disc space-y-1.5 text-site-text"><li class="ps-1">one</li><li class="ps-1">two</li></ul>"#
        );
        assert!(render("3. c\n4. d").contains(r#"start="3""#));
        assert!(render("- a\n  - b").contains(r#"<li class="ps-1">a<ul"#));
        assert!(render("***x***").contains("<em class=\"text-site-text italic\"><strong "));
    }

    #[test]
    fn links_and_raw_html() {
        let external = render("[x](https://a.example/(1))");
        assert!(external.contains(r#"href="https://a.example/(1)""#) && external.contains(r#"target="_blank""#));
        assert!(!render("[x](/games)").contains("target="));
        assert!(render("[x](javascript:alert(1))").contains(r#"href="""#));
        assert!(!render("<img src=x onerror=1>").contains("<img"));
        assert!(!render("![\"><script>](/a.png)").contains("<script"));
    }

    #[test]
    fn media() {
        assert!(render("![c](/a.png#size=4x3)").contains(r#"src="/a.png" loading="lazy" width="4" height="3""#));
        assert!(render("![](/a.mp4)").contains("<video "));
        assert!(render("![v](https://youtu.be/dQw4w9WgXcQ)").contains("youtube-nocookie.com/embed/dQw4w9WgXcQ"));
        assert!(render("![v](https://www.youtube.com/watch?a=1&v=dQw4w9WgXcQ)").contains("embed/dQw4w9WgXcQ"));
    }

    #[test]
    fn as_react_markdown_reads_it() {
        assert!(render("a *b `c*` d* e").contains("<em class=\"text-site-text italic\">b <code"));
        assert!(render("a**\"b\"**c").contains("a**&quot;b&quot;**c"));
        assert!(render("[a][B]\n\n[b]: /games \"T\"").contains(r#"<a href="/games" class"#));
        assert!(render("a [1](/x) 1905.\n1905. b").contains("1905.\n1905. b"));
        assert!(render("```\nx\n```").contains(&format!("<code class=\"{CODE}\">x\n</code>")));
        assert_eq!(render("<!-- a\nb -->"), "&lt;!-- a\nb --&gt;\n");
        assert!(render("[y](/é) &copy;").contains("href=\"/%C3%A9\"") && render("&copy;").contains('©'));
        assert!(render("[![a](/a.png)](/b)").starts_with("<p "));
    }
}
