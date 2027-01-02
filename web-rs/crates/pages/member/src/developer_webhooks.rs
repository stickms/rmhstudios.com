//! /developer/webhooks (`components/developer/WebhooksConsole.tsx`, `WebhookDetail.tsx`): the lines going out. Each
//! endpoint is one, with its lamp; opening it shows its delivery log in place. What it does is in
//! `browser/developer_webhooks.rs`; the list is drawn again by `/api/rs/webhooks` and one endpoint by `/api/rs/webhook`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::Link;
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Event {
    name: String,
    group: String,
}

#[derive(Deserialize)]
struct Facts {
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Off {
    at: String,
    reason: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Endpoint {
    id: String,
    url: String,
    description: Option<String>,
    events: Vec<String>,
    enabled: bool,
    failure_count: usize,
    last_delivery_at: Option<String>,
    health: String,
    disabled_reason: Option<String>,
    previous_secret_expires_at: Option<String>,
    admin_disabled: Option<Off>,
}

#[derive(Deserialize)]
struct Endpoints {
    endpoints: Vec<Endpoint>,
    max: usize,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Delivery {
    id: String,
    event: String,
    status: String,
    attempts: usize,
    response_status: Option<u16>,
    duration_ms: Option<u64>,
    error: Option<String>,
    created_at: String,
    redelivery_of_id: Option<String>,
    payload: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    endpoint: Endpoint,
    deliveries: Vec<Delivery>,
    next_cursor: Option<String>,
}

const STATUSES: [&str; 4] = ["all", "delivered", "pending", "failed"];
const TEST_EVENTS: [&str; 3] = ["ping", "personal_best.created", "achievement.unlocked"];

pub fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/developer/webhooks".to_owned()]
}

fn word(text: &str) -> bool {
    !text.is_empty() && text.len() <= 64 && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._*".contains(&b))
}

/// The id, the filters and the cursor of an endpoint's log, each only if it is one the API takes.
fn asked(address: &Address) -> (&str, &str, &str, &str) {
    let known = |name: &str| address.query(name).filter(|v| word(v)).unwrap_or_default();
    let status = address.query("status").filter(|s| STATUSES.contains(s) && *s != "all").unwrap_or_default();
    let cursor = address.query("cursor").filter(|c| c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
    (known("id"), status, known("event"), cursor.unwrap_or_default())
}

pub fn detail_asks(address: &Address) -> Vec<String> {
    let (id, status, event, cursor) = asked(address);
    if id.is_empty() || id.contains(['.', '*']) {
        return Vec::new();
    }
    fn given(value: &str) -> Option<&str> {
        Some(value).filter(|v| !v.is_empty())
    }
    vec![href(
        &["/api/developer/webhooks/", id].concat(),
        &[("status", given(status)), ("event", given(event)), ("cursor", given(cursor))],
    )]
}

/// A moment the browser writes again where the reader is; until then, its day.
fn when(at: &str) -> impl IntoView + use<> {
    let day = Moment::read(at).map_or_else(String::new, |at| at.day(Day::Medium));
    view! { <time datetime=at.to_owned() data-when="">{day}</time> }
}

/// Words with one moment in them, which is written as [`when`] writes it.
fn with_when(words: &str, at: &str) -> impl IntoView + use<> {
    let (before, after) = words.split_once('\u{0}').unwrap_or((words, ""));
    view! { {before.to_owned()} {when(at)} {after.to_owned()} }
}

/// Health in words, with a lamp whose shape differs too.
fn health(state: &str) -> impl IntoView + use<> {
    let t = use_t("dev-webhooks");
    let (state, words) = match state {
        "healthy" => ("healthy", t.s("health-healthy", "Healthy")),
        "degraded" => ("degraded", t.s("health-degraded", "Degraded")),
        "failing" => ("failing", t.s("health-failing", "Failing")),
        _ => ("idle", t.s("health-idle", "No deliveries yet")),
    };
    view! { <span class="sw-health" data-state=state><i aria-hidden="true"></i>{words}</span> }
}

fn last_delivery(endpoint: &Endpoint) -> AnyView {
    let t = use_t("dev-webhooks");
    match &endpoint.last_delivery_at {
        Some(at) => {
            with_when(&t.with("row-last-delivery", "Last delivery {{when}}", &[("when", &"\u{0}")]), at).into_any()
        }
        None => view! { {t.s("row-never", "Never delivered")} }.into_any(),
    }
}

fn admin_line(off: &Off) -> impl IntoView + use<> {
    let t = use_t("admin-webhooks");
    let day = Moment::read(&off.at).map_or_else(String::new, |at| at.day(Day::Medium));
    let words = t.with(
        "owner-admin-disabled",
        "An admin turned this webhook off on {{date}}: {{reason}}. It stays off until they lift it.",
        &[("date", &day), ("reason", &off.reason)],
    );
    view! { <span class="sw-suspended" dir="auto">{words.into_owned()}</span> }
}

fn switch(on: bool, label: String) -> impl IntoView {
    view! {
        <button
            type="button"
            role="switch"
            aria-checked=on.to_string()
            aria-label=label
            data-slot="switch"
            data-do="toggle"
            data-key="toggle"
            class=crate::ui::history::switch_class(on)
        >
            <span aria-hidden="true" class=crate::ui::history::thumb_class(on)></span>
        </button>
    }
}

fn button(variant: Variant, size: Size, act: &'static str, glyph: Icon, label: &'static str) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            data-size=size.name()
            class=variant.class(size)
            data-do=act
            data-key=act
        >
            {icon(glyph, "")}
            " "
            {label}
        </button>
    }
}

fn refresh_button(act: &'static str) -> impl IntoView {
    let label = use_t("dev-webhooks").s("console-refresh", "Refresh");
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            data-size="icon-sm"
            class=Variant::Ghost.class(Size::IconSm)
            data-do=act
            data-key=act
            aria-label=label
            title=label
        >
            {icon(Icon::RefreshCw, "")}
        </button>
    }
}

