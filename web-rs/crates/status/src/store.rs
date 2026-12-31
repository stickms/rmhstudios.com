//! Incidents, maintenance windows and announcements (incidents.go). Automatic incidents come from the prober's
//! debounced failure streaks; everything else is written through the admin API. All of it is kept in
//! `status-incidents.json`, which the Go service reads and writes too.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use site_svc::gotime;

use crate::model::{Status, Target, category_label, null_if_empty, nz, zero};
use crate::text::{state_word, tf};

pub const INVESTIGATING: &str = "investigating";
pub const IDENTIFIED: &str = "identified";
pub const MONITORING: &str = "monitoring";
pub const RESOLVED: &str = "resolved";

pub fn impact_rank(impact: &str) -> i32 {
    match impact {
        "minor" => 1,
        "major" => 2,
        "critical" => 3,
        _ => 0,
    }
}

fn valid_impact(s: &str) -> bool {
    matches!(s, "none" | "minor" | "major" | "critical")
}

fn valid_state(s: &str) -> bool {
    matches!(s, INVESTIGATING | IDENTIFIED | MONITORING | RESOLVED)
}

const STATE_ERROR: &str = "state must be one of investigating, identified, monitoring, resolved";
const IMPACT_ERROR: &str = "impact must be one of none, minor, major, critical";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Update {
    #[serde(deserialize_with = "nz")]
    pub at: i64,
    #[serde(deserialize_with = "nz")]
    pub state: String,
    #[serde(deserialize_with = "nz")]
    pub body: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Incident {
    #[serde(deserialize_with = "nz")]
    pub id: String,
    #[serde(deserialize_with = "nz")]
    pub title: String,
    #[serde(deserialize_with = "nz")]
    pub kind: String,
    #[serde(deserialize_with = "nz")]
    pub impact: String,
    #[serde(deserialize_with = "nz")]
    pub state: String,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    pub components: Vec<String>,
    #[serde(deserialize_with = "nz")]
    pub started_at: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub resolved_at: i64,
    #[serde(deserialize_with = "nz")]
    pub updated_at: i64,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    pub updates: Vec<Update>,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub postmortem: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub failed_checks: i64,
    #[serde(skip_serializing_if = "Status::is_unset")]
    pub worst: Status,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub category: String,
}

impl Incident {
    pub fn resolved(&self) -> bool {
        self.state == RESOLVED
    }

    /// How long it lasted, or has lasted so far, in milliseconds.
    pub fn duration(&self, now: i64) -> i64 {
        let end = if self.resolved_at == 0 { now } else { self.resolved_at };
        (end - self.started_at).max(0)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Maintenance {
    #[serde(deserialize_with = "nz")]
    pub id: String,
    #[serde(deserialize_with = "nz")]
    pub title: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    pub components: Vec<String>,
    #[serde(deserialize_with = "nz")]
    pub starts_at: i64,
    #[serde(deserialize_with = "nz")]
    pub ends_at: i64,
    #[serde(deserialize_with = "nz")]
    pub created_at: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub cancelled_at: i64,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    pub updates: Vec<Update>,
    #[serde(deserialize_with = "nz", skip_serializing_if = "std::ops::Not::not")]
    pub notified_start: bool,
    #[serde(deserialize_with = "nz", skip_serializing_if = "std::ops::Not::not")]
    pub notified_end: bool,
}

pub const SCHEDULED: &str = "scheduled";
pub const IN_PROGRESS: &str = "in_progress";
pub const COMPLETED: &str = "completed";
pub const CANCELLED: &str = "cancelled";

impl Maintenance {
    pub fn state(&self, now: i64) -> &'static str {
        if self.cancelled_at != 0 {
            CANCELLED
        } else if now < self.starts_at {
            SCHEDULED
        } else if now < self.ends_at {
            IN_PROGRESS
        } else {
            COMPLETED
        }
    }

    pub fn covers(&self, service: &str, at: i64) -> bool {
        self.state(at) == IN_PROGRESS && (self.components.is_empty() || self.components.iter().any(|c| c == service))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Announcement {
    #[serde(deserialize_with = "nz")]
    pub id: String,
    #[serde(deserialize_with = "nz")]
    pub message: String,
    #[serde(deserialize_with = "nz")]
    pub level: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "String::is_empty")]
    pub link: String,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub starts_at: i64,
    #[serde(deserialize_with = "nz", skip_serializing_if = "zero")]
    pub ends_at: i64,
    #[serde(deserialize_with = "nz")]
    pub created_at: i64,
}

impl Announcement {
    pub fn active(&self, now: i64) -> bool {
        (self.starts_at == 0 || now >= self.starts_at) && (self.ends_at == 0 || now < self.ends_at)
    }
}

/// One event pushed to subscribers.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Notification {
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incident: Option<Incident>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maintenance: Option<Maintenance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub announcement: Option<Announcement>,
}

impl Notification {
    fn of_incident(event: &str, incident: &Incident) -> Self {
        Notification { event: event.into(), incident: Some(incident.clone()), ..Default::default() }
    }
    fn of_maintenance(event: &str, m: &Maintenance) -> Self {
        Notification { event: event.into(), maintenance: Some(m.clone()), ..Default::default() }
    }
}

/// Must not block the caller.
pub type Notifier = Arc<dyn Fn(&Notification) + Send + Sync>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventKind {
    Failing,
    StillFailing,
    Recovered,
}

/// One incident lifecycle signal from the prober.
#[derive(Clone, Debug)]
pub struct Event {
    pub kind: EventKind,
    pub service: String,
    pub group: String,
    pub status: Status,
    pub detail: String,
    pub category: String,
    /// When the streak began.
    pub at: i64,
    pub now: i64,
    pub checks: i64,
}

#[derive(Debug)]
pub enum StoreError {
    NotFound,
    Invalid(String),
}

fn invalid(message: &str) -> StoreError {
    StoreError::Invalid(message.to_string())
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct StoreFile {
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    incidents: Vec<Incident>,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    maintenance: Vec<Maintenance>,
    #[serde(deserialize_with = "nz", serialize_with = "null_if_empty")]
    announcements: Vec<Announcement>,
}

/// Cuts on a character boundary and marks the cut.
pub fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_string();
    }
    format!("{}…", &s[..s.floor_char_boundary(n)])
}

