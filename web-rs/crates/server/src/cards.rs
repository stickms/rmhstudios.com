//! What the share cards (`site-cards`) need of this server: a page as a signed-out visitor gets it, asked at our own
//! door so that it is drawn by whoever draws it, and the site's own pictures from the Node app.

use std::path::Path;
use std::time::Duration;

use http::{Request, header};
use http_body_util::{BodyExt, Empty, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use site_api::endpoint::Endpoint;
use site_api::safe_fetch::{Options, fetch};
use site_cards::{Boxed, Env, Host};

use crate::bridge::Bridge;

type Body = Empty<bytes::Bytes>;

const PAGE_PATIENCE: Duration = Duration::from_secs(8);
const PICTURE_PATIENCE: Duration = Duration::from_secs(4);
/// `REMOTE_TIMEOUT_MS`.
const REMOTE_PATIENCE: Duration = Duration::from_millis(3500);
const MOST_PAGE: usize = 2 << 20;
const MOST_PICTURE: usize = 12 << 20;

struct Own {
    client: Client<HttpConnector, Body>,
    /// This server, which draws every page or hands it on.
    door: String,
    /// The Node app, which keeps every endpoint until the last has moved.
    app: String,
}

struct Got {
    status: u16,
    kind: String,
    location: Option<String>,
    body: Vec<u8>,
}

impl Own {
    async fn get(&self, url: String, most: usize, patience: Duration) -> Option<Got> {
        let ask = Request::get(url)
            .header(header::ACCEPT, "text/html,image/*;q=0.9,*/*;q=0.5")
            .header(header::USER_AGENT, "rmh-cards")
            .body(Body::new())
            .ok()?;
        let answer = async {
            let response = self.client.request(ask).await.ok()?;
            let text = |name| response.headers().get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
            let (status, kind) = (response.status().as_u16(), text(header::CONTENT_TYPE).unwrap_or_default());
            let location = text(header::LOCATION);
            let body = Limited::new(response.into_body(), most).collect().await.ok()?.to_bytes().into();
            Some(Got { status, kind, location, body })
        };
        tokio::time::timeout(patience, answer).await.ok()?
    }
}

impl Host for Own {
    fn page<'a>(&'a self, path: &'a str) -> Boxed<'a, Option<String>> {
        Box::pin(async move {
            let mut got = self.get(format!("{}{path}", self.door), MOST_PAGE, PAGE_PATIENCE).await?;
            // A page that reads its query sends a reader without one to the same address with it left empty.
            if got.status == 307
                && let Some(to) = got.location.as_deref()
                && let Some(query) = to.split_once('?').and_then(|(at, query)| at.ends_with(path).then_some(query))
            {
                got = self.get(format!("{}{path}?{query}", self.door), MOST_PAGE, PAGE_PATIENCE).await?;
            }
            (got.status == 200 && got.kind.contains("text/html"))
                .then(|| String::from_utf8_lossy(&got.body).into_owned())
        })
    }

    fn own<'a>(&'a self, path: &'a str) -> Boxed<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            let got = self.get(format!("{}{path}", self.app), MOST_PICTURE, PICTURE_PATIENCE).await?;
            (got.status == 200).then_some(got.body)
        })
    }

    fn remote<'a>(&'a self, url: &'a str, most: usize) -> Boxed<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            let options = Options { timeout: REMOTE_PATIENCE, ..Options::default() };
            let mut got = fetch(url, options).await.ok()?;
            if !got.status.is_success() {
                return None;
            }
            // Cut off the moment it passes the cap, whatever its `Content-Length` said.
            let mut body = Vec::new();
            while let Some(chunk) = got.chunk().await.ok()? {
                if body.len() + chunk.len() > most {
                    return None;
                }
                body.extend_from_slice(&chunk);
            }
            Some(body)
        })
    }
}

/// The endpoints under `/api/og/`, or why there are none. `WEB_RS_CARDS=0` leaves them to Node.
pub fn endpoints(bridge: &Bridge, build: &Path, door: u16, app: u16) -> Result<Vec<Endpoint>, String> {
    if site_api::is_off("WEB_RS_CARDS") {
        return Err("turned off (WEB_RS_CARDS=0)".to_owned());
    }
    let data = bridge.share_cards().ok_or("the build says nothing for them")?;
    let own = Own {
        client: Client::builder(TokioExecutor::new()).pool_idle_timeout(Duration::from_secs(4)).build_http(),
        door: format!("http://127.0.0.1:{door}"),
        app: format!("http://127.0.0.1:{app}"),
    };
    // `.output/server/web-rs.json` beside `.output/public`.
    let public = build.parent().unwrap_or(build).join("../public");
    let env = Env::open(Box::new(own), data, public)?;
    Ok(site_cards::endpoints::endpoints(&env))
}
