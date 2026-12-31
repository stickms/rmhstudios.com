//! An outgoing HTTP/1.1 and HTTP/2 client that behaves as Go's default transport does where the services can see it:
//! kept-alive connections (or a fresh one for each request), `Accept-Encoding: gzip` undone for the caller, redirects
//! followed, and the time each part of a request took.

use std::collections::HashMap;
use std::io::Write;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderMap, Method, Request, Response, Uri, Version};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::client::conn::{http1, http2};
use hyper_util::rt::{TokioExecutor, TokioIo};
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

/// When each part of a request began and ended. It is filled as the request goes, so it can be read after a timeout.
#[derive(Default, Clone)]
pub struct Trace {
    pub dns_start: Option<Instant>,
    pub dns_done: Option<Instant>,
    pub connect_start: Option<Instant>,
    pub connect_done: Option<Instant>,
    pub tls_start: Option<Instant>,
    pub tls_done: Option<Instant>,
    pub first_byte: Option<Instant>,
    pub reused: bool,
    pub family: &'static str,
    pub attempts: i64,
    pub addrs: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Timeout,
    Dns,
    Refused,
    Reset,
    Tls,
    Network,
}

/// A request that got no answer, with the words Go would use after `Get "url": `.
#[derive(Debug, Clone)]
pub struct Failure {
    pub kind: Kind,
    pub message: String,
}

fn failure(kind: Kind, message: impl Into<String>) -> Failure {
    Failure { kind, message: message.into() }
}

fn io_failure(e: &std::io::Error, doing: &str) -> Failure {
    use std::io::ErrorKind as E;
    match e.kind() {
        E::ConnectionRefused => failure(Kind::Refused, format!("{doing}: connect: connection refused")),
        E::ConnectionReset => failure(Kind::Reset, format!("{doing}: read: connection reset by peer")),
        E::TimedOut => failure(Kind::Timeout, format!("{doing}: i/o timeout")),
        E::UnexpectedEof => failure(Kind::Reset, "unexpected EOF"),
        _ => failure(Kind::Network, format!("{doing}: {e}")),
    }
}

/// What the server presented.
#[derive(Clone)]
pub struct Peer {
    pub certificate: Vec<u8>,
    pub version: &'static str,
}

enum Sender {
    One(http1::SendRequest<Full<Bytes>>),
    Two(http2::SendRequest<Full<Bytes>>),
}

/// A connection taken from the pool or newly made. Hand it back once the body has been read to its end.
pub struct Conn {
    key: String,
    sender: Sender,
    pub peer: Option<Peer>,
}

pub struct Exchange {
    pub response: Response<Incoming>,
    pub conn: Conn,
    /// The body is gzip and this client asked for it, so the caller reads it through [`Gunzip`].
    pub gzip: bool,
}

pub struct Client {
    pool: Mutex<HashMap<String, Vec<Conn>>>,
    tls: OnceLock<Arc<rustls::ClientConfig>>,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

// ring and not aws-lc: it needs no more than a C compiler in the image.
#[allow(deprecated)]
fn tls_config() -> Arc<rustls::ClientConfig> {
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(cert);
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = match rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions() {
        Ok(b) => b.with_root_certificates(roots).with_no_client_auth(),
        Err(_) => unreachable!("ring offers TLS 1.2 and 1.3"),
    };
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Arc::new(config)
}

impl Client {
    pub fn new() -> Self {
        Client { pool: Mutex::new(HashMap::new()), tls: OnceLock::new() }
    }

    fn take(&self, key: &str) -> Option<Conn> {
        let mut pool = self.pool.lock().unwrap_or_else(|e| e.into_inner());
        let list = pool.get_mut(key)?;
        while let Some(conn) = list.pop() {
            let open = match &conn.sender {
                Sender::One(s) => !s.is_closed(),
                Sender::Two(s) => !s.is_closed(),
            };
            if open {
                return Some(conn);
            }
        }
        None
    }

    pub fn release(&self, conn: Conn) {
        let mut pool = self.pool.lock().unwrap_or_else(|e| e.into_inner());
        let list = pool.entry(conn.key.clone()).or_default();
        if list.len() < 2 {
            list.push(conn);
        }
    }

