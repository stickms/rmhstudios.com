//! /admin/api-keys (`ApiKeysTable.tsx`): developer keys by what they used in seven days. Suspend one with a reason, lift
//! it, or cap its rate. `?status=`, `?errors=high`, `?owner=`, `?cursor=`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

/// `lib/admin/api-keys.ts`.
const REASON: (usize, usize) = (10, 500);
const CAP: (u32, u32) = (1, 600);
const HIGH_ERRORS: f64 = 0.2;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    keys: Vec<Key>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    id: String,
    name: String,
    prefix: String,
    last_four: Option<String>,
    #[serde(default)]
    test_mode: bool,
    status: String,
    owner: Owner,
    #[serde(default)]
    scopes: Vec<serde_json::Value>,
    #[serde(default)]
    allowed_cidr_count: usize,
    created_at: String,
    last_used_at: Option<String>,
    admin_rate_limit_per_minute: Option<u32>,
    suspended_at: Option<String>,
    suspend_reason: Option<String>,
    today: Use,
    week: Use,
    #[serde(default)]
    refusals: usize,
    webhooks: Webhooks,
}

#[derive(Deserialize)]
struct Owner {
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
struct Use {
    requests: u64,
    units: u64,
    client_errors: u64,
    server_errors: u64,
}

#[derive(Deserialize)]
struct Webhooks {
    total: u64,
    disabled: u64,
}

fn status_of(address: &Address) -> &'static str {
    match address.query("status") {
        Some("active") => "active",
        Some("suspended") => "suspended",
        Some("expired") => "expired",
        _ => "all",
    }
}

/// A handle as the endpoint takes one. An e-mail address is refused and never goes on.
fn owner_of(address: &Address) -> Option<&str> {
    let text = address.query("owner")?.trim();
    let handle = text.strip_prefix('@').unwrap_or(text);
    let fits =
        (1..=40).contains(&handle.len()) && handle.bytes().all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    fits.then_some(text)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let status = status_of(address);
    desk::asks([href(
        "/api/admin/api-keys",
        &[
            ("status", (status != "all").then_some(status)),
            ("errors", (address.query("errors") == Some("high")).then_some("high")),
            ("owner", owner_of(address)),
            ("cursor", address.query("cursor")),
        ],
    )])
}

fn percent(errors: u64, requests: u64) -> String {
    let rate = if requests == 0 { 0.0 } else { (errors as f64 / requests as f64).min(1.0) };
    format!("{}%", desk::decimal((rate * 1000.0).round() / 10.0))
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-api-oversight");
    let status = status_of(address);
    let tabs = desk::tabs(
        t.s("status-filter", "Filter by status"),
        "/admin/api-keys",
        "status",
        status,
        vec![
            ("all", t.s("status-all", "All").to_owned(), None),
            ("active", t.s("status-active", "Active").to_owned(), None),
            ("suspended", t.s("status-suspended", "Suspended").to_owned(), None),
            ("expired", t.s("status-expired", "Expired").to_owned(), None),
        ],
    );
    let owner = address.query("owner").unwrap_or_default().to_owned();
    let bad_owner = !owner.trim().is_empty() && owner_of(address).is_none();
    let high = address.query("errors") == Some("high");
    let keep = (status != "all").then(|| ("status", status.to_owned())).into_iter().collect();
    let high_label =
        t.with("errors-filter", "Errors above {{percent}}", &[("percent", &format!("{}%", HIGH_ERRORS * 100.0))]);
    let filters = desk::filters(
        "/admin/api-keys",
        keep,
        view! {
            {desk::field(
                t.s("owner-label", "Filter by owner handle"),
                view! {
                    <input
                        type="search"
                        name="owner"
                        value=owner
                        maxlength="41"
                        pattern="@?[A-Za-z0-9_.\\-]{1,40}"
                        title=t.s("owner-invalid", "A handle has letters, digits, dots, dashes and underscores.")
                        placeholder=t.s("owner-placeholder", "Owner handle")
                    />
                },
            )}
            <label class="dk-check">
                <input type="checkbox" name="errors" value="high" checked=high />
                {high_label.into_owned()}
            </label>
        },
    );
    let problem = bad_owner.then(|| {
        view! { <p role="alert" class="dk-note">{t.s("owner-not-email", "Enter a handle, not an e-mail address.")}</p> }
    });
    let list = match answers.found::<Page>(1) {
        None => desk::trouble(),
        Some(page) if page.keys.is_empty() => desk::empty(t.s("empty-title", "No keys match")),
        Some(page) => {
            let more = page.next_cursor.as_deref().map(|cursor| {
                let owner = owner_of(address);
                let to = localized(&href(
                    "/admin/api-keys",
                    &[
                        ("status", (status != "all").then_some(status)),
                        ("errors", high.then_some("high")),
                        ("owner", owner),
                        ("cursor", Some(cursor)),
                    ],
                ));
                view! { <a class="dk-btn" href=to>{t.s("show-more", "Show more")}</a> }
            });
            let rows = page.keys.iter().map(row).collect_view();
            view! { <ul class="dk-rows">{rows}</ul> {more} }.into_any()
        }
    };
    let frame = Frame::of("/admin/api-keys").title(t.s("page-title", "API keys")).about(t.s(
        "page-description",
        "Developer keys ranked by units used in the last 7 days. Suspend a key or cap its rate.",
    ));
    desk::page(address, answers, frame, view! { {tabs} {filters} {problem} {list} })
}

