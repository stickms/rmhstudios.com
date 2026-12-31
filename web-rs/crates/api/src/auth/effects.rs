//! What sign-in sends out: mail and notices. **The one place** that knows how: `lib/email/send.server.ts`,
//! `lib/email/deliveries.server.ts`, `lib/auth/security-notice.server.ts` and the alert of
//! `lib/auth/session-alert.server.ts`. None of them fails what it tells of.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;

use crate::App;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::notify::{self, Notice, Preview, Type};

pub struct Email<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub text: &'a str,
}

const DEFAULT_FROM: &str = "RMH Studios <noreply@rmhstudios.com>";
/// `SITE_URL` of `lib/seo.ts`: where the links of a mail lead.
const SITE_URL: &str = "https://rmhstudios.com";

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// What Resend is sent.
#[derive(Serialize)]
struct Message<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    html: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    text: &'a str,
}

/// `sendEmail`. An address that a provider without e-mail stands in gets none. Without `RESEND_API_KEY` the mail is
/// only logged, and counts as sent.
pub async fn send_email(_app: &App, email: Email<'_>) -> bool {
    if is_placeholder(email.to) {
        return false;
    }
    let Some(key) = set("RESEND_API_KEY") else {
        let subject = js::stringify(email.subject).unwrap_or_default();
        eprintln!("[email] (dev, not sent) to={} subject={}", email.to, String::from_utf8_lossy(&subject));
        return true;
    };
    match tokio::time::timeout(Duration::from_secs(10), deliver(&key, &email)).await {
        Ok(Ok(accepted)) => accepted,
        Ok(Err(error)) => {
            eprintln!("[email] send failed: {error:?}");
            false
        }
        Err(_) => {
            eprintln!("[email] send failed: request timed out");
            false
        }
    }
}

/// One request to Resend. True when it took the message.
async fn deliver(key: &str, email: &Email<'_>) -> Result<bool, Fail> {
    let from = set("EMAIL_FROM").or_else(|| set("RESEND_FROM_EMAIL"));
    let message = Message {
        from: from.as_deref().unwrap_or(DEFAULT_FROM),
        to: [email.to],
        subject: email.subject,
        html: email.html,
        text: email.text,
    };
    let request = http::Request::post("https://api.resend.com/emails")
        .header("authorization", format!("Bearer {key}"))
        .header("content-type", "application/json")
        // Resend refuses a request that names no client.
        .header("user-agent", "rmh-web")
        .body(Full::new(Bytes::from(js::stringify(&message)?)))
        .map_err(Fail::broke)?;
    let response = crate::outbound::send(request, Duration::from_secs(10)).await?;
    let status = response.status();
    if status.is_success() {
        return Ok(true);
    }
    // Resend says why in the body; without it a refused mail is only a status.
    let body = Limited::new(response.into_body(), 16 * 1024).collect().await.ok();
    let body = body.and_then(|body| Json::parse(&body.to_bytes()));
    let said = |name: &str| body.as_ref().and_then(|body| body.get(name)).and_then(Json::as_str);
    let reason = [said("name"), said("message")].into_iter().flatten().collect::<Vec<_>>().join(": ");
    eprintln!("[email] Resend HTTP {} for {} ({})", status.as_u16(), email.to, js::head(&reason, 300));
    Ok(false)
}

/// `isPlaceholderEmail`.
pub fn is_placeholder(email: &str) -> bool {
    crate::js::trim(email).to_lowercase().ends_with(".placeholder.invalid")
}

/* ── Security mail ──────────────────────────────────────────────────────── */

/// `SECURITY_MAX_PER_HOUR`.
const SECURITY_MAX_PER_HOUR: i32 = 5;

