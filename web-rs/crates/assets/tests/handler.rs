//! go-services' handler and objectstore tests.

use std::sync::{Arc, Mutex};

use http::{HeaderMap, Request};
use http_body_util::BodyExt;
use site_assets::*;

struct Fake {
    seen: Mutex<Vec<(String, GetOptions)>>,
    answer: Box<dyn Fn() -> Result<Object, StoreError> + Send + Sync>,
}

impl Store for Fake {
    fn get<'a>(&'a self, key: &'a str, options: GetOptions) -> Getting<'a> {
        self.seen.lock().unwrap().push((key.into(), options));
        Box::pin(async move { (self.answer)() })
    }
}

fn fake(answer: impl Fn() -> Result<Object, StoreError> + Send + Sync + 'static) -> Arc<Fake> {
    Arc::new(Fake { seen: Mutex::default(), answer: Box::new(answer) })
}

fn object(body: &'static str, status: u16, content_range: &str, encoding: &str) -> Object {
    Object {
        body: memory(body),
        content_type: "application/pdf".into(),
        content_encoding: encoding.into(),
        content_length: body.len() as i64,
        content_range: content_range.into(),
        etag: "\"abc\"".into(),
        last_modified: String::new(),
        status,
    }
}

async fn ask(store: Arc<Fake>, method: &str, path: &str, headers: &[(&str, &str)]) -> (u16, HeaderMap, String) {
    let mut request = Request::builder().method(method).uri(path);
    for (k, v) in headers {
        request = request.header(*k, *v);
    }
    let response = route(store, request.body(()).unwrap()).await;
    let (head, body) = response.into_parts();
    let body = body.collect().await.unwrap().to_bytes();
    (head.status.as_u16(), head.headers, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn an_object_is_served_with_its_cache_headers() {
    let f = fake(|| Ok(object("PDFDATA", 200, "", "")));
    for method in ["GET", "HEAD"] {
        let (status, headers, body) = ask(f.clone(), method, "/library/book.pdf", &[]).await;
        assert_eq!((status, headers["content-length"].to_str().unwrap()), (200, "7"));
        assert_eq!(headers["cache-control"], CACHE_CONTROL);
        assert_eq!(headers["accept-ranges"], "bytes");
        assert!(!headers.contains_key("content-encoding"));
        assert_eq!(body, if method == "GET" { "PDFDATA" } else { "" });
    }
    assert_eq!(f.seen.lock().unwrap()[0].0, "library/book.pdf");
    let (_, headers, _) = ask(fake(|| Ok(object("x", 200, "", "gzip"))), "GET", "/library/book.pdf", &[]).await;
    assert_eq!(headers["content-encoding"], "gzip");
}

#[tokio::test]
async fn a_range_is_passed_through() {
    let f = fake(|| Ok(object("DATA", 206, "bytes 0-3/100", "")));
    let (status, headers, _) = ask(f.clone(), "GET", "/music/song.mp3", &[("range", "bytes=0-3")]).await;
    assert_eq!((status, headers["content-range"].to_str().unwrap()), (206, "bytes 0-3/100"));
    assert_eq!(f.seen.lock().unwrap()[0].1.range, "bytes=0-3");
}

#[tokio::test]
async fn refusals() {
    let f = fake(|| Err(StoreError::NotFound));
    for path in ["/secrets/passwd", "/library/%2e%2e/secrets"] {
        assert_eq!(ask(f.clone(), "GET", path, &[]).await.0, 404);
    }
    assert!(f.seen.lock().unwrap().is_empty());
    for path in ["/library/../secrets", "/library", "/library/a..b"] {
        assert_ne!(ask(f.clone(), "GET", path, &[]).await.0, 200);
    }
    assert_eq!(ask(f.clone(), "GET", "/models/missing.glb", &[]).await.0, 404);
    assert_eq!(ask(f, "POST", "/models/a.glb", &[]).await.0, 405);
    assert_eq!(ask(fake(|| Err(StoreError::RangeNotSatisfiable)), "GET", "/music/s.mp3", &[]).await.0, 416);
    assert_eq!(ask(fake(|| Err(StoreError::Other("x".into()))), "GET", "/music/s.mp3", &[]).await.0, 502);
}

#[tokio::test]
async fn a_304_carries_the_buckets_validators_never_the_requests() {
    for (sent, etag) in [("*", "\"v9\""), ("\"a\", \"b\"", "\"b\""), ("*", ""), ("\"a\"", "")] {
        let f = fake(move || Err(StoreError::NotModified { etag: etag.into(), last_modified: String::new() }));
        let (status, headers, body) = ask(f.clone(), "GET", "/library/book.pdf", &[("if-none-match", sent)]).await;
        assert_eq!((status, body.as_str()), (304, ""));
        assert_eq!(headers.get("etag").map_or("", |v| v.to_str().unwrap()), etag);
        assert_eq!(headers["cache-control"], CACHE_CONTROL);
        assert_eq!(f.seen.lock().unwrap()[0].1.if_none_match, sent);
    }
}

#[test]
fn the_bucket_is_configured_from_the_environment() {
    let env = |bucket: &'static str| {
        move |k: &str| match k {
            "S3_ENDPOINT" => "http://minio:9000".to_string(),
            "S3_BUCKET" => bucket.to_string(),
            _ => String::new(),
        }
    };
    let c = s3::load_config(env("rmh-media")).unwrap();
    assert!(c.path_style && c.region == "us-east-1");
    assert!(s3::load_config(env("")).is_err());
    assert_eq!(s3::encode_path("music/a b+c&d=e.mp3"), "music/a%20b%2Bc%26d%3De.mp3");
}
