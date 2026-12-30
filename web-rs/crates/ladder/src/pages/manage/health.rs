//! /rmhladder/health (`app/routes/rmhladder/health.tsx`), for staff.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::address::Address;
use site_ui::dates::Moment;
use site_ui::i18n::use_t;
use site_ui::pages::{Answers, Drawn};

use super::kit::{ago, badge, said};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Loaded {
    stale: Vec<Source>,
    runs: Vec<Run>,
    open_review_tasks: usize,
    resume_readiness: Readiness,
    alerts: Vec<Alert>,
}

#[derive(Deserialize)]
struct Readiness {
    ready: bool,
    #[serde(default)]
    missing: Vec<String>,
}

#[derive(Deserialize)]
struct Alert {
    code: String,
    severity: String,
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    company_id: String,
    platform: String,
    last_success_at: Option<String>,
    last_attempt_at: Option<String>,
    consecutive_failures: Option<usize>,
    company: Option<Company>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    discovered_count: i64,
    new_count: i64,
    verified_count: i64,
    expired_count: i64,
    error_count: i64,
    trigger: String,
    #[serde(default)]
    errors: Vec<Error>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Error {
    error_class: String,
    message: String,
}

fn duration(start: Option<&str>, end: Option<&str>) -> String {
    match (start.and_then(Moment::read), end.and_then(Moment::read)) {
        (Some(start), Some(end)) => format!("{:.1}s", (end.ms() - start.ms()) as f64 / 1000.0),
        _ => "—".into(),
    }
}

const PANEL: &str = "space-y-3 py-5 sm:py-5";
const ROW: &str = "flex flex-wrap items-center gap-x-4 gap-y-2 py-3 text-sm";
const HINT: &str = "text-sm text-site-text-muted";

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(true)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let open = data.open_review_tasks;
    let alerts = if data.alerts.is_empty() {
        view! { <p class=HINT>{t.s("ladder.health.healthy", "No active alerts — the pipeline is healthy.")}</p> }
            .into_any()
    } else {
        let rows = data
            .alerts
            .into_iter()
            .map(|a| {
                let variant = if a.severity == "high" { "danger" } else { "warning" };
                view! {
                    <li class=ROW>
                        {badge(variant, None, a.severity)}
                        <span class="rl-mono">{a.code}</span>
                        <span>{a.message}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-site-border">{rows}</ul> }.into_any()
    };
    let resume = if data.resume_readiness.ready {
        view! { <p class=HINT>{t.s("ladder.health.resumeReady", "Object storage and encryption key are configured.")}</p> }.into_any()
    } else {
        let rows = data
            .resume_readiness
            .missing
            .into_iter()
            .map(|item| {
                view! {
                    <li class=ROW>
                        <span class="rl-mono">{t.with("ladder.health.missing", "missing: {{item}}", &[("item", &item)])}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-site-border">{rows}</ul> }.into_any()
    };
    let silent = if data.stale.is_empty() {
        view! { <p class=HINT>{t.s("ladder.health.allOk", "Every active source has succeeded within the last eight hours.")}</p> }.into_any()
    } else {
        let rows = data
            .stale
            .into_iter()
            .map(|s| {
                let name = s.company.and_then(|c| c.name).unwrap_or(s.company_id);
                let ok = match &s.last_success_at {
                    Some(at) => said(t.s("ladder.health.lastOk", "last ok {{ago}}"), Some(at)).into_any(),
                    None => t.s("ladder.health.neverSucceeded", "never succeeded").into_any(),
                };
                let tried = match &s.last_attempt_at {
                    Some(at) => said(t.s("ladder.health.lastTried", "last tried {{ago}}"), Some(at)).into_any(),
                    None => t.s("ladder.health.neverAttempted", "never attempted").into_any(),
                };
                let failures = t.count(
                    "ladder.health.failures",
                    "{{count}} consecutive failure",
                    "{{count}} consecutive failures",
                    s.consecutive_failures.unwrap_or(0),
                );
                view! {
                    <li class=ROW>
                        <span class="min-w-44 font-semibold">{name}</span>
                        {badge("default", None, s.platform)}
                        <span class="rl-mono">{ok}</span>
                        <span class="rl-mono">{tried}</span>
                        <span class="rl-mono">{failures}</span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="divide-y divide-site-border">{rows}</ul> }.into_any()
    };
    let no_runs = data.runs.is_empty();
    let mut folded = Vec::new();
    let runs = data
        .runs
        .into_iter()
        .map(|run| {
            let count = run.errors.len();
            let show = (count > 0).then(|| {
                let label = t.count("ladder.health.showErrors", "{{count}} error", "{{count}} errors", count);
                view! {
                    <button type="button" data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn" aria-expanded="false" data-act="expand" data-value=run.id.clone() data-hide=t.s("ladder.health.hideErrors", "Hide errors") data-show=label.clone() data-k=["expand:", &run.id].concat()>
                        <span class="contents">{label.clone()}</span>
                    </button>
                }
            });
            if count > 0 {
                let errors = run
                    .errors
                    .iter()
                    .map(|e| view! { <li class="rl-mono">{format!("[{}] {}", e.error_class, e.message)}</li> })
                    .collect_view();
                folded.push(view! {
                    <template data-detail=run.id.clone()>
                        <tr class="rl-run-errors">
                            <td colspan="9">
                                <ul>{errors}</ul>
                            </td>
                        </tr>
                    </template>
                });
            }
            view! {
                <tr>
                    <td class="rl-mono">{ago(run.started_at.as_deref())}</td>
                    <td class="rl-mono">{duration(run.started_at.as_deref(), run.finished_at.as_deref())}</td>
                    <td class="rl-mono">{run.discovered_count}</td>
                    <td class="rl-mono">{run.new_count}</td>
                    <td class="rl-mono">{run.verified_count}</td>
                    <td class="rl-mono">{run.expired_count}</td>
                    <td class="rl-mono">{run.error_count}</td>
                    <td>{badge("default", None, run.trigger)}</td>
                    <td>{show}</td>
                </tr>
            }
        })
        .collect_view();
    let heading = |key: &'static str, english: &'static str| view! { <th scope="col">{t.s(key, english)}</th> };
    let body = view! {
        <div class="space-y-4" data-ladder-manage="health">
            <div>
                <a data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn min-h-11" href="/rmhladder/review">
                    {t.with("ladder.health.reviewQueue", "Review queue · {{count}} open", &[("count", &open)])}
                </a>
            </div>
            <section class=PANEL aria-labelledby="rl-health-alerts">
                <h2 id="rl-health-alerts" class="site-section-label">{t.s("ladder.health.alerts", "Health alerts")}</h2>
                {alerts}
            </section>
            <section class=PANEL aria-labelledby="rl-health-resume">
                <h2 id="rl-health-resume" class="site-section-label">{t.s("ladder.health.resume", "Resume subsystem")}</h2>
                {resume}
            </section>
            <section class=PANEL aria-labelledby="rl-health-silent">
                <h2 id="rl-health-silent" class="site-section-label">{t.s("ladder.health.silent", "Silent for two scrape cycles (8h)")}</h2>
                {silent}
            </section>
            <section class="space-y-3" aria-labelledby="rl-health-runs">
                <h2 id="rl-health-runs" class="site-section-label">{t.s("ladder.health.runs", "Scrape runs")}</h2>
                <table class="rl-jobs-table rl-runs-table rounded-site">
                    <thead>
                        <tr>
                            {heading("ladder.health.started", "Started")}
                            {heading("ladder.health.duration", "Duration")}
                            {heading("ladder.health.found", "Found")}
                            {heading("ladder.health.new", "New")}
                            {heading("ladder.health.verified", "Verified")}
                            {heading("ladder.health.expired", "Expired")}
                            {heading("ladder.health.errors", "Errors")}
                            {heading("ladder.health.trigger", "Trigger")}
                            <th scope="col">
                                <span class="rl-visually-hidden">{t.s("ladder.health.details", "Details")}</span>
                            </th>
                        </tr>
                    </thead>
                    <tbody>{runs}</tbody>
                </table>
                {no_runs.then(|| view! {
                    <p class=HINT>
                        {t.s("ladder.health.noRuns", "No runs recorded. Start one:")}
                        " "
                        <code class="rl-mono">"pnpm ladder:run"</code>
                    </p>
                })}
                <div hidden="">{folded}</div>
            </section>
        </div>
    };
    super::page(address, "Health", body)
}
