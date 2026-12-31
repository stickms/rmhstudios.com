//! `GET /api/gif/search` (`app/routes/api/gif/search.ts`, `lib/klipy.server.ts`): KLIPY's search behind the site's key,
//! which is part of the address asked and so is never sent on.

use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Full;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json as Any};
use crate::limit::Limit;
use crate::outbound;
use crate::reply::Reply;

const SEARCH: Limit = Limit::new("gif-search", 60.0, 60_000).saying("Rate limited");

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/gif/search", search).for_whom(Who::Unasked).not_micro()]
}

#[derive(Serialize)]
struct Gif {
    id: String,
    description: String,
    preview: String,
    url: String,
    width: f64,
    height: f64,
}

#[derive(Serialize)]
struct Found {
    results: Vec<Gif>,
    next: Option<String>,
}

#[derive(Serialize)]
struct Broken {
    error: &'static str,
    results: [(); 0],
    next: Option<()>,
}

fn address(q: &str, pos: Option<&str>, key: &str) -> Result<url::Url, Fail> {
    let q = js::trim(q);
    let endpoint = if q.is_empty() { "trending" } else { "search" };
    let mut url =
        url::Url::parse(&format!("https://api.klipy.com/api/v1/{key}/gifs/{endpoint}")).map_err(Fail::broke)?;
    let page = pos.filter(|pos| !pos.is_empty() && pos.bytes().all(|b| b.is_ascii_digit())).unwrap_or("1");
    {
        let mut pairs = url.query_pairs_mut();
        if !q.is_empty() {
            pairs.append_pair("q", q);
        }
        pairs.append_pair("page", page).append_pair("per_page", "24").append_pair("rating", "g");
    }
    Ok(url)
}

/// `String(value)` of what an API sends.
fn text(value: &Any) -> String {
    match value {
        Any::String(text) => text.clone(),
        Any::Number(number) => ryu_js::Buffer::new().format(*number).to_owned(),
        Any::Bool(on) => on.to_string(),
        _ => "[object Object]".to_owned(),
    }
}

fn number(value: Option<&Any>) -> f64 {
    let number = match value {
        Some(Any::Number(number)) => *number,
        Some(Any::String(text)) => js::number(text),
        Some(Any::Bool(on)) => f64::from(u8::from(*on)),
        _ => 0.0,
    };
    if number.is_finite() { number } else { 0.0 }
}

/// `normalizeKlipyResponse`. What has no picture (an ad) is left out.
fn normalize(json: &Any) -> Found {
    let data = json.get("data");
    let items = data.and_then(|data| data.get("data")).and_then(Any::as_array).unwrap_or_default();
    let present = |value: Option<&Any>| value.is_some_and(|value| !value.is_null());
    let results = items
        .iter()
        .filter_map(|item| {
            let file = item.get("file")?;
            let gif = |size: &str| file.get(size).and_then(|size| size.get("gif")).filter(|gif| !gif.is_null());
            let full = gif("md").or_else(|| gif("hd")).or_else(|| gif("sm")).or_else(|| gif("xs"));
            let small = gif("sm").or_else(|| gif("xs")).or(full);
            let url = |gif: Option<&Any>| {
                gif?.get("url").and_then(Any::as_str).filter(|url| !url.is_empty()).map(str::to_owned)
            };
            let (url, preview) = (url(full)?, url(small)?);
            let said = |name: &str| item.get(name).filter(|value| present(Some(value))).map(text);
            Some(Gif {
                id: said("id").unwrap_or_else(|| url.clone()),
                description: said("title").or_else(|| said("slug")).unwrap_or_default(),
                preview,
                url,
                width: number(full.and_then(|gif| gif.get("width"))),
                height: number(full.and_then(|gif| gif.get("height"))),
            })
        })
        .collect();
    let has_next = data.and_then(|data| data.get("has_next")).and_then(Any::as_bool).unwrap_or(false);
    let page = data.and_then(|data| data.get("current_page")).map(|page| match page {
        Any::String(text) => js::number(text),
        Any::Null => 0.0,
        other => other.as_f64().unwrap_or(f64::NAN),
    });
    let page = page.filter(|page| page.is_finite()).unwrap_or(1.0);
    Found { results, next: has_next.then(|| ryu_js::Buffer::new().format(page + 1.0).to_owned()) }
}

async fn ask(url: url::Url) -> Result<Found, Fail> {
    let patience = Duration::from_secs(8);
    let request = Request::get(url.as_str()).body(Full::new(Bytes::new())).map_err(Fail::broke)?;
    let response = outbound::send(request, patience).await?;
    if !response.status().is_success() {
        return Err(Fail::broke("KLIPY refused"));
    }
    let body = outbound::read(response.into_body(), 4 << 20, patience).await?;
    let json = Any::parse(&body).ok_or_else(|| Fail::broke("KLIPY sent no JSON"))?;
    Ok(normalize(&json))
}

async fn search(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let Some(key) = std::env::var("KLIPY_API_KEY").ok().filter(|key| !key.is_empty()) else {
        return Ok(Reply::error(503, "GIF search unavailable"));
    };
    // Node counts this one in its own process.
    if let Some(over) = ctx.limiter.check_here(&SEARCH, &ctx.ip()) {
        let refused = Reply::error(429, SEARCH.message);
        return Ok(match over.headers.get(header::RETRY_AFTER).and_then(|wait| wait.to_str().ok()) {
            Some(wait) => refused.header(header::RETRY_AFTER, wait),
            None => refused,
        });
    }
    let url = address(query.first("q").unwrap_or_default(), query.first("pos"), &key)?;
    match ask(url).await {
        Ok(found) => Reply::json(&found),
        Err(_) => {
            let mut reply = Reply::json(&Broken { error: "GIF provider error", results: [], next: None })?;
            reply.status = http::StatusCode::BAD_GATEWAY;
            Ok(reply)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_klipy_sends_is_read_as_node_reads_it() {
        let url = address(" a b ", Some("2x"), "k").unwrap();
        assert_eq!(url.as_str(), "https://api.klipy.com/api/v1/k/gifs/search?q=a+b&page=1&per_page=24&rating=g");
        let sent = Any::parse(
            br#"{"data":{"data":[{"id":7,"slug":"s","file":{"md":{"gif":{"url":"u","width":"3"}}}},{"file":{}}],
            "has_next":true,"current_page":2}}"#,
        )
        .unwrap();
        let found = serde_json::to_string(&normalize(&sent)).unwrap();
        assert_eq!(
            found,
            r#"{"results":[{"id":"7","description":"s","preview":"u","url":"u","width":3.0,"height":0.0}],"next":"3"}"#
        );
    }
}
