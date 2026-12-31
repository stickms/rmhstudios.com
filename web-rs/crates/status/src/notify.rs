//! Webhooks (notify.go), the on-call alarms and heartbeat (oncall.go) and the watch over the Node jobs
//! (workers.go).

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method};
use serde::Serialize;
use serde_json::json;
use site_svc::client::{Client, Trace};
use site_svc::gotime;
use tokio::sync::mpsc;

use crate::diag::{Diagnoser, attachment_name, go_duration};
use crate::oncall::{Alert, Attachment, Oncall, hmac_hex};
use crate::store::{Notification, impact_rank, truncate};

// ── Webhooks ────────────────────────────────────────────────────────────────

pub struct Webhooks {
    pub urls: Vec<String>,
    secret: String,
    page_url: String,
    http: Client,
    /// Notify only enqueues, so a slow chat service never holds up a probe cycle.
    queue: mpsc::Sender<Notification>,
    waiting: Mutex<Option<mpsc::Receiver<Notification>>>,
}

pub fn webhook_flavor(url: &str) -> &'static str {
    if url.contains("discord.com/api/webhooks") || url.contains("discordapp.com/api/webhooks") {
        "discord"
    } else if url.contains("hooks.slack.com") {
        "slack"
    } else {
        "generic"
    }
}

/// A webhook's name for a log: the flavour and the host, never the path with its secret.
pub fn webhook_label(url: &str) -> String {
    let host = url
        .parse::<http::Uri>()
        .ok()
        .and_then(|u| u.host().map(|h| h.trim_start_matches('[').trim_end_matches(']').to_string()))
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "?".into());
    format!("{}:{host}", webhook_flavor(url))
}

pub fn sign_payload(secret: &str, body: &[u8]) -> String {
    hmac_hex(secret, &[body])
}

impl Notification {
    /// The event as a title, a body and a path.
    pub fn summary(&self) -> (String, String, String) {
        if let Some(inc) = &self.incident {
            let body = inc.updates.last().map_or("", |u| u.body.as_str());
            let lead = match self.event.as_str() {
                "incident.created" => "New incident: ",
                "incident.resolved" => "Resolved: ",
                _ => "Update: ",
            };
            (format!("{lead}{}", inc.title), body.into(), format!("/incidents/{}", inc.id))
        } else if let Some(m) = &self.maintenance {
            let when = format!(
                "{} → {}",
                gotime::format(m.starts_at, "2 Jan 15:04"),
                gotime::format(m.ends_at, "2 Jan 15:04 UTC")
            );
            let lead = match self.event.as_str() {
                "maintenance.scheduled" => "Maintenance scheduled: ",
                "maintenance.started" => "Maintenance in progress: ",
                "maintenance.completed" => "Maintenance completed: ",
                _ => "Maintenance cancelled: ",
            };
            let body = if m.description.is_empty() { when } else { format!("{}\n{when}", m.description) };
            (format!("{lead}{}", m.title), body, "/#maintenance".into())
        } else if let Some(a) = &self.announcement {
            ("Announcement".into(), a.message.clone(), "/".into())
        } else {
            (String::new(), String::new(), String::new())
        }
    }
}

impl Webhooks {
    pub fn new(urls: &[String], secret: &str, page_url: &str) -> Option<Webhooks> {
        let urls: Vec<String> = urls
            .iter()
            .map(|u| u.trim().to_string())
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
            .collect();
        if urls.is_empty() {
            return None;
        }
        let (queue, waiting) = mpsc::channel(256);
        Some(Webhooks {
            urls,
            secret: secret.into(),
            page_url: page_url.trim_end_matches('/').into(),
            http: Client::new(),
            queue,
            waiting: Mutex::new(Some(waiting)),
        })
    }

    pub fn notify(&self, note: &Notification) {
        if self.queue.try_send(note.clone()).is_err() {
            crate::LOG
                .warn("status: webhook queue full — dropping notification", &[("event", note.event.clone().into())]);
        }
    }

    /// Delivers the queue; returns at once when called a second time.
    pub async fn run(&self) {
        let waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(mut waiting) = waiting else { return };
        while let Some(note) = waiting.recv().await {
            for url in &self.urls {
                self.deliver(url, &note).await;
            }
        }
    }

