//! Probes every target, keeps each one's history (track.go) and saves it (persist.go).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use serde_json::Value;
use site_svc::client::Client;
use site_svc::gotime;

use crate::model::{Bucket, Counters, ProbeDetail, Sample, ServiceStatus, Status, Target};
use crate::persist::{self, Extended};
use crate::store::{Event, EventKind, truncate};

pub const DAY_MS: i64 = 86_400_000;
/// "Not yet checked".
pub const EPOCH: &str = "1970-01-01T00:00:00.000Z";
const MAX_CHANGES: usize = 64;

#[derive(Clone, Default)]
pub struct History {
    pub last: ServiceStatus,
    pub buckets: Vec<Bucket>,
    pub daily: Vec<Bucket>,
    pub recent: Vec<Sample>,
    pub detail: ProbeDetail,
    pub ctr: Counters,
}

pub fn floor_to(ms: i64, step: i64) -> i64 {
    if step <= 0 { ms } else { (ms / step) * step }
}

fn keep_last<T>(list: &mut Vec<T>, max: usize) {
    if list.len() > max {
        list.drain(..list.len() - max);
    }
}

fn upsert(buckets: &mut Vec<Bucket>, start: i64, max: i64, ss: &ServiceStatus, in_maint: bool) {
    if buckets.last().is_none_or(|b| b.t != start) {
        buckets.push(Bucket { t: start, ..Default::default() });
        if max > 0 {
            keep_last(buckets, max as usize);
        }
    }
    let Some(cur) = buckets.last_mut() else { return };
    if in_maint {
        cur.maint += 1;
    } else {
        match ss.status {
            Status::Up => cur.up += 1,
            Status::Degraded => cur.degraded += 1,
            Status::Down => cur.down += 1,
            _ => {}
        }
    }
    if let Some(ms) = ss.latency_ms {
        cur.add_latency(ms);
    }
}

/// Daily buckets rebuilt from hourly ones, for a first start beside an old history.
pub fn rollup_daily(hourly: &[Bucket]) -> Vec<Bucket> {
    let mut out: Vec<Bucket> = Vec::new();
    for b in hourly {
        let day = floor_to(b.t, DAY_MS);
        if out.last().is_none_or(|l| l.t != day) {
            out.push(Bucket { t: day, ..Default::default() });
        }
        if let Some(last) = out.last_mut() {
            last.merge(b);
        }
    }
    out
}

/// The numbers of the prober, set before it starts. Times are in milliseconds.
#[derive(Clone, Copy)]
pub struct Tuning {
    pub timeout: i64,
    pub bucket: i64,
    pub max_buckets: i64,
    pub interval: i64,
    pub max_days: i64,
    pub recent_cap: i64,
    pub open_after: i64,
    pub close_after: i64,
    pub ext_save_every: i64,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            timeout: 4000,
            bucket: 3_600_000,
            max_buckets: 90,
            interval: 15_000,
            max_days: 90,
            recent_cap: 240,
            open_after: 2,
            close_after: 2,
            ext_save_every: 60_000,
        }
    }
}