fn clean(s: &str, max: usize) -> String {
    truncate(s.trim(), max)
}

/// "45s", "12m", "3h 20m", "2d 4h".
pub fn human_duration(ms: i64) -> String {
    let s = crate::fmt::go_span(ms).max(0) / 1000;
    if s < 60 {
        return format!("{s}s");
    }
    if s < 3600 {
        let (m, s) = (s / 60, s % 60);
        return if s == 0 || m >= 10 { format!("{m}m") } else { format!("{m}m {s}s") };
    }
    if s < 86_400 {
        let (h, m) = (s / 3600, s / 60 % 60);
        return if m == 0 { format!("{h}h") } else { format!("{h}h {m}m") };
    }
    let (d, h) = (s / 86_400, s / 3600 % 24);
    if h == 0 { format!("{d}d") } else { format!("{d}d {h}h") }
}

fn new_id() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_err() {
        return format!("{:x}", gotime::unix_ms());
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn auto_impact(status: Status, group: &str) -> &'static str {
    match status {
        Status::Down if group == "Core" => "critical",
        Status::Down => "major",
        _ => "minor",
    }
}

fn auto_cause(category: &str, detail: &str, status: Status) -> String {
    let label = category_label(category);
    if !label.is_empty() {
        return label.to_lowercase();
    }
    if !detail.is_empty() && detail.len() <= 40 && !detail.contains(": ") {
        return detail.to_string();
    }
    state_word(status).to_lowercase()
}

fn auto_title(service: &str, status: Status) -> String {
    format!("{service} {}", if status == Status::Down { "outage" } else { "degraded" })
}

// ── The admin API's bodies ──────────────────────────────────────────────────

#[derive(Default)]
pub struct IncidentInput {
    pub title: Option<String>,
    pub impact: Option<String>,
    pub state: Option<String>,
    pub components: Option<Vec<String>>,
    pub body: Option<String>,
    pub postmortem: Option<String>,
    pub started_at: Option<i64>,
}

#[derive(Default)]
pub struct MaintenanceInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub components: Option<Vec<String>>,
    pub starts_at: Option<i64>,
    pub ends_at: Option<i64>,
    pub body: Option<String>,
}

#[derive(Default)]
pub struct AnnouncementInput {
    pub message: String,
    pub level: String,
    pub link: String,
    pub starts_at: i64,
    pub ends_at: i64,
}

