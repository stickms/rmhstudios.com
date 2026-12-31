//! `lib/rmhbox/wiki-race/wikipedia-proxy.ts`: one cache for every lobby, and the fetch the coordinator does for a
//! [`crate::game::Request::Fetch`].

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::sanitize;

pub const USER_AGENT: &str = "RMHStudios-RMHbox/1.0 (https://rmhstudios.com; party game)";
const TIMEOUT: Duration = Duration::from_secs(8);
const RETRIES: u32 = 2;
const MAX_WAIT_MS: u64 = 5_000;
const CACHE_MAX: usize = 200;
const CACHE_TTL_MS: u64 = 60 * 60 * 1000;

pub struct Article {
    pub title: String,
    pub html: String,
    pub links: HashSet<String>,
}

/// Least lately used first.
static CACHE: Mutex<Vec<(String, u64, Arc<Article>)>> = Mutex::new(Vec::new());

pub fn normalize(title: &str) -> String {
    title.replace(' ', "_")
}

pub fn cached(title: &str, now: u64) -> Option<Arc<Article>> {
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    let at = cache.iter().position(|(t, ..)| t == title)?;
    let entry = cache.remove(at);
    if now.saturating_sub(entry.1) > CACHE_TTL_MS {
        return None;
    }
    let article = entry.2.clone();
    cache.push(entry);
    Some(article)
}

fn keep(title: &str, now: u64, article: Arc<Article>) {
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    cache.retain(|(t, ..)| t != title);
    cache.push((title.to_owned(), now, article));
    while cache.len() > CACHE_MAX {
        cache.remove(0);
    }
}

/// `encodeURIComponent`.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The address of an article. None for a title that would walk out of the article path.
pub fn address(title: &str) -> Option<String> {
    let title = normalize(title);
    (title != "." && title != "..")
        .then(|| format!("https://en.wikipedia.org/api/rest_v1/page/html/{}", encode(&title)))
}

/// What a fetch that was asked for came back with: `{ status, url, text }`, or null.
pub fn article(title: &str, answer: &Value, now: u64) -> Option<Arc<Article>> {
    let normalized = normalize(title);
    let status = answer.get("status")?.as_u64()?;
    if !(200..300).contains(&status) {
        return None;
    }
    // A redirect leaves the canonical title at the end of the final address.
    let url = answer.get("url").and_then(Value::as_str).unwrap_or("");
    let mut canonical = normalized.clone();
    if let Some((_, tail)) = url.split_once("/page/html/")
        && !tail.is_empty()
        && !tail.contains(['?', '#'])
    {
        canonical = sanitize::decode_component(tail)?;
    }
    if canonical != normalized
        && let Some(found) = cached(&canonical, now)
    {
        keep(&normalized, now, found.clone());
        return Some(found);
    }
    let text = answer.get("text")?.as_str()?;
    if text.len() > sanitize::MOST {
        return None;
    }
    let tree = sanitize::parse(text);
    let article =
        Arc::new(Article { title: canonical.clone(), html: sanitize::sanitize(&tree)?, links: sanitize::links(&tree) });
    keep(&canonical, now, article.clone());
    if canonical != normalized {
        keep(&normalized, now, article.clone());
    }
    Some(article)
}

/// `fetchWithRetry`: the answer to a [`crate::game::Request::Fetch`]. Only Wikipedia's article pages are asked, and a
/// redirect may not leave them.
pub async fn fetch(url: String) -> Value {
    const HOME: &str = "https://en.wikipedia.org/";
    if !url.starts_with("https://en.wikipedia.org/api/rest_v1/page/html/") {
        return Value::Null;
    }
    let redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() < 5 && attempt.url().as_str().starts_with(HOME) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let Ok(client) = reqwest::Client::builder().timeout(TIMEOUT).redirect(redirect).user_agent(USER_AGENT).build()
    else {
        return Value::Null;
    };
    for attempt in 0..=RETRIES {
        let mut after = None;
        if let Ok(mut response) = client.get(&url).header("Api-User-Agent", USER_AGENT).send().await {
            let status = response.status();
            if status.is_success() {
                let at = response.url().to_string();
                let mut body = Vec::new();
                loop {
                    match response.chunk().await {
                        Ok(Some(chunk)) if body.len() + chunk.len() <= sanitize::MOST => body.extend(chunk),
                        Ok(None) => break,
                        _ => return Value::Null,
                    }
                }
                return json!({ "status": status.as_u16(), "url": at, "text": String::from_utf8_lossy(&body) });
            }
            // Not found, or a bad title: asking again will not help.
            if status.as_u16() != 429 && !status.is_server_error() {
                return Value::Null;
            }
            after = response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
        }
        if attempt == RETRIES {
            break;
        }
        let wait = after.map_or(u64::from(attempt + 1) * 1000, |s| s.saturating_mul(1000)).min(MAX_WAIT_MS);
        tokio::time::sleep(Duration::from_millis(wait)).await;
    }
    Value::Null
}
