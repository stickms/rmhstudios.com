//! What a page says about itself (`lib/og/page-facts.server.ts`): its title, its description and the pictures it could
//! be known by, read from the page as a signed-out visitor gets it.

use crate::data::Data;

pub struct Facts {
    pub title: String,
    pub description: String,
    /// Best first.
    pub pictures: Vec<String>,
}

/// A page's HTML past this is not read.
const MOST_HTML: usize = 600_000;

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#x27;", "'"), ("&#39;", "'")];
        match known.iter().find(|(entity, _)| rest.starts_with(entity)) {
            Some((entity, c)) => {
                out.push_str(c);
                rest = &rest[entity.len()..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Each `<name …>` of the page.
fn tags<'a>(html: &'a str, names: &'static [&'static str]) -> impl Iterator<Item = &'a str> {
    html.match_indices('<').filter_map(move |(at, _)| {
        let rest = &html[at..];
        let named = names.iter().any(|name| {
            rest[1..].starts_with(name) && rest[1 + name.len()..].starts_with(|c: char| c.is_ascii_whitespace())
        });
        named.then(|| rest.find('>').map(|end| &rest[..=end]))?
    })
}

/// The value of the attribute written ` name="…"`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let (_, after) = tag.split_once(&format!(" {name}=\""))?;
    after.split_once('"').map(|(value, _)| value)
}

/// A part of a page that is not its subject: marks, crests, furniture and the small sizes of a responsive image.
fn not_the_subject(src: &str) -> bool {
    let small = src.strip_suffix(".webp").and_then(|name| name.rsplit_once('-')).is_some_and(|(_, width)| {
        width.bytes().all(|b| b.is_ascii_digit())
            && (width.len() == 2 || width.len() == 3 && width.parse::<u32>().is_ok_and(|w| (100..=319).contains(&w)))
    });
    small || ["favicon", "/logos/", "/crests/", "/chrome/", "avatar", "icon"].iter().any(|part| src.contains(part))
}

/// A picture file of our own under `public/`; never an upload.
fn is_site_picture(src: &str) -> bool {
    let Some(path) = src.strip_prefix('/') else { return false };
    !path.starts_with("api/")
        && !path.starts_with("uploads/")
        && !path.starts_with('/')
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./@-".contains(&b))
        && [".webp", ".jpg", ".jpeg", ".png"].iter().any(|end| path.len() > end.len() && path.ends_with(end))
        && !src.contains("..")
        && !not_the_subject(src)
}

/// The pictures named in a page's HTML: those it preloads, then those it shows.
pub fn pictures_in(html: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for tag in tags(html, &["link", "img"]) {
        if tag.starts_with("<link") && !tag.contains("as=\"image\"") {
            continue;
        }
        let set = ["imagesrcset", "imageSrcSet", "srcset", "srcSet"].iter().find_map(|name| attribute(tag, name));
        let largest = set.and_then(|set| set.rsplit(',').next()?.split_whitespace().next());
        let plain = attribute(tag, "href").or_else(|| attribute(tag, "src"));
        for src in [largest, plain].into_iter().flatten() {
            if is_site_picture(src) && !found.iter().any(|known| known == src) {
                found.push(src.to_owned());
            }
        }
    }
    found.truncate(6);
    found
}

/// None for what is no page: it has no title.
pub fn facts(data: &Data, path: &str, html: &str) -> Option<Facts> {
    let html = site_api::js::head(html, MOST_HTML);
    let title = html.split_once("<title").and_then(|(_, after)| after.split_once('>'))?.1;
    let title = decode(title.split('<').next()?).trim().to_owned();
    if title.is_empty() {
        return None;
    }
    let description = tags(html, &["meta"])
        .find(|tag| tag.contains(" name=\"description\""))
        .and_then(|tag| attribute(tag, "content"))
        .map(|content| decode(content).trim().to_owned())
        .unwrap_or_default();
    // Every page of the games library lists the catalog beside its own subject, so a picture on it may be another
    // game's: there, only the entry's own art will do.
    let pictures = match data.catalog_art(path) {
        Some(art) => vec![art.to_owned()],
        None if path == "/games" || path.starts_with("/games/") => Vec::new(),
        None => pictures_in(html),
    };
    Some(Facts { title, description, pictures })
}
