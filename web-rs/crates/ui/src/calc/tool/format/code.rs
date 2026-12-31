//! The small minifiers of `lib/toolbox/code-format.ts` for CSS and HTML: conservative, one pass after another.
//! JSON is minified by its own reader, and JavaScript by Terser (`components/toolbox/widgets/codeformat.ts`).

/// Where a parked string or block stands while the rest is worked on: a character nobody types.
const PARK: char = '\u{e000}';

fn restore(mut out: &str, parked: &[&str], open: &str, close: &str) -> String {
    let mut done = String::with_capacity(out.len());
    let head = format!("{open}{PARK}");
    while let Some(at) = out.find(&head) {
        let rest = &out[at + head.len()..];
        let tail = format!("{PARK}{close}");
        let found = rest.find(&tail).and_then(|end| Some((parked.get(rest[..end].parse::<usize>().ok()?)?, end)));
        done.push_str(&out[..at]);
        match found {
            Some((part, end)) => {
                done.push_str(part);
                out = &rest[end + tail.len()..];
            }
            None => {
                done.push_str(&head);
                out = rest;
            }
        }
    }
    done.push_str(out);
    done
}

/// Takes strings out, so that nothing inside them is touched, and drops comments.
fn park_css<'a>(css: &'a str, parked: &mut Vec<&'a str>) -> String {
    let b = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    let (mut i, mut from) = (0, 0);
    while i < b.len() {
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            out.push_str(&css[from..i]);
            match css[i + 2..].find("*/") {
                Some(end) => i += end + 4,
                None => {
                    out.push_str(&css[i..]);
                    return out;
                }
            }
            from = i;
        } else if b[i] == b'"' || b[i] == b'\'' {
            let mut j = i + 1;
            while j < b.len() && b[j] != b[i] {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            if j < b.len() {
                out.push_str(&css[from..i]);
                out.push_str(&format!("{PARK}{}{PARK}", parked.len()));
                parked.push(&css[i..=j]);
                i = j + 1;
                from = i;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out.push_str(&css[from..]);
    out
}

/// Runs of white space become one space.
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

fn word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `0px` and the like are `0`, and `0.5` is `.5`.
fn zeros(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let before = i.checked_sub(1).map(|at| chars[at]);
        let digit_before = before.is_some_and(|b| b.is_ascii_digit() || b == '.');
        if c == '0' && !digit_before {
            if chars.get(i + 1) == Some(&'.') && chars.get(i + 2).is_some_and(char::is_ascii_digit) {
                i += 1;
                continue;
            }
            let unit = ["px", "em", "rem", "%", "pt", "vh", "vw"].into_iter().find(|unit| {
                let n = unit.len();
                let same = chars.get(i + 1..i + 1 + n).is_some_and(|s| s.iter().copied().eq(unit.chars()));
                // Nothing of the same word follows.
                same && !word(chars.get(i + 1 + n).copied())
            });
            if let Some(unit) = unit
                && !word(before)
            {
                out.push('0');
                i += 1 + unit.len();
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn minify_css(css: &str) -> String {
    let mut strings = Vec::new();
    let squeezed = squeeze(&park_css(css, &mut strings));
    let mut tight = String::with_capacity(squeezed.len());
    let mut after = false;
    for c in squeezed.chars() {
        if c == ' ' && after {
            continue;
        }
        after = "{};,>~:".contains(c);
        if after && tight.ends_with(' ') {
            tight.pop();
        }
        tight.push(c);
    }
    let out = zeros(&tight.replace(";}", "}"));
    restore(out.trim(), &strings, "", "")
}

/// Where `needle` (ASCII) first stands in `text` from `from`, whatever the case of its letters.
fn find_from(text: &str, from: usize, needle: &str) -> Option<usize> {
    let (hay, needle) = (text.as_bytes(), needle.as_bytes());
    (from..hay.len().saturating_sub(needle.len() - 1)).find(|&i| hay[i..i + needle.len()].eq_ignore_ascii_case(needle))
}

pub fn minify_html(html: &str) -> String {
    // `pre`, `textarea`, `script` and `style` keep their white space.
    let mut raw = Vec::new();
    let mut parked = String::with_capacity(html.len());
    let (mut from, mut at) = (0, 0);
    while let Some(open) = find_from(html, at, "<") {
        let block = ["pre", "textarea", "script", "style"].into_iter().find_map(|tag| {
            let rest = &html.as_bytes()[open + 1..];
            let named = rest.len() >= tag.len() && rest[..tag.len()].eq_ignore_ascii_case(tag.as_bytes());
            if !named || rest.get(tag.len()).is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_') {
                return None;
            }
            let close = format!("</{tag}>");
            Some(find_from(html, open + 1 + tag.len(), &close)? + close.len())
        });
        match block {
            Some(end) => {
                parked.push_str(&html[from..open]);
                parked.push_str(&format!("<{PARK}{}{PARK}/>", raw.len()));
                raw.push(&html[open..end]);
                (from, at) = (end, end);
            }
            None => at = open + 1,
        }
    }
    parked.push_str(&html[from..]);

    let mut bare = String::with_capacity(parked.len());
    let mut rest = parked.as_str();
    while let Some(start) = rest.find("<!--") {
        let inside = &rest[start + 4..];
        match inside.find("-->").filter(|_| !inside.starts_with("[if")) {
            Some(end) => {
                bare.push_str(&rest[..start]);
                rest = &inside[end + 3..];
            }
            None => {
                bare.push_str(&rest[..start + 4]);
                rest = inside;
            }
        }
    }
    bare.push_str(rest);

    // White space between two tags goes; any other run of it is one space.
    let mut out = String::with_capacity(bare.len());
    let mut gap = String::new();
    for c in bare.chars() {
        if c.is_whitespace() {
            gap.push(c);
            continue;
        }
        if !gap.is_empty() {
            if !(out.ends_with('>') && c == '<') {
                out.push_str(if gap.chars().count() > 1 || gap == "\n" { " " } else { &gap });
            }
            gap.clear();
        }
        out.push(c);
    }
    restore(out.trim(), &raw, "<", "/>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minifies_css_without_touching_strings() {
        assert_eq!(
            minify_css("/* a */ .card {\n  margin : 0px auto ;\n  opacity: 0.5;\n  content: \"a  ;  b\";\n}\n"),
            ".card{margin:0 auto;opacity:.5;content:\"a  ;  b\"}"
        );
        assert_eq!(minify_css("a{width:10px;height:1.0px;margin:0rem 0em}"), "a{width:10px;height:1.0px;margin:0 0}");
        assert_eq!(minify_css(".a > .b ~ .c , d{}"), ".a>.b~.c,d{}");
        assert_eq!(minify_css("a{content:'open} /* x"), "a{content:'open}/* x");
    }

    #[test]
    fn minifies_html_and_keeps_raw_blocks() {
        assert_eq!(
            minify_html("<div>\n  <!-- note -->\n  <p>a   b</p>\n  <pre>  keep\n  this </pre>\n</div>\n"),
            "<div><p>a b</p><pre>  keep\n  this </pre></div>"
        );
        assert_eq!(minify_html("<!--[if IE]><b><![endif]-->  <i>é</i>"), "<!--[if IE]><b><![endif]--><i>é</i>");
        assert_eq!(minify_html("<SCRIPT>a  =  1</script> <p>x\ny</p>"), "<SCRIPT>a  =  1</script><p>x y</p>");
        assert_eq!(minify_html("<pre>never closed   here"), "<pre>never closed here");
    }
}
