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
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    blocks(&lines, false, &mut out);
    out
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
        || trimmed.starts_with("```")
        || marker(line).is_some()
}

/// `tight` is inside a list item with no blank lines, where paragraphs have no element of their own.
fn blocks(lines: &[&str], tight: bool, out: &mut String) {
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            at += 1;
        } else if let Some(fence) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) {
            let language = trimmed.trim_start_matches(&fence[..1]).trim();
            out.push_str(r#"<pre class="mb-4 overflow-x-auto rounded-site border border-site-border bg-site-bg-subtle p-4 text-sm text-site-text"><code"#);
            if let Some(language) = language.split(' ').next().filter(|l| !l.is_empty()) {
                *out += &[r#" class="language-"#, &escape(language), "\""].concat();
            }
            out.push('>');
            at += 1;
            while at < lines.len() && !lines[at].trim_start().starts_with(fence) {
                *out += &escape(lines[at]);
                out.push('\n');
                at += 1;
            }
            at += 1;
            out.push_str("</code></pre>");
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
            inline(text, out);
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
            blocks(&inner, false, out);
            close(out, "blockquote");
        } else if let Some((ordered, number, _)) = marker(line) {
            at = list(lines, at, ordered, number, out);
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
                inline(text.trim_end(), out);
                close(out, tag);
            } else if tight {
                inline(text.trim_end(), out);
            } else {
                // A figure may not sit in a paragraph.
                let tag = if text.contains("![") { "div" } else { "p" };
                open(out, tag, "t-prose mb-4 text-site-text", true);
                inline(text.trim_end(), out);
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

fn list(lines: &[&str], mut at: usize, ordered: bool, first: &str, out: &mut String) -> usize {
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
        blocks(&item, !loose, out);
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

/// `[text](url "title")` at the start of `rest`: the text, the address and the length.
fn link(rest: &str) -> Option<(&str, &str, usize)> {
    let mut depth = 0;
    let end = rest.char_indices().find_map(|(at, c)| {
        depth += i32::from(c == '[') - i32::from(c == ']');
        (depth == 0).then_some(at)
    })?;
    let after = rest[end + 1..].strip_prefix('(')?;
    let mut depth = 1;
    let stop = after.char_indices().find_map(|(at, c)| {
        depth += i32::from(c == '(') - i32::from(c == ')');
        (depth == 0).then_some(at)
    })?;
    let target = after[..stop].split_whitespace().next().unwrap_or("");
    let target = target.trim_start_matches('<').trim_end_matches('>');
    Some((&rest[1..end], target, end + 3 + stop))
}

fn anchor(url: &str, out: &mut String) {
    let url = safe(url);
    *out += &[r#"<a href=""#, &escape(url), r#"" class="font-medium text-site-text underline underline-offset-4""#]
        .concat();
    // Anything that isn't same-document or site-relative leaves the site.
    if !url.is_empty() && !url.starts_with(['/', '#']) {
        out.push_str(r#" target="_blank" rel="noopener noreferrer""#);
    }
    out.push('>');
}

fn picture(source: &str, alt: &str, out: &mut String) {
    let (source, size) = match source.rsplit_once("#size=") {
        Some((before, size)) => match size.split_once('x') {
            Some((w, h)) if w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok() => (before, Some((w, h))),
            _ => (source, None),
        },
        None => (source, None),
    };
    let source = escape(safe(source));
    let alt = escape(alt);
    out.push_str(r#"<figure class="my-6 overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">"#);
    let path = source.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    if [".mp4", ".webm", ".mov"].iter().any(|end| path.ends_with(end)) {
        *out +=
            &[r#"<video controls playsinline preload="metadata" src=""#, &source, r#"" class="block h-auto w-full""#]
                .concat();
        if !alt.is_empty() {
            *out += &[r#" aria-label=""#, &alt, "\""].concat();
        }
        out.push_str("></video>");
    } else if let Some(id) = youtube(&source) {
        *out += &[
            r#"<div class="aspect-video w-full"><iframe src="https://www.youtube-nocookie.com/embed/"#,
            id,
            r#"" title=""#,
            if alt.is_empty() { "YouTube video" } else { &alt },
            r#"" loading="lazy" allowfullscreen allow="encrypted-media; picture-in-picture; fullscreen" referrerpolicy="strict-origin-when-cross-origin" class="h-full w-full border-0"></iframe></div>"#,
        ]
        .concat();
    } else {
        *out += &[r#"<img class="h-auto w-full" alt=""#, &alt, r#"" src=""#, &source, r#"" loading="lazy""#].concat();
        if let Some((width, height)) = size {
            *out += &[r#" width=""#, width, r#"" height=""#, height, "\""].concat();
        }
        out.push('>');
    }
    if !alt.is_empty() {
        *out +=
            &[r#"<figcaption class="t-meta border-t border-site-border px-3 py-2">"#, &alt, "</figcaption>"].concat();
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

fn inline(text: &str, out: &mut String) {
    let mut at = 0;
    let mut plain = 0;
    while at < text.len() {
        let rest = &text[at..];
        let mut done = String::new();
        let used = span(rest, text[..at].chars().next_back(), &mut done);
        if used == 0 {
            at += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        *out += &escape(&text[plain..at]);
        *out += &done;
        at += used;
        plain = at;
    }
    *out += &escape(&text[plain..]);
}

/// The construct at the start of `rest`, and how much of it it took.
fn span(rest: &str, before: Option<char>, out: &mut String) -> usize {
    let first = rest.as_bytes()[0];
    match first {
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
            let ticks = rest.len() - rest.trim_start_matches('`').len();
            let Some(length) = rest[ticks..].find(&rest[..ticks]) else { return 0 };
            let code = rest[ticks..ticks + length].replace('\n', " ");
            let code = code.strip_prefix(' ').and_then(|c| c.strip_suffix(' ')).unwrap_or(&code);
            *out += &[
                r#"<code class="rounded-site-sm bg-site-bg-subtle px-1.5 py-0.5 font-mono text-[0.9em] text-site-text">"#,
                &escape(code),
                "</code>",
            ]
            .concat();
            ticks * 2 + length
        }
        b'!' if rest[1..].starts_with('[') => {
            let Some((alt, url, used)) = link(&rest[1..]) else { return 0 };
            picture(url, alt, out);
            used + 1
        }
        b'[' => {
            let Some((label, url, used)) = link(rest) else { return 0 };
            anchor(url, out);
            inline(label, out);
            out.push_str("</a>");
            used
        }
        b'<' => {
            let Some(end) = rest.find('>') else { return 0 };
            let url = &rest[1..end];
            if url.contains(char::is_whitespace) || !(url.starts_with("http") || url.starts_with("mailto:")) {
                return 0;
            }
            anchor(url, out);
            *out += &escape(url);
            out.push_str("</a>");
            end + 1
        }
        b'*' | b'_' => {
            let run = rest.len() - rest.trim_start_matches(char::from(first)).len();
            // An underscore inside a word is only itself.
            if first == b'_' && before.is_some_and(char::is_alphanumeric) {
                return 0;
            }
            let size = run.min(2);
            let inner = &rest[size..];
            if run > 3 || inner.starts_with(char::is_whitespace) {
                return 0;
            }
            let mark = &rest[..size];
            let Some(end) = inner.match_indices(mark).map(|(at, _)| at).find(|&at| {
                at > 0
                    && !inner[..at].ends_with(char::is_whitespace)
                    && (size == 2 || !inner[at + 1..].starts_with(mark) && !inner[..at].ends_with(mark))
            }) else {
                return 0;
            };
            // `***both***`: the inner pair closes inside the outer one.
            let end = end + usize::from(run == 3 && inner[end + size..].starts_with(&rest[..1]));
            let (tag, class) =
                if size == 2 { ("strong", "font-bold text-site-text") } else { ("em", "text-site-text italic") };
            *out += &["<", tag, r#" class=""#, class, "\">"].concat();
            inline(&inner[..end], out);
            close(out, tag);
            size * 2 + end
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
        assert!(render("***x***").contains("<em class=\"text-site-text italic\">x</em>"));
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
}
