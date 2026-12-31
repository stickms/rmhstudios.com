//! What an address asks of TLS, read as Node's hub reads it (`pg-connection-string` 2 for Postgres, `ioredis` for
//! Redis), and the connections that do it. The chain and the host name are always verified. What could not be read
//! or verified the way Node does is refused.

use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use redis::{ConnectionAddr, IntoConnectionInfo};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect};
use tokio_rustls::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use tokio_rustls::rustls::client::{Resumption, WebPkiServerVerifier};
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{self, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme, crypto::ring};
use tokio_rustls::{TlsConnector, client::TlsStream};

#[derive(Debug, PartialEq)]
pub enum Mode {
    Off,
    /// Chain and host name, against this file alone, or the public roots and `NODE_EXTRA_CA_CERTS`.
    Verify(Option<String>),
}

/// What `DATABASE_URL` and `PGSSLMODE` ask, and the address with only what `tokio-postgres` is to read.
pub fn database(url: &str, pgsslmode: Option<&str>) -> Result<(Mode, String), String> {
    let (base, query) = match url.split_once('?') {
        None => (url, String::new()),
        Some((base, _)) => {
            // Read by the parser Node's is (WHATWG), with its stand-in for an empty host.
            let parsed = url::Url::parse(url)
                .or_else(|_| url::Url::parse(&url.replacen("@/", "@dummy/", 1)))
                .map_err(|_| "is not an address")?;
            (base, parsed.query().unwrap_or_default().to_owned())
        }
    };
    let (mut sslmode, mut ssl, mut root) = (None, None, None);
    let (mut kept, mut moved) = (Vec::new(), false);
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let Some((name, value)) = url::form_urlencoded::parse(pair.as_bytes()).next() else { continue };
        match &*name {
            "sslmode" => sslmode = Some(value.into_owned()),
            "ssl" => ssl = Some(value.into_owned()),
            "sslrootcert" if !value.is_empty() => root = Some(value.into_owned()),
            "sslrootcert" | "sslcert" | "sslkey" | "sslnegotiation" | "uselibpqcompat" => {
                return Err(format!("sets {name}, which Rust does not follow"));
            }
            "host" | "port" => moved = true,
            "options" | "application_name" => kept.push(pair),
            _ => {}
        }
    }
    let ssl = match ssl.as_deref() {
        None => None,
        Some("true" | "1") => Some(true),
        Some("0") => Some(false),
        // `ssl=false` is a string to `pg`, and so switches TLS on.
        Some(_) => return Err("sets ssl to something other than true, 1 or 0".to_owned()),
    };
    let verify = match sslmode.as_deref() {
        Some("disable") => false,
        Some("prefer" | "require" | "verify-ca" | "verify-full") => true,
        Some(other) => return Err(format!("asks for sslmode={other}, which Rust does not do")),
        None if root.is_some() => true,
        None => match (ssl, pgsslmode) {
            (Some(ssl), _) => ssl,
            (None, Some("prefer" | "require" | "verify-ca" | "verify-full")) => true,
            (None, Some("no-verify")) => return Err("has PGSSLMODE=no-verify, which Rust does not do".to_owned()),
            (None, _) => false,
        },
    };
    if verify && moved {
        return Err("asks for TLS and names its host or port in the query".to_owned());
    }
    let kept = if kept.is_empty() { base.to_owned() } else { format!("{base}?{}", kept.join("&")) };
    Ok((if verify { Mode::Verify(root) } else { Mode::Off }, kept))
}

/// `ioredis` speaks TLS for an address that starts `rediss://`, or with a `tls` in its query.
pub fn redis(url: &str) -> Result<Mode, String> {
    let lower = url.to_ascii_lowercase();
    let query = url.split_once('?').map_or("", |(_, query)| query);
    if url.starts_with("rediss://") {
        if url.contains(['?', '#']) {
            return Err("asks for TLS with a query or fragment, which Rust does not follow".to_owned());
        }
        Ok(Mode::Verify(None))
    } else if lower.starts_with("rediss:") || url::form_urlencoded::parse(query.as_bytes()).any(|(n, _)| n == "tls") {
        Err("asks for TLS in a way Rust does not follow: write rediss://".to_owned())
    } else {
        Ok(Mode::Off)
    }
}

