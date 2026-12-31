//! /settings/security (`app/routes/_site/settings/security.tsx`): how this account signs in, its sessions, and where it
//! stands (`settings_security_log.rs`). Each panel is drawn here and drawn again from `/api/rs/desk-security` after a
//! change, so that its markup is written once. What the controls do is in `browser/security_desk.rs`, which takes its
//! sentences from `data-words`: every refusal, question and re-ask is React's.

use leptos::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::settings;
use super::settings_acts::{gaps, signed_out};
use super::settings_security_brands::PROVIDERS;
use super::settings_security_log as log;
use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::{DANGER_SM, DEFAULT_SM};
use crate::viewer::use_user;

const PATH: &str = "/settings/security";

pub(super) const PROVIDERS_AT: &str = "/api/account/sign-in-providers";
pub(super) const ACCOUNTS_AT: &str = "/api/auth/list-accounts";
pub(super) const MERGE_AT: &str = "/api/auth/account-merge/eligibility";
pub(super) const SESSION_AT: &str = "/api/auth/get-session?disableCookieCache=true";
pub(super) const SESSIONS_AT: &str = "/api/auth/list-sessions";
pub(super) const PASSKEYS_AT: &str = "/api/auth/passkey/list-user-passkeys";
pub(super) const APPS_AT: &str = "/api/account/apps";
pub(super) const STANDING_AT: &str = "/api/account/standing";
pub(super) const REMOVALS_AT: &str = "/api/moderation/removals";

/// The calls one panel is drawn from, or every panel's.
fn wanted(address: &Address) -> Vec<String> {
    let panel = address.query("panel");
    let of = |name| panel.is_none_or(|p| p == name);
    let mut list: Vec<String> = Vec::new();
    let mut ask = |url: String| {
        if !list.contains(&url) {
            list.push(url);
        }
    };
    if of("signin") {
        [PROVIDERS_AT, ACCOUNTS_AT, MERGE_AT, SESSION_AT].into_iter().for_each(|u| ask(u.to_owned()));
    }
    if of("twofactor") {
        [ACCOUNTS_AT, SESSION_AT].into_iter().for_each(|u| ask(u.to_owned()));
    }
    if of("passkeys") {
        ask(PASSKEYS_AT.to_owned());
    }
    if of("sessions") {
        [SESSIONS_AT, SESSION_AT].into_iter().for_each(|u| ask(u.to_owned()));
    }
    if of("apps") {
        ask(APPS_AT.to_owned());
    }
    if of("activity") {
        ask(log::activity_url(address));
    }
    if of("standing") {
        ask(STANDING_AT.to_owned());
    }
    if of("removals") {
        ask(REMOVALS_AT.to_owned());
    }
    if of("reports") {
        ask(log::reports_url(address));
    }
    list
}

/// What the app answered the panels, found by address.
pub(super) struct Got<'a> {
    wanted: Vec<String>,
    answers: &'a Answers,
}

impl Got<'_> {
    pub fn read<T: DeserializeOwned>(&self, url: &str) -> Option<T> {
        self.answers.found(self.wanted.iter().position(|u| u == url)?)
    }
}

pub fn member_asks(address: &Address) -> Vec<String> {
    wanted(address)
}

/// One panel again, or the next rows of one.
pub fn asks(address: &Address) -> Vec<String> {
    wanted(address)
}

/* ── Shared markup ───────────────────────────────────────────────────────── */

/// A module of the desk with an id to be linked to.
pub(super) fn sheet(
    id: &'static str,
    title: impl Into<String>,
    note: Option<&'static str>,
    head: Option<AnyView>,
    body: impl IntoView,
) -> impl IntoView {
    let labelled = ["desk-m-", id].concat();
    let at = labelled.clone();
    view! {
        <section class="desk-module" id=id aria-labelledby=at>
            <h2 id=labelled class="desk-module__name">{title.into()}</h2>
            <div class="desk-rows">
                {note.map(|note| view! { <p class="desk-note">{note}</p> })}
                {head}
                {body}
            </div>
        </section>
    }
}

/// A line of a panel: a name, what it says about it, and its buttons.
fn line(name: impl IntoView, hint: impl IntoView, control: impl IntoView) -> impl IntoView {
    view! {
        <div class="desk-row">
            <div class="desk-row__text">
                <span class="desk-row__name">{name}</span>
                <span class="desk-row__hint">{hint}</span>
            </div>
            <div class="desk-row__control sec-do">{control}</div>
        </div>
    }
}