    async fn dial(&self, uri: &Uri, key: String, trace: &mut Trace) -> Result<Conn, Failure> {
        let secure = uri.scheme_str() == Some("https");
        let host = uri.host().unwrap_or("").trim_start_matches('[').trim_end_matches(']').to_string();
        let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
        let addresses: Vec<std::net::SocketAddr> = if let Ok(ip) = host.parse::<IpAddr>() {
            vec![(ip, port).into()]
        } else {
            trace.dns_start = Some(Instant::now());
            let found = tokio::net::lookup_host((host.as_str(), port)).await;
            trace.dns_done = Some(Instant::now());
            let found: Vec<_> = match found {
                Ok(a) => a.collect(),
                Err(_) => return Err(failure(Kind::Dns, format!("dial tcp: lookup {host}: no such host"))),
            };
            trace.addrs = found.len() as i64;
            found
        };
        let mut last = failure(Kind::Dns, format!("dial tcp: lookup {host}: no such host"));
        let mut stream = None;
        for address in addresses {
            trace.connect_start = Some(Instant::now());
            trace.attempts += 1;
            if trace.family.is_empty() {
                trace.family = if address.is_ipv6() { "ipv6" } else { "ipv4" };
            }
            let dialled = TcpStream::connect(address).await;
            trace.connect_done = Some(Instant::now());
            match dialled {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last = io_failure(&e, &format!("dial tcp {address}")),
            }
        }
        let Some(stream) = stream else { return Err(last) };
        let _ = stream.set_nodelay(true);
        let broken = |e: hyper::Error| failure(Kind::Network, e.to_string());
        if !secure {
            let (sender, conn) = http1::handshake(TokioIo::new(stream)).await.map_err(broken)?;
            tokio::spawn(conn);
            return Ok(Conn { key, sender: Sender::One(sender), peer: None });
        }
        let name = ServerName::try_from(host).map_err(|e| failure(Kind::Tls, format!("tls: {e}")))?;
        let connector = TlsConnector::from(self.tls.get_or_init(tls_config).clone());
        trace.tls_start = Some(Instant::now());
        let shaken = connector.connect(name, stream).await;
        trace.tls_done = Some(Instant::now());
        let tls = shaken.map_err(|e| {
            let text = e.to_string();
            if text.contains("certificate") {
                failure(Kind::Tls, format!("tls: failed to verify certificate: x509: {text}"))
            } else if e.get_ref().is_some() {
                failure(Kind::Tls, format!("tls: {text}"))
            } else {
                io_failure(&e, "remote error")
            }
        })?;
        let (_, session) = tls.get_ref();
        let peer = session.peer_certificates().and_then(|c| c.first()).map(|c| Peer {
            certificate: c.to_vec(),
            version: match session.protocol_version() {
                Some(rustls::ProtocolVersion::TLSv1_3) => "TLS 1.3",
                _ => "TLS 1.2",
            },
        });
        let two = session.alpn_protocol() == Some(b"h2");
        let sender = if two {
            let (sender, conn) = http2::handshake(TokioExecutor::new(), TokioIo::new(tls)).await.map_err(broken)?;
            tokio::spawn(conn);
            Sender::Two(sender)
        } else {
            let (sender, conn) = http1::handshake(TokioIo::new(tls)).await.map_err(broken)?;
            tokio::spawn(conn);
            Sender::One(sender)
        };
        Ok(Conn { key, sender, peer })
    }