/// One DER value: its tag, what is in it, and what follows.
fn der(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = bytes.split_first()?;
    let (&first, mut rest) = rest.split_first()?;
    let mut length = usize::from(first);
    if first >= 0x80 {
        let (digits, after) = rest.split_at_checked(usize::from(first & 0x7f)).filter(|(d, _)| d.len() <= 4)?;
        length = digits.iter().fold(0, |n, &d| n << 8 | usize::from(d));
        rest = after;
    }
    let (inside, rest) = rest.split_at_checked(length)?;
    Some((tag, inside, rest))
}

/// Seconds since 1970 of a `UTCTime` or `GeneralizedTime` in UTC.
fn time(tag: u8, text: &[u8]) -> Option<i64> {
    let digits = std::str::from_utf8(text).ok()?.strip_suffix('Z')?;
    let full = match (tag, digits.len()) {
        (0x17, 12) => format!("{}{digits}", if digits < "50" { "20" } else { "19" }),
        (0x18, 14) => digits.to_owned(),
        _ => return None,
    };
    let part = |from: usize, to: usize| full.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    let year = if month <= 2 { year - 1 } else { year };
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = year * 365 + year / 4 - year / 100 + year / 400 + of_year - 719_468;
    Some(days * 86_400 + part(8, 10)? * 3600 + part(10, 12)? * 60 + part(12, 14)?)
}

/// From when to when a certificate of a CA file holds, if it is a plain root. `rustls` takes a trust anchor's name
/// and key and little else, where OpenSSL (Node) also holds it to its dates, its issuer and its limits, so a
/// certificate that leans on any of those is refused.
fn plain_root(cert: &[u8]) -> Option<(i64, i64)> {
    let (_, certificate, _) = der(cert)?;
    let (_, mut tbs, _) = der(certificate)?;
    let mut next = || {
        let (tag, inside, rest) = der(tbs)?;
        tbs = rest;
        Some((tag, inside))
    };
    let version = next()?;
    let _serial = if version.0 == 0xa0 { next()? } else { return None };
    let _algorithm = next()?;
    let issuer = next()?.1;
    let (from, rest) = {
        let (tag, inside, rest) = der(next()?.1)?;
        (time(tag, inside)?, rest)
    };
    let until = der(rest).and_then(|(tag, inside, _)| time(tag, inside))?;
    if next()?.1 != issuer {
        return None;
    }
    let _key = next()?;
    let mut is_ca = false;
    while let Some((tag, inside)) = next() {
        if tag != 0xa3 {
            continue;
        }
        let mut list = der(inside)?.1;
        while !list.is_empty() {
            let (_, extension, rest) = der(list)?;
            list = rest;
            let (_, oid, mut value) = der(extension)?;
            if value.first() == Some(&0x01) {
                value = der(value)?.2;
            }
            let value = der(value)?.1;
            match oid {
                // basicConstraints: a CA, with no path length.
                [0x55, 0x1d, 0x13] => is_ca = der(value)?.1 == [0x01, 0x01, 0xff],
                // keyUsage, if said, lets it sign certificates.
                [0x55, 0x1d, 0x0f] if der(value)?.1.get(1).is_none_or(|bits| bits & 0x04 == 0) => return None,
                // extendedKeyUsage.
                [0x55, 0x1d, 0x25] => return None,
                _ => {}
            }
        }
    }
    is_ca.then_some((from, until))
}

/// The usual check, and only while every certificate of the CA file is in date.
#[derive(Debug)]
struct Dated {
    usual: Arc<WebPkiServerVerifier>,
    from: i64,
    until: i64,
}

impl ServerCertVerifier for Dated {
    fn verify_server_cert(
        &self,
        end: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if !(self.from..=self.until).contains(&i64::try_from(now.as_secs()).unwrap_or(i64::MAX)) {
            return Err(rustls::Error::General("a certificate of the CA file is out of date".to_owned()));
        }
        self.usual.verify_server_cert(end, intermediates, name, ocsp, now)
    }
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.usual.verify_tls12_signature(message, cert, signed)
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.usual.verify_tls13_signature(message, cert, signed)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.usual.supported_verify_schemes()
    }
}

