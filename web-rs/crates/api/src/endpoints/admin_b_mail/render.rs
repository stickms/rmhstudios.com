//! A mail of the desk as Node draws it: `lib/email/campaign-render.ts` (plain), `design-render.ts` and `design.ts`
//! (designed). Byte for byte: change them together.

use serde::Serialize;
use url::Url;

use super::Mailing;
use crate::js;
use crate::valid::{No, array, boolean, integer, object, text};

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum Block {
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    Button {
        label: String,
        url: String,
    },
    Image {
        image: i64,
    },
    Callout {
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        text: String,
    },
    List {
        items: Vec<String>,
    },
    Divider,
}

/// `emailDesignSchema`, its fields in the schema's order.
#[derive(Clone, Serialize)]
pub(super) struct Design {
    theme: &'static str,
    accent: &'static str,
    logo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    eyebrow: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preheader: Option<String>,
    blocks: Vec<Block>,
}

fn block(value: &js::Json) -> Result<Block, No> {
    let f = object(value)?;
    let owned = |value: &str| value.to_owned();
    Ok(match f.must("type", |kind| kind.as_str().ok_or(No))? {
        "heading" => Block::Heading { text: owned(f.must("text", text(1..=120))?) },
        "text" => Block::Text { text: owned(f.must("text", text(1..=super::MOST_BODY))?) },
        "button" => {
            Block::Button { label: owned(f.must("label", text(1..=40))?), url: owned(f.must("url", text(1..=500))?) }
        }
        "image" => Block::Image { image: f.must("image", integer(0..=3))? },
        "callout" => Block::Callout {
            title: f.maybe("title", text(0..=80))?.map(owned),
            text: owned(f.must("text", text(1..=1000))?),
        },
        "list" => {
            let items = f.must("items", array(1..=8, |item| text(1..=300)(item).map(str::to_owned)))?;
            Block::List { items }
        }
        "divider" => Block::Divider,
        _ => return Err(No),
    })
}

pub(super) fn design(value: &js::Json) -> Result<Design, No> {
    let f = object(value)?;
    let owned = |value: &str| value.to_owned();
    let accent = |value: &js::Json| match value.as_str() {
        Some("purple" | "ink") => Ok("ink"),
        Some("success") => Ok("success"),
        Some("danger") => Ok("danger"),
        _ => Err(No),
    };
    Ok(Design {
        theme: f.must("theme", crate::valid::one_of(&["light", "dark"]))?,
        accent: f.must("accent", accent)?,
        logo: f.must("logo", boolean)?,
        eyebrow: f.maybe("eyebrow", text(0..=60))?.map(owned),
        preheader: f.maybe("preheader", text(0..=140))?.map(owned),
        blocks: f.must("blocks", array(1..=20, block))?,
    })
}

/// Every `\bhttps?:\/\/[^\s<>"']+[^\s<>"'.,;:!?)\]]` of a line, as its first and last byte.
fn urls(line: &str) -> Vec<(usize, usize)> {
    let ends = |c: char| js::is_space(c) || matches!(c, '<' | '>' | '"' | '\'');
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = line[from..].find("http").map(|at| from + at) {
        from = at + 4;
        if line[..at].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &line[at + 4..];
        let Some(rest) = rest.strip_prefix("://").or_else(|| rest.strip_prefix("s://")) else { continue };
        let start = line.len() - rest.len();
        let run = &rest[..rest.find(ends).unwrap_or(rest.len())];
        // The last that may end it, with at least one unit of the run before it.
        let last = run
            .char_indices()
            .rev()
            .find(|(_, c)| !matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']'))
            .filter(|(i, c)| *i > 0 || c.len_utf16() == 2);
        if let Some((i, c)) = last {
            let end = start + i + c.len_utf8();
            found.push((at, end));
            from = end;
        }
    }
    found
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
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

