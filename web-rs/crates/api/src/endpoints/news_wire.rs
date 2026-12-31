//! What RMH News writes (`lib/news-wire`): the summary of an article, made by the model the first time somebody asks,
//! and the post under which an article is talked about. An outlet's page is read through `safe_fetch` alone.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use http::{HeaderMap, HeaderValue, Method, header};
use serde::Serialize;
use tokio::sync::OnceCell;

use super::advisor::object_in;
use super::news::{Summary, discussion};
use crate::App;
use crate::ai::{self, Call, framed};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::safe_fetch;
use crate::unfurl;
use crate::valid::{self, object};

const SUMMARY: Limit = Limit::new("news-summary", 12.0, 60_000);
const DISCUSS: Limit = Limit::new("news-discussion", 20.0, 60_000).by_member();
const NEWS_USER: &str = "rmh-news";
const NEWS_HANDLE: &str = "rmhnews";
const TEXT_MAX: usize = 12_000;
const TEXT_MIN: usize = 400;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/news/summary", summary).for_whom(Who::Unasked).limit(SUMMARY),
        endpoint(Method::POST, "/api/news/discussion", open).limit(DISCUSS),
    ]
}

struct Slug(String);

impl Input for Slug {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Slug(object(given.body)?.must("slug", valid::text(1..=200))?.to_owned()))
    }
}

/* ── reading a page (`extract.ts`) ───────────────────────────────────────── */

/// `\b` after a name.
fn ends_word(html: &str, at: usize) -> bool {
    !html.as_bytes().get(at).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// Each `<name … </name>` of the given names, in either case, as (start, end). Linear: a name whose end is not to be
/// found is not looked for again.
fn elements(html: &str, lower: &str, names: &[&str], word: bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut unclosed = vec![false; names.len()];
    let mut from = 0;
    while let Some(at) = lower[from..].find('<').map(|at| from + at) {
        from = at + 1;
        let rest = &lower[at + 1..];
        let Some(which) =
            names.iter().position(|name| rest.starts_with(name) && (!word || ends_word(html, at + 1 + name.len())))
        else {
            continue;
        };
        if unclosed[which] {
            continue;
        }
        let close = format!("</{}>", names[which]);
        let after = at + 1 + names[which].len();
        match lower[after..].find(&close) {
            Some(end) => {
                from = after + end + close.len();
                out.push((at, from));
            }
            None => unclosed[which] = true,
        }
    }
    out
}

/// The text with each of `spans` as one space.
fn without(html: &str, spans: &[(usize, usize)]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut done = 0;
    for &(from, to) in spans {
        out.push_str(&html[done..from]);
        out.push(' ');
        done = to;
    }
    out.push_str(&html[done..]);
    out
}

/// `decodeEntities`.
fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let bytes = rest.as_bytes();
        let (digits, radix) = match (bytes.get(1), bytes.get(2)) {
            (Some(b'#'), Some(b'x' | b'X')) => (3, 16),
            (Some(b'#'), _) => (2, 10),
            _ => (1, 36),
        };
        let fits = |b: &u8| match radix {
            16 => b.is_ascii_hexdigit(),
            10 => b.is_ascii_digit(),
            _ => b.is_ascii_alphabetic(),
        };
        let length = bytes[digits..].iter().take_while(|b| fits(b)).count();
        let end = digits + length;
        if length == 0 || bytes.get(end) != Some(&b';') {
            out.push('&');
            rest = &rest[1..];
            continue;
        }
        let body = &rest[digits..end];
        let meant = if radix == 36 {
            match body.to_ascii_lowercase().as_str() {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "hellip" => Some('…'),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                _ => None,
            }
        } else {
            let code = u32::from_str_radix(body, radix).ok().filter(|code| *code > 0 && *code <= 0x10ffff);
            code.map(|code| char::from_u32(code).unwrap_or('\u{fffd}'))
        };
        match meant {
            Some(meant) => out.push(meant),
            None => out.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

const BLOCKS: [&str; 18] = [
    "p",
    "div",
    "br",
    "li",
    "ul",
    "ol",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "tr",
    "td",
    "th",
    "section",
    "article",
    "blockquote",
];

/// `stripHtml`: one line of plain text.
fn strip(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let quiet = elements(html, &lower, &["script", "style", "noscript", "figure", "figcaption"], false);
    let html = without(html, &quiet);
    let mut out = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find('>') else { break };
        let inside = rest[1..end].strip_prefix('/').unwrap_or(&rest[1..end]);
        let name: String =
            inside.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect::<String>().to_lowercase();
        if BLOCKS.contains(&name.as_str()) || name == "header" || name == "footer" {
            out.push(' ');
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    js::one_line(&decode_entities(&out))
}

/// The value of `name="…"` or `name='…'` in a tag, the first there is.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    lower.match_indices(name).find_map(|(at, _)| {
        if at > 0 && !ends_word(tag, at - 1) {
            return None;
        }
        let rest = tag[at + name.len()..].trim_start_matches(js::is_space).strip_prefix('=')?;
        let rest = rest.trim_start_matches(js::is_space);
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        rest[1..].find(quote).map(|end| &rest[1..=end])
    })
}

