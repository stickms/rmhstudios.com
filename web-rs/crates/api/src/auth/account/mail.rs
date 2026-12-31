//! The words of the mails about an account (`lib/auth.ts`, `password-reset.server.ts`,
//! `existing-account-notice.server.ts`), to the letter.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use super::super::effects::{Email, is_placeholder, send_email};
use crate::App;
use crate::js::At;

async fn send(app: &App, to: &str, subject: &str, html: &str, text: &str) {
    send_email(app, Email { to, subject, html, text }).await;
}

/// `value.replace(/[&<>"']/g, …)`.
fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' | '<' | '>' | '"' | '\'' => out.push_str(&format!("&#{};", u32::from(c))),
            _ => out.push(c),
        }
    }
    out
}

/// `emailShell`.
fn shell(heading: &str, body: &str, label: &str, url: &str) -> String {
    format!(
        r#"<div style="font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#111">
  <h1 style="font-size:20px;margin:0 0 12px">{heading}</h1>
  <p style="font-size:14px;line-height:1.5;margin:0 0 20px">{body}</p>
  <a href="{url}" style="display:inline-block;background:#111;color:#fff;text-decoration:none;padding:10px 18px;border-radius:8px;font-size:14px">{label}</a>
  <p style="font-size:12px;color:#666;margin:20px 0 0;word-break:break-all">Or paste this link into your browser: {url}</p>
</div>"#
    )
}

/// `codeEmail`. The code leads the subject and stands on its own line, so that mail programs offer it.
pub async fn code(app: &App, to: &str, code: &str) {
    let html = format!(
        r#"<div style="font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#111">
  <h1 style="font-size:20px;margin:0 0 12px">Verify your email</h1>
  <p style="font-size:14px;line-height:1.5;margin:0 0 16px">Enter this code to confirm your address and finish setting up your RMH Studios account. It expires in 10 minutes.</p>
  <p style="font-size:28px;font-weight:600;letter-spacing:0.2em;margin:0 0 16px;font-family:ui-monospace,Menlo,monospace">{code}</p>
  <p style="font-size:12px;color:#666;margin:0">If you did not ask for this, you can ignore this email.</p>
</div>"#
    );
    let text = format!(
        "Your RMH Studios verification code is {code}\n\nIt expires in 10 minutes. If you did not ask for this, you can ignore this email."
    );
    send(app, to, &format!("{code} is your RMH Studios verification code"), &html, &text).await;
}

pub async fn reset_link(app: &App, to: &str, url: &str) {
    let safe = escape(url);
    let html = format!(
        r#"<div style="font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#111">
  <h1 style="font-size:20px;margin:0 0 12px">Reset your password</h1>
  <p style="font-size:14px;line-height:1.5;margin:0 0 20px">We received a request to reset the password for your RMH Studios account. This link works once and expires in one hour. Any earlier reset link no longer works.</p>
  <a href="{safe}" style="display:inline-block;background:#111;color:#fff;text-decoration:none;padding:10px 18px;border-radius:8px;font-size:14px">Reset password</a>
  <p style="font-size:12px;color:#666;margin:20px 0 0;word-break:break-all">Or paste this link into your browser: {safe}</p>
  <p style="font-size:12px;color:#666;margin:12px 0 0">If you did not ask for this, ignore this email. Your password stays the same, and nobody can change it without this link.</p>
</div>"#
    );
    let text = format!(
        "Reset your RMH Studios password: {url}\n\nThis link works once and expires in one hour. If you did not ask for this, ignore this email. Your password stays the same."
    );
    send(app, to, "Reset your RMH Studios password", &html, &text).await;
}

pub async fn password_was_reset(app: &App, to: &str) {
    let url = format!("{}/settings/security", app.auth.site);
    let html = shell(
        "Your password was changed",
        "The password for your RMH Studios account was just reset, and every device was signed out. Coin transfers and redemptions are paused for 72 hours as a precaution. If this was not you, reset it again now, remove any passkey you do not recognise and review your security settings.",
        "Review security settings",
        &url,
    );
    let text = "The password for your RMH Studios account was just reset. If this was not you, reset it again now, remove any passkey you do not recognise and review your security settings.";
    send(app, to, "Your RMH Studios password was changed", &html, text).await;
}

