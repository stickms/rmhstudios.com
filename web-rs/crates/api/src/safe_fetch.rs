//! `safeFetch` (`lib/ssrf-guard.server.ts`): **the only way to ask a URL that a member gave.** Only public addresses are
//! reached, every address a name has is checked, the connection goes to the very address that was checked, and every
//! redirect is checked anew.

use std::future::Future;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use url::{Host, Url};

#[derive(Debug, PartialEq)]
pub enum Refused {
    /// `SsrfError`: the address may not be asked, with Node's words for why.
    Ssrf(String),
    /// It could not be asked, or broke off.
    Failed(String),
    TooSlow,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Ssrf(why) | Refused::Failed(why) => f.write_str(why),
            Refused::TooSlow => f.write_str("Response body read timed out"),
        }
    }
}

impl From<Refused> for crate::fail::Fail {
    fn from(refused: Refused) -> Self {
        crate::fail::Fail::broke(refused)
    }
}

fn ssrf(why: impl Into<String>) -> Refused {
    Refused::Ssrf(why.into())
}

/// `SafeFetchOptions`.
#[derive(Clone)]
pub struct Options<'a> {
    pub method: Method,
    pub headers: HeaderMap,
    pub body: Bytes,
    /// `allowedProtocols: ['http:', 'https:']`. Else https alone.
    pub allow_http: bool,
    /// Only these hosts and those under them.
    pub allowed_hosts: Option<&'a [&'a str]>,
    pub max_redirects: u8,
    /// For each hop up to its headers, and for the last one until its body is read.
    pub timeout: Duration,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            method: Method::GET,
            headers: HeaderMap::new(),
            body: Bytes::new(),
            allow_http: false,
            allowed_hosts: None,
            max_redirects: 3,
            timeout: Duration::from_secs(5),
        }
    }
}

fn private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    matches!(a, 0 | 10 | 127 | 224..)
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && (b == 168 || b == 0))
        || (a == 100 && (64..=127).contains(&b))
        || (a == 198 && (b == 18 || b == 19))
}

fn private_v6(ip: Ipv6Addr) -> bool {
    let g = ip.segments();
    let zero_to = |n: usize| g[..n].iter().all(|x| *x == 0);
    let carried = |hi: u16, lo: u16| private_v4(Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo)));
    if zero_to(7) && g[7] <= 1 {
        return true;
    }
    if (zero_to(5) && g[5] == 0xffff) || zero_to(6) {
        return carried(g[6], g[7]);
    }
    if g[0] == 0x64 && g[1] == 0xff9b {
        if g[2] == 1 {
            return true;
        }
        if g[2..6] == [0; 4] {
            return carried(g[6], g[7]);
        }
    }
    if g[0] == 0x2002 {
        return carried(g[1], g[2]);
    }
    (g[0] == 0x2001 && (g[1] == 0 || g[1] == 0xdb8))
        || (g[0] == 0x100 && g[1..4] == [0; 3])
        || g[0] & 0xfe00 == 0xfc00
        || g[0] & 0xffc0 == 0xfe80
        || g[0] & 0xffc0 == 0xfec0
        || g[0] & 0xff00 == 0xff00
}

/// `isPrivateIp`: an address that nobody's URL may reach.
pub fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => private_v4(ip),
        IpAddr::V6(ip) => private_v6(ip),
    }
}

/// The ports `fetch` does not speak to (the Fetch standard).
const BAD_PORTS: [u16; 82] = [
    1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 69, 77, 79, 87, 95, 101, 102, 103, 104, 109, 110,
    111, 113, 115, 117, 119, 123, 135, 137, 139, 143, 161, 179, 389, 427, 465, 512, 513, 514, 515, 526, 530, 531, 532,
    540, 548, 554, 556, 563, 587, 601, 636, 989, 990, 993, 995, 1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061,
    6000, 6566, 6665, 6666, 6667, 6668, 6669, 6679, 6697, 10080,
];

type Resolved<'a> = Pin<Box<dyn Future<Output = std::io::Result<Vec<IpAddr>>> + Send + 'a>>;

/// What a test changes: who knows a name's addresses, and where a connection to one really goes.
struct World {
    resolve: fn(&str) -> Resolved<'_>,
    dial: fn(IpAddr, u16) -> SocketAddr,
}

