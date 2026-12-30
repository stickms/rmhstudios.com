//! The advisor's answers: the Markdown a model writes (headings, lists, emphasis, code, links). All of it is escaped;
//! raw HTML is shown as text, as `react-markdown` does.

use maud::{Markup, PreEscaped, html};

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// Emphasis, code and links within a line.
fn inline(text: &str, out: &mut String, depth: u8) {
    let mut rest = text;
    while !rest.is_empty() {
        let plain = rest.find(['*', '_', '`', '[']).unwrap_or(rest.len());
        escape(&rest[..plain], out);
        rest = &rest[plain..];
        if rest.is_empty() {
            break;
        }
        if depth < 4 {
            if let Some((mark, tag)) = [("**", "strong"), ("__", "strong"), ("`", "code"), ("*", "em"), ("_", "em")]
                .into_iter()
                .find(|(mark, _)| rest.starts_with(mark))
                && let Some(end) = rest[mark.len()..].find(mark).filter(|&end| end > 0)
            {
                let body = &rest[mark.len()..mark.len() + end];
                if !body.starts_with(' ') && !body.ends_with(' ') {
                    out.push_str(&["<", tag, ">"].concat());
                    if tag == "code" {
                        escape(body, out);
                    } else {
                        inline(body, out, depth + 1);
                    }
                    out.push_str(&["</", tag, ">"].concat());
                    rest = &rest[mark.len() * 2 + end..];
                    continue;
                }
            }
            if rest.starts_with('[')
                && let Some((label, after)) = rest[1..].split_once("](")
                && let Some((url, after)) = after.split_once(')')
                && !label.contains('[')
            {
                if url.starts_with("https://") || url.starts_with("http://") || url.starts_with('/') {
                    out.push_str("<a href=\"");
                    escape(url, out);
                    out.push_str("\">");
                    inline(label, out, depth + 1);
                    out.push_str("</a>");
                } else {
                    inline(label, out, depth + 1);
                }
                rest = after;
                continue;
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        escape(&rest[..c.len_utf8()], out);
        rest = &rest[c.len_utf8()..];
    }
}

/// What a line begins: a list item of a kind, and its text.
fn item(line: &str) -> Option<(&'static str, &str)> {
    let line = line.trim_start();
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)) {
        return Some(("ul", rest));
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = line[digits..].strip_prefix(". ").or_else(|| line[digits..].strip_prefix(") "))?;
    (digits > 0).then_some(("ol", rest))
}

pub fn markdown(text: &str) -> Markup {
    let mut out = String::new();
    let mut list: Option<&str> = None;
    let mut para = String::new();
    let mut code: Option<String> = None;
    let flush = |out: &mut String, para: &mut String| {
        if !para.is_empty() {
            out.push_str("<p>");
            inline(para, out, 0);
            out.push_str("</p>");
            para.clear();
        }
    };
    let close = |out: &mut String, list: &mut Option<&str>| {
        if let Some(kind) = list.take() {
            out.push_str(&["</li></", kind, ">"].concat());
        }
    };
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            flush(&mut out, &mut para);
            close(&mut out, &mut list);
            match code.take() {
                Some(body) => {
                    out.push_str("<pre><code>");
                    escape(&body, &mut out);
                    out.push_str("</code></pre>");
                }
                None => code = Some(String::new()),
            }
            continue;
        }
        if let Some(body) = &mut code {
            body.push_str(line);
            body.push('\n');
            continue;
        }
        let trimmed = line.trim();
        let hashes = trimmed.len() - trimmed.trim_start_matches('#').len();
        if trimmed.is_empty() {
            flush(&mut out, &mut para);
        } else if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush(&mut out, &mut para);
            close(&mut out, &mut list);
            let n = char::from(b'0' + hashes as u8).to_string();
            out.push_str(&["<h", &n, ">"].concat());
            inline(trimmed[hashes..].trim(), &mut out, 0);
            out.push_str(&["</h", &n, ">"].concat());
        } else if let Some((kind, body)) = item(line) {
            flush(&mut out, &mut para);
            if list == Some(kind) {
                out.push_str("</li><li>");
            } else {
                close(&mut out, &mut list);
                out.push_str(&["<", kind, "><li>"].concat());
                list = Some(kind);
            }
            inline(body, &mut out, 0);
        } else if list.is_some() && line.starts_with(' ') {
            out.push(' ');
            inline(trimmed, &mut out, 0);
        } else {
            close(&mut out, &mut list);
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(trimmed);
        }
    }
    if let Some(body) = code {
        out.push_str("<pre><code>");
        escape(&body, &mut out);
        out.push_str("</code></pre>");
    }
    flush(&mut out, &mut para);
    close(&mut out, &mut list);
    html! { (PreEscaped(out)) }
}
