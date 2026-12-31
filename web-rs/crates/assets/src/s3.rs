//! A reader of an S3-compatible bucket (go-services/pkg/objectstore): one signed GET, with ranges and revalidation.

use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, HeaderValue, Method, Uri};
use http_body_util::BodyExt;
use hyper::body::{Body as HttpBody, Frame, Incoming, SizeHint};
use sha2::{Digest, Sha256};
use site_svc::client::{Client, Conn, Trace};
use site_svc::gotime;
use site_svc::web::BoxError;

use crate::{GetOptions, Getting, Object, Store, StoreError};

const EMPTY_SHA: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
const ATTEMPTS: u32 = 3;

#[derive(Debug, Clone)]
pub struct Config {
    pub endpoint: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub bucket: String,
    pub path_style: bool,
}

/// The S3_* environment. `get` reads a variable, empty when unset.
pub fn load_config(get: impl Fn(&str) -> String) -> Result<Config, String> {
    let region = get("S3_REGION");
    let c = Config {
        endpoint: get("S3_ENDPOINT"),
        region: if region.is_empty() { "us-east-1".into() } else { region },
        access_key: get("S3_ACCESS_KEY_ID"),
        secret_key: get("S3_SECRET_ACCESS_KEY"),
        bucket: get("S3_BUCKET"),
        path_style: get("S3_FORCE_PATH_STYLE") != "false",
    };
    if c.bucket.is_empty() {
        return Err("objectstore: S3_BUCKET is required".into());
    }
    if c.endpoint.is_empty() {
        return Err("objectstore: S3_ENDPOINT is required".into());
    }
    Ok(c)
}

pub struct S3 {
    config: Config,
    client: Arc<Client>,
}