/// A date the browser says as how long ago or how soon (`data-rel`).
pub(super) fn when(at: &str) -> impl IntoView + use<> {
    let date = Moment::read(at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    view! { <time datetime=at.to_owned() data-rel="">{date}</time> }
}

/// `words` with `{{when}}` standing where the moment goes.
pub(super) fn timed(words: &'static str, at: &str) -> impl IntoView + use<> {
    let (before, after) = words.split_once("{{when}}").unwrap_or((words, ""));
    view! { {before} {when(at)} {after} }
}

/// The list could not be had: say so and offer to ask again.
pub(super) fn failed(words: &'static str, again: &'static str) -> impl IntoView {
    view! {
        <div class="desk-none" role="alert">
            <p>{words}</p>
            <button type="button" class=DEFAULT_SM data-s="retry">{again}</button>
        </div>
    }
}

/* ── Sign-in methods ─────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
struct Providers {
    providers: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Account {
    id: String,
    provider_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Merge {
    eligible: bool,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Me {
    email: Option<String>,
    email_verified: Option<bool>,
    two_factor_enabled: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Current {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Session {
    user: Me,
    session: Current,
}

fn placeholder(email: &str) -> bool {
    email.trim().to_lowercase().ends_with(".placeholder.invalid")
}

fn password_field(name: &'static str, label: &'static str, complete: &'static str) -> impl IntoView {
    view! {
        <input class="desk-input desk-input--plain" type="password" name=name autocomplete=complete placeholder=label aria-label=label maxlength="128" />
    }
}

fn signin(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let title = t.s("signin-methods-title", "Sign-in methods");
    let note = t.s("signin-methods-connect-another", "Connect another so you never end up with two accounts.");
    let session: Session = got.read(SESSION_AT).unwrap_or_default();
    let offered = got.read::<Providers>(PROVIDERS_AT).unwrap_or_default().providers;
    let accounts: Vec<Account> = got.read(ACCOUNTS_AT).unwrap_or_default();
    let eligible = got.read::<Merge>(MERGE_AT).unwrap_or_default().eligible;
    let email = session.user.email.filter(|e| !e.is_empty());
    let real = email.as_ref().is_some_and(|e| !placeholder(e));
    let verified = session.user.email_verified.unwrap_or(false);
    let shown = email.clone().unwrap_or_default();
    let said = if !real {
        t.s("signin-methods-email-none", "No email on this account").to_owned()
    } else if verified {
        t.with("signin-methods-email-confirmed", "{{email}} · Confirmed", &[("email", &shown)]).into_owned()
    } else {
        t.with("signin-methods-email-unconfirmed", "{{email}} · Not confirmed", &[("email", &shown)]).into_owned()
    };
    let email_name = t.s("signin-methods-email", "Email");
    let send_link = t.s("signin-methods-email-send", "Send link");
    let cancel = t.s("signin-methods-cancel", "Cancel");
    let connected = t.s("signin-methods-connected", "Connected");
    let disconnect = t.s("signin-methods-disconnect", "Disconnect");
    let last = t.s("signin-methods-last", "Your only way to sign in cannot be removed.");
    let only = accounts.len() <= 1;
    let remove = |account: &str, name: &str| {
        view! {
            <button type="button" class=DEFAULT_SM data-s="disconnect" data-account=account.to_owned() data-name=name.to_owned() disabled=only title=only.then_some(last)>
                {disconnect}
            </button>
        }
    };
    let new_email = t.s("signin-methods-email-placeholder", "New email address");
    let password = accounts.iter().any(|a| a.provider_id == "credential");
    let change = password.then(|| {
        let hint =
            t.s("password-change-hint", "At least 8 characters. Your other devices are signed out when it changes.");
        view! {
            {line(
                t.s("signin-methods-password", "Email and password"),
                connected,
                view! {
                    <button type="button" class=DEFAULT_SM data-s="open" data-open="password" data-opener="password">
                        {t.s("password-change-open", "Change password")}
                    </button>
                },
            )}
            <form class="sec-form" data-form="password" hidden="" novalidate="">
                <input type="text" name="username" autocomplete="username" value=shown.clone() hidden="" readonly="" />
                {password_field("current", t.s("password-change-current", "Current password"), "current-password")}
                {password_field("next", t.s("password-change-new", "New password"), "new-password")}
                {password_field("again", t.s("password-change-confirm", "Type the new password again"), "new-password")}
                <p class="sec-error" role="alert" data-error="" hidden=""></p>
                <p class="desk-row__hint" data-hint="">{hint}</p>
                <div class="sec-actions">
                    <button type="button" class=DEFAULT_SM data-s="cancel">{cancel}</button>
                    <button type="submit" class=DEFAULT_SM>{t.s("password-change-submit", "Change password")}</button>
                </div>
            </form>
        }
    });
    let providers = offered
        .iter()
        .filter_map(|id| PROVIDERS.iter().find(|p| p.0 == id))
        .map(|&(id, name, mark)| {
            let row = accounts.iter().find(|a| a.provider_id == id);
            let control = match row {
                Some(row) => remove(&row.id, name).into_any(),
                None => view! {
                    <button type="button" class=DEFAULT_SM data-s="connect" data-provider=id>
                        {t.s("signin-methods-connect", "Connect")}
                    </button>
                }
                .into_any(),
            };
            view! {
                <div class="desk-row sec-who">
                    <span class="sec-mark" aria-hidden="true" inner_html=mark></span>
                    <div class="desk-row__text">
                        <span class="desk-row__name"><bdi>{name}</bdi></span>
                        <span class="desk-row__hint">{if row.is_some() { connected } else { t.s("signin-methods-not-connected", "Not connected") }}</span>
                    </div>
                    <div class="desk-row__control sec-do">{control}</div>
                </div>
            }
        })
        .collect_view();
    // A provider this deploy no longer offers, still on the account.
    let others = accounts
        .iter()
        .filter(|a| a.provider_id != "credential" && !PROVIDERS.iter().any(|p| p.0 == a.provider_id))
        .map(|a| line(a.provider_id.clone(), connected, remove(&a.id, &a.provider_id)))
        .collect_view();
    let merge = eligible.then(|| {
        line(
            t.s("signin-methods-merge-name", "Already have an RMH account?"),
            t.s(
                "signin-methods-merge-hint",
                "This account is new and empty. Move this sign-in to your other account instead.",
            ),
            view! {
                <button type="button" class=DEFAULT_SM data-s="merge">
                    {t.s("signin-methods-merge-action", "Use existing account")}
                </button>
            },
        )
    });
    let verify = (real && !verified).then(|| {
        view! {
            <button type="button" class=DEFAULT_SM data-s="verify" data-email=shown.clone()>
                {t.s("signin-methods-verify", "Send link")}
            </button>
        }
    });
    let body = view! {
        <div class="desk-row sec-fresh" data-fresh="" hidden="">
            <div class="desk-row__text">
                <span class="desk-row__name">{t.s("signin-methods-fresh-title", "Sign in again to make changes")}</span>
                <span class="desk-row__hint">{t.s("signin-methods-fresh-hint", "For your security, changes here need a sign-in from the last 10 minutes.")}</span>
            </div>
            <div class="desk-row__control">
                <button type="button" class=DEFAULT_SM data-s="signin-again">{t.s("signin-methods-sign-in-again", "Sign in again")}</button>
            </div>
        </div>
        {line(
            email_name,
            view! { <bdi class="sec-long">{said}</bdi> },
            view! {
                {verify}
                <button
                    type="button"
                    class=DEFAULT_SM
                    data-s="open"
                    data-open="email"
                    data-opener="email"
                    data-real=real.then_some("")
                    data-verified=verified.then_some("")
                    data-email=shown.clone()
                >
                    {if real { t.s("signin-methods-email-change", "Change") } else { t.s("signin-methods-email-add", "Add email") }}
                </button>
            },
        )}
        <form class="sec-form" data-form="email" hidden="" novalidate="">
            <input class="desk-input desk-input--plain" type="email" name="email" autocomplete="email" placeholder=new_email aria-label=new_email />
            <div class="sec-actions">
                <button type="button" class=DEFAULT_SM data-s="cancel">{cancel}</button>
                <button type="submit" class=DEFAULT_SM>{send_link}</button>
            </div>
        </form>
        {change}
        {providers}
        {others}
        {merge}
    };
    sheet("sign-in-methods", title, Some(note), None, body)
}

/* ── Two-step verification ───────────────────────────────────────────────── */

fn code_form(t: crate::i18n::T) -> impl IntoView {
    let password = t.s("password-change-current", "Current password");
    let cancel = t.s("signin-methods-cancel", "Cancel");
    let code = t.s("two-factor-code-placeholder", "6-digit code");
    let form = |name: &'static str, intro: &'static str, ok: &'static str, class: &'static str| {
        view! {
            <form class="sec-form" data-form=name hidden="" novalidate="">
                <p>{intro}</p>
                <input type="text" name="username" autocomplete="username" hidden="" readonly="" />
                {password_field("password", password, "current-password")}
                <p class="sec-error" role="alert" data-error="" hidden=""></p>
                <div class="sec-actions">
                    <button type="button" class=DEFAULT_SM data-s="cancel">{cancel}</button>
                    <button type="submit" class=class>{ok}</button>
                </div>
            </form>
        }
    };
    let list = |name: &'static str, intro: &'static str| {
        view! {
            <div class="sec-form" data-codes=name hidden="">
                <p role="status">{intro}</p>
                <ul class="sec-codes" aria-label=t.s("two-factor-codes-label", "Backup codes")></ul>
                <div class="sec-actions">
                    <button type="button" class=DEFAULT_SM data-s="copy-codes">{t.s("two-factor-codes-copy", "Copy")}</button>
                    <button type="button" class=DEFAULT_SM data-s="save-codes">{icon(Icon::Download, "")}{t.s("two-factor-codes-download", "Download")}</button>
                    <button type="button" class=DEFAULT_SM data-s="done-codes">{t.s("two-factor-codes-done", "Done")}</button>
                </div>
            </div>
        }
    };
    view! {
        {form(
            "setup",
            t.s("two-factor-password-intro", "Enter your password to start."),
            t.s("two-factor-continue", "Continue"),
            DEFAULT_SM,
        )}
        {form(
            "disable",
            t.s("two-factor-disable-intro", "Enter your password to turn off two-step verification."),
            t.s("two-factor-turn-off", "Turn off"),
            DANGER_SM,
        )}
        {form(
            "new-codes",
            t.s("two-factor-new-codes-intro", "Enter your password to make ten new backup codes. The old ones stop working."),
            t.s("two-factor-make-codes", "Make new codes"),
            DEFAULT_SM,
        )}
        <form class="sec-form" data-form="code" hidden="" novalidate="">
            <p>{t.s("two-factor-scan", "Scan this code with an authenticator app (1Password, Google Authenticator, Authy, or the one built into your password manager), then type the 6-digit code it shows.")}</p>
            <figure class="sec-qr">
                <span data-qr=""></span>
                <figcaption class="sr-only">{t.s("two-factor-qr-label", "QR code for your authenticator app")}</figcaption>
            </figure>
            <p class="desk-row__name">{t.s("two-factor-key-label", "Or enter this key")}</p>
            <p class="sec-key">
                <code dir="ltr" data-key-text=""></code>
                <button type="button" class=DEFAULT_SM data-s="copy-key">{t.s("two-factor-key-copy", "Copy key")}</button>
            </p>
            <input class="desk-input desk-input--plain" name="code" inputmode="numeric" autocomplete="one-time-code" pattern="[0-9]*" maxlength="7" placeholder=code aria-label=code />
            <p class="sec-error" role="alert" data-error="" hidden=""></p>
            <div class="sec-actions">
                <button type="button" class=DEFAULT_SM data-s="cancel">{cancel}</button>
                <button type="submit" class=DEFAULT_SM>{t.s("two-factor-turn-on", "Turn on")}</button>
            </div>
        </form>
        {list("enabled", t.s("two-factor-codes-intro", "Two-step verification is on. Save these backup codes somewhere safe: if you lose your phone, each one signs you in once. They are not shown again."))}
        {list("replaced", t.s("two-factor-codes-replaced", "Your new backup codes. The old ones no longer work. Save these somewhere safe: each one signs you in once."))}
    }
}

fn twofactor(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let has = got.read::<Vec<Account>>(ACCOUNTS_AT).unwrap_or_default().iter().any(|a| a.provider_id == "credential");
    let on = got.read::<Session>(SESSION_AT).unwrap_or_default().user.two_factor_enabled.unwrap_or(false);
    let hint = if !has {
        t.s("two-factor-no-password", "Protects signing in with a password. This account has no password, so there is nothing to protect: your other sign-in methods carry their own.")
    } else if on {
        t.s("two-factor-on", "On. Signing in with your password also asks for a code from your app.")
    } else {
        t.s("two-factor-off", "Off. Turn it on to ask for a code from an app after your password.")
    };
    let open = |form: &'static str, words: &'static str, class: &'static str| {
        view! { <button type="button" class=class data-s="open" data-open=form data-opener="twofactor">{words}</button> }
    };
    let buttons = has.then(|| {
        if on {
            view! {
                {open("new-codes", t.s("two-factor-new-codes", "New backup codes"), DEFAULT_SM)}
                {open("disable", t.s("two-factor-turn-off", "Turn off"), DANGER_SM)}
            }
            .into_any()
        } else {
            open("setup", t.s("two-factor-set-up", "Set up"), DEFAULT_SM).into_any()
        }
    });
    let body = view! {
        {line(t.s("two-factor-row", "Authenticator app"), hint, buttons)}
        {has.then(|| code_form(t))}
    };
    sheet(
        "two-factor",
        t.s("two-factor-title", "Two-step verification"),
        Some(t.s("two-factor-description", "Optional. After your password, enter a code from an authenticator app on your phone, so a stolen password alone cannot sign in.")),
        None,
        body,
    )
}

