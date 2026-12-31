//! `headlines.server.ts`: what happened outside, fetched and cleaned. All of it is somebody else's text, which only
//! goes into a prompt as data.

use std::sync::LazyLock;
use std::time::Duration;

use base64::Engine;
use http::Method;
use roxmltree::Node;
use sha2::{Digest, Sha256};
use site_api::js::{self, At};
use tokio::sync::Mutex;
use url::Url;

use super::config::{HEADLINE_MAX_AGE_H, HOUR};
use super::net;
use super::persona::squeeze;

const FEEDS: [&str; 3] = [
    "https://news.google.com/rss?hl=en-US&gl=US&ceid=US:en",
    "https://news.google.com/rss/headlines/section/topic/TECHNOLOGY?hl=en-US&gl=US&ceid=US:en",
    "https://news.google.com/rss/headlines/section/topic/BUSINESS?hl=en-US&gl=US&ceid=US:en",
];
const PATIENCE: Duration = Duration::from_secs(8);
const MOST: usize = 1_000_000;
const AGENT: &str = "Mozilla/5.0 (compatible; RMHStudios/1.0)";

#[derive(Clone)]
pub struct Headline {
    pub key: String,
    pub title: String,
    pub summary: String,
    pub source: String,
    pub url: String,
    pub published: At,
}

fn feeds() -> Vec<String> {
    let Ok(raw) = std::env::var("BOT_NEWS_FEEDS") else { return FEEDS.map(str::to_owned).to_vec() };
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',') {
        if let Ok(url) = Url::parse(js::trim(part))
            && url.scheme() == "https"
            && !out.iter().any(|known| known == url.as_str())
        {
            out.push(url.into());
        }
    }
    out
}

fn entity(body: &str) -> Option<String> {
    if let Some(number) = body.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        let c = code.ok().filter(|&code| code > 0).and_then(char::from_u32);
        return Some(c.map_or_else(|| " ".to_owned(), String::from));
    }
    let named = match body.to_lowercase().as_str() {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "ndash" => "–",
        "mdash" => "—",
        "hellip" => "…",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        _ => return None,
    };
    Some(named.to_owned())
}

/// What stands between `&` and `;`, if it is shaped like an entity.
fn reference(after: &str) -> Option<&str> {
    let body = &after[..after.find(';')?];
    let shaped = match body.strip_prefix('#') {
        Some(n) => match n.strip_prefix(['x', 'X']) {
            Some(hex) => !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()),
            None => !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()),
        },
        None => !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphabetic()),
    };
    shaped.then_some(body)
}

fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        match reference(rest).and_then(|body| Some((body.len(), entity(body)?))) {
            Some((length, said)) => {
                out.push_str(&said);
                rest = &rest[length + 1..];
            }
            None => out.push('&'),
        }
    }
    out.push_str(rest);
    out
}

/// Every `<…>` to a space; with `blocks`, a script or a style with all it holds first.
fn strip_tags(text: &str) -> String {
    let mut whole = text.to_owned();
    for tag in ["script", "style"] {
        loop {
            let lower = whole.to_ascii_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else { break };
            let Some(end) = lower[start..].find(&format!("</{tag}")).map(|at| start + at) else { break };
            let Some(close) = lower[end..].find('>').map(|at| end + at) else { break };
            whole.replace_range(start..=close, " ");
        }
    }
    let mut out = String::with_capacity(whole.len());
    let mut rest = whole.as_str();
    while let Some((before, after)) = rest.split_once('<') {
        let Some((_, after)) = after.split_once('>') else { break };
        out.push_str(before);
        out.push(' ');
        rest = after;
    }
    out.push_str(rest);
    out
}

/// HTML or text in, one line of plain text out.
fn plain(text: Option<&str>) -> String {
    let Some(text) = text else { return String::new() };
    // Twice: a feed escaped twice is markup after the first.
    let text = strip_tags(&decode_entities(&strip_tags(text)));
    let text: String = text.chars().map(|c| if c < ' ' || c == '\u{7f}' { ' ' } else { c }).collect();
    js::trim(&squeeze(&text, js::is_space, 1, " ")).to_owned()
}