/// `file` is `sslrootcert`, which stands alone. `extra` is `NODE_EXTRA_CA_CERTS`, which adds to the public roots.
// The provider with post-quantum exchange needs a C toolchain the image does not have.
#[allow(deprecated)]
pub fn connector(file: Option<&str>, extra: Option<&str>) -> Result<TlsConnector, String> {
    let mut roots = RootCertStore::empty();
    if file.is_none() {
        roots.roots = webpki_roots::TLS_SERVER_ROOTS.to_vec();
    }
    let (mut from, mut until) = (i64::MIN, i64::MAX);
    if let Some(path) = file.or(extra) {
        let unread = || format!("names a CA file that cannot be read: {path}");
        let mut count = 0;
        for cert in CertificateDer::pem_file_iter(path).map_err(|_| unread())? {
            let cert = cert.map_err(|_| unread())?;
            let dates = plain_root(&cert)
                .ok_or_else(|| format!("names a CA file with more than plain, self-signed CA certificates: {path}"))?;
            (from, until) = (from.max(dates.0), until.min(dates.1));
            roots.add(cert).map_err(|_| unread())?;
            count += 1;
        }
        if count == 0 {
            return Err(unread());
        }
    }
    let provider = Arc::new(ring::default_provider());
    let usual = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .map_err(|e| e.to_string())?;
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Dated { usual, from, until }))
        .with_no_client_auth();
    config.resumption = Resumption::disabled();
    Ok(TlsConnector::from(Arc::new(config)))
}

/// The environment's `NODE_EXTRA_CA_CERTS`.
pub fn extra_roots() -> Option<String> {
    std::env::var("NODE_EXTRA_CA_CERTS").ok().filter(|path| !path.is_empty())
}

/// Where the Redis subscription goes.
pub enum Bus {
    Plain(redis::Client),
    Tls { info: redis::ConnectionInfo, tls: TlsConnector, name: ServerName<'static>, host: String, port: u16 },
}

impl Bus {
    pub fn open(url: &str, extra: Option<&str>) -> Result<Bus, String> {
        let bad = |_| "is not an address".to_owned();
        if redis(url)? == Mode::Off {
            return Ok(Bus::Plain(redis::Client::open(url).map_err(bad)?));
        }
        let info = url.replacen("rediss:", "redis:", 1).into_connection_info().map_err(bad)?;
        let ConnectionAddr::Tcp(host, port) = info.addr().clone() else { return Err("is not an address".to_owned()) };
        let name = ServerName::try_from(host.clone()).map_err(|_| "is not an address")?;
        Ok(Bus::Tls { info, tls: connector(None, extra)?, name, host, port })
    }