/// The tags `<name …>` in order.
fn tags<'a>(html: &'a str, lower: &str, name: &str) -> Vec<(usize, &'a str)> {
    let open = format!("<{name}");
    let mut out = Vec::new();
    let mut done = 0;
    for (at, _) in lower.match_indices(&open) {
        if at < done || !ends_word(html, at + open.len()) {
            continue;
        }
        let Some(end) = html[at..].find('>') else { break };
        done = at + end + 1;
        out.push((at, &html[at..done]));
    }
    out
}

/// `extractOgImage`: absolute and https, or none.
fn og_image(html: &str, page: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut found = None;
    for (_, tag) in tags(html, &lower, "meta") {
        let key = attribute(tag, "property").or_else(|| attribute(tag, "name")).unwrap_or_default().to_lowercase();
        if !matches!(key.as_str(), "og:image" | "og:image:secure_url" | "twitter:image") {
            continue;
        }
        let Some(content) = attribute(tag, "content").filter(|content| !content.is_empty()) else { continue };
        found = Some(content);
        if key != "twitter:image" {
            break;
        }
    }
    let written = decode_entities(js::trim(found?));
    let mut address = url::Url::parse(page).ok()?.join(&written).ok()?;
    if address.scheme() == "http" {
        address.set_scheme("https").ok()?;
    }
    (address.scheme() == "https").then(|| address.to_string())
}

/// `articleBody` from the page's JSON-LD.
fn linked_body(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut done = 0;
    for (at, tag) in tags(html, &lower, "script") {
        let kind = attribute(tag, "type").unwrap_or_default();
        if at < done || !kind.eq_ignore_ascii_case("application/ld+json") {
            continue;
        }
        let from = at + tag.len();
        let Some(end) = lower[from..].find("</script>") else { break };
        done = from + end;
        let Some(data) = Any::parse(&html.as_bytes()[from..done]) else { continue };
        let mut stack = vec![&data];
        while let Some(node) = stack.pop() {
            if let Some(items) = node.as_array() {
                stack.extend(items);
            } else if let Some(fields) = node.as_object() {
                let body = node.get("articleBody").and_then(Any::as_str);
                if let Some(body) = body.filter(|body| js::len(body) >= TEXT_MIN) {
                    return Some(strip(body));
                }
                stack.extend(fields.iter().map(|(_, value)| value));
            }
        }
    }
    None
}

/// The paragraphs of a story: bylines and captions are short.
fn paragraphs_in(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let noise = ["script", "style", "noscript", "nav", "header", "footer", "aside", "form", "figure", "svg", "button"];
    let html = without(html, &elements(html, &lower, &noise, true));
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut done = 0;
    for (at, tag) in tags(&html, &lower, "p") {
        if at < done {
            continue;
        }
        let from = at + tag.len();
        let Some(end) = lower[from..].find("</p>") else { break };
        done = from + end + 4;
        let text = strip(&html[from..from + end]);
        if js::len(&text) >= 60 {
            out.push(text);
        }
    }
    out.join("\n\n")
}

