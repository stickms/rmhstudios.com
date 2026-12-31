//! /admin/security-reports (`security-reports.tsx`): what was sent to the bug bounty, worst first, triaged by status.
//! `?status=`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href};
use crate::i18n::use_t;

/// The statuses and their words (`lib/security-report-schema.ts`, which does not translate them).
const STATUSES: [(&str, &str); 6] = [
    ("NEW", "New"),
    ("TRIAGING", "Triaging"),
    ("ACCEPTED", "Accepted"),
    ("RESOLVED", "Resolved"),
    ("DUPLICATE", "Duplicate"),
    ("NOT_APPLICABLE", "Not applicable"),
];

const CATEGORIES: [(&str, &str); 11] = [
    ("RCE", "Remote code execution"),
    ("AUTH_BYPASS", "Authentication bypass / account takeover"),
    ("ACCESS_CONTROL", "Broken access control / IDOR"),
    ("SSRF", "Server-side request forgery (SSRF)"),
    ("INJECTION", "Injection (SQL / command)"),
    ("XSS", "Cross-site scripting (XSS)"),
    ("PAYMENTS", "Payment / entitlement manipulation"),
    ("DATA_EXPOSURE", "Sensitive data / secret exposure"),
    ("CSRF", "Cross-site request forgery (CSRF)"),
    ("OPEN_REDIRECT", "Open redirect / phishing"),
    ("OTHER", "Something else"),
];

const API: &str = "/api/admin/security-reports";

#[derive(Deserialize)]
struct Queue {
    items: Vec<Report>,
    #[serde(default)]
    counts: std::collections::HashMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    title: String,
    category: String,
    severity: String,
    affected_area: Option<String>,
    description: String,
    reporter_name: Option<String>,
    reporter_email: Option<String>,
    status: String,
    admin_notes: Option<String>,
    user_id: Option<String>,
    created_at: String,
}

fn status_of(address: &Address) -> &'static str {
    let asked = address.query("status");
    STATUSES.iter().find(|s| asked == Some(s.0)).map_or("NEW", |s| s.0)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([href(API, &[("status", Some(status_of(address)))])])
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "critical" => 0,
        "high" => 1,
        "medium" => 2,
        "low" => 3,
        _ => 9,
    }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let status = status_of(address);
    let queue = answers.found::<Queue>(1);
    let tabs = desk::tabs(
        t.s("security-reports", "Security reports"),
        "/admin/security-reports",
        "status",
        status,
        STATUSES
            .iter()
            .map(|(value, said)| {
                (*value, (*said).to_owned(), queue.as_ref().and_then(|q| q.counts.get(*value).copied()))
            })
            .collect(),
    );
    let body = match queue {
        None => desk::empty(t.s("reports-load-failed", "Failed to load reports")),
        Some(q) if q.items.is_empty() => desk::empty(t.s("security-queue-empty", "Nothing here. This queue is clear.")),
        Some(mut q) => {
            q.items.sort_by_key(|r| severity_rank(&r.severity));
            let rows = q.items.into_iter().map(row).collect_view();
            view! { <ul class="dk-rows" data-stale="">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/security-reports").title(t.s("security-reports-title", "Security Reports"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn row(r: Report) -> AnyView {
    let t = use_t("admin");
    let category = CATEGORIES.iter().find(|c| c.0 == r.category).map_or_else(|| r.category.clone(), |c| c.1.to_owned());
    let tone = if severity_rank(&r.severity) < 2 { Tone::Bad } else { Tone::Warn };
    let reporter = (r.reporter_name.is_some() || r.reporter_email.is_some() || r.user_id.is_some()).then(|| {
        let name = r.reporter_name.clone().unwrap_or_else(|| t.s("anonymous", "Anonymous").to_owned());
        let mail = r.reporter_email.clone().map(|mail| {
            let to = ["mailto:", &mail].concat();
            view! { " · " <a href=to>{mail}</a> }
        });
        let signed = r.user_id.as_ref().map(|_| [" · ", t.s("signed-in-user", "signed-in user")].concat());
        view! {
            <p><span class="dk-note">{t.s("reporter-label", "Reporter:")}</span> " " {name} {mail} {signed}</p>
        }
    });
    let options = STATUSES.iter().map(|(value, said)| (value.to_string(), said.to_string())).collect::<Vec<_>>();
    let select = desk::select("status", &r.status, options);
    let notes = r.admin_notes.unwrap_or_default();
    let delete = Act::post(t.s("delete-report", "Delete report"), API)
        .body(json!({ "id": r.id, "delete": true }))
        .ask(
            t.s("delete-report-confirm", "Delete this report permanently?"),
            t.s("cannot-be-undone", "This cannot be undone."),
        )
        .done(t.s("report-deleted", "Report deleted"))
        .danger()
        .view();
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    {desk::badge(r.severity.clone(), tone)}
                    {desk::badge(category, Tone::Plain)}
                    <span class="dk-note">{desk::when(&r.created_at)}</span>
                </p>
                <h2 dir="auto">{r.title.clone()}</h2>
                {r.affected_area.clone().filter(|a| !a.is_empty()).map(|area| {
                    view! { <p><span class="dk-note">{t.s("affected-label", "Affected:")}</span> " " {area}</p> }
                })}
                <p class="dk-quote" dir="auto">{r.description.clone()}</p>
                {reporter}
                <form
                    class="rq-inline"
                    data-send="POST"
                    data-to=API
                    data-then="none"
                    data-said=t.s("notes-saved", "Notes saved")
                >
                    <input type="hidden" name="id" value=r.id.clone() />
                    <textarea
                        data-hold=r.id.clone()
                        name="adminNotes"
                        data-empty=""
                        rows="2"
                        maxlength="4000"
                        aria-label=t.s("field-triage-notes", "Triage notes")
                        placeholder=t.s("triage-notes-placeholder", "Internal triage notes…")
                    >
                        {notes}
                    </textarea>
                    <button type="submit" class="dk-btn">{t.s("save-notes", "Save notes")}</button>
                </form>
                <div class="dk-rows__do">
                    <form
                        data-send="POST"
                        data-to=API
                        data-auto=""
                        data-said-of=t.s("marked-status", "Marked {{label}}")
                        aria-label=t.s("status-label", "Status")
                    >
                        <input type="hidden" name="id" value=r.id.clone() />
                        {desk::field(t.s("status-label", "Status"), select)}
                    </form>
                    {delete}
                </div>
            </div>
        </li>
    }
    .into_any()
}