fn cap(text: &str, most: usize) -> String {
    if js::len(text) <= most {
        return text.to_owned();
    }
    format!("{}…", js::head(text, most - 1).trim_end_matches(js::is_space))
}

fn normalised(link: &str) -> Option<String> {
    let mut url = Url::parse(js::trim(link)).ok()?;
    if !["http", "https"].contains(&url.scheme()) {
        return None;
    }
    url.set_fragment(None);
    Some(url.into())
}

fn host(url: &str) -> String {
    Url::parse(url).ok().and_then(|url| url.host_str().map(str::to_lowercase)).unwrap_or_default()
}

/// The name of an element as it is written, with its prefix.
fn name(node: &Node<'_, '_>) -> String {
    let tag = node.tag_name();
    let prefix = tag.namespace().and_then(|space| node.lookup_prefix(space)).unwrap_or_default();
    if prefix.is_empty() { tag.name().to_owned() } else { format!("{prefix}:{}", tag.name()) }
}

fn children<'a>(node: Node<'a, 'a>, called: &'a str) -> impl Iterator<Item = Node<'a, 'a>> {
    node.children().filter(move |child| child.is_element() && name(child) == called)
}

/// The text of an element itself, trimmed, or nothing.
fn said(node: Node<'_, '_>) -> Option<String> {
    let whole: String = node.children().filter(Node::is_text).filter_map(|child| child.text()).collect();
    let trimmed = js::trim(&whole);
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

fn first<'a>(node: Node<'a, 'a>, called: &'a str) -> Option<String> {
    said(children(node, called).next()?)
}

/// `Date.parse` of the two forms feeds write: ISO 8601, and that of mail (RFC 822).
fn date(text: &str) -> Option<At> {
    let text = js::trim(text);
    if let Some(at) = At::parse(text) {
        return Some(at);
    }
    let text = text.split_once(',').map_or(text, |(_, rest)| rest);
    let mut parts = text.split_whitespace();
    let (day, month, year, time) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let months = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let month = month.to_ascii_lowercase();
    let month = months.iter().position(|m| month.starts_with(m))? + 1;
    let zone = parts.next().unwrap_or("GMT");
    let offset = match zone {
        "GMT" | "UT" | "UTC" | "Z" => "Z".to_owned(),
        "EST" => "-05:00".to_owned(),
        "EDT" => "-04:00".to_owned(),
        "CST" => "-06:00".to_owned(),
        "CDT" => "-05:00".to_owned(),
        "MST" => "-07:00".to_owned(),
        "MDT" => "-06:00".to_owned(),
        "PST" => "-08:00".to_owned(),
        "PDT" => "-07:00".to_owned(),
        zone if zone.len() == 5 && zone.is_ascii() => format!("{}:{}", &zone[..3], &zone[3..]),
        _ => return None,
    };
    At::parse(&format!("{year}-{month:02}-{day:0>2}T{time}{offset}"))
}

/// The entities of HTML that XML does not know are left as text, outside CDATA, to be read by `plain`.
fn escaped(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    loop {
        let (before, cdata) = rest.find("<![CDATA[").map_or((rest, ""), |at| rest.split_at(at));
        let mut part = before;
        while let Some(at) = part.find('&') {
            out.push_str(&part[..=at]);
            part = &part[at + 1..];
            let known = reference(part)
                .is_some_and(|body| body.starts_with('#') || ["amp", "lt", "gt", "quot", "apos"].contains(&body));
            if !known {
                out.push_str("amp;");
            }
        }
        out.push_str(part);
        if cdata.is_empty() {
            return out;
        }
        let end = cdata.find("]]>").map_or(cdata.len(), |at| at + 3);
        out.push_str(&cdata[..end]);
        rest = &cdata[end..];
    }
}

