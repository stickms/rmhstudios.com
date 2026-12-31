//! The media origin (go-services/internal/assets): /library, /music, /models and /sprites streamed from the bucket,
//! with ranges and revalidation passed through.

use std::io::Write;
use std::pin::Pin;
use std::sync::Arc;

use bytes::Bytes;
use http::{HeaderMap, Request, Response, StatusCode};
use http_body_util::BodyExt;
use site_svc::web::{Body, Reply, clean_path, full, http_error, not_found, redirect, unescape};

pub mod s3;

pub const LOG: site_svc::log::Logger = site_svc::log::Logger("assets");

/// The policy these files are served with.
pub const CACHE_CONTROL: &str = "public, max-age=86400, stale-while-revalidate=604800";

const PREFIXES: [&str; 4] = ["library", "music", "models", "sprites"];

/// The request headers relayed to the bucket.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct GetOptions {
    pub range: String,
    pub if_none_match: String,
    pub if_modified_since: String,
}

pub struct Object {
    pub body: Body,
    pub content_type: String,
    /// `gzip` for the library's PDFs, stored compressed.
    pub content_encoding: String,
    pub content_length: i64,
    pub content_range: String,
    pub etag: String,
    pub last_modified: String,
    pub status: u16,
}

#[derive(Debug)]
pub enum StoreError {
    /// A revalidation hit, with the bucket's own validators; either may be empty.
    NotModified {
        etag: String,
        last_modified: String,
    },
    NotFound,
    RangeNotSatisfiable,
    Other(String),
}

pub type Getting<'a> = Pin<Box<dyn Future<Output = Result<Object, StoreError>> + Send + 'a>>;

pub trait Store: Send + Sync {
    fn get<'a>(&'a self, key: &'a str, options: GetOptions) -> Getting<'a>;
}

/// The bucket key of a request path, or `None` when it is not a media object.
pub fn key_for_path(path: &str) -> Option<String> {
    let cleaned = clean_path(path);
    let cleaned = if cleaned.len() > 1 { cleaned.trim_end_matches('/') } else { &cleaned };
    if !path.starts_with('/') || cleaned.contains("..") {
        return None;
    }
    let trimmed = cleaned.strip_prefix('/')?;
    let top = trimmed.split('/').next().unwrap_or("");
    (PREFIXES.contains(&top) && trimmed != top).then(|| trimmed.to_string())
}

fn whole(reply: Reply, head: bool) -> Response<Body> {
    let mut response = reply.into_response();
    if head {
        let length = hyper::body::Body::size_hint(response.body()).exact().unwrap_or(0);
        response.headers_mut().insert(http::header::CONTENT_LENGTH, length.into());
        *response.body_mut() = full(Bytes::new());
    }
    response
}

/// One request for a media object. `path` is decoded.
pub async fn serve(store: &dyn Store, method: &str, path: &str, headers: &HeaderMap) -> Response<Body> {
    let head = method == "HEAD";
    if method != "GET" && !head {
        return whole(http_error("method not allowed", 405), head);
    }
    let Some(key) = key_for_path(path) else { return whole(not_found(), head) };
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let options = GetOptions {
        range: header("range"),
        if_none_match: header("if-none-match"),
        if_modified_since: header("if-modified-since"),
    };
    let object = match store.get(&key, options).await {
        Ok(object) => object,
        Err(StoreError::NotModified { etag, last_modified }) => {
            // The bucket's validators, never the request's: `*` or a list is no ETag.
            let mut reply = Reply::new(304).with("cache-control", CACHE_CONTROL);
            if !etag.is_empty() {
                reply.set("etag", &etag);
            }
            if !last_modified.is_empty() {
                reply.set("last-modified", &last_modified);
            }
            return reply.into_response();
        }
        Err(StoreError::NotFound) => return whole(not_found(), head),
        Err(StoreError::RangeNotSatisfiable) => return whole(http_error("range not satisfiable", 416), head),
        Err(StoreError::Other(e)) => {
            LOG.error("assets get", &[("key", key.into()), ("error", e.into())]);
            return whole(http_error("upstream unavailable", 502), head);
        }
    };
    let mut reply = Reply::new(object.status);
    for (name, value) in [
        ("content-type", object.content_type.as_str()),
        ("content-encoding", &object.content_encoding),
        ("cache-control", CACHE_CONTROL),
        ("accept-ranges", "bytes"),
        ("etag", &object.etag),
        ("last-modified", &object.last_modified),
        ("content-range", &object.content_range),
    ] {
        if !value.is_empty() {
            reply.set(name, value);
        }
    }
    if object.content_length > 0 {
        reply.set("content-length", &object.content_length.to_string());
    }
    let mut response = Response::new(if head { full(Bytes::new()) } else { object.body });
    *response.status_mut() = StatusCode::from_u16(reply.status).unwrap_or(StatusCode::OK);
    *response.headers_mut() = reply.headers;
    response
}

/// What `promhttp` writes for go-services' registry: nothing counts but the one gauge.
const METRICS: &str = "# HELP rmh_active_connections Live connections.\n# TYPE rmh_active_connections gauge\nrmh_active_connections{service=\"assets\"} 0\n";

fn metrics(gzip: bool) -> Reply {
    let mut reply = Reply::new(200)
        .with("content-type", "text/plain; version=0.0.4; charset=utf-8; escaping=underscores")
        .with("vary", "Accept-Encoding");
    let mut body = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    match gzip.then(|| body.write_all(METRICS.as_bytes()).and_then(|()| body.finish())) {
        Some(Ok(packed)) => reply.with("content-encoding", "gzip").body(packed),
        _ => {
            reply.body = METRICS.into();
            reply
        }
    }
}

/// The routes: /health, /metrics and the four prefixes.
pub async fn route<B>(store: Arc<dyn Store>, request: Request<B>) -> Response<Body> {
    let method = request.method().as_str().to_string();
    let head = method == "HEAD";
    let path = request.uri().path().to_string();
    let query = request.uri().query();
    let moved = |to: String| {
        let location = match query {
            Some(q) if !q.is_empty() => format!("{to}?{q}"),
            _ => to,
        };
        redirect(307, &method, &location).into_response()
    };
    let cleaned = clean_path(&path);
    if cleaned != path && method != "CONNECT" {
        return moved(cleaned);
    }
    let decoded = unescape(&path, false).unwrap_or_else(|| path.clone());
    let mut segments = decoded.strip_prefix('/').unwrap_or("").splitn(2, '/');
    let top = segments.next().unwrap_or("");
    let under = segments.next().is_some();
    match decoded.as_str() {
        "/health" => whole(
            Reply::new(200)
                .with("content-type", "application/json")
                .body("{\"service\":\"assets\",\"status\":\"ok\"}\n"),
            head,
        ),
        "/metrics" => {
            let gzip = request
                .headers()
                .get("accept-encoding")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.contains("gzip"));
            whole(metrics(gzip), head)
        }
        _ if PREFIXES.contains(&top) && under => serve(store.as_ref(), &method, &decoded, request.headers()).await,
        _ if PREFIXES.contains(&top) => moved(format!("{path}/")),
        _ => whole(not_found(), head),
    }
}

/// The listener's handler.
pub fn handler(store: Arc<dyn Store>) -> site_svc::web::Handler {
    Arc::new(move |request: Request<hyper::body::Incoming>| {
        let store = store.clone();
        Box::pin(async move { route(store, request).await })
    })
}

/// A body from bytes, for a store in memory.
pub fn memory(bytes: impl Into<Bytes>) -> Body {
    http_body_util::Full::new(bytes.into()).map_err(|never| match never {}).boxed()
}