impl History {
    /// Folds one result in, and says what it means for incidents.
    pub fn record(&mut self, cfg: &Tuning, ss: ServiceStatus, pd: ProbeDetail, now: i64, maint: bool) -> Option<Event> {
        self.last = ss.clone();
        let (kind, code, category) = (pd.kind.clone(), pd.code, pd.category.clone());
        self.detail = pd;
        // "Not configured" is never recorded.
        if ss.status == Status::Unknown {
            return None;
        }
        let c = &mut self.ctr;
        c.checks += 1;
        if c.first_seen_at == 0 {
            c.first_seen_at = now;
        }
        if kind == "http" {
            let class = if code < 100 { "none".to_string() } else { format!("{}xx", code / 100) };
            *c.codes.entry(class).or_default() += 1;
        }
        if !category.is_empty() {
            *c.errors.entry(category.clone()).or_default() += 1;
        }
        let in_maint = maint && ss.status != Status::Up;
        upsert(&mut self.buckets, floor_to(now, cfg.bucket), cfg.max_buckets, &ss, in_maint);
        upsert(&mut self.daily, floor_to(now, DAY_MS), cfg.max_days, &ss, in_maint);

        let mut sample = Sample {
            t: now,
            s: ss.status,
            l: ss.latency_ms,
            c: code,
            e: category.clone(),
            m: in_maint,
            d: String::new(),
        };
        if ss.status != Status::Up {
            sample.d = truncate(&ss.detail, 160);
        }
        self.recent.push(sample);
        if cfg.recent_cap > 0 {
            keep_last(&mut self.recent, cfg.recent_cap as usize);
        }

        if !c.last_status.is_unset() && c.last_status != ss.status {
            c.last_change_at = now;
            c.changes.push(now);
            keep_last(&mut c.changes, MAX_CHANGES);
        }
        c.last_status = ss.status;
        if in_maint {
            return None;
        }
        let event = |kind, status, at, detail: String, category: String, checks| Event {
            kind,
            service: ss.name.clone(),
            group: ss.group.clone(),
            status,
            detail,
            category,
            at,
            now,
            checks,
        };
        if ss.status == Status::Up {
            c.last_up_at = now;
            if c.consec_fail > 0 && c.consec_fail < cfg.open_after {
                c.blips += 1;
            }
            if c.consec_up == 0 {
                c.up_streak_start = now;
            }
            c.consec_up += 1;
            c.consec_fail = 0;
            return (c.consec_up == cfg.close_after)
                .then(|| event(EventKind::Recovered, Status::Up, c.up_streak_start, String::new(), String::new(), 0));
        }
        c.last_fail_at = now;
        c.last_fail_text = truncate(&ss.detail, 160);
        if c.consec_fail == 0 {
            c.fail_streak_start = now;
        }
        c.consec_fail += 1;
        c.consec_up = 0;
        let kind = match c.consec_fail.cmp(&cfg.open_after) {
            std::cmp::Ordering::Equal => EventKind::Failing,
            std::cmp::Ordering::Greater => EventKind::StillFailing,
            std::cmp::Ordering::Less => return None,
        };
        Some(event(kind, ss.status, c.fail_streak_start, ss.detail.clone(), category, c.consec_fail))
    }
}

#[derive(Default)]
pub struct State {
    /// One to a target, in the targets' order.
    pub hist: Vec<History>,
    pub cycles: i64,
    pub last_cycle: Duration,
    pub total_cycle: Duration,
    pub last_cycle_at: i64,
    pub history_path: Option<PathBuf>,
    ext_path: Option<PathBuf>,
    last_ext_save: i64,
    pub last_save_at: i64,
    pub last_save_err: String,
}

type InMaintenance = Box<dyn Fn(&str, i64) -> bool + Send + Sync>;
type OnEvents = Box<dyn Fn(&[Event]) + Send + Sync>;

pub struct Prober {
    pub targets: Vec<Target>,
    pub cfg: Tuning,
    pub state: RwLock<State>,
    pub in_maintenance: Option<InMaintenance>,
    pub on_events: Option<OnEvents>,
    kept: Arc<Client>,
}