/// S3's encoding of a key: everything but the unreserved characters and the slash.
pub fn encode_path(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(key: &[u8], data: &str) -> Vec<u8> {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) else { return Vec::new() };
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// The AWS Signature Version 4 `Authorization` value of a GET with no query.
pub fn authorization(c: &Config, host: &str, path: &str, at: i64) -> (String, String) {
    let t = gotime::civil(at);
    let day = format!("{:04}{:02}{:02}", t.year, t.month, t.day);
    let stamp = format!("{day}T{:02}{:02}{:02}Z", t.hour, t.minute, t.second);
    let signed = "host;x-amz-content-sha256;x-amz-date";
    let canonical = format!(
        "GET\n{path}\n\nhost:{host}\nx-amz-content-sha256:{EMPTY_SHA}\nx-amz-date:{stamp}\n\n{signed}\n{EMPTY_SHA}"
    );
    let scope = format!("{day}/{}/s3/aws4_request", c.region);
    let to_sign = format!("AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}", hex(&Sha256::digest(canonical.as_bytes())));
    let mut key = mac(format!("AWS4{}", c.secret_key).as_bytes(), &day);
    for part in [c.region.as_str(), "s3", "aws4_request"] {
        key = mac(&key, part);
    }
    let signature = hex(&mac(&key, &to_sign));
    (
        format!("AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}", c.access_key),
        stamp,
    )
}

/// The bucket's body, giving the connection back when it has been read to its end.
struct Streamed {
    key: String,
    inner: Incoming,
    conn: Option<(Arc<Client>, Conn)>,
}

impl HttpBody for Streamed {
    type Data = Bytes;
    type Error = BoxError;

    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<Frame<Bytes>, BoxError>>> {
        let polled = Pin::new(&mut self.inner).poll_frame(cx);
        if (matches!(polled, Poll::Ready(None)) || self.inner.is_end_stream())
            && let Some((client, conn)) = self.conn.take()
        {
            client.release(conn);
        }
        if let Poll::Ready(Some(Err(e))) = &polled {
            crate::LOG.warn(
                "assets stream interrupted",
                &[("key", self.key.clone().into()), ("error", e.to_string().into())],
            );
        }
        polled.map(|f| f.map(|r| r.map_err(Into::into)))
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

/// `<Code>` of an S3 error body.
fn error_code(body: &str) -> &str {
    body.split_once("<Code>").and_then(|(_, rest)| rest.split_once("</Code>")).map_or("", |(code, _)| code)
}

impl S3 {
    pub fn new(config: Config) -> S3 {
        S3 { config, client: Arc::new(Client::new()) }
    }

    fn address(&self, key: &str) -> Result<(Uri, String, String), StoreError> {
        let c = &self.config;
        let bad = || StoreError::Other(format!("objectstore: bad S3_ENDPOINT for {key}"));
        let base: Uri = c.endpoint.parse().map_err(|_| bad())?;
        let scheme = base.scheme_str().ok_or_else(bad)?;
        let mut host = base.authority().ok_or_else(bad)?.as_str().to_string();
        // The default port is left out of the signed Host.
        let default = if scheme == "https" { ":443" } else { ":80" };
        if let Some(bare) = host.strip_suffix(default) {
            host = bare.to_string();
        }
        let prefix = base.path().trim_end_matches('/');
        let path = if c.path_style {
            format!("{prefix}/{}/{}", encode_path(&c.bucket), encode_path(key))
        } else {
            host = format!("{}.{host}", c.bucket);
            format!("{prefix}/{}", encode_path(key))
        };
        let uri = format!("{scheme}://{host}{path}").parse().map_err(|_| bad())?;
        Ok((uri, host, path))
    }

    async fn fetch(&self, key: &str, options: GetOptions) -> Result<Object, StoreError> {
        let c = &self.config;
        if c.access_key.is_empty() || c.secret_key.is_empty() {
            return Err(StoreError::Other(format!("objectstore: get {key:?}: static credentials are empty")));
        }
        let (uri, host, path) = self.address(key)?;
        let mut attempt = 0;
        let exchange = loop {
            attempt += 1;
            let (auth, stamp) = authorization(c, &host, &path, gotime::unix_ms());
            let mut headers = HeaderMap::new();
            // The stored bytes as they are: a gzip object stays gzip.
            headers.insert("accept-encoding", HeaderValue::from_static("identity"));
            headers.insert("x-amz-content-sha256", HeaderValue::from_static(EMPTY_SHA));
            let since = gotime::parse_http_time(&options.if_modified_since)
                .map(|t| gotime::format(t, gotime::HTTP_TIME))
                .unwrap_or_default();
            for (name, value) in [
                ("authorization", auth.as_str()),
                ("x-amz-date", &stamp),
                ("range", &options.range),
                ("if-none-match", &options.if_none_match),
                ("if-modified-since", &since),
            ] {
                if !value.is_empty()
                    && let Ok(v) = HeaderValue::from_str(value)
                {
                    headers.insert(name, v);
                }
            }
            let mut trace = Trace::default();
            let sent = self.client.send_once(&Method::GET, &uri, &headers, &Bytes::new(), false, &mut trace).await;
            let retry = match &sent {
                Ok(x) => matches!(x.response.status().as_u16(), 500 | 502 | 503 | 504),
                Err(_) => true,
            };
            if retry && attempt < ATTEMPTS {
                tokio::time::sleep(Duration::from_millis(100 << attempt)).await;
                continue;
            }
            break sent.map_err(|e| StoreError::Other(format!("objectstore: get {key:?}: {}", e.message)))?;
        };
        let status = exchange.response.status().as_u16();
        let header = |name: &str| {
            exchange
                .response
                .headers()
                .get(name)
                .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned())
                .unwrap_or_default()
        };
        if status == 304 {
            let (etag, last_modified) = (header("etag"), header("last-modified"));
            self.client.release(exchange.conn);
            return Err(StoreError::NotModified { etag, last_modified });
        }
        if !(200..300).contains(&status) {
            let body = http_body_util::Limited::new(exchange.response.into_body(), 64 << 10)
                .collect()
                .await
                .map(|b| String::from_utf8_lossy(&b.to_bytes()).into_owned())
                .unwrap_or_default();
            return Err(match error_code(&body) {
                "NoSuchKey" | "NotFound" => StoreError::NotFound,
                "InvalidRange" => StoreError::RangeNotSatisfiable,
                "" if status == 404 => StoreError::NotFound,
                code => StoreError::Other(format!("objectstore: get {key:?}: HTTP {status} {code}")),
            });
        }
        let content_range = header("content-range");
        let last_modified = header("last-modified");
        let mut object = Object {
            content_type: header("content-type"),
            content_encoding: header("content-encoding"),
            content_length: header("content-length").parse().unwrap_or(0),
            etag: header("etag"),
            last_modified: gotime::parse_http_time(&last_modified)
                .map(|t| gotime::format(t, gotime::HTTP_TIME))
                .unwrap_or_default(),
            status: if content_range.is_empty() { 200 } else { 206 },
            content_range,
            body: crate::memory(Bytes::new()),
        };
        object.body = Streamed {
            key: key.into(),
            inner: exchange.response.into_body(),
            conn: Some((self.client.clone(), exchange.conn)),
        }
        .boxed();
        Ok(object)
    }
}

impl Store for S3 {
    fn get<'a>(&'a self, key: &'a str, options: GetOptions) -> Getting<'a> {
        Box::pin(self.fetch(key, options))
    }
}