fn kind_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// The first JSON value of a body, as Go's decoder reads it. `cut` says the body was longer than the limit.
pub fn first_value(body: &[u8], cut: bool) -> Result<Value, String> {
    match serde_json::Deserializer::from_slice(body).into_iter::<Value>().next() {
        Some(Ok(v)) => Ok(v),
        Some(Err(e)) if !e.is_eof() => {
            let start = body.iter().copied().find(|b| !b.is_ascii_whitespace()).unwrap_or(b' ');
            if !b"{[\"-tfn0123456789".contains(&start) {
                Err(format!("invalid character '{}' looking for beginning of value", start as char))
            } else {
                Err(e.to_string())
            }
        }
        _ if cut => Err("http: request body too large".to_string()),
        Some(Err(_)) => Err("unexpected EOF".to_string()),
        None => Err("EOF".to_string()),
    }
}

/// One object being read into one of the inputs; the first wrong type is remembered.
struct Fields<'a> {
    of: &'static str,
    object: &'a serde_json::Map<String, Value>,
    error: Option<String>,
}

impl Fields<'_> {
    /// Go matches a field's name whatever its case.
    fn get(&self, name: &str) -> Option<Value> {
        self.object
            .get(name)
            .or_else(|| self.object.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v))
            .filter(|v| !v.is_null())
            .cloned()
    }

    fn wrong(&mut self, name: &str, value: &Value, wanted: &str) {
        if self.error.is_none() {
            // A number that does not fit is named; a number of another kind of field is not.
            let what = match value {
                Value::Number(n) if wanted == "int64" => format!("number {n}"),
                v => kind_name(v).to_string(),
            };
            self.error =
                Some(format!("json: cannot unmarshal {what} into Go struct field {}.{name} of type {wanted}", self.of));
        }
    }

    fn text(&mut self, name: &str) -> Option<String> {
        match self.get(name)? {
            Value::String(s) => Some(s),
            v => {
                self.wrong(name, &v, "string");
                None
            }
        }
    }

    fn number(&mut self, name: &str) -> Option<i64> {
        let v = self.get(name)?;
        let n = v.as_i64();
        if n.is_none() {
            self.wrong(name, &v, "int64");
        }
        n
    }

    fn texts(&mut self, name: &str) -> Option<Vec<String>> {
        match self.get(name)? {
            Value::Array(list) => Some(
                list.iter()
                    .enumerate()
                    .map(|(i, v)| match v {
                        Value::String(s) => s.clone(),
                        Value::Null => String::new(),
                        other => {
                            // An element is named by its path alone.
                            let (kind, of) = (kind_name(other), self.of);
                            self.error.get_or_insert_with(|| {
                                format!("json: cannot unmarshal {kind} into {of}.{name}.{i} of type string")
                            });
                            String::new()
                        }
                    })
                    .collect(),
            ),
            v => {
                self.wrong(name, &v, "[]string");
                None
            }
        }
    }
}

fn read_input<T: Default>(value: &Value, of: &'static str, read: impl FnOnce(&mut Fields) -> T) -> Result<T, String> {
    match value {
        Value::Null => Ok(T::default()),
        Value::Object(object) => {
            let mut fields = Fields { of, object, error: None };
            let out = read(&mut fields);
            fields.error.map_or(Ok(out), Err)
        }
        v => Err(format!("json: cannot unmarshal {} into Go value of type status.{of}", kind_name(v))),
    }
}

impl IncidentInput {
    pub fn read(value: &Value) -> Result<Self, String> {
        read_input(value, "IncidentInput", |f| IncidentInput {
            title: f.text("title"),
            impact: f.text("impact"),
            state: f.text("state"),
            components: f.texts("components"),
            body: f.text("body"),
            postmortem: f.text("postmortem"),
            started_at: f.number("startedAt"),
        })
    }
}

impl MaintenanceInput {
    pub fn read(value: &Value) -> Result<Self, String> {
        read_input(value, "MaintenanceInput", |f| MaintenanceInput {
            title: f.text("title"),
            description: f.text("description"),
            components: f.texts("components"),
            starts_at: f.number("startsAt"),
            ends_at: f.number("endsAt"),
            body: f.text("body"),
        })
    }
}

impl AnnouncementInput {
    pub fn read(value: &Value) -> Result<Self, String> {
        read_input(value, "AnnouncementInput", |f| AnnouncementInput {
            message: f.text("message").unwrap_or_default(),
            level: f.text("level").unwrap_or_default(),
            link: f.text("link").unwrap_or_default(),
            starts_at: f.number("startsAt").unwrap_or_default(),
            ends_at: f.number("endsAt").unwrap_or_default(),
        })
    }
}

