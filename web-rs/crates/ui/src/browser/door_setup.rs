//! Turning on two-step verification right after a sign-up (`components/settings/TwoFactorSetup.tsx`): the password is in
//! hand, so the code to scan comes at once; then a code from the app, then the backup codes, shown once. Nothing is on
//! until a code is right, and every step has "Not now".

use std::rc::Rc;

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::document;
use super::dom::{self, find};
use super::door::{Login, complain, post, value, working};
use crate::calc::door as rules;
use crate::calc::html::esc;
use crate::calc::qr;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

fn button(variant: Variant, extra: &str, label: &str) -> String {
    [
        r#"<button data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size="default" class=""#,
        variant.class(Size::Default),
        r#" sd-btn" "#,
        extra,
        ">",
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn skip() -> String {
    button(Variant::Default, r#"type="button" data-act="done""#, use_t("pages").s("two-factor-offer-skip", "Not now"))
}

/// The React `Input`'s classes.
const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text aria-invalid:border-site-danger";

fn place(login: &Login) -> Option<Element> {
    find(&login.stage, "[data-setup]")
}

fn error() -> &'static str {
    r#"<p class="sd-error" role="alert" id="sd-setup-error" data-error hidden></p>"#
}

/// Forms made here are listened to by the stage, which only names them.
fn form(name: &str, inner: &str) -> String {
    [r#"<form method="post" novalidate class="sd-form" data-form=""#, name, r#"">"#, inner, "</form>"].concat()
}

pub fn begin(login: Rc<Login>, password: String) {
    let Some(place) = place(&login) else { return };
    let t = use_t("feed");
    place.set_inner_html(
        &["<p class=\"sd-words\" role=\"status\">", &esc(t.s("two-factor-starting", "Setting up…")), "</p>"].concat(),
    );
    listen_once(&login);
    start(login, password, true);
}

/// The password, asked for where the one in hand did not do.
fn ask_password(login: &Login, message: &str) {
    let Some(place) = place(login) else { return };
    let t = use_t("feed");
    let label = esc(t.s("password-change-current", "Current password"));
    let inner = [
        r#"<p class="sd-words">"#,
        &esc(t.s("two-factor-password-intro", "Enter your password to start.")),
        r#"</p><input type="text" name="username" autocomplete="username" hidden readonly><input data-slot="input" class=""#,
        INPUT,
        r#"" id="sd-setup-password" type="password" name="password" autocomplete="current-password" aria-label=""#,
        &label,
        r#"" placeholder=""#,
        &label,
        r#"" aria-describedby="sd-setup-error">"#,
        error(),
        &button(Variant::Primary, r#"type="submit""#, t.s("two-factor-continue", "Continue")),
        &skip(),
    ]
    .concat();
    place.set_inner_html(&form("password", &inner));
    complain(&login.stage, "sd-setup-error", message);
    if let Some(input) = find::<Element>(&place, "input[type=password]") {
        dom::focus(&input);
    }
}

fn start(login: Rc<Login>, password: String, known: bool) {
    spawn_local(async move {
        let said = post("/api/auth/two-factor/enable", json!({ "password": password, "issuer": "RMH Studios" })).await;
        let t = use_t("feed");
        let failed = t.s("two-factor-start-failed", "Could not start the setup.");
        match said {
            Ok(said) => match said["totpURI"].as_str() {
                Some(uri) => scan(&login, uri, &said["backupCodes"]),
                None => ask_password(&login, failed),
            },
            Err(refused) => {
                let message = if refused.code == "INVALID_PASSWORD" {
                    t.s("two-factor-password-wrong", "That password is not right.").to_owned()
                } else {
                    refused.message.unwrap_or_else(|| failed.to_owned())
                };
                // The known one did not do: ask for it.
                if known || find::<Element>(&login.stage, "#sd-setup-password").is_none() {
                    ask_password(&login, &message);
                } else {
                    complain(&login.stage, "sd-setup-error", &message);
                    working(find::<Element>(&login.stage, "[data-form=password] button[type=submit]").as_ref(), false);
                }
            }
        }
    });
}

/// The code as squares of its own, dark on white with a margin of four, whatever the theme.
fn picture(uri: &str) -> String {
    let Some(code) = qr::encode(uri) else { return String::new() };
    let side = (code.size + 8).to_string();
    let mut path = String::new();
    for row in 0..code.size {
        for col in 0..code.size {
            if code.dark(row, col) {
                path += &["M", &(col + 4).to_string(), " ", &(row + 4).to_string(), "h1v1h-1z"].concat();
            }
        }
    }
    [
        r#"<svg class="sd-qr" role="img" aria-label=""#,
        &esc(use_t("feed").s("two-factor-qr-label", "QR code for your authenticator app")),
        r#"" viewBox="0 0 "#,
        &side,
        " ",
        &side,
        r##"" shape-rendering="crispEdges"><rect width="100%" height="100%" fill="#fff"/><path fill="#000" d=""##,
        &path,
        r#""/></svg>"#,
    ]
    .concat()
}

fn scan(login: &Login, uri: &str, codes: &Value) {
    let Some(place) = place(login) else { return };
    let t = use_t("feed");
    let secret = rules::secret_of(uri);
    let code_label = esc(t.s("two-factor-code-placeholder", "6-digit code"));
    let inner = [
        r#"<p class="sd-words">"#,
        &esc(t.s(
            "two-factor-scan",
            "Scan this code with an authenticator app (1Password, Google Authenticator, Authy, or the one built into your password manager), then type the 6-digit code it shows.",
        )),
        "</p>",
        &picture(uri),
        r#"<div class="sd-secret"><p>"#,
        &esc(t.s("two-factor-key-label", "Or enter this key")),
        r#"</p><code dir="ltr">"#,
        &esc(&rules::grouped(secret)),
        "</code>",
        &button(
            Variant::Ghost,
            &[r#"type="button" data-copy=""#, &esc(secret), "\""].concat(),
            t.s("two-factor-key-copy", "Copy key"),
        ),
        r#"</div><input data-slot="input" class=""#,
        INPUT,
        r#" sd-code" id="sd-setup-code" name="otp" inputmode="numeric" autocomplete="one-time-code" pattern="[0-9]*" maxlength="7" aria-label=""#,
        &code_label,
        r#"" placeholder=""#,
        &code_label,
        r#"" aria-describedby="sd-setup-error">"#,
        error(),
        &button(Variant::Primary, r#"type="submit""#, t.s("two-factor-turn-on", "Turn on")),
        &skip(),
    ]
    .concat();
    place.set_inner_html(&form("scan", &inner));
    set_codes(&place, codes);
}

/// The backup codes wait on the page's element until a code from the app is right.
fn set_codes(place: &Element, codes: &Value) {
    let list: Vec<&str> = codes.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let _ = place.set_attribute("data-codes", &list.join("\n"));
}

fn confirm(login: Rc<Login>) {
    let t = use_t("feed");
    let typed: String = value(&login.stage, "#sd-setup-code").chars().filter(|c| !c.is_whitespace()).collect();
    if typed.len() != 6 || !typed.bytes().all(|b| b.is_ascii_digit()) {
        return complain(
            &login.stage,
            "sd-setup-error",
            t.s("two-factor-code-format", "Enter the 6-digit code from your app."),
        );
    }
    complain(&login.stage, "sd-setup-error", "");
    let button = find::<Element>(&login.stage, "[data-form=scan] button[type=submit]");
    working(button.as_ref(), true);
    spawn_local(async move {
        match post("/api/auth/two-factor/verify-totp", json!({ "code": typed })).await {
            Ok(_) => codes(&login),
            Err(refused) => {
                working(button.as_ref(), false);
                let text = if refused.lost {
                    t.s("two-factor-confirm-failed", "Could not check the code.")
                } else {
                    t.s(
                        "two-factor-code-wrong",
                        "That code is not right. Check the time on your phone and try the newest code.",
                    )
                };
                complain(&login.stage, "sd-setup-error", text);
            }
        }
    });
}

fn codes(login: &Login) {
    let Some(place) = place(login) else { return };
    let t = use_t("feed");
    let text = place.get_attribute("data-codes").unwrap_or_default();
    let items: String = text.lines().map(|code| ["<li>", &esc(code), "</li>"].concat()).collect();
    place.set_inner_html(
        &[
            r#"<p class="sd-words" role="status">"#,
            &esc(t.s(
                "two-factor-codes-intro",
                "Two-step verification is on. Save these backup codes somewhere safe: if you lose your phone, each one signs you in once. They are not shown again.",
            )),
            r#"</p><ul class="sd-codes" dir="ltr" aria-label=""#,
            &esc(t.s("two-factor-codes-label", "Backup codes")),
            r#"">"#,
            &items,
            r#"</ul><div class="sd-pair">"#,
            &button(Variant::Default, &[r#"type="button" data-copy=""#, &esc(&text), "\""].concat(), t.s("two-factor-codes-copy", "Copy")),
            &button(Variant::Default, r#"type="button" data-download"#, t.s("two-factor-codes-download", "Download")),
            "</div>",
            &button(Variant::Primary, r#"type="button" data-act="done""#, t.s("two-factor-codes-done", "Done")),
        ]
        .concat(),
    );
}

/// The setup's own forms and buttons, listened for once.
fn listen_once(login: &Rc<Login>) {
    let Some(place) = place(login) else { return };
    if place.has_attribute("data-heard") {
        return;
    }
    let _ = place.set_attribute("data-heard", "");
    let sent = login.clone();
    super::listen(&place, "submit", false, move |event| {
        event.prevent_default();
        match super::door::closest(&event, "[data-form]")
            .map(|f| f.get_attribute("data-form"))
            .unwrap_or_default()
            .as_deref()
        {
            Some("password") => {
                let typed = value(&sent.stage, "#sd-setup-password");
                if typed.is_empty() {
                    let t = use_t("feed");
                    return complain(
                        &sent.stage,
                        "sd-setup-error",
                        t.s("two-factor-password-missing", "Enter your password."),
                    );
                }
                working(find::<Element>(&sent.stage, "[data-form=password] button[type=submit]").as_ref(), true);
                start(sent.clone(), typed, false);
            }
            Some("scan") => confirm(sent.clone()),
            _ => {}
        }
    });
    super::listen(&place, "click", false, move |event| {
        if let Some(copy) = super::door::closest(&event, "[data-copy]") {
            let text = copy.get_attribute("data-copy").unwrap_or_default();
            let promise = leptos::prelude::window().navigator().clipboard().write_text(&text);
            spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
                    crate::islands::toast::success(use_t("c-ui").s("copied", "Copied"));
                }
            });
        }
        if super::door::closest(&event, "[data-download]").is_some() {
            let text = event.target().and_then(|at| {
                at.dyn_into::<Element>().ok()?.closest("[data-setup]").ok()??.get_attribute("data-codes")
            });
            download(&text.unwrap_or_default());
        }
    });
}

fn download(codes: &str) -> Option<()> {
    let file = ["RMH Studios backup codes\n\n", codes, "\n"].concat();
    let kind = web_sys::BlobPropertyBag::new();
    kind.set_type("text/plain");
    let parts = js_sys::Array::of1(&file.into());
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &kind).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let link: HtmlElement = document().create_element("a").ok()?.unchecked_into();
    let _ = link.set_attribute("href", &url);
    let _ = link.set_attribute("download", "rmh-studios-backup-codes.txt");
    link.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Some(())
}
