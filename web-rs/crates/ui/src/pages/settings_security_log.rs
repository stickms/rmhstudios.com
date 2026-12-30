//! The lower half of /settings/security: recent activity, account standing, what was removed after a report, and the
//! member's own reports (`SecurityActivityPanel.tsx`, `AccountStandingPanel.tsx`, `RemovalsPanel.tsx`,
//! `MyReportsPanel.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::settings_security::{Got, REMOVALS_AT, STANDING_AT, failed, sheet, timed, when};
use super::settings_security_kinds::KINDS;
use crate::address::{Address, href};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::RelativeTime;
use crate::ui::button::DEFAULT_SM;

/// A value of the address for one panel, when it is that panel that is asked for again.
fn asked<'a>(address: &'a Address, panel: &str, name: &str) -> Option<&'a str> {
    (address.query("panel") == Some(panel)).then(|| address.query(name)).flatten()
}

fn activity_filter(address: &Address) -> &'static str {
    match asked(address, "activity", "filter") {
        Some("sign-ins") => "sign-ins",
        Some("methods") => "methods",
        Some("account") => "account",
        _ => "all",
    }
}

fn reports_filter(address: &Address) -> &'static str {
    match asked(address, "reports", "filter") {
        Some("open") => "open",
        Some("closed") => "closed",
        _ => "all",
    }
}

pub(super) fn activity_url(address: &Address) -> String {
    let query = [("filter", Some(activity_filter(address))), ("cursor", asked(address, "activity", "cursor"))];
    href("/api/settings/security/activity", &query)
}

pub(super) fn reports_url(address: &Address) -> String {
    let query = [("filter", Some(reports_filter(address))), ("cursor", asked(address, "reports", "cursor"))];
    href("/api/account/reports", &query)
}

fn tabs(label: &'static str, chosen: &'static str, list: [Option<(&'static str, &'static str)>; 4]) -> impl IntoView {
    let buttons = list
        .into_iter()
        .flatten()
        .map(|(id, words)| {
            let on = id == chosen;
            view! {
                <button type="button" role="tab" class="desk-tab" data-s="tab" data-filter=id aria-selected=if on { "true" } else { "false" } aria-current=on.then_some("true") tabindex=if on { "0" } else { "-1" }>
                    {words}
                </button>
            }
        })
        .collect_view();
    view! { <div class="desk-tabs sec-tabs" role="tablist" aria-label=label>{buttons}</div> }
}

fn more(panel: &str, filter: &str, cursor: &str, words: &'static str) -> impl IntoView + use<> {
    let path =
        href("/api/rs/desk-security", &[("panel", Some(panel)), ("filter", Some(filter)), ("cursor", Some(cursor))]);
    view! {
        <div class="desk-row" data-more-row="">
            <button type="button" class=DEFAULT_SM data-s="more" data-more=path>{words}</button>
        </div>
    }
}