/// `{"deleted": true}`.
pub fn deleted() -> Value {
    json!({"deleted": true})
}

// ── The store ───────────────────────────────────────────────────────────────

pub struct Store {
    path: Option<PathBuf>,
    notifier: Option<Notifier>,
    components: Vec<String>,
    data: RwLock<StoreFile>,
    /// The banner from the environment, never saved.
    fixed: Mutex<Option<Announcement>>,
    pub max_incidents: usize,
    version: AtomicU64,
}

impl Store {
    pub fn new(targets: &[Target], path: Option<PathBuf>, notifier: Option<Notifier>) -> Store {
        let data = path.as_deref().map(load).unwrap_or_default();
        Store {
            path,
            notifier,
            components: targets.iter().map(|t| t.name.clone()).collect(),
            data: RwLock::new(data),
            fixed: Mutex::new(None),
            max_incidents: 500,
            version: AtomicU64::new(0),
        }
    }

    pub fn set_static_announcement(&self, message: &str, level: &str, link: &str) {
        if message.trim().is_empty() {
            return;
        }
        *self.fixed.lock().unwrap_or_else(|e| e.into_inner()) = Some(Announcement {
            id: "env".into(),
            message: message.into(),
            level: if level.is_empty() { "info".into() } else { level.into() },
            link: link.into(),
            ..Default::default()
        });
    }

    /// Changes on every write.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, StoreFile> {
        self.data.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, StoreFile> {
        self.data.write().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, data: &StoreFile) {
        self.version.fetch_add(1, Ordering::SeqCst);
        let Some(path) = &self.path else { return };
        if let Err(e) = crate::persist::write_atomic(path, &crate::gofmt::marshal(data)) {
            crate::LOG.warn(
                "status: could not persist incidents",
                &[("path", path.display().to_string().into()), ("error", e.to_string().into())],
            );
        }
    }

    fn notify(&self, notes: &[Notification]) {
        if let Some(n) = &self.notifier {
            for note in notes {
                n(note);
            }
        }
    }

    fn trim(&self, data: &mut StoreFile) {
        if self.max_incidents == 0 || data.incidents.len() <= self.max_incidents {
            return;
        }
        let mut excess = data.incidents.len() - self.max_incidents;
        data.incidents.retain(|inc| {
            // Never an open automatic one: the prober finds it again to escalate and resolve it.
            let drop = excess > 0 && !(inc.kind == "auto" && !inc.resolved());
            if drop {
                excess -= 1;
            }
            !drop
        });
    }

    pub fn handle_events(&self, events: &[Event]) {
        let mut notes = Vec::new();
        {
            let mut data = self.write();
            let mut changed = false;
            for ev in events {
                let open = data.incidents.iter().rposition(|i| {
                    i.kind == "auto" && !i.resolved() && i.components.len() == 1 && i.components[0] == ev.service
                });
                let mut kind = ev.kind;
                if kind == EventKind::StillFailing && open.is_none() {
                    kind = EventKind::Failing;
                }
                match (kind, open) {
                    (EventKind::Failing, None) => {
                        let at = gotime::format(ev.at, "15:04 UTC");
                        let cause = auto_cause(&ev.category, &ev.detail, ev.status);
                        let inc = Incident {
                            id: new_id(),
                            title: auto_title(&ev.service, ev.status),
                            kind: "auto".into(),
                            impact: auto_impact(ev.status, &ev.group).into(),
                            state: INVESTIGATING.into(),
                            components: vec![ev.service.clone()],
                            started_at: ev.at,
                            updated_at: ev.now,
                            failed_checks: ev.checks,
                            worst: ev.status,
                            category: ev.category.clone(),
                            updates: vec![Update {
                                at: ev.now,
                                state: INVESTIGATING.into(),
                                body: tf("inc.auto.body", &[&ev.service, &cause, &at]),
                            }],
                            ..Default::default()
                        };
                        notes.push(Notification::of_incident("incident.created", &inc));
                        data.incidents.push(inc);
                        self.trim(&mut data);
                        changed = true;
                    }
                    (EventKind::StillFailing, Some(i)) => {
                        let open = &mut data.incidents[i];
                        open.failed_checks =
                            if ev.checks > open.failed_checks { ev.checks } else { open.failed_checks + 1 };
                        open.updated_at = ev.now;
                        if ev.status == Status::Down && open.worst != Status::Down {
                            open.worst = Status::Down;
                            open.title = auto_title(&ev.service, Status::Down);
                            let impact = auto_impact(Status::Down, &ev.group);
                            if impact_rank(impact) > impact_rank(&open.impact) {
                                open.impact = impact.into();
                            }
                            open.updates.push(Update {
                                at: ev.now,
                                state: open.state.clone(),
                                body: format!("Escalated to an outage: {}.", ev.detail),
                            });
                            notes.push(Notification::of_incident("incident.updated", open));
                        }
                        changed = true;
                    }
                    (EventKind::Recovered, Some(i)) => {
                        let open = &mut data.incidents[i];
                        open.state = RESOLVED.into();
                        open.resolved_at = ev.at;
                        open.updated_at = ev.now;
                        let body = format!(
                            "{} recovered automatically after {} ({} failed checks).",
                            ev.service,
                            human_duration(open.duration(ev.at)),
                            open.failed_checks
                        );
                        open.updates.push(Update { at: ev.now, state: RESOLVED.into(), body });
                        notes.push(Notification::of_incident("incident.resolved", open));
                        changed = true;
                    }
                    _ => {}
                }
            }
            if changed {
                self.save(&data);
            }
        }
        self.notify(&notes);
    }

