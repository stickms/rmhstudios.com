//! Hands a request to the Node app and its answer back, a piece at a time in both directions.
//!
//! The app must see what it saw when Apache spoke to it directly: the same path, `Host` and `X-Forwarded-For`. The last
//! is left exactly as it came. The app takes the entry Apache appended as the client's address (`lib/rate-limit.ts`), so
//! one more would put every visitor in one rate limit.

use std::collections::BTreeMap;
use std::time::Duration;

use http::uri::{Authority, PathAndQuery, Scheme};
use http::{HeaderMap, HeaderName, Request, Response, StatusCode, Uri, Version, header};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use serde::Deserialize;
use site_ui::viewer::Viewer;

use crate::{Body, text};

/// As long as the React root waits for the session (`app/routes/__root.tsx`). Then React draws the page.
const VIEWER_TIMEOUT: Duration = Duration::from_millis(800);

pub struct Upstream {
    client: Client<HttpConnector, Body>,
    authority: Authority,
}

impl Upstream {
    pub fn new(authority: Authority) -> Self {
        let mut connector = HttpConnector::new();
        connector.set_nodelay(true);
        connector.set_connect_timeout(Some(Duration::from_secs(5)));
        // The app closes an idle connection after 75 seconds (server/nitro/keepalive.ts), and a new process after
        // Node's own 5 until its first request. Closing first means a request never meets a closing connection.
        let client = Client::builder(TokioExecutor::new())
            .pool_timer(TokioTimer::new())
            .pool_idle_timeout(Duration::from_secs(4))
            .build(connector);
        Self { client, authority }
    }

    pub async fn send(&self, request: Request<Incoming>) -> Response<Body> {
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

        match self.client.request(Request::from_parts(parts, Body::Right(body))).await {
            Ok(response) => {
                let (mut parts, body) = response.into_parts();
                strip_hop_headers(&mut parts.headers);
                parts.version = Version::HTTP_11;
                Response::from_parts(parts, Body::Right(body))
            }
            Err(error) => {
                if !error.is_connect() {
                    eprintln!("[rmh-web] the app did not answer: {error}: {:?}", std::error::Error::source(&error));
                }
                let mut response =
                    text(StatusCode::SERVICE_UNAVAILABLE, "The site is starting. Try again in a moment.");
                response.headers_mut().insert(header::RETRY_AFTER, http::HeaderValue::from_static("5"));
                response
            }
        }
    }
}

impl Upstream {
    /// Asks the app who a request's reader is (`lib/api/routes/viewer.server.ts`). None if it did not say in time.
    pub async fn viewer(&self, request: &HeaderMap) -> Option<ViewerPage> {
        let mut ask =
            Request::get(format!("http://{}/api/viewer", self.authority)).body(Body::Left(Full::default())).ok()?;
        // What the session and the rate limit read: the cookie, and the address Apache wrote down.
        for name in ["cookie", "host", "user-agent", "x-forwarded-for", "x-forwarded-proto"] {
            for value in request.get_all(name) {
                ask.headers_mut().append(HeaderName::from_static(name), value.clone());
            }
        }
        let answer = async {
            let answer = self.client.request(ask).await.ok()?;
            let ok = answer.status().is_success();
            let body = answer.into_body().collect().await.ok()?.to_bytes();
            if ok {
                serde_json::from_slice(&body).map_err(|e| eprintln!("[rmh-web] /api/viewer: {e}")).ok()
            } else {
                None
            }
        };
        tokio::time::timeout(VIEWER_TIMEOUT, answer).await.ok()?
    }
}

/// What a page needs to know about its one reader.
#[derive(Deserialize)]
pub struct ViewerPage {
    #[serde(flatten)]
    pub viewer: Viewer,
    pub prepaint: String,
    pub fonts: Fonts,
}

#[derive(Deserialize)]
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