const REAL: World = World {
    resolve: |host| Box::pin(async move { Ok(tokio::net::lookup_host((host, 0)).await?.map(|a| a.ip()).collect()) }),
    dial: SocketAddr::new,
};

/// Where to connect for `url`, or why not (`assertSafeUrl`).
async fn checked(world: &World, url: &str, options: &Options<'_>) -> Result<(Url, IpAddr), Refused> {
    let url = Url::parse(url).map_err(|_| ssrf("Invalid URL"))?;
    if !(url.scheme() == "https" || (options.allow_http && url.scheme() == "http")) {
        return Err(ssrf(format!("Disallowed protocol: {}:", url.scheme())));
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if let Some(allowed) = options.allowed_hosts
        && !allowed.iter().any(|allowed| {
            let allowed = allowed.to_ascii_lowercase();
            host == allowed || host.ends_with(&format!(".{allowed}"))
        })
    {
        return Err(ssrf("Host not in allowlist"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ssrf("Invalid URL"));
    }
    let address = match url.host() {
        Some(Host::Ipv4(ip)) if private_v4(ip) => return Err(ssrf("Disallowed IP address")),
        Some(Host::Ipv4(ip)) => IpAddr::V4(ip),
        // Node looks `[::1]` up as a name and finds nothing: no address written so is asked.
        Some(Host::Ipv6(_)) | None => return Err(ssrf("DNS resolution failed")),
        Some(Host::Domain(name)) => {
            let found = (world.resolve)(name).await.map_err(|_| ssrf("DNS resolution failed"))?;
            let first = *found.first().ok_or_else(|| ssrf("No DNS records"))?;
            if found.iter().any(|ip| is_private(*ip)) {
                return Err(ssrf("Resolves to a private address"));
            }
            first
        }
    };
    // `fetch` refuses these after the guard, so an inner address is refused as one first.
    if url.port().is_some_and(|port| BAD_PORTS.contains(&port)) {
        return Err(Refused::Failed("bad port".to_owned()));
    }
    Ok((url, address))
}

/// `assertPublicHttpsUrl`: for a URL that is kept, to be asked later.
pub async fn check_public_https(url: &str) -> Result<(), Refused> {
    checked(&REAL, url, &Options::default()).await.map(drop)
}

trait Line: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Line for T {}

/// An answer. Its body is read with `bytes`, or in pieces with `chunk`, before the time of its hop is up.
pub struct Fetched {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// The address that answered, after the redirects.
    pub url: Url,
    body: Incoming,
    until: Instant,
    /// Keeps the sending end, without which the connection closes.
    _sender: hyper::client::conn::http1::SendRequest<Full<Bytes>>,
}

impl Fetched {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    /// The next piece, as it came: compressed if `content-encoding` says so. None at the end.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Refused> {
        loop {
            let frame = tokio::time::timeout_at(self.until, self.body.frame()).await.map_err(|_| Refused::TooSlow)?;
            match frame {
                None => return Ok(None),
                Some(Err(error)) => return Err(Refused::Failed(error.to_string())),
                Some(Ok(frame)) => {
                    if let Ok(data) = frame.into_data() {
                        return Ok(Some(data));
                    }
                }
            }
        }
    }

    /// `readBytesCapped`: the whole body, unpacked. None when it is longer than `most`, which is never cut short.
    pub async fn bytes(mut self, most: usize) -> Result<Option<Bytes>, Refused> {
        let declared = self.header("content-length").and_then(|length| length.parse::<u64>().ok());
        if declared.is_some_and(|length| length > most as u64) {
            return Ok(None);
        }
        let mut whole = BytesMut::new();
        while let Some(data) = self.chunk().await? {
            if whole.len() + data.len() > most {
                return Ok(None);
            }
            whole.extend_from_slice(&data);
        }
        let encoding = self.header("content-encoding").unwrap_or_default().trim().to_ascii_lowercase();
        unpack(&encoding, whole.freeze(), most)
    }
}

fn unpack(encoding: &str, body: Bytes, most: usize) -> Result<Option<Bytes>, Refused> {
    let reader: Box<dyn Read + '_> = match encoding {
        "" | "identity" => return Ok(Some(body)),
        "gzip" | "x-gzip" => Box::new(flate2::read::MultiGzDecoder::new(&body[..])),
        "deflate" => Box::new(flate2::read::ZlibDecoder::new(&body[..])),
        "br" => Box::new(brotli::Decompressor::new(&body[..], 4096)),
        _ => return Err(Refused::Failed("an encoding we do not read".to_owned())),
    };
    let mut out = Vec::new();
    let read = reader.take(most as u64 + 1).read_to_end(&mut out);
    read.map_err(|error| Refused::Failed(error.to_string()))?;
    Ok((out.len() <= most).then(|| out.into()))
}

