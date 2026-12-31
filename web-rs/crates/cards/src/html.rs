//! A card is written as HTML with inline styles, which Takumi parses. The React cards pass numbers for lengths, which
//! are CSS pixels, so `{}px` it is here.

/// Text as it stands in an element or an attribute.
pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// `<div style="…">…</div>`. `style` is our own CSS; `children` is HTML already.
pub fn div(style: &str, children: &str) -> String {
    format!("<div style=\"{style}\">{children}</div>")
}

/// `<span style="…">text</span>`, the text escaped.
pub fn span(style: &str, text: &str) -> String {
    format!("<span style=\"{style}\">{}</span>", esc(text))
}

/// `<img>` at a size, with a style of its own.
pub fn img(src: &str, width: f64, height: f64, style: &str) -> String {
    format!("<img src=\"{}\" alt=\"\" width=\"{width}\" height=\"{height}\" style=\"{style}\">", esc(src))
}

pub fn data_uri(mime: &str, bytes: &[u8]) -> String {
    use base64::Engine;
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

pub fn svg_uri(width: f64, height: f64, body: &str) -> String {
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">{body}</svg>"
    );
    data_uri("image/svg+xml", svg.as_bytes())
}
