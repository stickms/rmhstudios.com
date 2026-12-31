//! /admin/library (`library.tsx`, `QuotaAppealsPanel.tsx`, `StorageHealthPanel.tsx`): who is waiting for more room,
//! and whether the storage behind them holds.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::desk::{self, Act, Frame, Tone};
use crate::address::Address;
use crate::i18n::use_t;
use crate::link::localized;
use crate::pages::{Answers, Drawn};

#[derive(Deserialize)]
struct Requests {
    requests: Vec<Request>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    requested_total: i64,
    #[serde(default)]
    reason: String,
    created_at: String,
    user: Asker,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Asker {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    used: i64,
    current_quota: i64,
}

#[derive(Deserialize)]
struct Health {
    durable: bool,
    backend: String,
    bucket: Option<String>,
    total: u64,
    missing: Vec<Missing>,
}

#[derive(Deserialize)]
struct Missing {
    title: String,
    key: String,
}

fn storage(address: &Address) -> bool {
    address.query("tab") == Some("storage")
}

pub(crate) fn member_asks(address: &Address) -> Vec<String> {
    let of = if storage(address) { "/api/admin/library/storage-health" } else { "/api/admin/library/quota-requests" };
    desk::asks([of.to_owned()])
}

pub(crate) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let on = storage(address);
    let tabs = desk::tabs(
        t.s("library-admin-title", "Library"),
        "/admin/library",
        "tab",
        if on { "storage" } else { "appeals" },
        vec![
            ("appeals", t.s("library-quota-tab", "Upload appeals").to_owned(), None),
            ("storage", t.s("library-storage-tab", "Storage health").to_owned(), None),
        ],
    );
    let body = if on { health(answers) } else { appeals(answers) };
    let mut frame = Frame::of("/admin/library").title(t.s("library-admin-title", "Library"));
    if on {
        let to = localized("/admin/library?tab=storage");
        frame = frame.actions(view! { <a class="dk-btn" href=to>{t.s("refresh", "Refresh")}</a> });
    }
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn appeals(answers: &Answers) -> AnyView {
    let t = use_t("admin");
    let Some(of) = answers.found::<Requests>(1) else { return desk::trouble() };
    if of.requests.is_empty() {
        return view! {
            <div class="pb-blank">
                <p class="pb-giant">"0"</p>
                <p class="pb-shout">{t.s("quota-none", "No pending upload appeals.")}</p>
            </div>
        }
        .into_any();
    }
    let rows = of
        .requests
        .into_iter()
        .map(|r| {
            let who = r.user.handle.as_ref().map(|h| format!("@{h}")).or(r.user.name.clone()).unwrap_or_else(|| r.user.id.clone());
            let summary = t
                .with(
                    "quota-summary",
                    "Using {{used}} of {{current}} — requesting a cap of {{requested}}",
                    &[
                        ("used", &r.user.used.to_string()),
                        ("current", &r.user.current_quota.to_string()),
                        ("requested", &r.requested_total.to_string()),
                    ],
                )
                .into_owned();
            let deny = Act::post(t.s("deny", "Deny"), "/api/admin/library/quota-requests")
                .body(json!({ "id": r.id, "approve": false, "grantedTotal": r.requested_total }))
                .done(t.s("quota-denied", "Request denied."))
                .failed(t.s("quota-decide-failed", "Could not update the request."))
                .view();
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="pb-head" dir="auto">{who}</p>
                        <p>{summary}</p>
                        {(!r.reason.is_empty()).then(|| view! { <p class="pb-body" dir="auto">{r.reason.clone()}</p> })}
                        <p class="dk-note">{desk::when(&r.created_at)}</p>
                    </div>
                    <span class="dk-rows__do">
                        {deny}
                        <button type="button" class="dk-btn dk-btn--primary" data-grant=r.id.clone() data-total=r.requested_total.to_string()>
                            {t.s("approve", "Approve")}
                        </button>
                    </span>
                </li>
            }
        })
        .collect_view();
    // The words the grant prompt says (`browser/admin_publish.rs`).
    view! {
        <ul
            class="dk-rows"
            data-grants=""
            data-ask=t.s("quota-grant-prompt", "New total upload cap to grant:")
            data-invalid=t.s("quota-grant-invalid", "Enter a valid number.")
            data-done=t.s("quota-approved", "Approved — cap set to {{total}}.")
            data-failed=t.s("quota-decide-failed", "Could not update the request.")
        >
            {rows}
        </ul>
    }
    .into_any()
}

fn health(answers: &Answers) -> AnyView {
    let t = use_t("admin");
    let Some(h) = answers.found::<Health>(1) else {
        return desk::empty(t.s("load-failed", "Could not load storage health."));
    };
    let durable = if h.durable { t.s("stat-durable", "Durable") } else { t.s("stat-ephemeral", "Ephemeral") };
    let stats = desk::stats(vec![
        (
            t.s("stat-durability", "Durability").to_owned(),
            format!("{} {durable}", if h.durable { "✓" } else { "✕" }),
            String::new(),
        ),
        (t.s("stat-backend", "Backend").to_owned(), h.backend.clone(), String::new()),
        (t.s("stat-books", "Books").to_owned(), desk::num(h.total), String::new()),
        (t.s("stat-missing", "Missing files").to_owned(), desk::num(h.missing.len() as u64), String::new()),
    ]);
    let bucket = h.bucket.clone().map(|bucket| {
        view! { <p class="dk-line dk-note">{t.s("bucket-label-inline", "Bucket")}<code>{bucket}</code></p> }
    });
    let warning = (!h.durable).then(|| {
        view! {
            <div class="dk-sheet pb-warning">
                <p class="dk-line">
                    {desk::badge(t.s("storage-ephemeral-title", "Uploads are not durable"), Tone::Bad)}
                </p>
                <p>
                    {t.s(
                        "storage-fix",
                        "Set S3_ENDPOINT / S3_REGION / S3_ACCESS_KEY_ID / S3_SECRET_ACCESS_KEY / S3_BUCKET (Cloudflare R2) in the production runtime. Until then, uploads land on disposable local disk and disappear when the container recycles.",
                    )}
                </p>
            </div>
        }
    });
    let title = t
        .with(
            "missing-objects",
            "{{missing}} of {{total}} books are missing their file in storage",
            &[("missing", &h.missing.len().to_string()), ("total", &h.total.to_string())],
        )
        .into_owned();
    let list = if h.missing.is_empty() {
        desk::empty(t.s("all-present", "Every library file is present in storage."))
    } else {
        let rows = h
            .missing
            .into_iter()
            .map(|m| view! { <li><div class="dk-rows__what"><p dir="auto">{m.title}</p><p class="dk-note"><code>{m.key}</code></p></div></li> })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    view! { {stats} {bucket} {warning} {desk::section(title, list)} }.into_any()
}
