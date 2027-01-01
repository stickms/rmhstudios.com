//! A forgotten password (`lib/auth/password-reset.server.ts`, `api/routes/password.mjs`), and a password checked or
//! changed by who is signed in (`update-user.mjs`). A link made here works in Node and one of Node's here: the same
//! row, kept under a hash of the token.

use std::time::Duration;

use serde::Serialize;
use url::Url;
use url::form_urlencoded;

use super::super::passwords::{
    MOST_PASSWORD, clear_failures, credential, is_email, password_length, user_by_email, user_by_id,
};
use super::super::session::{self, UserRow, random_id};
use super::super::verification::{self, RESET_PREFIX};
use super::super::wire::{Checks, Cx, Stop, ok, refused};
use super::super::{Route, effects, hooks, origin, route, secrets};
use super::{done, mail, query, sent_to};
use crate::App;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::session::User;

pub fn routes() -> Vec<Route> {
    vec![
        route!(POST, "/request-password-reset", request_reset).ready(),
        route!(GET, "/reset-password/:token", reset_link).ready(),
        route!(POST, "/reset-password", reset).ready(),
        route!(POST, "/change-password", change).ready(),
        route!(POST, "/verify-password", verify).ready(),
    ]
}

/// `RESET_EMAILS_PER_HOUR`, in the key Node counts in.
const RESET_MAILS: Limit = Limit {
    most: 5.0,
    window: Duration::from_secs(60 * 60),
    name: "pw-reset",
    by_member: true,
    message: "",
    exact: true,
};

fn invalid_token() -> Stop {
    refused(400, "INVALID_TOKEN", "Invalid token")
}

fn wrong_current() -> Stop {
    refused(400, "INVALID_PASSWORD", "Invalid password")
}

/// `revokeResetLinks`: every link of the account, but the one stored as `keep`. It never fails the request.
async fn revoke_links(app: &App, user_id: &str, keep: &str) {
    let sql = r#"delete from verification where value = $1 and starts_with(identifier, $2) and identifier <> $3"#;
    let done =
        app.db.all("auth.reset.revoke", sql, &[&user_id.to_owned(), &RESET_PREFIX.to_owned(), &keep.to_owned()]).await;
    if let Err(fail) = done {
        eprintln!("[auth] could not revoke reset links: {fail:?}");
    }
}

/// `onResetRequested`: what follows the answer, which says nothing of whether there is an account.
async fn send_link(app: &App, user: User, token: String, url: String, from: hooks::From) -> Result<(), Stop> {
    let (stored, _) = verification::stored(&format!("{RESET_PREFIX}{token}"));
    let email = user.email.clone().unwrap_or_default();
    // An account with no password whose address was never confirmed gets none: a reset would give it to the inbox.
    let may = !effects::is_placeholder(&email)
        && (user.email_verified == Some(true) || any_credential(app, &user.id).await?);
    if !may || app.limiter.check(&RESET_MAILS, &user.id).await.is_some() {
        app.db.all("auth.verification.delete", "delete from verification where identifier = $1", &[&stored]).await?;
        return Ok(());
    }
    revoke_links(app, &user.id, &stored).await;
    let event = hooks::Event {
        user_id: user.id.clone(),
        kind: "password_reset_requested",
        from: Some(from),
        session_id: None,
        detail: None,
    };
    hooks::record(app, event).await;
    mail::reset_link(app, &email, &url).await;
    Ok(())
}

/// Whether the account has a password account at all, under whatever id.
pub(super) async fn any_credential(app: &App, user_id: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from account where "userId" = $1 and "providerId" = 'credential' limit 1"#;
    Ok(app.db.one("auth.account.hasPassword", sql, &[&user_id.to_owned()]).await?.is_some())
}

async fn request_reset(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let email = checks.string(request, "email").to_owned();
    if request.text("email").is_some() && !is_email(&email) {
        checks.issue("email", "Invalid email address");
    }
    let redirect_to = checks.optional_string(request, "redirectTo").map(str::to_owned);
    checks.done()?;
    origin::require_may_go(&cx.app.auth, redirect_to.as_deref().unwrap_or_default(), "redirectURL")?;

    #[derive(Serialize)]
    struct Out {
        status: bool,
        message: &'static str,
    }
    let answer =
        Out { status: true, message: "If this email exists in our system, check your email for the reset link" };
    let Some(user) = user_by_email(cx, &email).await? else {
        // As much work as an account's, so that the time says nothing.
        verification::find(&cx.app, "dummy-verification-token").await?;
        return ok(&answer);
    };
    let token = random_id(24);
    let identifier = format!("{RESET_PREFIX}{token}");
    verification::create(&cx.app, &identifier, &user.id, At::now().plus(3_600_000)).await?;
    let callback = js::encode_component(redirect_to.as_deref().unwrap_or_default());
    let url = format!("{}/reset-password/{token}?callbackURL={callback}", cx.app.auth.base());
    let (app, from) = (cx.app.clone(), cx.sender());
    hooks::beside(async move {
        if let Err(fail) = send_link(&app, user, token, url, from).await {
            eprintln!("[auth] password reset request failed: {fail:?}");
        }
    });
    ok(&answer)
}

