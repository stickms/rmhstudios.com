//! `lib/ssrf-guard.server.ts`: a request to a link a member gave.
//!
//! The name is resolved here, every address it has must be public, and the connection is made to the address that was
//! checked, so no second lookup can point it elsewhere. Each redirect is checked the same way. As Node's `fetch` does, a
//! link with a name and password in it is refused, and so are the ports browsers refuse.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Empty};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore, crypto::ring};
use url::{Host, Url};

const MAX_REDIRECTS: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(5);

fn private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 0
        || a == 10
        || a == 127
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 224
}

fn embedded(high: u16, low: u16) -> Ipv4Addr {
    Ipv4Addr::from((u32::from(high) << 16) | u32::from(low))
}

fn private_v6(ip: Ipv6Addr) -> bool {
    let g = ip.segments();
    let zero = |n: usize| g[..n].iter().all(|x| *x == 0);
    if zero(7) && g[7] <= 1 {
        return true;
    }
    // The forms that carry an IPv4 address are judged by it.
    if zero(5) && g[5] == 0xffff {
        return private_v4(embedded(g[6], g[7]));
    }
    if zero(6) {
        return private_v4(embedded(g[6], g[7]));
    }
    if g[0] == 0x64 && g[1] == 0xff9b {
        if g[2] == 1 {
            return true;
        }
        if g[2] == 0 && g[3] == 0 && g[4] == 0 && g[5] == 0 {
            return private_v4(embedded(g[6], g[7]));
        }
    }
    if g[0] == 0x2002 {
        return private_v4(embedded(g[1], g[2]));
    }
    (g[0] == 0x2001 && g[1] == 0)
        || (g[0] == 0x2001 && g[1] == 0xdb8)
        || (g[0] == 0x100 && g[1] == 0 && g[2] == 0 && g[3] == 0)
        || (g[0] & 0xfe00) == 0xfc00
        || (g[0] & 0xffc0) == 0xfe80
        || (g[0] & 0xffc0) == 0xfec0
        || (g[0] & 0xff00) == 0xff00
}

pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => private_v4(v4),
        IpAddr::V6(v6) => private_v6(v6),
    }
}

/// The ports `fetch` will not speak to (the Fetch standard's list).
const BAD_PORTS: [u16; 83] = [
    0, 1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102, 103, 104, 109,
    110, 111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465, 512, 513, 514, 515, 526, 530, 531,
    532, 540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060,
    5061, 6000, 6566, 6665, 6666, 6667, 6668, 6669, 6679, 6697, 10080,
];

#[derive(Debug)]
pub struct Refused;

/// The address to connect to, when every address of the link's host is public.
async fn check(url: &Url) -> Result<SocketAddr, Refused> {
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return Err(Refused);
    }
    let port = url.port_or_known_default().ok_or(Refused)?;
    if BAD_PORTS.contains(&port) {
        return Err(Refused);
    }
    let addresses: Vec<SocketAddr> = match url.host() {
        Some(Host::Ipv4(ip)) => vec![SocketAddr::new(ip.into(), port)],
        // Node looks the bracketed text up as a name, which fails: an IPv6 literal is refused.
        Some(Host::Ipv6(_)) | None => return Err(Refused),
        Some(Host::Domain(name)) => {
            let looked = tokio::time::timeout(TIMEOUT, tokio::net::lookup_host((name, port))).await;
            looked.map_err(|_| Refused)?.map_err(|_| Refused)?.collect()
        }
    };
    if addresses.iter().any(|address| is_private(address.ip())) {
        return Err(Refused);
    }
    addresses.first().copied().ok_or(Refused)
}

// The provider with post-quantum exchange needs a C toolchain the image does not have.
#[allow(deprecated)]
static TLS: LazyLock<Option<TlsConnector>> = LazyLock::new(|| {
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = ClientConfig::builder_with_provider(Arc::new(ring::default_provider()))
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Some(TlsConnector::from(Arc::new(config)))
});

pub struct Answer {
    pub status: u16,
    pub headers: http::HeaderMap,
    pub body: Incoming,
    /// The body is to be read by then.
    pub until: Instant,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// `headers.get`: several joined, bytes as Latin-1.
    pub fn header(&self, name: &str) -> Option<String> {
        let all: Vec<String> = self
            .headers
            .get_all(name)
            .iter()
            .map(|value| value.as_bytes().iter().map(|b| char::from(*b)).collect())
            .collect();
        (!all.is_empty()).then(|| all.join(", "))
    }