fn linkify(line: &str, color: &str) -> String {
    let (mut out, mut last) = (String::new(), 0);
    for (at, end) in urls(line) {
        let url = escape(&line[at..end]);
        out.push_str(&escape(&line[last..at]));
        out.push_str(&format!(r#"<a href="{url}" style="color:{color};text-decoration:underline">{url}</a>"#));
        last = end;
    }
    out + &escape(&line[last..])
}

/// `{{name}}` by the name, which `String.replace` reads for `$$`, `$&`, `` $` `` and `$'`.
fn personalise(text: &str, name: &str) -> String {
    let (mut out, mut last, mut from) = (String::new(), 0, 0);
    while let Some(at) = text[from..].find("{{").map(|at| from + at) {
        let after = text[at + 2..].trim_start_matches(js::is_space);
        let Some(after) = after.strip_prefix("name").map(|a| a.trim_start_matches(js::is_space)) else {
            from = at + 1;
            continue;
        };
        let Some(after) = after.strip_prefix("}}") else {
            from = at + 1;
            continue;
        };
        let end = text.len() - after.len();
        out.push_str(&text[last..at]);
        let mut chars = name.chars().peekable();
        while let Some(c) = chars.next() {
            let put = match (c, chars.peek()) {
                ('$', Some('$')) => "$",
                ('$', Some('&')) => &text[at..end],
                ('$', Some('`')) => &text[..at],
                ('$', Some('\'')) => &text[end..],
                _ => {
                    out.push(c);
                    continue;
                }
            };
            out.push_str(put);
            chars.next();
        }
        (last, from) = (end, end);
    }
    out + &text[last..]
}

fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// `split(/\n{2,}/)` of a text, without the blank ones.
fn paragraphs(text: &str) -> Vec<&str> {
    text.split("\n\n").map(|p| p.trim_start_matches('\n')).filter(|p| !js::trim(p).is_empty()).collect()
}

fn subject_of(subject: &str, name: &str) -> String {
    let said = personalise(subject, name);
    let mut out = String::new();
    let mut broke = false;
    for c in said.chars() {
        if c == '\r' || c == '\n' {
            if !broke {
                out.push(' ');
            }
            broke = true;
        } else {
            out.push(c);
            broke = false;
        }
    }
    js::trim(&out).to_owned()
}

/// `urlsIn`.
fn urls_in(text: &str) -> Vec<&str> {
    urls(text).into_iter().map(|(at, end)| &text[at..end]).collect()
}

/// `allowedButtonUrl`: the site's own, or one the admin's message has word for word.
fn button_url(raw: &str, site: &str, said: &[&str]) -> Option<String> {
    let url = js::trim(raw);
    if url.starts_with('/') && !url.starts_with("//") {
        return Some(format!("{site}{url}"));
    }
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return None;
    }
    let own = Url::parse(site).ok()?;
    let (host, own) = (parsed.host_str()?.to_lowercase(), own.host_str()?);
    if host == own || host.ends_with(&format!(".{own}")) {
        return Some(parsed.to_string());
    }
    said.contains(&url).then(|| url.to_owned())
}

/// `sanitizeDesign`.
pub(super) fn sanitize(mut design: Design, site: &str, body: &str, images: usize) -> Design {
    let said = urls_in(body);
    let mut used = vec![false; images];
    let mut blocks: Vec<Block> = Vec::new();
    for block in std::mem::take(&mut design.blocks) {
        match block {
            Block::Button { label, url } => {
                if let Some(url) = button_url(&url, site, &said) {
                    blocks.push(Block::Button { label, url });
                }
            }
            Block::Image { image } => {
                if let Some(used) = used.get_mut(image as usize).filter(|used| !**used) {
                    *used = true;
                    blocks.push(Block::Image { image });
                }
            }
            Block::Divider if blocks.is_empty() || matches!(blocks.last(), Some(Block::Divider)) => {}
            block => blocks.push(block),
        }
    }
    while matches!(blocks.last(), Some(Block::Divider)) {
        blocks.pop();
    }
    for (i, used) in used.iter().enumerate() {
        if !used {
            blocks.push(Block::Image { image: i as i64 });
        }
    }
    let has_words =
        blocks.iter().any(|b| matches!(b, Block::Text { .. } | Block::Heading { .. } | Block::Callout { .. }));
    if !has_words && !js::trim(body).is_empty() {
        blocks.insert(0, Block::Text { text: js::trim(body).to_owned() });
    }
    blocks.truncate(20);
    design.blocks = blocks;
    design
}

pub(super) struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// `renderCampaignEmail`.
pub(super) fn plain(mail: &Mailing<'_>) -> Rendered {
    let name = mail.name.map(js::trim).filter(|name| !name.is_empty()).unwrap_or("there");
    let subject = subject_of(mail.subject, name);
    let body = lines(&personalise(mail.body, name));
    let paragraphs = paragraphs(js::trim(&body));

    let said: String = paragraphs
        .iter()
        .map(|p| {
            let lines: Vec<String> = p.split('\n').map(|line| linkify(line, "#111")).collect();
            format!(r#"<p style="margin:0 0 16px;line-height:1.6;font-size:15px">{}</p>"#, lines.join("<br>"))
        })
        .collect();
    let images: String = mail
        .images
        .iter()
        .filter(|url| url.starts_with("https://"))
        .map(|url| {
            format!(
                r#"<p style="margin:0 0 16px"><img src="{}" alt="" width="512" style="display:block;width:100%;max-width:512px;height:auto;border:0;border-radius:8px"></p>"#,
                escape(url)
            )
        })
        .collect();
    let mut links = format!(r#"<a href="{}" style="color:#555">Email settings</a>"#, escape(mail.settings));
    if let Some(url) = mail.unsubscribe {
        links.push_str(&format!(r#" · <a href="{}" style="color:#555">Unsubscribe</a>"#, escape(url)));
    }
    let html = [
        r#"<div style="font-family:system-ui,-apple-system,Segoe UI,sans-serif;max-width:560px;margin:0 auto;padding:24px;color:#111">"#,
        &format!(
            r#"<h1 style="font-size:20px;line-height:1.3;margin:0 0 16px;font-weight:600">{}</h1>"#,
            escape(&subject)
        ),
        &said,
        &images,
        r#"<hr style="border:0;border-top:1px solid #ddd;margin:24px 0 12px">"#,
        &format!(r#"<p style="margin:0 0 4px;font-size:12px;line-height:1.5;color:#555">{}</p>"#, escape(mail.reason)),
        &format!(r#"<p style="margin:0;font-size:12px;line-height:1.5;color:#555">{links}</p>"#),
        "</div>",
    ]
    .concat();

    let mut text = vec![
        subject.clone(),
        String::new(),
        paragraphs.join("\n\n"),
        String::new(),
        "--".to_owned(),
        mail.reason.to_owned(),
        format!("Email settings: {}", mail.settings),
    ];
    if let Some(url) = mail.unsubscribe {
        text.push(format!("Unsubscribe: {url}"));
    }
    Rendered { subject, html, text: text.join("\n") }
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Theme {
    page: String,
    card: String,
    ink: String,
    muted: String,
    border: String,
    subtle: String,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Themes {
    light: Theme,
    dark: Theme,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Accent {
    light: String,
    dark: String,
}

#[derive(Clone, Default, serde::Deserialize)]
pub struct Accents {
    ink: Accent,
    success: Accent,
    danger: Accent,
}

/// `BRAND` (lib/email/brand.ts), as the build knows it.
#[derive(Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Brand {
    name: String,
    logo_path: String,
    logo_alt: String,
    font_stack: String,
    themes: Themes,
    accents: Accents,
    radius: u32,
}

fn luminance(hex: &str) -> f64 {
    let n = u32::from_str_radix(hex.get(1..).unwrap_or(""), 16).unwrap_or(0);
    let channel = |v: u32| {
        let c = f64::from(v) / 255.0;
        if c <= 0.03928 { c / 12.92 } else { libm::pow((c + 0.055) / 1.055, 2.4) }
    };
    0.2126 * channel((n >> 16) & 255) + 0.7152 * channel((n >> 8) & 255) + 0.0722 * channel(n & 255)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `renderDesignedEmail`.
pub(super) fn designed(mail: &Mailing<'_>, design: &Design, brand: &Brand, site: &str) -> Rendered {
    let dark = design.theme == "dark";
    let theme = if dark { &brand.themes.dark } else { &brand.themes.light };
    let Theme { page, card, ink, muted, border, subtle } = theme;
    let font = &brand.font_stack;
    let radius = brand.radius;
    let wanted = match design.accent {
        "success" => &brand.accents.success,
        "danger" => &brand.accents.danger,
        _ => &brand.accents.ink,
    };
    let wanted = if dark { &wanted.dark } else { &wanted.light };
    let accent = if contrast(wanted, card) >= 3.0 { wanted } else { ink };
    let on_accent = if contrast(accent, "#ffffff") >= contrast(accent, "#0b0d10") { "#ffffff" } else { "#0b0d10" };
    let name = mail.name.map(js::trim).filter(|name| !name.is_empty()).unwrap_or("there");
    let say = |text: &str| personalise(text, name);
    let subject = subject_of(mail.subject, name);

    let text_html = |text: &str, size: u32| -> String {
        let said = lines(&say(text));
        paragraphs(js::trim(&said))
            .iter()
            .map(|p| {
                let lines: Vec<String> = p.split('\n').map(|line| linkify(line, ink)).collect();
                format!(
                    r#"<p style="margin:0 0 16px;font-family:{font};font-size:{size}px;line-height:1.6;color:{ink}">{}</p>"#,
                    lines.join("<br>")
                )
            })
            .collect()
    };
    let row = |inner: &str, pad: &str| format!(r#"<tr><td style="padding:{pad}">{inner}</td></tr>"#);
    let row0 = |inner: String| row(&inner, "0 32px");

    let draw = |block: &Block| -> (String, String) {
        match block {
            Block::Heading { text } => (
                row0(format!(
                    r#"<h2 style="margin:8px 0 12px;font-family:{font};font-size:22px;line-height:1.3;font-weight:600;letter-spacing:-0.01em;color:{ink}">{}</h2>"#,
                    escape(&say(text))
                )),
                say(text),
            ),
            Block::Text { text } => (row0(text_html(text, 16)), js::trim(&say(text)).to_owned()),
            Block::Button { label, url } => (
                row0(format!(
                    r#"<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="margin:8px 0 24px"><tr><td bgcolor="{accent}" style="border-radius:{radius}px;background:{accent}"><a href="{}" style="display:inline-block;padding:12px 22px;font-family:{font};font-size:15px;font-weight:500;line-height:1.2;color:{on_accent};text-decoration:none;border-radius:{radius}px">{}</a></td></tr></table>"#,
                    escape(url),
                    escape(&say(label))
                )),
                format!("{}: {url}", say(label)),
            ),
            Block::Image { image } => {
                match mail.images.get(*image as usize).filter(|url| url.starts_with("https://")) {
                    Some(url) => (
                        row0(format!(
                            r#"<img src="{}" alt="" width="536" style="display:block;width:100%;max-width:536px;height:auto;margin:0 0 24px;border:1px solid {border};border-radius:{radius}px">"#,
                            escape(url)
                        )),
                        String::new(),
                    ),
                    None => (String::new(), String::new()),
                }
            }
            Block::Callout { title, text } => {
                let title = title.as_deref().filter(|title| !title.is_empty());
                let head = title.map_or_else(String::new, |title| {
                    format!(
                        r#"<p style="margin:0 0 6px;font-family:{font};font-size:15px;font-weight:600;line-height:1.4;color:{ink}">{}</p>"#,
                        escape(&say(title))
                    )
                });
                let words = [title.map(say).unwrap_or_default(), say(text)];
                let words: Vec<String> = words.into_iter().filter(|w| !w.is_empty()).collect();
                let inner = text_html(text, 15).replace("margin:0 0 16px", "margin:0");
                (
                    row0(format!(
                        r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="margin:0 0 24px"><tr><td style="padding:16px 20px;border-left:3px solid {accent};background:{subtle};border-radius:0 {radius}px {radius}px 0">{head}{inner}</td></tr></table>"#
                    )),
                    words.join("\n"),
                )
            }
            Block::List { items } => {
                let html: String = items
                    .iter()
                    .map(|item| format!(r#"<li style="margin:0 0 6px">{}</li>"#, linkify(&say(item), ink)))
                    .collect();
                let words: Vec<String> = items.iter().map(|item| format!("- {}", say(item))).collect();
                (
                    row0(format!(
                        r#"<ul style="margin:0 0 20px;padding:0 0 0 20px;font-family:{font};font-size:16px;line-height:1.6;color:{ink}">{html}</ul>"#
                    )),
                    words.join("\n"),
                )
            }
            Block::Divider => (
                row0(format!(
                    r#"<div style="height:1px;line-height:1px;background:{border};margin:8px 0 24px">&nbsp;</div>"#
                )),
                String::new(),
            ),
        }
    };
    let parts: Vec<(String, String)> = design.blocks.iter().map(draw).collect();

    let mut header = String::new();
    if design.logo {
        header = format!(
            r#"<img src="{}" width="36" height="36" alt="{}" style="display:block;border:0;border-radius:18px">"#,
            escape(&format!("{site}{}", brand.logo_path)),
            escape(&brand.logo_alt)
        );
    }
    if let Some(eyebrow) = design.eyebrow.as_deref().filter(|e| !e.is_empty()) {
        let top = if design.logo { "16px" } else { "0" };
        let color = if accent == ink { muted } else { accent };
        header.push_str(&format!(
            r#"<p style="margin:{top} 0 0;font-family:{font};font-size:13px;font-weight:600;line-height:1.3;color:{color}">{}</p>"#,
            escape(&say(eyebrow))
        ));
    }

    let mut links = format!(
        r#"<a href="{}" style="color:{muted};text-decoration:underline">Email settings</a>"#,
        escape(mail.settings)
    );
    if let Some(url) = mail.unsubscribe {
        links.push_str(&format!(
            r#" &middot; <a href="{}" style="color:{muted};text-decoration:underline">Unsubscribe</a>"#,
            escape(url)
        ));
    }
    let preheader = design.preheader.as_deref().filter(|p| !p.is_empty()).map_or_else(String::new, |p| {
        format!(
            r#"<div style="display:none;max-height:0;overflow:hidden;opacity:0;color:transparent;font-size:1px;line-height:1px">{}</div>"#,
            escape(&say(p))
        )
    });

    let html = [
        format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="color-scheme" content="{}"><title>{}</title></head>"#,
            design.theme,
            escape(&subject)
        ),
        format!(r#"<body style="margin:0;padding:0;background:{page}">"#),
        preheader,
        format!(
            r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" border="0" style="background:{page}"><tr><td align="center" style="padding:32px 12px">"#
        ),
        format!(
            r#"<table role="presentation" width="600" cellpadding="0" cellspacing="0" border="0" style="width:100%;max-width:600px;background:{card};border:1px solid {border};border-radius:{radius}px">"#
        ),
        if header.is_empty() { row("", "24px 32px 0") } else { row(&header, "32px 32px 8px") },
        parts.iter().map(|part| part.0.as_str()).collect(),
        row(
            &format!(
                r#"<div style="height:1px;line-height:1px;background:{border};margin:8px 0 16px">&nbsp;</div><p style="margin:0 0 4px;font-family:{font};font-size:12px;line-height:1.5;color:{muted}">{}</p><p style="margin:0;font-family:{font};font-size:12px;line-height:1.5;color:{muted}">{links}</p>"#,
                escape(mail.reason)
            ),
            "0 32px 28px",
        ),
        "</table>".to_owned(),
        format!(
            r#"<p style="margin:16px 0 0;font-family:{font};font-size:12px;line-height:1.5;color:{muted}">{}</p>"#,
            escape(&brand.name)
        ),
        "</td></tr></table></body></html>".to_owned(),
    ]
    .concat();

    let words: Vec<&str> = parts.iter().map(|part| part.1.as_str()).filter(|w| !w.is_empty()).collect();
    let mut text = vec![
        subject.clone(),
        String::new(),
        words.join("\n\n"),
        String::new(),
        "--".to_owned(),
        mail.reason.to_owned(),
        format!("Email settings: {}", mail.settings),
    ];
    if let Some(url) = mail.unsubscribe {
        text.push(format!("Unsubscribe: {url}"));
    }
    Rendered { subject, html, text: text.join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_names_are_read_as_javascript_reads_them() {
        assert_eq!(urls_in("see https://a.b/c). ahttp://x http://. http://ab,"), ["https://a.b/c", "http://ab"]);
        assert_eq!(personalise("Hi {{ name }}{{x}}", "$& $$"), "Hi {{ name }} ${{x}}");
    }
}