    pub fn payload(&self, url: &str, n: &Notification) -> Vec<u8> {
        let (title, body, link) = n.summary();
        let full = format!("{}{link}", self.page_url);
        let now = gotime::unix_ms();
        match webhook_flavor(url) {
            "discord" => {
                let color = if n.event.ends_with("resolved") || n.event.ends_with("completed") {
                    0x30d158
                } else {
                    match &n.incident {
                        Some(i) if impact_rank(&i.impact) >= impact_rank("major") => 0xff453a,
                        Some(_) => 0xff9f0a,
                        None => 0x2997ff,
                    }
                };
                crate::gofmt::marshal(&json!({
                    "username": "RMH Studios Status",
                    "embeds": [{
                        "title": truncate(&title, 250),
                        "description": truncate(&body, 3500),
                        "url": full,
                        "color": color,
                        "timestamp": gotime::format(now, gotime::RFC3339),
                    }],
                }))
            }
            "slack" => {
                crate::gofmt::marshal(&json!({"text": format!("*{title}*\n{body}\n<{full}|View on the status page>")}))
            }
            _ => {
                #[derive(Serialize)]
                struct Envelope<'a> {
                    #[serde(flatten)]
                    note: &'a Notification,
                    title: String,
                    text: String,
                    url: String,
                    #[serde(rename = "sentAt")]
                    sent_at: String,
                }
                crate::gofmt::marshal(&Envelope { note: n, title, text: body, url: full, sent_at: gotime::iso(now) })
            }
        }
    }

    async fn deliver(&self, url: &str, n: &Notification) {
        let body = Bytes::from(self.payload(url, n));
        for attempt in 0..2 {
            let mut headers = HeaderMap::new();
            headers.insert("content-type", HeaderValue::from_static("application/json"));
            headers.insert("user-agent", HeaderValue::from_static("rmh-status-webhook/1.0"));
            headers.insert("content-length", HeaderValue::from(body.len()));
            if let Ok(event) = HeaderValue::from_str(&n.event) {
                headers.insert("x-status-event", event);
            }
            if !self.secret.is_empty()
                && webhook_flavor(url) == "generic"
                && let Ok(v) = HeaderValue::from_str(&format!("sha256={}", sign_payload(&self.secret, &body)))
            {
                headers.insert("x-status-signature", v);
            }
            let mut trace = Trace::default();
            let sent = tokio::time::timeout(
                Duration::from_secs(10),
                self.http.send(Method::POST, url, &headers, body.clone(), false, &mut trace),
            )
            .await;
            let error = match sent {
                Ok(Ok(exchange)) if exchange.response.status().as_u16() < 300 => return,
                Ok(Ok(exchange)) => format!("HTTP {}", exchange.response.status().as_u16()),
                // The cause and no address: a webhook's address holds its token.
                Ok(Err(e)) => format!("{:?}", e.kind),
                Err(_) => "timeout".into(),
            };
            if attempt == 0 {
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
            crate::LOG.warn(
                "status: webhook delivery failed",
                &[("event", n.event.clone().into()), ("webhook", webhook_label(url).into()), ("error", error.into())],
            );
        }
    }
}

// ── On-call alarms ─────────────────────────────────────────────────────────

/// The watchdog probes these from outside itself.
const WATCHDOG_COVERED: [&str; 2] = ["Website", "App readiness"];
/// A plain timeout of these is not worth a page.
const TIMEOUT_IS_NOISE: [&str; 1] = ["Sitemap"];

pub fn slug(s: &str) -> String {
    let lower = s.to_lowercase();
    let parts: Vec<&str> =
        lower.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|p| !p.is_empty()).collect();
    let mut out = parts.join("-");
    out.truncate(40);
    out
}

/// The watchdog alarm for a notification; `None` is not for on-call.
pub fn alert_for(n: &Notification, page_url: &str) -> Option<Alert> {
    let inc = n.incident.as_ref()?;
    let [component] = inc.components.as_slice() else { return None };
    if inc.kind != "auto" || WATCHDOG_COVERED.contains(&component.as_str()) {
        return None;
    }
    if inc.category == crate::model::cat::STALL
        || inc.category == crate::model::cat::TIMEOUT && TIMEOUT_IS_NOISE.contains(&component.as_str())
    {
        return None;
    }
    let state = match n.event.as_str() {
        "incident.created" | "incident.updated" => "firing",
        "incident.resolved" => "resolved",
        _ => return None,
    };
    let sev = if inc.impact == "critical" || inc.impact == "major" { 2 } else { 3 };
    let mut detail = inc.updates.last().map_or(String::new(), |u| u.body.clone());
    if !page_url.is_empty() {
        detail = format!("{detail}\n{page_url}/incidents/{}", inc.id).trim().to_string();
    }
    Some(Alert {
        state: state.into(),
        id: "STATUS".into(),
        instance: slug(component),
        sev,
        title: inc.title.clone(),
        detail,
        runbook: "status-incident".into(),
        source: "status".into(),
        attachment: None,
    })
}