/// The address to warn: none without one, or when the member turned "Account security" mail off (`canEmail`). A
/// preference that cannot be read is its default, on.
async fn security_address(app: &App, user_id: &str) -> Result<Option<String>, Fail> {
    let member = user_id.to_owned();
    let sql = r#"select email from "user" where id = $1"#;
    let Some(row) = app.db.one("auth.mail.address", sql, &[&member]).await? else { return Ok(None) };
    let email: Option<String> = row.try_get(0)?;
    let Some(email) = email.filter(|email| !email.is_empty()) else { return Ok(None) };
    let sql = r#"select "emailSecurity" from notification_preference where "userId" = $1"#;
    let allowed = match app.db.one("auth.mail.preference", sql, &[&member]).await {
        Ok(Some(row)) => row.try_get::<_, bool>(0).unwrap_or(true),
        Ok(None) => true,
        Err(fail) => {
            eprintln!("[email] preference read failed: {fail:?}");
            true
        }
    };
    Ok(allowed.then_some(email))
}

/// `sendOnce` of the `security` kind: at most once per `dedupe`, and at most five in an hour. The row is claimed
/// before the mail goes, and given back if the provider refuses it.
async fn send_once(app: &App, user_id: &str, dedupe: &str, email: Email<'_>) -> Result<(), Fail> {
    let (member, dedupe) = (user_id.to_owned(), dedupe.to_owned());
    let since = At::now().plus(-3_600_000);
    let sql = r#"select count(*)::int4 from email_delivery
        where "userId" = $1 and kind = 'security' and "createdAt" > $2"#;
    let row = app.db.one("auth.mail.recent", sql, &[&member, &since]).await?;
    if row.ok_or_else(|| Fail::broke("no count"))?.try_get::<_, i32>(0)? >= SECURITY_MAX_PER_HOUR {
        return Ok(());
    }
    let sql = r#"insert into email_delivery ("userId", kind, "dedupeKey") values ($1, 'security', $2)
        on conflict ("userId", "dedupeKey") do nothing returning 1"#;
    if app.db.one("auth.mail.claim", sql, &[&member, &dedupe]).await?.is_none() {
        return Ok(());
    }
    if !send_email(app, email).await {
        let sql = r#"delete from email_delivery where "userId" = $1 and "dedupeKey" = $2 returning 1"#;
        app.db.all("auth.mail.release", sql, &[&member, &dedupe]).await?;
    }
    Ok(())
}

/// The notice in the app of a change to an account's safety: `dispatch` at `critical` urgency.
async fn warn(app: &Arc<App>, user_id: &str, entity: &str, preview: &str, link: &str) {
    let notice = Notice {
        entity: Some(("security", entity)),
        preview: Preview::Text(preview),
        link: Some(link),
        ..Notice::new(user_id, Type::System)
    };
    notify::dispatch(app, &notice, true).await;
}

const WRAPPER: &str = r#"<div style="font-family:system-ui,-apple-system,Segoe UI,sans-serif;max-width:520px;margin:0 auto;padding:24px;color:#111">"#;