/// One item of a feed, as `parseFeedXml` gives it.
#[derive(Default)]
struct Item {
    title: Option<String>,
    link: Option<String>,
    date: Option<String>,
    content: Option<String>,
    summary: Option<String>,
    creator: Option<String>,
    source: Option<String>,
}

fn rss_item(node: Node<'_, '_>) -> Item {
    Item {
        title: first(node, "title"),
        link: first(node, "link"),
        date: first(node, "pubDate").or_else(|| first(node, "dc:date")),
        content: first(node, "description").or_else(|| first(node, "content:encoded")),
        summary: first(node, "summary"),
        creator: first(node, "dc:creator").or_else(|| first(node, "author")),
        source: first(node, "source"),
    }
}

fn atom_entry(node: Node<'_, '_>) -> Item {
    let links: Vec<Node<'_, '_>> = children(node, "link").collect();
    let alternate = links.iter().find(|l| {
        l.attribute("href").is_some_and(|h| !h.is_empty())
            && matches!(l.attribute("rel"), None | Some("" | "alternate"))
    });
    let any = || links.iter().find(|l| l.attribute("href").is_some_and(|h| !h.is_empty()));
    Item {
        title: first(node, "title"),
        link: alternate.or_else(any).and_then(|l| l.attribute("href")).map(str::to_owned),
        date: first(node, "published").or_else(|| first(node, "updated")),
        content: first(node, "content"),
        summary: first(node, "summary"),
        creator: children(node, "author").next().and_then(|author| first(author, "name")),
        source: None,
    }
}

fn read_feed(xml: &str) -> Option<(Option<String>, Vec<Item>)> {
    let xml = escaped(xml);
    let options = roxmltree::ParsingOptions { allow_dtd: false, ..Default::default() };
    let document = roxmltree::Document::parse_with_options(xml.trim_start_matches('\u{feff}').trim_start(), options);
    let document = document.ok()?;
    let root = document.root_element();
    Some(match name(&root).as_str() {
        "rss" => {
            let channel = children(root, "channel").next()?;
            (first(channel, "title"), children(channel, "item").map(rss_item).collect())
        }
        "rdf:RDF" => {
            let title = root.children().find(|c| c.tag_name().name() == "channel").and_then(|c| first(c, "title"));
            (title, root.children().filter(|c| c.tag_name().name() == "item").map(rss_item).collect())
        }
        "feed" => (first(root, "title"), children(root, "entry").map(atom_entry).collect()),
        _ => return None,
    })
}

