//! /admin/jobs (`jobs.tsx`, `components/admin/jobs/`): every queue, or `?queue=` one queue's jobs by
//! `?state=failed|retry|active|created`, `?after=` the next fifty, `?job=` one job opened above the list.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn, Said};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

const HERE: &str = "/admin/jobs";

#[derive(Deserialize)]
struct Queues {
    queues: Vec<Queue>,
    #[serde(default)]
    leased: Vec<Leased>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Queue {
    name: String,
    policy: Option<String>,
    ready: u64,
    deferred: u64,
    active: u64,
    failed: u64,
    total: u64,
    newest_failure_at: Option<String>,
    #[serde(default)]
    schedules: Vec<Schedule>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Schedule {
    cron: String,
    timezone: String,
    next_run_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Leased {
    kind: String,
    running: u64,
    waiting: u64,
    #[serde(rename = "failedLast7Days")]
    failed: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Jobs {
    jobs: Vec<Job>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Job {
    id: String,
    created_on: String,
    started_on: Option<String>,
    completed_on: Option<String>,
    retry_count: u64,
    retry_limit: u64,
    error: Option<String>,
}

#[derive(Deserialize)]
struct One {
    job: Detail,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    id: String,
    state: String,
    data: Option<Json>,
    output: Option<Json>,
    created_on: String,
    started_on: Option<String>,
    completed_on: Option<String>,
    start_after: Option<String>,
    retry_count: u64,
    retry_limit: u64,
    singleton_key: Option<String>,
    dead_letter: Option<String>,
}

#[derive(Deserialize)]
struct Json {
    text: String,
    truncated: bool,
}

fn queue_of(address: &Address) -> Option<&str> {
    address.query("queue").filter(|q| {
        (1..=100).contains(&q.len())
            && q.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._:-".contains(&b))
    })
}

fn state_of(address: &Address) -> &'static str {
    match address.query("state") {
        Some("retry") => "retry",
        Some("active") => "active",
        Some("created") => "created",
        _ => "failed",
    }
}

fn job_of(address: &Address) -> Option<&str> {
    address.query("job").filter(|id| id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let Some(queue) = queue_of(address) else { return desk::asks(["/api/admin/jobs".to_owned()]) };
    let base = ["/api/admin/jobs/", &segment(queue)].concat();
    let mut asks = vec![href(&base, &[("state", Some(state_of(address))), ("after", address.query("after"))])];
    if let Some(id) = job_of(address) {
        asks.push([&base, "/", id].concat());
    }
    desk::asks(asks)
}

/// `2026-11-21 14:03:11 UTC` (`formatUtc`).
fn utc(iso: &str) -> String {
    match (iso.get(..10), iso.get(11..19)) {
        (Some(day), Some(time)) => format!("{day} {time} UTC"),
        _ => iso.to_owned(),
    }
}

fn leased(rows: &[Leased]) -> Option<AnyView> {
    if rows.is_empty() {
        return None;
    }
    let t = use_t("durable-reclaims");
    let rows = rows
        .iter()
        .map(|r| {
            let kind = match r.kind.as_str() {
                "bulk" => t.s("leased-bulk", "Bulk clean-ups"),
                "fanout" => t.s("leased-fanout", "Fan-outs"),
                _ => t.s("leased-sweep", "Spam sweeps"),
            };
            view! {
                <tr>
                    {desk::cell(kind)} {desk::num_cell(r.running as f64)} {desk::num_cell(r.waiting as f64)}
                    {desk::num_cell(r.failed as f64)}
                </tr>
            }
            .into_any()
        })
        .collect();
    let title = t.s("leased-heading", "Runs that wait for a worker");
    let table = desk::table(
        title,
        vec![
            desk::col(""),
            desk::num_col(t.s("leased-running", "Running")),
            desk::num_col(t.s("leased-waiting", "Waiting for a worker")),
            desk::num_col(t.s("leased-failed", "Failed in 7 days")),
        ],
        rows,
    );
    Some(desk::section(title, table))
}

fn queues(of: Queues) -> AnyView {
    let t = use_t("admin-jobs");
    let above = leased(&of.leased);
    let mut list = of.queues;
    list.sort_by(|a, b| (a.failed == 0).cmp(&(b.failed == 0)).then_with(|| a.name.cmp(&b.name)));
    if list.is_empty() {
        return view! { {above} {desk::empty(t.s("queues-empty", "There are no queues yet."))} }.into_any();
    }
    let rows = list
        .into_iter()
        .map(|q| {
            let to = localized(&href(HERE, &[("queue", Some(&q.name))]));
            let find = q.name.to_lowercase();
            let failed = (q.failed > 0).then(|| desk::badge(format!("{} {}", t.s("count-failed", "Failed"), q.failed), Tone::Bad));
            let notes = q
                .schedules
                .iter()
                .map(|s| {
                    let mut said = t.with("schedule", "Schedule {{cron}} ({{zone}})", &[("cron", &s.cron), ("zone", &s.timezone)]).into_owned();
                    if let Some(next) = &s.next_run_at {
                        said.push_str(" · ");
                        said.push_str(&t.with("schedule-next", "next run {{time}}", &[("time", &utc(next))]));
                    }
                    view! { <p class="dk-note">{said}</p> }
                })
                .collect_view();
            let figures = [
                (t.s("count-ready", "Ready"), q.ready),
                (t.s("count-deferred", "Deferred"), q.deferred),
                (t.s("count-active", "Active"), q.active),
                (t.s("count-failed", "Failed"), q.failed),
                (t.s("count-total", "Total"), q.total),
            ]
            .into_iter()
            .map(|(label, n)| view! { <span>{label} " " <b>{desk::num(n)}</b></span> })
            .collect_view();
            view! {
                <li data-find=find>
                    <div class="dk-rows__what">
                        <p class="dk-line"><a href=to><b>{q.name}</b></a> {failed}</p>
                        <p class="dk-line dk-note">
                            {figures}
                            {q.policy.map(|p| view! { <span>{t.with("policy", "Policy {{policy}}", &[("policy", &p)]).into_owned()}</span> })}
                        </p>
                        {q.newest_failure_at.map(|at| view! { <p class="dk-note">{t.with("newest-failure", "Newest failure {{time}}", &[("time", &utc(&at))]).into_owned()}</p> })}
                        {notes}
                    </div>
                </li>
            }
        })
        .collect_view();
    let find = t.s("filter-label", "Filter queues by name");
    view! {
        <div data-sift-in="" class="dk-section">
            <input type="search" data-sift="" placeholder=t.s("filter-placeholder", "Filter queues by name") aria-label=find />
            {above}
            <ul class="dk-rows">{rows}</ul>
            <p class="dk-empty dk-nomatch">{t.s("queues-no-match", "No queue matches this name.")}</p>
        </div>
    }
    .into_any()
}

/// The actions a state allows (`ACTIONS_BY_STATE`).
fn actions(state: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if state == "failed" {
        out.push("retry");
    }
    if matches!(state, "created" | "retry" | "active") {
        out.push("cancel");
    }
    if matches!(state, "failed" | "cancelled") {
        out.push("delete");
    }
    out
}

fn said(action: &str) -> &'static str {
    let t = use_t("admin-jobs");
    match action {
        "retry" => t.s("action-retry", "Retry"),
        "cancel" => t.s("action-cancel", "Cancel job"),
        _ => t.s("action-delete", "Delete"),
    }
}

fn about(action: &str) -> &'static str {
    let t = use_t("admin-jobs");
    match action {
        "retry" => t.s(
            "confirm-retry-description",
            "Failed jobs go back to the queue and run again. This adds one attempt to each.",
        ),
        "cancel" => t.s(
            "confirm-cancel-description",
            "Queued and retrying jobs will not run. An active job may already be half done.",
        ),
        _ => t.s(
            "confirm-delete-description",
            "Failed and cancelled jobs are removed for good, with their data and error.",
        ),
    }
}

fn toast(action: &str) -> &'static str {
    let t = use_t("admin-jobs");
    match action {
        "retry" => t.s("toast-retry", "Retried {{affected}} of {{requested}}."),
        "cancel" => t.s("toast-cancel", "Cancelled {{affected}} of {{requested}}."),
        _ => t.s("toast-delete", "Deleted {{affected}} of {{requested}}."),
    }
}

fn opened(address: &Address, queue: &str, answer: Option<Said<One>>) -> AnyView {
    let t = use_t("admin-jobs");
    let state = state_of(address);
    let close =
        localized(&href(HERE, &[("queue", Some(queue)), ("state", Some(state)), ("after", address.query("after"))]));
    let body = match answer {
        Some(Said::Found(One { job })) => {
            let none = t.s("detail-none", "None");
            let time = |at: &Option<String>| at.as_deref().map_or_else(|| none.to_owned(), utc);
            let facts = [
                (t.s("detail-state", "State"), job.state.clone()),
                (t.s("detail-created", "Created"), utc(&job.created_on)),
                (t.s("detail-start-after", "Runs after"), time(&job.start_after)),
                (t.s("detail-started", "Started"), time(&job.started_on)),
                (t.s("detail-finished", "Finished"), time(&job.completed_on)),
                (t.s("detail-retries", "Retries"), format!("{} / {}", job.retry_count, job.retry_limit)),
                (
                    t.s("detail-singleton", "Singleton key"),
                    job.singleton_key.clone().unwrap_or_else(|| none.to_owned()),
                ),
                (
                    t.s("detail-dead-letter", "Dead-letter queue"),
                    job.dead_letter.clone().unwrap_or_else(|| none.to_owned()),
                ),
            ]
            .into_iter()
            .map(|(label, value)| view! { <dt class="dk-note">{label}</dt><dd>{value}</dd> })
            .collect_view();
            let json = |label: &'static str, field: Json| {
                view! {
                    <p><b>{label}</b></p>
                    <pre class="dk-pre">{field.text}</pre>
                    {field.truncated.then(|| view! { <p class="dk-note">{t.s("detail-truncated", "Truncated at 8 KB.")}</p> })}
                }
            };
            let output = job.output.map(|f| json(t.s("detail-output", "Output or error"), f));
            let data = match job.data {
                Some(f) => json(t.s("detail-data", "Data"), f).into_any(),
                None => view! { <p class="dk-note">{t.s("detail-no-data", "This job has no data.")}</p> }.into_any(),
            };
            let to = ["/api/admin/jobs/", &segment(queue), "/actions"].concat();
            let acts = actions(&job.state)
                .into_iter()
                .map(|action| {
                    let act = Act::post(said(action), to.clone())
                        .body(json!({ "action": action, "ids": job.id }))
                        .ask(said(action), about(action))
                        .done(toast(action));
                    if action == "delete" { act.danger().then(format!("go:{close}")).view() } else { act.view() }
                })
                .collect_view();
            view! {
                <dl class="dk-facts">{facts}</dl>
                {output}
                {data}
                <div class="dk-rows__do">
                    <button type="button" class="dk-btn" data-copy=job.id.clone()>{t.s("copy-id", "Copy job id")}</button>
                    {acts}
                </div>
            }
            .into_any()
        }
        _ => desk::empty(t.s("detail-error", "This job could not be loaded. It may have been deleted.")),
    };
    let title = format!("{}: {} · {}", t.s("detail-title", "Job"), queue, job_of(address).unwrap_or_default());
    view! {
        <section class="dk-sheet dk-section" aria-label=title.clone()>
            <div class="dk-line"><h2>{title.clone()}</h2><a class="dk-btn" href=close>{t.s("desk-close", "Close")}</a></div>
            {body}
        </section>
    }
    .into_any()
}

fn jobs(address: &Address, queue: &str, list: Option<Said<Jobs>>) -> AnyView {
    let t = use_t("admin-jobs");
    let state = state_of(address);
    let tab_to = |value: &'static str, label: &'static str| {
        let to = localized(&href(HERE, &[("queue", Some(queue)), ("state", Some(value))]));
        view! { <a href=to aria-current=(value == state).then_some("page")>{label}</a> }
    };
    let tabs = view! {
        <nav class="dk-tabs" aria-label=t.s("tabs-label", "Job states")>
            {tab_to("failed", t.s("tab-failed", "Failed"))}
            {tab_to("retry", t.s("tab-retry", "Retrying"))}
            {tab_to("active", t.s("tab-active", "Active"))}
            {tab_to("created", t.s("tab-created", "Queued"))}
        </nav>
    };
    let back = view! { <a class="dk-btn dk-btn--quiet" href=localized(HERE)>{t.s("back-to-queues", "All queues")}</a> };
    let body = match list {
        None | Some(Said::Missing) => {
            desk::empty(t.s("jobs-error", "The queue database did not answer. Refresh to try again."))
        }
        Some(Said::Found(of)) if of.jobs.is_empty() => desk::empty(t.s("jobs-empty", "No jobs in this state.")),
        Some(Said::Found(of)) => {
            let to = ["/api/admin/jobs/", &segment(queue), "/actions"].concat();
            // `data-csv`: the ids go as one comma-separated string, which is what the endpoint takes.
            let bulk = actions(state)
                .into_iter()
                .map(|action| {
                    let label = match action {
                        "retry" => t.s("bulk-retry", "Retry selected"),
                        "cancel" => t.s("bulk-cancel", "Cancel selected"),
                        _ => t.s("bulk-delete", "Delete selected"),
                    };
                    let class = if action == "delete" { "dk-btn dk-btn--danger" } else { "dk-btn" };
                    view! {
                        <button
                            type="button"
                            class=class
                            disabled=""
                            data-act-send="POST"
                            data-to=to.clone()
                            data-body=json!({ "action": action }).to_string()
                            data-ids="ids"
                            data-csv=""
                            data-ask=label
                            data-about=about(action)
                            data-danger=(action != "retry").then_some("")
                            data-said=toast(action)
                        >
                            {label}
                        </button>
                    }
                    .into_any()
                })
                .collect();
            let rows = of
                .jobs
                .iter()
                .map(|job| {
                    let open = localized(&href(HERE, &[("queue", Some(queue)), ("state", Some(state)), ("after", address.query("after")), ("job", Some(&job.id))]));
                    let mut times = t.with("row-created", "Created {{time}}", &[("time", &utc(&job.created_on))]).into_owned();
                    if let Some(at) = &job.started_on {
                        times.push_str(" · ");
                        times.push_str(&t.with("row-started", "started {{time}}", &[("time", &utc(at))]));
                    }
                    if let Some(at) = &job.completed_on {
                        times.push_str(" · ");
                        times.push_str(&t.with("row-finished", "finished {{time}}", &[("time", &utc(at))]));
                    }
                    times.push_str(" · ");
                    let retries = t.count("row-retries", "retry {{count}} of {{limit}}", "retry {{count}} of {{limit}}", job.retry_count as usize);
                    times.push_str(&retries.replace("{{limit}}", &job.retry_limit.to_string()));
                    view! {
                        <li>
                            {desk::pick(&job.id)}
                            <div class="dk-rows__what">
                                <p class="dk-line">
                                    <a href=open><code>{job.id.clone()}</code></a>
                                    <button type="button" class="dk-btn dk-btn--quiet" data-copy=job.id.clone()>{t.s("copy-id", "Copy job id")}</button>
                                </p>
                                {job.error.clone().map(|e| view! { <p class="dk-note"><code>{e}</code></p> })}
                                <p class="dk-note">{times}</p>
                            </div>
                        </li>
                    }
                })
                .collect_view();
            let more = of.next_cursor.map(|after| {
                let to =
                    localized(&href(HERE, &[("queue", Some(queue)), ("state", Some(state)), ("after", Some(&after))]));
                view! { <a class="dk-btn" href=to>{t.s("load-more", "Load more")}</a> }
            });
            view! {
                <div data-bulk="" class="dk-section">
                    {desk::bulk_bar(bulk)}
                    <ul class="dk-rows">{rows}</ul>
                </div>
                {more}
            }
            .into_any()
        }
    };
    view! { <div class="dk-line">{back} <h2>{queue.to_owned()}</h2></div> {tabs} {body} }.into_any()
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-jobs");
    let body = match queue_of(address) {
        None => match answers.found::<Queues>(1) {
            None => desk::empty(t.s("queues-error", "The job queue is not reachable. Refresh to try again.")),
            Some(of) => queues(of),
        },
        Some(queue) => {
            let detail = job_of(address).map(|_| opened(address, queue, answers.said::<One>(2)));
            view! { {detail} {jobs(address, queue, answers.said::<Jobs>(1))} }.into_any()
        }
    };
    let refresh = view! { <a class="dk-btn" href=localized(&address.whole())>{t.s("refresh", "Refresh")}</a> };
    let frame = Frame::of(HERE).title(t.s("page-title", "Background Jobs")).actions(refresh);
    desk::page(address, answers, frame, body)
}