fn escape_html(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/* ── A change to how an account signs in ────────────────────────────────── */

/// A change to how an account is protected (`lib/auth/security-notice.server.ts`, `SignInChange`).
#[derive(Debug)]
pub enum Change {
    Connected(String),
    Removed(String),
    Merged(Vec<String>),
    PasskeyAdded,
    PasskeyRemoved,
    PasswordChanged,
    TwoFactorEnabled,
    TwoFactorDisabled,
    BackupCodesRegenerated,
}

/// `providerName`.
fn provider_name(id: &str) -> &str {
    match id {
        "credential" => "Email and password",
        "discord" => "Discord",
        "github" => "GitHub",
        "steam" => "Steam",
        "twitch" => "Twitch",
        "microsoft" => "Microsoft",
        "gitlab" => "GitLab",
        "twitter" => "X",
        other => other,
    }
}

impl Change {
    fn kind(&self) -> &'static str {
        match self {
            Change::Connected(_) => "connected",
            Change::Removed(_) => "removed",
            Change::Merged(_) => "merged",
            Change::PasskeyAdded => "passkey_added",
            Change::PasskeyRemoved => "passkey_removed",
            Change::PasswordChanged => "password_changed",
            Change::TwoFactorEnabled => "two_factor_enabled",
            Change::TwoFactorDisabled => "two_factor_disabled",
            Change::BackupCodesRegenerated => "backup_codes_regenerated",
        }
    }

    /// The part of the dedupe key that says what was changed.
    fn what(&self) -> String {
        match self {
            Change::Merged(ids) => ids.join(","),
            Change::Connected(id) | Change::Removed(id) => id.clone(),
            _ => "account".to_owned(),
        }
    }

    /// The subject of the mail and the line that says what happened (`describe`).
    fn describe(&self) -> (String, String) {
        let fixed = |subject: &str, line: &str| (subject.to_owned(), line.to_owned());
        match self {
            Change::Connected(id) => {
                let name = provider_name(id);
                (
                    format!("{name} was connected to your RMH Studios account"),
                    format!("{name} can now be used to sign in to your account."),
                )
            }
            Change::Removed(id) => {
                let name = provider_name(id);
                (
                    format!("{name} was removed from your RMH Studios account"),
                    format!("{name} can no longer be used to sign in to your account."),
                )
            }
            Change::Merged(ids) => {
                let names = ids.iter().map(|id| provider_name(id)).collect::<Vec<_>>().join(", ");
                (
                    "A sign-in was moved to your RMH Studios account".to_owned(),
                    format!(
                        "{names} from another, empty account can now be used to sign in to this account. The empty account was closed."
                    ),
                )
            }
            Change::PasskeyAdded => fixed(
                "A passkey was added to your RMH Studios account",
                "A new passkey can now be used to sign in to your account without your password or a code.",
            ),
            Change::PasskeyRemoved => fixed(
                "A passkey was removed from your RMH Studios account",
                "One of your passkeys can no longer be used to sign in to your account.",
            ),
            Change::PasswordChanged => fixed(
                "Your RMH Studios password was changed",
                "The password for your account was changed from your security settings.",
            ),
            Change::TwoFactorEnabled => fixed(
                "Two-step verification is on for your RMH Studios account",
                "Signing in with your email and password now also asks for a code from your authenticator app.",
            ),
            Change::TwoFactorDisabled => fixed(
                "Two-step verification was turned off on your RMH Studios account",
                "Signing in with your email and password no longer asks for a code.",
            ),
            Change::BackupCodesRegenerated => fixed(
                "New backup codes for your RMH Studios account",
                "New two-step verification backup codes were made. The old ones no longer work.",
            ),
        }
    }

    /// The HTML and the plain text of the mail.
    fn mail(&self) -> (String, String) {
        const NOT_IT: &str = "If this was not you, review your sign-in methods and sessions now.";
        let (subject, line) = self.describe();
        let link = format!("{SITE_URL}/settings/security");
        // This module of Node's escapes the apostrophe too.
        let escape = |value: &str| escape_html(value).replace('\'', "&#39;");
        let html = [
            WRAPPER.to_owned(),
            format!(r#"<h1 style="font-size:20px;margin:0 0 12px">{}</h1>"#, escape(&subject)),
            format!(r#"<p style="margin:0 0 16px;line-height:1.5">{}</p>"#, escape(&line)),
            format!(r#"<p style="margin:0 0 20px;line-height:1.5">{}</p>"#, escape(NOT_IT)),
            format!(
                r#"<p style="margin:0"><a href="{}" style="display:inline-block;background:#111;color:#fff;text-decoration:none;padding:12px 18px;border-radius:8px">Review security settings</a></p>"#,
                escape(&link)
            ),
            "</div>".to_owned(),
        ]
        .concat();
        (html, format!("{subject}\n\n{line}\n\n{NOT_IT}\n{link}"))
    }
}

/// `notifySignInChange`: in the app at once and by mail.
pub async fn sign_in_changed(app: &Arc<App>, user_id: &str, change: Change) {
    let (subject, line) = change.describe();
    let kind = change.kind();
    warn(app, user_id, &format!("sign-in-methods:{kind}"), &line, "/settings/security").await;
    let mail = async {
        let Some(to) = security_address(app, user_id).await? else { return Ok(()) };
        let (html, text) = change.mail();
        // The same change twice within ten minutes (a retried request) is one mail.
        let dedupe = format!("security:sign-in-change:{kind}:{}:{}", change.what(), At::now().0 / 600_000);
        send_once(app, user_id, &dedupe, Email { to: &to, subject: &subject, html: &html, text: &text }).await
    };
    let done: Result<(), Fail> = mail.await;
    if let Err(fail) = done {
        eprintln!("[auth] sign-in change notice failed: {fail:?}");
    }
}

/* ── A sign-in from a new device ────────────────────────────────────────── */

/// `LOCALES` of `lib/i18n/config.ts`, English first.
const LOCALES: [&str; 9] = ["en", "zh", "ar", "hi", "es", "fr", "pt", "ru", "ja"];

/// `requestLocale`: the reader's own choice (`rmh-lang`), or what the browser accepts.
pub fn locale_of(cookie: Option<&str>, accept: Option<&str>) -> &'static str {
    let known = |code: &str| LOCALES.into_iter().find(|locale| *locale == code);
    let chosen = cookie.and_then(|cookie| {
        cookie.split(';').find_map(|part| {
            let part = js::trim(part);
            let (name, value) = part.split_once('=').unwrap_or((part, ""));
            (name == "rmh-lang").then_some(value)
        })
    });
    if let Some(chosen) = chosen {
        // Node's `decodeURIComponent` throws on a cookie it cannot read, and the whole answer is English then.
        let Some(chosen) = js::decode_component(chosen) else { return "en" };
        if let Some(locale) = known(&chosen) {
            return locale;
        }
    }
    let tags = accept.unwrap_or_default().split(',');
    tags.filter_map(|tag| {
        let tag = js::trim(tag.split(';').next().unwrap_or_default()).to_lowercase();
        known(tag.split('-').next().unwrap_or_default())
    })
    .next()
    .unwrap_or("en")
}

type Words = HashMap<String, String>;

#[derive(Default, Deserialize)]
struct Namespaces {
    #[serde(default, rename = "settings-notifications")]
    words: Words,
}

#[derive(Deserialize)]
struct Catalogs {
    #[serde(default)]
    catalogs: HashMap<String, Namespaces>,
}

/// The alert's namespace in every language but English, from the file the Vite build left (`WEB_RS_BUILD`), which has
/// what Node's build has. Read when the first such alert is sent, and only this namespace is kept.
async fn words(locale: &str) -> Option<&'static Words> {
    static ALL: OnceCell<HashMap<String, Namespaces>> = OnceCell::const_new();
    if locale == "en" {
        return None;
    }
    let all = ALL
        .get_or_init(|| async {
            let file = set("WEB_RS_BUILD").unwrap_or_else(|| ".output/server/web-rs.json".to_owned());
            let read = tokio::task::spawn_blocking(move || {
                let bytes = std::fs::read(file).ok()?;
                serde_json::from_slice::<Catalogs>(&bytes).ok()
            });
            let read = read.await.ok().flatten();
            if read.is_none() {
                eprintln!("[session-alert] no catalogs: the alert is written in English");
            }
            read.map(|read| read.catalogs).unwrap_or_default()
        })
        .await;
    all.get(locale).map(|namespaces| &namespaces.words)
}

/// The alert's words (`alertStrings`).
struct Alert {
    subject: String,
    heading: String,
    intro: String,
    device_label: String,
    location_label: String,
    location_unknown: String,
    cta: String,
    reassure: String,
    preview: String,
}

impl Alert {
    fn new(words: Option<&Words>, device: &str) -> Alert {
        let say = |key: &str, english: &str| {
            let said = words.and_then(|words| words.get(&format!("device-alert-{key}")));
            said.map_or_else(|| english.to_owned(), Clone::clone)
        };
        Alert {
            subject: say("subject", "New sign-in to your RMH Studios account"),
            heading: say("heading", "New sign-in detected"),
            intro: say("intro", "Your account was just signed into from a device we have not seen before."),
            device_label: say("device", "Device"),
            location_label: say("location", "Location"),
            location_unknown: say("location-unknown", "Not available"),
            cta: say("cta", "Review and sign out this device"),
            reassure: say("reassure", "If this was you, no action is needed."),
            preview: say("preview", "New sign-in from {{device}}").replace("{{device}}", device),
        }
    }

    /// The HTML and the plain text of the mail (`alertHtml`, `alertText`).
    fn mail(&self, device: &str, link: &str) -> (String, String) {
        let row = |label: &str| format!(r#"<tr><td style="padding:6px 0;color:#555">{}</td>"#, escape_html(label));
        let html = [
            WRAPPER.to_owned(),
            format!(r#"<h1 style="font-size:20px;margin:0 0 12px">{}</h1>"#, escape_html(&self.heading)),
            format!(r#"<p style="margin:0 0 16px;line-height:1.5">{}</p>"#, escape_html(&self.intro)),
            r#"<table style="width:100%;border-collapse:collapse;margin:0 0 20px">"#.to_owned(),
            row(&self.device_label),
            format!(r#"<td style="padding:6px 0;text-align:right"><strong>{}</strong></td></tr>"#, escape_html(device)),
            row(&self.location_label),
            format!(r#"<td style="padding:6px 0;text-align:right">{}</td></tr>"#, escape_html(&self.location_unknown)),
            "</table>".to_owned(),
            format!(
                r#"<p style="margin:0 0 20px"><a href="{}" style="display:inline-block;background:#111;color:#fff;text-decoration:none;padding:12px 18px;border-radius:10px">{}</a></p>"#,
                escape_html(link),
                escape_html(&self.cta)
            ),
            format!(r#"<p style="margin:0;color:#666;font-size:13px">{}</p>"#, escape_html(&self.reassure)),
            "</div>".to_owned(),
        ]
        .concat();
        let text = format!(
            "{}\n\n{}\n\n{}: {device}\n{}: {}\n\n{}: {link}\n\n{}",
            self.heading,
            self.intro,
            self.device_label,
            self.location_label,
            self.location_unknown,
            self.cta,
            self.reassure
        );
        (html, text)
    }
}

/// The warning of a sign-in from a device the account has not used (`lib/auth/session-alert.server.ts`), in the
/// language of whoever signed in (`locale_of`).
pub async fn new_device(app: &Arc<App>, user_id: &str, session_id: &str, device: &str, locale: &str) {
    let alert = Alert::new(words(locale).await, device);
    let link = format!("{SITE_URL}/settings/security?revoke={}", js::encode_component(session_id));
    warn(app, user_id, session_id, &alert.preview, &link).await;
    let mail = async {
        let Some(to) = security_address(app, user_id).await? else { return Ok(()) };
        let (html, text) = alert.mail(device, &link);
        let email = Email { to: &to, subject: &alert.subject, html: &html, text: &text };
        send_once(app, user_id, &format!("security:new-device:{session_id}"), email).await
    };
    let done: Result<(), Fail> = mail.await;
    if let Err(fail) = done {
        eprintln!("[session-alert] failed: {fail:?}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_a_reader_is_node_s() {
        assert_eq!(locale_of(Some("a=1; rmh-lang=fr"), Some("es")), "fr");
        assert_eq!(locale_of(Some("rmh-lang=xx"), Some("de-DE, pt-BR;q=0.8, es")), "pt");
        assert_eq!(locale_of(Some("rmh-lang=%"), Some("es")), "en");
        assert_eq!(locale_of(None, None), "en");
    }

    #[test]
    fn a_name_from_a_browser_is_escaped_in_the_mail() {
        let (html, _) = Alert::new(None, "<b>").mail("<b>", "https://rmhstudios.com/x?a=1&b=2");
        assert!(html.contains("<strong>&lt;b&gt;</strong>") && html.contains("?a=1&amp;b=2"));
    }
}