    pub async fn pubsub(&self) -> redis::RedisResult<redis::aio::PubSub> {
        match self {
            Bus::Plain(client) => client.get_async_pubsub().await,
            Bus::Tls { info, tls, name, host, port } => {
                let socket = TcpStream::connect((host.as_str(), *port)).await?;
                let stream = tls.connect(name.clone(), socket).await?;
                redis::aio::PubSub::new(info.redis_settings(), stream).await
            }
        }
    }
}

/// The connector as `tokio-postgres` takes it. No channel binding, as `pg` uses none.
#[derive(Clone)]
pub struct Postgres(pub TlsConnector);

pub struct Handshake(TlsConnector, ServerName<'static>);

pub struct Secured<S>(TlsStream<S>);

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> MakeTlsConnect<S> for Postgres {
    type Stream = Secured<S>;
    type TlsConnect = Handshake;
    type Error = rustls::pki_types::InvalidDnsNameError;

    fn make_tls_connect(&mut self, host: &str) -> Result<Handshake, Self::Error> {
        Ok(Handshake(self.0.clone(), ServerName::try_from(host.to_owned())?))
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> TlsConnect<S> for Handshake {
    type Stream = Secured<S>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Secured<S>>> + Send>>;

    fn connect(self, stream: S) -> Self::Future {
        Box::pin(async move { self.0.connect(self.1, stream).await.map(Secured) })
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> tokio_postgres::tls::TlsStream for Secured<S> {
    fn channel_binding(&self) -> ChannelBinding {
        ChannelBinding::none()
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for Secured<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(cx, buf)
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for Secured<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db(query: &str, env: Option<&str>) -> Option<Mode> {
        database(&format!("postgres://u:p@db:5432/site{query}"), env).ok().map(|(mode, _)| mode)
    }

    #[test]
    fn database_addresses() {
        let (public, off) = (Some(Mode::Verify(None)), Some(Mode::Off));
        let file = Some(Mode::Verify(Some("/ca.pem".to_owned())));
        for mode in ["prefer", "require", "verify-ca", "verify-full"] {
            assert_eq!(db(&format!("?sslmode={mode}"), None), public, "{mode}");
            assert_eq!(db(&format!("?sslmode={mode}&sslrootcert=%2Fca.pem"), None), file, "{mode}");
            assert_eq!(db("", Some(mode)), public, "PGSSLMODE={mode}");
        }
        assert_eq!(db("?sslrootcert=/ca.pem", None), file);
        assert_eq!(db("?ssl=true", None), public);
        assert_eq!(db("?ssl=1", Some("disable")), public);
        assert_eq!(db("?sslmode=disable&ssl=1", Some("require")), off);
        assert_eq!(db("?ssl=0", Some("require")), off);
        assert_eq!(db("", None), off);
        assert_eq!(db("?sslmode=disable&sslmode=require", None), public);
        assert_eq!(db("?%73slmode=require", None), public);
        for query in [
            "?sslmode=no-verify",
            "?sslmode=allow",
            "?sslmode=",
            "?ssl=false",
            "?ssl=no-verify",
            "?sslmode=require&sslcert=/c",
            "?sslmode=require&sslkey=/k",
            "?sslrootcert=",
            "?sslmode=require&uselibpqcompat=true",
            "?sslnegotiation=direct",
            "?sslmode=require&host=elsewhere",
        ] {
            assert_eq!(db(query, None), None, "{query}");
        }
        assert_eq!(db("", Some("no-verify")), None);
        let kept = database("postgres://u:p@db/site?sslmode=require&application_name=tube", None).unwrap().1;
        assert_eq!(kept, "postgres://u:p@db/site?application_name=tube");
    }

    #[test]
    fn redis_addresses() {
        assert_eq!(redis("redis://cache:6379/1"), Ok(Mode::Off));
        assert_eq!(redis("rediss://:secret@cache:6380"), Ok(Mode::Verify(None)));
        for url in
            ["REDISS://cache", "rediss:cache", "redis://cache?tls=1", "rediss://cache?x=1", "rediss://c#insecure"]
        {
            assert!(redis(url).is_err(), "{url}");
        }
    }

    /// `TUBE_TLS_DB` and `TUBE_TLS_REDIS` are servers with TLS; `TUBE_TLS_OTHER_CA` is a root that signed neither.
    #[tokio::test]
    #[ignore = "needs a Postgres and a Redis that speak TLS"]
    async fn real_servers() {
        let var = |name: &str| std::env::var(name).unwrap();
        let (url, bus, ca, other) =
            (var("TUBE_TLS_DB"), var("TUBE_TLS_REDIS"), var("TUBE_TLS_CA"), var("TUBE_TLS_OTHER_CA"));
        let open = |ca: &str| crate::db::Db::open(&format!("{url}?sslmode=verify-full&sslrootcert={ca}"), 1).unwrap();
        let sql = "select 1 from pg_stat_ssl where pid = pg_backend_pid() and ssl";
        assert_eq!(open(&ca).query(sql, &[]).await.unwrap().len(), 1);
        assert!(open(&other).query(sql, &[]).await.is_err());
        // The certificate names 127.0.0.1 alone.
        let named = url.replace("127.0.0.1", "localhost");
        let named = format!("{named}?sslmode=verify-full&sslrootcert={ca}");
        assert!(crate::db::Db::open(&named, 1).unwrap().query(sql, &[]).await.is_err());
        Bus::open(&bus, Some(&ca)).unwrap().pubsub().await.unwrap().subscribe("t").await.unwrap();
        assert!(Bus::open(&bus, Some(&other)).unwrap().pubsub().await.is_err());
        assert!(Bus::open(&bus, None).unwrap().pubsub().await.is_err());
    }
}
