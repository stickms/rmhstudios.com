//! Link previews: reading a page's metadata (`lib/unfurl/parse.ts`) and the unfurler (`unfurl.server.ts`), which asks
//! through `safe_fetch`, reads no more than a number of bytes, and keeps what it found under Node's key in Redis.
//! No picture is ever handed to a browser but through `/api/image-proxy`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::Write;
use std::time::Duration;

use http::{HeaderMap, HeaderValue, header};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::App;
use crate::js::{self, Cut, Json};
use crate::safe_fetch::{self, Fetched, Options, Refused};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Meta {
    pub title: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
    pub site_name: Option<String>,
}

fn is_tracking(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["utm_", "ga_", "mc_", "_hs"].iter().any(|start| name.starts_with(start))
        || [
            "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "igshid", "mkt_tok", "yclid", "twclid",
            "vero_id", "s_kwcid", "ref", "ref_src", "ref_url", "referrer", "source",
        ]
        .contains(&name.as_str())
}

/// `localeCompare` as far as query parameters need it: spaces and signs, then digits, then letters, whose case counts
/// last. What is outside ASCII sorts behind, by its code.
fn compare(a: &str, b: &str) -> Ordering {
    const SIGNS: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";
    let place = |c: char| match SIGNS.find(c) {
        Some(at) => (0, at as u32),
        None => (1, u32::from(c.to_ascii_lowercase())),
    };
    let capital = |c: char| c.is_ascii_uppercase();
    a.chars().map(place).cmp(b.chars().map(place)).then_with(|| a.chars().map(capital).cmp(b.chars().map(capital)))
}

fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// The string a link is kept under (`canonicalizeUrl`). None for what is no absolute http(s) URL.
pub fn canonicalize_url(raw: &str) -> Option<String> {
    let mut url = Url::parse(js::trim(raw)).ok()?;
    if !is_web(&url) || url.host_str().is_none_or(str::is_empty) {
        return None;
    }
    url.set_fragment(None);
    url.set_username("").ok()?;
    url.set_password(None).ok()?;
    let mut kept: Vec<(String, String)> =
        url.query_pairs().filter(|(key, _)| !is_tracking(key)).map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
    kept.sort_by(|a, b| compare(&a.0, &b.0).then_with(|| compare(&a.1, &b.1)));
    url.set_query(None);
    if !kept.is_empty() {
        url.query_pairs_mut().extend_pairs(kept);
    }
    Some(url.into())
}

/// The host without `www.` (`hostOf`).
pub fn host_of(raw: &str) -> String {
    let Ok(url) = Url::parse(raw) else { return String::new() };
    without_www(url.host_str().unwrap_or_default()).to_owned()
}

pub fn without_www(host: &str) -> &str {
    host.get(..4).filter(|start| start.eq_ignore_ascii_case("www.")).map_or(host, |_| &host[4..])
}

/// One entity at the start of `text`: what it stands for and its length.
fn entity(text: &str) -> Option<(String, usize)> {
    let rest = text.strip_prefix('&')?;
    let (body, radix, digits) = if let Some(number) = rest.strip_prefix('#') {
        match number.strip_prefix(['x', 'X']) {
            Some(hex) => (2, 16, hex),
            None => (1, 10, number),
        }
    } else {
        (0, 0, rest)
    };
    let allowed = |c: char| if radix == 0 { c.is_ascii_alphabetic() } else { c.is_digit(radix) };
    let length = digits.find(|c| !allowed(c)).unwrap_or(digits.len());
    if length == 0 || !digits[length..].starts_with(';') {
        return None;
    }
    let whole = 1 + body + length + 1;
    let written = &text[..whole];
    let meant = if radix == 0 {
        match digits[..length].to_ascii_lowercase().as_str() {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => None,
        }
    } else {
        // `decodeNumericEntities`: a number that is no character stays as written.
        u32::from_str_radix(&digits[..length], radix).ok().and_then(char::from_u32)
    };
    Some((meant.map_or_else(|| written.to_owned(), String::from), whole))
}

