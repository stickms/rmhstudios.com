//! The environment and the probe list (cmd/status/main.go).

use std::sync::Arc;
use std::time::Duration;

use site_svc::env::{get_csv, get_duration_ms, get_int, get_string};

use crate::Config;
use crate::model::Target;
use crate::notify::Readers;
use crate::oncall::Oncall;
use crate::prober::Tuning;
use crate::slo::SloConfig;

// Past these a target is `degraded` though it answered.
const WEBSITE_BUDGET: i64 = 4000;
const API_BUDGET: i64 = 2500;
const HUB_BUDGET: i64 = 1500;

#[derive(Default, Clone)]
pub struct ProbeUrls {
    pub website: String,
    pub ready: String,
    pub feed: String,
    pub sitemap: String,
    pub socket: String,
    pub rmhbox: String,
    pub rmhtube: String,
    /// Empty is not probed.
    pub exchange: String,
}

fn hub_url(service: &str, port_env: &str, port: &str) -> String {
    format!("http://{service}:{}/health", get_string(port_env, port))
}

/// The scheme and host of a URL, or the text without its trailing slash.
pub fn origin_of(raw: &str) -> String {
    match raw.split_once("://") {
        Some((scheme, rest)) if !scheme.is_empty() => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
            if host.is_empty() {
                raw.trim_end_matches('/').to_string()
            } else {
                format!("{}://{host}", scheme.to_lowercase())
            }
        }
        _ => raw.trim_end_matches('/').to_string(),
    }
}

/// An availability target as a fraction inside (0, 1); anything else is the fallback.
pub fn slo_target(raw: &str, fallback: f64) -> f64 {
    match raw.trim().parse::<f64>() {
        Ok(v) if v > 0.0 && v < 1.0 => v,
        _ => fallback,
    }
}

/// The targets of the Compose deployment. The database is probed when `dsn` is set.
pub fn build_targets(u: &ProbeUrls, dsn: &str, timeout: Duration) -> Vec<Target> {
    let target = |name: &str, group: &str, description: &str, url: &str, budget: i64| Target {
        name: name.into(),
        group: group.into(),
        description: description.into(),
        url: url.into(),
        degraded_after: budget,
        ..Default::default()
    };
    let public = |t: Target, expect: &str| Target { expect: expect.into(), fresh_conn: true, ..t };
    let mut out = vec![
        public(
            target("Website", "Core", "Main rmhstudios.com web app (server-rendered)", &u.website, WEBSITE_BUDGET),
            "id=\"main-content\"",
        ),
        public(
            target(
                "App readiness",
                "Core",
                "Web tier's dependencies: database connectivity and client/schema agreement",
                &u.ready,
                API_BUDGET,
            ),
            "\"status\":\"ok\"",
        ),
    ];
    if !dsn.is_empty() {
        out.push(Target {
            probe: Some(crate::db::probe(dsn, timeout)),
            ..target("Database", "Core", "PostgreSQL (direct connection, SELECT 1)", "", 0)
        });
    }
    out.push(target(
        "Realtime / Games",
        "Realtime",
        "Socket server: multiplayer games, presence",
        &u.socket,
        HUB_BUDGET,
    ));
    out.push(target("RMHbox", "Realtime", "Party-game WebSocket server", &u.rmhbox, HUB_BUDGET));
    out.push(target("RMHtube", "Realtime", "Watch-together WebSocket server", &u.rmhtube, HUB_BUDGET));
    out.push(public(
        target(
            "Content feed",
            "Content",
            "Public blog RSS — proves the database-backed render path",
            &u.feed,
            API_BUDGET,
        ),
        "<rss",
    ));
    out.push(Target {
        expect_any: vec!["<sitemapindex".into(), "<urlset".into()],
        ..public(
            target(
                "Sitemap",
                "Content",
                "Generated sitemap.xml — the discovery surface search engines read",
                &u.sitemap,
                API_BUDGET,
            ),
            "",
        )
    });
    if !u.exchange.is_empty() {
        out.push(target(
            "RMexcHange",
            "Realtime",
            "Exchange engine: markets, orders and the market-data WebSocket",
            &u.exchange,
            HUB_BUDGET,
        ));
    }
    out
}

