//! The API alone, to compare it with Node's (`scripts/web-rs/machine.sh api`). It builds in seconds, since it leaves out
//! the pages. What Rust does not have goes to Node, as `rmh-web` sends it, without that server's care for connections.
//!
//! PORT, APP_PORT (Node's) and WEB_RS_BUILD are `rmh-web`'s.

use std::convert::Infallible;
use std::sync::Arc;

use bytes::Bytes;
use http::{Request, Response};
use http_body_util::{BodyExt, Either, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioIo};
use site_api::js::Json;
use site_api::{Api, Build, Security};

type Error = Box<dyn std::error::Error + Send + Sync>;

fn port(name: &str) -> Result<u16, Error> {
    Ok(std::env::var(name).map_err(|_| format!("{name} is not set"))?.parse()?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let (own, app) = (port("PORT")?, port("APP_PORT")?);
    let file = std::env::var("WEB_RS_BUILD").unwrap_or_else(|_| ".output/server/web-rs.json".to_owned());
    let bridge = std::fs::read(file)?;
    let whole = Json::parse(&bridge).ok_or("the build is no JSON")?;
    let text = |of: &str, name: &str| {
        let value = whole.get(of).and_then(|of| of.get(name)).and_then(Json::as_str);
        value.map(str::to_owned).ok_or_else(|| format!("the build has no {of}.{name}"))
    };
    #[derive(serde::Deserialize)]
    struct Bridge {
        api: Build,
    }
    let build: Bridge = serde_json::from_slice(&bridge)?;
    let build = Build { prepaint: text("prepaint", "config")?, ..build.api };
    let security = Security {
        enforced: text("csp", "enforced")?,
        report_only: text("csp", "reportOnly")?,
        reporting_endpoints: text("csp", "reportingEndpoints")?,
    };
    let api = Arc::new(Api::open(build, &security, site_endpoints::all())?);
    api.start();
    let client: Client<_, Either<Incoming, Full<Bytes>>> = Client::builder(TokioExecutor::new()).build_http();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", own)).await?;
    println!("{} endpoints on {own}", api.len());
    loop {
        let (stream, _) = listener.accept().await?;
        let (api, client) = (api.clone(), client.clone());
        let service = service_fn(move |request: Request<Incoming>| {
            let (api, client) = (api.clone(), client.clone());
            async move {
                let mut request = match api.find(request.method(), request.uri().path()) {
                    Some(found) => match api.answer(found, request).await {
                        Ok(mut response) => {
                            return Ok::<_, Infallible>(match site_api::stream::take(&mut response) {
                                Some(events) => response.map(|_| Either::Right(events.map_err(Error::from).boxed())),
                                None => response.map(|body| Either::Left(Full::new(body))),
                            });
                        }
                        Err(nodes) => nodes.map(|()| Either::Right(Full::default())),
                    },
                    None => request.map(Either::Left),
                };
                let path = request.uri().path_and_query().map_or("/", |path| path.as_str());
                if let Ok(uri) = format!("http://127.0.0.1:{app}{path}").parse() {
                    *request.uri_mut() = uri;
                }
                // Better Auth takes a sign-up only from the site's own address.
                if let Some(site) = std::env::var("BETTER_AUTH_URL").ok().and_then(|site| site.parse().ok())
                    && request.headers().contains_key(http::header::ORIGIN)
                {
                    request.headers_mut().insert(http::header::ORIGIN, site);
                }
                Ok(match client.request(request).await {
                    // A body of either kind, so that both boxes are one.
                    Ok(response) => response.map(|body| Either::Right(body.map_err(Error::from).boxed())),
                    Err(error) => {
                        let mut response = Response::new(Either::Left(Full::new(error.to_string().into())));
                        *response.status_mut() = http::StatusCode::BAD_GATEWAY;
                        response
                    }
                })
            }
        });
        tokio::spawn(hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service));
    }
}
