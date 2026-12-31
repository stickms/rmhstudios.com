//! go-services' behaviour tests (features, probe, workers, on-call, diagnostics, persistence, cache and the probe
//! list), in Rust. The pages' bytes are held to Go's by `parity.rs`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use site_status::diag::{DiagInput, DiagService, Diagnoser, attachment_name, diag_text, render, target_label};
use site_status::model::{Bucket, CustomProbe, Phases, ProbeResult, Sample, Status, Target, cat};
use site_status::notify::*;
use site_status::oncall::{Alert, Oncall, sign};
use site_status::prober::{Prober, Tuning, floor_to};
use site_status::store::*;
use site_status::view::{bar_severity, exact_latency, hist_quantile, slugify};
use site_status::web::{Cache, Req, handle};
use site_status::{Config, Service, config};

const HOUR: i64 = 3_600_000;

fn now() -> i64 {
    site_svc::gotime::unix_ms()
}

/// A probe whose verdict the test holds.
fn flaky(state: &Arc<Mutex<Status>>) -> CustomProbe {
    let state = state.clone();
    Arc::new(move || {
        let st = *state.lock().unwrap();
        Box::pin(async move {
            let up = st == Status::Up;
            ProbeResult { status: st, latency_ms: up.then_some(5), detail: if up { "ok" } else { "boom" }.into() }
        })
    })
}

fn flaky_service(cfg: Config) -> (Service, Arc<Mutex<Status>>) {
    let state = Arc::new(Mutex::new(Status::Up));
    let target = Target { name: "api".into(), group: "Core".into(), probe: Some(flaky(&state)), ..Default::default() };
    (Service::new(Config { targets: vec![target], ..cfg }), state)
}

async fn run(s: &Service, state: &Arc<Mutex<Status>>, st: Status) {
    *state.lock().unwrap() = st;
    s.prober.probe_once().await;
}

/// A server that answers every request with `response`, closing after each.
async fn answering(response: Vec<u8>) -> (String, Arc<AtomicUsize>, Arc<Mutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (count, seen) = (Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(Vec::new())));
    let (c, s) = (count.clone(), seen.clone());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (response, c, s) = (response.clone(), c.clone(), s.clone());
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    request.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&request).to_string();
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        if n == 0 {
                            return;
                        }
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())
                        })
                        .unwrap_or(0usize);
                    if body.len() >= length || n == 0 {
                        c.fetch_add(1, Ordering::SeqCst);
                        s.lock().unwrap().push(text);
                        break;
                    }
                }
                let _ = stream.write_all(&response).await;
                let _ = stream.shutdown().await;
            });
        }
    });
    (url, count, seen)
}

fn http(status: &str, body: &str) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).into_bytes()
}

// ── Probing ────────────────────────────────────────────────────────────────