/// To the address an account has: whether it may move to `new_email`.
pub async fn approve_change(app: &App, to: &str, new_email: &str, url: &str) {
    let body = format!(
        "Someone asked to change the email on your RMH Studios account to {}. If it was you, approve it and we will send a link to the new address. If not, ignore this email and review your security settings.",
        escape(new_email)
    );
    let html = shell("Approve your new email", &body, "Approve change", url);
    let text = format!("Approve changing your RMH Studios email to {new_email}: {url}");
    send(app, to, "Approve the new email for your RMH Studios account", &html, &text).await;
}

/// To the new address.
pub async fn confirm_change(app: &App, to: &str, url: &str) {
    let html = shell(
        "Confirm your new email",
        "Confirm this address to finish changing the email on your RMH Studios account.",
        "Confirm email",
        url,
    );
    let text = format!("Confirm your new RMH Studios email: {url}");
    send(app, to, "Confirm your new RMH Studios email", &html, &text).await;
}

/// `SITE_URL`.
const SITE_URL: &str = "https://rmhstudios.com";

/// At most one notice of an account in an hour, by this process.
static NOTIFIED: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Mutex::default);

fn notified(user_id: &str) -> bool {
    let now = At::now().0;
    let mut kept = NOTIFIED.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.get(user_id).is_some_and(|until| now < *until) {
        return true;
    }
    if kept.len() >= 5_000 {
        kept.retain(|_, until| now < *until);
        if kept.len() >= 5_000 {
            kept.clear();
        }
    }
    kept.insert(user_id.to_owned(), now + 3_600_000);
    false
}

/// `describeSignInMethods`.
fn methods(ids: &[String]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for id in ids {
        let name = match id.as_str() {
            "credential" => "your email and password",
            "discord" => "Discord",
            "github" => "GitHub",
            "steam" => "Steam",
            "twitch" => "Twitch",
            "microsoft" => "Microsoft",
            "gitlab" => "GitLab",
            "twitter" => "X",
            other => other,
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}

/// `sendExistingAccountNotice`: somebody signed up with the address of an account. It never fails.
pub async fn existing_account(app: &App, user_id: &str, email: &str) {
    if is_placeholder(email) || notified(user_id) {
        return;
    }
    let sql = r#"select "providerId" from account where "userId" = $1"#;
    let ids = async {
        let rows = app.db.all("auth.account.providers", sql, &[&user_id.to_owned()]).await?;
        rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, crate::fail::Fail>>()
    };
    let ids = match ids.await {
        Ok(ids) => ids,
        Err(fail) => {
            eprintln!("[auth] existing-account notice failed: {fail:?}");
            return;
        }
    };
    let methods = methods(&ids);
    let url = format!("{SITE_URL}/login");
    let subject = "You already have an RMH Studios account";
    let line = if methods.is_empty() {
        "Someone just tried to create a new RMH Studios account with this email address, but you already have one."
            .to_owned()
    } else {
        format!(
            "Someone just tried to create a new RMH Studios account with this email address, but you already have one. You sign in with {methods}."
        )
    };
    let not_you = "If this was not you, you can ignore this email. Nothing about your account has changed.";
    let html = [
        r#"<div style="font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;max-width:480px;margin:0 auto;padding:24px;color:#111">"#.to_owned(),
        format!(r#"<h1 style="font-size:20px;margin:0 0 12px">{}</h1>"#, escape(subject)),
        format!(r#"<p style="font-size:14px;line-height:1.5;margin:0 0 20px">{}</p>"#, escape(&line)),
        format!(
            r#"<a href="{}" style="display:inline-block;background:#111;color:#fff;text-decoration:none;padding:10px 18px;border-radius:8px;font-size:14px">Sign in</a>"#,
            escape(&url)
        ),
        format!(r#"<p style="font-size:12px;color:#666;margin:20px 0 0">{}</p>"#, escape(not_you)),
        "</div>".to_owned(),
    ]
    .concat();
    let text = format!("{subject}\n\n{line}\n\nSign in: {url}\n\n{not_you}");
    send(app, email, subject, &html, &text).await;
}