    pub fn in_maintenance(&self, service: &str, at: i64) -> bool {
        self.read().maintenance.iter().any(|m| m.covers(service, at))
    }

    /// Says once that a window started or ended.
    pub fn tick(&self, now: i64) {
        let mut notes = Vec::new();
        {
            let mut data = self.write();
            for m in &mut data.maintenance {
                match m.state(now) {
                    IN_PROGRESS if !m.notified_start => {
                        m.notified_start = true;
                        notes.push(Notification::of_maintenance("maintenance.started", m));
                    }
                    COMPLETED if !m.notified_end => {
                        (m.notified_start, m.notified_end) = (true, true);
                        notes.push(Notification::of_maintenance("maintenance.completed", m));
                    }
                    _ => {}
                }
            }
            if !notes.is_empty() {
                self.save(&data);
            }
        }
        self.notify(&notes);
    }

    /// Newest first.
    pub fn incidents(&self) -> Vec<Incident> {
        let mut out: Vec<Incident> = self.read().incidents.iter().rev().cloned().collect();
        out.sort_by_key(|i| std::cmp::Reverse(i.started_at));
        out
    }

    pub fn incident(&self, id: &str) -> Option<Incident> {
        self.read().incidents.iter().find(|i| i.id == id).cloned()
    }

    /// Soonest first.
    pub fn maintenances(&self) -> Vec<Maintenance> {
        let mut out = self.read().maintenance.clone();
        out.sort_by_key(|m| m.starts_at);
        out
    }

    pub fn announcements(&self, now: i64) -> Vec<Announcement> {
        let data = self.read();
        let fixed = self.fixed.lock().unwrap_or_else(|e| e.into_inner());
        fixed.iter().chain(data.announcements.iter().filter(|a| a.active(now))).cloned().collect()
    }

    pub fn all_announcements(&self) -> Vec<Announcement> {
        self.read().announcements.clone()
    }

    fn valid_components(&self, list: &[String]) -> Result<(), StoreError> {
        match list.iter().find(|c| !self.components.contains(c)) {
            Some(c) => Err(StoreError::Invalid(format!("unknown component {}", crate::gofmt::quote(c)))),
            None => Ok(()),
        }
    }