fn row(k: &Key) -> AnyView {
    let t = use_t("admin-api-oversight");
    let to = ["/api/admin/api-keys/", &segment(&k.id)].concat();
    let state = match k.status.as_str() {
        "active" => desk::badge(t.s("row-status-active", "Active"), Tone::Good),
        "suspended" => desk::badge(t.s("row-status-suspended", "Suspended"), Tone::Bad),
        _ => desk::badge(t.s("row-status-expired", "Expired"), Tone::Plain),
    };
    let owner =
        k.owner.handle.as_ref().map_or_else(|| t.s("owner-unknown", "No handle").to_owned(), |h| format!("@{h}"));
    let secret = format!("{}…{}", k.prefix, k.last_four.clone().unwrap_or_default());
    let facts = [
        t.count("row-scopes", "{{count}} scope", "{{count}} scopes", k.scopes.len()).into_owned(),
        t.count("row-ranges", "{{count}} address range", "{{count}} address ranges", k.allowed_cidr_count).into_owned(),
    ];
    let use_line = |key: &str, english: &'static str, of: &Use| {
        t.with(key, english, &[("requests", &desk::num(of.requests)), ("units", &desk::num(of.units))]).into_owned()
    };
    let week = [
        use_line("row-week", "7 days {{requests}} requests, {{units}} units", &k.week),
        t.with("row-4xx", "4xx {{rate}}", &[("rate", &percent(k.week.client_errors, k.week.requests))]).into_owned(),
        t.with("row-5xx", "5xx {{rate}}", &[("rate", &percent(k.week.server_errors, k.week.requests))]).into_owned(),
        t.count("row-refusals", "{{count}} address refusal", "{{count}} address refusals", k.refusals).into_owned(),
        t.with(
            "row-webhooks",
            "{{total}} webhooks, {{disabled}} disabled",
            &[("total", &k.webhooks.total), ("disabled", &k.webhooks.disabled)],
        )
        .into_owned(),
    ]
    .join(" · ");
    let today = use_line("row-today", "Today {{requests}} requests, {{units}} units", &k.today);
    let suspended = k.status == "suspended";
    let cap = k.admin_rate_limit_per_minute;
    let act = if suspended {
        Act::new(t.s("lift", "Lift suspension"), "PATCH", to.clone())
            .body(json!({ "suspend": null }))
            .ask(
                t.s("lift-title", "Lift the suspension?"),
                t.s("lift-description", "The same key works again, with no new secret. Its owner is told."),
            )
            .done(t.s("lifted-toast", "Suspension lifted."))
            .view()
    } else {
        let label = t.s("suspend-label", "Reason (the owner can read it)");
        view! {
            <details class="dk-more">
                <summary class="dk-btn dk-btn--danger">{t.s("suspend", "Suspend")}</summary>
                <form class="dk-form" data-send="PATCH" data-to=to.clone() data-said=t.s("suspended-toast", "Key suspended.")>
                    {desk::field(
                        label,
                        view! {
                            <textarea name="suspend.reason" rows="2" required="" minlength=REASON.0 maxlength=REASON.1></textarea>
                        },
                    )}
                    <button type="submit" class="dk-btn dk-btn--danger">{t.s("suspend-confirm", "Suspend")}</button>
                </form>
            </details>
        }
        .into_any()
    };
    let cap_label = t.with(
        "cap-label",
        "Requests a minute, {{min}} to {{max}}. Leave empty to remove the cap.",
        &[("min", &CAP.0), ("max", &CAP.1)],
    );
    let cap_form = view! {
        <details class="dk-more">
            <summary class="dk-btn">{t.s("set-cap", "Set cap")}</summary>
            <form class="dk-form" data-send="PATCH" data-to=to data-said=t.s("cap-saved-toast", "Cap saved.")>
                {desk::field(
                    cap_label.into_owned(),
                    view! {
                        <input
                            type="number"
                            name="adminRateLimitPerMinute"
                            data-null=""
                            min=CAP.0
                            max=CAP.1
                            value=cap.map(|c| c.to_string())
                        />
                    },
                )}
                <button type="submit" class="dk-btn">{t.s("cap-confirm", "Save cap")}</button>
            </form>
        </details>
    };
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <b dir="auto">{k.name.clone()}</b>
                    {k.test_mode.then(|| desk::badge(t.s("test-mark", "Test"), Tone::Warn))}
                    {state}
                    <span class="dk-note">{owner}</span>
                </p>
                <p class="dk-line dk-note">
                    <code>{secret}</code>
                    <span>{facts.join(" · ")}</span>
                    <span>{t.s("row-created-word", "created")} " " {desk::when(&k.created_at)}</span>
                    <span>
                        {match &k.last_used_at {
                            Some(at) => view! { {t.s("row-used-word", "last used")} " " {desk::when(at)} }.into_any(),
                            None => view! { {t.s("row-never-used", "never used")} }.into_any(),
                        }}
                    </span>
                    {cap.map(|c| {
                        view! { <span>{t.with("row-cap", "capped at {{limit}} a minute", &[("limit", &c)]).into_owned()}</span> }
                    })}
                </p>
                <p>{today}</p>
                <p class="dk-note">{week}</p>
                {k.suspended_at.as_deref().map(|at| {
                    view! {
                        <p class="dk-note">
                            {t.s("row-suspended-word", "Suspended")} " " {desk::when(at)} ": "
                            <bdi>{k.suspend_reason.clone()}</bdi>
                        </p>
                    }
                })}
            </div>
            <div class="dk-rows__do">{act} {cap_form}</div>
        </li>
    }
    .into_any()
}
