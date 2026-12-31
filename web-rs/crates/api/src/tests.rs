//! The checks before an endpoint runs, without a database: whatever would need one here fails, and what must be refused
//! is refused before it is asked.

use http_body_util::Full;

use super::*;
use crate::endpoint::{Cached, Ctx, Given, Input, Invalid, Who, answer, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::Json;

/// A body that the test can still look at once the endpoint has it.
#[derive(Clone)]
struct Watched(Arc<std::sync::Mutex<Full<Bytes>>>);

impl Watched {
    fn new(body: Full<Bytes>) -> Self {
        Watched(Arc::new(std::sync::Mutex::new(body)))
    }
}

impl http_body::Body for Watched {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        std::pin::Pin::new(&mut *self.0.lock().unwrap()).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.0.lock().unwrap().is_end_stream()
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.0.lock().unwrap().size_hint()
    }
}

fn app() -> Arc<App> {
    // Port 9 (discard) has no listener.
    let db = db::Db::open("postgres://a:b@127.0.0.1:9/c", "NOT_SET").unwrap();
    Arc::new(App {
        read: db.clone(),
        db,
        bus: crate::bus::Bus::new(None),
        storage: crate::storage::Storage::folder(std::env::temp_dir().join("rmh-api-tests")),
        redis: None,
        cache: cache::Cache::new(None),
        limiter: limit::Limiter::new(None, Some("1")),
        build: Build::default(),
        usage: crate::developer::Usage::default(),
        auth: crate::auth::Config::from_environment("0123456789abcdef0123456789abcdef", "http://127.0.0.1:1").unwrap(),
        keys: session::Keys::new("0123456789abcdef0123456789abcdef", false),
        origins: origins(&[Some("https://rmhstudios.com:443/x".to_owned())]),
        trusted_hops: 1,
        micro: Micro::new(None),
    })
}

struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(valid::object(given.body)?.must("name", valid::text(1..=5))?.to_owned()))
    }
}

async fn hello(_: Ctx, name: Name) -> Result<Json<String>, Fail> {
    Ok(Json(format!("hello {}", name.0)))
}