/* ── Recent activity ─────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Detail {
    provider_id: Option<String>,
    provider_ids: Vec<String>,
    old_handle: Option<String>,
    new_handle: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Event {
    kind: String,
    device: Option<String>,
    created_at: String,
    this_device: bool,
    same_network: Option<bool>,
    detail: Option<Detail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Events {
    items: Vec<Event>,
    next_cursor: Option<String>,
}

fn provider(id: &str) -> String {
    super::settings_security_brands::PROVIDERS.iter().find(|p| p.0 == id).map_or(id, |p| p.1).to_owned()
}

fn sentence(item: &Event) -> String {
    let t = use_t("security-activity");
    let detail = item.detail.as_ref();
    let device = item.device.clone().unwrap_or_default();
    let name = detail.and_then(|d| d.provider_id.as_deref()).map(provider).unwrap_or_default();
    let names =
        detail.map(|d| d.provider_ids.iter().map(|id| provider(id)).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let on_device = |plain: (&str, &'static str), with: (&str, &'static str)| {
        if device.is_empty() {
            t.s(plain.0, plain.1).to_owned()
        } else {
            t.with(with.0, with.1, &[("device", &device)]).into_owned()
        }
    };
    let with_provider = |plain: (&str, &'static str), with: (&str, &'static str)| {
        if name.is_empty() {
            t.s(plain.0, plain.1).to_owned()
        } else {
            t.with(with.0, with.1, &[("provider", &name)]).into_owned()
        }
    };
    let say = |key: &str, english: &'static str| t.s(key, english).to_owned();
    match item.kind.as_str() {
        "sign_in" => on_device(("event-sign-in", "Signed in"), ("event-sign-in-device", "Signed in on {{device}}")),
        "sign_in_new_device" => on_device(
            ("event-sign-in-new-device", "Signed in from a new device"),
            ("event-sign-in-new-device-device", "Signed in from a new device: {{device}}"),
        ),
        "sign_out" => {
            on_device(("event-sign-out", "Signed out"), ("event-sign-out-device", "Signed out on {{device}}"))
        }
        "session_revoked" => on_device(
            ("event-session-revoked", "Session ended"),
            ("event-session-revoked-device", "Session ended on {{device}}"),
        ),
        "other_sessions_revoked" => say("event-other-sessions-revoked", "Signed out of other devices"),
        "method_connected" => with_provider(
            ("event-method-connected", "Sign-in method connected"),
            ("event-method-connected-provider", "{{provider}} connected as a sign-in method"),
        ),
        "method_removed" => with_provider(
            ("event-method-removed", "Sign-in method removed"),
            ("event-method-removed-provider", "{{provider}} removed as a sign-in method"),
        ),
        "account_merged" if !names.is_empty() => t
            .with(
                "event-account-merged-providers",
                "Another account was merged in: {{providers}}",
                &[("providers", &names)],
            )
            .into_owned(),
        "account_merged" => say("event-account-merged", "Another account was merged in"),
        "passkey_added" => say("event-passkey-added", "Passkey added"),
        "passkey_removed" => say("event-passkey-removed", "Passkey removed"),
        "password_changed" => say("event-password-changed", "Password changed"),
        "password_reset_requested" => say("event-password-reset-requested", "Password reset requested"),
        "password_reset_completed" => say(
            "event-password-reset-completed",
            "Password reset. Every device was signed out and coin transfers are paused for 72 hours",
        ),
        "email_changed" => say("event-email-changed", "Email change requested"),
        "handle_changed" => match detail.and_then(|d| Some((d.old_handle.clone()?, d.new_handle.clone()?))) {
            Some((old, new)) => t
                .with(
                    "event-handle-changed-names",
                    "Handle changed from @{{oldHandle}} to @{{newHandle}}",
                    &[("oldHandle", &old), ("newHandle", &new)],
                )
                .into_owned(),
            None => say("event-handle-changed", "Handle changed"),
        },
        "deletion_scheduled" => say("event-deletion-scheduled", "Account deletion scheduled"),
        "deletion_cancelled" => say("event-deletion-cancelled", "Account deletion cancelled"),
        "account_secured_by_admin" => say(
            "event-account-secured-by-admin",
            "Staff signed this account out everywhere and revoked its API keys, tokens and webhooks",
        ),
        "two_factor_enabled" => say("event-two-factor-enabled", "Two-step verification turned on"),
        "two_factor_disabled" => say("event-two-factor-disabled", "Two-step verification turned off"),
        "backup_codes_regenerated" => {
            say("event-backup-codes-regenerated", "New backup codes made. The old ones no longer work")
        }
        other => other.to_owned(),
    }
}

fn mark(kind: &str) -> Icon {
    match kind {
        "sign_in" | "method_connected" => Icon::LogIn,
        "sign_in_new_device" | "account_secured_by_admin" => Icon::ShieldAlert,
        "account_merged" => Icon::Merge,
        "email_changed" => Icon::AtSign,
        "handle_changed" => Icon::User,
        "deletion_scheduled" | "deletion_cancelled" => Icon::Trash2,
        "two_factor_enabled" => Icon::ShieldCheck,
        "two_factor_disabled" => Icon::ShieldOff,
        "passkey_added"
        | "passkey_removed"
        | "password_changed"
        | "password_reset_requested"
        | "password_reset_completed"
        | "backup_codes_regenerated" => Icon::KeyRound,
        _ => Icon::LogOut,
    }
}

/// `isUnfamiliarEvent`: what somebody else could have done.
fn unfamiliar(kind: &str, here: bool) -> bool {
    !here
        && matches!(
            kind,
            "sign_in_new_device"
                | "method_connected"
                | "method_removed"
                | "account_merged"
                | "passkey_added"
                | "passkey_removed"
                | "password_changed"
                | "password_reset_requested"
                | "password_reset_completed"
                | "email_changed"
                | "deletion_scheduled"
                | "two_factor_enabled"
                | "two_factor_disabled"
                | "backup_codes_regenerated"
        )
}

/// One translated sentence with `<sessions>` and `<methods>` marking the words that link to those panels.
fn not_you(line: &str) -> Vec<AnyView> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find('<') {
        let found = [("<sessions>", "</sessions>", "#sessions"), ("<methods>", "</methods>", "#sign-in-methods")]
            .into_iter()
            .find_map(|(open, close, to)| {
                let inner = rest[at..].strip_prefix(open)?;
                let end = inner.find(close)?;
                Some((to, &inner[..end], &inner[end + close.len()..]))
            });
        let Some((to, words, after)) = found else { break };
        out.push(rest[..at].to_owned().into_any());
        out.push(view! { <a href=to>{words.to_owned()}</a> }.into_any());
        rest = after;
    }
    out.push(rest.to_owned().into_any());
    out
}

pub(super) fn activity(got: &Got, address: &Address) -> impl IntoView + use<> {
    let t = use_t("security-activity");
    let filter = activity_filter(address);
    let list = tabs(
        t.s("filter-label", "Filter activity"),
        filter,
        [
            Some(("all", t.s("filter-all", "All"))),
            Some(("sign-ins", t.s("filter-sign-ins", "Sign-ins"))),
            Some(("methods", t.s("filter-methods", "How you sign in"))),
            Some(("account", t.s("filter-account", "Account"))),
        ],
    );
    let body = match got.read::<Events>(&activity_url(address)) {
        None => failed(t.s("error-title", "Could not load activity."), t.s("retry", "Try again")).into_any(),
        Some(page) if page.items.is_empty() => {
            view! { <div class="desk-none"><p><b>{t.s("empty-title", "No activity yet.")}</b></p></div> }.into_any()
        }
        Some(page) => {
            let next = page.next_cursor.clone();
            let rows = page
                .items
                .iter()
                .map(|item| {
                    let network = item.same_network.filter(|_| !item.this_device).map(|same| {
                        if same {
                            t.s("same-network", "Same network as this device")
                        } else {
                            t.s("different-network", "Different network from this device")
                        }
                    });
                    view! {
                        <li class="desk-item sec-item sec-event">
                            <span class="sec-mark" aria-hidden="true">{icon(mark(&item.kind), "")}</span>
                            <span class="sec-item__text">
                                <span>
                                    {sentence(item)}
                                    {item.this_device.then(|| view! { <span class="sec-badge">{t.s("this-device", "This device")}</span> })}
                                </span>
                                <span class="desk-item__meta">
                                    {when(&item.created_at)}
                                    {network.map(|words| view! { " · " {words} })}
                                </span>
                                {unfamiliar(&item.kind, item.this_device).then(|| {
                                    let line = t.s("not-you", "Not you? <sessions>Sign out your devices</sessions> or <methods>review your sign-in methods</methods>.");
                                    view! { <span class="sec-not-you">{not_you(line)}</span> }
                                })}
                            </span>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <ul>{rows}</ul>
                {next.map(|cursor| more("activity", filter, &cursor, t.s("load-more", "Show more")))}
            }
            .into_any()
        }
    };
    let download = view! {
        <p class="desk-row">
            <a class=DEFAULT_SM href="/api/settings/security/activity/export" download="">{icon(Icon::Download, "")}{t.s("download", "Download CSV")}</a>
        </p>
    };
    sheet(
        "recent-activity",
        t.s("title", "Recent activity"),
        Some(t.s("description", "Sign-ins, sessions ended and changes to how you sign in, kept for a year. Devices are named by browser and system only.")),
        Some(download.into_any()),
        view! { {list} {body} },
    )
}

/* ── Account standing ────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Restriction {
    feature: String,
    reason: String,
    expires_at: Option<String>,
    lifted_at: Option<String>,
    active: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Strike {
    id: String,
    reason: String,
    created_at: String,
    expires_at: Option<String>,
    active: bool,
    entity_type: Option<String>,
    entity_id: Option<String>,
    appeal_status: String,
    appeal_text: Option<String>,
    appeal_note: Option<String>,
    can_appeal: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Standing {
    level: String,
    active_strikes: usize,
    total_strikes: usize,
    auto_ban_threshold: usize,
    appeal_window_days: usize,
    banned: bool,
    banned_until: Option<String>,
    ban_reason: Option<String>,
    strikes: Vec<Strike>,
    restrictions: Vec<Restriction>,
}

fn feature(id: &str) -> &'static str {
    let t = use_t("c-moderation");
    match id {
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

fn strike(s: Strike) -> impl IntoView {
    let t = use_t("feed");
    let overturned = s.appeal_status == "OVERTURNED";
    let (state, tone) = if overturned {
        (t.s("appeal-overturned", "Overturned"), "good")
    } else if s.active {
        (t.s("strike-active", "Active"), "bad")
    } else {
        (t.s("strike-expired", "Expired"), "")
    };
    let appeal = match s.appeal_status.as_str() {
        "PENDING" => Some((t.s("appeal-pending", "Appeal under review"), "warn")),
        "UPHELD" => Some((t.s("appeal-upheld", "Appeal declined"), "")),
        _ => None,
    };
    let to = s.entity_id.as_deref().and_then(|id| match s.entity_type.as_deref() {
        Some("build") => Some(["/builds/", id].concat()),
        Some("rmhark") => Some(["/thread/", id].concat()),
        _ => None,
    });
    let expiry = s.expires_at.as_deref().map(|at| {
        let ahead = Moment::read(at).is_some_and(|m| m.ms() > now_ms());
        let words = if ahead {
            t.s("strike-expires", "Expires {{when}}")
        } else {
            t.s("strike-expired-when", "Expired {{when}}")
        };
        view! { <span class="desk-item__meta sec-full">{timed(words, at)}</span> }
    });
    let text = s.appeal_text.map(|text| {
        view! {
            <div class="sec-full sec-appeal">
                <b>{t.s("your-appeal", "Your appeal")}</b>
                <p>{text}</p>
                {s.appeal_note.map(|note| view! { <b>{t.s("moderator-response", "Moderator response")}</b> <p>{note}</p> })}
            </div>
        }
    });
    let form = s.can_appeal.then(|| {
        let placeholder = t.s("appeal-placeholder", "Explain why this strike should be removed. Be specific — a moderator reads this.");
        view! {
            <button type="button" class=DEFAULT_SM data-s="open" data-open=["appeal-", &s.id].concat() data-opener=["strike-", &s.id].concat()>
                {t.s("appeal-this-strike", "Appeal this strike")}
            </button>
            <form class="sec-form sec-full" data-form=["appeal-", &s.id].concat() data-kind="appeal" data-id=s.id.clone() hidden="" novalidate="">
                <textarea class="desk-input desk-input--plain" name="text" rows="4" maxlength="2000" placeholder=placeholder aria-label=t.s("appeal-label", "Your appeal")></textarea>
                <div class="sec-actions">
                    <span class="desk-item__meta" data-count=t.with("appeal-counter_other", "{{count}} / {{max}}", &[("count", &"%s"), ("max", &2000)])></span>
                    <button type="button" class=DEFAULT_SM data-s="cancel">{t.s("cancel", "Cancel")}</button>
                    <button type="submit" class=DEFAULT_SM data-sending=t.s("appeal-sending", "Sending…") disabled="">{t.s("appeal-submit", "Submit appeal")}</button>
                </div>
            </form>
        }
    });
    view! {
        <li class="desk-item sec-strike">
            <span class=["sec-badge sec-badge--", tone].concat()>{state}</span>
            {appeal.map(|(words, tone)| view! { <span class=["sec-badge sec-badge--", tone].concat()>{words}</span> })}
            <span class="desk-item__meta">{when(&s.created_at)}</span>
            {to.map(|to| view! { <a class="sec-end" href=localized(&to)>{t.s("view-content", "View content")}{icon(Icon::ExternalLink, "")}</a> })}
            <p class=if overturned { "sec-full sec-struck" } else { "sec-full" }>{s.reason}</p>
            {expiry}
            {text}
            {form}
        </li>
    }
}

/// The server's clock: what has passed is said as passed.
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

pub(super) fn standing(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let Some(s) = got.read::<Standing>(STANDING_AT) else {
        let words = t.s("standing-unavailable", "Could not load your account status.");
        return sheet(
            "account-status",
            words,
            None,
            None,
            failed(words, use_t("security-activity").s("retry", "Try again")),
        )
        .into_any();
    };
    let (label, note) = match s.level.as_str() {
        "WARNED" => (
            t.s("standing-warned", "Warning on file"),
            t.s(
                "standing-warned-desc",
                "You have an active strike. Your account works normally, but further strikes carry restrictions.",
            ),
        ),
        "AT_RISK" => (
            t.s("standing-at-risk", "At risk"),
            t.s("standing-at-risk-desc", "One more active strike will suspend your account for 7 days."),
        ),
        "RESTRICTED" => (
            t.s("standing-restricted", "Restricted"),
            t.s("standing-restricted-desc", "Your account is currently suspended."),
        ),
        _ => (
            t.s("standing-good", "Good standing"),
            t.s("standing-good-desc", "No active strikes on your account. Nothing is limited."),
        ),
    };
    let level = match s.level.as_str() {
        "RESTRICTED" => (Icon::ShieldX, "bad"),
        "WARNED" | "AT_RISK" => (Icon::ShieldAlert, "warn"),
        _ => (Icon::ShieldCheck, "good"),
    };
    let days = t.count("standing-appeal-days", "{{count}} day", "{{count}} days", s.appeal_window_days).into_owned();
    let banned = s.banned.then(|| {
        view! {
            <div class="desk-row sec-banned" role="note">
                <div class="desk-row__text">
                    <span class="desk-row__name">{t.s("standing-suspended", "Account suspended")}</span>
                    <span>{s.ban_reason.clone().unwrap_or_else(|| t.s("standing-suspended-generic", "Policy violation.").to_owned())}</span>
                    {s.banned_until.as_deref().map(|at| view! { <span class="desk-row__hint">{timed(t.s("standing-suspended-until", "Ends {{when}}"), at)}</span> })}
                </div>
            </div>
        }
    });
    let summary = view! {
        <div class=["sec-figures sec-figures--", level.1].concat()>
            <span class="sec-level" aria-hidden="true">{icon(level.0, "")}</span>
            <dl>
                <div><dt>{t.s("standing-active-strikes", "Active strikes")}</dt><dd><bdi dir="ltr">{s.active_strikes}<small>" / "{s.auto_ban_threshold}</small></bdi></dd></div>
                <div><dt>{t.s("standing-total-strikes", "Total on record")}</dt><dd>{s.total_strikes}</dd></div>
                <div><dt>{t.s("standing-appeal-window", "Appeal window")}</dt><dd>{days}</dd></div>
            </dl>
        </div>
        {banned}
    };
    let restrictions = (!s.restrictions.is_empty()).then(|| {
        let words = use_t("c-moderation");
        let rows = s
            .restrictions
            .into_iter()
            .map(|r| {
                let status = if r.lifted_at.is_some() {
                    words.s("restriction-lifted", "Lifted early").into_any()
                } else if !r.active {
                    words.s("restriction-ended", "Ended").into_any()
                } else if let Some(at) = r.expires_at.as_deref() {
                    view! { {words.s("restriction-until", "Ends")} " " {when(at)} }.into_any()
                } else {
                    words.s("restriction-permanent", "Permanent").into_any()
                };
                view! {
                    <li class="desk-item sec-strike" data-over=(!r.active).then_some("")>
                        <b class="sec-full">{feature(&r.feature)}</b>
                        <span class="sec-full">{r.reason}</span>
                        <span class="desk-item__meta">{status}</span>
                    </li>
                }
            })
            .collect_view();
        sheet(
            "restrictions",
            t.s("standing-restrictions", "Feature restrictions"),
            Some(t.s(
                "standing-restrictions-desc",
                "Features site moderation has restricted on your account. Everything else works as usual.",
            )),
            None,
            view! { <ul>{rows}</ul> },
        )
    });
    let history = if s.strikes.is_empty() {
        view! { <div class="desk-none"><p><b>{t.s("standing-empty", "No strikes on your account.")}</b></p></div> }
            .into_any()
    } else {
        view! { <ul>{s.strikes.into_iter().map(strike).collect_view()}</ul> }.into_any()
    };
    view! {
        {sheet("account-status", label, Some(note), None, summary)}
        {restrictions}
        {sheet("history", t.s("standing-history", "Moderation history"), None, None, history)}
    }
    .into_any()
}

/* ── Removed after a report ──────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Removal {
    id: String,
    kind: String,
    title: Option<String>,
    removed_at: String,
    state: String,
    can_ask: bool,
    reversible: bool,
}

#[derive(Deserialize)]
struct Removals {
    items: Vec<Removal>,
}

fn kind_word(kind: &str) -> String {
    let t = use_t("my-reports");
    KINDS
        .iter()
        .find(|k| k.0 == kind)
        .map_or_else(|| kind.to_owned(), |k| t.s(&["kind-", k.0].concat(), k.1).to_owned())
}

fn state_words(r: &Removal) -> Option<&'static str> {
    let t = use_t("removal-appeals");
    // `restoreLeavesItemOff`: what comes back unpublished.
    let off = matches!(
        r.kind.as_str(),
        "study-deck" | "persona" | "home-listing" | "rmhbox-pack" | "tf2-hud" | "tf2-loadout" | "deadlock-build"
    );
    Some(match r.state.as_str() {
        "restored" if off => t.s("state-restored", "Restored. You can publish it again."),
        "restored" => t.s("state-restored-back", "Restored. It is back where it was."),
        "upheld" => t.s("state-upheld", "A moderator looked again. It stays removed."),
        "asked" => t.s("state-asked", "A moderator will look again."),
        _ if !r.reversible => t.s("state-final", "This was deleted and cannot be restored."),
        _ if !r.can_ask => t.s("state-closed", "The time to ask for a second look has passed."),
        _ => return None,
    })
}

pub(super) fn removals(got: &Got) -> impl IntoView + use<> {
    let t = use_t("removal-appeals");
    let body = match got.read::<Removals>(REMOVALS_AT) {
        None => failed(t.s("error", "Could not load your removals."), t.s("retry", "Try again")).into_any(),
        Some(found) if found.items.is_empty() => {
            view! { <p class="desk-note">{t.s("empty", "Nothing of yours has been removed after a report.")}</p> }
                .into_any()
        }
        Some(found) => {
            let rows = found
                .items
                .into_iter()
                .map(|r| {
                    let kind = kind_word(&r.kind);
                    let state = state_words(&r);
                    let removed = t.s("removed-when", "Removed");
                    let ask = r.can_ask.then(|| {
                        let label = t.with("ask-label", "Ask for a second look: {{kind}}", &[("kind", &kind)]).into_owned();
                        let note = ["sec-note-", &r.id].concat();
                        view! {
                            <button type="button" class=DEFAULT_SM aria-label=label data-s="open" data-open=["ask-", &r.id].concat() data-opener=["removal-", &r.id].concat()>
                                {t.s("ask", "Ask for a second look")}
                            </button>
                            <form class="sec-form sec-full" data-form=["ask-", &r.id].concat() data-kind="removal" data-id=r.id.clone() hidden="" novalidate="">
                                <label for=note.clone()>{t.s("note-label", "Tell the moderator why (optional)")}</label>
                                <textarea class="desk-input desk-input--plain" id=note name="note" rows="3" maxlength="500"></textarea>
                                <div class="sec-actions">
                                    <button type="button" class=DEFAULT_SM data-s="cancel">{t.s("cancel", "Cancel")}</button>
                                    <button type="submit" class=DEFAULT_SM data-sending=t.s("sending", "Sending…")>{t.s("send", "Send request")}</button>
                                </div>
                            </form>
                        }
                    });
                    view! {
                        <li class="desk-item sec-strike">
                            <b class="sec-full">
                                {kind.clone()}
                                {r.title.clone().filter(|x| !x.is_empty()).map(|title| view! { ": " <bdi>{title}</bdi> })}
                            </b>
                            <span class="desk-item__meta">
                                {removed} " "
                                {Moment::read(&r.removed_at).map(|at| view! { <RelativeTime at=at /> })}
                            </span>
                            {state.map(|words| view! { <span class="desk-item__word sec-end">{words}</span> })}
                            {ask}
                        </li>
                    }
                })
                .collect_view();
            view! { <ul>{rows}</ul> }.into_any()
        }
    };
    sheet(
        "removals",
        t.s("title", "Removed after a report"),
        Some(t.s(
            "description",
            "Things of yours a moderator took down after a report. You never see who reported or who decided.",
        )),
        None,
        body,
    )
}

/* ── Your reports ────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default)]
struct Target {
    kind: String,
    available: bool,
    name: Option<String>,
    href: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Report {
    id: String,
    reason: String,
    created_at: String,
    status: String,
    can_withdraw: bool,
    target: Target,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reports {
    items: Vec<Report>,
    next_cursor: Option<String>,
}

fn reason(id: &str) -> &'static str {
    let t = use_t("c-moderation");
    match id {
        "SPAM" => t.s("reason-spam", "Spam or scam"),
        "HARASSMENT" => t.s("reason-harassment", "Harassment or bullying"),
        "HATE" => t.s("reason-hate", "Hate speech"),
        "VIOLENCE" => t.s("reason-violence", "Violence or threats"),
        "SEXUAL" => t.s("reason-sexual", "Sexual or explicit content"),
        "SELF_HARM" => t.s("reason-self-harm", "Self-harm"),
        "MISINFORMATION" => t.s("reason-misinformation", "Misinformation"),
        "ILLEGAL" => t.s("reason-illegal", "Illegal content"),
        _ => t.s("reason-other", "Something else"),
    }
}

fn what(target: &Target) -> String {
    let t = use_t("my-reports");
    let kind = kind_word(&target.kind);
    if !target.available {
        let gone = KINDS.iter().find(|k| k.0 == target.kind).and_then(|k| Some((k.0, k.2?)));
        return gone.map_or(kind, |(id, words)| t.s(&["gone-", id].concat(), words).to_owned());
    }
    match target.name.as_deref().filter(|n| !n.is_empty()) {
        Some(name) => t.with("what-named", "{{kind}}: {{name}}", &[("kind", &kind), ("name", &name)]).into_owned(),
        None => kind,
    }
}

fn status(id: &str) -> &'static str {
    let t = use_t("my-reports");
    match id {
        "REVIEWING" => t.s("status-reviewing", "Being reviewed"),
        "ACTION_TAKEN" => t.s("status-action-taken", "Action taken"),
        "NO_VIOLATION" => t.s("status-no-violation", "No violation found"),
        "WITHDRAWN" => t.s("status-withdrawn", "Withdrawn"),
        _ => t.s("status-waiting", "Waiting for review"),
    }
}

pub(super) fn reports(got: &Got, address: &Address) -> impl IntoView + use<> {
    let t = use_t("my-reports");
    let filter = reports_filter(address);
    let list = tabs(
        t.s("filters", "Filter your reports"),
        filter,
        [
            Some(("all", t.s("filter-all", "All"))),
            Some(("open", t.s("filter-open", "Open"))),
            Some(("closed", t.s("filter-closed", "Closed"))),
            None,
        ],
    );
    let body = match got.read::<Reports>(&reports_url(address)) {
        None => failed(t.s("error", "Could not load your reports."), t.s("retry", "Try again")).into_any(),
        Some(page) if page.items.is_empty() => {
            let title = if filter == "all" {
                t.s("empty", "You have not reported anything.")
            } else {
                t.s("empty-filter", "No reports here.")
            };
            view! {
                <div class="desk-none">
                    <p><b>{title}</b></p>
                    <p>{t.s("empty-hint", "Use Report on a post, reply or profile when something breaks the rules.")}</p>
                </div>
            }
            .into_any()
        }
        Some(page) => {
            let next = page.next_cursor.clone();
            let rows = page
                .items
                .into_iter()
                .map(|r| {
                    let words = what(&r.target);
                    let label = t.with("withdraw-label", "Withdraw report: {{what}}", &[("what", &words)]).into_owned();
                    let named = match r.target.href.as_deref() {
                        Some(to) => view! { <a href=localized(to)><bdi>{words}</bdi></a> }.into_any(),
                        None => view! { <bdi>{words}</bdi> }.into_any(),
                    };
                    view! {
                        <li class="desk-item sec-strike">
                            <span class="sec-full">{named}</span>
                            <span class="desk-item__meta">
                                {reason(&r.reason)} " · "
                                {Moment::read(&r.created_at).map(|at| view! { <RelativeTime at=at /> })}
                            </span>
                            <span class="desk-item__word sec-end">{status(&r.status)}</span>
                            {r.can_withdraw.then(|| view! {
                                <button type="button" class=DEFAULT_SM aria-label=label data-s="withdraw" data-id=r.id.clone()>{t.s("withdraw", "Withdraw")}</button>
                            })}
                        </li>
                    }
                })
                .collect_view();
            view! {
                <ul>{rows}</ul>
                {next.map(|cursor| more("reports", filter, &cursor, t.s("load-more", "Load more")))}
            }
            .into_any()
        }
    };
    sheet(
        "your-reports",
        t.s("title", "Your reports"),
        Some(t.s(
            "description",
            "Reports you made in the last 180 days, and what came of them. You never see who decided or what was done.",
        )),
        None,
        view! { {list} {body} },
    )
}