fn parse_feed(xml: &str, feed: &str, now: At) -> Option<Vec<Headline>> {
    let (feed_title, items) = read_feed(xml)?;
    let feed_title = plain(feed_title.as_deref());
    let google = host(feed) == "news.google.com";
    let mut out = Vec::new();
    for item in items {
        let Some(link) = item.link.as_deref().and_then(normalised) else { continue };
        let mut title = plain(item.title.as_deref());
        if title.is_empty() {
            continue;
        }
        let mut source = plain(item.source.as_deref());
        if source.is_empty() {
            source = plain(item.creator.as_deref());
        }
        // Google News: "Headline text - Publisher".
        if google
            && let Some((head, tail)) = title.rsplit_once(" - ")
            && !head.is_empty()
            && !tail.is_empty()
            && !tail.contains('-')
            && js::len(tail) <= 80
        {
            if source.is_empty() {
                source = js::trim(tail).to_owned();
            }
            title = head.trim_end_matches(js::is_space).to_owned();
        }
        if source.is_empty() {
            source.clone_from(&feed_title);
        }
        if source.is_empty() {
            let found = host(&link);
            source = found.strip_prefix("www.").unwrap_or(&found).to_owned();
        }
        let published = item.date.as_deref().and_then(date).unwrap_or(now);
        if (now.0 - published.0) as f64 > HEADLINE_MAX_AGE_H * HOUR as f64 || published.0 - now.0 > HOUR {
            continue;
        }
        // `contentSnippet ?? content ?? summary`.
        let snippet = item.content.as_deref().map(|markup| {
            let bare = squeeze(&strip_tags(markup), js::is_space, 1, " ");
            js::trim(&bare).to_owned()
        });
        let snippet = snippet.filter(|s| !s.is_empty());
        let mut summary = plain(snippet.as_deref().or(item.content.as_deref()).or(item.summary.as_deref()));
        // Google News repeats the title as the description.
        if summary == plain(item.title.as_deref()) || summary == title {
            summary = String::new();
        }
        let key: String = Sha256::digest(link.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
        out.push(Headline {
            key,
            title: cap(&title, 200),
            summary: cap(&summary, 300),
            source: cap(&source, 80),
            url: link,
            published,
        });
    }
    Some(out)
}

async fn fetch_all(feeds: &[String], now: At) -> Vec<Headline> {
    let asked = feeds.iter().map(|feed| async move {
        let headers =
            [("accept", "application/rss+xml, application/xml, text/xml;q=0.9, */*;q=0.1"), ("user-agent", AGENT)];
        let read = net::get(feed, &headers, PATIENCE, MOST).await;
        let found = read.and_then(|body| parse_feed(&String::from_utf8_lossy(&body), feed, now));
        if found.is_none() {
            println!("[bots] headlines feed failed: {feed}");
        }
        found.unwrap_or_default()
    });
    let mut all: Vec<Headline> = futures_util::future::join_all(asked).await.into_iter().flatten().collect();
    all.sort_by_key(|h| std::cmp::Reverse(h.published));
    let (mut keys, mut titles) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    all.retain(|h| {
        let title = h.title.to_lowercase();
        let new = !keys.contains(&h.key) && !titles.contains(&title);
        if new {
            keys.insert(h.key.clone());
            titles.insert(title);
        }
        new
    });
    all.truncate(60);
    all
}

/// The last list read, and when. One refresh at a time.
static CACHE: LazyLock<Mutex<(Vec<Headline>, Option<At>)>> = LazyLock::new(Mutex::default);

/// `getFreshHeadlines`.
pub async fn fresh(now: At) -> Vec<Headline> {
    let every = std::env::var("BOT_NEWS_REFRESH_MS").map(|v| js::number(&v)).ok();
    let every = every.filter(|n| n.is_finite() && *n > 0.0).map_or(15 * 60_000, |n| n as i64);
    let mut cache = CACHE.lock().await;
    if cache.1.is_none_or(|at| now.0 - at.0 >= every || now < at) {
        let list = fetch_all(&feeds(), now).await;
        // The last good list is kept when a refresh finds nothing.
        if !list.is_empty() {
            cache.0 = list;
        }
        cache.1 = Some(now);
    }
    cache
        .0
        .iter()
        .filter(|h| (now.0 - h.published.0) as f64 <= HEADLINE_MAX_AGE_H * HOUR as f64 && h.published.0 - now.0 <= HOUR)
        .cloned()
        .collect()
}

/// Old Google News ids carry the article's address inside.
fn legacy_id(id: &str) -> Option<String> {
    let config = base64::engine::GeneralPurposeConfig::new()
        .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true);
    let engine = base64::engine::GeneralPurpose::new(&base64::alphabet::URL_SAFE, config);
    let clean = id.trim_end_matches('=').replace('+', "-").replace('/', "_");
    let bytes = engine.decode(clean).ok()?;
    let (mut start, mut end) = (0, bytes.len());
    if bytes.starts_with(&[0x08, 0x13, 0x22]) {
        start = 3;
    }
    if end > start + 3 && bytes[end - 3..end] == [0xd2, 0x01, 0x00] {
        end -= 3;
    }
    let body = bytes.get(start..end)?;
    let length = usize::from(*body.first()?);
    let from = if length >= 0x80 { 2 } else { 1 };
    let to = (length + 1).min(body.len());
    let text: String = body.get(from.min(to)..to)?.iter().map(|&b| char::from(b)).collect();
    let lower = text.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://")).then_some(text)
}