/// A notification with the evidence taken when it fired.
pub struct Job {
    pub note: Notification,
    pub compact: String,
    pub full: String,
}

pub fn with_diagnostics(detail: &str, diag: &str) -> String {
    if diag.is_empty() {
        return detail.into();
    }
    format!("{detail}\n```\n{diag}\n```").trim().to_string()
}

/// The summary rides in a firing alarm; the full report is a file on either.
pub fn with_evidence(mut a: Alert, job: &Job) -> Alert {
    if a.state != "resolved" {
        a.detail = with_diagnostics(&a.detail, &job.compact);
    }
    if !job.full.is_empty()
        && let Some(component) = job.note.incident.as_ref().and_then(|i| i.components.first())
    {
        a.attachment =
            Some(Attachment { name: attachment_name(component, gotime::unix_ms()), content: job.full.clone() });
    }
    a
}

pub struct OncallNotifier {
    client: Arc<Oncall>,
    page_url: String,
    queue: mpsc::Sender<Job>,
    waiting: Mutex<Option<mpsc::Receiver<Job>>>,
    pub diag: OnceLock<Arc<Diagnoser>>,
}

impl OncallNotifier {
    pub fn new(client: Arc<Oncall>, page_url: &str) -> OncallNotifier {
        let (queue, waiting) = mpsc::channel(64);
        OncallNotifier {
            client,
            page_url: page_url.into(),
            queue,
            waiting: Mutex::new(Some(waiting)),
            diag: OnceLock::new(),
        }
    }

    pub fn notify(&self, note: &Notification) {
        if alert_for(note, &self.page_url).is_none() {
            return;
        }
        let mut job = Job { note: note.clone(), compact: String::new(), full: String::new() };
        if let (Some(diag), Some([component])) =
            (self.diag.get(), note.incident.as_ref().map(|i| i.components.as_slice()))
        {
            (job.compact, job.full) = diag.reports(component, gotime::unix_ms());
        }
        if self.queue.try_send(job).is_err() {
            crate::LOG.warn("status: on-call queue full — dropping alarm", &[("event", note.event.clone().into())]);
        }
    }

    pub async fn run(&self) {
        let waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(mut waiting) = waiting else { return };
        while let Some(job) = waiting.recv().await {
            let Some(alert) = alert_for(&job.note, &self.page_url) else { continue };
            if let Err(e) = self.client.send(&with_evidence(alert, &job)).await {
                crate::LOG.warn(
                    "status: on-call alarm failed",
                    &[("event", job.note.event.clone().into()), ("error", e.into())],
                );
            }
        }
    }
}

/// At most one check-in a minute, never two at once, never on the prober's task.
pub struct Heartbeater {
    pub client: Arc<Oncall>,
    pub interval: i64,
    last: Mutex<i64>,
    in_flight: Arc<AtomicBool>,
}

impl Heartbeater {
    pub fn new(client: Arc<Oncall>) -> Heartbeater {
        Heartbeater { client, interval: 60_000, last: Mutex::new(0), in_flight: Arc::default() }
    }

    pub fn after_cycle(&self, now: i64) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if now - *last < self.interval || self.in_flight.swap(true, Ordering::SeqCst) {
            return;
        }
        *last = now;
        let (client, flag) = (self.client.clone(), self.in_flight.clone());
        tokio::spawn(async move {
            if let Err(e) = client.heartbeat("status").await {
                crate::LOG.warn("status: on-call heartbeat failed", &[("error", e.into())]);
            }
            flag.store(false, Ordering::SeqCst);
        });
    }
}

// ── The Node jobs ──────────────────────────────────────────────────────────