async fn one_hop(
    world: &World,
    url: &Url,
    address: IpAddr,
    method: &Method,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<(hyper::client::conn::http1::SendRequest<Full<Bytes>>, http::Response<Incoming>), Refused> {
    let failed = |error: &dyn std::fmt::Display| Refused::Failed(error.to_string());
    let port = url.port_or_known_default().ok_or_else(|| ssrf("Invalid URL"))?;
    let host = url.host_str().ok_or_else(|| ssrf("Invalid URL"))?;
    let tcp = TcpStream::connect((world.dial)(address, port)).await.map_err(|e| failed(&e))?;
    let line: Box<dyn Line> = if url.scheme() == "https" {
        let name = ServerName::try_from(host.to_owned()).map_err(|_| ssrf("Invalid URL"))?;
        let tls = TlsConnector::from(crate::outbound::TLS.clone()).connect(name, tcp).await;
        Box::new(tls.map_err(|e| failed(&e))?)
    } else {
        Box::new(tcp)
    };
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(line)).await.map_err(|e| failed(&e))?;
    tokio::spawn(connection);
    let target = &url[url::Position::BeforePath..url::Position::AfterQuery];
    let mut request =
        Request::builder().method(method).uri(target).body(Full::new(body.clone())).map_err(|e| failed(&e))?;
    let out = request.headers_mut();
    *out = headers.clone();
    let authority = url.port().map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
    out.insert(header::HOST, HeaderValue::from_str(&authority).map_err(|e| failed(&e))?);
    for (name, value) in [("accept", "*/*"), ("user-agent", "undici"), ("accept-encoding", "gzip, deflate, br")] {
        out.entry(name).or_insert(HeaderValue::from_static(value));
    }
    let response = sender.send_request(request).await.map_err(|e| failed(&e))?;
    Ok((sender, response))
}

async fn go(world: &World, url: &str, options: Options<'_>) -> Result<Fetched, Refused> {
    let mut current = url.to_owned();
    let mut headers = options.headers.clone();
    for _ in 0..=options.max_redirects {
        let (url, address) = tokio::time::timeout(options.timeout, checked(world, &current, &options))
            .await
            .map_err(|_| Refused::TooSlow)??;
        let until = Instant::now() + options.timeout;
        let hop = one_hop(world, &url, address, &options.method, &headers, &options.body);
        let (sender, response) = tokio::time::timeout_at(until, hop).await.map_err(|_| Refused::TooSlow)??;
        let (parts, body) = response.into_parts();
        if parts.status.is_redirection()
            && let Some(location) = parts.headers.get(header::LOCATION)
        {
            // A header is bytes; a location outside ASCII is read as UTF-8, as `fetch` does.
            let location = String::from_utf8_lossy(location.as_bytes()).into_owned();
            let next = url.join(&location).map_err(|_| ssrf("Invalid URL"))?;
            // Stricter than Node: what was meant for one site is not carried to another.
            if next.origin() != url.origin() {
                for name in [header::AUTHORIZATION, header::COOKIE, header::PROXY_AUTHORIZATION] {
                    headers.remove(name);
                }
            }
            current = next.into();
            continue;
        }
        return Ok(Fetched { status: parts.status, headers: parts.headers, url, body, until, _sender: sender });
    }
    Err(ssrf("Too many redirects"))
}

