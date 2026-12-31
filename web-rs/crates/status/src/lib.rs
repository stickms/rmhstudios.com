//! The status page (docs/status-page.md), the Rust twin of go-services/internal/status: it probes every surface of
//! the platform, keeps the history, and serves the dashboard, the incident record and the APIs. Each module names the
//! Go file it follows.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use site_svc::gotime;

pub mod api;
pub mod assets;
pub mod charts;
pub mod config;
pub mod db;
pub mod diag;
pub mod field;
pub mod fmt;
pub mod gofmt;
pub mod home;
pub mod model;
pub mod notify;
pub mod oncall;
pub mod pages;
pub mod persist;
pub mod probe;
pub mod prober;
pub mod slo;
pub mod station;
pub mod store;
pub mod text;
pub mod view;
pub mod web;

use model::Target;
use notify::{Heartbeater, OncallNotifier, Readers, Webhooks, WorkerWatch};
use oncall::Oncall;
use prober::{Prober, Tuning};
use slo::SloConfig;
use store::{Notification, Notifier, Store};
use view::{SelfStats, View, round1};

pub const LOG: site_svc::log::Logger = site_svc::log::Logger("status");

static CLOCK: AtomicI64 = AtomicI64::new(0);

/// Unix milliseconds; a test may hold it still.
pub fn now() -> i64 {
    match CLOCK.load(Ordering::Relaxed) {
        0 => gotime::unix_ms(),
        held => held,
    }
}

/// Holds [`now`] still, or lets it go with 0.
pub fn hold_clock(at: i64) {
    CLOCK.store(at, Ordering::Relaxed);
}

/// What the service runs by; zero and empty take the defaults.
#[derive(Default)]
pub struct Config {
    pub targets: Vec<Target>,
    pub tuning: Tuning,
    /// Saving is on when set.
    pub history_path: Option<std::path::PathBuf>,
    pub slo: SloConfig,
    /// Zero turns the response cache off.
    pub cache_ttl: Duration,
    pub page_url: String,
    pub page_name: String,
    /// Empty turns the write API off.
    pub admin_token: String,
    pub webhook_urls: Vec<String>,
    pub webhook_secret: String,
    pub oncall: Option<Arc<Oncall>>,
    pub readers: Readers,
    pub announcement: String,
    pub announcement_level: String,
    pub announcement_link: String,
}

pub struct Service {
    pub cfg: Config,
    pub prober: Arc<Prober>,
    pub store: Arc<Store>,
    pub webhooks: Option<Arc<Webhooks>>,
    pub oncall: Option<Arc<OncallNotifier>>,
    pub heartbeat: Option<Heartbeater>,
    pub diag: Arc<diag::Diagnoser>,
    pub started_at: i64,
    pub cache: Option<web::Cache>,
}

impl Service {
    pub fn new(mut cfg: Config) -> Service {
        if cfg.page_name.is_empty() {
            cfg.page_name = "RMH Studios".into();
        }
        cfg.page_url = cfg.page_url.trim_end_matches('/').to_string();
        let d = Tuning::default();
        let t = &mut cfg.tuning;
        for (value, fallback) in [
            (&mut t.timeout, d.timeout),
            (&mut t.bucket, d.bucket),
            (&mut t.max_buckets, d.max_buckets),
            (&mut t.interval, d.interval),
            (&mut t.max_days, d.max_days),
            (&mut t.recent_cap, d.recent_cap),
            (&mut t.open_after, d.open_after),
            (&mut t.close_after, d.close_after),
        ] {
            if *value <= 0 {
                *value = fallback;
            }
        }
        let mut prober = Prober::new(cfg.targets.clone(), cfg.tuning);
        if let Some(path) = &cfg.history_path {
            prober.enable_persistence(path);
        }
        let webhooks = Webhooks::new(&cfg.webhook_urls, &cfg.webhook_secret, &cfg.page_url).map(Arc::new);
        let oncall = cfg.oncall.clone().map(|c| Arc::new(OncallNotifier::new(c, &cfg.page_url)));
        let notifier: Option<Notifier> = (webhooks.is_some() || oncall.is_some()).then(|| {
            let (w, o) = (webhooks.clone(), oncall.clone());
            Arc::new(move |note: &Notification| {
                if let Some(w) = &w {
                    w.notify(note);
                }
                if let Some(o) = &o {
                    o.notify(note);
                }
            }) as Notifier
        });
        let store_path = cfg
            .history_path
            .as_ref()
            .map(|p| p.parent().unwrap_or(std::path::Path::new(".")).join(persist::INCIDENTS_FILE));
        let store = Arc::new(Store::new(&cfg.targets, store_path, notifier));
        store.set_static_announcement(&cfg.announcement, &cfg.announcement_level, &cfg.announcement_link);

        let s = store.clone();
        prober.in_maintenance = Some(Box::new(move |name, at| s.in_maintenance(name, at)));
        let s = store.clone();
        prober.on_events = Some(Box::new(move |events| s.handle_events(events)));
        let prober = Arc::new(prober);

        let started_at = now();
        let diag = Arc::new(diag::Diagnoser::new(prober.clone(), started_at));
        if let Some(o) = &oncall {
            let _ = o.diag.set(diag.clone());
        }
        let heartbeat = cfg.oncall.clone().map(Heartbeater::new);
        let cache = (!cfg.cache_ttl.is_zero()).then(|| web::Cache::new(cfg.cache_ttl));
        Service { cfg, prober, store, webhooks, oncall, heartbeat, diag, started_at, cache }
    }