/// The configuration of the running service, from the environment.
pub fn from_env() -> Config {
    let website = get_string("STATUS_WEBSITE_URL", "https://rmhstudios.com/");
    let mut origin = get_string("STATUS_PUBLIC_ORIGIN", "");
    if origin.is_empty() {
        origin = origin_of(&website);
    }
    let urls = ProbeUrls {
        ready: get_string("STATUS_READY_URL", &format!("{origin}/api/ready")),
        feed: get_string("STATUS_FEED_URL", &format!("{origin}/blog/rss.xml")),
        sitemap: get_string("STATUS_SITEMAP_URL", &format!("{origin}/sitemap.xml")),
        socket: get_string("STATUS_SOCKET_URL", &hub_url("socket", "SOCKET_PORT", "7001")),
        rmhbox: get_string("STATUS_RMHBOX_URL", &hub_url("rmhbox", "RMHBOX_PORT", "7676")),
        rmhtube: get_string("STATUS_RMHTUBE_URL", &hub_url("rmhtube", "RMHTUBE_PORT", "7003")),
        exchange: get_string("STATUS_EXCHANGE_URL", ""),
        website,
    };
    let tuning = Tuning {
        interval: get_int("STATUS_PROBE_INTERVAL_MS", 15_000),
        timeout: get_int("STATUS_PROBE_TIMEOUT_MS", 4000),
        bucket: get_int("STATUS_BUCKET_MS", 3_600_000),
        max_buckets: get_int("STATUS_MAX_BUCKETS", 90),
        max_days: get_int("STATUS_MAX_DAYS", 90),
        recent_cap: get_int("STATUS_RECENT_SAMPLES", 240),
        open_after: get_int("STATUS_INCIDENT_OPEN_AFTER", 4),
        close_after: get_int("STATUS_INCIDENT_CLOSE_AFTER", 2),
        ..Tuning::default()
    };
    let timeout = Duration::from_millis(if tuning.timeout > 0 { tuning.timeout as u64 } else { 4000 });
    let dsn = std::env::var("DATABASE_URL").unwrap_or_default();
    let mut readers = Readers::default();
    if !dsn.is_empty() {
        readers.puzzles_ready_for = Some(crate::db::puzzles_ready_for(&dsn, timeout));
        if let Some(schema) = crate::db::pgboss_schema(&std::env::var("PGBOSS_SCHEMA").unwrap_or_default()) {
            readers.job_last_success = Some(crate::db::job_freshness(&dsn, &schema, timeout));
            readers.discord_gateway = Some(crate::db::discord_heartbeat(&dsn, &schema, timeout));
        }
    }
    let fraction = std::env::var("STATUS_SLO_TARGET").unwrap_or_default();
    Config {
        targets: build_targets(&urls, &dsn, timeout),
        tuning,
        history_path: Some(crate::persist::resolve_history_path(&get_string("STATUS_DATA_DIR", ""))),
        slo: SloConfig {
            target: slo_target(&fraction, 0.999),
            fast_window: get_duration_ms("STATUS_SLO_FAST_WINDOW", 3_600_000),
            slow_window: get_duration_ms("STATUS_SLO_SLOW_WINDOW", 6 * 3_600_000),
            budget_window: get_duration_ms("STATUS_SLO_BUDGET_WINDOW", 720 * 3_600_000),
        },
        cache_ttl: Duration::from_millis(get_duration_ms("STATUS_RESPONSE_CACHE_TTL", 2000).max(0) as u64),
        page_url: get_string("STATUS_PAGE_URL", "https://status.rmhstudios.com"),
        page_name: get_string("STATUS_PAGE_NAME", "RMH Studios"),
        admin_token: get_string("STATUS_ADMIN_TOKEN", ""),
        webhook_urls: get_csv("STATUS_WEBHOOK_URLS"),
        webhook_secret: get_string("STATUS_WEBHOOK_SECRET", ""),
        oncall: Oncall::new(&get_string("ONCALL_URL", ""), &get_string("ONCALL_SIGNING_SECRET", "")).map(Arc::new),
        readers,
        announcement: get_string("STATUS_ANNOUNCEMENT", ""),
        announcement_level: get_string("STATUS_ANNOUNCEMENT_LEVEL", "info"),
        announcement_link: get_string("STATUS_ANNOUNCEMENT_LINK", ""),
    }
}