/// `extractArticleText`.
fn article_text(html: &str) -> String {
    let linked = linked_body(html).unwrap_or_default();
    let lower = html.to_ascii_lowercase();
    let articles: Vec<&str> =
        elements(html, &lower, &["article"], true).into_iter().map(|(from, to)| &html[from..to]).collect();
    let inside = if articles.is_empty() { String::new() } else { paragraphs_in(&articles.join("\n")) };
    let found = if js::len(&inside) >= TEXT_MIN { inside } else { paragraphs_in(html) };
    let text = if js::len(&linked) >= js::len(&found) { linked } else { found };
    if js::len(&text) < TEXT_MIN { String::new() } else { js::stored(&text, TEXT_MAX) }
}

/// `fetchArticlePage`: at most 1.5 MB in 8 seconds, or nothing.
async fn article_page(url: &str) -> Option<String> {
    let mut headers = HeaderMap::new();
    let agent = "Mozilla/5.0 (compatible; RMHNews/1.0; +https://rmhstudios.com/news)";
    headers.insert(header::USER_AGENT, HeaderValue::from_static(agent));
    headers.insert(header::ACCEPT, HeaderValue::from_static("text/html,application/xhtml+xml"));
    let options =
        safe_fetch::Options { headers, max_redirects: 4, timeout: Duration::from_secs(8), ..Default::default() };
    let page = safe_fetch::fetch(url, options).await.ok()?;
    if !page.status.is_success() {
        return None;
    }
    unfurl::read_capped(page, 1_500_000).await.ok()
}

/* ── the summary (`summary.server.ts`) ───────────────────────────────────── */

#[derive(Clone)]
enum Outcome {
    /// The summary as its column holds it.
    Ready(String),
    Unavailable(&'static str),
    /// The database failed.
    Broke,
}

#[derive(Serialize)]
struct Ready {
    status: &'static str,
    summary: Summary,
}

#[derive(Serialize)]
struct Unavailable {
    status: &'static str,
    reason: &'static str,
}

/// An article whose summary is being written now is waited for, not asked about again.
static WRITING: LazyLock<Mutex<HashMap<String, Arc<OnceCell<Outcome>>>>> = LazyLock::new(Mutex::default);

struct Article {
    id: String,
    title: String,
    origin: String,
    content: String,
    image: Option<String>,
    source: String,
    publisher: String,
}

fn daily_cap() -> i64 {
    let set = std::env::var("NEWS_SUMMARY_DAILY_CAP").ok().map_or(f64::NAN, |text| js::number(&text));
    if set.is_finite() && set >= 0.0 { set.floor() as i64 } else { 400 }
}

/// Written only where nothing is: two processes cannot both store.
async fn keep(app: &App, id: &str, summary: &str, now: At, image: Option<&str>) -> Result<(), Fail> {
    let sql = r#"update news_article set summary = $2, "summarizedAt" = $3, image = coalesce($4, image),
        "updatedAt" = $3 where id = $1 and (summary is null or summary = '')"#;
    app.db.all("newsArticle.summarized", sql, &[&id, &summary, &now, &image]).await?;
    Ok(())
}

async fn generate(app: &App, article: &Article, now: At) -> Result<Outcome, Fail> {
    let sql = r#"select count(*) from news_article where "summarizedAt" >= $1 and summary <> ''"#;
    let today: i64 = match app.db.one("newsArticle.today", sql, &[&now.plus(-86_400_000)]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if today >= daily_cap() {
        return Ok(Outcome::Unavailable("busy"));
    }
    let (mut text, mut image) = (String::new(), None);
    if article.origin == "WIRE" {
        if let Some(html) = article_page(&article.source).await {
            text = article_text(&html);
            if article.image.as_deref().is_none_or(str::is_empty) {
                image = og_image(&html, &article.source);
            }
        }
    } else if js::len(&article.content) >= TEXT_MIN {
        text = js::stored(&article.content, TEXT_MAX);
    }
    if text.is_empty() {
        keep(app, &article.id, "", now, image.as_deref()).await?;
        return Ok(Outcome::Unavailable("no-text"));
    }
    let asked = format!(
        "Headline: {}\nOutlet: {}\n\nArticle text:\n{}",
        article.title,
        article.publisher,
        framed::as_data(&text)
    );
    let call = Call {
        task: "summarize",
        prompt: Some(("news-summary", 1)),
        json: true,
        timeout: Duration::from_secs(45),
        ..Call::new(framed::system(framed::NEWS_SUMMARY), asked, 500, 0.2)
    };
    let Ok(raw) = ai::complete(app, call).await else { return Ok(Outcome::Unavailable("error")) };
    let Some(reply) = object_in(&raw) else { return Ok(Outcome::Unavailable("error")) };
    let written = String::from_utf8_lossy(&js::stringify(&AsWritten(&reply))?).into_owned();
    let Ok(summary) = Summary::read(&written) else { return Ok(Outcome::Unavailable("error")) };
    // The model judged the text to be no article.
    let Some(summary) = summary else {
        keep(app, &article.id, "", now, image.as_deref()).await?;
        return Ok(Outcome::Unavailable("no-text"));
    };
    let stored = String::from_utf8_lossy(&js::stringify(&summary)?).into_owned();
    keep(app, &article.id, &stored, now, image.as_deref()).await?;
    Ok(Outcome::Ready(stored))
}

/// The two fields of a model's reply that a summary reads, to be read as a stored one is.
struct AsWritten<'a>(&'a Any);

impl Serialize for AsWritten<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let tldr = self.0.get("tldr").and_then(Any::as_str);
        let points = self.0.get("points").and_then(Any::as_array);
        let points: Option<Vec<&str>> = points.map(|points| points.iter().filter_map(Any::as_str).collect());
        serializer.collect_map([("tldr", serde_json::json!(tldr)), ("points", serde_json::json!(points))])
    }
}

