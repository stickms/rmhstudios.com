//! One member's record under their row on /admin/users (`UserModerationPanel.tsx` and what it holds, the coin dialog):
//! strikes, timeouts, suspension, coins, the sweep, the communities left without an owner, securing the account and the
//! moderators' notes. `browser/admin_more.rs` works the sweep, the coins and the securing.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::Answers;
use super::desk::{self, Act, Tone, Who};
use super::parts::{ask, send};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::viewer::use_user;

/// Whose record it is, from their row.
pub(super) struct Member {
    pub id: String,
    pub name: String,
    pub handle: Option<String>,
    pub admin: bool,
    /// The reports queue linked here: the notes are brought into view.
    pub reveal: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moderation {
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
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
    total: usize,
    choices: Option<Choices>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: Option<String>,
    #[serde(default)]
    edited_from: Vec<String>,
    #[serde(default)]
    pinned: bool,
    created_at: String,
    author: Option<Who>,
    editable_until: Option<String>,
    report: Option<Linked>,
    strike: Option<Linked>,
    deleted: Option<Deleted>,
}

#[derive(Deserialize)]
struct Deleted {
    at: String,
    by: Option<Who>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Linked {
    id: String,
    reason: String,
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct Choices {
    reports: Vec<Linked>,
    strikes: Vec<Linked>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Secure {
    sessions: u64,
    api_keys: u64,
    rmh_code_tokens: u64,
    webhooks: u64,
    calendar_feed: bool,
    passkeys: Vec<Method>,
    accounts: Vec<Method>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Method {
    name: Option<String>,
    provider_id: Option<String>,
    created_at: Option<String>,
}

#[derive(Deserialize)]
struct Owned {
    communities: Vec<Community>,
}

#[derive(Deserialize)]
struct Community {
    slug: String,
    name: String,
    orphan: bool,
    moderators: Vec<Who>,
}

#[derive(Deserialize)]
struct Purse {
    balance: i64,
    reconciliation: Reconciliation,
    adjustments: Vec<Adjustment>,
}

#[derive(Deserialize)]
struct Reconciliation {
    drift: i64,
    ok: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Adjustment {
    id: String,
    delta: i64,
    reason: String,
    note: Option<String>,
    created_at: String,
    admin: Option<Who>,
    reversed: bool,
    is_reversal: bool,
}

/// After the users' list, at index 2 on: moderation, notes, what securing would cut, communities, coins.
pub(super) fn asks(id: &str, search: Option<&str>, cursor: Option<&str>) -> [String; 5] {
    let at = ["/api/admin/users/", &segment(id)].concat();
    let under = |what: &str| [at.as_str(), "/", what].concat();
    [
        under("moderation"),
        href(&under("notes"), &[("q", search.filter(|q| !q.trim().is_empty())), ("cursor", cursor)]),
        under("secure"),
        under("owned-communities"),
        under("coins"),
    ]
}

pub(super) fn record(address: &Address, answers: &Answers, who: Member) -> AnyView {
    let t = use_t("admin");
    let moderation = answers.found::<Moderation>(2);
    let at = ["/api/admin/users/", &segment(&who.id)].concat();
    let coins = coins(address, answers, &who);
    let summary = moderation.as_ref().map(|m| {
        let timeouts = m.restrictions.iter().filter(|r| r.active).count();
        let said = t
            .with(
                "mod-summary",
                "{{strikes}} active strikes · {{timeouts}} active timeouts",
                &[("strikes", &m.active_strikes), ("timeouts", &timeouts)],
            )
            .into_owned();
        view! {
            <p class="dk-line">
                <b>{said}</b>
                {m
                    .banned_until
                    .as_deref()
                    .map(|until| {
                        view! { {desk::badge(t.s("mod-suspended", "Suspended"), Tone::Bad)} {desk::when(until)} }
                    })}
            </p>
        }
    });
    let body = match moderation {
        None => view! { <p class="dk-empty" role="alert">{t.s("mod-load-failed", "Could not load this user’s record.")}</p> }
            .into_any(),
        Some(m) => {
            let acts = acts(&who, &at, m.banned_until.is_some());
            view! { {acts} {restrictions(m.restrictions)} {strikes(m.strikes)} }.into_any()
        }
    };
    view! {
        <div class="ad-record">
            {summary}
            {body}
            {coins}
            {owned(answers)}
            {(!who.admin).then(|| secure(answers, &who))}
            {notes(address, answers, &who)}
        </div>
    }
    .into_any()
}

fn presets() -> Vec<(String, String)> {
    let t = use_t("c-moderation");
    let mut of: Vec<(String, String)> = [7, 1, 3, 30, 90]
        .map(|d| (d.to_string(), t.count("restriction-days", "{{count}} day", "{{count}} days", d).into_owned()))
        .into_iter()
        .collect();
    of.sort_by_key(|(d, _)| d.parse::<u32>().unwrap_or(0));
    of.push((String::new(), t.s("restriction-permanent", "Permanent").to_owned()));
    of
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
        _ => t.s("restriction-feature-persona", "Creating personas"),
    }
}

const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];

fn duration(label: &'static str) -> impl IntoView {
    let options = presets()
        .into_iter()
        .map(|(value, said)| {
            let on = value == "7";
            view! { <option value=value selected=on>{said}</option> }
        })
        .collect_view();
    view! {
        <label class="dk-field">
            <span>{label}</span>
            <select name="durationDays" data-as="number" data-null="">{options}</select>
        </label>
    }
}

fn reason(label: &'static str, required: bool) -> impl IntoView {
    view! {
        <label class="dk-field">
            <span>{label}</span>
            <textarea name="reason" rows="2" maxlength="500" required=required></textarea>
        </label>
    }
}

/// Add strike, time out, sweep, suspend.
fn acts(who: &Member, at: &str, banned: bool) -> impl IntoView + use<> {
    let t = use_t("admin");
    let why = t.s("mod-reason", "Reason (sent to the user)");
    let strike = ask(
        t.s("mod-add-strike", "Add strike"),
        false,
        view! {
            <form
                class="dk-form"
                data-send="POST"
                data-to=[at, "/strike"].concat()
                data-said=t.s("mod-strike-done", "Strike added. The user has been notified.")
            >
                {reason(why, true)}
                {send(t.s("mod-add-strike", "Add strike"), false)}
            </form>
        },
    );
    let timeout = (!who.admin).then(|| {
        let features = FEATURES.map(|f| (f.to_owned(), feature_said(f).to_owned())).to_vec();
        ask(
            t.s("mod-timeout", "Time out from a feature"),
            false,
            view! {
                <form
                    class="dk-form"
                    data-send="POST"
                    data-to=[at, "/restrictions"].concat()
                    data-said=t.s("mod-timeout-done", "Timed out. The user has been notified.")
                >
                    {desk::field(t.s("mod-timeout-feature", "Feature"), desk::select("feature", "post", features))}
                    {duration(t.s("mod-timeout-duration", "Duration"))}
                    {reason(why, true)}
                    {send(t.s("mod-timeout-submit", "Time out"), false)}
                </form>
            },
        )
    });
    let ban = (!who.admin).then(|| {
        let to = [at, "/ban"].concat();
        if banned {
            Act::post(t.s("mod-unban", "Lift suspension"), to)
                .body(json!({ "unban": true }))
                .done(t.s("mod-unban-done", "Suspension lifted."))
                .view()
        } else {
            ask(
                t.s("mod-ban", "Suspend account"),
                true,
                view! {
                    <form class="dk-form" data-send="POST" data-to=to data-said=t.s("mod-ban-done", "Account suspended.")>
                        {duration(t.s("mod-ban-duration", "Suspension length"))}
                        {reason(t.s("mod-reason-optional", "Reason (optional)"), false)}
                        {send(t.s("mod-ban", "Suspend account"), true)}
                    </form>
                },
            )
        }
    });
    let sweep = (!who.admin).then(|| sweep(who));
    view! { <div class="dk-rows__do">{strike} {timeout} {sweep} {ban}</div> }
}

/// The start of a spam sweep (`SweepDialog.tsx`): the window and reason, then a preview that asks once more.
fn sweep(who: &Member) -> AnyView {
    let t = use_t("admin-spam-sweep");
    let title = t.with("dialog-title", "Sweep content of {{name}}", &[("name", &who.name)]).into_owned();
    let windows = [
        ("1", t.s("window-1h", "Last hour")),
        ("24", t.s("window-24h", "Last 24 hours")),
        ("168", t.s("window-7d", "Last 7 days")),
        ("720", t.s("window-30d", "Last 30 days")),
    ]
    .map(|(value, said)| view! { <option value=value selected={value == "24"}>{said}</option> })
    .collect_view();
    let kind = |name: &'static str, said: &'static str, on: bool| {
        view! {
            <label class="dk-check">
                <input type="checkbox" name=name checked=on />
                <span>{said}</span>
            </label>
        }
    };
    ask(
        t.s("sweep-open", "Sweep content"),
        false,
        view! {
            <div data-sweeping="" data-subject=who.id.clone()>
                <form class="dk-form" data-sweep="">
                    <p><b dir="auto">{title}</b></p>
                    <p class="dk-note">
                        {t.s(
                            "dialog-description",
                            "Remove this account's recent posts and replies in one step. Nothing changes until you confirm.",
                        )}
                    </p>
                    <label class="dk-field">
                        <span>{t.s("window-label", "Window")}</span>
                        <select name="window">{windows}</select>
                    </label>
                    {kind("includePosts", t.s("kind-posts", "Posts"), true)}
                    {kind("includeReplies", t.s("kind-replies", "Replies"), true)}
                    <label class="dk-field">
                        <span>{t.s("reason-label", "Reason (the member can read it)")}</span>
                        <textarea name="reason" rows="3" minlength="10" maxlength="500" required=""></textarea>
                        <small class="dk-note">
                            {t.with("reason-hint", "At least {{min}} characters.", &[("min", &10)]).into_owned()}
                        </small>
                    </label>
                    {kind("strike", t.s("strike-label", "Add a strike"), false)}
                    {send(t.s("preview-action", "Preview"), false)}
                </form>
                <div data-preview=""></div>
                {super::safety::sweep_words(who.handle.clone().unwrap_or_else(|| who.name.clone()))}
            </div>
        },
    )
}

fn restrictions(of: Vec<Restriction>) -> Option<AnyView> {
    if of.is_empty() {
        return None;
    }
    let t = use_t("c-moderation");
    let rows = of
        .into_iter()
        .map(|r| {
            let until = if r.lifted_at.is_some() {
                view! { <span>{t.s("restriction-lifted", "Lifted early")}</span> }.into_any()
            } else if !r.active {
                view! { <span>{t.s("restriction-ended", "Ended")}</span> }.into_any()
            } else {
                match r.expires_at.as_deref() {
                    Some(at) => {
                        view! { <span>{t.s("restriction-until", "Ends")} " " {desk::when(at)}</span> }.into_any()
                    }
                    None => view! { <span>{t.s("restriction-permanent", "Permanent")}</span> }.into_any(),
                }
            };
            let lift = r.active.then(|| {
                Act::new(
                    t.s("restriction-lift", "Lift"),
                    "DELETE",
                    ["/api/admin/restrictions/", &segment(&r.id)].concat(),
                )
                .done(use_t("admin").s("mod-lift-done", "Restriction lifted."))
                .view()
            });
            view! {
                <li class:ad-past={!r.active}>
                    <div class="dk-rows__what">
                        <p><b>{feature_said(&r.feature)}</b></p>
                        <p dir="auto">{r.reason}</p>
                        <p class="dk-note">{until}</p>
                    </div>
                    {lift}
                </li>
            }
        })
        .collect_view();
    let title = use_t("admin").s("mod-timeouts-heading", "Feature timeouts");
    Some(view! { <h3>{title}</h3> <ul class="dk-rows">{rows}</ul> }.into_any())
}

fn strikes(of: Vec<Strike>) -> AnyView {
    let t = use_t("admin");
    let title = t.s("mod-strikes-heading", "Strikes");
    if of.is_empty() {
        return view! { <h3>{title}</h3> <p class="dk-note">{t.s("mod-no-strikes", "No strikes.")}</p> }.into_any();
    }
    let rows = of
        .into_iter()
        .map(|s| {
            let appeal = match s.appeal_status.as_str() {
                "PENDING" => Some(t.s("mod-appeal-pending", "Appeal pending")),
                "UPHELD" => Some(t.s("mod-appeal-upheld", "Appeal upheld")),
                "OVERTURNED" => Some(t.s("mod-appeal-overturned", "Overturned")),
                _ => (!s.active).then(|| t.s("mod-strike-expired", "Expired")),
            };
            view! {
                <li class:ad-past={!s.active}>
                    <div class="dk-rows__what">
                        <p class:ad-struck={s.appeal_status == "OVERTURNED"} dir="auto">{s.reason}</p>
                        <p class="dk-line dk-note">
                            {desk::when(&s.created_at)}
                            {s.entity_type.map(|e| view! { <span>{e}</span> })}
                            {appeal.map(|a| view! { <span>{a}</span> })}
                        </p>
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { <h3>{title}</h3> <ul class="dk-rows">{rows}</ul> }.into_any()
}

const REASONS: [&str; 4] = ["correction", "goodwill", "compensation", "exploit_clawback"];

fn reason_said(reason: &str) -> &'static str {
    let t = use_t("coin-adjustments");
    match reason {
        "correction" => t.s("reason-correction", "Correction"),
        "goodwill" => t.s("reason-goodwill", "Goodwill"),
        "compensation" => t.s("reason-compensation", "Compensation"),
        "exploit_clawback" => t.s("reason-exploit-clawback", "Exploit clawback"),
        _ => t.s("reason-reversal", "Reversal"),
    }
}

fn signed(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "+" };
    format!("{sign}{}", desk::num(n.unsigned_abs()))
}

/// The coin dialog, under the row.
fn coins(address: &Address, answers: &Answers, who: &Member) -> AnyView {
    let t = use_t("coin-adjustments");
    let to = ["/api/admin/users/", &segment(&who.id), "/coins"].concat();
    let purse = answers.found::<Purse>(6);
    let balance = match &purse {
        None => view! { <p role="alert">{t.s("error-load", "Could not load this member’s coins.")}</p> }.into_any(),
        Some(p) => {
            let amount = if p.balance < 0 { signed(p.balance) } else { desk::num(p.balance as u64) };
            let said = t
                .count(
                    "balance",
                    "Balance: {{amount}} coin",
                    "Balance: {{amount}} coins",
                    p.balance.unsigned_abs() as usize,
                )
                .replace("{{amount}}", &amount);
            let ledger = if p.reconciliation.ok {
                t.s("ledger-matches", "Ledger matches balance").to_owned()
            } else {
                t.with(
                    "ledger-differs",
                    "Ledger differs by {{amount}}: balance predates the ledger",
                    &[("amount", &desk::num(p.reconciliation.drift.unsigned_abs()))],
                )
                .into_owned()
            };
            view! { <p class="ad-figure">{said}</p> <p class="dk-note">{ledger}</p> }.into_any()
        }
    };
    let direction = |value: &'static str, said: &'static str| {
        view! {
            <label class="dk-check">
                <input type="radio" name="direction" value=value checked={value == "add"} />
                <span>{said}</span>
            </label>
        }
    };
    let reasons =
        REASONS.map(|r| view! { <option value=r selected={r == "goodwill"}>{reason_said(r)}</option> }).collect_view();
    let form = view! {
        <form class="dk-form" data-send="POST" data-to=to.clone() data-coins="" data-said=t.s("adjusted", "Coins adjusted.")>
            <fieldset class="dk-line">
                <legend class="sr-only">{t.s("direction", "Direction")}</legend>
                {direction("add", t.s("add", "Add"))}
                {direction("remove", t.s("remove", "Remove"))}
            </fieldset>
            <label class="dk-field">
                <span>{t.s("amount", "Amount")}</span>
                <input type="number" name="amount" min="1" max="1000000" step="1" required="" />
                <small class="dk-note">
                    {t.with("amount-hint", "A whole number from 1 to {{max}}.", &[("max", &desk::num(1_000_000))]).into_owned()}
                </small>
            </label>
            <label class="dk-field" data-retype="" hidden="">
                <span>{t.s("confirm-amount", "Type the amount again to confirm")}</span>
                <input type="number" name="confirmAmount" />
            </label>
            <label class="dk-field">
                <span>{t.s("reason", "Reason")}</span>
                <select name="reason">{reasons}</select>
            </label>
            <label class="dk-field">
                <span data-when="correction" hidden="">{t.s("note-required", "Note (required for a correction)")}</span>
                <span data-unless="correction">{t.s("note", "Note (optional)")}</span>
                <textarea name="note" rows="2" maxlength="280"></textarea>
            </label>
            <input type="hidden" name="key" value="" />
            <p class="dk-line">
                <button type="submit" class="dk-btn dk-btn--primary" data-unless="remove">
                    {t.s("apply-add", "Add coins")}
                </button>
                <button type="submit" class="dk-btn dk-btn--danger" data-when="remove" hidden="">
                    {t.s("apply-remove", "Remove coins")}
                </button>
            </p>
        </form>
    };
    let history = purse.map(|p| {
        if p.adjustments.is_empty() {
            return view! { <p class="dk-note">{t.s("history-empty", "No adjustments yet")}</p> }.into_any();
        }
        let rows = p
            .adjustments
            .into_iter()
            .map(|a| {
                let reverse = (!a.reversed && !a.is_reversal).then(|| {
                    let amount = signed(-a.delta);
                    let body = t
                        .count(
                            "reverse-body",
                            "This applies {{amount}} coin to the member and cannot be undone.",
                            "This applies {{amount}} coins to the member and cannot be undone.",
                            a.delta.unsigned_abs() as usize,
                        )
                        .replace("{{amount}}", &amount);
                    Act::post(t.s("reverse", "Reverse"), [to.as_str(), "/", &segment(&a.id), "/reverse"].concat())
                        .ask(t.s("reverse-title", "Reverse this adjustment?"), body)
                        .done(t.s("reversed-toast", "Adjustment reversed."))
                        .danger()
                        .view()
                });
                let by = a.admin.and_then(|w| w.name).unwrap_or_else(|| t.s("admin-removed", "Former admin").to_owned());
                view! {
                    <li>
                        <div class="dk-rows__what">
                            <p>
                                <b><bdi>{signed(a.delta)}</bdi></b>
                                " "
                                {reason_said(&a.reason)}
                                {a.reversed.then(|| view! { <span class="dk-note">" · " {t.s("reversed", "Reversed")}</span> })}
                            </p>
                            {a.note.filter(|n| !n.is_empty()).map(|n| view! { <p class="dk-note" dir="auto">{n}</p> })}
                            <p class="dk-line dk-note">{desk::when(&a.created_at)} <span>{by}</span></p>
                        </div>
                        {reverse}
                    </li>
                }
            })
            .collect_view();
        view! { <h4>{t.s("history", "Recent adjustments")}</h4> <ul class="dk-rows">{rows}</ul> }.into_any()
    });
    let title = t.with("title", "Coins for {{name}}", &[("name", &who.name)]).into_owned();
    let open = address.query("panel") == Some("coins");
    view! {
        <details class="ad-fold" open=open>
            <summary dir="auto">{title}</summary>
            <div class="ad-stack">
                <p class="dk-note">{t.s("description", "Every change is a ledger entry the member sees on their statement.")}</p>
                {balance}
                {form}
                {history}
            </div>
        </details>
    }
    .into_any()
}

/// Communities this member left without an owner (`AdminOwnedCommunities`).
fn owned(answers: &Answers) -> Option<AnyView> {
    let t = use_t("community-handover");
    let Some(of) = answers.found::<Owned>(5) else {
        return Some(
            view! { <p role="alert">{t.s("error-load-admin", "Couldn't load this account's communities.")}</p> }
                .into_any(),
        );
    };
    let orphaned: Vec<Community> = of.communities.into_iter().filter(|c| c.orphan).collect();
    if orphaned.is_empty() {
        return None;
    }
    let rows = orphaned
        .into_iter()
        .map(|c| {
            let choose = if c.moderators.is_empty() {
                view! { <p class="dk-note">{t.s("admin-no-moderators", "No moderators to hand it to.")}</p> }.into_any()
            } else {
                let to = ["/api/admin/communities/", &segment(&c.slug), "/owner"].concat();
                let label = t.with("admin-moderator-for", "New owner of {{name}}", &[("name", &c.name)]).into_owned();
                let said = t.with("assigned", "New owner set for {{name}}.", &[("name", &c.name)]).into_owned();
                let options = c
                    .moderators
                    .into_iter()
                    .filter_map(|m| {
                        let said = m.handle.map(|h| format!("@{h}")).or(m.name).unwrap_or_default();
                        m.id.map(|id| view! { <option value=id>{said}</option> })
                    })
                    .collect_view();
                view! {
                    <form class="dk-line" data-send="POST" data-to=to data-said=said>
                        <label class="dk-field">
                            <span>{label}</span>
                            <select name="userId" required="">
                                <option value="">{t.s("choose", "Choose a moderator")}</option>
                                {options}
                            </select>
                        </label>
                        <button type="submit" class="dk-btn">{t.s("admin-assign", "Assign owner")}</button>
                    </form>
                }
                .into_any()
            };
            view! { <li><div class="dk-rows__what"><p dir="auto">{c.name}</p>{choose}</div></li> }
        })
        .collect_view();
    Some(
        view! { <h3>{t.s("admin-heading", "Communities without an owner")}</h3> <ul class="dk-rows">{rows}</ul> }
            .into_any(),
    )
}

/// "Secure account" (`SecureAccountSection`).
fn secure(answers: &Answers, who: &Member) -> AnyView {
    let t = use_t("admin-secure-account");
    let to = ["/api/admin/users/", &segment(&who.id), "/secure"].concat();
    let live = match answers.found::<Secure>(4) {
        None => view! { <p role="alert">{t.s("load-failed", "Could not load this account.")}</p> }.into_any(),
        Some(s) => {
            let counts = [
                (t.s("count-sessions", "Signed-in sessions"), desk::num(s.sessions)),
                (t.s("count-api-keys", "API keys"), desk::num(s.api_keys)),
                (t.s("count-rmhcode-v2", "RMH Code sign-ins"), desk::num(s.rmh_code_tokens)),
                (t.s("count-webhooks", "Enabled webhooks"), desk::num(s.webhooks)),
                (
                    t.s("count-calendar", "Calendar link"),
                    if s.calendar_feed { t.s("calendar-yes", "Yes") } else { t.s("calendar-no", "None") }.to_owned(),
                ),
            ]
            .into_iter()
            .map(|(label, value)| view! { <div><dt>{label}</dt><dd>{value}</dd></div> })
            .collect_view();
            let methods = if s.passkeys.is_empty() && s.accounts.is_empty() {
                view! { <p class="dk-note">{t.s("methods-none", "No passkeys or linked accounts.")}</p> }.into_any()
            } else {
                let passkeys = s.passkeys.into_iter().map(|p| {
                    let said = p.name.filter(|n| !n.is_empty()).map_or_else(
                        || t.s("passkey", "Passkey").to_owned(),
                        |name| t.with("passkey-named", "Passkey: {{name}}", &[("name", &name)]).into_owned(),
                    );
                    (said, p.created_at)
                });
                let linked = s.accounts.into_iter().map(|a| {
                    let provider = a.provider_id.unwrap_or_default();
                    let said =
                        t.with("account-provider", "Linked: {{provider}}", &[("provider", &provider)]).into_owned();
                    (said, a.created_at)
                });
                let rows = passkeys
                    .chain(linked)
                    .map(|(said, at)| view! { <li class="dk-line"><span>{said}</span>{at.as_deref().map(desk::when)}</li> })
                    .collect_view();
                view! { <ul class="ad-list">{rows}</ul> }.into_any()
            };
            view! { <dl class="ad-facts">{counts}</dl> <h4>{t.s("methods-heading", "Sign-in methods kept")}</h4> {methods} }
                .into_any()
        }
    };
    let groups = [
        ("sessions", t.s("group-sessions", "Sign out everywhere")),
        ("tokens", t.s("group-tokens-v2", "Revoke API keys and RMH Code sign-ins")),
        ("webhooks", t.s("group-webhooks", "Disable webhooks and replace their secrets")),
        ("calendar", t.s("group-calendar", "Replace the calendar link")),
    ]
    .map(|(value, said)| {
        view! {
            <label class="dk-check">
                <input type="checkbox" name="groups" value=value data-list="" checked="" />
                <span>{said}</span>
            </label>
        }
    })
    .collect_view();
    let confirm = t.with("confirm-title", "Secure the account of {{name}}?", &[("name", &who.name)]).into_owned();
    view! {
        <details class="ad-fold">
            <summary>{t.s("heading", "Secure account")}</summary>
            <div class="ad-stack">
                <p class="dk-note">
                    {t.s(
                        "help",
                        "Cuts off whoever else may be using this account without banning the member. Passkeys, linked sign-in accounts and the password stay. A signed-out browser can still read pages for up to 5 minutes, and an open live connection stays until it reconnects.",
                    )}
                </p>
                {live}
                <form
                    class="dk-form"
                    data-secure=to
                    data-ask=confirm
                    data-about=t
                        .s(
                            "confirm-description",
                            "They are not banned. Their sessions, keys and tokens stop working and they are told what changed.",
                        )
                    data-yes=t.s("submit", "Secure account")
                    data-failed=t.s("failed", "Could not secure the account.")
                >
                    <fieldset>
                        <legend>{t.s("include-legend", "Include")}</legend>
                        {groups}
                    </fieldset>
                    <label class="dk-field">
                        <span>{t.s("reason-label", "Reason (staff only, never shown to the member)")}</span>
                        <textarea name="reason" rows="2" maxlength="500" required=""></textarea>
                    </label>
                    {send(t.s("submit", "Secure account"), true)}
                </form>
                <div role="status" aria-live="polite" data-result=""></div>
                <span
                    hidden=""
                    data-secured=t.s("result-heading", "Account secured at {{when}}")
                    data-sessions=t.s("result-sessions_other", "Sessions ended: {{count}}")
                    data-api-keys=t.s("result-api-keys_other", "API keys revoked: {{count}}")
                    data-rmhcode=t.s("result-rmhcode-v2_other", "RMH Code sign-ins revoked: {{count}}")
                    data-webhooks=t.s("result-webhooks_other", "Webhooks disabled: {{count}}")
                    data-calendar-yes=t.s("result-calendar-rotated", "Calendar link replaced")
                    data-calendar-no=t.s("result-calendar-none", "No calendar link to replace")
                ></span>
            </div>
        </details>
    }
    .into_any()
}

/// The moderators' notes (`ModeratorNotes`).
fn notes(address: &Address, answers: &Answers, who: &Member) -> AnyView {
    let t = use_t("mod-notes");
    let heading = t.s("heading", "Moderator notes");
    let base = ["/api/admin/users/", &segment(&who.id), "/notes"].concat();
    let search = address.query("nq").unwrap_or_default().to_owned();
    let Some(page) = answers.found::<Notes>(3) else {
        return view! { <h3>{heading}</h3> <p role="alert">{t.s("load-failed", "Could not load the notes.")}</p> }
            .into_any();
    };
    let count = t.count("count", "{{count}} note", "{{count}} notes", page.total).into_owned();
    let link = page.choices.filter(|c| !c.reports.is_empty() || !c.strikes.is_empty()).map(|c| {
        let day =
            |at: &Option<String>| at.as_deref().map(|a| a.chars().take(10).collect::<String>()).unwrap_or_default();
        let reports = c
            .reports
            .into_iter()
            .map(|r| {
                let said = t
                    .with(
                        "link-report",
                        "Report: {{reason}}, {{date}}",
                        &[("reason", &r.reason), ("date", &day(&r.created_at))],
                    )
                    .into_owned();
                view! { <option value=r.id data-kind="reportId">{said}</option> }
            })
            .collect_view();
        let strikes = c
            .strikes
            .into_iter()
            .map(|s| {
                let short: String = s.reason.chars().take(60).collect();
                let said = t
                    .with(
                        "link-strike",
                        "Strike: {{reason}}, {{date}}",
                        &[("reason", &short), ("date", &day(&s.created_at))],
                    )
                    .into_owned();
                view! { <option value=s.id data-kind="strikeId">{said}</option> }
            })
            .collect_view();
        view! {
            <select data-link="" aria-label=t.s("link-label", "Link to a report or strike (optional)")>
                <option value="">{t.s("no-link", "No link")}</option>
                {reports}
                {strikes}
            </select>
            <input type="hidden" data-linked="" />
        }
    });
    let add = view! {
        <form class="dk-form" data-send="POST" data-to=base.clone() data-said=t.s("added", "Note added.")>
            <label class="dk-field">
                <span>{t.s("new-note", "New note")}</span>
                <textarea name="body" rows="3" maxlength="2000" required=""></textarea>
            </label>
            {link}
            {send(t.s("add", "Add note"), false)}
        </form>
    };
    let mut keep: Vec<(&'static str, String)> = vec![("open", who.id.clone())];
    for name in ["q", "accounts", "cursor"] {
        if let Some(value) = address.query(name) {
            keep.push((name, value.to_owned()));
        }
    }
    let find = desk::filters(
        "/admin/users",
        keep.clone(),
        desk::field(
            t.s("search-label", "Search this member’s notes"),
            view! { <input type="search" name="nq" value=search.clone() placeholder=t.s("search-placeholder", "Search notes") /> },
        ),
    );
    let me = use_user().map(|u| u.id);
    let rows = if page.notes.is_empty() {
        let said = if search.trim().is_empty() {
            t.s("empty", "No notes on this member yet.")
        } else {
            t.s("no-matches", "No notes match.")
        };
        view! { <p class="dk-note">{said}</p> }.into_any()
    } else {
        let rows = page.notes.into_iter().map(|n| note(n, &base, me.as_deref())).collect_view();
        view! { <ul class="dk-rows">{rows}</ul> }.into_any()
    };
    let next = page.next_cursor.map(|cursor| {
        let mut query: Vec<(&str, Option<&str>)> = keep.iter().map(|(n, v)| (*n, Some(v.as_str()))).collect();
        query.push(("nq", (!search.is_empty()).then_some(search.as_str())));
        query.push(("ncursor", Some(cursor.as_str())));
        super::parts::to(href("/admin/users", &query), t.s("load-more", "Load more"))
    });
    view! {
        <section class="dk-section" data-reveal=who.reveal.then_some("")>
            <h3>{heading} " " <span class="dk-note">{count}</span></h3>
            <p class="dk-note">{t.s("internal", "Internal. Only admins see notes; the member never does.")}</p>
            {add}
            {find}
            {rows}
            {next}
        </section>
    }
    .into_any()
}

fn note(n: Note, base: &str, me: Option<&str>) -> impl IntoView + use<> {
    let t = use_t("mod-notes");
    let person = |w: &Option<Who>| {
        w.as_ref()
            .and_then(|w| w.name.clone().filter(|n| !n.is_empty()).or_else(|| w.handle.clone()))
            .unwrap_or_else(|| t.s("unknown-user", "Deleted user").to_owned())
    };
    if let Some(gone) = n.deleted {
        let day: String = gone.at.chars().take(10).collect();
        let said = t
            .with("deleted-line", "Deleted by {{name}} on {{date}}", &[("name", &person(&gone.by)), ("date", &day)])
            .into_owned();
        return view! { <li><p class="dk-note">{said}</p></li> }.into_any();
    }
    let to = [base, "/", &segment(&n.id)].concat();
    let body = n.body.unwrap_or_default();
    let mine = n.editable_until.is_some() && n.author.as_ref().and_then(|a| a.id.as_deref()) == me;
    let edit = mine.then(|| {
        ask(
            t.s("edit", "Edit note"),
            false,
            view! {
                <form class="dk-form" data-send="PATCH" data-to=to.clone()>
                    <textarea name="body" rows="3" maxlength="2000" required="" aria-label=t.s("edit-label", "Edit note")>
                        {body.clone()}
                    </textarea>
                    {send(t.s("save", "Save"), false)}
                </form>
            },
        )
    });
    let pin = Act::new(
        if n.pinned {
            t.s("unpin", "Unpin note").to_owned()
        } else {
            t.with("pin", "Pin note (up to {{max}})", &[("max", &3)]).into_owned()
        },
        "PATCH",
        to.clone(),
    )
    .body(json!({ "pinned": !n.pinned }))
    .view();
    let delete = Act::new(t.s("delete", "Delete"), "DELETE", to)
        .ask(
            t.s("delete-title", "Delete this note?"),
            t.s(
                "delete-description",
                "It collapses to a \"Deleted by\" line for every admin. The member never sees notes.",
            ),
        )
        .danger()
        .view();
    let earlier = (!n.edited_from.is_empty()).then(|| {
        let versions = n.edited_from.into_iter().map(|v| view! { <li class="ad-pre">{v}</li> }).collect_view();
        view! {
            <details class="ad-fold">
                <summary>{t.s("edited", "edited")}</summary>
                <p class="dk-note">{t.s("earlier-versions", "Earlier versions")}</p>
                <ol class="ad-list">{versions}</ol>
            </details>
        }
    });
    let about = n.report.map(|r| t.with("about-report", "Report: {{reason}}", &[("reason", &r.reason)]).into_owned());
    let struck = n.strike.map(|s| {
        let short: String = s.reason.chars().take(60).collect();
        t.with("about-strike", "Strike: {{reason}}", &[("reason", &short)]).into_owned()
    });
    view! {
        <li>
            <div class="dk-rows__what">
                <p class="dk-line dk-note">
                    {n.pinned.then(|| desk::badge(t.s("pinned", "Pinned"), Tone::Warn))}
                    <b dir="auto">{person(&n.author)}</b>
                    {desk::when(&n.created_at)}
                    {about.map(|a| view! { <span>{a}</span> })}
                    {struck.map(|s| view! { <span>{s}</span> })}
                </p>
                <p class="ad-pre" dir="auto">{linked(&body)}</p>
                {earlier}
            </div>
            <div class="dk-rows__do">{edit} {pin} {delete}</div>
        </li>
    }
    .into_any()
}

/// A note's text with its web addresses as links (`splitNoteText`): shown, never followed by itself.
fn linked(text: &str) -> Vec<AnyView> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("http") {
        let tail = &rest[at..];
        if !tail.starts_with("http://") && !tail.starts_with("https://") {
            out.push(rest[..at + 4].to_owned().into_any());
            rest = &rest[at + 4..];
            continue;
        }
        let end = tail.find(|c: char| c.is_whitespace() || "<>\"'`".contains(c)).unwrap_or(tail.len());
        let link = tail[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
        out.push(rest[..at].to_owned().into_any());
        out.push(
            view! { <a href=link.to_owned() target="_blank" rel="noopener noreferrer nofollow">{link.to_owned()}</a> }
                .into_any(),
        );
        rest = &tail[link.len()..];
    }
    out.push(rest.to_owned().into_any());
    out
}
