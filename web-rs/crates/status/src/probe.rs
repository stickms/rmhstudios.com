//! One check of one target (probe.go): an HTTP GET with its phase timings, or a probe of the caller's.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Version};
use http_body_util::BodyExt;
use site_svc::client::{Client, Exchange, Gunzip, Kind, Trace};
use site_svc::gotime;
use x509_parser::prelude::{FromDer, X509Certificate};

use crate::model::{Phases, ProbeDetail, ServiceStatus, Status, Target, TlsInfo, cat};

const MAX_BODY: usize = 4 << 20;
const STEP: usize = 64 << 10;
const MAX_DRAIN: usize = 1 << 20;
const DRAIN_TIME: Duration = Duration::from_millis(250);

/// The phase a timed-out request was still in, and whether it was never sent.
fn stalled_in(t: &Trace) -> (&'static str, bool) {
    if t.dns_start.is_some() && t.dns_done.is_none() {
        (" (stalled in DNS lookup)", true)
    } else if t.connect_start.is_some() && t.connect_done.is_none() {
        (" (stalled connecting)", true)
    } else if t.tls_start.is_some() && t.tls_done.is_none() {
        (" (stalled in TLS handshake)", true)
    } else if t.first_byte.is_none() && (t.connect_done.is_some() || t.dns_done.is_some()) {
        (" (connected; no response from the server)", false)
    } else {
        ("", false)
    }
}

fn span(a: Option<Instant>, b: Option<Instant>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => b.saturating_duration_since(a).as_micros() as f64 / 1000.0,
        _ => -1.0,
    }
}

fn new_status(t: &Target, now: i64) -> ServiceStatus {
    ServiceStatus {
        name: t.name.clone(),
        description: t.description.clone(),
        group: t.group.clone(),
        status: Status::Unknown,
        checked_at: gotime::iso(now),
        ..Default::default()
    }
}

fn certificate_info(der: &[u8], version: &str) -> Option<TlsInfo> {
    let (_, cert) = X509Certificate::from_der(der).ok()?;
    let common = |name: &x509_parser::x509::X509Name| {
        name.iter_common_name().last().and_then(|a| a.as_str().ok()).unwrap_or("").to_string()
    };
    let mut issuer = common(cert.issuer());
    if issuer.is_empty() {
        issuer = cert.issuer().iter_organization().next().and_then(|a| a.as_str().ok()).unwrap_or("").to_string();
    }
    Some(TlsInfo {
        not_after: cert.validity().not_after.timestamp() * 1000,
        issuer,
        subject: common(cert.subject()),
        version: version.to_string(),
    })
}

/// Reads until the marker is there, the body ends or the cap is met. The second value is true when the body ended.
async fn read_until_match(t: &Target, exchange: &mut Exchange, deadline: tokio::time::Instant) -> (Vec<u8>, bool) {
    let mut body = Vec::new();
    let mut gunzip = exchange.gzip.then(Gunzip::default);
    let mut checked = 0;
    loop {
        let frame = match tokio::time::timeout_at(deadline, exchange.response.body_mut().frame()).await {
            Ok(Some(Ok(frame))) => frame,
            Ok(None) => return (body, true),
            _ => return (body, false),
        };
        let Ok(data) = frame.into_data() else { continue };
        match &mut gunzip {
            Some(g) => {
                if !g.push(&data, &mut body) {
                    return (body, false);
                }
            }
            None => body.extend_from_slice(&data),
        }
        while body.len() - checked >= STEP {
            checked += STEP;
            if t.matches_body(&body[..checked]) || checked >= MAX_BODY {
                body.truncate(checked);
                return (body, false);
            }
        }
    }
}