fn row(endpoint: Endpoint) -> impl IntoView {
    let t = use_t("dev-webhooks");
    let failures = (endpoint.failure_count > 0)
        .then(|| t.with("row-failures", "Failures in a row: {{n}}", &[("n", &endpoint.failure_count)]).into_owned());
    let last = last_delivery(&endpoint);
    let admin = endpoint.admin_disabled.as_ref().map(admin_line);
    let off = (!endpoint.enabled && endpoint.admin_disabled.is_none()).then(|| {
        let words = match &endpoint.disabled_reason {
            Some(error) => {
                t.with("row-disabled-reason", "Disabled. Last error: {{error}}", &[("error", error)]).into_owned()
            }
            None => t.s("row-disabled", "Disabled").to_owned(),
        };
        view! { <span class="sw-bad">{words}</span> }
    });
    let toggle = endpoint.admin_disabled.is_none().then(|| {
        let label = t.with("row-enabled", "Enabled: {{url}}", &[("url", &endpoint.url)]).into_owned();
        switch(endpoint.enabled, label)
    });
    let state = if !endpoint.enabled { "off" } else { "on" };
    view! {
        <li class="sw-line" data-id=endpoint.id data-state=state>
            <span class="sw-jack" aria-hidden="true"><i></i></span>
            <button type="button" class="sw-line__who sw-open" data-do="open" data-key="open">
                <span class="sw-line__name" dir="ltr">{endpoint.url}</span>
                {endpoint.description.map(|text| view! { <span class="sw-line__meta" dir="auto">{text}</span> })}
                <span class="sw-line__meta" dir="ltr">{endpoint.events.join(", ")}</span>
                <span class="sw-line__meta sw-line__facts">
                    {health(&endpoint.health)}
                    {failures.map(|words| view! { <span>{words}</span> })}
                    <span>{last}</span>
                </span>
                {admin}
                {off}
            </button>
            <div class="sw-line__acts">{toggle}</div>
        </li>
    }
}

fn new_button() -> impl IntoView {
    button(
        Variant::Primary,
        Size::Default,
        "create",
        Icon::Plus,
        use_t("dev-webhooks").s("console-create", "Create endpoint"),
    )
}

