//! /admin/users (`users.tsx`): every account, and one member's whole record (`?open=<id>`): strikes, timeouts,
//! suspension, coins (`CoinAdjustDialog.tsx`), membership, secure account, notes, owned communities and the spam sweep.
//! What the desk cannot say in markup is in `browser/admin_people.rs`.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone, Who};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Users {
    items: Vec<Member>,
    next_cursor: Option<String>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Member {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    email: Option<String>,
    image: Option<String>,
    #[serde(default)]
    is_admin: bool,
    #[serde(default)]
    is_verified: bool,
    #[serde(default)]
    is_bot: bool,
    profile: Option<Profile>,
    #[serde(rename = "_count")]
    count: Made,
    #[serde(default)]
    active_strikes: u64,
    #[serde(default)]
    active_restrictions: u64,
    #[serde(default)]
    banned: bool,
    #[serde(default)]
    deleted: bool,
}

#[derive(Deserialize, Clone)]
struct Profile {
    coins: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Made {
    user_builds: u64,
    rmharks: u64,
}

impl Member {
    fn said(&self) -> String {
        [&self.name, &self.handle, &self.username]
            .into_iter()
            .flatten()
            .find(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| self.id.clone())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    active_strikes: u64,
    strikes: Vec<Strike>,
    restrictions: Vec<Restriction>,
    banned_until: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Strike {
    reason: String,
    created_at: String,
    active: bool,
    appeal_status: String,
    entity_type: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Restriction {
    id: String,
    feature: String,
    reason: String,
    expires_at: Option<String>,
    lifted_at: Option<String>,
    active: bool,
}

#[derive(Deserialize)]
struct Coins {
    balance: f64,
    reconciliation: Reconciliation,
    adjustments: Vec<Adjustment>,
}

#[derive(Deserialize)]
struct Reconciliation {
    drift: f64,
    ok: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Adjustment {
    id: String,
    delta: f64,
    reason: String,
    note: Option<String>,
    created_at: String,
    admin: Option<Who>,
    reversed: bool,
    is_reversal: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Secure {
    sessions: u64,
    api_keys: u64,
    rmh_code_tokens: u64,
    webhooks: u64,
    calendar_feed: bool,
    passkeys: Vec<Passkey>,
    accounts: Vec<Linked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Passkey {
    name: Option<String>,
    created_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Linked {
    provider_id: String,
    created_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
    total: u64,
    choices: Choices,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: Option<String>,
    #[serde(default)]
    edited_from: Vec<String>,
    pinned: bool,
    created_at: String,
    author: Option<Who>,
    editable_until: Option<String>,
    report: Option<About>,
    strike: Option<About>,
    deleted: Option<Deleted>,
}

#[derive(Deserialize)]
struct About {
    reason: String,
}

#[derive(Deserialize)]
struct Deleted {
    at: String,
    by: Option<Who>,
}

#[derive(Deserialize)]
struct Choices {
    reports: Vec<Choice>,
    strikes: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    id: String,
    reason: String,
    created_at: String,
}

#[derive(Deserialize)]
struct Owned {
    communities: Vec<Community>,
}

#[derive(Deserialize)]
struct Community {
    slug: String,
    name: String,
    orphan: Option<serde_json::Value>,
    moderators: Vec<Who>,
}

fn asked<'a>(address: &'a Address, name: &str) -> Option<&'a str> {
    address.query(name).map(str::trim).filter(|v| !v.is_empty())
}

/// The search, unless it is an e-mail address: that never goes into another address.
fn search(address: &Address) -> Option<&str> {
    asked(address, "q").filter(|q| !q.find('@').is_some_and(|at| at > 0))
}

fn accounts(address: &Address) -> &'static str {
    match address.query("accounts") {
        Some("people") => "people",
        Some("bots") => "bots",
        _ => "all",
    }
}

fn open(address: &Address) -> Option<&str> {
    asked(address, "open")
        .filter(|id| id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

/// This page with the search and tab kept, and `more` besides.
fn at(address: &Address, more: &[(&str, Option<&str>)]) -> String {
    let kind = accounts(address);
    let mut pairs: Vec<(&str, Option<&str>)> =
        vec![("accounts", (kind != "all").then_some(kind)), ("q", search(address))];
    pairs.extend_from_slice(more);
    href("/admin/users", &pairs)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    let kind = accounts(address);
    let list = href(
        "/api/admin/users",
        &[
            ("q", asked(address, "q")),
            ("accounts", (kind != "all").then_some(kind)),
            ("cursor", asked(address, "cursor")),
        ],
    );
    let mut all = vec![list];
    if let Some(id) = open(address) {
        let base = ["/api/admin/users/", &segment(id)].concat();
        all.push([base.as_str(), "/moderation"].concat());
        all.push([base.as_str(), "/coins"].concat());
        all.push([base.as_str(), "/secure"].concat());
        all.push(href(
            &[base.as_str(), "/notes"].concat(),
            &[("q", asked(address, "nq")), ("cursor", asked(address, "nc"))],
        ));
        all.push([base.as_str(), "/owned-communities"].concat());
        all.push(href("/api/admin/users", &[("id", Some(id))]));
    }
    desk::asks(all)
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let kind = accounts(address);
    let tabs = desk::tabs(
        t.s("filter-accounts", "Filter accounts"),
        "/admin/users",
        "accounts",
        kind,
        vec![
            ("all", t.s("filter-all", "All").to_owned(), None),
            ("people", t.s("filter-people", "People").to_owned(), None),
            ("bots", t.s("filter-bots", "Bots").to_owned(), None),
        ],
    );
    let q = asked(address, "q").unwrap_or_default().to_owned();
    let keep = if kind == "all" { Vec::new() } else { vec![("accounts", kind.to_owned())] };
    let placeholder = t.s("search-placeholder", "Search by name, handle, or email...");
    let filters = desk::filters(
        "/admin/users",
        keep,
        view! {
            {desk::field(
                t.s("search-label", "Search users"),
                view! { <input type="search" name="q" value=q placeholder=placeholder autocomplete="off" data-people-search="" /> },
            )}
        },
    );
    let users = answers.found::<Users>(1);
    let record = open(address).map(|id| {
        let named = answers.found::<Users>(7);
        let member = [users.as_ref(), named.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(|u| u.items.iter())
            .find(|m| m.id == id)
            .cloned();
        panel(address, answers, id, member)
    });
    let list = match users {
        None => desk::trouble(),
        Some(u) if u.items.is_empty() => desk::empty(t.s("no-users-found", "No users found matching your search.")),
        Some(u) => {
            let more = u.next_cursor.filter(|_| u.has_more).map(|cursor| {
                let to = localized(&at(address, &[("cursor", Some(&cursor))]));
                view! { <p><a class="dk-btn" href=to>{t.s("desk-more", "Show more")}</a></p> }
            });
            let rows = u.items.into_iter().map(|m| row(address, m)).collect();
            let table = desk::table(
                t.s("page-title", "Manage Users"),
                vec![
                    desk::col(t.s("col-user", "User")),
                    desk::num_col(t.s("desk-col-builds", "Builds")),
                    desk::num_col(t.s("desk-col-posts", "Posts")),
                    desk::num_col(t.s("desk-col-coins", "Coins")),
                    desk::num_col(t.s("desk-col-strikes", "Strikes")),
                    desk::col(t.s("col-actions", "Actions")),
                ],
                rows,
            );
            view! { <div class="dk-people">{table}</div> {more} }.into_any()
        }
    };
    let words = view! {
        <span
            hidden=""
            data-people-words=""
            data-lookup=localized("/admin/lookup")
        ></span>
    };
    let frame = Frame::of("/admin/users").title(t.s("page-title", "Manage Users"));
    desk::page(address, answers, frame, view! { {record} {tabs} {filters} {list} {words} })
}

fn row(address: &Address, m: Member) -> AnyView {
    let t = use_t("admin");
    let id = m.id.clone();
    let me = use_user().is_some_and(|u| u.id == m.id);
    let who = desk::who(&Who {
        id: Some(m.id.clone()),
        name: Some(m.said()),
        image: m.image.clone(),
        handle: m.handle.clone(),
        username: None,
        email: None,
    });
    let secondary = m.email.clone().or_else(|| m.is_bot.then(|| t.s("bot-no-email", "Automated account").to_owned()));
    let handle_form = (!m.is_admin).then(|| {
        let label = t.s("title-change-handle", "Change handle");
        let current = m.handle.clone().unwrap_or_default();
        view! {
            <details>
                <summary class="dk-btn dk-btn--quiet">{label}</summary>
                <form class="dk-line" data-send="PATCH" data-to="/api/admin/users">
                    <input type="hidden" name="userId" value=id.clone() />
                    <span>"@"</span>
                    <input name="handle" value=current maxlength="20" pattern="[a-z0-9_]+" required="" data-lower="" aria-label=label />
                    <button type="submit" class="dk-btn">{t.s("save-handle", "Save handle")}</button>
                </form>
            </details>
        }
    });
    let coins = m.profile.as_ref().map_or(0.0, |p| p.coins);
    let record = localized(&at(address, &[("open", Some(&m.id))]));
    let flagged = m.active_strikes > 0 || m.active_restrictions > 0 || m.banned;
    let verify = if m.is_verified {
        t.s("title-remove-verification", "Remove Verification")
    } else {
        t.s("title-verify-user", "Verify User")
    };
    let verify = Act::new(verify, "PATCH", "/api/admin/users")
        .body(json!({ "userId": m.id, "isVerified": !m.is_verified }))
        .view();
    let admin = if !m.is_admin {
        Some(
            Act::new(t.s("title-make-admin", "Make Admin"), "PATCH", "/api/admin/users")
                .body(json!({ "userId": m.id, "isAdmin": true }))
                .ask(
                    t.s(
                        "confirm-grant-admin",
                        "Are you sure you want to grant Admin privileges to this user? They will have full access to the database.",
                    ),
                    "",
                )
                .danger()
                .view(),
        )
    } else if me {
        None
    } else {
        Some(
            Act::new(t.s("title-remove-admin", "Remove Admin"), "PATCH", "/api/admin/users")
                .body(json!({ "userId": m.id, "isAdmin": false }))
                .danger()
                .view(),
        )
    };
    view! {
        <tr>
            <td>
                {who}
                <div class="dk-line">
                    {m.is_verified.then(|| desk::badge(t.s("title-verified", "Verified"), Tone::Good))}
                    {m.is_admin.then(|| desk::badge(t.s("title-admin", "Admin"), Tone::Plain))}
                    {m.is_bot.then(|| desk::badge(t.s("badge-bot", "Bot"), Tone::Plain))}
                    {m.banned.then(|| desk::badge(t.s("user-suspended", "Suspended"), Tone::Bad))}
                    {(m.active_restrictions > 0)
                        .then(|| {
                            let said = t
                                .count(
                                    "user-timeouts",
                                    "{{count}} timeout",
                                    "{{count}} timeouts",
                                    m.active_restrictions as usize,
                                )
                                .into_owned();
                            desk::badge(said, Tone::Bad)
                        })}
                    {secondary.map(|s| view! { <span class="dk-note">{s}</span> })}
                </div>
                {handle_form}
            </td>
            {figure(t.s("desk-col-builds", "Builds"), m.count.user_builds as f64)}
            {figure(t.s("desk-col-posts", "Posts"), m.count.rmharks as f64)}
            {figure(t.s("desk-col-coins", "Coins"), coins)}
            {figure(t.s("desk-col-strikes", "Strikes"), m.active_strikes as f64)}
            <td>
                <div class="dk-rows__do">
                    <a class=if flagged { "dk-btn dk-btn--danger" } else { "dk-btn" } href=record>
                        {t.s("desk-record", "Record")}
                    </a>
                    {verify}
                    {admin}
                </div>
            </td>
        </tr>
    }
    .into_any()
}

/// A number's cell that says what it counts where the table has no heads (a phone).
fn figure(label: &'static str, value: f64) -> AnyView {
    let said = desk::decimal(value);
    view! { <td data-num="" data-v=value.to_string() data-label=label>{said}</td> }.into_any()
}

fn feature_said(feature: &str) -> &'static str {
    let t = use_t("c-moderation");
    match feature {
        "post" => t.s("restriction-feature-post", "Posting"),
        "comment" => t.s("restriction-feature-comment", "Replying"),
        "message" => t.s("restriction-feature-message-chats", "Messages and chats"),
        "community" => t.s("restriction-feature-community", "Creating communities"),
        "space" => t.s("restriction-feature-space", "Hosting spaces"),
        "vibe" => t.s("restriction-feature-vibe", "Building vibes"),
        "persona" => t.s("restriction-feature-persona", "Creating personas"),
        _ => "",
    }
}

const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];

/// The lengths a timeout or a suspension comes in; empty is permanent.
fn durations(label: &'static str) -> AnyView {
    let t = use_t("c-moderation");
    let options = [Some(1), Some(3), Some(7), Some(30), Some(90), None]
        .into_iter()
        .map(|days: Option<usize>| {
            let value = days.map(|d| d.to_string()).unwrap_or_default();
            let said = days.map_or_else(
                || t.s("restriction-permanent", "Permanent").to_owned(),
                |d| t.count("restriction-days", "{{count}} day", "{{count}} days", d).into_owned(),
            );
            let on = days == Some(7);
            view! { <option value=value selected=on>{said}</option> }
        })
        .collect_view();
    desk::field(label, view! { <select name="durationDays" data-as="number" data-null="">{options}</select> })
}

/// A form behind a button.
fn fold(label: impl Into<String>, open: bool, body: impl IntoView + 'static) -> AnyView {
    let label = label.into();
    view! {
        <details class="dk-fold" open=open>
            <summary class="dk-btn">{label}</summary>
            {body}
        </details>
    }
    .into_any()
}

fn panel(address: &Address, answers: &Answers, id: &str, member: Option<Member>) -> AnyView {
    let t = use_t("admin");
    let name = member.as_ref().map_or_else(|| id.to_owned(), Member::said);
    let is_admin = member.as_ref().is_some_and(|m| m.is_admin);
    let deleted = member.as_ref().is_some_and(|m| m.deleted);
    let base = ["/api/admin/users/", &segment(id)].concat();
    let close = localized(&at(address, &[]));

    let record = match answers.found::<Record>(2) {
        None => desk::empty(t.s("mod-load-failed", "Could not load this user’s record.")),
        Some(record) => moderation(&base, record, is_admin),
    };
    let owned = answers.found::<Owned>(6).map(owned);
    let coins = match answers.found::<Coins>(3) {
        None => desk::empty(use_t("coin-adjustments").s("error-load", "Could not load this member’s coins.")),
        Some(coins) => wallet(&base, coins),
    };
    let membership = (!deleted).then(|| membership(&base, &name));
    let secure = (!is_admin).then(|| match answers.found::<Secure>(4) {
        None => desk::empty(use_t("admin-secure-account").s("load-failed", "Could not load this account.")),
        Some(of) => secure(&base, &name, of),
    });
    let notes = match answers.found::<Notes>(5) {
        None => desk::empty(use_t("mod-notes").s("load-failed", "Could not load the notes.")),
        Some(of) => notes(address, id, &base, of),
    };
    let sweep = (!is_admin).then(|| sweep(id, &name, address.query("sweep").is_some()));
    view! {
        <section class="dk-section dk-record" aria-label=name.clone()>
            <div class="dk-head">
                <h2 dir="auto">{name.clone()}</h2>
                <a class="dk-btn" href=close>{t.s("desk-close", "Close")}</a>
            </div>
            <p class="dk-note">
                <code>{id.to_owned()}</code>
            </p>
            {record}
            {owned}
            {notes}
            {coins}
            {membership}
            {secure}
            {sweep}
        </section>
    }
    .into_any()
}

fn moderation(base: &str, record: Record, is_admin: bool) -> AnyView {
    let t = use_t("admin");
    let timeouts = record.restrictions.iter().filter(|r| r.active).count();
    let summary = t
        .with(
            "mod-summary",
            "{{strikes}} active strikes · {{timeouts}} active timeouts",
            &[("strikes", &record.active_strikes), ("timeouts", &timeouts)],
        )
        .into_owned();
    let banned = record.banned_until.clone();
    let until = banned.as_deref().map(|at| {
        view! {
            {desk::badge(t.s("mod-suspended", "Suspended"), Tone::Bad)}
            {desk::when(at)}
        }
    });
    let reason_label = t.s("mod-reason", "Reason (sent to the user)");
    let strike = fold(
        t.s("mod-add-strike", "Add strike"),
        false,
        view! {
            <form
                class="dk-form"
                data-send="POST"
                data-to=[base, "/strike"].concat()
                data-said=t.s("mod-strike-done", "Strike added. The user has been notified.")
            >
                {desk::field(reason_label, view! { <textarea name="reason" rows="2" maxlength="500" required=""></textarea> })}
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("mod-add-strike", "Add strike")}</button>
            </form>
        },
    );
    let timeout = (!is_admin).then(|| {
        let options = FEATURES
            .iter()
            .map(|f| view! { <option value=*f>{feature_said(f)}</option> })
            .collect_view();
        fold(
            t.s("mod-timeout", "Time out from a feature"),
            false,
            view! {
                <form
                    class="dk-form"
                    data-send="POST"
                    data-to=[base, "/restrictions"].concat()
                    data-said=t.s("mod-timeout-done", "Timed out. The user has been notified.")
                >
                    <div class="dk-form__row">
                        {desk::field(t.s("mod-timeout-feature", "Feature"), view! { <select name="feature">{options}</select> })}
                        {durations(t.s("mod-timeout-duration", "Duration"))}
                    </div>
                    {desk::field(reason_label, view! { <textarea name="reason" rows="2" maxlength="500" required=""></textarea> })}
                    <button type="submit" class="dk-btn dk-btn--primary">{t.s("mod-timeout-submit", "Time out")}</button>
                </form>
            },
        )
    });
    let ban = (!is_admin).then(|| {
        if banned.is_some() {
            Act::post(t.s("mod-unban", "Lift suspension"), [base, "/ban"].concat())
                .body(json!({ "unban": true }))
                .done(t.s("mod-unban-done", "Suspension lifted."))
                .view()
        } else {
            fold(
                t.s("mod-ban", "Suspend account"),
                false,
                view! {
                    <form
                        class="dk-form"
                        data-send="POST"
                        data-to=[base, "/ban"].concat()
                        data-said=t.s("mod-ban-done", "Account suspended.")
                    >
                        {durations(t.s("mod-ban-duration", "Suspension length"))}
                        {desk::field(
                            t.s("mod-reason-optional", "Reason (optional)"),
                            view! { <textarea name="reason" rows="2" maxlength="500"></textarea> },
                        )}
                        <button type="submit" class="dk-btn dk-btn--danger">{t.s("mod-ban", "Suspend account")}</button>
                    </form>
                },
            )
        }
    });
    let c = use_t("c-moderation");
    let restrictions = (!record.restrictions.is_empty()).then(|| {
        let rows = record
            .restrictions
            .into_iter()
            .map(|r| {
                let ends = if r.lifted_at.is_some() {
                    view! { <span>{c.s("restriction-lifted", "Lifted early")}</span> }.into_any()
                } else if !r.active {
                    view! { <span>{c.s("restriction-ended", "Ended")}</span> }.into_any()
                } else if let Some(at) = r.expires_at.as_deref() {
                    view! { <span>{c.s("restriction-until", "Ends")} " " {desk::when(at)}</span> }.into_any()
                } else {
                    view! { <span>{c.s("restriction-permanent", "Permanent")}</span> }.into_any()
                };
                let lift = r.active.then(|| {
                    Act::new(
                        c.s("restriction-lift", "Lift"),
                        "DELETE",
                        ["/api/admin/restrictions/", &segment(&r.id)].concat(),
                    )
                    .done(t.s("mod-lift-done", "Restriction lifted."))
                    .view()
                });
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <b>{feature_said(&r.feature)}</b>
                            <span dir="auto">{r.reason}</span>
                            <span class="dk-note">{ends}</span>
                        </div>
                        {lift}
                    </li>
                }
            })
            .collect_view();
        desk::section(t.s("mod-timeouts-heading", "Feature timeouts"), view! { <ul class="dk-rows">{rows}</ul> })
    });
    let strikes = if record.strikes.is_empty() {
        desk::empty(t.s("mod-no-strikes", "No strikes."))
    } else {
        let rows = record
            .strikes
            .into_iter()
            .map(|s| {
                let overturned = s.appeal_status == "OVERTURNED";
                let state = match s.appeal_status.as_str() {
                    "PENDING" => Some(t.s("mod-appeal-pending", "Appeal pending")),
                    "UPHELD" => Some(t.s("mod-appeal-upheld", "Appeal upheld")),
                    "OVERTURNED" => Some(t.s("mod-appeal-overturned", "Overturned")),
                    _ => None,
                };
                let expired = (!s.active && !overturned).then(|| t.s("mod-strike-expired", "Expired"));
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <span dir="auto" style=overturned.then_some("text-decoration:line-through")>{s.reason}</span>
                            <span class="dk-line dk-note">
                                {desk::when(&s.created_at)}
                                {s.entity_type}
                                {state.map(|s| desk::badge(s, Tone::Plain))}
                                {expired.map(|s| desk::badge(s, Tone::Plain))}
                            </span>
                        </div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    view! {
        <p class="dk-line">
            <span>{summary}</span>
            {until}
        </p>
        <div class="dk-folds">{strike} {timeout} {ban}</div>
        {restrictions}
        {desk::section(t.s("mod-strikes-heading", "Strikes"), strikes)}
    }
    .into_any()
}

fn owned(of: Owned) -> Option<AnyView> {
    let t = use_t("community-handover");
    let rows: Vec<_> = of
        .communities
        .into_iter()
        .filter(|c| c.orphan.as_ref().is_some_and(|o| !o.is_null()))
        .map(|c| {
            let body = if c.moderators.is_empty() {
                view! { <p class="dk-note">{t.s("admin-no-moderators", "No moderators to hand it to.")}</p> }.into_any()
            } else {
                let options = c
                    .moderators
                    .iter()
                    .map(|m| {
                        let said =
                            m.handle.as_ref().map_or_else(|| m.name.clone().unwrap_or_default(), |h| format!("@{h}"));
                        view! { <option value=m.id.clone().unwrap_or_default()>{said}</option> }
                    })
                    .collect_view();
                let to = ["/api/admin/communities/", &segment(&c.slug), "/owner"].concat();
                let label = t.with("admin-moderator-for", "New owner of {{name}}", &[("name", &c.name)]).into_owned();
                let done = t.with("assigned", "New owner set for {{name}}.", &[("name", &c.name)]).into_owned();
                view! {
                    <form class="dk-line" data-send="PUT" data-to=to data-said=done>
                        {desk::field(
                            label,
                            view! {
                                <select name="userId" required="">
                                    <option value="">{t.s("choose", "Choose a moderator")}</option>
                                    {options}
                                </select>
                            },
                        )}
                        <button type="submit" class="dk-btn">{t.s("admin-assign", "Assign owner")}</button>
                    </form>
                }
                .into_any()
            };
            view! { <li><div class="dk-rows__what"><b dir="auto">{c.name}</b>{body}</div></li> }
        })
        .collect();
    (!rows.is_empty()).then(|| {
        desk::section(t.s("admin-heading", "Communities without an owner"), view! { <ul class="dk-rows">{rows}</ul> })
    })
}

fn adjustment_reason(reason: &str) -> &'static str {
    let t = use_t("coin-adjustments");
    match reason {
        "correction" => t.s("reason-correction", "Correction"),
        "goodwill" => t.s("reason-goodwill", "Goodwill"),
        "compensation" => t.s("reason-compensation", "Compensation"),
        "exploit_clawback" => t.s("reason-exploit-clawback", "Exploit clawback"),
        "reversal" => t.s("reason-reversal", "Reversal"),
        _ => "",
    }
}

fn signed(value: f64) -> String {
    let said = desk::decimal(value);
    if value > 0.0 { format!("+{said}") } else { said }
}

fn wallet(base: &str, coins: Coins) -> AnyView {
    let t = use_t("coin-adjustments");
    let balance =
        t.with("balance", "Balance: {{amount}} coins", &[("amount", &desk::decimal(coins.balance))]).into_owned();
    let ledger = if coins.reconciliation.ok {
        t.s("ledger-matches", "Ledger matches balance").to_owned()
    } else {
        t.with(
            "ledger-differs",
            "Ledger differs by {{amount}}: balance predates the ledger",
            &[("amount", &desk::decimal(coins.reconciliation.drift.abs()))],
        )
        .into_owned()
    };
    let to = [base, "/coins"].concat();
    let reasons = ["goodwill", "correction", "compensation", "exploit_clawback"]
        .into_iter()
        .map(|r| view! { <option value=r>{adjustment_reason(r)}</option> })
        .collect_view();
    let max = desk::num(1_000_000);
    let form = fold(
        t.s("desk-adjust", "Adjust coins"),
        false,
        view! {
            <form
                class="dk-form"
                data-send="POST"
                data-to=to.clone()
                data-coins=""
                data-over="100000"
                data-need-note=t.s("note-required", "Note (required for a correction)")
                data-need-amount=t.s("confirm-amount", "Type the amount again to confirm")
                data-said=t.s("adjusted", "Coins adjusted.")
            >
                <input type="hidden" name="key" value="" />
                <div class="dk-form__row">
                    {desk::field(
                        t.s("direction", "Direction"),
                        view! {
                            <select name="direction">
                                <option value="add">{t.s("add", "Add")}</option>
                                <option value="remove">{t.s("remove", "Remove")}</option>
                            </select>
                        },
                    )}
                    {desk::field(
                        t.s("amount", "Amount"),
                        view! { <input type="number" name="amount" min="1" max="1000000" step="1" inputmode="numeric" required="" /> },
                    )}
                    {desk::field(
                        t.s("confirm-amount", "Type the amount again to confirm"),
                        view! { <input type="number" name="confirmAmount" inputmode="numeric" /> },
                    )}
                    {desk::field(t.s("reason", "Reason"), view! { <select name="reason">{reasons}</select> })}
                </div>
                <p class="dk-note">{t.with("amount-hint", "A whole number from 1 to {{max}}.", &[("max", &max)]).into_owned()}</p>
                {desk::field(t.s("note", "Note (optional)"), view! { <textarea name="note" rows="2" maxlength="280"></textarea> })}
                <p class="dk-note">{t.s("note-required", "Note (required for a correction)")}</p>
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("desk-apply-coins", "Apply")}</button>
            </form>
        },
    );
    let history = if coins.adjustments.is_empty() {
        desk::empty(t.s("history-empty", "No adjustments yet"))
    } else {
        let rows = coins
            .adjustments
            .into_iter()
            .map(|a| {
                let undo = (!a.reversed && !a.is_reversal).then(|| {
                    let about = t
                        .with(
                            "reverse-body",
                            "This applies {{amount}} coins to the member and cannot be undone.",
                            &[("amount", &signed(-a.delta))],
                        )
                        .into_owned();
                    Act::post(t.s("reverse", "Reverse"), [to.as_str(), "/", &segment(&a.id), "/reverse"].concat())
                        .ask(t.s("reverse-title", "Reverse this adjustment?"), about)
                        .yes(t.s("reverse", "Reverse"))
                        .danger()
                        .done(t.s("reversed-toast", "Adjustment reversed."))
                        .view()
                });
                let by = a.admin.map_or_else(|| t.s("admin-removed", "Former admin").to_owned(), |w| w.said());
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p class="dk-line">
                                <b><bdi>{signed(a.delta)}</bdi></b>
                                <span>{adjustment_reason(&a.reason)}</span>
                                {a.reversed.then(|| desk::badge(t.s("reversed", "Reversed"), Tone::Plain))}
                            </p>
                            {a.note.map(|n| view! { <p class="dk-note" dir="auto">{n}</p> })}
                            <p class="dk-note">{desk::when(&a.created_at)} " · " {by}</p>
                        </div>
                        {undo}
                    </li>
                }
            })
            .collect_view();
        // A refused reversal: someone else was first, so the list is drawn again.
        view! { <ul class="dk-rows" data-stale="">{rows}</ul> }.into_any()
    };
    desk::section(
        t.s("desk-coins", "Coins"),
        view! {
            <p class="dk-line">
                <b>{balance}</b>
                <span class="dk-note">{ledger}</span>
            </p>
            {form}
            {desk::section(t.s("history", "Recent adjustments"), history)}
        },
    )
}

fn membership(base: &str, name: &str) -> AnyView {
    let t = use_t("race-fixes");
    let to = [base, "/grant-membership"].concat();
    let title = t.with("grant-title", "Membership for {{name}}", &[("name", &name)]).into_owned();
    let hint = t
        .with("grant-months-hint", "A whole number from {{min}} to {{max}}.", &[("min", &1), ("max", &24)])
        .into_owned();
    let a = use_t("admin");
    let granted = a.with("alert-membership-granted", "Granted {{action}}.", &[("action", &"{{tier}}")]).into_owned();
    let revoke = Act::post(t.s("grant-tier-revoke", "Revoke active grants"), to.clone())
        .body(json!({ "revoke": true }))
        .done(a.s("alert-grants-revoked", "Active grants revoked."))
        .yes(t.s("grant-revoke", "Revoke"))
        .ask(t.s("grant-tier-revoke", "Revoke active grants"), name.to_owned())
        .danger()
        .view();
    desk::section(
        title,
        view! {
            <form class="dk-form" data-send="POST" data-to=to data-said=granted>
                <p class="dk-note">{t.s("grant-description", "A gift membership starts now and ends after the months you choose.")}</p>
                <div class="dk-form__row">
                    {desk::field(
                        t.s("grant-tier", "Tier"),
                        view! {
                            <select name="tier">
                                <option value="pro">{t.s("grant-tier-pro", "Max")}</option>
                                <option value="starter">{t.s("grant-tier-starter", "Starter")}</option>
                            </select>
                        },
                    )}
                    {desk::field(
                        t.s("grant-months", "Months"),
                        view! { <input type="number" name="months" min="1" max="24" step="1" value="1" required="" /> },
                    )}
                </div>
                <p class="dk-note">{hint}</p>
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("grant-submit", "Grant")}</button>
            </form>
            <p>{revoke}</p>
        },
    )
}

fn secure(base: &str, name: &str, of: Secure) -> AnyView {
    let t = use_t("admin-secure-account");
    let line = |label: &'static str, value: String| {
        view! {
            <li>
                <span class="dk-rows__what">{label}</span>
                <b>{value}</b>
            </li>
        }
    };
    let calendar = if of.calendar_feed { t.s("calendar-yes", "Yes") } else { t.s("calendar-no", "None") };
    let counts = view! {
        <ul class="dk-rows dk-kv">
            {line(t.s("count-sessions", "Signed-in sessions"), desk::num(of.sessions))}
            {line(t.s("count-api-keys", "API keys"), desk::num(of.api_keys))}
            {line(t.s("count-rmhcode-v2", "RMH Code sign-ins"), desk::num(of.rmh_code_tokens))}
            {line(t.s("count-webhooks", "Enabled webhooks"), desk::num(of.webhooks))}
            {line(t.s("count-calendar", "Calendar link"), calendar.to_owned())}
        </ul>
    };
    let methods = if of.passkeys.is_empty() && of.accounts.is_empty() {
        view! { <p class="dk-note">{t.s("methods-none", "No passkeys or linked accounts.")}</p> }.into_any()
    } else {
        let keys = of
            .passkeys
            .into_iter()
            .map(|p| {
                let said = p.name.map_or_else(
                    || t.s("passkey", "Passkey").to_owned(),
                    |n| t.with("passkey-named", "Passkey: {{name}}", &[("name", &n)]).into_owned(),
                );
                view! { <li><span class="dk-rows__what">{said}</span>{p.created_at.as_deref().map(desk::when)}</li> }
            })
            .collect_view();
        let linked = of
            .accounts
            .into_iter()
            .map(|a| {
                let said =
                    t.with("account-provider", "Linked: {{provider}}", &[("provider", &a.provider_id)]).into_owned();
                view! { <li><span class="dk-rows__what">{said}</span>{desk::when(&a.created_at)}</li> }
            })
            .collect_view();
        view! { <ul class="dk-rows">{keys}{linked}</ul> }.into_any()
    };
    let group = |value: &'static str, label: &'static str| {
        view! {
            <label class="dk-check">
                <input type="checkbox" name="groups" value=value checked="" />
                <span>{label}</span>
            </label>
        }
    };
    let title = t.with("confirm-title", "Secure the account of {{name}}?", &[("name", &name)]).into_owned();
    let form = view! {
        <form
            class="dk-form"
            data-secure=[base, "/secure"].concat()
            data-ask=title
            data-about=t.s(
                "confirm-description",
                "They are not banned. Their sessions, keys and tokens stop working and they are told what changed.",
            )
            data-yes=t.s("submit", "Secure account")
            data-failed=t.s("failed", "Could not secure the account.")
            data-heading=t.s("result-heading", "Account secured at {{when}}")
            data-sessions=t.s("result-sessions_other", "Sessions ended: {{count}}")
            data-api-keys=t.s("result-api-keys_other", "API keys revoked: {{count}}")
            data-rmhcode=t.s("result-rmhcode-v2_other", "RMH Code sign-ins revoked: {{count}}")
            data-webhooks=t.s("result-webhooks_other", "Webhooks disabled: {{count}}")
            data-calendar-yes=t.s("result-calendar-rotated", "Calendar link replaced")
            data-calendar-no=t.s("result-calendar-none", "No calendar link to replace")
        >
            <fieldset>
                <legend>{t.s("include-legend", "Include")}</legend>
                {group("sessions", t.s("group-sessions", "Sign out everywhere"))}
                {group("tokens", t.s("group-tokens-v2", "Revoke API keys and RMH Code sign-ins"))}
                {group("webhooks", t.s("group-webhooks", "Disable webhooks and replace their secrets"))}
                {group("calendar", t.s("group-calendar", "Replace the calendar link"))}
            </fieldset>
            {desk::field(
                t.s("reason-label", "Reason (staff only, never shown to the member)"),
                view! { <textarea name="reason" rows="2" maxlength="500" required=""></textarea> },
            )}
            <button type="submit" class="dk-btn dk-btn--danger">{t.s("submit", "Secure account")}</button>
            <div class="dk-said" role="status" id="dk-secured" data-keep=""></div>
        </form>
    };
    desk::section(
        t.s("heading", "Secure account"),
        view! {
            <p class="dk-note">
                {t.s(
                    "help",
                    "Cuts off whoever else may be using this account without banning the member. Passkeys, linked sign-in accounts and the password stay. A signed-out browser can still read pages for up to 5 minutes, and an open live connection stays until it reconnects.",
                )}
            </p>
            {counts}
            {desk::section(t.s("methods-heading", "Sign-in methods kept"), methods)}
            {form}
        },
    )
}

/// A note's text, with its links as links that pass nothing on.
fn note_text(text: &str) -> AnyView {
    let mut parts: Vec<AnyView> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("http") {
        let tail = &rest[at..];
        if !(tail.starts_with("https://") || tail.starts_with("http://")) {
            parts.push(rest[..at + 4].to_owned().into_any());
            rest = &rest[at + 4..];
            continue;
        }
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')).unwrap_or(tail.len());
        let link = tail[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
        parts.push(rest[..at].to_owned().into_any());
        let (to, said) = (link.to_owned(), link.to_owned());
        parts.push(view! { <a href=to target="_blank" rel="noopener noreferrer nofollow">{said}</a> }.into_any());
        rest = &tail[link.len()..];
    }
    parts.push(rest.to_owned().into_any());
    view! { <p class="dk-pre-line" dir="auto">{parts}</p> }.into_any()
}

fn notes(address: &Address, id: &str, base: &str, of: Notes) -> AnyView {
    let t = use_t("mod-notes");
    let me = use_user().map(|u| u.id);
    let to = [base, "/notes"].concat();
    let choice = |name: &'static str, label: &'static str, list: Vec<Choice>| {
        (!list.is_empty()).then(|| {
            let options = list
                .into_iter()
                .map(|c| {
                    let day = c.created_at.get(..10).unwrap_or(&c.created_at).to_owned();
                    let reason: String = c.reason.chars().take(60).collect();
                    view! { <option value=c.id>{format!("{reason}, {day}")}</option> }
                })
                .collect_view();
            desk::field(
                label,
                view! {
                    <select name=name>
                        <option value="">{t.s("no-link", "No link")}</option>
                        {options}
                    </select>
                },
            )
        })
    };
    let add = view! {
        <form class="dk-form" data-send="POST" data-to=to.clone() data-said=t.s("added", "Note added.")>
            {desk::field(t.s("new-note", "New note"), view! { <textarea name="body" rows="3" maxlength="2000" required=""></textarea> })}
            <div class="dk-form__row">
                {choice("reportId", t.s("desk-link-report", "Report (optional)"), of.choices.reports)}
                {choice("strikeId", t.s("desk-link-strike", "Strike (optional)"), of.choices.strikes)}
            </div>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("add", "Add note")}</button>
        </form>
    };
    let q = asked(address, "nq").unwrap_or_default().to_owned();
    let mut keep = vec![("open", id.to_owned())];
    if let Some(q) = search(address) {
        keep.push(("q", q.to_owned()));
    }
    let find = desk::filters(
        "/admin/users",
        keep,
        desk::field(
            t.s("search-label", "Search this member’s notes"),
            view! { <input type="search" name="nq" value=q.clone() placeholder=t.s("search-placeholder", "Search notes") /> },
        ),
    );
    let list = if of.notes.is_empty() {
        desk::empty(if q.is_empty() {
            t.s("empty", "No notes on this member yet.")
        } else {
            t.s("no-matches", "No notes match.")
        })
    } else {
        let rows = of.notes.into_iter().map(|n| note(&to, me.as_deref(), n)).collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let more = of.next_cursor.map(|cursor| {
        let next = localized(&at(address, &[("open", Some(id)), ("nq", asked(address, "nq")), ("nc", Some(&cursor))]));
        view! { <p><a class="dk-btn" href=next>{t.s("load-more", "Load more")}</a></p> }
    });
    let count = t.count("count", "{{count}} note", "{{count}} notes", of.total as usize).into_owned();
    desk::section(
        format!("{} · {count}", t.s("heading", "Moderator notes")),
        view! {
            <p class="dk-note">{t.s("internal", "Internal. Only admins see notes; the member never does.")}</p>
            {add}
            {find}
            {list}
            {more}
        },
    )
}

fn note(to: &str, me: Option<&str>, n: Note) -> AnyView {
    let t = use_t("mod-notes");
    let named = |w: Option<&Who>| w.map_or_else(|| t.s("unknown-user", "Deleted user").to_owned(), Who::said);
    if let Some(gone) = n.deleted {
        let said = t
            .with(
                "deleted-line",
                "Deleted by {{name}} on {{date}}",
                &[("name", &named(gone.by.as_ref())), ("date", &gone.at.get(..10).unwrap_or(&gone.at))],
            )
            .into_owned();
        return view! { <li><p class="dk-note">{said}</p></li> }.into_any();
    }
    let one = [to, "/", &segment(&n.id)].concat();
    let mine = n.editable_until.is_some() && me.is_some() && n.author.as_ref().and_then(|a| a.id.as_deref()) == me;
    let body = n.body.clone().unwrap_or_default();
    let edit = mine.then(|| {
        fold(
            t.s("edit", "Edit note"),
            false,
            view! {
                <form class="dk-form" data-send="PATCH" data-to=one.clone()>
                    <textarea name="body" rows="3" maxlength="2000" required="" aria-label=t.s("edit-label", "Edit note")>
                        {body.clone()}
                    </textarea>
                    <button type="submit" class="dk-btn">{t.s("save", "Save")}</button>
                </form>
            },
        )
    });
    let pin = if n.pinned {
        t.s("unpin", "Unpin note").to_owned()
    } else {
        t.with("pin", "Pin note (up to {{max}})", &[("max", &3)]).into_owned()
    };
    let pin = Act::new(pin, "PATCH", one.clone()).body(json!({ "pinned": !n.pinned })).view();
    let delete = Act::new(t.s("delete", "Delete"), "DELETE", one.clone())
        .ask(
            t.s("delete-title", "Delete this note?"),
            t.s(
                "delete-description",
                "It collapses to a \"Deleted by\" line for every admin. The member never sees notes.",
            ),
        )
        .yes(t.s("delete", "Delete"))
        .danger()
        .view();
    let earlier = (!n.edited_from.is_empty()).then(|| {
        let old =
            n.edited_from.iter().map(|p| view! { <li class="dk-quote" dir="auto">{p.clone()}</li> }).collect_view();
        view! {
            <details>
                <summary>{t.s("edited", "edited")}</summary>
                <p class="dk-note">{t.s("earlier-versions", "Earlier versions")}</p>
                <ol>{old}</ol>
            </details>
        }
    });
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line dk-note">
                    {n.pinned.then(|| desk::badge(t.s("pinned", "Pinned"), Tone::Plain))}
                    <b>{named(n.author.as_ref())}</b>
                    {desk::when(&n.created_at)}
                    {n
                        .report
                        .map(|r| t.with("about-report", "Report: {{reason}}", &[("reason", &r.reason)]).into_owned())}
                    {n
                        .strike
                        .map(|s| t.with("about-strike", "Strike: {{reason}}", &[("reason", &s.reason)]).into_owned())}
                </p>
                {note_text(&body)}
                {earlier}
                {edit}
            </div>
            <div class="dk-rows__do">
                {pin}
                {delete}
            </div>
        </li>
    }
    .into_any()
}

/// The spam sweep, in two steps the script draws (`SweepDialog.tsx`).
fn sweep(id: &str, name: &str, open: bool) -> AnyView {
    let t = use_t("admin-spam-sweep");
    let title = t.with("dialog-title", "Sweep content of {{name}}", &[("name", &name)]).into_owned();
    let check = |name: &'static str, label: &'static str, on: bool| {
        view! {
            <label class="dk-check">
                <input type="checkbox" name=name checked=on />
                <span>{label}</span>
            </label>
        }
    };
    let window = [
        ("24", t.s("window-24h", "Last 24 hours")),
        ("1", t.s("window-1h", "Last hour")),
        ("168", t.s("window-7d", "Last 7 days")),
        ("720", t.s("window-30d", "Last 30 days")),
    ]
    .into_iter()
    .map(|(v, s)| view! { <option value=v>{s}</option> })
    .collect_view();
    let lookup = localized(&href("/admin/users", &[("open", Some(id))]));
    let form = view! {
        <form
            class="dk-form"
            data-sweep=id.to_owned()
            data-started=t.s("started", "The sweep is running. Follow it under Spam sweeps.")
            data-preview-title=t.s("preview-title", "Preview")
            data-counts=t.s("preview-counts", "{{posts}} posts and {{replies}} replies in the window.")
            data-over=t.s(
                "preview-over-limit",
                "The window holds more than 5,000 items, so it cannot be started. Choose a shorter window.",
            )
            data-age=t.s("account-age", "Account age")
            data-age-days=t.s("account-age-days", "{{days}} days")
            data-strikes=t.s("account-strikes", "Earlier strikes")
            data-strikes-value=t.s("account-strikes-value", "{{total}} ({{active}} active)")
            data-engaged=t.s("account-engaged", "With replies or likes from others")
            data-sample=t.s("sample-title", "Newest items")
            data-empty=t.s("sample-empty", "(no text)")
            data-post=t.s("sample-post", "Post")
            data-reply=t.s("sample-reply", "Reply")
            data-hint=t.s("ban-hint", "A sweep never bans the account.")
            data-ban-link=t.s("ban-link", "Suspend the account separately")
            data-record=lookup
            data-refusal-subject-not-found=t.s("refusal-subject-not-found", "That account was not found.")
            data-refusal-subject-admin=t.s("refusal-subject-admin", "An admin account cannot be swept.")
            data-refusal-subject-deleted=t.s("refusal-subject-deleted", "That account has been deleted.")
            data-refusal-window-future=t.s("refusal-window-future", "The window cannot end in the future.")
            data-refusal-over-limit=t.s("refusal-over-limit", "The window holds more than 5,000 items. Choose a shorter window.")
            data-refusal-nothing-to-remove=t.s("refusal-nothing-to-remove", "There is nothing to remove in that window.")
            data-refusal-not-a-preview=t.s("refusal-not-a-preview", "This sweep was already started.")
            data-refusal-preview-expired=t.s("refusal-preview-expired", "This preview is out of date. Preview it again.")
            data-refusal-already-running=t.s("refusal-already-running", "Another sweep of this account is still running.")
            data-refusal-confirm-limit=t.s("refusal-confirm-limit", "You have started ten sweeps in the last hour. Try later.")
            data-refusal-not-found=t.s("refusal-not-found", "That sweep was not found.")
            data-refusal-generic=t.s("refusal-generic", "Something went wrong. Try again.")
            data-ask=t.s("confirm-title", "Remove {{number}} items?")
            data-about=t.s("confirm-body", "They disappear from every feed and the member gets one notice. You can undo the sweep.")
            data-old=t.s("confirm-old-account", "This account is {{days}} days old.")
            data-yes=t.s("confirm-action", "Remove content")
            data-start=t.s("start-action", "Remove {{number}} items")
        >
            <p class="dk-note">
                {t.s("dialog-description", "Remove this account's recent posts and replies in one step. Nothing changes until you confirm.")}
            </p>
            {desk::field(t.s("window-label", "Window"), view! { <select name="window">{window}</select> })}
            {check("includePosts", t.s("kind-posts", "Posts"), true)}
            {check("includeReplies", t.s("kind-replies", "Replies"), true)}
            {desk::field(
                t.s("reason-label", "Reason (the member can read it)"),
                view! { <textarea name="reason" rows="3" minlength="10" maxlength="500" required=""></textarea> },
            )}
            <p class="dk-note">{t.with("reason-hint", "At least {{min}} characters.", &[("min", &10)]).into_owned()}</p>
            {check("strike", t.s("strike-label", "Add a strike"), false)}
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("preview-action", "Preview")}</button>
            <div class="dk-said" role="status"></div>
        </form>
    };
    desk::section(title, fold(use_t("admin-spam-sweep").s("sweep-open", "Sweep content"), open, form))
}