/// `url.searchParams.set` on `new URL(callback, baseURL)`.
fn with_param(base: &str, callback: &str, name: &str, value: &str) -> Option<String> {
    let mut url = Url::parse(base).ok()?.join(callback).ok()?;
    let mut pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
    match pairs.iter().position(|(known, _)| known == name) {
        Some(first) => {
            pairs[first].1 = value.to_owned();
            let mut at = 0;
            pairs.retain(|(known, _)| {
                at += 1;
                known != name || at == first + 1
            });
        }
        None => pairs.push((name.to_owned(), value.to_owned())),
    }
    let query = form_urlencoded::Serializer::new(String::new()).extend_pairs(&pairs).finish();
    url.set_query(Some(&query));
    Some(url.into())
}

/// The link of the mail: to the page that asks for the new password, with the token if it still works.
async fn reset_link(cx: &mut Cx) -> Result<Reply, Stop> {
    let [callback] = query(&cx.request, [("callbackURL", true)])?;
    let callback = callback.unwrap_or_default();
    origin::require_may_go(&cx.app.auth, &callback, "callbackURL")?;
    let token = cx.request.param("token").to_owned();
    let base = cx.app.auth.base();
    let unreadable = || Stop::Broke(Fail::broke("a callbackURL that is no address"));
    let works = !callback.is_empty()
        && verification::find(&cx.app, &format!("{RESET_PREFIX}{token}"))
            .await?
            .is_some_and(|row| row.expires_at >= At::now());
    let to = if works {
        with_param(&base, &callback, "token", &token)
    } else if callback.is_empty() {
        with_param(&base, &format!("{base}/error"), "error", "INVALID_TOKEN")
    } else {
        with_param(&base, &callback, "error", "INVALID_TOKEN")
    };
    Ok(sent_to(&to.ok_or_else(unreadable)?))
}