fn list(Endpoints { endpoints, max }: Endpoints) -> impl IntoView {
    let t = use_t("dev-webhooks");
    let count = endpoints.len();
    let of = t
        .count("console-count", "{{n}} of {{max}} endpoint", "{{n}} of {{max}} endpoints", max)
        .replace("{{n}}", &count.to_string())
        .replace("{{max}}", &max.to_string());
    let tools = (count > 0).then(|| {
        view! {
            <div class="sw-row">
                {refresh_button("refresh")}
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    data-size="default"
                    class=Variant::Primary.class(Size::Default)
                    data-do="create"
                    data-key="create"
                    disabled=count >= max
                >
                    {icon(Icon::Plus, "")}
                    " "
                    {t.s("console-create", "Create endpoint")}
                </button>
            </div>
        }
    });
    let body = if endpoints.is_empty() {
        let jacks = (0..3).map(|_| view! { <span class="sw-jack sw-jack--free"><i></i></span> }).collect_view();
        view! {
            <div class="sw-empty sw-empty--big">
                <div class="sw-empty__jacks" aria-hidden="true">{jacks}</div>
                <h3>{t.s("console-empty-title", "No webhook endpoints yet")}</h3>
                <p>
                    {t
                        .s(
                            "console-empty-body",
                            "Register a URL and we will send it a signed POST when something happens on your account.",
                        )}
                </p>
                {new_button()}
            </div>
        }
        .into_any()
    } else {
        view! { <ul class="sw-lines">{endpoints.into_iter().map(row).collect_view()}</ul> }.into_any()
    };
    view! {
        <div class="sw-title2">
            <p class="sw-count" aria-hidden="true">{count}</p>
            <div>
                <h2 id="webhooks-heading">{t.s("console-heading", "Endpoints")}</h2>
                <p class="sw-note">{of}</p>
            </div>
            {tools}
        </div>
        {body}
    }
}

fn error_box(title: &'static str, words: &'static str) -> impl IntoView {
    view! {
        <div class="sw-empty" role="alert">
            <h3>{title}</h3>
            <p>{words}</p>
            {button(
                Variant::Default,
                Size::Default,
                "retry",
                Icon::RefreshCw,
                use_t("dev-webhooks").s("console-retry", "Try again"),
            )}
        </div>
    }
}

fn list_error() -> impl IntoView {
    let t = use_t("dev-webhooks");
    error_box(
        t.s("console-error-title", "Could not load your endpoints"),
        t.s("console-error-body", "Check your connection and try again."),
    )
}

pub fn list_part(_: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(list(answers.found(0)?))
}

fn delivery(row: Delivery) -> impl IntoView {
    let t = use_t("dev-webhooks");
    let (status, words) = match row.status.as_str() {
        "DELIVERED" => ("healthy", t.s("status-delivered", "Delivered")),
        "FAILED" => ("failing", t.s("status-failed", "Failed")),
        _ => ("degraded", t.s("status-pending", "Retrying")),
    };
    let response = match row.response_status {
        Some(code) => t.with("row-http", "HTTP {{status}}", &[("status", &code)]).into_owned(),
        None => t.s("row-no-response", "No response").to_owned(),
    };
    let attempts = t.with("row-attempts", "Attempts: {{n}}", &[("n", &row.attempts)]).into_owned();
    let took = row.duration_ms.map(|ms| t.with("row-duration", "{{ms}} ms", &[("ms", &ms)]).into_owned());
    let again = row
        .redelivery_of_id
        .as_ref()
        .map(|id| t.with("row-redelivery-of", "Redelivery of {{id}}", &[("id", id)]).into_owned());
    let error = row.error.clone().map(|error| {
        view! {
            <div>
                <p class="sw-label">{t.s("row-error", "Error")}</p>
                <p class="sw-break" dir="ltr">{error}</p>
            </div>
        }
    });
    let payload = serde_json::to_string_pretty(&row.payload).unwrap_or_default();
    let redeliver = (row.status != "PENDING").then(|| {
        view! {
            <div>
                {button(Variant::Default, Size::Sm, "redeliver", Icon::RotateCw, t.s("row-redeliver", "Redeliver"))}
            </div>
        }
    });
    view! {
        <li>
            <details class="sw-delivery" data-id=row.id>
                <summary>
                    {icon(Icon::ChevronRight, "size-4 shrink-0 rtl:-scale-x-100")}
                    <span class="sw-mono" dir="ltr">{row.event}</span>
                    <span class="sw-health" data-state=status><i aria-hidden="true"></i>{words}</span>
                    <span class="sw-line__meta" dir="ltr">{response}</span>
                    <span class="sw-line__meta">{attempts}</span>
                    {took.map(|took| view! { <span class="sw-line__meta">{took}</span> })}
                    <span class="sw-line__meta sw-at">{when(&row.created_at)}</span>
                </summary>
                <div class="sw-delivery__body">
                    {again.map(|words| view! { <p class="sw-line__meta">{words}</p> })}
                    {error}
                    <div>
                        <p class="sw-label">{t.s("row-payload", "Payload")}</p>
                        <pre dir="ltr" tabindex="0" aria-label=t.s("row-payload-label", "Payload JSON")>{payload}</pre>
                    </div>
                    {redeliver}
                </div>
            </details>
        </li>
    }
}

