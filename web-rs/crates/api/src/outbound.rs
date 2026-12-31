//! Requests to other sites, with TLS checked against the public roots that come with the build.
//!
//! This client goes wherever it is told. **An address a user chose must not be given to it** without the guard of
//! `lib/ssrf-guard.server.ts`; it follows no redirect, so none can lead it elsewhere.

use std::sync::LazyLock;
use std::time::Duration;

use bytes::Bytes;
use http::{Request, Response};
use http_body_util::Full;
use hyper::body::Incoming;
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

use crate::fail::Fail;

static CLIENT: LazyLock<Client<HttpsConnector<HttpConnector>, Full<Bytes>>> = LazyLock::new(|| {
    // Said here, so that it does not hang on which provider something else has made the default.
    // `ring` has no post-quantum key exchange. The provider that has needs a C++ toolchain to build.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = HttpsConnectorBuilder::new()
        .with_provider_and_webpki_roots(provider)
        .expect("ring has the protocol versions of rustls");
    let connector = tls.https_or_http().enable_http1().build();
    Client::builder(TokioExecutor::new()).build(connector)
});

/// Sends `request` and gives the answer's head, within `patience`. Its body is the caller's to read, or to drop.
pub async fn send(request: Request<Full<Bytes>>, patience: Duration) -> Result<Response<Incoming>, Fail> {
    match tokio::time::timeout(patience, CLIENT.request(request)).await {
        Ok(Ok(response)) => Ok(response),
        // The address is not logged: some carry a secret.
        Ok(Err(error)) => Err(Fail::broke(format_args!("request failed: {error}"))),
        Err(_) => Err(Fail::broke("request timed out")),
    }
}