const REFRESH: i64 = 600_000;
pub const QUEUE_STREAK: &str = "streak.reminder-sweep";
pub const QUEUE_RECAP: &str = "lights-out.recap";
pub const QUEUE_SAHUR: &str = "doctrine.sahur-activation";
pub const QUEUE_HEARTBEAT: &str = "discord-bot.gateway-heartbeat";
const GATEWAY_LIMIT: i64 = 300_000;

/// Name, queue, and the longest its last success may be old.
const JOB_LIMITS: [(&str, &str, i64); 3] = [
    ("streak_sweep", QUEUE_STREAK, 3 * 3_600_000),
    ("recap", QUEUE_RECAP, 20 * 60_000),
    ("sahur_activation", QUEUE_SAHUR, 10 * 60_000),
];

pub fn job_queues() -> Vec<&'static str> {
    JOB_LIMITS.iter().map(|j| j.1).collect()
}

#[derive(Clone, Default)]
pub struct Condition {
    pub alert: Alert,
    pub active: bool,
    pub for_checks: i64,
    pub clear_checks: i64,
}

fn rounded_minutes(ms: i64) -> String {
    go_duration((ms + 30_000).div_euclid(60_000) * 60_000 * 1_000_000)
}

fn alarm(id: &str, instance: &str, sev: i64, title: String, detail: String) -> Alert {
    Alert {
        id: id.into(),
        instance: instance.into(),
        sev,
        title,
        detail,
        source: "status".into(),
        ..Default::default()
    }
}

/// B06. A queue with no completed job at all is skipped.
pub fn evaluate_node_jobs(last: &HashMap<String, i64>, now: i64) -> Vec<Condition> {
    JOB_LIMITS
        .iter()
        .filter_map(|&(job, queue, limit)| {
            let age = now - *last.get(queue)?;
            let detail = format!(
                "{job} (jobs worker, pg-boss queue {queue}) last succeeded {} ago; it should run at least every {}.",
                rounded_minutes(age),
                go_duration(limit * 1_000_000)
            );
            Some(Condition {
                alert: alarm("B06", job, 3, format!("Background job stale: {job}"), detail),
                active: age > limit,
                for_checks: 1,
                clear_checks: 1,
            })
        })
        .collect()
}

/// One read of the bot's heartbeat queue.
#[derive(Clone, Copy, Default)]
pub struct Heartbeat {
    /// The cron exists, so the bot is meant to be online.
    pub scheduled: bool,
    pub last_completed: Option<i64>,
}

/// B07. `None` is no condition: the bot is off, or has never been seen connected.
pub fn evaluate_gateway(hb: Heartbeat, seen: bool, now: i64) -> Option<Condition> {
    if !hb.scheduled || (hb.last_completed.is_none() && !seen) {
        return None;
    }
    let down = hb.last_completed.is_none_or(|t| now - t > GATEWAY_LIMIT);
    let detail = match hb.last_completed {
        None => {
            "The Discord bot's gateway session (jobs worker) has not been READY for 5m; /chat and Alex are offline."
                .to_string()
        }
        Some(t) => format!(
            "The Discord bot's gateway session (jobs worker) was last READY {} ago (pg-boss queue {QUEUE_HEARTBEAT}); /chat and Alex are offline.",
            rounded_minutes(now - t)
        ),
    };
    Some(Condition {
        alert: alarm("B07", "", 3, "Discord bot disconnected".into(), detail),
        active: down,
        for_checks: 1,
        clear_checks: 2,
    })
}

/// A19. `ready_for` is the latest day whose puzzles all exist.
pub fn evaluate_puzzles(ready_for: Option<i64>, now: i64) -> Condition {
    let today = now.div_euclid(86_400_000) * 86_400_000;
    let tomorrow = today + 86_400_000;
    let c = gotime::civil(now);
    let after_run = c.hour > 0 || c.minute >= 15;
    let through = ready_for.map_or_else(|| "no day".into(), |t| gotime::format(t, "2006-01-02"));
    let detail = format!(
        "Daily puzzles exist through {through}, but not for {}. If today's midnight run doesn't make them, players get no puzzle tomorrow. The jobs worker (queue doctrine.daily-puzzles) makes tomorrow's at 00:00 UTC and at startup: check its logs, then restart the jobs container to rerun it.",
        gotime::format(tomorrow, "2006-01-02")
    );
    Condition {
        alert: alarm("A19", "", 2, "Tomorrow's daily puzzles missing".into(), detail),
        active: after_run && ready_for.is_none_or(|t| t < tomorrow),
        for_checks: 2,
        clear_checks: 1,
    }
}