fn rows(deliveries: Vec<Delivery>, next: Option<String>) -> impl IntoView {
    let t = use_t("dev-webhooks");
    view! {
        {deliveries.into_iter().map(delivery).collect_view()}
        {next
            .map(|cursor| {
                view! {
                    <li class="sw-more">
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="default"
                            data-size="default"
                            class=Variant::Default.class(Size::Default)
                            data-do="more"
                            data-cursor=cursor
                        >
                            {t.s("deliveries-more", "Load more")}
                        </button>
                    </li>
                }
            })}
    }
}

fn header(endpoint: &Endpoint) -> impl IntoView + use<> {
    let t = use_t("dev-webhooks");
    let games = use_t("game-webhooks");
    let admin = endpoint.admin_disabled.as_ref().map(|off| {
        view! {
            <div class="sw-off">
                <p class="sw-bad">{t.s("detail-disabled", "This endpoint is disabled.")}</p>
                {admin_line(off)}
            </div>
        }
    });
    let off = (!endpoint.enabled && endpoint.admin_disabled.is_none()).then(|| {
        let last = endpoint
            .disabled_reason
            .as_ref()
            .map(|error| t.with("detail-disabled-error", "Last error: {{error}}", &[("error", error)]).into_owned());
        view! {
            <div class="sw-off">
                <p class="sw-bad">{t.s("detail-disabled", "This endpoint is disabled.")}</p>
                {last.map(|words| view! { <p class="sw-break" dir="ltr">{words}</p> })}
                <p class="sw-note">
                    {t
                        .s(
                            "detail-disabled-hint",
                            "Endpoints switch off after repeated failed deliveries. Enabling it resets the failure count.",
                        )}
                </p>
                <p class="sw-note">
                    {t
                        .s(
                            "detail-disabled-staff-hint",
                            "If RMH Studios staff disabled it to secure your account, its secret was replaced. Rotate the secret below to get a new one, then enable the endpoint.",
                        )}
                </p>
                <div>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="default"
                        class=Variant::Default.class(Size::Default)
                        data-do="enable"
                        data-key="enable"
                    >
                        {t.s("detail-enable", "Enable endpoint")}
                    </button>
                </div>
            </div>
        }
    });
    let overlap = endpoint.previous_secret_expires_at.as_ref().map(|at| {
        let words = t.with(
            "detail-overlap",
            "The previous signing secret is still accepted until {{when}}.",
            &[("when", &"\u{0}")],
        );
        view! { <p class="sw-note">{with_when(&words, at)}</p> }
    });
    let options = TEST_EVENTS
        .iter()
        .zip([
            games.s("test-event-ping", "ping"),
            games.s("test-event-pb", "personal_best.created"),
            games.s("test-event-achievement", "achievement.unlocked"),
        ])
        .map(|(value, words)| view! { <option value=*value>{words}</option> })
        .collect_view();
    let enabled = endpoint.enabled.then(|| {
        let word = t.s("detail-enabled", "Enabled");
        view! { <span class="sw-enabled">{word} {switch(true, word.to_owned())}</span> }
    });
    view! {
        <header class="sw-endpoint">
            <h2 dir="ltr">{endpoint.url.clone()}</h2>
            {endpoint.description.clone().map(|text| view! { <p dir="auto">{text}</p> })}
            <p class="sw-line__meta" dir="ltr">{endpoint.events.join(", ")}</p>
            <p class="sw-line__meta sw-line__facts">{health(&endpoint.health)} <span>{last_delivery(endpoint)}</span></p>
        </header>
        {admin}
        {off}
        {overlap}
        <div class="sw-row sw-actions">
            <select
                data-slot="select"
                class="sw-input sw-input--short"
                id="webhook-test-event"
                data-test-event=""
                aria-label=games.s("test-event-label", "Test event")
            >
                {options}
            </select>
            {button(Variant::Default, Size::Default, "test", Icon::Send, t.s("detail-test", "Send test event"))}
            {button(Variant::Default, Size::Default, "edit", Icon::Pencil, t.s("detail-edit", "Edit"))}
            {button(Variant::Default, Size::Default, "rotate", Icon::RotateCw, t.s("detail-rotate", "Rotate secret"))}
            {button(Variant::Danger, Size::Default, "delete", Icon::Trash2, t.s("detail-delete", "Delete"))}
            {enabled}
        </div>
    }
}