/* ── Passkeys ────────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Passkey {
    id: String,
    name: Option<String>,
    backed_up: Option<bool>,
    created_at: Option<String>,
}

fn icon_button(act: &'static str, drawn: Icon, label: String, data: (&'static str, String)) -> impl IntoView {
    view! {
        <button type="button" class="sec-icon" data-s=act data-id=data.1 data-name=data.0 aria-label=label.clone() title=label>
            {icon(drawn, "")}
        </button>
    }
}

fn passkeys(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let list: Vec<Passkey> = got.read(PASSKEYS_AT).unwrap_or_default();
    let synced = t.s("passkey-synced", "Synced");
    let added = t.s("passkey-created", "Added {{when}}");
    let rows = list
        .iter()
        .map(|key| {
            let name = key.name.clone().filter(|n| !n.is_empty());
            let shown = name.clone().unwrap_or_else(|| t.s("passkey-unnamed", "Unnamed passkey").to_owned());
            view! {
                <li class="desk-item sec-item">
                    <span class="sec-mark" aria-hidden="true">{icon(Icon::KeyRound, "")}</span>
                    <span class="sec-item__text">
                        <b><bdi>{shown}</bdi></b>
                        <span class="desk-item__meta">
                            {key.created_at.as_deref().map(|at| timed(added, at))}
                            {key.backed_up.unwrap_or(false).then(|| [" · ", synced].concat())}
                        </span>
                    </span>
                    <span class="desk-item__do">
                        <button type="button" class="sec-icon" data-s="rename-passkey" data-id=key.id.clone() data-name=name.clone().unwrap_or_default() aria-label=t.s("passkey-rename", "Rename passkey") title=t.s("passkey-rename", "Rename passkey")>
                            {icon(Icon::Pencil, "")}
                        </button>
                        {icon_button("delete-passkey", Icon::Trash2, t.s("passkey-delete", "Delete passkey").to_owned(), ("", key.id.clone()))}
                    </span>
                </li>
            }
        })
        .collect_view();
    let body = view! {
        <p class="desk-note sec-unsupported" data-unsupported="" hidden="">{t.s("passkeys-unsupported", "This browser does not support passkeys.")}</p>
        {if list.is_empty() {
            view! { <p class="desk-note">{t.s("passkeys-empty", "You have no passkeys yet.")}</p> }.into_any()
        } else {
            view! { <ul>{rows}</ul> }.into_any()
        }}
        <div class="desk-row">
            <button type="button" class=DEFAULT_SM data-s="add-passkey">{icon(Icon::Plus, "")}{t.s("passkey-add", "Add a passkey")}</button>
        </div>
    };
    sheet(
        "passkeys",
        t.s("passkeys-title", "Passkeys"),
        Some(t.s("passkeys-description", "Sign in without a password using Face ID, Touch ID, Windows Hello, or a security key. Passkeys are phishing-resistant and never leave your device.")),
        None,
        body,
    )
}

/* ── Sessions ────────────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Device {
    id: String,
    ip_address: Option<String>,
    user_agent: Option<String>,
    updated_at: Option<String>,
}

/// `describeDevice`: what a browser says of itself, in two words.
fn device(agent: Option<&str>) -> (String, Icon) {
    let Some(ua) = agent.filter(|ua| !ua.is_empty()) else { return ("Unknown device".to_owned(), Icon::Laptop) };
    let low = ua.to_lowercase();
    let has = |needle: &str| low.contains(needle);
    let tablet = has("ipad") || has("tablet");
    let mobile = !tablet && (has("mobi") || has("android") || has("iphone"));
    let os = if has("windows") {
        "Windows"
    } else if has("mac os x") || has("macintosh") {
        "macOS"
    } else if has("android") {
        "Android"
    } else if has("iphone") || has("ipad") || has("ios") {
        "iOS"
    } else if has("linux") {
        "Linux"
    } else {
        ""
    };
    let browser = if has("edg/") {
        "Edge"
    } else if has("opr/") || has("opera") {
        "Opera"
    } else if has("chrome/") {
        "Chrome"
    } else if has("firefox/") {
        "Firefox"
    } else if has("safari/") {
        "Safari"
    } else {
        "Browser"
    };
    let label = if os.is_empty() { browser.to_owned() } else { [browser, " · ", os].concat() };
    let kind = if tablet {
        Icon::Tablet
    } else if mobile {
        Icon::Smartphone
    } else {
        Icon::Laptop
    };
    (label, kind)
}

fn sessions(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let list: Vec<Device> = got.read(SESSIONS_AT).unwrap_or_default();
    let current = got.read::<Session>(SESSION_AT).unwrap_or_default().session.id;
    let out = t.s("session-revoke", "Sign out device");
    let active = t.s("session-active", "Active {{when}}");
    let others = list.iter().any(|d| d.id != current);
    // Tokens are never written into a page: the browser asks for one only when a device is signed out.
    let rows = list
        .iter()
        .map(|d| {
            let (label, kind) = device(d.user_agent.as_deref());
            let here = d.id == current;
            view! {
                <li class="desk-item sec-item">
                    <span class="sec-mark" aria-hidden="true">{icon(kind, "")}</span>
                    <span class="sec-item__text">
                        <b>
                            <bdi>{label}</bdi>
                            {here.then(|| view! { <span class="sec-badge">{t.s("session-current", "This device")}</span> })}
                        </b>
                        <span class="desk-item__meta">
                            {d.ip_address.clone().filter(|ip| !ip.is_empty()).map(|ip| view! { <bdi dir="ltr">{ip}</bdi> " · " })}
                            {d.updated_at.as_deref().map(|at| timed(active, at))}
                        </span>
                    </span>
                    <span class="desk-item__do">
                        {(!here).then(|| icon_button("revoke", Icon::LogOut, out.to_owned(), ("", d.id.clone())))}
                    </span>
                </li>
            }
        })
        .collect_view();
    let body = view! {
        {if list.is_empty() {
            view! { <p class="desk-note">{t.s("sessions-empty", "No active sessions found.")}</p> }.into_any()
        } else {
            view! { <ul>{rows}</ul> }.into_any()
        }}
        {others.then(|| view! {
            <div class="desk-row">
                <button type="button" class=DEFAULT_SM data-s="revoke-others">{icon(Icon::LogOut, "")}{t.s("sessions-revoke-others", "Log out of all other devices")}</button>
            </div>
        })}
    };
    sheet("sessions", t.s("sessions-title", "Active sessions"), None, None, body)
}

/* ── Connected apps ──────────────────────────────────────────────────────── */

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct App {
    client_id: String,
    name: String,
    since: String,
}

