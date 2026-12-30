//! /rmhladder/alerts (`app/routes/rmhladder/alerts.tsx`).

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use site_ui::address::{Address, segment};
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::pages::{Answers, Drawn};

use super::kit::{ago, badge, empty};

#[derive(Deserialize)]
struct Loaded {
    alerts: Vec<Alert>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alert {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    read_at: Option<String>,
    job_id: Option<String>,
    created_at: String,
    #[serde(default)]
    payload: Value,
    job: Option<Job>,
}

#[derive(Deserialize)]
struct Job {
    title: Option<String>,
    company: Option<Company>,
}

#[derive(Deserialize)]
struct Company {
    name: Option<String>,
}

fn label(kind: &str) -> String {
    match kind {
        "immediate" => "New match",
        "daily_digest" => "Daily digest",
        "weekly_digest" => "Weekly digest",
        "deadline" => "Deadline reminder",
        "changed" => "Posting changed",
        "expired" => "Posting expired",
        "review_needed" => "Review needed",
        "saved_search" => "Saved search",
        "follow_up" => "Follow-up due",
        "interview" => "Interview reminder",
        other => other,
    }
    .to_owned()
}

const LINK: &str = "flex min-h-24 items-start gap-3 p-4 transition-colors hover:bg-site-surface-hover";

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    super::signed_in(false)?;
    let data: Loaded = answers.found(0)?;
    let t = use_t("site");
    let unread = data.alerts.iter().any(|a| a.read_at.is_none());
    let list = if data.alerts.is_empty() {
        empty(
            t.s("ladder.noAlerts", "No alerts yet"),
            Some(t.s("ladder.noAlertsDescription", "New matches and application reminders will appear here.")),
        )
        .into_any()
    } else {
        let rows = data
            .alerts
            .into_iter()
            .map(|alert| {
                let company = alert.job.as_ref().and_then(|j| j.company.as_ref()).and_then(|c| c.name.clone());
                let title = alert
                    .job
                    .as_ref()
                    .and_then(|j| j.title.clone())
                    .or_else(|| alert.payload["title"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| "RMH Ladder update".into());
                let title = match company.filter(|c| !c.is_empty()) {
                    Some(company) => format!("{title} — {company}"),
                    None => title,
                };
                let text = alert.payload["text"].as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                let link = alert.payload["link"].as_str().filter(|l| l.starts_with("/rmhladder/")).map(str::to_owned);
                let read = alert.read_at.is_some();
                let content = view! {
                    <div class="flex min-w-0 flex-1 flex-col gap-1">
                        <div class="flex flex-wrap items-center gap-2">
                            {badge("default", None, label(&alert.kind))}
                            {(!read).then(|| view! { <span class="sr-only">{t.s("ladder.unread", "Unread")}</span> })}
                        </div>
                        <span class="font-semibold text-site-text">{title}</span>
                        {text.map(|text| view! { <span class="text-sm text-site-text-muted">{text}</span> })}
                        <span class="text-xs text-site-text-muted">{ago(Some(&alert.created_at))}</span>
                    </div>
                };
                let href = match alert.job_id.filter(|id| !id.is_empty()) {
                    Some(job) => Some(format!("/rmhladder/jobs/{}", segment(&job))),
                    None => link,
                };
                let row = match href {
                    Some(href) => view! { <a href=href class=LINK data-act="read" data-value=alert.id>{content}</a> }
                        .into_any(),
                    None => view! {
                        <button type="button" data-slot="lx-list-row" class="lx-listrow items-start gap-3" data-act="read-here" data-value=alert.id.clone() data-k=["row:", &alert.id].concat()>
                            {content}
                        </button>
                    }
                    .into_any(),
                };
                view! { <li class=if read { "" } else { "bg-site-bg-subtle" }>{row}</li> }
            })
            .collect_view();
        view! { <ul class="divide-y divide-site-border overflow-hidden rounded-site">{rows}</ul> }.into_any()
    };
    let body = view! {
        <div class="space-y-4" data-ladder-manage="alerts">
            {unread.then(|| view! {
                <div class="flex justify-end">
                    <button type="button" data-slot="lx-button" data-variant="default" data-size="sm" class="lx-btn min-h-11" data-act="read-all" data-k="read-all">
                        {icon(Icon::CheckCheck, "")}
                        {t.s("ladder.markAllRead", "Mark all as read")}
                    </button>
                </div>
            })}
            {list}
        </div>
    };
    super::page(address, "Alerts", body)
}