fn decode_entities(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (meant, length) = entity(rest).unwrap_or_else(|| ("&".to_owned(), 1));
        out.push_str(&meant);
        rest = &rest[length..];
    }
    out.push_str(rest);
    out
}

fn clean(value: Option<&str>) -> Option<String> {
    let text = js::one_line(&decode_entities(value?));
    (!text.is_empty()).then_some(text)
}

/// Real `<meta>` and `<link>` tags are a few hundred bytes; anything longer is skipped.
const MOST_TAG: usize = 4096;

fn starts_ci(html: &str, at: usize, needle: &str) -> bool {
    html.as_bytes()[at..].get(..needle.len()).is_some_and(|there| there.eq_ignore_ascii_case(needle.as_bytes()))
}

/// The first place of `needle`, which starts with `<`, at or after `from`, in either case.
fn find_ci(html: &str, needle: &str, from: usize) -> Option<usize> {
    html.get(from..)?.match_indices('<').map(|(at, _)| from + at).find(|at| starts_ci(html, *at, needle))
}

/// The attribute text of every `<name …>` tag, in order. A forward-only scan: linear on a hostile page.
fn tag_bodies<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find_ci(html, &open, from) {
        let after = at + open.len();
        // `<metadata>` is not a `<meta>`.
        if html.as_bytes().get(after).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            from = after;
            continue;
        }
        let Some(gt) = html[after..].find('>').map(|gt| after + gt) else { break };
        from = gt + 1;
        if js::len(&html[after..gt]) <= MOST_TAG {
            out.push(&html[after..gt]);
        }
    }
    out
}