pub async fn fetch(url: &str, options: Options<'_>) -> Result<Fetched, Refused> {
    go(&REAL, url, options).await
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[test]
    fn the_addresses_nobody_may_reach() {
        let private = [
            "0.1.2.3",
            "10.0.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "100.64.0.1",
            "192.0.0.1",
            "192.0.2.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:7f00:1",
            "::127.0.0.1",
            "64:ff9b::a00:1",
            "64:ff9b:1::1",
            "2002:7f00:1::",
            "2001::1",
            "2001:db8::1",
            "100::1",
            "fc00::1",
            "fd12::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
        ];
        for ip in private {
            assert!(is_private(ip.parse().unwrap()), "{ip}");
        }
        for ip in
            ["1.1.1.1", "172.32.0.1", "100.128.0.1", "198.20.0.1", "2606:4700::1", "64:ff9b::101:101", "2002:101:101::"]
        {
            assert!(!is_private(ip.parse().unwrap()), "{ip}");
        }
    }

    #[tokio::test]
    async fn what_is_refused_before_anything_is_sent() {
        let options = Options { allow_http: true, ..Options::default() };
        for (url, why) in [
            ("ftp://example.com/", "Disallowed protocol: ftp:"),
            ("not a url", "Invalid URL"),
            ("http://127.0.0.1/", "Disallowed IP address"),
            ("http://2130706433/", "Disallowed IP address"),
            ("http://0x7f.1/", "Disallowed IP address"),
            ("http://[::1]/", "DNS resolution failed"),
            ("http://localhost/", "Resolves to a private address"),
            ("http://user:pass@1.1.1.1/", "Invalid URL"),
        ] {
            assert_eq!(checked(&REAL, url, &options).await.err(), Some(ssrf(why)), "{url}");
        }
        assert_eq!(
            checked(&REAL, "http://example.com/", &Options::default()).await.err(),
            Some(ssrf("Disallowed protocol: http:"))
        );
        let only = Options { allowed_hosts: Some(&["tenor.com"]), ..options };
        for url in ["https://eviltenor.com/", "https://tenor.com.evil.test/"] {
            assert_eq!(checked(&REAL, url, &only).await.err(), Some(ssrf("Host not in allowlist")), "{url}");
        }
        assert!(matches!(
            checked(&REAL, "http://1.1.1.1:25/", &Options { allow_http: true, ..Options::default() }).await,
            Err(Refused::Failed(_))
        ));
    }

    /// `good.test` is public and really this machine; `bad.test` has a public and a private address.
    const FAKE: World = World {
        resolve: |host| {
            let found: Vec<IpAddr> = match host {
                "good.test" => vec![[93, 184, 0, 1].into()],
                "bad.test" => vec![[93, 184, 0, 1].into(), [10, 0, 0, 1].into()],
                _ => Vec::new(),
            };
            Box::pin(async { Ok(found) })
        },
        dial: |_, port| SocketAddr::new([127, 0, 0, 1].into(), port),
    };

    async fn answers(reply: fn(&str) -> String) -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut asked = [0; 2048];
                let n = stream.read(&mut asked).await.unwrap_or(0);
                let path = String::from_utf8_lossy(&asked[..n]).split(' ').nth(1).unwrap_or("/").to_owned();
                let _ = stream.write_all(reply(&path).as_bytes()).await;
            }
        });
        port
    }

    #[tokio::test]
    async fn every_redirect_is_checked() {
        let port = answers(|path| {
            let to = match path {
                "/in" => "http://127.0.0.1/",
                "/name" => "http://bad.test/",
                "/round" => "/round",
                "/on" => "/end",
                _ => return "HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\nhello".to_owned(),
            };
            format!("HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
        })
        .await;
        let ask = |path: &str| {
            let url = format!("http://good.test:{port}{path}");
            async move { go(&FAKE, &url, Options { allow_http: true, ..Options::default() }).await }
        };
        assert_eq!(ask("/on").await.unwrap().bytes(10).await.unwrap().unwrap(), "hello");
        assert_eq!(ask("/x").await.unwrap().bytes(4).await.unwrap(), None);
        assert_eq!(ask("/in").await.err(), Some(ssrf("Disallowed IP address")));
        assert_eq!(ask("/name").await.err(), Some(ssrf("Resolves to a private address")));
        assert_eq!(ask("/round").await.err(), Some(ssrf("Too many redirects")));
    }
}
