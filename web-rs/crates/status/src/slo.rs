//! Error budgets and two-window burn rates (slo.go).

use serde::Serialize;
use site_svc::gotime;

use crate::model::{Bucket, Target};

pub const FAST_BURN: f64 = 14.4;
pub const SLOW_BURN: f64 = 6.0;

/// Both windows must agree.
pub fn should_page(fast: f64, slow: f64) -> bool {
    fast > FAST_BURN && slow > SLOW_BURN
}

/// The windows are in milliseconds.
#[derive(Clone, Copy, Default)]
pub struct SloConfig {
    pub target: f64,
    pub fast_window: i64,
    pub slow_window: i64,
    pub budget_window: i64,
}

impl SloConfig {
    pub fn normalise(mut self) -> Self {
        if self.target <= 0.0 || self.target >= 1.0 {
            self.target = 0.999;
        }
        if self.fast_window <= 0 {
            self.fast_window = 3_600_000;
        }
        if self.slow_window <= 0 {
            self.slow_window = 6 * 3_600_000;
        }
        if self.budget_window <= 0 {
            self.budget_window = 30 * 86_400_000;
        }
        self
    }
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSlo {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    pub burn_fast: f64,
    pub burn_slow: f64,
    pub fast_samples: i64,
    pub slow_samples: i64,
    pub budget_remaining: f64,
    pub budget_samples: i64,
    pub page: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SloReport {
    pub target: f64,
    pub error_budget: f64,
    pub fast_window: String,
    pub slow_window: String,
    pub budget_window: String,
    pub page: bool,
    pub worst_remaining: f64,
    pub services: Vec<ServiceSlo>,
    pub generated_at: String,
}

/// `(bad, all)` over the buckets that overlap the trailing window.
pub fn window(buckets: &[Bucket], bucket_ms: i64, now: i64, w: i64) -> (i64, i64) {
    if bucket_ms <= 0 {
        return (0, 0);
    }
    let cutoff = now - w;
    buckets
        .iter()
        .filter(|b| b.t + bucket_ms > cutoff)
        .fold((0, 0), |(bad, all), b| (bad + b.failed(), all + b.total()))
}

pub fn burn_rate(bad: i64, all: i64, budget: f64) -> f64 {
    if all == 0 || budget <= 0.0 { 0.0 } else { (bad as f64 / all as f64) / budget }
}

pub fn remaining_budget(bad: i64, all: i64, budget: f64) -> f64 {
    if all == 0 || budget <= 0.0 {
        return 1.0;
    }
    let consumed = (bad as f64 / all as f64) / budget;
    (1.0 - consumed).clamp(0.0, 1.0)
}

/// "1h", "6h", "30d".
pub fn short_duration(ms: i64) -> String {
    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;
    if ms >= DAY && ms % DAY == 0 {
        format!("{}d", ms / DAY)
    } else if ms >= HOUR && ms % HOUR == 0 {
        format!("{}h", ms / HOUR)
    } else if ms >= 60_000 {
        format!("{}m", ms / 60_000)
    } else {
        format!("{}s", ms / 1000)
    }
}

pub fn report(
    cfg: SloConfig,
    now: i64,
    bucket_ms: i64,
    max_buckets: i64,
    services: &[(&Target, &[Bucket])],
) -> SloReport {
    let cfg = cfg.normalise();
    let retained = max_buckets * bucket_ms;
    let budget_window = if retained > 0 && retained < cfg.budget_window { retained } else { cfg.budget_window };
    let budget = 1.0 - cfg.target;
    let mut out = SloReport {
        target: cfg.target,
        error_budget: budget,
        fast_window: short_duration(cfg.fast_window),
        slow_window: short_duration(cfg.slow_window),
        budget_window: short_duration(budget_window),
        worst_remaining: 1.0,
        generated_at: gotime::iso(now),
        ..Default::default()
    };
    for (t, buckets) in services {
        let (fast_bad, fast_all) = window(buckets, bucket_ms, now, cfg.fast_window);
        let (slow_bad, slow_all) = window(buckets, bucket_ms, now, cfg.slow_window);
        let (bad, all) = window(buckets, bucket_ms, now, budget_window);
        let burn_fast = burn_rate(fast_bad, fast_all, budget);
        let burn_slow = burn_rate(slow_bad, slow_all, budget);
        let svc = ServiceSlo {
            name: t.name.clone(),
            group: t.group.clone(),
            burn_fast,
            burn_slow,
            fast_samples: fast_all,
            slow_samples: slow_all,
            budget_samples: all,
            budget_remaining: remaining_budget(bad, all, budget),
            page: should_page(burn_fast, burn_slow),
        };
        out.page |= svc.page;
        out.worst_remaining = out.worst_remaining.min(svc.budget_remaining);
        out.services.push(svc);
    }
    // Worst first.
    out.services.sort_by(|a, b| a.budget_remaining.total_cmp(&b.budget_remaining));
    out
}