    /// Changes whenever the probes' results or the incident record do.
    pub fn state_version(&self) -> u64 {
        ((self.prober.cycles() as u64) << 32) ^ self.store.version()
    }

    fn self_stats(&self, now: i64) -> SelfStats {
        let p = &self.prober;
        let state = p.read();
        let micros = |d: Duration| d.as_micros() as f64 / 1000.0;
        let stamp = |at: i64| if at == 0 { String::new() } else { gotime::iso(at) };
        SelfStats {
            started_at: gotime::iso(self.started_at),
            uptime_sec: (now - self.started_at) / 1000,
            cycles: state.cycles,
            last_cycle_ms: round1(micros(state.last_cycle)),
            avg_cycle_ms: if state.cycles > 0 { round1(micros(state.total_cycle) / state.cycles as f64) } else { 0.0 },
            last_cycle_at: stamp(state.last_cycle_at),
            interval_sec: p.cfg.interval as f64 / 1000.0,
            timeout_sec: p.cfg.timeout as f64 / 1000.0,
            targets: p.targets.len() as i64,
            goroutines: diag::tasks(),
            heap_mb: round1(diag::resident() as f64 / f64::from(1 << 20)),
            go_version: diag::RUNTIME.into(),
            last_save_at: stamp(state.last_save_at),
            last_save_err: state.last_save_err.clone(),
            persistence: state.history_path.is_some(),
            bucket_sec: p.cfg.bucket as f64 / 1000.0,
            max_buckets: p.cfg.max_buckets,
            max_days: p.cfg.max_days,
            recent_cap: p.cfg.recent_cap,
            notifiers: self.webhooks.as_ref().map_or(0, |w| w.urls.len() as i64),
            admin_enabled: !self.cfg.admin_token.is_empty(),
        }
    }

    /// The page model at `now`.
    pub fn view(&self, now: i64) -> View {
        let mut v = view::build(&self.prober, &self.store, view::Built { now, slo: self.cfg.slo });
        v.me = self.self_stats(now);
        v
    }

    async fn cycle(&self) {
        self.prober.probe_once().await;
        self.store.tick(gotime::unix_ms());
        self.diag.sample(gotime::unix_ms());
        // Checked in only after a whole cycle, so a stuck prober goes silent and the watchdog pages.
        if let Some(h) = &self.heartbeat {
            h.after_cycle(gotime::unix_ms());
        }
    }

    /// Probes at once and then at every interval, with the deliveries and the worker watch beside it.
    pub fn start(self: &Arc<Self>) {
        if let Some(w) = self.webhooks.clone() {
            tokio::spawn(async move { w.run().await });
        }
        if let Some(o) = self.oncall.clone() {
            tokio::spawn(async move { o.run().await });
        }
        if let Some(watch) = self.cfg.oncall.clone().and_then(|c| WorkerWatch::new(c, self.cfg.readers.clone())) {
            tokio::spawn(watch.run());
        }
        let s = self.clone();
        tokio::spawn(async move {
            s.cycle().await;
            let every = Duration::from_millis(s.cfg.tuning.interval as u64);
            let mut ticker = tokio::time::interval(every);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            ticker.tick().await;
            loop {
                ticker.tick().await;
                s.cycle().await;
            }
        });
    }
}