    /// The first bytes of the body: what one read gives.
    pub async fn first(&mut self) -> Option<Bytes> {
        loop {
            let frame = tokio::time::timeout_at(self.until, self.body.frame()).await.ok()??.ok()?;
            if let Ok(data) = frame.into_data()
                && !data.is_empty()
            {
                return Some(data);
            }
        }
    }
}

async fn send<S>(stream: S, request: http::Request<Empty<Bytes>>) -> Result<http::Response<Incoming>, Refused>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.map_err(|_| Refused)?;
    tokio::spawn(async move {
        // Ends when the body is read or dropped.
        let _ = connection.await;
    });
    sender.send_request(request).await.map_err(|_| Refused)
}

async fn once(url: &Url, method: &http::Method, range: Option<&str>) -> Result<Answer, Refused> {
    let address = check(url).await?;
    let until = Instant::now() + TIMEOUT;
    let host = url.host_str().ok_or(Refused)?.to_owned();
    let authority = url.port().map_or_else(|| host.clone(), |port| format!("{host}:{port}"));
    let mut target = url.path().to_owned();
    if let Some(query) = url.query() {
        target.push('?');
        target.push_str(query);
    }
    let mut request = http::Request::builder()
        .method(method)
        .uri(target)
        .header("host", authority)
        .header("accept", "*/*")
        .header("accept-encoding", "identity")
        .header("user-agent", "node");
    if let Some(range) = range {
        request = request.header("range", range);
    }
    let request = request.body(Empty::new()).map_err(|_| Refused)?;
    let response = tokio::time::timeout_at(until, async {
        let stream = TcpStream::connect(address).await.map_err(|_| Refused)?;
        if url.scheme() == "http" {
            return send(stream, request).await;
        }
        let name = ServerName::try_from(host.clone()).map_err(|_| Refused)?;
        let stream = TLS.as_ref().ok_or(Refused)?.connect(name, stream).await.map_err(|_| Refused)?;
        send(stream, request).await
    })
    .await
    .map_err(|_| Refused)??;
    let (parts, body) = response.into_parts();
    Ok(Answer { status: parts.status.as_u16(), headers: parts.headers, body, until })
}

/// `safeFetch` with `allowedProtocols: ['http:', 'https:']` and five seconds a hop.
pub async fn fetch(url: &Url, method: http::Method, range: Option<&str>) -> Result<Answer, Refused> {
    let mut current = url.clone();
    for _ in 0..=MAX_REDIRECTS {
        let answer = once(&current, &method, range).await?;
        if !(300..400).contains(&answer.status) {
            return Ok(answer);
        }
        let Some(location) = answer.header("location").filter(|l| !l.is_empty()) else { return Ok(answer) };
        current = current.join(&location).map_err(|_| Refused)?;
    }
    Err(Refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request and the reading of the answer, on a connection the guard would never make.
    #[tokio::test]
    async fn an_answer_is_read_as_far_as_is_asked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = [0; 1024];
            let read = stream.read(&mut asked).await.unwrap();
            assert!(asked[..read].starts_with(b"GET /film HTTP/1.1\r\n"));
            let answer = b"HTTP/1.1 206 Partial Content\r\ncontent-type: application/octet-stream\r\ncontent-length: 8\r\n\r\n#EXTM3U\n";
            stream.write_all(answer).await.unwrap();
        });
        let stream = TcpStream::connect(address).await.unwrap();
        let request = http::Request::get("/film").header("host", "h").body(Empty::new()).unwrap();
        let (parts, body) = send(stream, request).await.unwrap().into_parts();
        let until = Instant::now() + TIMEOUT;
        let mut answer = Answer { status: parts.status.as_u16(), headers: parts.headers, body, until };
        assert!(answer.ok());
        assert_eq!(answer.header("content-type").as_deref(), Some("application/octet-stream"));
        assert_eq!(&answer.first().await.unwrap()[..], b"#EXTM3U\n");
    }

    #[tokio::test]
    async fn inward_links_are_refused() {
        for url in [
            "http://127.0.0.1/",
            "http://0x7f.1/",
            "http://2130706433/",
            "http://localhost:8080/",
            "http://10.0.0.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://[2606:4700::1111]/",
            "http://user:pw@example.com/",
            "http://example.com:22/",
            "ftp://example.com/",
        ] {
            assert!(check(&Url::parse(url).unwrap()).await.is_err(), "{url}");
        }
        assert_eq!(check(&Url::parse("http://8.8.8.8/x").unwrap()).await.unwrap().port(), 80);
    }
}
