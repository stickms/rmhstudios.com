//! Hands a request to the Node app and its answer back, a piece at a time in both directions.
//!
//! The app must see what it saw when Apache spoke to it directly: the same path, `Host` and `X-Forwarded-For`. The last
//! is left exactly as it came. The app takes the entry Apache appended as the client's address (`lib/rate-limit.ts`), so
//! one more would put every visitor in one rate limit.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use http::uri::{Authority, PathAndQuery, Scheme};
use http::{HeaderMap, HeaderName, Request, Response, StatusCode, Uri, Version, header};
use http_body_util::{BodyExt, Either, Full};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use serde::Deserialize;
use site_api::Api;
use site_ui::pages::Answer;
use site_ui::viewer::Viewer;

use crate::{Body, text};

/// As long as a page's answers are waited for. Then the reader gets the page that says so (`Documents::broken`).
const VIEWER_TIMEOUT: Duration = Duration::from_secs(6);

/// On the answer that stands in for an app that did not give one.
#[derive(Clone, Copy)]
pub struct NotUp;

pub struct Upstream {
    client: Client<HttpConnector, Body>,
    authority: Authority,
    /// The endpoints that have moved to Rust. What it does not have, Node does.
    pub api: Option<Arc<Api>>,
}

impl Upstream {
    pub fn new(authority: Authority, api: Option<Arc<Api>>) -> Self {
        let mut connector = HttpConnector::new();
        connector.set_nodelay(true);
        connector.set_connect_timeout(Some(Duration::from_secs(5)));
        // The app closes an idle connection after 75 seconds (server/nitro/keepalive.ts), and a new process after
        // Node's own 5 until its first request. Closing first means a request never meets a closing connection.
        let client = Client::builder(TokioExecutor::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(Duration::from_secs(4))
            .build(connector);
        Self { client, authority, api }
    }

    pub async fn send(&self, request: Request<Body>) -> Response<Body> {
        let (mut parts, body) = request.into_parts();
        let path = parts.uri.path_and_query().cloned().unwrap_or(PathAndQuery::from_static("/"));
        let mut uri = http::uri::Parts::default();
        uri.scheme = Some(Scheme::HTTP);
        uri.authority = Some(self.authority.clone());
        uri.path_and_query = Some(path);
        let Ok(uri) = Uri::from_parts(uri) else { return text(StatusCode::BAD_REQUEST, "Bad request") };
        parts.uri = uri;
        parts.version = Version::HTTP_11;
        strip_hop_headers(&mut parts.headers);
        parts.headers.remove(header::EXPECT);

        match self.client.request(Request::from_parts(parts, body)).await {
            Ok(response) => {
                let (mut parts, body) = response.into_parts();
                strip_hop_headers(&mut parts.headers);
                parts.version = Version::HTTP_11;
                Response::from_parts(parts, Body::Right(Either::Left(body)))
            }
            Err(error) => {
                if !error.is_connect() {
                    eprintln!("[rmh-web] the app did not answer: {error}: {:?}", std::error::Error::source(&error));
                }
                let mut response =
                    text(StatusCode::SERVICE_UNAVAILABLE, "The site is starting. Try again in a moment.");
                response.headers_mut().insert(header::RETRY_AFTER, http::HeaderValue::from_static("5"));
                response.extensions_mut().insert(NotUp);
                response
            }
        }
    }
}

impl Upstream {
    /// `GET path` for the reader who sent `reader`: from Rust in this process if it has the endpoint, else from Node.
    /// None if there was no whole answer.
    pub async fn get(&self, path: &str, reader: &HeaderMap) -> Option<Answer> {
        // What the session and the rate limit read: the cookie, and the address Apache or Cloudflare wrote down.
        let mut headers = HeaderMap::new();
        for name in
            ["cookie", "host", "user-agent", "x-forwarded-for", "x-forwarded-proto", "cf-connecting-ip", "x-real-ip"]
        {
            for value in reader.get_all(name) {
                headers.append(HeaderName::from_static(name), value.clone());
            }
        }
        if let Some(api) = &self.api
            && let Some(reply) = api.inside(path, &headers).await
        {
            return Some(Answer { status: reply.status.as_u16(), body: (&*reply.body).into() });
        }
        let mut ask =
            Request::get(format!("http://{}{path}", self.authority)).body(Body::Left(Full::default())).ok()?;
        *ask.headers_mut() = headers;
        let answer = self.client.request(ask).await.ok()?;
        let status = answer.status().as_u16();
        let body = answer.into_body().collect().await.ok()?.to_bytes();
        Some(Answer { status, body: (&*body).into() })
    }

    /// Who a request's reader is (`GET /api/viewer`). None if it did not say in time.
    pub async fn viewer(&self, reader: &HeaderMap) -> Option<ViewerPage> {
        let answer = tokio::time::timeout(VIEWER_TIMEOUT, self.get("/api/viewer", reader)).await.ok()??;
        if answer.status != 200 {
            return None;
        }
        serde_json::from_slice(&answer.body).map_err(|e| eprintln!("[rmh-web] /api/viewer: {e}")).ok()
    }
}

/// What a page needs to know about its one reader.
#[derive(Clone, Deserialize)]
pub struct ViewerPage {
    #[serde(flatten)]
    pub viewer: Viewer,
    pub prepaint: String,
    pub fonts: Fonts,
}

#[derive(Clone, Deserialize)]
pub struct Fonts {
    pub chosen: BTreeMap<String, String>,
    pub preloads: Vec<String>,
    pub sheets: Vec<String>,
}

/// Headers about one connection, which must not travel to the next (RFC 9110, 7.6.1), and those `Connection` names.
fn strip_hop_headers(headers: &mut HeaderMap) {
    let named: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|name| name.trim().parse().ok())
        .collect();
    for name in named {
        headers.remove(name);
    }
    for name in ["connection", "keep-alive", "proxy-connection", "te", "trailer", "transfer-encoding", "upgrade"] {
        headers.remove(name);
    }
}