    pub fn create_incident(&self, input: IncidentInput, now: i64) -> Result<Incident, StoreError> {
        let title =
            input.title.as_deref().filter(|t| !t.trim().is_empty()).ok_or_else(|| invalid("title is required"))?;
        let mut inc = Incident {
            id: new_id(),
            title: clean(title, 200),
            kind: "manual".into(),
            impact: "minor".into(),
            state: INVESTIGATING.into(),
            started_at: now,
            updated_at: now,
            ..Default::default()
        };
        if let Some(impact) = input.impact {
            if !valid_impact(&impact) {
                return Err(invalid(IMPACT_ERROR));
            }
            inc.impact = impact;
        }
        if let Some(state) = input.state {
            if !valid_state(&state) {
                return Err(invalid(STATE_ERROR));
            }
            inc.state = state;
        }
        if let Some(at) = input.started_at
            && at > 0
            && at <= now
        {
            inc.started_at = at;
        }
        if let Some(components) = input.components {
            self.valid_components(&components)?;
            inc.components = components;
        }
        let body = match &input.body {
            Some(b) if !b.trim().is_empty() => clean(b, 5000),
            _ => "We are investigating this issue.".to_string(),
        };
        inc.updates = vec![Update { at: now, state: inc.state.clone(), body }];
        if inc.state == RESOLVED {
            inc.resolved_at = now;
        }
        if let Some(p) = input.postmortem {
            inc.postmortem = clean(&p, 20_000);
        }
        {
            let mut data = self.write();
            data.incidents.push(inc.clone());
            self.trim(&mut data);
            self.save(&data);
        }
        self.notify(&[Notification::of_incident("incident.created", &inc)]);
        Ok(inc)
    }

    pub fn add_incident_update(&self, id: &str, input: IncidentInput, now: i64) -> Result<Incident, StoreError> {
        let body = input.body.as_deref().filter(|b| !b.trim().is_empty()).ok_or_else(|| invalid("body is required"))?;
        let (out, event) = {
            let mut data = self.write();
            let inc = data.incidents.iter_mut().find(|i| i.id == id).ok_or(StoreError::NotFound)?;
            let state = match input.state {
                Some(s) if !valid_state(&s) => return Err(invalid(STATE_ERROR)),
                Some(s) => s,
                None => inc.state.clone(),
            };
            if inc.state == RESOLVED && state != RESOLVED {
                return Err(invalid("incident is resolved; open a new incident instead of reopening it"));
            }
            if let Some(impact) = input.impact
                && valid_impact(&impact)
            {
                inc.impact = impact;
            }
            inc.updates.push(Update { at: now, state: state.clone(), body: clean(body, 5000) });
            let mut event = "incident.updated";
            if state == RESOLVED && inc.state != RESOLVED {
                inc.resolved_at = now;
                event = "incident.resolved";
            }
            inc.state = state;
            inc.updated_at = now;
            let out = inc.clone();
            self.save(&data);
            (out, event)
        };
        self.notify(&[Notification::of_incident(event, &out)]);
        Ok(out)
    }

    pub fn patch_incident(&self, id: &str, input: IncidentInput, now: i64) -> Result<Incident, StoreError> {
        let mut data = self.write();
        let at = data.incidents.iter().position(|i| i.id == id).ok_or(StoreError::NotFound)?;
        // Go changes the stored incident field by field and stops at the first bad one.
        let inc = &mut data.incidents[at];
        if let Some(t) = &input.title
            && !t.trim().is_empty()
        {
            inc.title = clean(t, 200);
        }
        if let Some(impact) = input.impact {
            if !valid_impact(&impact) {
                return Err(invalid(IMPACT_ERROR));
            }
            inc.impact = impact;
        }
        if let Some(components) = input.components {
            self.valid_components(&components)?;
            inc.components = components;
        }
        if let Some(p) = input.postmortem {
            inc.postmortem = clean(&p, 20_000);
        }
        inc.updated_at = now;
        let out = inc.clone();
        self.save(&data);
        Ok(out)
    }

    pub fn delete_incident(&self, id: &str) -> Result<(), StoreError> {
        let mut data = self.write();
        let at = data.incidents.iter().position(|i| i.id == id).ok_or(StoreError::NotFound)?;
        data.incidents.remove(at);
        self.save(&data);
        Ok(())
    }

    pub fn create_maintenance(&self, input: MaintenanceInput, now: i64) -> Result<Maintenance, StoreError> {
        let title =
            input.title.as_deref().filter(|t| !t.trim().is_empty()).ok_or_else(|| invalid("title is required"))?;
        let (Some(starts), Some(ends)) = (input.starts_at, input.ends_at) else {
            return Err(invalid("startsAt and endsAt (unix ms) are required and endsAt must be after startsAt"));
        };
        if ends <= starts {
            return Err(invalid("startsAt and endsAt (unix ms) are required and endsAt must be after startsAt"));
        }
        let mut m = Maintenance {
            id: new_id(),
            title: clean(title, 200),
            starts_at: starts,
            ends_at: ends,
            created_at: now,
            ..Default::default()
        };
        if let Some(d) = input.description {
            m.description = clean(&d, 5000);
        }
        if let Some(components) = input.components {
            self.valid_components(&components)?;
            m.components = components;
        }
        {
            let mut data = self.write();
            data.maintenance.push(m.clone());
            self.save(&data);
        }
        self.notify(&[Notification::of_maintenance("maintenance.scheduled", &m)]);
        Ok(m)
    }