pub type Reading<T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send>>;
pub type Reader<T> = Arc<dyn Fn() -> Reading<T> + Send + Sync>;

/// Where the worker watch reads from; each is off when `None`.
#[derive(Clone, Default)]
pub struct Readers {
    pub job_last_success: Option<Reader<HashMap<String, i64>>>,
    pub puzzles_ready_for: Option<Reader<Option<i64>>>,
    pub discord_gateway: Option<Reader<Heartbeat>>,
}

#[derive(Default)]
struct Track {
    on: i64,
    off: i64,
    firing: bool,
    last_sent: i64,
}

pub struct WorkerWatch {
    readers: Readers,
    client: Arc<Oncall>,
    tracks: HashMap<String, Track>,
    gateway_seen: bool,
}

impl WorkerWatch {
    pub fn new(client: Arc<Oncall>, readers: Readers) -> Option<WorkerWatch> {
        if readers.job_last_success.is_none()
            && readers.puzzles_ready_for.is_none()
            && readers.discord_gateway.is_none()
        {
            return None;
        }
        Some(WorkerWatch { readers, client, tracks: HashMap::new(), gateway_seen: false })
    }

    /// Debounces conditions into the alerts to send now.
    pub fn step(&mut self, conditions: &[Condition], now: i64) -> Vec<Alert> {
        let mut send = Vec::new();
        for c in conditions {
            let t = self.tracks.entry(format!("{}:{}", c.alert.id, c.alert.instance)).or_default();
            if c.active {
                (t.on, t.off) = (t.on + 1, 0);
            } else {
                (t.off, t.on) = (t.off + 1, 0);
            }
            let state = if !t.firing && t.on >= c.for_checks {
                t.firing = true;
                "firing"
            } else if t.firing && t.off >= c.clear_checks {
                t.firing = false;
                "resolved"
            } else if t.firing && now - t.last_sent >= REFRESH {
                "firing"
            } else {
                continue;
            };
            t.last_sent = now;
            send.push(Alert { state: state.into(), ..c.alert.clone() });
        }
        send
    }

    fn gateway_condition(&mut self, read: Result<Heartbeat, String>, now: i64) -> Option<Condition> {
        let hb = match read {
            Ok(hb) => hb,
            Err(e) => {
                crate::LOG.warn("status: discord heartbeat read failed", &[("error", e.into())]);
                return None;
            }
        };
        if !hb.scheduled {
            self.gateway_seen = false;
        }
        let condition = evaluate_gateway(hb, self.gateway_seen, now);
        if hb.scheduled && hb.last_completed.is_some() {
            self.gateway_seen = true;
        }
        condition
    }

    pub async fn check(&mut self, now: i64) {
        let mut conditions = Vec::new();
        // A failed read holds the state.
        if let Some(read) = self.readers.job_last_success.clone() {
            match read().await {
                Ok(last) => conditions.extend(evaluate_node_jobs(&last, now)),
                Err(e) => crate::LOG.warn("status: job freshness read failed", &[("error", e.into())]),
            }
        }
        if let Some(read) = self.readers.puzzles_ready_for.clone() {
            match read().await {
                Ok(day) => conditions.push(evaluate_puzzles(day, now)),
                Err(e) => crate::LOG.warn("status: daily puzzle read failed", &[("error", e.into())]),
            }
        }
        if let Some(read) = self.readers.discord_gateway.clone() {
            let read = read().await;
            conditions.extend(self.gateway_condition(read, now));
        }
        for alert in self.step(&conditions, now) {
            if let Err(e) = self.client.send(&alert).await {
                let key = format!("{}:{}", alert.id, alert.instance);
                crate::LOG.warn("status: worker alarm failed", &[("alarm", key.clone().into()), ("error", e.into())]);
                // Undone, so that the next check tries the change again.
                if let Some(t) = self.tracks.get_mut(&key) {
                    t.firing = alert.state != "firing";
                    t.last_sent = 0;
                }
            }
        }
    }

    pub async fn run(mut self) {
        let mut every = tokio::time::interval(Duration::from_secs(60));
        every.tick().await;
        loop {
            every.tick().await;
            self.check(gotime::unix_ms()).await;
        }
    }
}