/// The reset itself: the link is used up, every session ends and the password is written, all or nothing.
async fn write_reset(app: &App, identifier: &str, user_id: &str, hash: &str) -> Result<(), Stop> {
    let (name, plain) = verification::stored(identifier);
    let tx = app.db.begin().await?;
    let mut used = false;
    for name in [Some(name.as_str()), plain].into_iter().flatten() {
        let sql = r#"select id from verification where identifier = $1 order by "createdAt" desc, id limit 1
            for update"#;
        let Some(latest) = tx.one("auth.verification.latest", sql, &[&name]).await? else { continue };
        let id: String = latest.try_get(0)?;
        let sql = r#"delete from verification where identifier = $1 and id <> $2
            and "createdAt" <= (select "createdAt" from verification where id = $2)"#;
        tx.all("auth.verification.older", sql, &[&name, &id]).await?;
        let sql = r#"delete from verification where id = $1 returning "expiresAt""#;
        let Some(row) = tx.one("auth.verification.consume", sql, &[&id]).await? else { continue };
        used = row.try_get::<_, At>(0)? >= At::now();
        break;
    }
    if !used {
        return Err(invalid_token());
    }
    session::delete_all_in(&tx, user_id).await?;
    let (member, hash, now) = (user_id.to_owned(), hash.to_owned(), At::now());
    let sql = r#"update account set password = $2, "updatedAt" = $3
        where "userId" = $1 and "providerId" = 'credential' and "accountId" = $1 returning 1"#;
    if tx.all("auth.account.setPassword", sql, &[&member, &hash, &now]).await?.is_empty() {
        let sql = r#"insert into account (id, "userId", "accountId", "providerId", password, "createdAt", "updatedAt")
            values ($1, $2, $2, 'credential', $3, $4, $4)"#;
        tx.all("auth.account.create", sql, &[&random_id(32), &member, &hash, &now]).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// `endAllGrants`: whoever knew the old password may have signed in to a game with it.
async fn end_grants(app: &App, user_id: &str) -> Result<(), Fail> {
    let member = user_id.to_owned();
    let tx = app.db.begin().await?;
    for sql in [
        r#"delete from oauth_access_token where "userId" = $1"#,
        r#"delete from oauth_refresh_token where "userId" = $1"#,
        r#"delete from oauth_consent where "userId" = $1"#,
    ] {
        tx.all("auth.reset.endGrants", sql, &[&member]).await?;
    }
    tx.commit().await
}

/// `startRecoveryHold`: the row the 72-hour hold is read from.
async fn start_hold(app: &App, user_id: &str) -> Result<(), Fail> {
    let member = user_id.to_owned();
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, 'account.recovery.completed', 'user', $2, 'password reset by email') returning 1"#;
    app.db.one("auth.reset.hold", sql, &[&crate::id::cuid(), &member]).await?;
    Ok(())
}

async fn reset(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let password = checks.string(request, "newPassword").to_owned();
    let given = checks.optional_string(request, "token").map(str::to_owned);
    checks.done()?;
    let [asked] = query(request, [("token", false)])?;
    let token = given.filter(|token| !token.is_empty()).or(asked).filter(|token| !token.is_empty());
    let token = token.ok_or_else(invalid_token)?;
    password_length(&password, true)?;

    let identifier = format!("{RESET_PREFIX}{token}");
    let row = verification::find(&cx.app, &identifier).await?.filter(|row| row.expires_at >= At::now());
    let user_id = row.ok_or_else(invalid_token)?.value;
    let user = user_by_id(cx, &user_id).await?.ok_or_else(|| refused(400, "USER_NOT_FOUND", "User not found"))?;
    let hash = secrets::hash_password(&password).await?;
    write_reset(&cx.app, &identifier, &user.id, &hash).await?;

    // `onPasswordReset` of `lib/auth.ts`.
    let (app, id, from) = (cx.app.clone(), user.id.clone(), cx.sender());
    hooks::beside(async move {
        let event = hooks::Event {
            user_id: id,
            kind: "password_reset_completed",
            from: Some(from),
            session_id: None,
            detail: None,
        };
        hooks::record(&app, event).await;
    });
    revoke_links(&cx.app, &user.id, "").await;
    let email = user.email.clone().unwrap_or_default();
    clear_failures(cx, &email).await;
    if let Err(fail) = end_grants(&cx.app, &user.id).await {
        eprintln!("[auth] could not end app sign-ins: {fail:?}");
    }
    if let Err(fail) = start_hold(&cx.app, &user.id).await {
        eprintln!("[auth] recovery hold failed: {fail:?}");
    }
    let app = cx.app.clone();
    hooks::beside(async move { mail::password_was_reset(&app, &email).await });
    done()
}

async fn change(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let new = checks.string(request, "newPassword").to_owned();
    let current = checks.string(request, "currentPassword").to_owned();
    let revoke = checks.optional_bool(request, "revokeOtherSessions") == Some(true);
    checks.done()?;
    let signed = session::required_from_row(cx).await?;
    password_length(&new, true)?;
    if js::len(&current) > MOST_PASSWORD {
        return Err(refused(400, "PASSWORD_TOO_LONG", "Password too long"));
    }
    let user_id = signed.user.id.clone();
    let stored = credential(cx, &user_id).await?.flatten().filter(|hash| !hash.is_empty());
    let stored = stored.ok_or_else(|| refused(400, "CREDENTIAL_ACCOUNT_NOT_FOUND", "Credential account not found"))?;
    let hash = secrets::hash_password(&new).await?;
    if !secrets::verify_password(&stored, &current).await? {
        return Err(wrong_current());
    }
    let tx = cx.db.begin().await?;
    if revoke {
        session::delete_all_in(&tx, &user_id).await?;
    }
    let sql = r#"update account set password = $2, "updatedAt" = $3
        where "userId" = $1 and "providerId" = 'credential' and "accountId" = $1 returning 1"#;
    tx.all("auth.account.setPassword", sql, &[&user_id, &hash, &At::now()]).await?;
    tx.commit().await?;

    let token = if revoke {
        let made = session::create(cx, &user_id, false).await?;
        session::set_cookies(cx, &made, &signed.user, None)?;
        Some(made.token)
    } else {
        None
    };
    // A password changed from Settings ends every app sign-in, and retires any reset link still outstanding.
    if let Err(fail) = end_grants(&cx.app, &user_id).await {
        eprintln!("[auth] could not end app sign-ins: {fail:?}");
    }
    let app = cx.app.clone();
    hooks::beside(async move { revoke_links(&app, &user_id, "").await });
    #[derive(Serialize)]
    struct Out<'a> {
        token: Option<&'a str>,
        user: UserRow<'a>,
    }
    ok(&Out { token: token.as_deref(), user: UserRow::of(&signed.user) })
}

async fn verify(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let password = checks.string(request, "password").to_owned();
    checks.done()?;
    let signed = session::required_from_row(cx).await?;
    if js::len(&password) > MOST_PASSWORD {
        return Err(refused(400, "PASSWORD_TOO_LONG", "Password too long"));
    }
    let stored = credential(cx, &signed.user.id).await?.flatten().filter(|hash| !hash.is_empty());
    let Some(stored) = stored else { return Err(wrong_current()) };
    if !secrets::verify_password(&stored, &password).await? {
        return Err(wrong_current());
    }
    done()
}