#[tokio::test(flavor = "multi_thread")]
async fn a_target_never_probed_says_so() {
    let p = Prober::new(vec![Target { name: "web".into(), ..Default::default() }], Tuning::default());
    let s = &p.snapshot()[0];
    assert_eq!(s.checked_at, "1970-01-01T00:00:00.000Z");
    assert_eq!((s.detail.as_str(), s.status, s.latency_ms), ("Not checked yet", Status::Unknown, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn probes_judge_status_content_and_budget() {
    let (ok, ..) = answering(http("200 OK", "<main id=\"main-content\">")).await;
    let (bad, ..) = answering(http("503 Service Unavailable", "no")).await;
    let (wrong, ..) = answering(http("200 OK", "<body>error</body>")).await;
    let t = |name: &str, url: &str, expect: &str| Target {
        name: name.into(),
        url: url.into(),
        expect: expect.into(),
        group: "G".into(),
        ..Default::default()
    };
    let p = Prober::new(
        vec![t("up", &ok, "id=\"main-content\""), t("down", &bad, ""), t("wrong", &wrong, "id=\"main-content\"")],
        Tuning::default(),
    );
    for _ in 0..3 {
        p.probe_once().await;
    }
    let s = p.snapshot();
    assert_eq!(s[0].status, Status::Up);
    assert!(s[0].latency_ms.is_some());
    assert_eq!((s[1].status, s[1].detail.as_str(), s[1].latency_ms), (Status::Degraded, "HTTP 503", None));
    assert_eq!((s[2].status, s[2].detail.as_str()), (Status::Degraded, "HTTP 200, unexpected content"));
    assert_eq!(s[0].group, "G");
    let state = p.read();
    assert_eq!(state.hist[0].daily[0].up, 3);
    assert_eq!(state.hist[0].buckets[0].lat_hist.len(), 14);
    assert_eq!((state.hist[0].recent.len(), state.hist[0].ctr.codes["2xx"]), (3, 3));
    assert_eq!((state.hist[1].ctr.errors[cat::HTTP5XX], state.hist[1].ctr.codes["5xx"]), (3, 3));
    assert_eq!((state.hist[1].detail.code, state.hist[1].detail.proto.as_str()), (503, "HTTP/1.1"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marker_far_down_the_page_is_found_and_an_endless_page_is_capped() {
    for at in [0, (64 << 10) - 5, 406 << 10, 3 << 20] {
        let body = format!("{}id=\"main-content\"{}", "s".repeat(at), "t".repeat(200 << 10));
        let (url, ..) = answering(http("200 OK", &body)).await;
        let p = Prober::new(
            vec![Target { name: "web".into(), url, expect: "id=\"main-content\"".into(), ..Default::default() }],
            Tuning::default(),
        );
        p.probe_once().await;
        assert_eq!(p.snapshot()[0].status, Status::Up, "marker {at} bytes in");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_recent_ring_is_bounded() {
    let state = Arc::new(Mutex::new(Status::Up));
    let p = Prober::new(
        vec![Target { name: "x".into(), probe: Some(flaky(&state)), ..Default::default() }],
        Tuning { recent_cap: 5, ..Default::default() },
    );
    for _ in 0..12 {
        p.probe_once().await;
    }
    assert_eq!(p.read().hist[0].recent.len(), 5);
}

// ── Incidents ──────────────────────────────────────────────────────────────

#[tokio::test(flavor = "multi_thread")]
async fn a_streak_opens_an_incident_and_good_checks_close_it() {
    let (s, st) = flaky_service(Config::default());
    for status in [Status::Up, Status::Down, Status::Up] {
        run(&s, &st, status).await;
    }
    assert!(s.store.incidents().is_empty());
    assert_eq!(s.prober.read().hist[0].ctr.blips, 1);
    run(&s, &st, Status::Down).await;
    let first = s.prober.read().hist[0].ctr.fail_streak_start;
    run(&s, &st, Status::Down).await;
    run(&s, &st, Status::Down).await;
    let inc = s.store.incidents().remove(0);
    assert!(!inc.resolved());
    assert_eq!(
        (inc.started_at, inc.kind.as_str(), inc.impact.as_str(), inc.failed_checks),
        (first, "auto", "critical", 3)
    );
    run(&s, &st, Status::Up).await;
    assert!(!s.store.incidents()[0].resolved());
    run(&s, &st, Status::Up).await;
    let inc = s.store.incidents().remove(0);
    assert!(inc.resolved() && inc.resolved_at != 0 && inc.updates.len() == 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn resolved_is_final_and_trimming_keeps_an_open_one() {
    let (s, st) = flaky_service(Config::default());
    for _ in 0..3 {
        run(&s, &st, Status::Down).await;
    }
    let id = s.store.incidents()[0].id.clone();
    let input = |state: Option<&str>| IncidentInput {
        state: state.map(Into::into),
        body: Some("fixed by hand".into()),
        ..Default::default()
    };
    s.store.add_incident_update(&id, input(Some(RESOLVED)), now()).unwrap();
    assert!(s.store.add_incident_update(&id, input(Some(INVESTIGATING)), now()).is_err());
    s.store.add_incident_update(&id, input(None), now()).unwrap();
    run(&s, &st, Status::Down).await;
    let all = s.store.incidents();
    assert_eq!((all.len(), all.iter().filter(|i| !i.resolved()).count()), (2, 1));
    // The prober holds the service's store too, so the trimming is looked at on one of the test's own.
    let mut store = Store::new(&[Target { name: "api".into(), ..Default::default() }], None, None);
    store.max_incidents = 1;
    let ev = |kind, service: &str| Event {
        kind,
        service: service.into(),
        group: String::new(),
        status: Status::Down,
        detail: String::new(),
        category: String::new(),
        at: 1,
        now: 2,
        checks: 2,
    };
    store.handle_events(&[ev(EventKind::Failing, "api")]);
    store.create_incident(IncidentInput { title: Some("by hand".into()), ..Default::default() }, now()).unwrap();
    let left = store.incidents();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].kind, "auto");
}

#[tokio::test(flavor = "multi_thread")]
async fn maintenance_costs_no_uptime_and_opens_nothing() {
    let (s, st) = flaky_service(Config::default());
    let input = MaintenanceInput {
        title: Some("Upgrade".into()),
        starts_at: Some(now() - 60_000),
        ends_at: Some(now() + HOUR),
        components: Some(vec!["api".into()]),
        ..Default::default()
    };
    s.store.create_maintenance(input, now()).unwrap();
    for _ in 0..4 {
        run(&s, &st, Status::Down).await;
    }
    let b = s.prober.read().hist[0].buckets[0].clone();
    assert_eq!((b.maint, b.total()), (4, 0));
    assert!(s.store.incidents().is_empty());
    let v = s.view(now());
    assert_eq!((v.services[0].display, v.indicator.as_str()), (Status::Maintenance, "maintenance"));
}

#[test]
fn bad_input_is_refused() {
    let s = Store::new(&[Target { name: "web".into(), ..Default::default() }], None, None);
    let title = |t: &str| IncidentInput { title: Some(t.into()), ..Default::default() };
    for input in [
        title(""),
        IncidentInput { impact: Some("catastrophic".into()), ..title("x") },
        IncidentInput { state: Some("catastrophic".into()), ..title("x") },
        IncidentInput { components: Some(vec!["nope".into()]), ..title("x") },
    ] {
        assert!(s.create_incident(input, now()).is_err());
    }
    let link = AnnouncementInput { message: "x".into(), link: "javascript:alert(1)".into(), ..Default::default() };
    assert!(s.create_announcement(link, now()).is_err());
}

// ── Persistence ────────────────────────────────────────────────────────────

fn temp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("status-{name}-{}-{}", std::process::id(), now()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn history_survives_a_restart_and_daily_is_rebuilt() {
    let dir = temp("history");
    let path = dir.join("status-history.json");
    let state = Arc::new(Mutex::new(Status::Up));
    let targets = vec![Target { name: "x".into(), probe: Some(flaky(&state)), ..Default::default() }];
    let p = Prober::new(targets.clone(), Tuning::default());
    p.enable_persistence(&path);
    p.probe_once().await;
    *state.lock().unwrap() = Status::Down;
    p.probe_once().await;
    p.save();

    let again = Prober::new(targets.clone(), Tuning::default());
    again.enable_persistence(&path);
    {
        let st = again.read();
        let h = &st.hist[0];
        assert_eq!((h.daily.len(), h.daily[0].up, h.daily[0].down), (1, 1, 1));
        assert_eq!((h.recent.len(), h.ctr.checks, h.ctr.consec_fail), (2, 2, 1));
    }
    std::fs::write(dir.join("status-extended.json"), "{}").unwrap();
    let third = Prober::new(targets.clone(), Tuning::default());
    third.enable_persistence(&path);
    assert_eq!(third.read().hist[0].daily[0].total(), 2);

    // A missing or broken file starts afresh.
    std::fs::write(&path, "{nope").unwrap();
    std::fs::remove_file(dir.join("status-extended.json")).unwrap();
    let fourth = Prober::new(targets, Tuning::default());
    fourth.enable_persistence(&path);
    assert!(fourth.read().hist[0].buckets.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_record_survives_a_restart() {
    let dir = temp("store");
    let path = dir.join("status-incidents.json");
    let targets = [Target { name: "web".into(), ..Default::default() }];
    let s = Store::new(&targets, Some(path.clone()), None);
    s.create_incident(IncidentInput { title: Some("Broken".into()), ..Default::default() }, now()).unwrap();
    s.create_announcement(AnnouncementInput { message: "hello".into(), ..Default::default() }, now()).unwrap();
    let again = Store::new(&targets, Some(path), None);
    assert_eq!((again.incidents().len(), again.announcements(now()).len()), (1, 1));
    let _ = std::fs::remove_dir_all(dir);
}

// ── Figures ────────────────────────────────────────────────────────────────

#[test]
fn a_bar_is_judged_by_the_share_that_failed() {
    let b = |up, degraded, down, maint| Bucket { up, degraded, down, maint, ..Default::default() };
    for (bucket, want) in [
        (b(0, 0, 0, 0), "empty"),
        (b(0, 0, 0, 30), "maint"),
        (b(240, 0, 0, 0), "up"),
        (b(239, 0, 1, 0), "blip"),
        (b(236, 2, 2, 0), "blip"),
        (b(228, 12, 0, 0), "degraded"),
        (b(218, 0, 22, 0), "degraded"),
        (b(216, 0, 24, 0), "down"),
        (b(200, 0, 0, 40), "up"),
    ] {
        assert_eq!(bar_severity(&bucket), want, "{bucket:?}");
    }
}

#[test]
fn the_strip_keeps_wall_clock_slots() {
    let at = now();
    let cur = floor_to(at, HOUR);
    let buckets = [cur - 5 * HOUR, cur].map(|t| Bucket { t, up: 10, ..Default::default() });
    let out = site_status::home::render_strip(&buckets, 6, HOUR, at, "bar", "15:04");
    let states: Vec<&str> = out.split("data-b=\"").skip(1).map(|p| p.split('"').next().unwrap()).collect();
    assert_eq!(states, ["up", "empty", "empty", "empty", "empty", "up"]);
}

#[test]
fn latency_figures() {
    let ls = exact_latency("1h", &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100]);
    assert_eq!((ls.p50, ls.p95, ls.avg, ls.min), (Some(50.0), Some(100.0), Some(55.0), Some(10.0)));
    let mut b = Bucket::default();
    for l in [40, 45, 60, 80, 90, 120, 150, 180, 190, 900] {
        b.add_latency(l);
    }
    for q in [0.5, 0.95, 0.99] {
        let v = hist_quantile(&b, q);
        assert!(v >= b.lat_min as f64 && v <= b.lat_max as f64);
    }
    assert!((50.0..=200.0).contains(&hist_quantile(&b, 0.5)));
}

#[test]
fn words_and_spans() {
    for (ms, want) in
        [(45_000, "45s"), (90_000, "1m 30s"), (720_000, "12m"), (12_000_000, "3h 20m"), (180_000_000, "2d 2h")]
    {
        assert_eq!(human_duration(ms), want);
    }
    for (name, want) in [("Realtime / Games", "realtime-games"), ("App readiness", "app-readiness"), ("!!!", "service")]
    {
        assert_eq!(slugify(name), want);
    }
}

// ── Notifications, on-call and the watch ───────────────────────────────────

fn incident(component: &str) -> Incident {
    Incident {
        id: "i1".into(),
        title: format!("{component} outage"),
        kind: "auto".into(),
        impact: "major".into(),
        components: vec![component.into()],
        updates: vec![Update { body: "HTTP 502".into(), ..Default::default() }],
        ..Default::default()
    }
}

fn note(event: &str, inc: &Incident) -> Notification {
    Notification { event: event.into(), incident: Some(inc.clone()), ..Default::default() }
}

#[tokio::test(flavor = "multi_thread")]
async fn webhooks_take_each_services_shape_and_sign_the_generic_one() {
    let (url, count, seen) = answering(http("200 OK", "")).await;
    let w = Arc::new(Webhooks::new(&[url.clone(), "ftp://ignored".into()], "k", "https://status.example").unwrap());
    assert_eq!(w.urls.len(), 1);
    let inc = incident("API");
    let runner = w.clone();
    tokio::spawn(async move { runner.run().await });
    w.notify(&note("incident.created", &inc));
    for _ in 0..200 {
        if count.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let sent = seen.lock().unwrap()[0].clone();
    let (head, body) = sent.split_once("\r\n\r\n").unwrap();
    assert!(
        head.to_lowercase().contains(&format!("x-status-signature: sha256={}", sign_payload("k", body.as_bytes())))
    );
    assert!(body.starts_with("{\"event\":\"incident.created\",\"incident\":{\"id\":\"i1\""));
    assert!(body.contains("\"url\":\"https://status.example/incidents/i1\""));
    let discord = w.payload("https://discord.com/api/webhooks/1/x", &note("incident.created", &inc));
    assert!(String::from_utf8_lossy(&discord).contains("\"embeds\""));
    let slack = w.payload("https://hooks.slack.com/services/x", &note("incident.resolved", &inc));
    assert!(String::from_utf8_lossy(&slack).contains("\"text\":\"*Resolved: API outage*"));
    assert_eq!(webhook_label("https://discord.com/api/webhooks/1234/SECRETTOKEN"), "discord:discord.com");
}

#[test]
fn on_call_gets_automatic_incidents_only() {
    let mut inc = incident("RMHbox");
    let a = alert_for(&note("incident.created", &inc), "https://status.example").unwrap();
    assert_eq!((a.id.as_str(), a.instance.as_str(), a.sev, a.state.as_str()), ("STATUS", "rmhbox", 2, "firing"));
    assert_eq!(a.detail, "HTTP 502\nhttps://status.example/incidents/i1");
    inc.impact = "minor".into();
    assert_eq!(alert_for(&note("incident.updated", &inc), "").unwrap().sev, 3);
    assert_eq!(alert_for(&note("incident.resolved", &inc), "").unwrap().state, "resolved");
    let skip = |component: &str, kind: &str, category: &str| {
        let inc = Incident { kind: kind.into(), category: category.into(), ..incident(component) };
        alert_for(&note("incident.created", &inc), "").is_none()
    };
    assert!(skip("RMHbox", "manual", ""));
    assert!(skip("Website", "auto", ""));
    assert!(skip("Sitemap", "auto", cat::STALL));
    assert!(skip("Sitemap", "auto", cat::TIMEOUT));
    assert!(skip("Content feed", "auto", cat::STALL));
    assert!(!skip("Content feed", "auto", cat::TIMEOUT));
    let announcement = Notification {
        event: "announcement.created".into(),
        announcement: Some(Default::default()),
        ..Default::default()
    };
    assert!(alert_for(&announcement, "").is_none());
}

/// The vector the watchdog's own test and deploy/oncall-send.sh share.
#[test]
fn the_signature_is_the_workers() {
    let got = sign(&"x".repeat(40), "1800000000", "abcdefabcdef0123", "POST", "/v1/alert", b"{\"x\":1}");
    assert_eq!(got, "v1=6028d8faef5cfa9d35313a8bc95430f32c6b7e3ded899c195d927522592095f2");
    for (url, secret) in [("", "x".repeat(40)), ("ftp://x", "x".repeat(40)), ("https://w.example", "short".into())] {
        assert!(Oncall::new(url, &secret).is_none());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_call_is_not_tried_again_and_check_ins_are_rate_limited() {
    let (url, count, _) = answering(http("401 Unauthorized", "")).await;
    assert!(Oncall::new(&url, &"x".repeat(40)).unwrap().heartbeat("status").await.is_err());
    assert_eq!(count.load(Ordering::SeqCst), 1);
    let (url, count, seen) = answering(http("200 OK", "")).await;
    let beat = Heartbeater::new(Arc::new(Oncall::new(&url, &"x".repeat(40)).unwrap()));
    for at in [0, 15_000, 30_000, 45_000, 61_000] {
        beat.after_cycle(1_800_000_000_000 + at);
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    assert_eq!(count.load(Ordering::SeqCst), 2);
    assert!(seen.lock().unwrap()[0].starts_with("POST /v1/heartbeat/status "));
}

#[test]
fn the_watch_rules() {
    let day = site_svc::gotime::date_ms(2026, 10, 22);
    let at = |ready: Option<i64>, h: i64, m: i64| evaluate_puzzles(ready, day + h * HOUR + m * 60_000);
    assert!(!at(Some(day), 0, 10).active);
    assert!(at(Some(day), 0, 20).active);
    assert!(!at(Some(day + 86_400_000), 0, 20).active);
    assert!(at(None, 12, 0).active);
    assert_eq!((at(None, 12, 0).alert.id.as_str(), at(None, 12, 0).alert.sev), ("A19", 2));

    let t = site_svc::gotime::date_ms(2026, 11, 10) + 12 * HOUR;
    let hb = |scheduled, ago: Option<i64>| Heartbeat { scheduled, last_completed: ago.map(|a| t - a) };
    assert!(evaluate_gateway(hb(false, Some(HOUR)), true, t).is_none());
    assert!(evaluate_gateway(hb(true, None), false, t).is_none());
    assert!(!evaluate_gateway(hb(true, Some(60_000)), false, t).unwrap().active);
    assert!(!evaluate_gateway(hb(true, Some(300_000)), false, t).unwrap().active);
    assert!(evaluate_gateway(hb(true, Some(360_000)), false, t).unwrap().active);
    assert!(evaluate_gateway(hb(true, None), true, t).unwrap().active);

    assert_eq!(job_queues(), ["streak.reminder-sweep", "lights-out.recap", "doctrine.sahur-activation"]);
    assert!(evaluate_node_jobs(&HashMap::new(), t).is_empty());
    for (queue, fresh, stale) in [(QUEUE_STREAK, 120, 181), (QUEUE_RECAP, 19, 21), (QUEUE_SAHUR, 9, 11)] {
        let read = |minutes: i64| HashMap::from([(queue.to_string(), t - minutes * 60_000)]);
        assert!(!evaluate_node_jobs(&read(fresh), t)[0].active);
        let stale = &evaluate_node_jobs(&read(stale), t)[0];
        assert!(stale.active && stale.alert.sev == 3 && stale.alert.id == "B06");
    }

    let readers = Readers { puzzles_ready_for: Some(Arc::new(|| Box::pin(async { Ok(None) }))), ..Default::default() };
    let client = Arc::new(Oncall::new("https://w.example", &"x".repeat(40)).unwrap());
    let mut watch = WorkerWatch::new(client.clone(), readers).unwrap();
    assert!(WorkerWatch::new(client, Readers::default()).is_none());
    let mut c = [Condition { active: true, for_checks: 2, clear_checks: 2, ..Default::default() }];
    assert!(watch.step(&c, 0).is_empty());
    assert_eq!(watch.step(&c, 60_000)[0].state, "firing");
    assert!(watch.step(&c, 120_000).is_empty());
    assert_eq!(watch.step(&c, 660_000)[0].state, "firing");
    c[0].active = false;
    assert!(watch.step(&c, 720_000).is_empty());
    assert_eq!(watch.step(&c, 780_000)[0].state, "resolved");
}

// ── Diagnostics ────────────────────────────────────────────────────────────

fn sample_input(now: i64) -> DiagInput {
    let stall = "timeout after 4000ms (stalled in TLS handshake)";
    let service = |name: &str, status, detail: &str| DiagService {
        name: name.into(),
        status,
        detail: detail.into(),
        ..Default::default()
    };
    let mut input = DiagInput {
        now,
        group: "Content".into(),
        target_url: "https://rmhstudios.com/blog/rss.xml?token=abc123".into(),
        interval: 15_000,
        timeout: 4000,
        fail_since: Some(now - 50_000),
        consec: 4,
        recent: vec![
            Sample { t: now - 60_000, s: Status::Up, l: Some(210), ..Default::default() },
            Sample { t: now - 45_000, s: Status::Down, e: cat::STALL.into(), d: stall.into(), ..Default::default() },
        ],
        all: vec![
            service("Website", Status::Down, stall),
            service("Content feed", Status::Down, stall),
            service("Socket", Status::Up, ""),
        ],
        cycles: 100,
        last_cycle: 4_100_000_000,
        avg_cycle: 300_000_000,
        ..Default::default()
    };
    input.counters.errors = [(cat::STALL.to_string(), 3), (cat::TIMEOUT.to_string(), 1)].into();
    (input.counters.blips, input.counters.checks, input.counters.changes) = (2, 900, vec![1, 2]);
    input.detail.phases = Some(Phases {
        dns: 3.0,
        connect: 1.2,
        tls: -1.0,
        ttfb: -1.0,
        total: 4000.0,
        family: "ipv6".into(),
        attempts: 2,
        addrs: 2,
        ..Default::default()
    });
    input.all[0].phases = input.detail.phases.clone();
    input
}

#[test]
fn a_report_carries_the_evidence_and_no_secrets() {
    let at = site_svc::gotime::date_ms(2026, 10, 28) + 18 * HOUR + 3 * 60_000 + 49_000;
    let input = sample_input(at);
    let (compact, full) = (render(&input, false), render(&input, true));
    for want in [
        "18:03:49 UTC",
        "rmhstudios.com/blog/rss.xml",
        "failing  4 checks since 18:02:59 UTC",
        "tls —",
        "first connect ipv6 · 2 connect attempt(s) · DNS returned 2 address(es)",
        "stalled in TLS handshake",
        "2 of 3 not up: Website, Content feed",
        "failures by category (lifetime): connect_stall 3 · timeout 1",
        "a cycle near the 4s timeout",
        "cycle 4.1s (avg 300ms, 100 cycles)",
    ] {
        assert!(full.contains(want), "missing {want}\n{full}");
    }
    assert!(!full.contains("abc123") && !full.contains('?'));
    for only in ["recent checks", "last probe:", "failures by category", "state changes"] {
        assert!(!compact.contains(only) && full.contains(only), "{only}");
    }
    let mut big = input;
    for _ in 0..600 {
        big.all.push(DiagService {
            name: "svc".into(),
            status: Status::Down,
            detail: "x".repeat(200),
            ..Default::default()
        });
    }
    assert!(render(&big, false).len() <= 1440);
    let full = render(&big, true);
    assert!(full.len() <= 32_040 && full.ends_with("(truncated)"));
}

#[test]
fn free_text_is_cleaned_and_internal_hosts_are_hidden() {
    let raw = "Get \"http://socket:7001/health\": dial tcp 172.18.0.5:7001: refused; dial tcp [2606:4700::1111]:443: i/o timeout; on 127.0.0.11:53 ```@everyone``` \u{0}\u{1b}[31m";
    let got = diag_text(raw, 400);
    for bad in ["172.18.0.5", "2606:4700", "127.0.0.11", "socket:7001", "```", "\u{0}", "\u{1b}"] {
        assert!(!got.contains(bad), "{bad}: {got}");
    }
    assert!(got.contains("[ip]") && got.contains("[host]"));
    assert!(diag_text(&"a".repeat(500), 70).chars().count() <= 71);
    let internal = target_label("http://rmhbox:7676/health");
    assert!(!internal.contains("rmhbox") && !internal.contains("7676"));
    assert_eq!(target_label("https://rmhstudios.com/sitemap.xml"), "rmhstudios.com/sitemap.xml");
    for name in ["Content feed", "", "Ünï cødé / ../x", &"long".repeat(40)] {
        let n = attachment_name(name, now());
        assert!(
            n.ends_with(".txt") && n.len() <= 68 && n.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        );
    }
}

#[test]
fn the_host_is_read_and_missing_files_drop_their_lines() {
    let root = temp("proc");
    let write = |rel: &str, body: &str| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    };
    write("proc/loadavg", "3.10 2.20 1.05 4/512 999\n");
    write("proc/pressure/cpu", "some avg10=12.50 avg60=4.00 avg300=1.00 total=1\n");
    write("proc/pressure/io", "some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n");
    write("cg/cpu.max", "50000 100000\n");
    write("cg/memory.current", "52428800\n");
    write("cg/memory.max", "134217728\n");
    write("cg/cpu.stat", "nr_periods 900\nnr_throttled 10\nthrottled_usec 500000\n");
    let prober = Arc::new(Prober::new(vec![Target { name: "x".into(), ..Default::default() }], Tuning::default()));
    let mut d = Diagnoser::new(prober, now());
    (d.proc_root, d.cgroup_root) = (root.join("proc"), root.join("cg"));
    let at = now();
    d.sample(at - 180_000);
    write("cg/cpu.stat", "nr_periods 1000\nnr_throttled 40\nthrottled_usec 2500000\n");
    let got = d.host_lines(Some(at - 60_000), at).join("\n");
    for want in [
        "load 3.10 2.20 1.05",
        "runnable/total 4/512",
        "cpu 12.50/4.00",
        "io 0.00/0.00",
        "cpu quota 0.50",
        "memory 50MiB of 128MiB",
        "throttled 30 of 100 periods, 2s of CPU time held back",
    ] {
        assert!(got.contains(want), "{want}\n{got}");
    }
    let (compact, full) = d.reports("x", at);
    assert!(compact.contains("── diagnostics") && full.contains('x'));
    assert_eq!(d.reports("nobody", at), (String::new(), String::new()));
    (d.proc_root, d.cgroup_root) = (root.join("none"), root.join("none"));
    assert!(d.host_lines(None, at).is_empty());
    let job = Job {
        note: note("incident.created", &incident("Content feed")),
        compact: "summary".into(),
        full: "the whole report".into(),
    };
    let firing = with_evidence(Alert { state: "firing".into(), detail: "down".into(), ..Default::default() }, &job);
    assert_eq!(firing.detail, "down\n```\nsummary\n```");
    assert_eq!(firing.attachment.unwrap().content, "the whole report");
    let resolved = with_evidence(Alert { state: "resolved".into(), detail: "ok".into(), ..Default::default() }, &job);
    assert!(resolved.detail == "ok" && resolved.attachment.is_some());
    let _ = std::fs::remove_dir_all(root);
}

// ── The response cache ─────────────────────────────────────────────────────

#[test]
fn the_cache_holds_public_gets_until_the_state_changes() {
    let calls = AtomicUsize::new(0);
    let answer = || {
        let n = calls.fetch_add(1, Ordering::SeqCst);
        site_svc::web::Reply::new(200).body(n.to_string())
    };
    let cache = Cache::new(Duration::from_secs(60));
    let get = |path: &str, query: &str| Req {
        method: "GET".into(),
        path: path.into(),
        query: query.into(),
        ..Default::default()
    };
    let serve = |version, req: &Req| cache.serve(version, req, answer).text();
    assert_eq!(serve(1, &get("/", "")), "0");
    assert_eq!(serve(1, &get("/", "")), "0");
    assert_eq!(serve(2, &get("/", "")), "1");
    assert_eq!(serve(2, &get("/", "dir=rtl")), "2");
    let mut gz = get("/", "");
    gz.headers.insert("accept-encoding", "gzip".parse().unwrap());
    assert_eq!(serve(2, &gz), "3");
    for req in [
        get("/health", ""),
        get("/api/admin/announcements", ""),
        Req { method: "POST".into(), path: "/".into(), ..Default::default() },
    ] {
        assert_ne!(serve(2, &req), serve(2, &req));
    }
    let brief = Cache::new(Duration::from_millis(5));
    assert_eq!(brief.serve(1, &get("/", ""), || site_svc::web::Reply::new(200).body("a")).text(), "a");
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(brief.serve(1, &get("/", ""), || site_svc::web::Reply::new(200).body("b")).text(), "b");
    // The keys are bounded: a full cache serves new ones without keeping them.
    for i in 0..100 {
        serve(9, &get("/x", &i.to_string()));
    }
    let before = calls.load(Ordering::SeqCst);
    serve(9, &get("/x", "99"));
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
    // A panic leaves the key free.
    let hurt =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cache.serve(1, &get("/boom", ""), || panic!("no"))));
    assert!(hurt.is_err());
    assert_eq!(serve(1, &get("/boom", "")), calls.load(Ordering::SeqCst).saturating_sub(1).to_string());
}

#[test]
fn a_waiter_shares_the_leaders_answer() {
    let cache = Cache::new(Duration::from_secs(60));
    let calls = AtomicUsize::new(0);
    let req = Req { method: "GET".into(), path: "/".into(), ..Default::default() };
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                cache.serve(1, &req, || {
                    calls.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(50));
                    site_svc::web::Reply::new(200)
                })
            });
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn health_and_the_public_status_keep_nodes_shape() {
    let s = Service::new(Config {
        targets: vec![Target { name: "web".into(), url: "https://rmhstudios.com".into(), ..Default::default() }],
        ..Default::default()
    });
    let get = |path: &str| handle(&s, &Req { method: "GET".into(), path: path.into(), ..Default::default() });
    let health: serde_json::Value = serde_json::from_slice(&get("/health").body).unwrap();
    assert!(health["status"] == "ok" && health["uptime"].as_f64().unwrap() >= 0.0);
    let status = get("/api/status").text();
    assert!(status.contains("\"latencyMs\": null") && status.contains("\"uptimePct\": null"));
}

// ── The probe list ─────────────────────────────────────────────────────────

#[test]
fn the_probe_list() {
    let urls = config::ProbeUrls {
        website: "w".into(),
        ready: "r".into(),
        feed: "f".into(),
        sitemap: "s".into(),
        socket: "so".into(),
        rmhbox: "b".into(),
        rmhtube: "t".into(),
        exchange: String::new(),
    };
    let names = |dsn: &str| -> Vec<String> {
        config::build_targets(&urls, dsn, Duration::from_secs(1)).into_iter().map(|t| t.name).collect()
    };
    let without = names("");
    assert_eq!(
        without,
        ["Website", "App readiness", "Realtime / Games", "RMHbox", "RMHtube", "Content feed", "Sitemap"]
    );
    assert!(names("postgres://x").contains(&"Database".to_string()));
    let targets = config::build_targets(&urls, "", Duration::from_secs(1));
    assert!(targets.iter().all(|t| !t.group.is_empty() && t.degraded_after > 0));
    assert_eq!(targets.iter().map(|t| t.url.as_str()).collect::<Vec<_>>(), ["w", "r", "so", "b", "t", "f", "s"]);
    let sitemap = targets.last().unwrap();
    assert!(
        sitemap.matches_body(b"<sitemapindex>")
            && sitemap.matches_body(b"<urlset>")
            && !sitemap.matches_body(b"<html>")
    );
    for (raw, want) in [("https://a.example/x?y", "https://a.example"), ("a.example/", "a.example")] {
        assert_eq!(config::origin_of(raw), want);
    }
    assert_eq!(config::slo_target("99.9", 0.999), 0.999);
    assert_eq!(config::slo_target("0.99", 0.999), 0.99);
    assert!(site_status::db::heartbeat_query("pgboss").contains("pgboss.schedule"));
    assert_eq!(site_status::db::pgboss_schema("x; drop"), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_failure_never_names_the_database() {
    for dsn in ["postgres://secretrole:pw@127.0.0.1:1/secretdb", "not a dsn = = ="] {
        let r = site_status::db::probe(dsn, Duration::from_secs(2))().await;
        assert_eq!(r.status, Status::Down);
        assert!(["connection failed", "configuration error", "timeout"].contains(&r.detail.as_str()), "{}", r.detail);
    }
}

/// `STATUS_TEST_DATABASE_URL` names an empty database of the test's own; without it this is skipped.
#[tokio::test(flavor = "multi_thread")]
async fn the_reads_of_the_database() {
    let Ok(dsn) = std::env::var("STATUS_TEST_DATABASE_URL") else { return };
    let (setup, connection) = tokio_postgres::connect(&dsn, tokio_postgres::NoTls).await.unwrap();
    tokio::spawn(connection);
    setup
        .batch_execute(
            "DROP SCHEMA IF EXISTS pgboss CASCADE; CREATE SCHEMA pgboss; DROP TABLE IF EXISTS doctrine_puzzle;
             CREATE TABLE pgboss.job (name text, state text, completed_on timestamptz);
             CREATE TABLE pgboss.schedule (name text);
             CREATE TABLE doctrine_puzzle (\"date\" date, \"mode\" text);
             INSERT INTO pgboss.job VALUES ('lights-out.recap', 'completed', '2026-01-02T03:04:05.678Z'),
               ('lights-out.recap', 'failed', '2026-02-02T00:00:00Z'), ('discord-bot.gateway-heartbeat', 'completed', '2026-01-03T00:00:00Z');
             INSERT INTO pgboss.schedule VALUES ('discord-bot.gateway-heartbeat');
             INSERT INTO doctrine_puzzle SELECT (now() AT TIME ZONE 'utc')::date, g::text FROM generate_series(1, 6) g;
             INSERT INTO doctrine_puzzle VALUES ((now() AT TIME ZONE 'utc')::date + 1, '1');",
        )
        .await
        .unwrap();
    let limit = Duration::from_secs(4);
    let up = site_status::db::probe(&dsn, limit)().await;
    assert_eq!((up.status, up.detail.as_str()), (Status::Up, "SELECT 1 ok"));
    let jobs = site_status::db::job_freshness(&dsn, "pgboss", limit)().await.unwrap();
    let at = |iso| site_svc::gotime::parse_iso_millis(iso).unwrap();
    assert_eq!(jobs, HashMap::from([("lights-out.recap".to_string(), at("2026-01-02T03:04:05.678Z"))]));
    let beat = site_status::db::discord_heartbeat(&dsn, "pgboss", limit)().await.unwrap();
    assert!(beat.scheduled);
    assert_eq!(beat.last_completed, Some(at("2026-01-03T00:00:00.000Z")));
    let day = site_status::db::puzzles_ready_for(&dsn, limit)().await.unwrap().unwrap();
    assert_eq!(day, now().div_euclid(86_400_000) * 86_400_000);
    let missing = site_status::db::job_freshness(&dsn, "nope", limit)().await;
    assert!(missing.is_err());
}
