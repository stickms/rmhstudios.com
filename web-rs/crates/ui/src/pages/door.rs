//! The stage door: /login with its steps, /reset-password, /oauth/consent and /account/connect. The page's name stands
//! large, the door with its light beside it. Every view is in the document; `browser/door.rs` shows the one in hand
//! and talks to the site's auth endpoints, as `app/routes/login.tsx`, `reset-password.tsx`, `oauth.consent.tsx` and
//! `_site/account/connect.tsx` do.
//!
//! No form here can send a password in an address: every one is `method="post"`, and its button is shut until the
//! script is here to take the press (a form whose default button is shut is not sent by the Enter key either).

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::door as rules;
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::Viewer;

/// The React `Input`'s classes.
const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    providers: Vec<String>,
    turnstile_site_key: Option<String>,
}

/// What the build takes from the React app (`scripts/web-rs/data.ts`).
#[derive(Deserialize)]
struct Data {
    icons: HashMap<String, String>,
    names: HashMap<String, String>,
    apps: Vec<App>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct App {
    client_id: String,
    name: String,
}

pub(super) fn login_asks(_: &Address) -> Vec<String> {
    vec!["/api/sign-in-config".to_owned()]
}

pub(super) fn connect_asks(_: &Address) -> Vec<String> {
    vec!["/api/auth/account-merge/pending".to_owned(), "/api/auth/account-merge/eligibility".to_owned()]
}

fn viewer() -> Option<(String, String)> {
    let viewer = use_context::<StoredValue<Viewer>>()?;
    viewer.with_value(|v| v.user.as_ref().map(|u| (u.id.clone(), u.name.clone().unwrap_or_default())))
}

/// ` data-name="value"`.
fn attr(name: &str, value: &str) -> String {
    [" data-", name, r#"=""#, &esc(value), r#"""#].concat()
}

/// A button of the kit. `extra` is more attributes, `inner` its own markup.
fn button(variant: Variant, extra: &str, inner: &str) -> String {
    [
        r#"<button data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size="default" class=""#,
        variant.class(Size::Default),
        r#" sd-btn" "#,
        extra,
        ">",
        inner,
        "</button>",
    ]
    .concat()
}

/// The button that sends a form. It is shut until the script is here.
fn submit(variant: Variant, label: &str) -> String {
    button(variant, r#"type="submit" data-wait disabled"#, &[r#"<span data-label>"#, &esc(label), "</span>"].concat())
}

/// A button that only asks for something.
fn act(variant: Variant, act: &str, label: &str) -> String {
    button(variant, &[r#"type="button" data-act=""#, act, "\""].concat(), &esc(label))
}

fn link(variant: Variant, to: &str, label: &str, extra: &str) -> String {
    [
        r#"<a data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size="default" class=""#,
        variant.class(Size::Default),
        r#" sd-btn" href=""#,
        &esc(to),
        r#"""#,
        extra,
        ">",
        &esc(label),
        "</a>",
    ]
    .concat()
}

/// A field with its glyph. `rest` is more attributes.
fn field(icon: Option<Icon>, kind: &str, name: &str, id: &str, autocomplete: &str, label: &str, rest: &str) -> String {
    let glyph = icon.map(|i| markup(i, "sd-glyph")).unwrap_or_default();
    [
        r#"<div class="sd-field">"#,
        &glyph,
        r#"<input data-slot="input" class=""#,
        INPUT,
        r#"" type=""#,
        kind,
        r#"" name=""#,
        name,
        r#"" id=""#,
        id,
        r#"" autocomplete=""#,
        autocomplete,
        r#"" aria-label=""#,
        &esc(label),
        r#"" placeholder=""#,
        &esc(label),
        r#"" "#,
        rest,
        "></div>",
    ]
    .concat()
}

/// Where a form says what went wrong.
fn error(id: &str) -> String {
    [r#"<p class="sd-error" role="alert" id=""#, id, r#"" data-error hidden></p>"#].concat()
}

/// A form. It never goes by GET, and it is never sent by the browser itself once the script is here.
fn form(name: &str, class: &str, inner: &str) -> String {
    [r#"<form method="post" novalidate data-form=""#, name, r#"" class="sd-form "#, class, r#"">"#, inner, "</form>"]
        .concat()
}

/// The door, its light over it.
fn door(inner: &str) -> String {
    [r#"<div class="sd-door"><span class="sd-lamp" aria-hidden="true"></span>"#, inner, "</div>"].concat()
}

/// The page: the sign with its name, then the door.
fn stage(name: &str, data: &str, title: &str, under: &str, inner: &str) -> String {
    [
        r#"<div class="sd-stage" data-stage=""#,
        name,
        r#"""#,
        data,
        r#"><header class="sd-sign"><h1>"#,
        title,
        "</h1>",
        under,
        "</header>",
        &door(inner),
        "</div>",
    ]
    .concat()
}

fn page(body: String, head: Head) -> Option<Drawn> {
    let view = view! {
        <div data-slot="site-main-column" class="sd-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div inner_html=body></div>
        </div>
    };
    Some(drawn(view)?.with_head(head))
}

/// A reader with a session has nothing to do here: they are sent on at once (`browser/door.rs`).
fn forward(to: &str, referred: bool, title: &str) -> String {
    let t = use_t("pages");
    stage(
        "forward",
        &[attr("back", to), if referred { " data-referred".to_owned() } else { String::new() }].concat(),
        title,
        "",
        &[
            r#"<p role="status">"#,
            &esc(t.s("loading", "Loading…")),
            "</p>",
            &link(Variant::Primary, to, use_t("feed").s("connect-continue", "Continue"), ""),
        ]
        .concat(),
    )
}

/// What a sign-in or an email link that came back here says of itself.
fn notice(code: &str) -> &'static str {
    let t = use_t("pages");
    match code {
        "account_not_linked" => t.s(
            "notice-account-not-linked",
            "An RMH account already uses that email, but it was not connected automatically because the email is not confirmed on both sides. Sign in the way you did before, then connect it in Settings, Security.",
        ),
        "TOKEN_EXPIRED" | "INVALID_TOKEN" => {
            t.s("notice-link-expired", "That link has expired or was already used. Sign in to get a new one.")
        }
        "access_denied" => t.s("notice-cancelled", "Sign-in was cancelled."),
        _ => t.s("notice-sign-in-failed", "Sign-in did not finish. Try again."),
    }
}

fn provider_label(id: &str) -> Option<&'static str> {
    let t = use_t("pages");
    Some(match id {
        "discord" => t.s("continue-with-discord", "Continue with Discord"),
        "github" => t.s("continue-with-github", "Continue with GitHub"),
        "steam" => t.s("continue-with-steam", "Continue with Steam"),
        "twitch" => t.s("continue-with-twitch", "Continue with Twitch"),
        "microsoft" => t.s("continue-with-microsoft", "Continue with Microsoft"),
        "gitlab" => t.s("continue-with-gitlab", "Continue with GitLab"),
        "twitter" => t.s("continue-with-x", "Continue with X"),
        _ => return None,
    })
}

/// The providers in rows that fill evenly, every button as wide as a full row's.
fn providers(ids: &[String], icons: &HashMap<String, String>) -> String {
    let known: Vec<_> = ids.iter().filter_map(|id| Some((id, provider_label(id)?))).collect();
    let (rows, columns) = rules::provider_rows(known.len());
    let columns = columns.to_string();
    let mut rest = known.as_slice();
    let mut out = String::from(r#"<div class="sd-providers" style="--columns:"#);
    out += &columns;
    out += r#"">"#;
    for size in rows {
        let (row, after) = rest.split_at(size.min(rest.len()));
        rest = after;
        out += r#"<div class="sd-row">"#;
        for (id, label) in row {
            let extra = [
                r#"type="button" data-act="social" data-provider=""#,
                &esc(id),
                r#"" aria-label=""#,
                &esc(label),
                r#"" title=""#,
                &esc(label),
                "\"",
            ]
            .concat();
            out += &button(Variant::Default, &extra, icons.get(*id).map(String::as_str).unwrap_or_default());
        }
        out += "</div>";
    }
    out += "</div>";
    out
}

fn heading(text: &str) -> String {
    [r#"<h2 class="sd-heading">"#, &esc(text), "</h2>"].concat()
}

fn words(text: &str) -> String {
    [r#"<p class="sd-words">"#, &esc(text), "</p>"].concat()
}

/// Two texts of which the mode shows one.
fn either(sign_in: &str, sign_up: &str) -> String {
    [r#"<span class="sd-in">"#, &esc(sign_in), r#"</span><span class="sd-up">"#, &esc(sign_up), "</span>"].concat()
}

/// The sign-in and sign-up view: passkey, providers, email.
fn start_view(config: &Config, data: &Data) -> String {
    let t = use_t("pages");
    let passkey = button(
        Variant::Default,
        r#"type="button" data-act="passkey""#,
        &[
            markup(Icon::Fingerprint, "h-5 w-5"),
            [r#"<span data-label>"#, &esc(t.s("continue-with-passkey", "Sign in with a passkey")), "</span>"].concat(),
        ]
        .concat(),
    );
    let avatar_label = t.s("field-avatar-file", "Choose an avatar picture");
    let avatar = [
        r#"<div class="sd-avatar sd-up"><button type="button" data-act="avatar" aria-label=""#,
        &esc(avatar_label),
        r#""><img src="/images/social/default_avatar.png" alt=""#,
        &esc(t.s("avatar-preview-alt", "Avatar preview")),
        r#"" width="72" height="72" data-preview><span aria-hidden="true">"#,
        &markup(Icon::Camera, "h-4 w-4"),
        r#"</span></button><input type="file" accept="image/png,image/jpeg,image/gif,image/webp" data-file hidden aria-label=""#,
        &esc(avatar_label),
        r#""><p>"#,
        &esc(t.s("optional-profile-picture", "Optional profile picture")),
        "</p></div>",
    ]
    .concat();
    let name = [
        r#"<div class="sd-up">"#,
        &field(
            Some(Icon::User),
            "text",
            "name",
            "sd-name",
            "name",
            t.s("display-name-placeholder", "Display name"),
            "required",
        ),
        "</div>",
    ]
    .concat();
    let email_label = t.s("email-placeholder", "Email address");
    let described = r#"required aria-describedby="sd-email-error""#;
    // "webauthn" lets the browser offer saved passkeys in the field's own list.
    let email = field(Some(Icon::Mail), "email", "email", "sd-email", "username webauthn", email_label, described);
    let password = field(
        Some(Icon::Lock),
        "password",
        "password",
        "sd-password",
        "current-password",
        t.s("password-placeholder", "Password"),
        r#"required minlength="8" aria-describedby="sd-email-error""#,
    );
    let forgot = [
        r#"<div class="sd-end sd-in">"#,
        &act(Variant::Ghost, "forgot", t.s("forgot-password-link", "Forgot password?")),
        "</div>",
    ]
    .concat();
    let captcha = if config.turnstile_site_key.is_some() {
        r#"<div class="sd-captcha sd-up" data-captcha="sign-up"></div>"#
    } else {
        ""
    };
    let send = button(
        Variant::Default,
        r#"type="submit" data-wait disabled"#,
        &[
            r#"<span data-label>"#,
            &either(t.s("sign-in-btn", "Sign in"), t.s("create-account-btn", "Create account")),
            "</span>",
        ]
        .concat(),
    );
    let email_form = form(
        "email",
        "sd-email-form",
        &[avatar, name, email, password, forgot, captcha.to_owned(), error("sd-email-error"), send].concat(),
    );
    let open = button(
        Variant::Default,
        r#"type="button" data-act="email""#,
        &[
            markup(Icon::Mail, "h-4 w-4"),
            ["<span>", &esc(t.s("continue-with-email", "Continue with email")), "</span>"].concat(),
        ]
        .concat(),
    );
    let switch = [
        r#"<button type="button" class="sd-switch" data-act="mode"><span>"#,
        &either(
            t.s("no-account-prompt", "Don't have an account?"),
            t.s("already-have-account-prompt", "Already have an account?"),
        ),
        r#"</span> <b>"#,
        &either(t.s("sign-up-action", "Sign up"), t.s("sign-in-action", "Sign in")),
        "</b></button>",
    ]
    .concat();
    [
        r#"<div class="sd-view" data-is="start"><div class="sd-in">"#,
        &passkey,
        "</div>",
        &providers(&config.providers, &data.icons),
        r#"<p class="sd-or"><span>"#,
        &esc(t.s("or-with-email", "or with email")),
        "</span></p>",
        r#"<div class="sd-email-open">"#,
        &open,
        "</div>",
        &email_form,
        &error("sd-start-error"),
        &switch,
        "<noscript><p class=\"sd-words\">",
        &esc(t.s("needs-script", "Signing in needs JavaScript.")),
        "</p></noscript></div>",
    ]
    .concat()
}

/// The six-digit code that confirms an address.
fn code_view() -> String {
    let t = use_t("pages");
    let label = t.s("code-label", "Verification code");
    // `one-time-code` and a numeric pad: iOS and macOS offer the code from Mail, Android from Gmail.
    let input = [
        r#"<label class="sr-only" for="sd-code">"#,
        &esc(label),
        r#"</label><input data-slot="input" class=""#,
        INPUT,
        r#" sd-code" id="sd-code" name="otp" type="text" inputmode="numeric" autocomplete="one-time-code" pattern="[0-9]*" maxlength="6" aria-describedby="sd-code-error">"#,
    ]
    .concat();
    let inner = [
        heading(t.s("check-inbox-title", "Check your inbox")),
        r#"<p class="sd-words" data-sent></p>"#.to_owned(),
        input,
        error("sd-code-error"),
        submit(Variant::Primary, t.s("code-submit", "Confirm email")),
        [
            r#"<div class="sd-line">"#,
            &act(Variant::Ghost, "resend", t.s("code-resend", "Send a new code")),
            &act(Variant::Ghost, "back", t.s("check-inbox-back", "Back to sign in")),
            "</div>",
        ]
        .concat(),
    ]
    .concat();
    [r#"<div class="sd-view" data-is="code">"#, &form("code", "", &inner), "</div>"].concat()
}

/// "Forgot password?": the address, then that a link is on its way. The answer is the same whether or not the address
/// has an account.
fn forgot_views(config: &Config) -> String {
    let t = use_t("pages");
    let email = field(
        Some(Icon::Mail),
        "email",
        "email",
        "sd-forgot-email",
        "email",
        t.s("email-placeholder", "Email address"),
        r#"required aria-describedby="sd-forgot-error""#,
    );
    let captcha = if config.turnstile_site_key.is_some() {
        r#"<div class="sd-captcha" data-captcha="password-reset"></div>"#
    } else {
        ""
    };
    let back = act(Variant::Ghost, "back", t.s("check-inbox-back", "Back to sign in"));
    let inner = [
        heading(t.s("forgot-title", "Reset your password")),
        words(t.s(
            "forgot-desc",
            "Enter the email you sign in with and we will send you a link to choose a new password.",
        )),
        email,
        error("sd-forgot-error"),
        captcha.to_owned(),
        submit(Variant::Primary, t.s("forgot-submit", "Send reset link")),
        [r#"<div class="sd-line">"#, &back, "</div>"].concat(),
    ]
    .concat();
    [
        r#"<div class="sd-view" data-is="forgot">"#,
        &form("forgot", "", &inner),
        r#"</div><div class="sd-view" data-is="sent">"#,
        &heading(t.s("check-inbox-title", "Check your inbox")),
        r#"<p class="sd-words" data-sent></p>"#,
        &back,
        "</div>",
    ]
    .concat()
}

/// The second step of a password sign-in.
fn two_view() -> String {
    let t = use_t("pages");
    let code = [
        r#"<label class="sr-only" for="sd-two">"#,
        &either(
            t.s("two-factor-code-label", "Authenticator code"),
            t.s("two-factor-backup-label", "Backup code"),
        ),
        r#"</label><input data-slot="input" class=""#,
        INPUT,
        r#" sd-code" id="sd-two" name="otp" type="text" inputmode="numeric" autocomplete="one-time-code" autocapitalize="off" spellcheck="false" maxlength="6" aria-describedby="sd-two-error">"#,
    ]
    .concat();
    let trust = [
        r#"<div class="sd-trust"><button type="button" role="switch" data-act="trust" aria-checked="false" aria-labelledby="sd-trust" data-slot="switch" class=""#,
        &switch_class(false),
        // The classes of the switch turned on, for `crates/client/door.js`, which swaps them.
        r#"" data-other=""#,
        &esc(&switch_class(true)),
        r#""><span aria-hidden="true" class=""#,
        thumb_class(false),
        r#"" data-other=""#,
        thumb_class(true),
        r#""></span></button><span id="sd-trust">"#,
        &esc(t.s("two-factor-trust", "Trust this device for 30 days")),
        "</span></div>",
    ]
    .concat();
    let toggle = button(
        Variant::Ghost,
        r#"type="button" data-act="backup""#,
        &[
            r#"<span class="sd-app">"#,
            &esc(t.s("two-factor-use-backup", "Use a backup code")),
            r#"</span><span class="sd-spare">"#,
            &esc(t.s("two-factor-use-app", "Use your authenticator app")),
            "</span>",
        ]
        .concat(),
    );
    let inner =
        [
            [
                r#"<h2 class="sd-heading"><span class="sd-app">"#,
                &esc(t.s("two-factor-code-title", "Enter your code")),
                r#"</span><span class="sd-spare">"#,
                &esc(t.s("two-factor-backup-title", "Enter a backup code")),
                "</span></h2>",
            ]
            .concat(),
            [
                r#"<p class="sd-words"><span class="sd-app">"#,
                &esc(t.s(
                    "two-factor-code-body",
                    "Open your authenticator app and enter the 6-digit code for RMH Studios.",
                )),
                r#"</span><span class="sd-spare">"#,
                &esc(t.s(
                    "two-factor-backup-body",
                    "Use one of the backup codes you saved when you turned on two-step verification. Each works once.",
                )),
                "</span></p>",
            ]
            .concat(),
            code,
            error("sd-two-error"),
            trust,
            submit(Variant::Primary, t.s("two-factor-verify", "Verify")),
            [
                r#"<div class="sd-line">"#,
                &toggle,
                &act(Variant::Ghost, "back", t.s("check-inbox-back", "Back to sign in")),
                "</div>",
            ]
            .concat(),
        ]
        .concat();
    [r#"<div class="sd-view" data-is="two">"#, &form("two", "", &inner), "</div>"].concat()
}

/// Two-step verification, offered once after an email sign-up; `browser/door_setup.rs` fills the second view.
fn offer_views() -> String {
    let t = use_t("pages");
    let title = t.s("two-factor-offer-title", "Add two-step verification?");
    [
        r#"<div class="sd-view" data-is="offer">"#,
        &heading(title),
        &words(t.s(
            "two-factor-offer-body",
            "When you sign in with your password, we also ask for a code from an authenticator app on your phone. It is optional, and you can turn it on later in Settings, Security.",
        )),
        &act(Variant::Primary, "setup", t.s("two-factor-offer-set-up", "Set up")),
        &act(Variant::Default, "done", t.s("two-factor-offer-skip", "Not now")),
        r#"</div><div class="sd-view" data-is="setup">"#,
        &heading(title),
        r#"<div data-setup></div></div>"#,
    ]
    .concat()
}

pub(super) fn login(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let raw = ["callbackURL", "callbackUrl", "next"].iter().find_map(|name| address.query(name)).unwrap_or_default();
    let back = rules::safe_path(raw);
    let title = either(t.s("welcome-back", "Welcome back"), t.s("create-account-heading", "Create your account"));
    let head = Head {
        title: "Login | RMH".to_owned(),
        description: "Sign in to RMH Studios, or make an account to post, play and save your progress.".to_owned(),
        path: "/login".to_owned(),
        ..Head::default()
    };
    if viewer().is_some() {
        // A caller that named nowhere sends them back to the page of ours they came from.
        return page(forward(back, !raw.starts_with('/'), &title), head);
    }
    let config: Config = answers.found(0)?;
    let data: Data = answers.found(1)?;
    let said = address
        .query("error")
        .map(|code| [r#"<p class="sd-notice" role="status">"#, &esc(notice(code)), "</p>"].concat());
    let mut data_attrs = [r#" data-view="start" data-mode="in""#, &attr("back", back)].concat();
    // A caller that named nowhere sends them back to the page of ours they came from.
    if !raw.starts_with('/') {
        data_attrs += " data-referred";
    }
    if let Some(key) = &config.turnstile_site_key {
        data_attrs += &attr("key", key);
    }
    let views = [start_view(&config, &data), code_view(), forgot_views(&config), two_view(), offer_views()].concat();
    page(stage("login", &data_attrs, &title, said.as_deref().unwrap_or_default(), &views), head)
}

pub(super) fn reset(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let broken = address.query("token").is_none() || address.query("error").is_some();
    let title = esc(t.s("reset-title", "Choose a new password"));
    let expired = t
        .s("reset-link-expired", "This link has expired or was already used. Ask for a new one from the sign-in page.");
    let sign_in = localized("/login");
    let back = [
        r#"<a class="sd-back" href=""#,
        &esc(&sign_in),
        r#"">"#,
        &markup(Icon::ArrowLeft, "h-4 w-4 rtl:-scale-x-100"),
        &esc(t.s("check-inbox-back", "Back to sign in")),
        "</a>",
    ]
    .concat();
    let new = |name: &str, id: &str, label: &str| {
        field(
            Some(Icon::Lock),
            "password",
            name,
            id,
            "new-password",
            label,
            r#"required minlength="8" aria-describedby="reset-error""#,
        )
    };
    let fields = [
        // So that a password manager files the new password under the right account.
        r#"<input type="text" name="username" autocomplete="username" hidden readonly>"#.to_owned(),
        new("new-password", "sd-new", t.s("reset-new-placeholder", "New password")),
        new("confirm-password", "sd-again", t.s("reset-confirm-placeholder", "Type it again")),
        error("reset-error"),
        submit(Variant::Primary, t.s("reset-submit", "Change password")),
    ]
    .concat();
    let views = [
        r#"<div class="sd-view" data-is="form">"#,
        &form("reset", "", &fields),
        r#"</div><div class="sd-view" data-is="done"><p class="sd-words" role="status">"#,
        &esc(t.s(
            "reset-done",
            "Your password is changed, and you are signed out on every device. Sign in with the new one.",
        )),
        "</p>",
        &link(Variant::Primary, &sign_in, t.s("sign-in-btn", "Sign in"), ""),
        r#"</div><div class="sd-view" data-is="broken"><p class="sd-words" role="alert">"#,
        &esc(expired),
        "</p>",
        &link(Variant::Primary, &sign_in, t.s("reset-back-to-sign-in", "Go to sign in"), ""),
        "</div>",
        &back,
    ]
    .concat();
    let data = [r#" data-view=""#, if broken { "broken" } else { "form" }, r#"""#].concat();
    page(
        stage("reset", &data, &title, "", &views),
        Head {
            title: "Reset password | RMH Studios".to_owned(),
            description: "Choose a new password for your RMH Studios account with the link from your email.".to_owned(),
            path: "/reset-password".to_owned(),
            noindex: true,
            no_referrer: true,
            ..Head::default()
        },
    )
}

pub(super) fn consent(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let data: Data = answers.found(0)?;
    let query = address.query("q").and_then(rules::unpack_query);
    let params: HashMap<String, String> = query
        .as_deref()
        .map(|q| url::form_urlencoded::parse(q.trim_start_matches('?').as_bytes()).into_owned().collect())
        .unwrap_or_default();
    let client = params.get("client_id").map(String::as_str).unwrap_or_default();
    let app = data.apps.iter().find(|app| app.client_id == client);
    let head = Head {
        title: "Sign in with RMH Studios | RMH Studios".to_owned(),
        description:
            "A game or app asks to sign you in with your RMH Studios account. See what it gets, then allow it or not."
                .to_owned(),
        path: "/oauth/consent".to_owned(),
        hidden: true,
        ..Head::default()
    };
    let (Some(app), Some(query)) = (app, query.as_deref()) else {
        let title = esc(t.s("oauth-broken-title", "Nobody is asking"));
        let inner = [
            words(t.s(
                "oauth-broken",
                "This page opens from a game or app when you sign in there. Start again from the app.",
            )),
            link(Variant::Primary, &localized("/"), t.s("oauth-home", "Go to RMH Studios"), ""),
        ]
        .concat();
        return page(stage("closed", "", &title, "", &inner), head);
    };
    let title = esc(&t.with("oauth-title", "Sign in to {{app}}", &[("app", &app.name)]));
    let signed = viewer().map(|(_, name)| {
        [r#"<p class="sd-notice">"#, &esc(&t.with("oauth-as", "as {{name}}", &[("name", &name)])), "</p>"].concat()
    });
    let worlds = params.get("scope").is_some_and(|scope| scope.split(' ').any(|s| s == "worlds"));
    let mut gets = vec![t.s("oauth-gets-profile", "Your name, handle and picture")];
    if worlds {
        gets.push(
            t.s("oauth-gets-worlds-and-saves", "Your worlds and their saves: make them, join them and host them"),
        );
    }
    let list: String = gets
        .iter()
        .map(|line| ["<li>", &markup(Icon::Check, "h-4 w-4"), "<span>", &esc(line), "</span></li>"].concat())
        .collect();
    let answer = |variant, accept: &str, label| {
        let extra = [r#"type="button" data-act="answer" data-accept=""#, accept, r#"" data-wait disabled"#].concat();
        button(variant, &extra, &esc(label))
    };
    let inner = [
        heading(t.s("oauth-gets", "It gets")),
        ["<ul class=\"sd-gets\">", &list, "</ul>"].concat(),
        words(t.s(
            "oauth-gets-not",
            "It does not get your email address or password. You can end this in Settings, Security.",
        )),
        [
            r#"<p class="sd-error" role="alert" data-error hidden>"#,
            &esc(t.s("oauth-failed", "That did not work. Go back to the app and start signing in again.")),
            "</p>",
        ]
        .concat(),
        [
            r#"<p class="sd-words" role="status" data-finished hidden>"#,
            &esc(&t.with("oauth-done", "You can go back to {{app}} now.", &[("app", &app.name)])),
            "</p>",
        ]
        .concat(),
        [
            r#"<div class="sd-pair">"#,
            &answer(Variant::Default, "no", t.s("oauth-deny", "Not now")),
            &answer(Variant::Primary, "yes", t.s("oauth-allow", "Allow")),
            "</div>",
        ]
        .concat(),
    ]
    .concat();
    page(stage("consent", &attr("query", query), &title, signed.as_deref().unwrap_or_default(), &inner), head)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    pending: Option<Waiting>,
}

#[derive(Deserialize)]
struct Waiting {
    name: Option<String>,
    #[serde(default)]
    methods: Vec<String>,
}

#[derive(Deserialize)]
struct Eligibility {
    eligible: bool,
    #[serde(default)]
    methods: Vec<String>,
}

/// The methods by their brands' names, or as they are.
fn named(methods: &[String], names: &HashMap<String, String>) -> String {
    methods.iter().map(|m| names.get(m).unwrap_or(m).as_str()).collect::<Vec<_>>().join(", ")
}

pub(super) fn connect(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let next = rules::safe_path(address.query("next").unwrap_or_default());
    let title = esc(t.s("connect-title", "Connect accounts"));
    let head = Head {
        title: "Connect accounts | RMH Studios".to_owned(),
        description:
            "Join a new sign-in method to the RMH account you already have, after confirming that it is yours."
                .to_owned(),
        path: "/account/connect".to_owned(),
        hidden: true,
        ..Head::default()
    };
    // Where this page leads back to from /login, the same after a merge is started.
    let here = ["/account/connect?next=", &segment(next)].concat();
    let Some((_, current)) = viewer() else {
        let login = localized(&["/login?callbackURL=", &segment(&here)].concat());
        let inner = [
            heading(t.s("connect-signed-out", "Sign in to the account you want to keep.")),
            link(Variant::Primary, &login, use_t("common").s("sign-in", "Sign in"), ""),
        ]
        .concat();
        return page(stage("closed", "", &title, "", &inner), head);
    };
    let pending: Pending = answers.found(0)?;
    let data: Data = answers.found(2)?;
    let mut data_attrs = [attr("next", next), attr("here", &here)].concat();
    let (view, inner) = if let Some(waiting) = pending.pending {
        let methods = named(&waiting.methods, &data.names);
        data_attrs += &attr("methods", &methods);
        let inner = [
            heading(&t.with("connect-confirm-title", "Connect {{methods}} to this account?", &[("methods", &methods)])),
            words(&t.with(
                "connect-confirm-body",
                "You will be able to sign in to this account ({{current}}) with {{methods}}. The new, empty account {{name}} will be closed.",
                &[("current", &current), ("methods", &methods), ("name", &waiting.name.unwrap_or_default())],
            )),
            words(t.s("connect-confirm-warning", "Only confirm if you started this yourself, on this device, a moment ago.")),
            [
                r#"<div class="sd-pair">"#,
                &button(
                    Variant::Primary,
                    r#"type="button" data-act="confirm" data-wait disabled"#,
                    &esc(t.s("connect-confirm-action", "Connect")),
                ),
                &button(
                    Variant::Default,
                    r#"type="button" data-act="cancel" data-wait disabled"#,
                    &esc(t.s("connect-confirm-cancel", "Cancel")),
                ),
                "</div>",
            ]
            .concat(),
        ]
        .concat();
        ("ask", inner)
    } else {
        let eligible: Eligibility = answers.found(1)?;
        if !eligible.eligible {
            return page(forward(next, false, &title), head);
        }
        let methods = named(&eligible.methods, &data.names);
        let inner = [
            heading(t.s("connect-offer-title", "Is this your first RMH account?")),
            words(&t.with(
                "connect-offer-body",
                "You just created a new account with {{methods}}. If you already have an RMH account, sign in to it and we will connect {{methods}} to it instead, so everything stays in one place.",
                &[("methods", &methods)],
            )),
            link(Variant::Primary, next, t.s("connect-offer-new", "Continue with this new account"), " data-on"),
            button(
                Variant::Default,
                r#"type="button" data-act="start" data-wait disabled"#,
                &esc(t.s("connect-offer-existing", "I already have an account")),
            ),
        ]
        .concat();
        ("ask", inner)
    };
    let views = [
        r#"<div class="sd-view" data-is="ask">"#,
        &inner,
        r#"</div><div class="sd-view" data-is="failed"><p class="sd-words" role="alert" data-said></p>"#,
        &link(Variant::Primary, next, t.s("connect-continue", "Continue"), " data-on"),
        "</div>",
    ]
    .concat();
    let data_attrs = [r#" data-view=""#, view, r#"""#, &data_attrs].concat();
    page(stage("connect", &data_attrs, &title, "", &views), head)
}