/// `name="value"`, `name='value'`, `name=value` and bare names. Names are lowercased; the first one wins.
fn attributes(body: &str) -> HashMap<String, &str> {
    let mut attrs = HashMap::new();
    let bytes = body.as_bytes();
    let n = bytes.len();
    let space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c);
    let skip = |mut i: usize| {
        while i < n && space(bytes[i]) {
            i += 1;
        }
        i
    };
    let mut i = 0;
    while i < n {
        while i < n && (space(bytes[i]) || bytes[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < n && !space(bytes[i]) && !matches!(bytes[i], b'=' | b'/' | b'>') {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let name = body[start..i].to_lowercase();
        i = skip(i);
        let mut value = "";
        if i < n && bytes[i] == b'=' {
            i = skip(i + 1);
            match bytes.get(i) {
                Some(&quote @ (b'"' | b'\'')) => {
                    let Some(end) = body[i + 1..].find(char::from(quote)).map(|end| i + 1 + end) else { break };
                    value = &body[i + 1..end];
                    i = end + 1;
                }
                _ => {
                    let from = i;
                    while i < n && !space(bytes[i]) && !matches!(bytes[i], b'"' | b'\'' | b'>') {
                        i += 1;
                    }
                    value = &body[from..i];
                }
            }
        }
        attrs.entry(name).or_insert(value);
    }
    attrs
}

fn document_title(html: &str) -> Option<&str> {
    let open = find_ci(html, "<title", 0)?;
    let gt = open + 6 + html[open + 6..].find('>')?;
    let close = find_ci(html, "</title>", gt + 1)?;
    Some(&html[gt + 1..close])
}

/// `og:*` first, `twitter:*` next, then `<title>` and `<meta name="description">` (`parseOpenGraph`).
pub fn parse_open_graph(html: &str) -> Meta {
    let mut meta: HashMap<String, &str> = HashMap::new();
    for body in tag_bodies(html, "meta") {
        let attrs = attributes(body);
        let key = attrs.get("property").or_else(|| attrs.get("name")).or_else(|| attrs.get("itemprop"));
        let key = js::trim(key.copied().unwrap_or_default()).to_lowercase();
        if let (false, Some(content)) = (key.is_empty(), attrs.get("content")) {
            meta.entry(key).or_insert(content);
        }
    }
    let pick = |keys: &[&str]| keys.iter().find_map(|key| clean(meta.get(*key).copied()));
    Meta {
        title: pick(&["og:title", "twitter:title"]).or_else(|| clean(document_title(html))),
        description: pick(&["og:description", "twitter:description", "description"]),
        image: pick(&["og:image:secure_url", "og:image:url", "og:image", "twitter:image", "twitter:image:src"]),
        site_name: pick(&["og:site_name", "application-name"]),
    }
}

/// The best icon a page declares, else Google's favicon service (`siteIconUrl`). `.ico` cannot be re-encoded.
pub fn site_icon_url(html: &str, page_url: &str) -> Option<String> {
    let page = Url::parse(page_url).ok()?;
    let (mut touch, mut icon) = (None, None);
    for body in tag_bodies(html, "link") {
        let attrs = attributes(body);
        let rel = attrs.get("rel").copied().unwrap_or_default().to_lowercase();
        let has = |name: &str| rel.split(js::is_space).any(|one| one == name);
        let Some(href) = clean(attrs.get("href").copied()) else { continue };
        let Some(absolute) = page.join(&href).ok().filter(is_web) else { continue };
        if touch.is_none() && (has("apple-touch-icon") || has("apple-touch-icon-precomposed")) {
            touch = Some(String::from(absolute));
        } else if icon.is_none() && has("icon") && !absolute.path().to_ascii_lowercase().ends_with(".ico") {
            icon = Some(String::from(absolute));
        }
    }
    touch.or(icon).or_else(|| {
        let host = js::encode_component(page.host_str().unwrap_or_default());
        Some(format!("https://www.google.com/s2/favicons?domain={host}&sz=64"))
    })
}

/// An unfurled picture through our own proxy. None for what is not absolute http(s) (`proxiedImageUrl`).
pub fn proxied_image_url(src: Option<&str>, base: Option<&str>) -> Option<String> {
    let src = src.filter(|src| !src.is_empty())?;
    let absolute = match base.filter(|base| !base.is_empty()) {
        Some(base) => Url::parse(base).ok()?.join(src).ok()?,
        None => Url::parse(src).ok()?,
    };
    is_web(&absolute).then(|| format!("/api/image-proxy?url={}", js::encode_component(absolute.as_str())))
}

/// A title a bot wall serves in place of the page, which is no title.
pub fn is_wall_title(title: &str) -> bool {
    let title = js::trim(title).to_ascii_lowercase();
    let word = |start: &str| {
        title.strip_prefix(start).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    };
    ["just a moment", "access denied", "forbidden", "403", "please wait"].iter().any(|start| word(start))
        || ["attention required", "verifying you are human", "are you a robot", "security check"]
            .iter()
            .any(|start| title.starts_with(start))
}

/// The JSON oEmbed endpoint a page declares, absolute and https (`oembedEndpoint`).
pub fn oembed_endpoint(html: &str, page_url: &str) -> Option<String> {
    tag_bodies(html, "link").into_iter().find_map(|body| {
        let attrs = attributes(body);
        if !attrs.get("type").is_some_and(|t| t.to_lowercase() == "application/json+oembed") {
            return None;
        }
        let href = clean(attrs.get("href").copied())?;
        let absolute = Url::parse(page_url).ok()?.join(&href).ok()?;
        (absolute.scheme() == "https").then(|| absolute.into())
    })
}

/// Providers whose pages give a bot little but who answer oEmbed for any public URL.
const PROVIDERS: [(&[&str], &str); 7] = [
    (&["youtube.com", "youtu.be"], "https://www.youtube.com/oembed?format=json&url="),
    (&["vimeo.com"], "https://vimeo.com/api/oembed.json?url="),
    (&["x.com", "twitter.com"], "https://publish.twitter.com/oembed?omit_script=1&url="),
    (&["tiktok.com"], "https://www.tiktok.com/oembed?url="),
    (&["open.spotify.com"], "https://open.spotify.com/oembed?url="),
    (&["soundcloud.com"], "https://soundcloud.com/oembed?format=json&url="),
    (&["reddit.com"], "https://www.reddit.com/oembed?url="),
];

pub fn known_oembed_endpoint(page_url: &str) -> Option<String> {
    let host = Url::parse(page_url).ok()?.host_str().unwrap_or_default().to_ascii_lowercase();
    let is = |of: &&str| host == *of || host.strip_suffix(of).is_some_and(|sub| sub.ends_with('.'));
    let (_, endpoint) = PROVIDERS.iter().find(|(hosts, _)| hosts.iter().any(is))?;
    Some(format!("{endpoint}{}", js::encode_component(page_url)))
}

/// What a link card can use of an oEmbed answer (`metaFromOembed`).
pub fn meta_from_oembed(json: &Json) -> Meta {
    let text = |name: &str| clean(json.get(name).and_then(Json::as_str));
    // A post has no title, only its HTML: the text of its first paragraph.
    let html = js::head(json.get("html").and_then(Json::as_str).unwrap_or_default(), 16_384);
    let paragraph = find_ci(html, "<p", 0).and_then(|open| {
        let gt = open + html[open..].find('>')?;
        let close = find_ci(html, "</p>", gt)?;
        clean(Some(&without_tags(&html[gt + 1..close])))
    });
    let (author, title) = (text("author_name"), text("title"));
    Meta {
        description: if title.is_some() { author.clone().or(paragraph) } else { paragraph },
        title: title.or(author),
        image: text("thumbnail_url"),
        site_name: text("provider_name"),
    }
}

/// `html.replace(/<[^>]*>/g, ' ')`.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else { break };
        out.push_str(&rest[..open]);
        out.push(' ');
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/* ── Reading a page ──────────────────────────────────────────────────────── */

/// Takes what is written up to `most` bytes, and then refuses. It never says that it took nothing: Brotli's writer would
/// offer the same bytes again for ever.
struct Head {
    out: Vec<u8>,
    most: usize,
}

impl Write for Head {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let take = data.len().min(self.most - self.out.len());
        if take == 0 && !data.is_empty() {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        self.out.extend_from_slice(&data[..take]);
        Ok(take)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

enum Unpacking {
    Plain(Head),
    Gzip(flate2::write::MultiGzDecoder<Head>),
    Deflate(flate2::write::ZlibDecoder<Head>),
    Brotli(Box<brotli::DecompressorWriter<Head>>),
}

impl Unpacking {
    fn new(encoding: &str, most: usize) -> Unpacking {
        let head = Head { out: Vec::new(), most };
        match encoding {
            "gzip" | "x-gzip" => Unpacking::Gzip(flate2::write::MultiGzDecoder::new(head)),
            "deflate" => Unpacking::Deflate(flate2::write::ZlibDecoder::new(head)),
            "br" => Unpacking::Brotli(Box::new(brotli::DecompressorWriter::new(head, 4096))),
            _ => Unpacking::Plain(head),
        }
    }

    fn head(&self) -> &Head {
        match self {
            Unpacking::Plain(head) => head,
            Unpacking::Gzip(decoder) => decoder.get_ref(),
            Unpacking::Deflate(decoder) => decoder.get_ref(),
            Unpacking::Brotli(decoder) => decoder.get_ref(),
        }
    }

    /// Whether that is all that is wanted.
    fn push(&mut self, data: &[u8]) -> Result<bool, Refused> {
        let written = match self {
            Unpacking::Plain(head) => head.write_all(data),
            Unpacking::Gzip(decoder) => decoder.write_all(data).and_then(|()| decoder.flush()),
            Unpacking::Deflate(decoder) => decoder.write_all(data).and_then(|()| decoder.flush()),
            Unpacking::Brotli(decoder) => decoder.write_all(data).and_then(|()| decoder.flush()),
        };
        let full = self.head().out.len() >= self.head().most;
        match written {
            Err(error) if !full => Err(Refused::Failed(error.to_string())),
            _ => Ok(full),
        }
    }
}

/// At most `most` bytes of a body, unpacked, as text (`readCapped`): a longer one is cut there, and no more is read.
pub async fn read_capped(mut fetched: Fetched, most: usize) -> Result<String, Refused> {
    let encoding = fetched.header("content-encoding").unwrap_or_default().trim().to_ascii_lowercase();
    let mut unpacking = Unpacking::new(&encoding, most);
    while let Some(data) = fetched.chunk().await? {
        if unpacking.push(&data)? {
            break;
        }
    }
    let out = &unpacking.head().out;
    let out = out.strip_prefix(b"\xef\xbb\xbf").unwrap_or(out);
    Ok(String::from_utf8_lossy(out).into_owned())
}

/* ── Unfurling ───────────────────────────────────────────────────────────── */

const MOST_BYTES: usize = 512 * 1024;
const PATIENCE: Duration = Duration::from_secs(4);
const KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);
const USER_AGENT: &str = "Mozilla/5.0 (compatible; RMHStudiosBot/1.0; +https://rmhstudios.com)";

/// What is kept in Redis and returned.
#[derive(Debug, Serialize, Deserialize)]
pub struct Unfurled {
    pub url: String,
    pub title: Option<Cut>,
    pub description: Option<Cut>,
    pub image: Option<String>,
    pub site: String,
}

fn is_html(content_type: Option<&str>) -> bool {
    let Some(content_type) = content_type.filter(|t| !t.is_empty()) else { return true };
    let kind = js::trim(content_type.split(';').next().unwrap_or_default()).to_ascii_lowercase();
    matches!(kind.as_str(), "text/html" | "application/xhtml+xml" | "")
}

/// The record of a page's HTML, or None when it says nothing usable.
fn record(canonical: &str, html: &str) -> Result<Option<Unfurled>, serde_json::Error> {
    let meta = parse_open_graph(html);
    if meta.title.is_none() && meta.description.is_none() {
        return Ok(None);
    }
    let cut = |value: Option<String>, most| value.map(|value| Cut::shortened(&value, most)).transpose();
    Ok(Some(Unfurled {
        url: canonical.to_owned(),
        title: cut(meta.title, 200)?,
        description: cut(meta.description, 400)?,
        image: proxied_image_url(meta.image.as_deref(), Some(canonical)),
        site: meta.site_name.unwrap_or_else(|| host_of(canonical)),
    }))
}

/// Why there is no answer: the guard refused it, or something broke that Node does not catch either.
#[derive(Debug)]
pub enum Failed {
    Disallowed,
    Broke(String),
}

/// `unfurl`. None when the link cannot be unfurled.
pub async fn unfurl(app: &App, raw: &str) -> Result<Option<Unfurled>, Failed> {
    let Some(canonical) = canonicalize_url(raw) else { return Ok(None) };
    let key = format!("unfurl:{canonical}");
    if let Some(redis) = &app.redis
        && let Some(kept) = redis.get(&key).await
        && let Ok(kept) = serde_json::from_slice::<Unfurled>(&kept)
    {
        return Ok(Some(kept));
    }

    let mut headers = HeaderMap::new();
    headers.insert(header::USER_AGENT, HeaderValue::from_static(USER_AGENT));
    headers.insert(header::ACCEPT, HeaderValue::from_static("text/html,application/xhtml+xml;q=0.9,*/*;q=0.1"));
    headers.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("en"));
    let options = Options { allow_http: true, timeout: PATIENCE, max_redirects: 3, headers, ..Options::default() };
    let page = match safe_fetch::fetch(&canonical, options).await {
        Ok(page) => page,
        Err(Refused::Ssrf(_)) => return Err(Failed::Disallowed),
        Err(_) => return Ok(None),
    };
    if !page.status.is_success() || !is_html(page.header("content-type")) {
        return Ok(None);
    }
    let html = read_capped(page, MOST_BYTES).await.map_err(|error| Failed::Broke(error.to_string()))?;
    let broke = |error: serde_json::Error| Failed::Broke(error.to_string());
    let Some(out) = record(&canonical, &html).map_err(broke)? else { return Ok(None) };
    if let Some(redis) = &app.redis {
        redis.set(&key, &js::stringify(&out).map_err(broke)?, KEPT_FOR).await;
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn some(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    /// Brotli's writer offers what was not taken again, for ever, and each page that did so kept a thread of the server.
    #[test]
    fn a_page_longer_than_is_read_is_cut_and_ends() {
        let page = "<p>words</p>".repeat(100_000);
        let gzip = {
            let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            writer.write_all(page.as_bytes()).unwrap();
            writer.finish().unwrap()
        };
        let deflate = {
            let mut writer = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            writer.write_all(page.as_bytes()).unwrap();
            writer.finish().unwrap()
        };
        let brotli = {
            let mut writer = brotli::CompressorWriter::new(Vec::new(), 4096, 5, 22);
            writer.write_all(page.as_bytes()).unwrap();
            writer.into_inner()
        };
        for (encoding, packed) in
            [("", page.clone().into_bytes()), ("gzip", gzip), ("deflate", deflate), ("br", brotli)]
        {
            for most in [5_000, 512 * 1024, page.len()] {
                let (told, done) = std::sync::mpsc::channel();
                let packed = packed.clone();
                // On a thread of its own: what does not end fails here and does not hang the tests.
                std::thread::spawn(move || {
                    let mut unpacking = Unpacking::new(encoding, most);
                    let full = packed.chunks(1000).any(|piece| unpacking.push(piece).unwrap());
                    let out = unpacking.head().out.clone();
                    drop(unpacking);
                    told.send((full, out))
                });
                let (full, out) = done
                    .recv_timeout(Duration::from_secs(20))
                    .unwrap_or_else(|_| panic!("{encoding:?} at {most} never ends"));
                assert!(full, "{encoding:?} at {most}");
                assert!(out == page.as_bytes()[..most], "{encoding:?} at {most}");
            }
        }
    }

    /// `lib/__tests__/unfurl.test.ts`.
    #[test]
    fn what_a_page_says_in_its_order() {
        let all = parse_open_graph(
            r#"<html><head><title>Document title</title>
            <meta name="twitter:title" content="Twitter title"><meta property="og:title" content="OG title">
            <meta name="twitter:description" content="TD"><meta property="og:description" content="OD">
            <meta property="og:image" content="https://cdn.example.com/og.png"><meta property="og:site_name" content="Example">
            </head></html>"#,
        );
        assert_eq!(
            all,
            Meta {
                title: some("OG title"),
                description: some("OD"),
                image: some("https://cdn.example.com/og.png"),
                site_name: some("Example")
            }
        );
        let plain = parse_open_graph("<title>  Document\n  title </title><meta name=\"description\" content=\"P\">");
        assert_eq!((plain.title, plain.description, plain.image), (some("Document title"), some("P"), None));
        let quoted = parse_open_graph(
            r#"<meta content='Ben &amp; Jerry&#39;s' property='og:title'><meta property="og:description" content="a &lt;b&gt; c">"#,
        );
        assert_eq!((quoted.title, quoted.description), (some("Ben & Jerry's"), some("a <b> c")));
        let numbers = parse_open_graph(
            r#"<meta property="og:title" content="&#128640; &#x1F680; &#99999999; &#xD800; &#12abc; &#38;amp;">"#,
        );
        assert_eq!(numbers.title, some("🚀 🚀 &#99999999; &#xD800; &#12abc; &amp;"));
        let odd =
            parse_open_graph("<metadata foo><meta charset=utf-8><meta data-x property=og:title content=Unquoted>");
        assert_eq!(odd.title, some("Unquoted"));
        assert_eq!(parse_open_graph("<head><Title lang=\"en\">Doc</tItle></head>").title, some("Doc"));
        assert_eq!(parse_open_graph("<html><body><p>hello</p></body></html>"), Meta::default());
    }

    #[test]
    fn one_link_one_key() {
        assert_eq!(
            canonicalize_url("https://Example.com:443/post?b=2&utm_source=x&a=1&fbclid=zz#section"),
            some("https://example.com/post?a=1&b=2")
        );
        assert_eq!(
            canonicalize_url("https://example.com/?utm_campaign=spring"),
            canonicalize_url("https://EXAMPLE.com#top")
        );
        assert_eq!(canonicalize_url("http://u:p@a.test/x?q=a+b&Q=%26"), some("http://a.test/x?q=a+b&Q=%26"));
        for bad in ["javascript:alert(1)", "data:text/html,<b>x", "/relative/path", "not a url", "file:///etc/passwd"] {
            assert_eq!(canonicalize_url(bad), None, "{bad}");
        }
        assert_eq!(host_of("https://www.example.com/x"), "example.com");
        assert_eq!(host_of("nope"), "");
    }

    #[test]
    fn every_picture_goes_through_the_proxy() {
        assert_eq!(
            proxied_image_url(Some("/img/hero.png"), Some("https://example.com/post")),
            some("/api/image-proxy?url=https%3A%2F%2Fexample.com%2Fimg%2Fhero.png")
        );
        assert_eq!(proxied_image_url(Some("data:image/png;base64,AAAA"), None), None);
        assert_eq!(proxied_image_url(None, None), None);
        let touch = r#"<link rel="icon" href="/favicon.png"><link rel='apple-touch-icon' href='/touch.png'>"#;
        assert_eq!(site_icon_url(touch, "https://a.test/post/1"), some("https://a.test/touch.png"));
        assert_eq!(
            site_icon_url(r#"<link rel="shortcut icon" href="/favicon.ico">"#, "https://b.test/"),
            some("https://www.google.com/s2/favicons?domain=b.test&sz=64")
        );
    }

    #[test]
    fn walls_providers_and_oembed() {
        for title in ["Just a moment...", " 403 Forbidden", "Attention Required! | x"] {
            assert!(is_wall_title(title), "{title}");
        }
        assert!(!is_wall_title("Forbiddenness") && !is_wall_title("A 403"));
        assert!(
            known_oembed_endpoint("https://www.youtube.com/watch?v=1")
                .unwrap()
                .starts_with("https://www.youtube.com/oembed")
        );
        assert_eq!(known_oembed_endpoint("https://notx.com/"), None);
        let link = r#"<link type="application/json+oembed" href="http://a.test/o"><link type="application/json+OEmbed" href="/o?x=1">"#;
        assert_eq!(oembed_endpoint(link, "https://b.test/p"), some("https://b.test/o?x=1"));
        let post = Json::parse(br#"{"author_name":"A","html":"<blockquote><p lang=\"en\">Hi<br>there</p></blockquote>","provider_name":"X"}"#);
        let meta = meta_from_oembed(&post.unwrap());
        assert_eq!((meta.title, meta.description), (some("A"), some("Hi there")));
    }

    #[test]
    fn a_hostile_page_is_read_in_a_line() {
        for html in [
            "<meta ".repeat(90_000),
            "<link ".repeat(90_000),
            "<title>".repeat(75_000),
            format!("<meta {}>", "a".repeat(500_000)),
            format!("<meta {}>", "a".repeat(4000)).repeat(120),
        ] {
            let started = Instant::now();
            parse_open_graph(&html);
            site_icon_url(&html, "https://evil.test/");
            assert!(started.elapsed() < Duration::from_secs(1));
        }
    }

    #[test]
    fn a_record_as_node_keeps_it() {
        let html = format!(r#"<meta property="og:title" content="{}👍x">"#, "a".repeat(198));
        let out = record("https://example.com/post", &html).unwrap().unwrap();
        let json = String::from_utf8(js::stringify(&out).unwrap()).unwrap();
        let title = format!("{}\\ud83d…", "a".repeat(198));
        assert_eq!(
            json,
            format!(
                r#"{{"url":"https://example.com/post","title":"{title}","description":null,"image":null,"site":"example.com"}}"#
            )
        );
        assert_eq!(serde_json::from_str::<Unfurled>(&json).unwrap().site, "example.com");
        assert!(record("https://example.com/", "<body>nothing</body>").unwrap().is_none());
        assert!(is_html(None) && is_html(Some("Text/HTML; charset=x")) && !is_html(Some("application/pdf")));
    }

    #[test]
    fn a_body_is_cut_at_its_cap_however_it_is_packed() {
        let text = "x".repeat(100_000);
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gzip.write_all(text.as_bytes()).unwrap();
        for (encoding, data) in [("", text.into_bytes()), ("gzip", gzip.finish().unwrap())] {
            let mut unpacking = Unpacking::new(encoding, 1000);
            assert!(unpacking.push(&data).unwrap(), "{encoding}");
            assert_eq!(unpacking.head().out.len(), 1000, "{encoding}");
        }
        assert!(Unpacking::new("gzip", 10).push(b"not gzip at all, no").is_err());
    }
}