    /// One request and its response's headers, redirects not followed.
    pub async fn send_once(
        &self,
        method: &Method,
        uri: &Uri,
        headers: &HeaderMap,
        body: &Bytes,
        fresh: bool,
        trace: &mut Trace,
    ) -> Result<Exchange, Failure> {
        let scheme = uri.scheme_str().unwrap_or("");
        if scheme != "http" && scheme != "https" {
            return Err(failure(Kind::Network, format!("unsupported protocol scheme \"{scheme}\"")));
        }
        let Some(authority) = uri.authority() else {
            return Err(failure(Kind::Network, "http: no Host in request URL"));
        };
        let key = format!("{scheme}://{authority}");
        let ask_gzip = *method != Method::HEAD && !headers.contains_key("accept-encoding");
        loop {
            let pooled = if fresh { None } else { self.take(&key) };
            let reused = pooled.is_some();
            let mut conn = match pooled {
                Some(c) => c,
                None => self.dial(uri, key.clone(), trace).await?,
            };
            trace.reused = reused;
            let two = matches!(conn.sender, Sender::Two(_));
            let mut request = Request::new(Full::new(body.clone()));
            *request.method_mut() = method.clone();
            *request.headers_mut() = headers.clone();
            if two {
                *request.uri_mut() = uri.clone();
                *request.version_mut() = Version::HTTP_2;
            } else {
                let path = uri.path_and_query().map_or("/", |p| p.as_str());
                *request.uri_mut() = path.parse().map_err(|_| failure(Kind::Network, "invalid URL"))?;
                if let Ok(host) = authority.as_str().parse() {
                    request.headers_mut().insert(http::header::HOST, host);
                }
                if fresh {
                    request.headers_mut().insert(http::header::CONNECTION, http::HeaderValue::from_static("close"));
                }
            }
            if ask_gzip {
                request.headers_mut().insert(http::header::ACCEPT_ENCODING, http::HeaderValue::from_static("gzip"));
            }
            let sent = match &mut conn.sender {
                Sender::One(s) => {
                    if s.ready().await.is_err() && reused {
                        continue;
                    }
                    s.send_request(request).await
                }
                Sender::Two(s) => {
                    if s.ready().await.is_err() && reused {
                        continue;
                    }
                    s.send_request(request).await
                }
            };
            match sent {
                Ok(mut response) => {
                    trace.first_byte = Some(Instant::now());
                    let gzip = ask_gzip
                        && response
                            .headers()
                            .get("content-encoding")
                            .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"gzip"));
                    if gzip {
                        response.headers_mut().remove("content-encoding");
                        response.headers_mut().remove("content-length");
                    }
                    return Ok(Exchange { response, conn, gzip });
                }
                // A kept connection the server had closed: once more, on a new one.
                Err(e) if reused && (e.is_canceled() || e.is_closed() || e.is_incomplete_message()) => {}
                Err(e) => {
                    let mut source: Option<&dyn std::error::Error> = std::error::Error::source(&e);
                    while let Some(s) = source {
                        if let Some(io) = s.downcast_ref::<std::io::Error>() {
                            return Err(io_failure(io, "read tcp"));
                        }
                        source = s.source();
                    }
                    if e.is_incomplete_message() || e.is_closed() {
                        return Err(failure(Kind::Reset, "EOF"));
                    }
                    return Err(failure(Kind::Network, e.to_string()));
                }
            }
        }
    }

    /// A request with its redirects followed, as `http.Client.Do`.
    pub async fn send(
        &self,
        method: Method,
        url: &str,
        headers: &HeaderMap,
        body: Bytes,
        fresh: bool,
        trace: &mut Trace,
    ) -> Result<Exchange, Failure> {
        let mut uri: Uri = url.parse().map_err(|_| failure(Kind::Network, "invalid URL"))?;
        let mut method = method;
        let mut body = body;
        for _ in 0..10 {
            let exchange = self.send_once(&method, &uri, headers, &body, fresh, trace).await?;
            let status = exchange.response.status().as_u16();
            let location = exchange.response.headers().get("location").and_then(|v| v.to_str().ok());
            let next = match (status, location) {
                (301..=303 | 307 | 308, Some(l)) if !l.is_empty() => resolve(&uri, l),
                _ => return Ok(exchange),
            };
            if matches!(status, 301..=303) && method != Method::GET && method != Method::HEAD {
                method = Method::GET;
                body = Bytes::new();
            }
            let Some(next) = next else { return Err(failure(Kind::Network, "failed to parse Location header")) };
            let mut exchange = exchange;
            if tokio::time::timeout(Duration::from_millis(250), drain(exchange.response.body_mut(), 1 << 20))
                .await
                .is_ok_and(|whole| whole)
            {
                self.release(exchange.conn);
            }
            uri = next;
        }
        Err(failure(Kind::Network, "stopped after 10 redirects"))
    }
}

/// A `Location` against the address that answered with it.
fn resolve(base: &Uri, location: &str) -> Option<Uri> {
    let scheme = base.scheme_str()?;
    let authority = base.authority()?;
    let location = location.split('#').next()?;
    let text = if location.contains("://") {
        location.to_string()
    } else if let Some(rest) = location.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if location.starts_with('/') {
        format!("{scheme}://{authority}{location}")
    } else {
        let dir = base.path().rsplit_once('/').map_or("", |(d, _)| d);
        format!("{scheme}://{authority}{dir}/{location}")
    };
    text.parse().ok()
}

/// Reads and drops up to `limit` bytes; true when the body ended.
pub async fn drain(body: &mut Incoming, limit: usize) -> bool {
    let mut seen = 0;
    while seen <= limit {
        match body.frame().await {
            None => return true,
            Some(Err(_)) => return false,
            Some(Ok(frame)) => seen += frame.data_ref().map_or(0, Bytes::len),
        }
    }
    false
}

/// Undoes `Content-Encoding: gzip` as the body comes in.
pub struct Gunzip(flate2::write::GzDecoder<Vec<u8>>);

impl Default for Gunzip {
    fn default() -> Self {
        Gunzip(flate2::write::GzDecoder::new(Vec::new()))
    }
}

impl Gunzip {
    pub fn push(&mut self, chunk: &[u8], out: &mut Vec<u8>) -> bool {
        if self.0.write_all(chunk).and_then(|()| self.0.flush()).is_err() {
            return false;
        }
        out.append(self.0.get_mut());
        true
    }
}