impl Prober {
    pub fn new(targets: Vec<Target>, cfg: Tuning) -> Prober {
        let hist = targets
            .iter()
            .map(|t| History {
                last: ServiceStatus {
                    name: t.name.clone(),
                    description: t.description.clone(),
                    group: t.group.clone(),
                    status: Status::Unknown,
                    detail: "Not checked yet".into(),
                    checked_at: EPOCH.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .collect();
        Prober {
            targets,
            cfg,
            state: RwLock::new(State { hist, ..Default::default() }),
            in_maintenance: None,
            on_events: None,
            kept: Arc::new(Client::new()),
        }
    }

    pub fn read(&self) -> std::sync::RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn write(&self) -> std::sync::RwLockWriteGuard<'_, State> {
        self.state.write().unwrap_or_else(|e| e.into_inner())
    }

    pub fn cycles(&self) -> i64 {
        self.read().cycles
    }

    /// One probe of every target at once, then the record of them.
    pub async fn probe_once(&self) {
        let start = Instant::now();
        let fresh = Arc::new(Client::new());
        let tasks: Vec<_> = self
            .targets
            .iter()
            .map(|t| {
                let (t, timeout) = (t.clone(), self.cfg.timeout);
                let client = if t.fresh_conn { fresh.clone() } else { self.kept.clone() };
                tokio::spawn(async move {
                    if t.probe.is_some() {
                        crate::probe::custom(&t).await
                    } else {
                        crate::probe::probe(&client, &t, timeout).await
                    }
                })
            })
            .collect();
        let mut results = Vec::with_capacity(tasks.len());
        for task in tasks {
            results.push(task.await.ok());
        }
        self.apply(results, gotime::unix_ms(), start.elapsed());
    }

    pub fn apply(&self, results: Vec<Option<(ServiceStatus, ProbeDetail)>>, now: i64, took: Duration) {
        // Asked before the lock: the answer comes from the incident store, which has its own.
        let maint: Vec<bool> =
            self.targets.iter().map(|t| self.in_maintenance.as_ref().is_some_and(|f| f(&t.name, now))).collect();
        let mut events = Vec::new();
        {
            let mut state = self.write();
            for (i, result) in results.into_iter().enumerate() {
                let (Some((ss, pd)), Some(h)) = (result, state.hist.get_mut(i)) else { continue };
                events.extend(h.record(&self.cfg, ss, pd, now, maint[i]));
            }
            state.cycles += 1;
            state.last_cycle = took;
            state.total_cycle += took;
            state.last_cycle_at = now;
            if state.history_path.is_some() {
                self.save_history_locked(&mut state);
                if state.ext_path.is_some() && now - state.last_ext_save >= self.cfg.ext_save_every {
                    self.save_extended_locked(&mut state);
                    state.last_ext_save = now;
                }
            }
        }
        if let Some(f) = &self.on_events
            && !events.is_empty()
        {
            f(&events);
        }
    }

    /// The Node-compatible view of now.
    pub fn snapshot(&self) -> Vec<ServiceStatus> {
        self.read()
            .hist
            .iter()
            .map(|h| {
                let mut ss = h.last.clone();
                let (up, all) = h.buckets.iter().fold((0, 0), |(u, a), b| (u + b.up, a + b.total()));
                if all > 0 {
                    ss.uptime_pct = Some(up as f64 / all as f64 * 100.0);
                }
                ss
            })
            .collect()
    }

    pub fn slo(&self, cfg: crate::slo::SloConfig, now: i64) -> crate::slo::SloReport {
        let state = self.read();
        let services: Vec<(&Target, &[Bucket])> =
            self.targets.iter().zip(&state.hist).map(|(t, h)| (t, h.buckets.as_slice())).collect();
        crate::slo::report(cfg, now, self.cfg.bucket, self.cfg.max_buckets, &services)
    }

    /// Turns saving on and reads what is already there.
    pub fn enable_persistence(&self, path: &Path) {
        let ext = path.parent().unwrap_or(Path::new(".")).join(persist::EXTENDED_FILE);
        {
            let mut state = self.write();
            state.history_path = Some(path.to_path_buf());
            state.ext_path = Some(ext.clone());
        }
        self.load_history(path);
        self.load_extended(&ext);
    }

    fn load_history(&self, path: &Path) {
        let fields = |e: String| [("path", Value::from(path.display().to_string())), ("error", Value::from(e))];
        let data = match std::fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    crate::LOG.warn("status: could not read history — starting fresh", &fields(e.to_string()));
                }
                return;
            }
        };
        let mut stored: HashMap<String, Option<Vec<Bucket>>> = match serde_json::from_slice(&data) {
            Ok(s) => s,
            Err(e) => {
                crate::LOG.warn("status: history file corrupt — starting fresh", &fields(e.to_string()));
                return;
            }
        };
        let mut loaded = 0;
        let mut state = self.write();
        for (t, h) in self.targets.iter().zip(&mut state.hist) {
            if let Some(buckets) = stored.remove(&t.name) {
                h.buckets = buckets.unwrap_or_default();
                keep_last(&mut h.buckets, self.cfg.max_buckets.max(0) as usize);
                loaded += 1;
            }
        }
        crate::LOG.info(
            "status: loaded uptime history",
            &[("services", loaded.into()), ("path", path.display().to_string().into())],
        );
    }

    fn load_extended(&self, path: &Path) {
        let fields = |e: String| [("path", Value::from(path.display().to_string())), ("error", Value::from(e))];
        let mut st = Extended::default();
        match std::fs::read(path) {
            Ok(data) => match serde_json::from_slice(&data) {
                Ok(s) => st = s,
                Err(e) => crate::LOG.warn("status: extended history corrupt — rebuilding", &fields(e.to_string())),
            },
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                crate::LOG.warn("status: could not read extended history", &fields(e.to_string()));
            }
            Err(_) => {}
        }
        let mut state = self.write();
        for (t, h) in self.targets.iter().zip(&mut state.hist) {
            match st.daily.remove(&t.name).flatten() {
                Some(mut d) if !d.is_empty() => {
                    keep_last(&mut d, self.cfg.max_days.max(0) as usize);
                    h.daily = d;
                }
                _ if !h.buckets.is_empty() => h.daily = rollup_daily(&h.buckets),
                _ => {}
            }
            if let Some(r) = st.recent.remove(&t.name) {
                h.recent = r.unwrap_or_default();
                if self.cfg.recent_cap > 0 {
                    keep_last(&mut h.recent, self.cfg.recent_cap as usize);
                }
            }
            if let Some(c) = st.counters.remove(&t.name).flatten() {
                h.ctr = c;
            }
        }
    }

    fn save_extended_locked(&self, state: &mut State) {
        let Some(path) = state.ext_path.clone() else { return };
        let mut st = Extended { version: 1, ..Default::default() };
        for (t, h) in self.targets.iter().zip(&state.hist) {
            st.daily.insert(t.name.clone(), (!h.daily.is_empty()).then(|| h.daily.clone()));
            st.recent.insert(t.name.clone(), (!h.recent.is_empty()).then(|| h.recent.clone()));
            st.counters.insert(t.name.clone(), Some(h.ctr.clone()));
        }
        if let Err(e) = persist::write_atomic(&path, &crate::gofmt::marshal(&st)) {
            state.last_save_err = e.to_string();
            crate::LOG.warn(
                "status: could not persist extended history",
                &[("path", path.display().to_string().into()), ("error", e.to_string().into())],
            );
        }
    }

    fn save_history_locked(&self, state: &mut State) {
        let Some(path) = state.history_path.clone() else { return };
        let obj: BTreeMap<&str, &Vec<Bucket>> = self
            .targets
            .iter()
            .zip(&state.hist)
            .filter(|(_, h)| !h.buckets.is_empty())
            .map(|(t, h)| (t.name.as_str(), &h.buckets))
            .collect();
        let saved = persist::write_atomic(&path, &crate::gofmt::marshal(&obj));
        match saved {
            Ok(()) => {
                state.last_save_at = gotime::unix_ms();
                state.last_save_err.clear();
            }
            Err(e) => {
                state.last_save_err = e.to_string();
                crate::LOG.warn(
                    "status: could not persist history",
                    &[("path", path.display().to_string().into()), ("error", e.to_string().into())],
                );
            }
        }
    }

    /// The last save, on shutdown.
    pub fn save(&self) {
        let mut state = self.write();
        if state.history_path.is_some() {
            self.save_history_locked(&mut state);
            self.save_extended_locked(&mut state);
        }
    }
}
