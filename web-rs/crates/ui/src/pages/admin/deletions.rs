//! /admin/deletions (`deletions.tsx`, `DeletionsAdmin.tsx`): accounts waiting out their grace period, those overdue,
//! and the last 30 days' erasures. A row has the member's id and handle only.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame, Tone};
use crate::address::{Address, segment};
use crate::i18n::use_t;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deletions {
    waiting: Vec<Waiting>,
    waiting_total: u64,
    overdue: Vec<Overdue>,
    overdue_total: u64,
    finished: Vec<Day>,
    finished_total: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    user_id: String,
    handle: Option<String>,
    requested_at: String,
    due_at: String,
    held: Held,
    billing: String,
}

#[derive(Deserialize)]
struct Held {
    keys: u64,
    webhooks: u64,
    subscriptions: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overdue {
    user_id: String,
    handle: Option<String>,
    due_at: String,
    billing: String,
    attempts: u64,
    last_error_name: Option<String>,
    running: bool,
}

#[derive(Deserialize)]
struct Day {
    day: String,
    count: f64,
}

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/deletions".to_owned()])
}

fn member(handle: Option<String>, id: String) -> AnyView {
    let t = use_t("admin-deletions");
    let said = handle.map_or_else(|| t.s("no-handle", "No handle").to_owned(), |h| format!("@{h}"));
    view! { <td><bdi>{said}</bdi><div class="dk-note" dir="ltr">{id}</div></td> }.into_any()
}

fn billing(state: &str) -> &'static str {
    let t = use_t("admin-deletions");
    match state {
        "stopped" => t.s("billing-stopped", "Stopped"),
        "none" => t.s("billing-none", "Nothing to stop"),
        _ => t.s("billing-pending", "Not stopped yet"),
    }
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-deletions");
    let body = match answers.found::<Deletions>(1) {
        None => desk::empty(t.s("load-failed", "The deletions did not load.")),
        Some(of) => lists(of),
    };
    let frame = Frame::of("/admin/deletions").title(t.s("page-title", "Account deletions"));
    desk::page(address, answers, frame, body)
}

fn lists(of: Deletions) -> AnyView {
    let t = use_t("admin-deletions");
    let total = |key: &str, english: &'static str, n: u64| {
        let said = t.with(key, english, &[("n", &desk::num(n))]).into_owned();
        view! { <p class="dk-note">{said}</p> }
    };
    let waiting = if of.waiting.is_empty() {
        desk::empty(t.s("waiting-empty-title", "No deletions waiting"))
    } else {
        let rows = of
            .waiting
            .into_iter()
            .map(|r| {
                let held = t
                    .with(
                        "held",
                        "{{keys}} keys, {{webhooks}} webhooks, {{subscriptions}} subscriptions",
                        &[
                            ("keys", &desk::num(r.held.keys)),
                            ("webhooks", &desk::num(r.held.webhooks)),
                            ("subscriptions", &desk::num(r.held.subscriptions)),
                        ],
                    )
                    .into_owned();
                view! {
                    <tr>
                        {member(r.handle, r.user_id)}
                        {desk::cell(desk::when(&r.requested_at))}
                        {desk::cell(desk::when(&r.due_at))}
                        {desk::cell(billing(&r.billing))}
                        {desk::cell(held)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("waiting-caption", "Deletions waiting"),
            vec![
                desk::col(t.s("col-member", "Member")),
                desk::col(t.s("col-requested", "Requested")),
                desk::col(t.s("col-due", "Due")),
                desk::col(t.s("col-billing", "Billing")),
                desk::col(t.s("col-paused", "Paused by the hold")),
            ],
            rows,
        )
    };
    let overdue = if of.overdue.is_empty() {
        desk::empty(t.s("overdue-empty-title", "Nothing overdue"))
    } else {
        let rows = of
            .overdue
            .into_iter()
            .map(|r| {
                let error = if r.running {
                    view! { {t.s("running", "Running now")} }.into_any()
                } else if let Some(name) = r.last_error_name {
                    desk::badge(name, Tone::Bad)
                } else {
                    view! { {t.s("no-error", "No attempt failed yet")} }.into_any()
                };
                let to = ["/api/admin/deletions/", &segment(&r.user_id), "/retry"].concat();
                // The answer says whether it worked, so this button is the people script's (`browser/admin_people.rs`).
                let retry = view! {
                    <button
                        type="button"
                        class="dk-btn dk-btn--danger"
                        data-erase=to
                        disabled=r.running
                        data-ask=t.s("retry-title", "Try this deletion again now?")
                        data-about=t.s("retry-description", "The account is erased now and cannot be restored. The action is recorded in the audit log.")
                        data-yes=t.s("retry-confirm", "Erase account")
                        data-done=t.s("retry-done", "The account was erased.")
                        data-again=t.s("retry-failed-named", "The erasure failed again: {{name}}.")
                        data-failed=t.s("retry-error", "The erasure did not start. Try again.")
                    >
                        {t.s("retry", "Try again now")}
                    </button>
                };
                view! {
                    <tr>
                        {member(r.handle, r.user_id)}
                        {desk::cell(desk::when(&r.due_at))}
                        {desk::cell(billing(&r.billing))}
                        {desk::num_cell(r.attempts as f64)}
                        {desk::cell(error)}
                        {desk::cell(retry)}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("overdue-caption", "Overdue deletions"),
            vec![
                desk::col(t.s("col-member", "Member")),
                desk::col(t.s("col-due", "Due")),
                desk::col(t.s("col-billing", "Billing")),
                desk::num_col(t.s("col-attempts", "Attempts")),
                desk::col(t.s("col-last-error", "Last error")),
                desk::col(t.s("col-actions", "Actions")),
            ],
            rows,
        )
    };
    let finished = if of.finished_total == 0 {
        desk::empty(t.s("finished-empty-description", "No account was erased in the last 30 days."))
    } else {
        let points = of.finished.into_iter().map(|d| (d.day.get(5..).unwrap_or(&d.day).to_owned(), d.count)).collect();
        desk::bars(t.s("finished-chart-label", "Erasures finished per day"), points)
    };
    view! {
        {desk::section(
            t.s("waiting-heading", "Waiting"),
            view! { {total("waiting-total", "{{n}} accounts in their grace period", of.waiting_total)} {waiting} },
        )}
        {desk::section(
            t.s("overdue-heading", "Overdue"),
            view! { {total("overdue-total", "{{n}} accounts due more than 24 hours ago and not erased", of.overdue_total)} {overdue} },
        )}
        {desk::section(
            t.s("finished-heading", "Finished"),
            view! { {total("finished-total", "{{n}} erasures in the last 30 days", of.finished_total)} {finished} },
        )}
    }
    .into_any()
}