fn filters(status: &str, event: &str, events: &[Event]) -> impl IntoView + use<> {
    let t = use_t("dev-webhooks");
    let chosen = if status.is_empty() { "all" } else { status };
    let tabs = STATUSES
        .iter()
        .zip([
            t.s("filter-all", "All"),
            t.s("filter-delivered", "Delivered"),
            t.s("filter-pending", "Retrying"),
            t.s("filter-failed", "Failed"),
        ])
        .map(|(id, words)| {
            let on = *id == chosen;
            view! {
                <button
                    type="button"
                    role="tab"
                    aria-selected=on.to_string()
                    tabindex=if on { "0" } else { "-1" }
                    data-status=*id
                    data-key=["status-", id].concat()
                    class="sw-tab"
                >
                    {words}
                </button>
            }
        })
        .collect_view();
    let options = std::iter::once("ping".to_owned())
        .chain(events.iter().map(|e| e.name.clone()))
        .map(|name| view! { <option value=name.clone() selected=name == event>{name.clone()}</option> })
        .collect_view();
    view! {
        <div class="sw-tabs" role="tablist" aria-label=t.s("filter-status-label", "Filter by status")>{tabs}</div>
        <div class="sw-row">
            <label for="webhook-event-filter" class="sw-label">{t.s("filter-event", "Event")}</label>
            <select data-slot="select" class="sw-input sw-input--short" id="webhook-event-filter" data-filter="" data-key="filter">
                <option value="">{t.s("filter-event-any", "Any event")}</option>
                {options}
            </select>
        </div>
    }
}

/// One endpoint and its log; with a cursor, the next rows of the log alone.
pub fn detail_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    let t = use_t("dev-webhooks");
    let (_, status, event, cursor) = asked(address);
    let facts: Facts = answers.found(answers.0.len().checked_sub(1)?)?;
    if answers.0.len() < 2 {
        return None;
    }
    let log: Log = match answers.said(0)? {
        Said::Found(log) => log,
        Said::Missing => {
            return drawn(error_box(
                t.s("detail-error-title", "Could not load this endpoint"),
                t.s("detail-error-body", "It may have been deleted, or the connection dropped."),
            ));
        }
    };
    if !cursor.is_empty() {
        return drawn(rows(log.deliveries, log.next_cursor));
    }
    let Log { endpoint, deliveries, next_cursor } = log;
    let body = if deliveries.is_empty() {
        let filtered = !status.is_empty() || !event.is_empty();
        let title = if filtered {
            t.s("deliveries-none-filtered", "No deliveries match these filters")
        } else {
            t.s("deliveries-none", "No deliveries yet")
        };
        let hint =
            (!filtered).then(|| t.s("deliveries-none-body", "Send a test event to see how your endpoint responds."));
        view! {
            <div class="sw-empty">
                <div class="sw-cord sw-cord--loose" aria-hidden="true">
                    <span class="sw-jack sw-jack--free"><i></i></span>
                    <span class="sw-cord__run"></span>
                    <span class="sw-jack sw-jack--free"><i></i></span>
                </div>
                <h3>{title}</h3>
                {hint.map(|words| view! { <p>{words}</p> })}
            </div>
        }
        .into_any()
    } else {
        view! { <ul class="sw-log">{rows(deliveries, next_cursor)}</ul> }.into_any()
    };
    let events = serde_json::to_string(&endpoint.events).unwrap_or_default();
    drawn(view! {
        <div
            class="sw-detail"
            data-detail=endpoint.id.clone()
            data-url=endpoint.url.clone()
            data-description=endpoint.description.clone().unwrap_or_default()
            data-events=events
        >
            {header(&endpoint)}
            <section aria-labelledby="deliveries-heading" class="sw-deliveries">
                <div class="sw-row sw-row--between">
                    <h3 id="deliveries-heading">{t.s("deliveries-heading", "Deliveries")}</h3>
                    {refresh_button("reload")}
                </div>
                {filters(status, event, &facts.events)}
                {body}
            </section>
        </div>
    })
}

