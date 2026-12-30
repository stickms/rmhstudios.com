//! The media downloader's own rules (`lib/toolbox/social/`), apart from the browser, with their tests: the post links
//! in whatever was pasted, a post read from Instagram's embed page, what a fetched file is, and what has to be done to
//! it before it is saved. Looking posts up and passing files on stay the site's API.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::pictures::crop::{self, Crop};
use super::pictures::formats::{Kind, Output, target};
use super::pictures::settings::Settings;
use super::pictures::sizes;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    X,
    Instagram,
    Tiktok,
}

impl Platform {
    /// The site's own name, which is not translated.
    pub fn name(self) -> &'static str {
        match self {
            Platform::X => "X",
            Platform::Instagram => "Instagram",
            Platform::Tiktok => "TikTok",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Link {
    pub platform: Platform,
    /// The post's id or shortcode; for a TikTok short link, the short code.
    pub id: String,
    /// The post's own address, without tracking parameters.
    pub url: String,
}

impl Link {
    pub fn key(&self) -> String {
        format!("{:?}:{}", self.platform, self.id)
    }
}

/// Sites that mirror a post for link previews at the same path; the post behind them is the one downloaded.
const HOSTS: &[(&str, Platform)] = &[
    ("x.com", Platform::X),
    ("twitter.com", Platform::X),
    ("fxtwitter.com", Platform::X),
    ("fixupx.com", Platform::X),
    ("vxtwitter.com", Platform::X),
    ("fixvx.com", Platform::X),
    ("instagram.com", Platform::Instagram),
    ("instagr.am", Platform::Instagram),
    ("ddinstagram.com", Platform::Instagram),
    ("kkinstagram.com", Platform::Instagram),
    ("tiktok.com", Platform::Tiktok),
    ("vxtiktok.com", Platform::Tiktok),
];

fn platform_of(host: &str) -> Option<Platform> {
    HOSTS
        .iter()
        .find(|(site, _)| host == *site || host.strip_suffix(site).is_some_and(|rest| rest.ends_with('.')))
        .map(|(_, platform)| *platform)
}

/// Whether `text` begins with `prefix`, in any case; what follows if so.
fn after<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &text[prefix.len()..])
}

fn without_scheme(text: &str) -> &str {
    after(text, "https://").or_else(|| after(text, "http://")).unwrap_or(text)
}

fn digits(text: &str, least: usize, most: usize) -> Option<&str> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    (least..=most).contains(&end).then(|| &text[..end])
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The post a single address names, or None when it is not a post on one of these sites.
pub fn parse_link(text: &str) -> Option<Link> {
    let rest = without_scheme(text);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority.rsplit('@').next().unwrap_or_default().split(':').next().unwrap_or_default().to_lowercase();
    let path = &rest[end..];
    let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
    let parts: Vec<&str> = path.split('/').skip(1).collect();
    let at = |i: usize| parts.get(i).copied().unwrap_or_default();
    match platform_of(&host)? {
        Platform::X => {
            let id = parts
                .windows(2)
                .find_map(|w| matches!(w[0], "status" | "statuses").then(|| digits(w[1], 1, 20)).flatten())?;
            Some(Link { platform: Platform::X, id: id.into(), url: format!("https://x.com/i/status/{id}") })
        }
        Platform::Instagram => {
            let code = |kind: &str, code: &str| {
                let fine = (5..=64).contains(&code.len()) && code.chars().all(|c| word(c) || c == '-');
                // `/reels/audio/123` is a song's page, not a post.
                (matches!(kind, "p" | "reel" | "reels" | "tv") && code != "audio" && fine).then(|| code.to_owned())
            };
            let user = !at(0).is_empty() && at(0).chars().all(|c| word(c) || c == '.');
            let id = code(at(0), at(1)).or_else(|| user.then(|| code(at(1), at(2))).flatten())?;
            let url = format!("https://www.instagram.com/p/{id}/");
            Some(Link { platform: Platform::Instagram, id, url })
        }
        Platform::Tiktok => {
            let user = at(0).strip_prefix('@').filter(|u| u.chars().all(|c| word(c) || c == '.' || c == '-'));
            let posted =
                user.filter(|_| matches!(at(1), "video" | "photo")).and_then(|u| Some((u, digits(at(2), 6, 25)?)));
            let embedded = match at(0) {
                "v" | "embed" => {
                    let skip = usize::from(at(0) == "embed" && at(1).starts_with('v'));
                    digits(at(1 + skip), 6, 25)
                }
                "player" => digits(at(2), 6, 25),
                _ => None,
            };
            if let Some(id) = posted.map(|p| p.1).or(embedded) {
                let user = posted.map(|p| p.0).filter(|u| !u.is_empty()).unwrap_or("_");
                let url = format!("https://www.tiktok.com/@{user}/video/{id}");
                return Some(Link { platform: Platform::Tiktok, id: id.into(), url });
            }
            let sharing = host.starts_with("vm.") || host.starts_with("vt.");
            let code = if sharing {
                at(0)
            } else if at(0) == "t" {
                at(1)
            } else {
                ""
            };
            if !((5..=20).contains(&code.len()) && code.chars().all(word)) {
                return None;
            }
            let on = if sharing { format!("{}.tiktok.com", &host[..2]) } else { "www.tiktok.com/t".to_owned() };
            Some(Link { platform: Platform::Tiktok, id: code.into(), url: format!("https://{on}/{code}/") })
        }
    }
}