    pub fn update_maintenance(&self, id: &str, input: MaintenanceInput, now: i64) -> Result<Maintenance, StoreError> {
        let mut data = self.write();
        let at = data.maintenance.iter().rposition(|m| m.id == id).ok_or(StoreError::NotFound)?;
        let m = &mut data.maintenance[at];
        if let Some(t) = &input.title
            && !t.trim().is_empty()
        {
            m.title = clean(t, 200);
        }
        if let Some(d) = input.description {
            m.description = clean(&d, 5000);
        }
        if let Some(components) = input.components {
            self.valid_components(&components)?;
            m.components = components;
        }
        let starts = input.starts_at.unwrap_or(m.starts_at);
        let ends = input.ends_at.unwrap_or(m.ends_at);
        if ends <= starts {
            return Err(invalid("endsAt must be after startsAt"));
        }
        (m.starts_at, m.ends_at) = (starts, ends);
        if let Some(b) = &input.body
            && !b.trim().is_empty()
        {
            let update = Update { at: now, state: m.state(now).into(), body: clean(b, 5000) };
            m.updates.push(update);
        }
        let out = m.clone();
        self.save(&data);
        Ok(out)
    }

    pub fn cancel_maintenance(&self, id: &str, now: i64) -> Result<Maintenance, StoreError> {
        let out = {
            let mut data = self.write();
            let at = data.maintenance.iter().rposition(|m| m.id == id).ok_or(StoreError::NotFound)?;
            let m = &mut data.maintenance[at];
            if m.cancelled_at == 0 {
                m.cancelled_at = now;
                m.updates.push(Update {
                    at: now,
                    state: CANCELLED.into(),
                    body: "This maintenance has been cancelled.".into(),
                });
            }
            let out = m.clone();
            self.save(&data);
            out
        };
        self.notify(&[Notification::of_maintenance("maintenance.cancelled", &out)]);
        Ok(out)
    }

    pub fn delete_maintenance(&self, id: &str) -> Result<(), StoreError> {
        let mut data = self.write();
        let at = data.maintenance.iter().position(|m| m.id == id).ok_or(StoreError::NotFound)?;
        data.maintenance.remove(at);
        self.save(&data);
        Ok(())
    }

    pub fn create_announcement(&self, mut input: AnnouncementInput, now: i64) -> Result<Announcement, StoreError> {
        if input.message.trim().is_empty() {
            return Err(invalid("message is required"));
        }
        match input.level.as_str() {
            "" => input.level = "info".into(),
            "info" | "warning" | "critical" => {}
            _ => return Err(invalid("level must be info, warning or critical")),
        }
        if !input.link.is_empty() && !input.link.starts_with("https://") && !input.link.starts_with('/') {
            return Err(invalid("link must be https:// or a path"));
        }
        let a = Announcement {
            id: new_id(),
            message: clean(&input.message, 1000),
            level: input.level,
            link: clean(&input.link, 500),
            starts_at: input.starts_at,
            ends_at: input.ends_at,
            created_at: now,
        };
        {
            let mut data = self.write();
            data.announcements.push(a.clone());
            self.save(&data);
        }
        self.notify(&[Notification {
            event: "announcement.created".into(),
            announcement: Some(a.clone()),
            ..Default::default()
        }]);
        Ok(a)
    }

    pub fn delete_announcement(&self, id: &str) -> Result<(), StoreError> {
        let mut data = self.write();
        let at = data.announcements.iter().position(|a| a.id == id).ok_or(StoreError::NotFound)?;
        data.announcements.remove(at);
        self.save(&data);
        Ok(())
    }
}

fn load(path: &Path) -> StoreFile {
    let fields = |e: String| [("path", Value::from(path.display().to_string())), ("error", Value::from(e))];
    match std::fs::read(path) {
        Ok(data) => serde_json::from_slice(&data).unwrap_or_else(|e| {
            crate::LOG.warn("status: incidents file corrupt — starting fresh", &fields(e.to_string()));
            StoreFile::default()
        }),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                crate::LOG.warn("status: could not read incidents", &fields(e.to_string()));
            }
            StoreFile::default()
        }
    }
}