/// The create and edit form, which the browser puts in a dialog.
fn form(events: &[Event]) -> impl IntoView + use<> {
    let t = use_t("dev-webhooks");
    let games = use_t("game-webhooks");
    let activity = use_t("webhook-activity");
    let boxed = |e: &Event| {
        view! {
            <label class="sw-check">
                <input type="checkbox" data-slot="checkbox" name="event" value=e.name.clone() />
                <code dir="ltr">{e.name.clone()}</code>
            </label>
        }
    };
    let groups = [
        ("", None),
        ("games", Some(games.s("events-games", "Games"))),
        ("builds", Some(activity.s("group-builds", "Builds"))),
        ("events", Some(activity.s("group-events", "Events"))),
        ("reading", Some(activity.s("group-reading", "Reading"))),
        ("tournaments", Some(activity.s("group-tournaments", "Tournaments"))),
    ]
    .map(|(group, name)| {
        let boxes = events.iter().filter(|e| e.group == group).map(boxed).collect_view();
        view! { {name.map(|name| view! { <p class="sw-label">{name}</p> })} {boxes} }
    });
    view! {
        <form class="sw-form" novalidate="">
            <div class="sw-form__head">
                <h2 data-dialog-title="" class="t-heading">{t.s("form-title-create", "Create endpoint")}</h2>
                <p data-dialog-description="">
                    {t.s("form-intro", "We send a signed HTTPS POST to this URL for each event you pick.")}
                </p>
            </div>
            <div class="sw-field">
                <label for="webhook-url">{t.s("form-url", "Endpoint URL")}</label>
                <input
                    id="webhook-url"
                    data-slot="input"
                    class="sw-input"
                    name="url"
                    type="url"
                    dir="ltr"
                    maxlength="2048"
                    placeholder="https://example.com/webhooks"
                    autocomplete="off"
                />
            </div>
            <div class="sw-field">
                <label for="webhook-description">{t.s("form-description", "Description (optional)")}</label>
                <input id="webhook-description" data-slot="input" class="sw-input" name="description" maxlength="200" dir="auto" />
            </div>
            <fieldset class="sw-events">
                <legend>{t.s("form-events", "Events")}</legend>
                <label class="sw-check">
                    <input type="checkbox" data-slot="checkbox" data-every="" />
                    <span>{t.s("form-events-all", "All events")}</span>
                </label>
                {groups}
            </fieldset>
            <p role="alert" class="sw-bad" data-error="" hidden=""></p>
            <div class="sw-row sw-row--end">
                <button type="button" data-slot="button" data-variant="ghost" data-size="default" class=Variant::Ghost.class(Size::Default) data-act="dismiss">
                    {t.s("form-cancel", "Cancel")}
                </button>
                <button type="submit" data-slot="button" data-variant="primary" data-size="default" class=Variant::Primary.class(Size::Default) disabled="">
                    {t.s("form-create", "Create endpoint")}
                </button>
            </div>
        </form>
    }
}

