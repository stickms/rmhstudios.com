//! /admin/safety, /admin/sweeps and /admin/webhooks (`safety.tsx`, `LinkRulesAdmin.tsx`, `ViewAsAdmin.tsx`,
//! `SweepsList.tsx`, `WebhooksAdmin.tsx`): what keeps the site and the people on it from harm.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use super::parts::{ask, hollow, more, send};
use crate::address::{Address, href, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::link::localized;

// ── Safety tools ──

#[derive(Deserialize)]
struct Rules {
    items: Vec<Rule>,
}

#[derive(Deserialize)]
struct Rule {
    domain: String,
    kind: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ViewAs {
    member: Viewed,
    entitlements: Plan,
    mutes: Vec<Who>,
    blocks: Vec<Who>,
    blocked_by: Vec<Who>,
    muted_words: Vec<String>,
    feed: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Viewed {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    created_at: String,
    banned_until: Option<String>,
}

#[derive(Deserialize)]
struct Plan {
    tier: String,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    author: Option<String>,
    #[serde(default)]
    text: String,
}

fn viewing(address: &Address) -> bool {
    address.query("tab") == Some("view-as")
}

fn asked_of(address: &Address) -> &str {
    address.query("user").unwrap_or_default().trim()
}

pub(in super::super) fn safety_asks(address: &Address) -> Vec<String> {
    if viewing(address) {
        let user = asked_of(address);
        desk::asks((!user.is_empty()).then(|| href("/api/admin/view-as", &[("user", Some(user))])))
    } else {
        desk::asks(["/api/admin/link-rules".to_owned()])
    }
}

pub(in super::super) fn safety(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-safety");
    let title = t.s("admin-title", "Safety Tools");
    let tabs = desk::tabs(
        title,
        "/admin/safety",
        "tab",
        if viewing(address) { "view-as" } else { "links" },
        vec![
            ("links", t.s("admin-tab-links", "Link warnings").to_owned(), None),
            ("view-as", t.s("admin-tab-view-as", "View as member").to_owned(), None),
        ],
    );
    let body = if viewing(address) { view_as(address, answers) } else { rules(answers) };
    let frame = Frame::of("/admin/safety").title(title);
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn rules(answers: &Answers) -> AnyView {
    let t = use_t("f-safety");
    const TO: &str = "/api/admin/link-rules";
    let add = view! {
        <form class="dk-form" data-send="POST" data-to=TO data-failed=t.s("rules-failed", "Couldn't save the rule")>
            <div class="dk-form__row">
                <label class="dk-field">
                    <span>{t.s("rules-domain-label", "Domain")}</span>
                    <input name="domain" required="" minlength="3" maxlength="255" placeholder=t.s("rules-domain", "example.com") />
                </label>
                <label class="dk-field">
                    <span>{t.s("rules-kind-label", "Rule type")}</span>
                    <select name="kind">
                        <option value="DENY">{t.s("rules-deny", "Block")}</option>
                        <option value="ALLOW">{t.s("rules-allow", "Allow")}</option>
                    </select>
                </label>
                <label class="dk-field">
                    <span>{t.s("rules-note", "Note (optional)")}</span>
                    <input name="note" maxlength="200" />
                </label>
            </div>
            {send(t.s("rules-add", "Add rule"), false)}
        </form>
    };
    let list = match answers.found::<Rules>(1) {
        None => desk::trouble(),
        Some(of) if of.items.is_empty() => hollow(t.s("rules-empty", "No rules yet."), "", None),
        Some(of) => {
            let rows = of
                .items
                .into_iter()
                .map(|r| {
                    let (said, tone) = if r.kind == "DENY" {
                        (t.s("rules-deny", "Block"), Tone::Bad)
                    } else {
                        (t.s("rules-allow", "Allow"), Tone::Good)
                    };
                    let remove = Act::new(
                        t.s("rules-remove", "Remove rule"),
                        "DELETE",
                        href(TO, &[("domain", Some(&r.domain))]),
                    )
                    .view();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p class="dk-line">
                                    {desk::badge(said, tone)}
                                    <code dir="ltr">{r.domain}</code>
                                    {r.note.map(|n| view! { <span class="dk-note" dir="auto">{n}</span> })}
                                </p>
                            </div>
                            {remove}
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! {
        <p class="dk-about">
            {t.s(
                "rules-intro",
                "Links to blocked domains, and to domains that only just started appearing, open a warning page first. Allowed domains skip the new-domain warning.",
            )}
        </p>
        {add}
        {list}
    }
    .into_any()
}

fn view_as(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-safety");
    let user = asked_of(address).to_owned();
    let placeholder = t.s("viewas-placeholder", "Handle or user id");
    let form = desk::filters(
        "/admin/safety",
        vec![("tab", "view-as".to_owned())],
        desk::field(placeholder, view! { <input name="user" required="" value=user.clone() /> }),
    );
    let found = if user.is_empty() {
        None
    } else {
        Some(match answers.found::<ViewAs>(1) {
            Some(of) => seen(of),
            None => {
                let said = answers
                    .0
                    .get(1)
                    .and_then(|a| serde_json::from_slice::<serde_json::Value>(&a.body).ok())
                    .and_then(|b| b["error"].as_str().map(str::to_owned))
                    .unwrap_or_else(|| t.s("viewas-failed", "Lookup failed").to_owned());
                view! { <p class="dk-empty" role="alert">{said}</p> }.into_any()
            }
        })
    };
    view! {
        <p class="dk-about">
            {t.s(
                "viewas-intro",
                "See a member’s mutes, blocks, plan and the top of their For You feed. Read-only, and every lookup is recorded in the audit log.",
            )}
        </p>
        {form}
        {found}
    }
    .into_any()
}

fn seen(of: ViewAs) -> AnyView {
    let t = use_t("f-safety");
    let label = |w: &Who| w.handle.clone().or_else(|| w.name.clone()).or_else(|| w.id.clone()).unwrap_or_default();
    let none = t.s("viewas-none", "None");
    let list = |title: &'static str, all: Vec<String>| {
        let n = all.len();
        let said = if all.is_empty() { none.to_owned() } else { all.join(", ") };
        view! {
            <section class="dk-sheet">
                <h3>{title} " (" {n} ")"</h3>
                <p class="ad-pre" dir="auto">{said}</p>
            </section>
        }
    };
    let who = of.member.handle.or(of.member.name).unwrap_or(of.member.id);
    let day = |at: &str| Moment::read(at).map_or_else(|| at.to_owned(), |m| m.day(crate::dates::Day::Medium));
    let mut meta = t
        .with(
            "viewas-meta",
            "Plan: {{tier}} · joined {{date}}",
            &[("tier", &of.entitlements.tier), ("date", &day(&of.member.created_at))],
        )
        .into_owned();
    if let Some(until) = of.member.banned_until.as_deref() {
        meta.push_str(" · ");
        meta.push_str(&t.with("viewas-banned", "suspended until {{date}}", &[("date", &day(until))]));
    }
    let feed = of
        .feed
        .into_iter()
        .map(|i| {
            let text = if i.text.is_empty() { format!("({})", i.kind) } else { i.text };
            let author = i.author.unwrap_or(i.kind);
            view! { <li dir="auto"><b>{author}</b> " " {text}</li> }
        })
        .collect_view();
    view! {
        <section class="dk-section">
            <h2 dir="auto">{who}</h2>
            <p class="dk-note">{meta}</p>
            <div class="ad-pair">
                {list(t.s("viewas-mutes", "Muted accounts"), of.mutes.iter().map(label).collect())}
                {list(t.s("viewas-blocks", "Blocked accounts"), of.blocks.iter().map(label).collect())}
                {list(t.s("viewas-blocked-by", "Blocked by"), of.blocked_by.iter().map(label).collect())}
                {list(t.s("viewas-words", "Muted words"), of.muted_words)}
            </div>
            <h3>{t.s("viewas-feed", "Top of their For You feed")}</h3>
            <ol class="ad-list">{feed}</ol>
        </section>
    }
    .into_any()
}

// ── Sweeps ──

#[derive(Deserialize)]
struct Sweeps {
    sweeps: Vec<Sweep>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sweep {
    id: String,
    subject_id: String,
    subject_name: String,
    admin_id: String,
    admin_name: String,
    from: String,
    to: String,
    reason: String,
    status: String,
    phase: String,
    post_count: u64,
    reply_count: u64,
    removed_count: u64,
    restored_count: u64,
    error: Option<String>,
    created_at: String,
    can_undo: bool,
}

/// What `browser/admin_more.rs` says about a sweep: the reasons for a refusal and the words of a preview. The server
/// writes them into the pages that sweep, and into no other.
pub(super) fn sweep_words(subject: String) -> impl IntoView {
    let t = use_t("admin-spam-sweep");
    view! {
        <span
            hidden=""
            data-sweep-words=""
            data-subject-label=subject
            data-users=localized("/admin/users")
            data-r-subject-not-found=t.s("refusal-subject-not-found", "That account was not found.")
            data-r-subject-admin=t.s("refusal-subject-admin", "An admin account cannot be swept.")
            data-r-subject-deleted=t.s("refusal-subject-deleted", "That account has been deleted.")
            data-r-window-order=t.s("refusal-window-order", "The window must end after it starts.")
            data-r-window-too-long=t.s("refusal-window-too-long", "A window is at most 30 days.")
            data-r-window-future=t.s("refusal-window-future", "The window cannot end in the future.")
            data-r-over-limit=t.s("refusal-over-limit", "The window holds more than 5,000 items. Choose a shorter window.")
            data-r-nothing-to-remove=t.s("refusal-nothing-to-remove", "There is nothing to remove in that window.")
            data-r-not-a-preview=t.s("refusal-not-a-preview", "This sweep was already started.")
            data-r-preview-expired=t.s("refusal-preview-expired", "This preview is out of date. Preview it again.")
            data-r-already-running=t.s("refusal-already-running", "Another sweep of this account is still running.")
            data-r-confirm-limit=t.s("refusal-confirm-limit", "You have started ten sweeps in the last hour. Try later.")
            data-r-not-undoable=t.s("refusal-not-undoable", "This sweep cannot be undone.")
            data-r-not-found=t.s("refusal-not-found", "That sweep was not found.")
            data-r-generic=t.s("refusal-generic", "Something went wrong. Try again.")
            data-preview-title=t.s("preview-title", "Preview")
            data-counts=t.s("preview-counts", "{{posts}} posts and {{replies}} replies in the window.")
            data-over=t.s(
                "preview-over-limit",
                "The window holds more than 5,000 items, so it cannot be started. Choose a shorter window.",
            )
            data-age-label=t.s("account-age", "Account age")
            data-age=t.s("account-age-days", "{{days}} days")
            data-strikes-label=t.s("account-strikes", "Earlier strikes")
            data-strikes=t.s("account-strikes-value", "{{total}} ({{active}} active)")
            data-engaged-label=t.s("account-engaged", "With replies or likes from others")
            data-sample-title=t.s("sample-title", "Newest items")
            data-sample-empty=t.s("sample-empty", "(no text)")
            data-sample-post=t.s("sample-post", "Post")
            data-sample-reply=t.s("sample-reply", "Reply")
            data-ban-hint=t.s("ban-hint", "A sweep never bans the account.")
            data-ban-link=t.s("ban-link", "Suspend the account separately")
            data-back=t.s("back", "Back")
            data-start=t.s("start-action", "Remove {{number}} items")
            data-confirm-title=t.s("confirm-title", "Remove {{number}} items?")
            data-confirm-body=t
                .s("confirm-body", "They disappear from every feed and the member gets one notice. You can undo the sweep.")
            data-confirm-old=t.s("confirm-old-account", "This account is {{days}} days old.")
            data-confirm-yes=t.s("confirm-action", "Remove content")
            data-started=t.s("started", "The sweep is running. Follow it under Spam sweeps.")
        ></span>
    }
}

pub(in super::super) fn sweeps_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/sweeps".to_owned()])
}

pub(in super::super) fn sweeps(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-spam-sweep");
    let body = match answers.found::<Sweeps>(1) {
        None => view! { <p class="dk-empty" role="alert">{t.s("load-error", "The sweeps could not be loaded.")}</p> }
            .into_any(),
        Some(of) if of.sweeps.is_empty() => hollow(
            t.s("empty-title", "No sweeps yet"),
            t.s("empty-description", "Start one from a member's admin view or from the lookup."),
            Some(
                view! {
                    <div class="dk-rows__do">
                        {super::parts::to("/admin/users".to_owned(), desk::name_of("/admin/users"))}
                        {super::parts::to("/admin/lookup".to_owned(), desk::name_of("/admin/lookup"))}
                    </div>
                }
                .into_any(),
            ),
        ),
        Some(of) => {
            // A run in progress is followed; otherwise the list is at rest.
            let running = of.sweeps.iter().any(|s| s.status == "RUNNING");
            let rows = of.sweeps.into_iter().map(swept).collect_view();
            view! {
                <ul class="dk-rows" data-more="">{rows}</ul>
                {running.then(|| view! { <span hidden="" data-dk-every="5"></span> })}
                {sweep_words(String::new())}
            }
            .into_any()
        }
    };
    let frame = Frame::of("/admin/sweeps").title(t.s("page-title", "Spam sweeps")).about(t.s(
        "page-description",
        "Posts and replies removed in one step, with who removed them and why. Start a sweep from a member's admin view or from the lookup.",
    ));
    desk::page(address, answers, frame, body)
}

fn swept(s: Sweep) -> impl IntoView + use<> {
    let t = use_t("admin-spam-sweep");
    let (status, tone) = match s.status.as_str() {
        "RUNNING" => (t.s("status-running", "Running"), Tone::Warn),
        "DONE" => (t.s("status-done", "Done"), Tone::Good),
        "FAILED" => (t.s("status-failed", "Failed"), Tone::Bad),
        "UNDONE" => (t.s("status-undone", "Undone"), Tone::Plain),
        _ => (t.s("status-preview", "Preview"), Tone::Plain),
    };
    let progress = if s.status == "PREVIEW" || s.phase == "remove" {
        t.with(
            "row-removed",
            "{{removed}} of {{total}} removed",
            &[("removed", &desk::num(s.removed_count)), ("total", &desk::num(s.post_count + s.reply_count))],
        )
        .into_owned()
    } else {
        t.with(
            "row-restored",
            "{{restored}} of {{total}} restored",
            &[("restored", &desk::num(s.restored_count)), ("total", &desk::num(s.removed_count))],
        )
        .into_owned()
    };
    let admin = if s.admin_name.is_empty() { &s.admin_id } else { &s.admin_name };
    let by = t.with("row-admin", "by {{name}}", &[("name", admin)]).into_owned();
    let subject = if s.subject_name.is_empty() { s.subject_id.clone() } else { s.subject_name };
    let to = localized(&href("/admin/users", &[("open", Some(&s.subject_id))]));
    let undo = s.can_undo.then(|| {
        let body = t
            .count(
                "undo-body",
                "Up to {{number}} item come back, except any that were removed again or deleted by their author. Its strike is withdrawn and the member gets one notice.",
                "Up to {{number}} items come back, except any that were removed again or deleted by their author. Its strike is withdrawn and the member gets one notice.",
                s.removed_count as usize,
            )
            .replace("{{number}}", &desk::num(s.removed_count));
        view! {
            <div class="dk-rows__do">
                <button
                    type="button"
                    class="dk-btn"
                    data-undo=["/api/admin/sweeps/", &segment(&s.id), "/undo"].concat()
                    data-ask=t.s("undo-title", "Undo this sweep?")
                    data-about=body
                    data-yes=t.s("undo-action", "Undo sweep")
                    data-said=t.s("undo-started", "The undo is running.")
                >
                    {t.s("undo-button", "Undo")}
                </button>
            </div>
        }
    });
    view! {
        <li>
            <b class="ad-figure">{desk::num(s.removed_count)}</b>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <a class="ad-title" href=to dir="auto">{subject}</a>
                    {desk::badge(status, tone)}
                </p>
                <p class="dk-line dk-note">{desk::when(&s.from)} "→" {desk::when(&s.to)}</p>
                <p class="dk-line dk-note">
                    <span>{progress}</span>
                    <span dir="auto">{by}</span>
                    {desk::when(&s.created_at)}
                </p>
                <p dir="auto">{s.reason}</p>
                {s.error.map(|e| view! { <p class="ad-bad">{e}</p> })}
            </div>
            {undo}
        </li>
    }
}

// ── Webhooks ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hooks {
    webhooks: Vec<Hook>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hook {
    id: String,
    owner: Who,
    url: String,
    events: Vec<String>,
    status: String,
    failure_count: u64,
    last_delivery_at: Option<String>,
    figures: Figures,
    admin_disabled_at: Option<String>,
    admin_disabled_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Figures {
    deliveries: u64,
    failure_rate: Option<f64>,
    median_ms: Option<u64>,
}

#[derive(Deserialize)]
struct Detail {
    deliveries: Vec<Delivery>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    event: String,
    created_at: String,
    status: String,
    response_status: Option<u16>,
    duration_ms: Option<u64>,
    error: Option<String>,
}

fn filter_of(address: &Address) -> &'static str {
    match address.query("filter") {
        Some("auto_disabled") => "auto_disabled",
        Some("admin_disabled") => "admin_disabled",
        Some("all") => "all",
        _ => "failing",
    }
}

pub(in super::super) fn webhooks_asks(address: &Address) -> Vec<String> {
    let filter = filter_of(address);
    let owner = address.query("owner").map(str::trim).filter(|s| !s.is_empty());
    let host = address.query("host").map(|h| h.trim().to_lowercase()).filter(|s| !s.is_empty());
    let mut asks = vec![href(
        "/api/admin/webhooks",
        &[
            ("filter", (filter != "all").then_some(filter)),
            ("owner", owner),
            ("host", host.as_deref()),
            ("cursor", address.query("cursor")),
        ],
    )];
    if let Some(open) = address.query("open").filter(|s| !s.is_empty()) {
        asks.push(["/api/admin/webhooks/", &segment(open)].concat());
    }
    desk::asks(asks)
}

pub(in super::super) fn webhooks(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin-webhooks");
    let filter = filter_of(address);
    let owner = address.query("owner").unwrap_or_default().to_owned();
    let host = address.query("host").unwrap_or_default().to_owned();
    let tabs = desk::tabs(
        t.s("filter-label", "Filter webhooks"),
        "/admin/webhooks",
        "filter",
        filter,
        vec![
            ("failing", t.s("filter-failing", "Failing").to_owned(), None),
            ("auto_disabled", t.s("filter-auto-disabled", "Auto-disabled").to_owned(), None),
            ("admin_disabled", t.s("filter-admin-disabled", "Disabled by admin").to_owned(), None),
            ("all", t.s("filter-all", "All").to_owned(), None),
        ],
    );
    let search = desk::filters(
        "/admin/webhooks",
        if filter == "failing" { vec![] } else { vec![("filter", filter.to_owned())] },
        view! {
            {desk::field(
                t.s("owner-label", "Filter by owner handle"),
                view! {
                    <input
                        type="search"
                        name="owner"
                        value=owner.clone()
                        maxlength="41"
                        pattern=r"@?[A-Za-z0-9_.\-]{1,40}"
                        title=t.s("owner-invalid", "A handle has letters, digits, dots, dashes and underscores.")
                        placeholder=t.s("owner-placeholder", "Owner handle")
                    />
                },
            )}
            {desk::field(
                t.s("host-label", "Filter by destination host"),
                view! {
                    <input
                        type="search"
                        name="host"
                        value=host.clone()
                        maxlength="253"
                        pattern=r"[^\s\/?#@:]{1,253}"
                        title=t.s("host-invalid", "Enter a host such as hooks.example.com, with no path.")
                        placeholder=t.s("host-placeholder", "Destination host")
                    />
                },
            )}
        },
    );
    let past = address.query("cursor").is_some();
    let body = match answers.found::<Hooks>(1) {
        None => {
            view! { <p class="dk-empty" role="alert">{t.s("load-failed", "The webhooks did not load.")}</p> }.into_any()
        }
        Some(of) if of.webhooks.is_empty() => hollow(
            t.s("empty-title", "No webhooks match"),
            "",
            (filter != "all").then(|| {
                super::parts::to(href("/admin/webhooks", &[("filter", Some("all"))]), t.s("filter-all", "All"))
            }),
        ),
        Some(of) => {
            let open = address.query("open").unwrap_or_default();
            let cursor = address.query("cursor").unwrap_or_default();
            let rows = of
                .webhooks
                .into_iter()
                .map(|h| {
                    let shown = h.id == open;
                    let toggle = href(
                        "/admin/webhooks",
                        &[
                            ("filter", (filter != "failing").then_some(filter)),
                            ("owner", (!owner.is_empty()).then_some(owner.as_str())),
                            ("host", (!host.is_empty()).then_some(host.as_str())),
                            ("cursor", (!cursor.is_empty()).then_some(cursor)),
                            ("open", (!shown).then_some(h.id.as_str())),
                        ],
                    );
                    hook(h, localized(&toggle), shown.then(|| deliveries(answers)))
                })
                .collect_view();
            let next = more(
                "/admin/webhooks",
                &[("filter", if filter == "failing" { "" } else { filter }), ("owner", &owner), ("host", &host)],
                of.next_cursor,
                past,
                (t.s("show-more", "Show more"), use_t("admin").s("desk-newest", "Back to the newest")),
            );
            view! { <ul class="dk-rows">{rows}</ul> {next} }.into_any()
        }
    };
    let frame = Frame::of("/admin/webhooks").title(t.s("page-title", "Webhooks")).about(t.s(
        "page-description",
        "Endpoints that are failing or off, with 24-hour delivery figures. Turn one off with a reason its owner reads.",
    ));
    desk::page(address, answers, frame, view! { {tabs} {search} {body} })
}

fn hook(h: Hook, toggle: String, shown: Option<AnyView>) -> impl IntoView + use<> {
    let t = use_t("admin-webhooks");
    let (status, tone) = match h.status.as_str() {
        "active" => (t.s("status-active", "Active"), Tone::Good),
        "failing" => (t.s("status-failing", "Failing"), Tone::Bad),
        "disabled" => (t.s("status-disabled", "Off (by owner)"), Tone::Plain),
        "auto_disabled" => (t.s("status-auto-disabled", "Auto-disabled"), Tone::Bad),
        _ => (t.s("status-admin-disabled", "Disabled by admin"), Tone::Bad),
    };
    let to = ["/api/admin/webhooks/", &segment(&h.id)].concat();
    let change = if h.status == "admin_disabled" {
        Act::new(t.s("lift", "Lift block"), "PATCH", to)
            .body(json!({ "disable": null }))
            .ask(
                t.s("lift-title", "Lift the admin block?"),
                t.s("lift-description", "The webhook stays off until its owner turns it on again."),
            )
            .done(t.s("lifted-toast", "Block lifted. The webhook is still off."))
            .view()
    } else {
        ask(
            t.s("turn-off", "Turn off"),
            true,
            view! {
                <form
                    class="dk-form"
                    data-send="PATCH"
                    data-to=to
                    data-said=t.s("disabled-toast", "Webhook turned off.")
                    data-failed=t.s("change-failed", "That change did not save. Try again.")
                >
                    <p><b>{t.s("disable-title", "Turn off this webhook")}</b></p>
                    <label class="dk-field">
                        <span>{t.s("disable-label", "Reason (the owner can read it)")}</span>
                        <textarea name="disable.reason" rows="2" minlength="3" maxlength="300" required=""></textarea>
                    </label>
                    {send(t.s("disable-confirm", "Turn off"), true)}
                </form>
            },
        )
    };
    let owner = h.owner.handle.map_or_else(|| t.s("owner-unknown", "No handle").to_owned(), |o| format!("@{o}"));
    let rate = h.figures.failure_rate.map_or_else(
        || t.s("row-rate-none", "no failure rate").to_owned(),
        |r| {
            let rate = format!("{}%", desk::decimal((r * 1000.0).round() / 10.0));
            t.with("row-rate", "{{rate}} failed", &[("rate", &rate)]).into_owned()
        },
    );
    let median = h.figures.median_ms.map_or_else(
        || t.s("row-median-none", "no median time").to_owned(),
        |ms| t.with("row-median", "median {{ms}} ms", &[("ms", &desk::num(ms))]).into_owned(),
    );
    let last = match h.last_delivery_at.as_deref() {
        Some(at) => {
            let line = t.s("row-last-delivery", "last delivery {{date}}");
            let (before, after) = line.split_once("{{date}}").unwrap_or((line, ""));
            view! { <span>{before} {desk::when(at)} {after}</span> }.into_any()
        }
        None => view! { <span>{t.s("row-never-delivered", "never delivered")}</span> }.into_any(),
    };
    let note = h.admin_disabled_at.map(|at| {
        let day: String = at.chars().take(10).collect();
        t.with(
            "row-admin-note",
            "Turned off {{date}}: {{reason}}",
            &[("date", &day), ("reason", &h.admin_disabled_reason.unwrap_or_default())],
        )
        .into_owned()
    });
    view! {
        <li>
            <b class="ad-figure">{desk::num(h.failure_count)}</b>
            <div class="dk-rows__what">
                <p class="dk-line">
                    <code dir="ltr">{h.url}</code>
                    {desk::badge(status, tone)}
                    <bdi class="dk-note">{owner}</bdi>
                </p>
                <p class="dk-note" dir="ltr">{h.events.join(", ")}</p>
                <p class="dk-line dk-note">
                    <span>{t.with("row-failures", "Failures in a row: {{n}}", &[("n", &h.failure_count)]).into_owned()}</span>
                    {last}
                    <span>{t.with("row-24h", "Deliveries in 24 hours: {{n}}", &[("n", &h.figures.deliveries)]).into_owned()}</span>
                    <span>{rate}</span>
                    <span>{median}</span>
                </p>
                {note.map(|n| view! { <p class="dk-note" dir="auto">{n}</p> })}
            </div>
            <div class="dk-rows__do">
                {change}
                <a class="dk-btn dk-btn--quiet" href=toggle aria-expanded=shown.is_some().to_string()>
                    {if shown.is_some() {
                        t.s("hide-deliveries", "Hide deliveries")
                    } else {
                        t.s("show-deliveries", "Recent deliveries")
                    }}
                </a>
            </div>
            {shown}
        </li>
    }
}

/// The last 50 deliveries of one endpoint.
fn deliveries(answers: &Answers) -> AnyView {
    let t = use_t("admin-webhooks");
    let Some(of) = answers.found::<Detail>(2) else {
        return view! { <p role="alert" class="ad-record">{t.s("deliveries-failed", "The deliveries did not load.")}</p> }
            .into_any();
    };
    if of.deliveries.is_empty() {
        return view! { <p class="ad-record dk-note">{t.s("deliveries-empty", "No deliveries yet.")}</p> }.into_any();
    }
    let rows = of
        .deliveries
        .into_iter()
        .map(|d| {
            let status = match d.status.as_str() {
                "DELIVERED" => t.s("delivery-delivered", "Delivered"),
                "FAILED" => t.s("delivery-failed", "Failed"),
                _ => t.s("delivery-pending", "Pending"),
            };
            let response = d.response_status.map_or_else(
                || t.s("delivery-no-response", "no response").to_owned(),
                |s| t.with("delivery-response", "HTTP {{status}}", &[("status", &s)]).into_owned(),
            );
            let took = d.duration_ms.map_or_else(
                || t.s("delivery-no-duration", "no time").to_owned(),
                |ms| t.with("delivery-duration", "{{ms}} ms", &[("ms", &desk::num(ms))]).into_owned(),
            );
            view! {
                <li>
                    <p class="dk-line">
                        <code dir="ltr">{d.event}</code>
                        {desk::when(&d.created_at)}
                        <span>{status}</span>
                        <span>{response}</span>
                        <span>{took}</span>
                    </p>
                    {d.error.map(|e| view! { <p class="dk-note" dir="auto">{e}</p> })}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="ad-record ad-list">{rows}</ul> }.into_any()
}
