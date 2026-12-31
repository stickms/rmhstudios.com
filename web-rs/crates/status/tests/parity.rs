//! The same state and the same requests, answered by go-services and by this crate, byte for byte. The Go side writes
//! its answers with its own handlers (`tests/go/dump.sh` runs both); without `STATUS_PARITY_DIR` this is skipped.

use std::collections::BTreeMap;
use std::io::Read;
use std::sync::Arc;

use regex::Regex;
use serde::Deserialize;
use site_status::model::{Bucket, Counters, ProbeDetail, Sample, ServiceStatus, Target, nz};
use site_status::prober::Tuning;
use site_status::store::Store;
use site_status::web::{Req, handle};
use site_status::{Config, Service};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DTarget {
    name: String,
    description: String,
    group: String,
    #[serde(rename = "URL")]
    url: String,
    degraded_after_ms: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DHist {
    last: ServiceStatus,
    #[serde(deserialize_with = "nz")]
    buckets: Vec<Bucket>,
    #[serde(deserialize_with = "nz")]
    daily: Vec<Bucket>,
    #[serde(deserialize_with = "nz")]
    recent: Vec<Sample>,
    detail: ProbeDetail,
    ctr: Counters,
}

#[derive(Deserialize)]
struct DReq {
    method: String,
    url: String,
    #[serde(deserialize_with = "nz")]
    headers: BTreeMap<String, String>,
    body: String,
}

#[derive(Deserialize)]
struct DRes {
    status: u16,
    headers: BTreeMap<String, Vec<String>>,
    #[serde(deserialize_with = "nz")]
    body: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Dump {
    now: i64,
    token: String,
    #[serde(rename = "PageURL")]
    page_url: String,
    #[serde(deserialize_with = "nz")]
    targets: Vec<DTarget>,
    #[serde(deserialize_with = "nz")]
    hist: Vec<DHist>,
    store: serde_json::Value,
    #[serde(deserialize_with = "nz")]
    r#static: Vec<String>,
    cycles: i64,
    requests: Vec<DReq>,
    responses: Vec<DRes>,
}

fn base64(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut held, mut bits) = (0u32, 0);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = held << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

/// What may differ: the process's own figures and the ids of records made during the run.
fn normal(body: &[u8], known: &str) -> String {
    let mut text = String::from_utf8_lossy(body).into_owned();
    for (pattern, with) in [
        (r#""goroutines": \d+"#, r#""goroutines": N"#),
        (r#""heapMB": [\d.e+-]+"#, r#""heapMB": N"#),
        (r#""goVersion": "[^"]*""#, r#""goVersion": V"#),
        (r"<dt>Heap, goroutines</dt><dd>[^<]*</dd>", "<dt>Heap, goroutines</dt><dd></dd>"),
        (r"<dt>Runtime</dt><dd>[^<]*</dd>", "<dt>Runtime</dt><dd></dd>"),
    ] {
        text = Regex::new(pattern).unwrap().replace_all(&text, with).into_owned();
    }
    let id = Regex::new(r"[0-9a-f]{16}").unwrap();
    let text = id
        .replace_all(&text, |c: &regex::Captures| if known.contains(&c[0]) { c[0].to_string() } else { "NEWID".into() })
        .into_owned();
    Regex::new(r"NEWID|(>)[0-9a-f]{8}( ·)").unwrap().replace_all(&text, "${1}NEWID${2}").into_owned()
}

fn first_difference(a: &str, b: &str) -> String {
    let at = a.bytes().zip(b.bytes()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
    let show = |s: &str| {
        let from = s.floor_char_boundary(at.saturating_sub(120));
        let to = s.floor_char_boundary((at + 160).min(s.len()));
        let mid = s.floor_char_boundary(at.min(s.len()));
        format!("{}⟦{}", &s[s.floor_char_boundary(from.max(mid.saturating_sub(60)))..mid], &s[mid..to.max(mid)])
    };
    format!("at byte {at} (lengths {} and {})\n   go:   {}\n   rust: {}", a.len(), b.len(), show(a), show(b))
}

fn run(name: &str, path: &std::path::Path) -> (usize, Vec<String>) {
    let dump: Dump = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    site_status::hold_clock(dump.now);
    let targets: Vec<Target> = dump
        .targets
        .iter()
        .map(|t| Target {
            name: t.name.clone(),
            description: t.description.clone(),
            group: t.group.clone(),
            url: t.url.clone(),
            degraded_after: t.degraded_after_ms,
            ..Default::default()
        })
        .collect();
    let mut service = Service::new(Config {
        targets: targets.clone(),
        tuning: Tuning::default(),
        page_url: dump.page_url.clone(),
        admin_token: dump.token.clone(),
        ..Default::default()
    });
    let known = serde_json::to_string(&dump.store).unwrap();
    let file = std::env::temp_dir().join(format!("status-parity-{name}-{}.json", std::process::id()));
    std::fs::write(&file, &known).unwrap();
    service.store = Arc::new(Store::new(&targets, Some(file.clone()), None));
    if let [message, level, link] = dump.r#static.as_slice() {
        service.store.set_static_announcement(message, level, link);
    }
    {
        let mut state = service.prober.write();
        state.cycles = dump.cycles;
        for (h, d) in state.hist.iter_mut().zip(dump.hist) {
            (h.last, h.buckets, h.daily, h.recent, h.detail, h.ctr) =
                (d.last, d.buckets, d.daily, d.recent, d.detail, d.ctr);
        }
    }
    let mut failures = Vec::new();
    let total = dump.requests.len();
    for (r, want) in dump.requests.into_iter().zip(dump.responses) {
        let (path, query) = r.url.split_once('?').unwrap_or((&r.url, ""));
        let mut headers = http::HeaderMap::new();
        for (k, v) in &r.headers {
            headers.insert(http::HeaderName::from_bytes(k.to_lowercase().as_bytes()).unwrap(), v.parse().unwrap());
        }
        let mut body = r.body.clone().into_bytes();
        let cut = body.len() > 64 << 10;
        body.truncate(64 << 10);
        let req =
            Req { method: r.method.clone(), path: path.into(), query: query.into(), headers, body, body_cut: cut };
        let got = handle(&service, &req);
        let mut got_body = got.body.to_vec();
        if got.header("content-encoding") == "gzip" {
            got_body.clear();
            flate2::read::GzDecoder::new(&got.body[..]).read_to_end(&mut got_body).unwrap();
        }
        let mut wrong = Vec::new();
        if got.status != want.status {
            wrong.push(format!("status go {} rust {}", want.status, got.status));
        }
        let mut theirs: BTreeMap<String, Vec<String>> =
            want.headers.iter().map(|(k, v)| (k.to_lowercase(), v.clone())).collect();
        let mut ours: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, v) in &got.headers {
            ours.entry(k.as_str().into()).or_default().push(String::from_utf8_lossy(v.as_bytes()).into_owned());
        }
        theirs.remove("date");
        if theirs != ours {
            wrong.push(format!("headers\n   go:   {theirs:?}\n   rust: {ours:?}"));
        }
        let (a, b) = (normal(&base64(&want.body), &known), normal(&got_body, &known));
        if a != b && r.method != "HEAD" {
            wrong.push(format!("body {}", first_difference(&a, &b)));
        }
        if !wrong.is_empty() {
            let sent: String = r.body.chars().take(80).collect();
            failures.push(format!("[{name}] {} {} {sent}\n  {}", r.method, r.url, wrong.join("\n  ")));
        }
    }
    let _ = std::fs::remove_file(file);
    site_status::hold_clock(0);
    (total, failures)
}

#[test]
fn answers_as_go_does() {
    let Ok(dir) = std::env::var("STATUS_PARITY_DIR") else { return };
    let mut total = 0;
    let mut failures = Vec::new();
    for name in ["rich", "fresh", "empty", "rough"] {
        let (n, f) = run(name, &std::path::Path::new(&dir).join(format!("{name}.json")));
        total += n;
        failures.extend(f);
    }
    eprintln!("compared {total} requests, {} differ", failures.len());
    for f in failures.iter().take(14) {
        eprintln!("{f}");
    }
    assert!(failures.is_empty());
}