/// The signing secret, shown once.
fn secret() -> impl IntoView {
    let t = use_t("dev-webhooks");
    view! {
        <div class="sw-form">
            <div class="sw-form__head">
                <h2
                    data-dialog-title=""
                    class="t-heading"
                    data-created=t.s("secret-title-created", "Endpoint created")
                    data-rotated=t.s("secret-title-rotated", "New signing secret")
                ></h2>
                <p data-dialog-description="" class="sw-warn">
                    {icon(Icon::TriangleAlert, "size-4 shrink-0")}
                    <span>
                        {t.s("secret-warning", "Copy this secret now. It is shown once and cannot be retrieved later.")}
                    </span>
                </p>
            </div>
            <div class="sw-field">
                <label for="webhook-secret">{t.s("secret-label", "Signing secret")}</label>
                <div class="sw-row sw-row--tight">
                    <input id="webhook-secret" data-slot="input" class="sw-input sw-mono" readonly="" dir="ltr" data-secret="" />
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="icon-sm"
                        class=Variant::Default.class(Size::IconSm)
                        data-do="copy-secret"
                        aria-label=t.s("secret-copy", "Copy signing secret")
                    >
                        {icon(Icon::Copy, "")}
                    </button>
                </div>
                <p class="sw-note" data-overlap="" hidden="">
                    {t
                        .s(
                            "secret-overlap",
                            "The previous secret stays valid for 24 hours. Deliveries carry both signatures until then.",
                        )}
                </p>
            </div>
            <div class="sw-row sw-row--end">
                <button type="button" data-slot="button" data-variant="default" data-size="default" class=Variant::Default.class(Size::Default) data-act="dismiss">
                    {t.s("secret-done", "Done")}
                </button>
            </div>
        </div>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let facts: Facts = answers.found(answers.0.len().checked_sub(1)?)?;
    let t = use_t("dev-webhooks");
    let user = use_user();
    let body = match &user {
        None => {
            let jacks = facts
                .events
                .iter()
                .map(|e| {
                    view! {
                        <li>
                            <span class="sw-jack sw-jack--free" aria-hidden="true"><i></i></span>
                            <span dir="ltr">{e.name.clone()}</span>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <section class="sw-board sw-out">
                    <div class="sw-out__way">
                        <h2>{t.s("page-sign-in", "Sign in to manage webhooks")}</h2>
                        <a
                            href="/login?callbackURL=%2Fdeveloper%2Fwebhooks"
                            data-slot="button"
                            data-variant="default"
                            data-size="default"
                            class=Variant::Default.class(Size::Default)
                        >
                            {use_t("common").s("sign-in", "Sign in")}
                        </a>
                    </div>
                    <ul class="sw-out__jacks">{jacks}</ul>
                </section>
            }
            .into_any()
        }
        Some(_) => {
            // A list that could not be read says so, with the way to ask again.
            let held: Option<Endpoints> = answers.found(0);
            let inner = match held {
                Some(held) => list(held).into_any(),
                None => list_error().into_any(),
            };
            view! {
                <section class="sw-board" aria-labelledby="webhooks-heading">
                    <div data-list="/api/rs/webhooks">{inner}</div>
                    <div data-detail-host="" hidden="">
                        <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=Variant::Ghost.class(Size::Sm) data-do="back">
                            {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                            " "
                            {t.s("detail-back", "All endpoints")}
                        </button>
                        <div data-detail-body=""></div>
                    </div>
                </section>
                <template data-form="">{form(&facts.events)}</template>
                <template data-secret-dialog="">{secret()}</template>
                <template data-loading="">
                    <div class="sw-detail" aria-busy="true">
                        <p role="status" class="sr-only">{t.s("detail-loading", "Loading endpoint")}</p>
                        <div class="wait" data-slot="skeleton" style="height:9rem"></div>
                        <div class="wait" data-slot="skeleton" style="height:18rem"></div>
                    </div>
                </template>
                <template data-failed="">
                    {error_box(
                        t.s("detail-error-title", "Could not load this endpoint"),
                        t.s("detail-error-body", "It may have been deleted, or the connection dropped."),
                    )}
                </template>
            }
            .into_any()
        }
    };
    let title = t.s("page-title", "Webhooks");
    let description =
        "Send signed events from RMH Studios to your own server, inspect each delivery and rotate the secret.";
    let head = Head {
        title: "Webhooks | RMH Studios".to_owned(),
        description: description.to_owned(),
        path: "/developer/webhooks".to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(view! {
        <div class="sw-page" data-dev=user.map(|_| "webhooks")>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="sw-head">
                <Link to="/developer" class="sw-back">
                    {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                    <span>{t.s("page-back", "Developer API")}</span>
                </Link>
                <h1>{title}</h1>
                <p class="sw-lead">
                    {t
                        .s(
                            "page-description",
                            "Each endpoint receives a signed POST for the events it subscribes to. Inspect deliveries, send a test event and rotate the signing secret without dropping events.",
                        )}
                </p>
            </header>
            {body}
        </div>
    })
    .map(|drawn| drawn.with_head(head))
}