async fn ask(app: &Arc<App>, endpoint: &Endpoint, headers: &[(&'static str, &str)], body: &str) -> Reply {
    let headers: HeaderMap = headers
        .iter()
        .map(|(name, value)| (HeaderName::from_static(name), HeaderValue::from_str(value).unwrap()))
        .collect();
    let (path, query) = ("/api/viewer".to_owned(), String::new());
    let body = Full::new(Bytes::from(body.to_owned()));
    let method = endpoint.method.clone();
    answer(
        app.clone(),
        endpoint,
        Asked { method, path, query, params: Vec::new(), headers: headers.into(), body, inner: false },
    )
    .await
    .unwrap()
}

fn said(reply: &Reply) -> (u16, &str) {
    (reply.status.as_u16(), std::str::from_utf8(&reply.body).unwrap())
}

const COOKIE: (&str, &str) =
    ("cookie", "better-auth.session_token=forged.AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=");

#[tokio::test]
async fn nobody_is_refused_before_their_request_is_read() {
    let (app, post) = (app(), endpoint(Method::POST, "/api/viewer", hello));
    for headers in [&[][..], &[COOKIE]] {
        assert_eq!(said(&ask(&app, &post, headers, "{").await), (401, r#"{"error":"Unauthorized"}"#));
    }
    let admin = endpoint(Method::POST, "/api/viewer", hello).for_whom(Who::Admin);
    assert_eq!(ask(&app, &admin, &[COOKIE], "{}").await.status, 401);
}

#[tokio::test]
async fn an_early_refusal_discards_a_small_body_but_leaves_large_uploads_alone() {
    let post = endpoint(Method::POST, "/api/viewer", hello);
    for (size, drained) in [(1_000_009, true), (3_000_000, false)] {
        let body = Watched::new(Full::new(Bytes::from(vec![0; size])));
        let asked = Asked {
            method: Method::POST,
            path: "/api/viewer".into(),
            query: String::new(),
            params: Vec::new(),
            headers: HeaderMap::new().into(),
            body: body.clone(),
            inner: false,
        };
        assert_eq!(answer(app(), &post, asked).await.unwrap().status, 401);
        assert_eq!(body.0.lock().unwrap().is_end_stream(), drained);
    }
}

#[tokio::test]
async fn a_write_another_site_sends_is_refused_or_nobodys() {
    let app = app();
    let evil = [COOKIE, ("origin", "https://evil.example")];
    let post = endpoint(Method::POST, "/api/viewer", hello);
    assert_eq!(said(&ask(&app, &post, &evil, "{}").await), (403, r#"{"error":"Forbidden"}"#));
    let own = [COOKIE, ("origin", "https://rmhstudios.com"), ("sec-fetch-site", "same-site")];
    assert_eq!(ask(&app, &post, &own, "{}").await.status, 401);
    // One browser says where it was sent from, another only who sent it.
    for (origin, site, status) in [
        ("https://blog.rmhstudios.com", "same-site", 403),
        ("null", "cross-site", 403),
        ("http://a.b", "", 401),
        ("https://a.b", "", 403),
        ("https://evil.example", "same-origin", 401),
    ] {
        let headers = [COOKIE, ("host", "a.b"), ("origin", origin), ("sec-fetch-site", site)];
        assert_eq!(ask(&app, &post, &headers, "{}").await.status, status, "{origin} {site}");
    }
    let anybody = endpoint(Method::POST, "/api/viewer", hello).for_whom(Who::Anybody);
    assert_eq!(said(&ask(&app, &anybody, &evil, r#"{"name":"you"}"#).await), (200, r#""hello you""#));
}

#[tokio::test]
async fn a_limit_comes_before_what_was_sent_is_read() {
    let limit = Limit::new("t", 1.0, 60_000);
    let (app, post) = (app(), endpoint(Method::POST, "/api/viewer", hello).for_whom(Who::Unasked).limit(limit));
    let from = |ip| [("x-forwarded-for", ip)];
    assert_eq!(said(&ask(&app, &post, &from("6.6.6.6, 1.1.1.1"), "{").await), (400, r#"{"error":"Invalid input"}"#));
    assert_eq!(ask(&app, &post, &from("7.7.7.7, 1.1.1.1"), r#"{"name":"a"}"#).await.status, 429);
    assert_eq!(ask(&app, &post, &from("1.1.1.2"), r#"{"name":"a"}"#).await.status, 200);
}

#[tokio::test]
async fn a_body_is_read_as_far_as_it_may_be_long() {
    let (app, post) = (app(), endpoint(Method::POST, "/api/viewer", hello).for_whom(Who::Unasked).most_body(20));
    let too_long = (413, r#"{"error":"Request body too large"}"#);
    assert_eq!(said(&ask(&app, &post, &[], &format!(r#"{{"name":"a","b":"{}"}}"#, "x".repeat(20))).await), too_long);
    assert_eq!(said(&ask(&app, &post, &[("content-length", "21")], "{}").await), too_long);
    for wrong in ["", "[]", "null", r#"{"name":""}"#, r#"{"name":"abcdef"}"#, r#"{"name":1}"#] {
        assert_eq!(ask(&app, &post, &[], wrong).await.status, 400, "{wrong}");
    }
}

#[tokio::test]
async fn what_breaks_says_nothing_of_why() {
    let broken = async |_: Ctx, (): ()| Err::<Json<()>, _>(Fail::broke("postgres://a:b@host"));
    let get = endpoint(Method::GET, "/api/viewer", broken).for_whom(Who::Unasked);
    assert_eq!(said(&ask(&app(), &get, &[], "").await), (500, r#"{"error":"Internal Server Error"}"#));
}

#[tokio::test]
async fn an_answer_says_who_may_keep_it() {
    let app = app();
    let get = |who| endpoint(Method::GET, "/api/viewer", async |_, ()| Ok(Json(1))).for_whom(who);
    let kept = |reply: &Reply| {
        let of = |name| reply.headers.get(name).map(|value: &HeaderValue| value.to_str().unwrap().to_owned());
        (of("cache-control"), of("vary"), of("etag").is_some())
    };
    let own = (Some("private, no-store".to_owned()), Some("Cookie".to_owned()), false);
    assert_eq!(kept(&ask(&app, &get(Who::Anybody), &[], "").await), own);
    assert_eq!(kept(&ask(&app, &get(Who::Unasked), &[COOKIE], "").await), own);
    assert_eq!(kept(&ask(&app, &get(Who::Unasked), &[], "").await), (None, None, false));
    let public = get(Who::Unasked).cached(Cached::public(15).shared(30).stale(60));
    let reply = ask(&app, &public, &[], "").await;
    let control = "public, max-age=15, s-maxage=30, stale-while-revalidate=60";
    assert_eq!(kept(&reply), (Some(control.to_owned()), Some("Accept-Encoding".to_owned()), true));
    let tag = reply.headers["etag"].to_str().unwrap().to_owned();
    let again = ask(&app, &public, &[("if-none-match", tag.trim_start_matches("W/"))], "").await;
    assert_eq!((again.status.as_u16(), again.body.len()), (304, 0));
    assert_eq!(again.headers["etag"], tag.as_str());
}

#[test]
fn every_endpoint_is_declared_as_it_may_be() {
    switched(endpoints::all(), "").unwrap();
    let get = || endpoint(Method::GET, "/api/viewer", async |_, ()| Ok(Json(1)));
    let public = Cached::public(1);
    assert!(get().cached(public).mistake().is_some(), "one member's answer for all");
    assert!(get().for_whom(Who::Anybody).feature(entitle::AD_FREE).cached(public).mistake().is_some());
    assert!(get().for_whom(Who::Unasked).cached(public).mistake().is_none());
    assert!(endpoint(Method::GET, "/api/no-such", async |_, ()| Ok(Json(1))).mistake().is_some());
}

#[test]
fn one_endpoint_can_be_turned_off() {
    let names = |off: &str| {
        let mut names: Vec<_> = switched(endpoints::all(), off)
            .unwrap()
            .into_keys()
            .filter(|(path, _)| *path == "/api/settings/alt-text")
            .map(|(_, method)| method.to_string())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(""), ["GET", "POST"]);
    assert_eq!(names("/api/viewer, POST /api/settings/alt-text"), ["GET"]);
    assert!(names("/api/settings/alt-text,").is_empty());
    assert_eq!(names(" post  /api/settings/alt-text "), ["GET"]);
    assert!(names("GET /api/settings/alt-text,/api/settings/alt-text").is_empty());
    for wrong in ["/api/settings/alt-txt", "DELETE /api/settings/alt-text", "all"] {
        assert!(switched(endpoints::all(), wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_switch_is_off_however_somebody_says_no() {
    assert!(["0", " false ", "OFF", "No"].into_iter().all(says_no));
    assert!(!["", "1", "true", "on", "yes"].into_iter().any(says_no));
}

#[tokio::test]
async fn only_a_page_of_ours_asks_without_being_counted() {
    let app = app();
    let once = endpoint(Method::GET, "/api/viewer", async |_, ()| Ok(Json(1)));
    let once = once.for_whom(Who::Unasked).limit(Limit::new("once", 1.0, 60_000));
    let ask = async |inner| {
        let (path, query) = ("/api/viewer".to_owned(), String::new());
        let (params, headers, body) = (Vec::new(), HeaderMap::new().into(), Empty::<Bytes>::new());
        let asked = Asked { method: Method::GET, path, query, params, headers, body, inner };
        answer(app.clone(), &once, asked).await.unwrap().status.as_u16()
    };
    assert_eq!([ask(true).await, ask(true).await, ask(false).await, ask(false).await], [200, 200, 200, 429]);
    assert_eq!(ask(true).await, 200);
}

#[test]
fn an_origin_is_written_as_a_browser_writes_it() {
    let of = |url: &str| origins(&[Some(url.to_owned())]).pop().unwrap();
    assert_eq!(of("https://Rmh.Example:443/path"), "https://rmh.example");
    assert_eq!(of("http://127.0.0.1:7431"), "http://127.0.0.1:7431");
}

async fn panics(_: Ctx, _: ()) -> Result<Json<()>, Fail> {
    panic!("on purpose")
}

#[tokio::test]
async fn a_panic_is_a_failure_so_that_a_claimed_key_is_given_back() {
    let app = app();
    let endpoint = endpoint(Method::GET, "/api/viewer", panics).for_whom(Who::Unasked);
    let reply = ask(&app, &endpoint, &[], "").await;
    assert_eq!(said(&reply), (500, r#"{"error":"Internal Server Error"}"#));
}