fn answered(outcome: Outcome) -> Result<Reply, Fail> {
    match outcome {
        Outcome::Ready(stored) => match Summary::read(&stored)? {
            Some(summary) => Reply::json(&Ready { status: "ready", summary }),
            None => Reply::json(&Unavailable { status: "unavailable", reason: "no-text" }),
        },
        Outcome::Unavailable(reason) => Reply::json(&Unavailable { status: "unavailable", reason }),
        Outcome::Broke => Err(Fail::broke("a summary could not be written")),
    }
}

async fn summary(ctx: Ctx, Slug(slug): Slug) -> Result<Reply, Fail> {
    let now = At::now();
    let sql = r#"select id, title, status::text, origin::text, content, image, "sourceUrl", "sourcePublisher", summary,
        "summarizedAt" from news_article where slug = $1"#;
    let row = ctx.db.one("newsArticle.summary", sql, &[&slug]).await?;
    let Some(row) = row else { return Ok(Reply::error(404, "Not found")) };
    if row.try_get::<_, String>(2)? != "PUBLISHED" {
        return Ok(Reply::error(404, "Not found"));
    }
    let stored: Option<String> = row.try_get(8)?;
    if let Some(stored) = stored.as_deref()
        && let Some(summary) = Summary::read(stored).ok().flatten()
    {
        return Reply::json(&Ready { status: "ready", summary });
    }
    let tried: Option<At> = row.try_get(9)?;
    if stored.as_deref() == Some("") && tried.is_some_and(|at| now.0 - at.0 < 86_400_000) {
        return answered(Outcome::Unavailable("no-text"));
    }
    if ai::Provider::from_env().is_none() {
        return answered(Outcome::Unavailable("ai-off"));
    }
    let article = Article {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        origin: row.try_get(3)?,
        content: row.try_get(4)?,
        image: row.try_get(5)?,
        source: row.try_get(6)?,
        publisher: row.try_get(7)?,
    };
    let waiting = WRITING.lock().unwrap_or_else(PoisonError::into_inner).entry(article.id.clone()).or_default().clone();
    let app = ctx.app.clone();
    let id = article.id.clone();
    let outcome = waiting
        .get_or_init(|| async {
            generate(&app, &article, now).await.unwrap_or_else(|error| {
                eprintln!("[news-wire] summary failed: {error:?}");
                Outcome::Broke
            })
        })
        .await
        .clone();
    WRITING.lock().unwrap_or_else(PoisonError::into_inner).remove(&id);
    answered(outcome)
}

/* ── the discussion (`discussion.server.ts`) ─────────────────────────────── */