/// A GET of the target, judged as go-services judges it. `timeout` is in milliseconds.
pub async fn probe(client: &Client, t: &Target, timeout: i64) -> (ServiceStatus, ProbeDetail) {
    let now = gotime::unix_ms();
    let mut ss = new_status(t, now);
    let mut pd = ProbeDetail { kind: "http".into(), at: now, ..Default::default() };

    let mut headers = HeaderMap::new();
    headers.insert("user-agent", HeaderValue::from_static("rmh-status-probe/1.0"));
    headers.insert("cache-control", HeaderValue::from_static("no-cache"));

    let mut trace = Trace::default();
    let start = Instant::now();
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout.max(0) as u64);
    let sent = tokio::time::timeout_at(
        deadline,
        client.send(Method::GET, &t.url, &headers, Bytes::new(), t.fresh_conn, &mut trace),
    )
    .await;
    let latency = start.elapsed().as_millis() as i64;

    let mut phases = Phases {
        dns: span(trace.dns_start, trace.dns_done),
        connect: span(trace.connect_start, trace.connect_done),
        tls: span(trace.tls_start, trace.tls_done),
        ttfb: span(Some(start), trace.first_byte),
        total: 0.0,
        reused: trace.reused,
        family: trace.family.to_string(),
        attempts: trace.attempts,
        addrs: trace.addrs,
    };

    let mut exchange = match sent {
        Ok(Ok(exchange)) => exchange,
        failed => {
            ss.status = Status::Down;
            let failure = failed.ok().and_then(Result::err);
            let timed_out = failure.as_ref().is_none_or(|f| f.kind == Kind::Timeout);
            pd.category = match failure.as_ref().map(|f| &f.kind) {
                None | Some(Kind::Timeout) => cat::TIMEOUT,
                Some(Kind::Dns) => cat::DNS,
                Some(Kind::Refused) => cat::REFUSED,
                Some(Kind::Reset) => cat::RESET,
                Some(Kind::Tls) => cat::TLS,
                Some(Kind::Network) => cat::NETWORK,
            }
            .into();
            if timed_out {
                let (stall, never_sent) = stalled_in(&trace);
                ss.detail = format!("timeout after {timeout}ms{stall}");
                if never_sent {
                    pd.category = cat::STALL.into();
                }
            } else if let Some(f) = failure {
                ss.detail = format!("Get {}: {}", crate::gofmt::quote(&t.url), f.message);
            }
            phases.total = latency as f64;
            pd.phases = Some(phases);
            return (ss, pd);
        }
    };

    let status = exchange.response.status().as_u16();
    let header =
        |name: &str| exchange.response.headers().get(name).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
    let content_type = header("content-type").unwrap_or_default();
    let length: Option<i64> = header("content-length").and_then(|v| v.parse().ok());
    let proto = match exchange.response.version() {
        Version::HTTP_2 => "HTTP/2.0",
        Version::HTTP_10 => "HTTP/1.0",
        _ => "HTTP/1.1",
    };

    let (body, whole) =
        if t.expects() { read_until_match(t, &mut exchange, deadline).await } else { (Vec::new(), false) };
    phases.total = start.elapsed().as_micros() as f64 / 1000.0;
    pd.phases = Some(phases);
    let drained = tokio::time::timeout(DRAIN_TIME, site_svc::client::drain(exchange.response.body_mut(), MAX_DRAIN))
        .await
        .is_ok_and(|w| w);
    let peer = exchange.conn.peer.clone();
    if drained && !t.fresh_conn {
        client.release(exchange.conn);
    }
    pd.total_ms = Some(latency);
    pd.code = i64::from(status);
    pd.proto = proto.into();
    pd.content_type = content_type;
    pd.bytes = match length {
        Some(n) => n,
        None if whole => body.len() as i64,
        None => 0,
    };
    pd.tls = peer.and_then(|p| certificate_info(&p.certificate, p.version));

    ss.detail = format!("HTTP {status}");
    if (200..400).contains(&status) {
        ss.status = Status::Up;
        ss.latency_ms = Some(latency);
        if t.expects() && !t.matches_body(&body) {
            ss.status = Status::Degraded;
            ss.detail = format!("HTTP {status}, unexpected content");
            pd.category = cat::CONTENT.into();
        } else if t.degraded_after > 0 && latency > t.degraded_after {
            ss.status = Status::Degraded;
            ss.detail = format!("HTTP {status}, slow ({latency}ms)");
            pd.category = cat::SLOW.into();
        }
    } else {
        ss.status = Status::Degraded;
        pd.category = if status >= 500 { cat::HTTP5XX } else { cat::HTTP4XX }.into();
    }
    (ss, pd)
}

/// A target with a probe of its own (the database).
pub async fn custom(t: &Target) -> (ServiceStatus, ProbeDetail) {
    let mut ss = new_status(t, gotime::unix_ms());
    let Some(run) = t.probe.as_ref().map(Arc::clone) else { return (ss, ProbeDetail::default()) };
    let r = run().await;
    ss.status = r.status;
    ss.detail = r.detail;
    ss.latency_ms = r.latency_ms;
    let mut pd =
        ProbeDetail { kind: "custom".into(), at: gotime::unix_ms(), total_ms: r.latency_ms, ..Default::default() };
    match r.status {
        Status::Down => {
            pd.category = cat::PROBE.into();
            if ss.detail.to_lowercase().contains("timeout") || ss.detail.contains("deadline") {
                pd.category = cat::TIMEOUT.into();
            }
        }
        Status::Degraded => pd.category = cat::SLOW.into(),
        Status::Unknown => pd.category = cat::NOT_READY.into(),
        _ => {}
    }
    (ss, pd)
}
