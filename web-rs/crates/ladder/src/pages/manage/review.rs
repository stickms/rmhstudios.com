//! /rmhladder/review (`app/routes/rmhladder/review.tsx`), for staff.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::address::Address;
use site_ui::i18n::use_t;
use site_ui::pages::{Answers, Drawn};

use super::kit::{ago, empty, error_line, said};

#[derive(Deserialize)]
struct Loaded {
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: String,
    reason: String,
    resolution: Option<String>,
    resolved_at: Option<String>,
    created_at: String,
    job_id: Option<String>,
    job: Option<Job>,
    source: Option<Source>,
}

#[derive(Deserialize)]
struct Job {
    title: String,
    company: Option<Company>,
    #[serde(default)]
    verifications: Vec<Verification>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Verification {
    #[serde(default)]
    evidence: Value,
}

#[derive(Deserialize)]
struct Source {
    platform: String,
    slug: Option<String>,
    url: Option<String>,
}

const RESOLUTIONS: [(&str, &str); 5] = [
    ("verify", "Verify"),
    ("expire", "Expire"),
    ("duplicate", "Duplicate"),
    ("non_us", "Non-US"),
    ("ignore", "Ignore"),
];

fn reason(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "broken_link" => "Broken link",
        "blocked" => "Blocked",
        "js_required" => "JS required",
        "possible_duplicate" => "Possible duplicate",
        "ambiguous_early_career" => "Ambiguous early-career",
        "ambiguous_us_location" => "Ambiguous US location",
        "low_confidence" => "Low confidence",
        "aggregator_unconfirmed" => "Aggregator unconfirmed",
        "mass_expiry_suspected" => "Mass expiry suspected",
        _ => return None,
    })
}

fn title(task: &Task) -> String {
    if let Some(job) = &task.job {
        return match job.company.as_ref().and_then(|c| c.name.as_deref()).filter(|n| !n.is_empty()) {
            Some(company) => format!("{} — {company}", job.title),
            None => job.title.clone(),
        };
    }
    match &task.source {
        Some(s) => {
            format!("Source: {} ({})", s.platform, s.slug.as_ref().or(s.url.as_ref()).map_or("", String::as_str))
        }
        None => "Source task".into(),
    }
}

fn context(task: &Task) -> String {
    let evidence = task.job.as_ref().and_then(|j| j.verifications.first()).and_then(|v| v.evidence.as_str());
    match evidence.filter(|e| !e.is_empty()) {
        Some(evidence) => evidence.to_owned(),
        None => reason(&task.reason).map_or_else(|| task.reason.clone(), str::to_owned),
    }
}

fn resolved(address: &Address) -> bool {
    address.query("tab") == Some("resolved")
}

pub fn asks(address: &Address) -> Vec<String> {
    let tab = if resolved(address) { "resolved" } else { "open" };
    vec![["/api/rmhladder/review?tab=", tab].concat()]
}

const LIST: &str = "divide-y divide-site-border overflow-hidden rounded-site";

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(true)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let done = resolved(address);
    let tab = |id: &'static str, label: &'static str| {
        let on = done == (id == "resolved");
        view! {
            <button type="button" role="tab" id=["rl-review-", id].concat() aria-selected=if on { "true" } else { "false" } tabindex=if on { "0" } else { "-1" } class=if on { "lx-tabs__tab is-active" } else { "lx-tabs__tab" } data-act="tab" data-value=id data-k=["tab:", id].concat()>
                <span>{label}</span>
            </button>
        }
    };
    let list = if data.tasks.is_empty() {
        let words = if done {
            t.s("ladder.review.nothingResolved", "Nothing resolved yet.")
        } else {
            t.s("ladder.review.clear", "Queue is clear. Nothing needs a human right now.")
        };
        empty(words, None).into_any()
    } else if done {
        let rows = data
            .tasks
            .iter()
            .map(|task| {
                let resolution = task.resolution.clone().unwrap_or_default();
                view! {
                    <li class="flex flex-col gap-1 px-4 py-3">
                        <span class="font-semibold text-site-text">{title(task)}</span>
                        <span class="rl-mono text-site-text-muted">
                            {reason(&task.reason)}
                            " · "
                            {t.with("ladder.review.resolvedAs", "resolved {{resolution}}", &[("resolution", &resolution)])}
                            {task.resolved_at.as_deref().map(|at| view! { " · " {ago(Some(at))} })}
                        </span>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class=LIST>{rows}</ul> }.into_any()
    } else {
        // Grouped by reason, in the order each first appears.
        let mut groups: Vec<(&str, Vec<&Task>)> = Vec::new();
        for task in &data.tasks {
            match groups.iter_mut().find(|(r, _)| *r == task.reason) {
                Some((_, tasks)) => tasks.push(task),
                None => groups.push((&task.reason, vec![task])),
            }
        }
        let resolutions = t.s("ladder.review.resolutions", "Resolutions");
        groups
            .into_iter()
            .map(|(key, tasks)| {
                let head = reason(key).map_or_else(|| key.to_owned(), str::to_owned);
                let count = tasks.len();
                let rows = tasks
                    .into_iter()
                    .map(|task| {
                        let source = task.job_id.as_ref().is_none_or(String::is_empty);
                        let buttons = RESOLUTIONS
                            .iter()
                            .filter(|(value, _)| !source || matches!(*value, "duplicate" | "ignore"))
                            .map(|(value, label)| {
                                view! {
                                    <button type="button" data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn min-h-11" data-act="resolve" data-value=task.id.clone() data-to=*value data-k=[*value, ":", &task.id].concat()>
                                        <span class="contents">{*label}</span>
                                    </button>
                                }
                            })
                            .collect_view();
                        view! {
                            <li class="flex flex-col gap-3 px-4 py-3 sm:flex-row sm:items-start sm:justify-between" data-task="">
                                <div class="flex min-w-0 flex-col gap-1">
                                    <span class="font-semibold text-site-text">{title(task)}</span>
                                    <span class="text-sm text-site-text-muted">{context(task)}</span>
                                    <span class="rl-mono text-site-text-muted">{said(t.s("ladder.review.opened", "opened {{ago}}"), Some(&task.created_at))}</span>
                                </div>
                                <div class="flex shrink-0 flex-wrap gap-2" role="group" aria-label=resolutions>{buttons}</div>
                            </li>
                        }
                    })
                    .collect_view();
                view! {
                    <section class="space-y-3">
                        <h2 class="site-section-label">{head} " · " {count}</h2>
                        <ul class=LIST>{rows}</ul>
                    </section>
                }
            })
            .collect_view()
            .into_any()
    };
    let body = view! {
        <div
            class="space-y-4"
            data-ladder-manage="review"
            data-say-resolve=t.s("ladder.review.resolveFailed", "Could not resolve: {{error}}")
        >
            <div role="tablist" aria-label=t.s("ladder.review.tabs", "Review tabs") class="lx-tabs">
                {tab("open", t.s("ladder.review.open", "Open"))}
                {tab("resolved", t.s("ladder.review.resolved", "Resolved"))}
            </div>
            {error_line()}
            {list}
        </div>
    };
    super::page(address, "Review queue", body)
}