/// The RMH News account, made on first use under a fixed id.
async fn news_user(ctx: &Ctx) -> Result<(), Fail> {
    let there = r#"select 1 from "user" where id = $1"#;
    if ctx.db.one("user.news", there, &[&NEWS_USER]).await?.is_some() {
        return Ok(());
    }
    let taken = ctx.db.one("user.newsHandle", r#"select 1 from "user" where handle = $1"#, &[&NEWS_HANDLE]).await?;
    let handle = taken.is_none().then_some(NEWS_HANDLE);
    let made = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into "user" (id, name, handle, "isVerified", "updatedAt")
            values ($1, 'RMH News', $2, true, $3)"#;
        let now = At::now();
        tx.all("user.newsCreate", sql, &[&NEWS_USER, &handle, &now]).await?;
        let sql = r#"insert into user_profile (id, "userId", bio, "updatedAt") values ($1, $2, $3, $4)"#;
        let bio = concat!("Headlines from public", " news feeds, with a place to talk about them. rmhstudios.com/news");
        tx.all("userProfile.newsCreate", sql, &[&id::cuid(), &NEWS_USER, &bio, &now]).await?;
        tx.commit().await
    };
    if let Err(error) = made.await {
        // Another process made it first.
        if ctx.db.one("user.news", there, &[&NEWS_USER]).await?.is_none() {
            return Err(error);
        }
    }
    Ok(())
}

async fn open(ctx: Ctx, Slug(slug): Slug) -> Result<Reply, Fail> {
    let sql = r#"select id, slug, title, status::text, "postId" from news_article where slug = $1"#;
    let row = ctx.db.one("newsArticle.open", sql, &[&slug]).await?;
    let Some(row) = row else { return Ok(Reply::error(404, "Not found")) };
    if row.try_get::<_, String>(3)? != "PUBLISHED" {
        return Ok(Reply::error(404, "Not found"));
    }
    let (article, slug, title): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    if let Some(post) = row.try_get::<_, Option<String>>(4)?.filter(|post| !post.is_empty()) {
        return Reply::json(&discussion(&ctx, Some(post)).await?);
    }
    news_user(&ctx).await?;
    let post = id::cuid();
    let content = format!("{title}\n\nhttps://rmhstudios.com/news/{slug}");
    let sql = r#"insert into rmheet (id, "userId", content, kind, audience, "updatedAt")
        values ($1, $2, $3, 'news', 'PUBLIC', $4)"#;
    ctx.db.all("rmheet.newsCreate", sql, &[&post, &NEWS_USER, &content, &At::now()]).await?;
    let sql = r#"update news_article set "postId" = $2, "updatedAt" = $3 where id = $1 and "postId" is null
        returning id"#;
    if ctx.db.one("newsArticle.claim", sql, &[&article, &post, &At::now()]).await?.is_none() {
        // Another request linked its post first: ours goes.
        let _ = ctx.db.all("rmheet.newsDrop", "delete from rmheet where id = $1", &[&post]).await;
        let sql = r#"select "postId" from news_article where id = $1"#;
        let winner = ctx.db.one("newsArticle.winner", sql, &[&article]).await?;
        let winner = winner.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten();
        return Reply::json(&discussion(&ctx, winner).await?);
    }
    Reply::json(&discussion(&ctx, Some(post)).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_gives_its_story_and_picture() {
        let words = "word ".repeat(100);
        let page = format!(
            "<meta name='twitter:image' content='/a.png'><meta property=\"og:image\" content=\"http://x.test/b.png\">\
             <nav><p>{words}</p></nav><article><p>{words}&amp; more</p></article>"
        );
        assert_eq!(og_image(&page, "https://x.test/n").as_deref(), Some("https://x.test/b.png"));
        assert_eq!(article_text(&page), format!("{}& more", words));
        let linked =
            format!("<script type=\"application/ld+json\">[{{\"a\":{{\"articleBody\":\"{words}\"}}}}]</script>");
        assert_eq!(article_text(&linked), words.trim());
        assert_eq!(strip("<b>a</b>b<br/>c &#x41; &bad; &"), "ab c A &bad; &");
    }
}
