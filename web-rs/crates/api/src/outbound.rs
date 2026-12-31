//! Requests to places that the site itself names: the object store, the models, Steam, Discord. One pool of
//! connections. **A URL that a member gave goes through `safe_fetch` instead**, which decides which addresses may be
//! reached at all.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bytes::Bytes;
use http::{Request, Response};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper_rustls::HttpsConnector;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioTimer};
use tokio_rustls::rustls;

use crate::fail::Fail;

/// The certificates we take, the same for both kinds of request.
#[expect(deprecated, reason = "ring builds for musl with nothing but a C compiler")]
pub(crate) static TLS: LazyLock<Arc<rustls::ClientConfig>> = LazyLock::new(|| {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("ring has the default versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
});

static CLIENT: LazyLock<Client<HttpsConnector<HttpConnector>, Full<Bytes>>> = LazyLock::new(|| {
    let mut http = HttpConnector::new();
    http.enforce_http(false);
    http.set_connect_timeout(Some(Duration::from_secs(10)));
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_tls_config((**TLS).clone())
        .https_or_http()
        .enable_http1()
        .wrap_connector(http);
    Client::builder(TokioExecutor::new())
        .pool_timer(TokioTimer::new())
        .pool_idle_timeout(Duration::from_secs(4))
        .build(https)
});

/// Sends a request and waits up to `patience` for the head of the answer. The body is the caller's to read.
pub async fn send(request: Request<Full<Bytes>>, patience: Duration) -> Result<Response<Incoming>, Fail> {
    // The host is enough for the log: a path or a query may hold a key.
    let host = request.uri().host().unwrap_or_default().to_owned();
    match tokio::time::timeout(patience, CLIENT.request(request)).await {
        Ok(Ok(response)) => Ok(response),
        Ok(Err(error)) => Err(Fail::broke(format!("{host} could not be asked: {error}"))),
        Err(_) => Err(Fail::broke(format!("{host} did not answer in time"))),
    }
}

/// A body, whole, of at most `most` bytes.
pub async fn read(body: Incoming, most: usize, patience: Duration) -> Result<Bytes, Fail> {
    let limited = http_body_util::Limited::new(body, most);
    match tokio::time::timeout(patience, limited.collect()).await {
        Ok(Ok(whole)) => Ok(whole.to_bytes()),
        Ok(Err(error)) => Err(Fail::broke(format!("a body broke off or was too long: {error}"))),
        Err(_) => Err(Fail::broke("a body took too long")),
    }
}

/// A `GET` of JSON from a place that the caller names: the status, and the body of a success.
pub async fn get_json(url: &str, authorization: &str, most: usize, patience: Duration) -> Result<(u16, Bytes), Fail> {
    let request = Request::get(url)
        .header("authorization", authorization)
        .header("accept", "application/json")
        .body(Full::new(Bytes::new()))
        .map_err(Fail::broke)?;
    let response = send(request, patience).await?;
    let status = response.status();
    let body = if status.is_success() { read(response.into_body(), most, patience).await? } else { Bytes::new() };
    Ok((status.as_u16(), body))
}

/// A JSON `POST` to a place that the caller names, for a caller that wants the status alone.
pub async fn post_json(url: &str, authorization: &str, body: Vec<u8>, patience: Duration) -> Result<u16, Fail> {
    let request = Request::post(url)
        .header("authorization", authorization)
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .map_err(Fail::broke)?;
    Ok(send(request, patience).await?.status().as_u16())
}