#[derive(Default, Debug)]
pub struct Found {
    pub links: Vec<Link>,
    /// Addresses on these sites that are not a post (a profile, a story), as written.
    pub unsupported: Vec<String>,
}

/// The address starting at the head of `text`, if it is one on these sites: a name of a site, a slash and more.
fn address(text: &str) -> Option<&str> {
    let rest = without_scheme(text);
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-')).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    let tail = &rest[end..];
    let labels = !host.starts_with('.') && !host.contains("..");
    (labels && platform_of(&host).is_some() && tail.starts_with('/') && tail.len() > 1).then_some(text)
}

/// Every post named in `text`, in order and once each, however it is separated (or not: two links run together).
pub fn find_links(text: &str) -> Found {
    // A space before every scheme parts two links run together.
    let mut spaced = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if matches!(c, 'h' | 'H') && (after(&text[i..], "https://").is_some() || after(&text[i..], "http://").is_some())
        {
            spaced.push(' ');
        }
        spaced.push(c);
    }
    let mut found = Found::default();
    for token in spaced.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`')) {
        let mut before: Option<char> = None;
        for (i, c) in token.char_indices() {
            // Not part of a longer name, so `netflix.com/…` is not read as `x.com/…`.
            let free = !before.is_some_and(|b| word(b) || matches!(b, '.' | '@' | '-'));
            before = Some(c);
            let Some(raw) = free.then(|| address(&token[i..])).flatten() else { continue };
            // Sentence punctuation after a link is not part of it.
            let raw = raw.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
            match parse_link(raw) {
                Some(link) => {
                    if !found.links.iter().any(|l| l.key() == link.key()) {
                        found.links.push(link);
                    }
                }
                None => {
                    if !found.unsupported.iter().any(|u| u == raw) {
                        found.unsupported.push(raw.to_owned());
                    }
                }
            }
            break;
        }
    }
    found
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    #[default]
    Photo,
    Video,
    Gif,
}

impl Media {
    /// Pictures and moving pictures take different formats.
    pub fn kind(self) -> Kind {
        if self == Media::Photo { Kind::Image } else { Kind::Video }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Source {
    pub url: String,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub bytes: Option<f64>,
    /// Bits per second, when the platform says.
    pub bitrate: Option<f64>,
    pub hevc: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Part {
    pub kind: Media,
    pub thumb: Option<String>,
    pub duration: Option<f64>,
    pub alt: String,
    /// The most playable and largest first; empty when the platform keeps the file to its own app.
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub title: String,
    pub artist: String,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Post {
    pub platform: Platform,
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub items: Vec<Part>,
    #[serde(default)]
    pub sound: Option<Sound>,
}

impl Post {
    /// `nasa-DdHyaYAifb6-2`: who posted it, which post, and which item when there are several.
    pub fn stem(&self, index: usize) -> String {
        let author: String = self.author.chars().filter(|c| word(*c) || *c == '.' || *c == '-').collect();
        let author = if author.is_empty() { self.platform.name().to_lowercase() } else { author };
        if self.items.len() > 1 {
            format!("{author}-{}-{}", self.id, index + 1)
        } else {
            format!("{author}-{}", self.id)
        }
    }

    /// Every media address, once each, in the order `set_addresses` takes them back.
    pub fn addresses(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        let items = self.items.iter().flat_map(|i| i.thumb.iter().chain(i.sources.iter().map(|s| &s.url)));
        for url in items.chain(self.sound.iter().filter_map(|s| s.url.as_ref())) {
            if !all.contains(url) {
                all.push(url.clone());
            }
        }
        all
    }

    pub fn set_addresses(&mut self, from: &[String], to: &[String]) {
        let own = |url: &mut String| {
            if let Some(at) = from.iter().position(|f| f == url).and_then(|i| to.get(i)) {
                url.clone_from(at);
            }
        };
        for item in &mut self.items {
            item.thumb.iter_mut().for_each(own);
            item.sources.iter_mut().for_each(|s| own(&mut s.url));
        }
        self.sound.iter_mut().filter_map(|s| s.url.as_mut()).for_each(own);
    }
}

/// The post's code when `text` is the source of an Instagram embed page.
pub fn instagram_page_code(text: &str) -> Option<&str> {
    if !text.contains("contextJSON") && !text.contains("EmbeddedMediaImage") {
        return None;
    }
    text.match_indices("instagram.com").find_map(|(at, name)| {
        let slash = |s: &'_ str| -> Option<usize> {
            let back = s.len() - s.trim_start_matches('\\').len();
            s[back..].starts_with('/').then_some(back + 1)
        };
        let mut rest = &text[at + name.len()..];
        rest = &rest[slash(rest)?..];
        rest = ["p", "reel", "tv"].iter().find_map(|k| rest.strip_prefix(k).filter(|r| slash(r).is_some()))?;
        rest = &rest[slash(rest)?..];
        let end = rest.find(|c: char| !(word(c) || c == '-')).unwrap_or(rest.len()).min(64);
        (end >= 5).then(|| &rest[..end])
    })
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|end| *end <= 9).and_then(|end| {
            let name = &rest[1..end];
            let c = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
            } else if let Some(dec) = name.strip_prefix('#') {
                dec.parse().ok().and_then(char::from_u32)
            } else {
                match name.to_ascii_lowercase().as_str() {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => None,
                }
            };
            Some((c?, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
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

/// The JSON string that follows `"key":` in a page, read to its closing quote.
fn string_after(html: &str, key: &str) -> Option<String> {
    let start = html.find(&format!("\"{key}\":\""))? + key.len() + 3;
    let bytes = html.as_bytes();
    let mut end = start + 1;
    while end < bytes.len() && bytes[end] != b'"' {
        end += if bytes[end] == b'\\' { 2 } else { 1 };
    }
    let text: String = serde_json::from_str(html.get(start..=end)?).ok()?;
    (!text.is_empty()).then_some(text)
}

fn https(v: &Value) -> Option<String> {
    v.as_str().filter(|s| s.starts_with("https://")).map(str::to_owned)
}

fn positive(v: &Value) -> Option<f64> {
    let n = v.as_f64().or_else(|| v.as_str()?.parse().ok())?;
    (n.is_finite() && n > 0.0).then_some(n)
}

fn words(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn instagram_item(node: &Value) -> Part {
    let video = node["is_video"].as_bool() == Some(true);
    let (width, height) = (positive(&node["dimensions"]["width"]), positive(&node["dimensions"]["height"]));
    let display = https(&node["display_url"]);
    // The list also holds square crops, so a smaller copy counts only when it has the picture's own shape.
    let ratio = width.unwrap_or(1.0) / height.unwrap_or(1.0);
    let thumb = node["display_resources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let (w, h) = (positive(&r["config_width"]), positive(&r["config_height"]));
            let url = https(&r["src"])?;
            let same = (w.unwrap_or(1.0) / h.unwrap_or(1.0) - ratio).abs() < 0.02 && w.unwrap_or(0.0) >= 320.0;
            same.then(|| (w.unwrap_or(0.0) * h.unwrap_or(0.0), url))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|r| r.1);
    let full = if video { https(&node["video_url"]) } else { display.clone() };
    Part {
        kind: if video { Media::Video } else { Media::Photo },
        thumb: thumb.or(display),
        duration: positive(&node["video_duration"]),
        alt: words(&node["accessibility_caption"]),
        sources: full.into_iter().map(|url| Source { url, width, height, ..Source::default() }).collect(),
    }
}

/// The text between `open` and the next `close` after it.
fn between<'a>(html: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = &html[html.find(open)? + open.len()..];
    Some(&rest[..rest.find(close)?])
}

/// The page at `instagram.com/p/<code>/embed/captioned/`. The error is why there is no post (`SocialFailure`).
pub fn parse_instagram_embed(html: &str, code: &str) -> Result<Post, &'static str> {
    let post = |author: String, text: String, items: Vec<Part>, sound: Option<Sound>| {
        let url = format!("https://www.instagram.com/p/{code}/");
        if items.is_empty() {
            return Err("no-media");
        }
        Ok(Post { platform: Platform::Instagram, id: code.to_owned(), url, author, text, items, sound })
    };
    let context =
        string_after(html, "contextJSON").and_then(|c| serde_json::from_str::<Value>(&c).ok()).unwrap_or_default();
    let data = &context["gql_data"];
    let media =
        if data["shortcode_media"].is_object() { &data["shortcode_media"] } else { &data["xdt_shortcode_media"] };
    if !words(&media["shortcode"]).is_empty() {
        let mut items: Vec<Part> = media["edge_sidecar_to_children"]["edges"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|edge| instagram_item(&edge["node"]))
            .collect();
        if items.is_empty() {
            items.push(instagram_item(media));
        }
        let music = &media["clips_music_attribution_info"];
        let sound = (!words(&music["song_name"]).is_empty()).then(|| Sound {
            title: words(&music["song_name"]),
            artist: words(&music["artist_name"]),
            url: None,
        });
        let caption = words(&media["edge_media_to_caption"]["edges"][0]["node"]["text"]);
        return post(words(&media["owner"]["username"]), caption, items, sound);
    }
    // A single picture comes as plain markup with no data beside it, so its size is not known here.
    let image = between(html, "class=\"EmbeddedMediaImage\"", ">");
    let Some(image) = image else {
        // The embed answers "may be broken, or removed" the same way for a deleted post and a private one.
        let gone = html.contains("contextJSON") || html.contains("EmbedIsBroken");
        return Err(if gone { "not-found" } else { "refused" });
    };
    if between(html, "data-media-type=\"", "\"").is_some_and(|t| t != "GraphImage") {
        return Err("refused");
    }
    let src = between(image, "src=\"", "\"").map(decode_entities).filter(|s| s.starts_with("https://"));
    let caption = between(html, "class=\"Caption\">", "<div class=\"CaptionComments\"").unwrap_or_default();
    let mut caption = caption.to_owned();
    if let Some(start) = caption.find("<a class=\"CaptionUsername\"")
        && let Some(end) = caption[start..].find("</a>")
    {
        caption.replace_range(start..start + end + 4, "");
    }
    let mut text = String::new();
    let mut rest = caption.as_str();
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let Some(end) = rest[open..].find('>') else { break };
        if rest[open..].starts_with("<br") {
            text.push('\n');
        }
        rest = &rest[open + end + 1..];
    }
    text.push_str(rest);
    let author = between(html, "class=\"UsernameText\"", "<").and_then(|a| a.split_once('>')).map_or("", |a| a.1);
    let items = src
        .map(|url| Part {
            thumb: Some(url.clone()),
            sources: vec![Source { url, ..Source::default() }],
            ..Part::default()
        })
        .into_iter()
        .collect();
    post(decode_entities(author), decode_entities(&text).trim().to_owned(), items, None)
}

/// What a downloaded file is, from its first bytes: the extension and MIME type. `sound` when it was asked for as
/// music, so an MP4 of sound is an M4A. The platforms' own labels do not say.
pub fn media_type(b: &[u8], sound: bool) -> (&'static str, &'static str) {
    let at = |from: usize, text: &[u8]| b.get(from..from + text.len()) == Some(text);
    let byte = |i: usize| b.get(i).copied().unwrap_or(0);
    let ext = if byte(0) == 0xff && byte(1) == 0xd8 {
        "jpg"
    } else if at(1, b"PNG") {
        "png"
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        "webp"
    } else if at(0, b"GIF") {
        "gif"
    } else if at(4, b"ftyp") {
        let brand = b.get(8..12).unwrap_or_default();
        match brand {
            b"avif" | b"avis" => "avif",
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" => "heic",
            _ if sound || brand.starts_with(b"M4A") => "m4a",
            _ => "mp4",
        }
    } else if at(0, &[0x1a, 0x45, 0xdf, 0xa3]) {
        "webm"
    } else if at(0, b"ID3") {
        "mp3"
    } else if byte(0) == 0xff && byte(1) & 0xe0 == 0xe0 {
        // A bare MPEG frame: layer 0 is AAC's ADTS header, the others are MP3's.
        if byte(1) & 0x06 == 0 { "aac" } else { "mp3" }
    } else if sound {
        "mp3"
    } else {
        "mp4"
    };
    let mime = match ext {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "webm" => "video/webm",
        "m4a" => "audio/mp4",
        "mp3" => "audio/mpeg",
        "aac" => "audio/aac",
        _ => "video/mp4",
    };
    (ext, mime)
}

/// Whether a file has a sound track. Only an MP4 is looked into; anything else is taken to have one.
pub fn has_sound(bytes: &[u8]) -> bool {
    if bytes.get(4..8) != Some(b"ftyp") {
        return true;
    }
    // "hdlr", then its version and a reserved word, then the kind: "soun" or "vide".
    bytes.windows(16).any(|w| &w[..4] == b"hdlr" && &w[12..] == b"soun")
}

/// How one item of a post is saved: as it is, or changed on this device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    /// The format to save in; None keeps the file's own.
    pub target: Option<&'static str>,
    /// The size field as typed, in MB. Empty, or not a size, sets no limit.
    pub max_mb: String,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub fast: bool,
    pub crop: Option<Crop>,
    /// The item's own quality settings; None uses the ones kept on this device.
    pub settings: Option<Settings>,
}

pub fn max_bytes(max_mb: &str) -> Option<f64> {
    let mb: f64 = max_mb.trim().parse().ok()?;
    (mb > 0.0 && mb.is_finite()).then(|| (mb * 1e6).round())
}

/// Whether a size can be asked for: not of a set of frames, one frame or an icon.
pub fn takes_size(id: Option<&str>) -> bool {
    id.is_none_or(|id| target(id).output != Output::Frames && id != "frame" && id != "ico")
}

#[derive(Debug, PartialEq)]
pub struct Job {
    pub target: &'static str,
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub fast: bool,
    pub crop: Option<Crop>,
    pub max_bytes: Option<f64>,
    pub never_larger: bool,
}

/// What has to be done to a file to save it as asked, or None when it is saved as it came.
pub fn job_for(kind: Kind, name: &str, size: f64, options: &Options) -> Option<Job> {
    let same = sizes::same_format_target(kind, name);
    let converted = options.target.is_some() && options.target != same;
    // A fast cut copies the file's own streams, so it has no size to choose.
    let max = if takes_size(options.target) && !options.fast { max_bytes(&options.max_mb) } else { None };
    let cut = options.start.is_some() || options.end.is_some();
    let fits = max.is_none_or(|max| size <= max);
    if !converted && !cut && crop::is_full(options.crop) && options.settings.is_none() && fits {
        return None;
    }
    let target = options.target.filter(|_| converted).unwrap_or_else(|| sizes::compress_target(kind, name));
    Some(Job {
        target,
        start: options.start,
        end: options.end,
        fast: options.fast && Some(target) == same,
        crop: options.crop,
        max_bytes: max,
        never_larger: !converted,
    })
}

/// Formats pictures with a sound can be saved in.
pub const SOUNDTRACK_TARGETS: &[&str] = &["mp4", "mov", "webm", "mkv"];
/// What a new sound is cut to: the length these apps play over a picture.
pub const DEFAULT_SECONDS: f64 = 15.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_form_of_a_post_link() {
        for (text, platform, id) in [
            ("https://x.com/SpaceX/status/1845442658397049011?s=20", Platform::X, "1845442658397049011"),
            ("mobile.twitter.com/a/statuses/20/photo/2", Platform::X, "20"),
            ("https://fxtwitter.com/i/status/99", Platform::X, "99"),
            ("https://www.instagram.com/p/DdHyaYAifb6/?img_index=2&igsh=abc", Platform::Instagram, "DdHyaYAifb6"),
            ("https://instagram.com/nasa/reel/Chunk8-jurw/", Platform::Instagram, "Chunk8-jurw"),
            ("https://www.instagram.com/reels/Chunk8-jurw", Platform::Instagram, "Chunk8-jurw"),
            (
                "https://www.tiktok.com/@scout2015/video/6718335390845095173?is_from_webapp=1",
                Platform::Tiktok,
                "6718335390845095173",
            ),
            ("https://m.tiktok.com/v/6718335390845095173.html", Platform::Tiktok, "6718335390845095173"),
        ] {
            let link = parse_link(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((link.platform, link.id.as_str()), (platform, id), "{text}");
        }
        assert_eq!(
            parse_link("https://www.tiktok.com/@a.b/photo/7139980461132074283").unwrap().url,
            "https://www.tiktok.com/@a.b/video/7139980461132074283"
        );
        assert_eq!(parse_link("https://vm.tiktok.com/ZMabc123/").unwrap().url, "https://vm.tiktok.com/ZMabc123/");
        assert_eq!(parse_link("https://www.tiktok.com/t/ZTabc123/").unwrap().url, "https://www.tiktok.com/t/ZTabc123/");
    }

    #[test]
    fn finds_links_in_a_message() {
        let found = find_links(
            "look (https://x.com/a/status/11), and https://x.com/b/status/11?s=1https://www.instagram.com/p/ABCDE12/\ntiktok.com/@a/video/123456789.",
        );
        assert_eq!(found.links.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["11", "ABCDE12", "123456789"]);
    }

    #[test]
    fn leaves_other_sites_alone() {
        let other = find_links("https://netflix.com/title/1 https://notx.com/a/status/1 me@x.com/status/1");
        assert!(other.links.is_empty() && other.unsupported.is_empty());
        assert!(find_links("https://evil.com/?u=https%3A%2F%2Fx.com%2Fa%2Fstatus%2F1").links.is_empty());
        assert_eq!(parse_link("https://x.com.evil.com/a/status/1"), None);
        let pages = find_links("https://www.instagram.com/nasa/ https://www.instagram.com/reels/audio/123456/");
        assert_eq!(pages.unsupported.len(), 2);
    }

    fn embed(media: Value) -> String {
        let context = serde_json::json!({ "gql_data": { "shortcode_media": media } }).to_string();
        format!("<script>{{\"contextJSON\":{}}}</script>", Value::String(context))
    }

    fn node(video: bool, url: Option<&str>) -> Value {
        serde_json::json!({
            "is_video": video, "video_url": url, "dimensions": { "width": 1080, "height": 1350 },
            "display_url": "https://scontent.cdninstagram.com/full.jpg",
            "display_resources": [
                { "src": "https://scontent.cdninstagram.com/640.jpg", "config_width": 640, "config_height": 800 },
                { "src": "https://scontent.cdninstagram.com/320.jpg", "config_width": 320, "config_height": 400 },
                { "src": "https://scontent.cdninstagram.com/square.jpg", "config_width": 320, "config_height": 320 },
            ],
        })
    }

    #[test]
    fn splits_a_carousel() {
        let media = serde_json::json!({
            "shortcode": "ABC", "owner": { "username": "nasa" },
            "edge_media_to_caption": { "edges": [{ "node": { "text": "A \"quoted\" \\ caption 🎉" } }] },
            "edge_sidecar_to_children": { "edges": [
                { "node": node(false, None) },
                { "node": node(true, Some("https://scontent.cdninstagram.com/v.mp4")) },
            ] },
        });
        let post = parse_instagram_embed(&embed(media), "ABC").unwrap();
        assert_eq!((post.author.as_str(), post.text.as_str()), ("nasa", "A \"quoted\" \\ caption 🎉"));
        let items: Vec<_> =
            post.items.iter().map(|i| (i.kind, i.sources[0].url.as_str(), i.thumb.as_deref())).collect();
        let small = Some("https://scontent.cdninstagram.com/320.jpg");
        assert_eq!(
            items,
            [
                (Media::Photo, "https://scontent.cdninstagram.com/full.jpg", small),
                (Media::Video, "https://scontent.cdninstagram.com/v.mp4", small)
            ]
        );
    }

    #[test]
    fn keeps_a_held_back_video_and_names_its_song() {
        let mut media = node(true, None);
        media["shortcode"] = "ABC".into();
        media["clips_music_attribution_info"] = serde_json::json!({ "song_name": "Song", "artist_name": "Band" });
        let post = parse_instagram_embed(&embed(media), "ABC").unwrap();
        assert!(post.items[0].kind == Media::Video && post.items[0].sources.is_empty());
        let sound = post.sound.unwrap();
        assert_eq!((sound.title.as_str(), sound.artist.as_str(), sound.url), ("Song", "Band", None));
    }

    #[test]
    fn reads_a_single_picture_from_the_markup() {
        let html = "<div data-media-type=\"GraphImage\"><span class=\"UsernameText\">egg</span><img class=\"EmbeddedMediaImage\" alt=\"x\" src=\"https://scontent.cdninstagram.com/a.jpg?a=1&amp;b=2\" srcset=\"…\"/></div><div class=\"Caption\"><a class=\"CaptionUsername\" href=\"#\">egg</a>Let&#x2019;s go<br/>now <a href=\"#\">#tag</a><div class=\"CaptionComments\">";
        let post = parse_instagram_embed(html, "ABC").unwrap();
        assert_eq!(post.items[0].sources[0].url, "https://scontent.cdninstagram.com/a.jpg?a=1&b=2");
        assert_eq!(post.text, "Let’s go\nnow #tag");
        assert_eq!(post.author, "egg");
    }

    #[test]
    fn tells_a_missing_post_from_another_page() {
        assert_eq!(parse_instagram_embed("{\"contextJSON\":null}", "ABC").unwrap_err(), "not-found");
        assert_eq!(parse_instagram_embed("<title>Login</title>", "ABC").unwrap_err(), "refused");
    }

    #[test]
    fn knows_the_source_of_an_embed_page() {
        let html = "<a href=\"https://www.instagram.com/p/DdHyaYAifb6/?utm_source=ig_embed\">…\"contextJSON\":\"{}\"";
        assert_eq!(instagram_page_code(html), Some("DdHyaYAifb6"));
        let escaped =
            "{\"contextJSON\":\"{\\\"url\\\":\\\"https:\\/\\/www.instagram.com\\/reel\\/BA-pQFBG8HZ\\/\\\"}\"}";
        assert_eq!(instagram_page_code(escaped), Some("BA-pQFBG8HZ"));
        assert_eq!(instagram_page_code("look https://www.instagram.com/p/DdHyaYAifb6/"), None);
    }

    #[test]
    fn saves_a_file_as_it_came_until_asked() {
        let photo = |o: &Options| job_for(Kind::Image, "a.jpg", 700_000.0, o);
        let video = |o: &Options| job_for(Kind::Video, "a.mp4", 3_000_000.0, o);
        let with = |target, max_mb: &str| Options { target, max_mb: max_mb.into(), ..Options::default() };
        assert_eq!(photo(&Options::default()), None);
        assert_eq!(photo(&with(Some("jpg"), "")), None);
        assert_eq!(video(&with(None, "5")), None);
        assert_eq!(video(&with(None, "abc")), None);
        let sized = video(&with(None, "1.5")).unwrap();
        assert_eq!((sized.target, sized.max_bytes, sized.never_larger), ("mp4", Some(1_500_000.0), true));
        let cropped = Options { crop: Some(Crop { x: 0.0, y: 0.0, w: 0.5, h: 1.0 }), ..Options::default() };
        assert_eq!(job_for(Kind::Image, "a.heic", 9.0, &cropped).unwrap().target, "jpg");
        let gif = video(&with(Some("gif"), "")).unwrap();
        assert_eq!((gif.target, gif.max_bytes, gif.never_larger), ("gif", None, false));
        let fast = video(&Options { start: Some(1.0), fast: true, max_mb: "1".into(), ..Options::default() }).unwrap();
        assert_eq!((fast.target, fast.fast, fast.max_bytes), ("mp4", true, None));
        assert_eq!(video(&with(Some("frame"), "1")).unwrap().max_bytes, None);
    }

    #[test]
    fn names_a_file_by_its_bytes() {
        let track = |kind: &str| [b"hdlr".as_slice(), &[0; 8], kind.as_bytes()].concat();
        let mp4 = [&[0, 0, 0, 24][..], b"ftypisom"].concat();
        assert!(!has_sound(&[mp4.clone(), track("vide")].concat()));
        assert!(has_sound(&[mp4.clone(), track("vide"), track("soun")].concat()));
        assert!(has_sound(b"ID3\x04"));
        assert_eq!(media_type(&[0xff, 0xd8, 0xff], false).0, "jpg");
        assert_eq!(media_type(b"RIFF\0\0\0\0WEBP", false).0, "webp");
        assert_eq!(media_type(&mp4, false), ("mp4", "video/mp4"));
        assert_eq!(media_type(&mp4, true), ("m4a", "audio/mp4"));
        assert_eq!(media_type(b"ID3\x04", true).0, "mp3");
        assert_eq!(media_type(&[0xff, 0xfb, 0x90], true).0, "mp3");
        assert_eq!(media_type(&[0xff, 0xf1, 0x50], true).0, "aac");
    }

    #[test]
    fn plays_part_of_a_sound_under_the_pictures() {
        use crate::calc::tool::pictures::args::{Job, SoundCut, soundtrack};
        use crate::calc::tool::pictures::settings::parse;
        let mut settings = parse("");
        settings.video.remove_audio = true;
        settings.video.codec = "copy".into();
        let cut = SoundCut { start: 12.5, seconds: 10.0, fade_out: true };
        let plan = soundtrack(3, "mp3", &cut, "mp4", &settings, &Job::default());
        assert_eq!(plan.inputs, ["frame_00001.png", "frame_00002.png", "frame_00003.png", "sound.mp3"]);
        assert_eq!(plan.span, Some(10.0));
        assert_eq!(
            plan.args[..10],
            ["-framerate", "3000/10000", "-i", "frame_%05d.png", "-ss", "12.5", "-t", "10", "-i", "sound.mp3"]
        );
        assert!(plan.args.join(" ").contains("-map 0:v:0 -map 1:a:0"));
        for wanted in ["libx264", "aac", "afade=t=out:st=8.5:d=1.5"] {
            assert!(plan.args.iter().any(|a| a == wanted), "{wanted}");
        }
        assert_eq!(plan.args[plan.args.len() - 3..], ["-t", "10", "output.mp4"]);
        let short = SoundCut { start: 0.0, seconds: 2.0, fade_out: true };
        let webm = soundtrack(1, "m4a", &short, "webm", &parse(""), &Job::default()).args;
        let filter = webm.iter().position(|a| a == "-af").map(|i| webm[i + 1].clone()).unwrap();
        assert!(filter.starts_with("afade=t=out:st=1:d=1,aformat="));
        assert!(!webm.iter().any(|a| a == "-ss"));
    }
}