/// The article behind a Google News link, or the link itself.
pub async fn article(link: &str) -> String {
    resolved(link).await.unwrap_or_else(|| link.to_owned())
}

async fn resolved(link: &str) -> Option<String> {
    let url = Url::parse(link).ok()?;
    if url.host_str()? != "news.google.com" {
        return None;
    }
    let path = url.path().strip_prefix('/')?;
    let path = path.strip_prefix("rss/").unwrap_or(path);
    let id = path.strip_prefix("articles/").or_else(|| path.strip_prefix("read/"))?.split('/').next()?;
    if id.is_empty() {
        return None;
    }
    let accept = |found: &str| normalised(found).filter(|n| host(n) != "news.google.com");
    if let Some(found) = legacy_id(id).as_deref().and_then(accept) {
        return Some(found);
    }
    let address = format!("https://news.google.com/rss/articles/{}", js::encode_component(id));
    let page = net::get(&address, &[("user-agent", AGENT)], PATIENCE, MOST).await?;
    let page = String::from_utf8_lossy(&page);
    let marked = |mark: &str| {
        let value = page.split_once(mark)?.1.split_once('"')?.0;
        (!value.is_empty()).then(|| value.to_owned())
    };
    let (signature, stamp) = (marked("data-n-a-sg=\"")?, marked("data-n-a-ts=\"")?);
    let stamp = js::number(&stamp);
    // `JSON.stringify` of `Number(ts)`.
    let stamp =
        if stamp.is_finite() { String::from_utf8(js::stringify(&stamp).ok()?).ok()? } else { "null".to_owned() };
    let inner = format!(
        r#"["garturlreq",[["X","X",["X","X"],null,null,1,1,"US:en",null,1,null,null,null,null,null,0,1],"X","X",1,[1,1,1],1,1,null,0,0,null,0],{},{stamp},{}]"#,
        serde_json::to_string(id).ok()?,
        serde_json::to_string(&signature).ok()?
    );
    let request = serde_json::to_string(&[[["Fbv4je", &inner]]]).ok()?;
    let body = format!("f.req={}", js::encode_component(&request));
    let headers = [("user-agent", AGENT), ("content-type", "application/x-www-form-urlencoded;charset=UTF-8")];
    let address = "https://news.google.com/_/DotsSplashUi/data/batchexecute";
    let (status, answer) = net::ask(address, Method::POST, &headers, body.into(), PATIENCE, MOST).await?;
    if !(200..300).contains(&status) {
        return None;
    }
    let answer = String::from_utf8_lossy(&answer);
    let payload: serde_json::Value = serde_json::from_str(answer.split("\n\n").nth(1).unwrap_or("[]")).ok()?;
    let cell = payload.get(0)?.get(2)?.as_str()?;
    let decoded: serde_json::Value = serde_json::from_str(cell).ok()?;
    accept(decoded.get(1)?.as_str()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feed_is_read_as_node_reads_it() {
        let xml = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Top</title><item>
          <title>Big&nbsp;news - The Paper</title><link>https://News.Test/a#x</link>
          <pubDate>Tue, 29 Dec 2026 10:00:00 GMT</pubDate><description>&lt;b&gt;More&lt;/b&gt; of it</description>
          </item></channel></rss>"#;
        let now = At::parse("2026-12-29T12:00:00Z").unwrap();
        let found = parse_feed(xml, FEEDS[0], now).unwrap();
        assert_eq!(found.len(), 1);
        let h = &found[0];
        assert_eq!((h.title.as_str(), h.source.as_str()), ("Big news", "The Paper"));
        assert_eq!((h.summary.as_str(), h.url.as_str()), ("More of it", "https://news.test/a"));
        assert_eq!(h.published, At::parse("2026-12-29T10:00:00Z").unwrap());
    }
}