#[derive(Deserialize)]
struct Apps {
    apps: Vec<App>,
}

fn apps(got: &Got) -> impl IntoView + use<> {
    let t = use_t("feed");
    let since = t.s("connected-apps-since", "Since {{when}}");
    let list = match got.read::<Apps>(APPS_AT) {
        None => failed(
            t.s("connected-apps-failed", "Could not load your connected apps."),
            t.s("connected-apps-retry", "Try again"),
        )
        .into_any(),
        Some(found) if found.apps.is_empty() => {
            view! { <p class="desk-note">{t.s("connected-apps-none", "None yet.")}</p> }.into_any()
        }
        Some(found) => {
            let rows = found
                .apps
                .into_iter()
                .map(|app| {
                    let date = Moment::read(&app.since).map(|m| m.day(Day::Medium)).unwrap_or_default();
                    let label = t.with("connected-apps-end-label", "Sign out of {{app}}", &[("app", &app.name)]).into_owned();
                    view! {
                        <li class="desk-item sec-item">
                            <span class="sec-mark" aria-hidden="true">{icon(Icon::Gamepad2, "")}</span>
                            <span class="sec-item__text">
                                <b><bdi>{app.name.clone()}</bdi></b>
                                <span class="desk-item__meta">{since.replace("{{when}}", &date)}</span>
                            </span>
                            <span class="desk-item__do">
                                <button type="button" class="sec-icon" data-s="end-app" data-id=app.client_id data-name=app.name aria-label=label.clone() title=label>
                                    {icon(Icon::LogOut, "")}
                                </button>
                            </span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul>{rows}</ul> }.into_any()
        }
    };
    sheet(
        "connected-apps",
        t.s("connected-apps-title", "Connected apps"),
        Some(t.s("connected-apps-text", "Games and apps where you signed in with RMH Studios.")),
        None,
        list,
    )
}

/* ── The page ────────────────────────────────────────────────────────────── */

/// One panel, wrapped so that the browser can put a new one in its place.
fn panel(name: &'static str, got: &Got, address: &Address) -> AnyView {
    let inside = match name {
        "signin" => signin(got).into_any(),
        "twofactor" => twofactor(got).into_any(),
        "passkeys" => passkeys(got).into_any(),
        "sessions" => sessions(got).into_any(),
        "apps" => apps(got).into_any(),
        "activity" => log::activity(got, address).into_any(),
        "standing" => log::standing(got).into_any(),
        "removals" => log::removals(got).into_any(),
        _ => log::reports(got, address).into_any(),
    };
    view! { <div class="sec-panel" data-panel=name>{inside}</div> }.into_any()
}

const PANELS: &[&str] =
    &["signin", "twofactor", "passkeys", "sessions", "apps", "activity", "standing", "removals", "reports"];

/// The sentences the browser says, in the page's language; `%{name}` is filled in there.
fn sentences() -> String {
    let t = use_t("feed");
    let pages = use_t("pages");
    let removal = use_t("removal-appeals");
    let reports = use_t("my-reports");
    let say = |text: &'static str| Value::String(gaps(text));
    let words: Vec<(&str, Value)> = vec![
        ("linkFailed", say(t.s("signin-methods-link-failed", "Could not connect that account."))),
        ("linkTaken", say(t.s("signin-methods-link-taken", "That account already signs in to a different RMH account."))),
        ("disconnectTitle", say(t.s("signin-methods-disconnect-title", "Disconnect {{name}}?"))),
        ("disconnectBody", say(t.s("signin-methods-disconnect-body", "You will no longer be able to sign in with {{name}}."))),
        ("disconnect", say(t.s("signin-methods-disconnect", "Disconnect"))),
        ("disconnectFailed", say(t.s("signin-methods-disconnect-failed", "Could not disconnect it."))),
        ("disconnected", say(t.s("signin-methods-disconnected", "{{name}} disconnected."))),
        ("verifyFailed", say(t.s("signin-methods-verify-failed", "Could not send the link."))),
        ("verifySent", say(t.s("signin-methods-verify-sent", "Confirmation link sent to {{email}}."))),
        ("badEmail", say(pages.s("validation-email", "Enter a valid email address."))),
        ("emailFailed", say(t.s("signin-methods-email-failed", "Could not change the email."))),
        ("emailApprove", say(t.s("signin-methods-email-approve", "Check {{email}} to approve the change. We then send a link to the new address."))),
        ("emailConfirm", say(t.s("signin-methods-email-confirm", "Check {{email}} for a link. The address changes when you open it."))),
        ("mergeTitle", say(t.s("signin-methods-merge-title", "Use an existing account?"))),
        ("mergeBody", say(t.s("signin-methods-merge-body", "You will sign in to your other RMH account, and this sign-in will move to it. This new account is then closed. It has no posts, coins or games, so nothing is lost."))),
        ("mergeContinue", say(t.s("signin-methods-merge-continue", "Continue"))),
        ("mergeFailed", say(t.s("signin-methods-merge-failed", "Could not start. Try again."))),
        ("currentMissing", say(t.s("password-change-current-missing", "Enter your current password."))),
        ("passwordLength", say(t.s("password-change-length", "Use 8 to 128 characters."))),
        ("passwordMismatch", say(t.s("password-change-mismatch", "The two new passwords do not match."))),
        ("passwordSame", say(t.s("password-change-same", "The new password is the same as the current one."))),
        ("passwordWrong", say(t.s("password-change-wrong", "Your current password is not right."))),
        ("passwordFailed", say(t.s("password-change-failed", "Could not change your password."))),
        ("passwordDone", say(t.s("password-change-done", "Password changed. Your other devices were signed out."))),
        ("enterPassword", say(t.s("two-factor-password-missing", "Enter your password."))),
        ("wrongPassword", say(t.s("two-factor-password-wrong", "That password is not right."))),
        ("disableFailed", say(t.s("two-factor-disable-failed", "Could not turn it off."))),
        ("disabled", say(t.s("two-factor-disabled", "Two-step verification is off."))),
        ("codesFailed", say(t.s("two-factor-codes-failed", "Could not make new codes."))),
        ("generic", say(t.s("two-factor-generic-error", "Something went wrong. Please try again."))),
        ("startFailed", say(t.s("two-factor-start-failed", "Could not start the setup."))),
        ("codeFormat", say(t.s("two-factor-code-format", "Enter the 6-digit code from your app."))),
        ("codeWrong", say(t.s("two-factor-code-wrong", "That code is not right. Check the time on your phone and try the newest code."))),
        ("confirmFailed", say(t.s("two-factor-confirm-failed", "Could not check the code."))),
        ("copied", say(use_t("c-ui").s("copied", "Copied"))),
        ("nameMobile", say(t.s("passkey-default-name-mobile", "Mobile device"))),
        ("nameDesktop", say(t.s("passkey-default-name-desktop", "This computer"))),
        ("passkeyAddFailed", say(t.s("passkey-add-failed", "Could not add passkey."))),
        ("passkeyAdded", say(t.s("passkey-added", "Passkey added."))),
        ("passkeyCancelled", say(t.s("passkey-add-cancelled", "Passkey setup was cancelled."))),
        ("renamePrompt", say(t.s("passkey-rename-prompt", "New name for this passkey:"))),
        ("renameFailed", say(t.s("passkey-rename-failed", "Could not rename passkey."))),
        ("deleteTitle", say(t.s("passkey-delete-title", "Remove this passkey?"))),
        ("deleteBody", say(t.s("passkey-delete-confirm", "You will no longer be able to sign in with it."))),
        ("deleteOk", say(t.s("passkey-delete", "Delete passkey"))),
        ("deleted", say(t.s("passkey-deleted", "Passkey removed."))),
        ("deleteFailed", say(t.s("passkey-delete-failed", "Could not remove passkey."))),
        ("revokeTitle", say(t.s("session-revoke-title", "Sign this device out?"))),
        ("revokeBody", say(t.s("session-revoke-confirm", "It will need to log in again."))),
        ("revokeOk", say(t.s("session-revoke", "Sign out device"))),
        ("revoked", say(t.s("session-revoked", "Device signed out."))),
        ("revokeFailed", say(t.s("session-revoke-failed", "Could not sign that device out."))),
        ("othersTitle", say(t.s("session-revoke-others-title", "Sign out of every other device?"))),
        ("othersBody", say(t.s("session-revoke-others-confirm", "You will stay signed in here."))),
        ("othersOk", say(t.s("sessions-revoke-others", "Log out of all other devices"))),
        ("othersDone", say(t.s("session-revoked-others", "All other devices signed out."))),
        ("othersFailed", say(t.s("session-revoke-others-failed", "Could not sign out other devices."))),
        ("endTitle", say(t.s("connected-apps-end-title", "Sign out of {{app}}?"))),
        ("endBody", say(t.s("connected-apps-end-text", "It is signed out on every device. You can sign in there again."))),
        ("endOk", say(t.s("connected-apps-end", "Sign out"))),
        ("endFailed", say(t.s("connected-apps-end-failed", "Could not sign out of that app."))),
        ("appealDone", say(t.s("appeal-submitted", "Appeal submitted. A moderator will review it."))),
        ("appealFailed", say(t.s("appeal-failed", "Could not submit your appeal."))),
        ("askedDone", say(removal.s("asked-toast", "Asked. A moderator will look again."))),
        ("askFailed", say(removal.s("ask-failed", "Could not send your request."))),
        ("withdrawTitle", say(reports.s("withdraw-title", "Withdraw this report?"))),
        ("withdrawBody", say(reports.s("withdraw-description", "Moderators will not review it. You can report this again later."))),
        ("withdrawOk", say(reports.s("withdraw", "Withdraw"))),
        ("withdrawnDone", say(reports.s("withdrawn-toast", "Report withdrawn."))),
        ("withdrawFailed", say(reports.s("withdraw-failed", "Could not withdraw the report."))),
    ];
    json!(words.into_iter().collect::<std::collections::BTreeMap<_, _>>()).to_string()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let member = use_user().is_some();
    let body = if member {
        let got = Got { wanted: wanted(address), answers };
        view! {
            <div class="desk-acts sec" data-secure="" data-words=sentences()>
                {PANELS.iter().map(|name| panel(name, &got, address)).collect_view()}
            </div>
        }
        .into_any()
    } else {
        signed_out(t.s("security-signed-out", "Sign in to manage your security settings."), PATH).into_any()
    };
    settings::private(PATH, settings::page("security", t.s("security-title", "Security"), body))
}

/// `/api/rs/desk-security?panel=…`: that panel as it now stands.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let name = PANELS.iter().find(|p| Some(**p) == address.query("panel"))?;
    let got = Got { wanted: wanted(address), answers };
    let view = panel(name, &got, address);
    drawn(view)
}
