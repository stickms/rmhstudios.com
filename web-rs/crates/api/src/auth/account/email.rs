//! Addresses: the six-digit code that confirms one (`plugins/email-otp`, `lib/auth/verification-code.server.ts`), the
//! signed links that change one (`api/routes/email-verification.mjs`, `update-user.mjs`). A code or a link made here
//! works in Node and one of Node's here.

use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;
use url::form_urlencoded;

use super::super::passwords::{is_email, user_by_email, user_by_id};
use super::super::session::{self, User, UserRow, random_of};
use super::super::wire::{Checks, Cx, Stop, ok, refused, said};
use super::super::{Route, hooks, origin, route, secrets};
use super::password::any_credential;
use super::{done, mail, query, sent_to, stripe};
use crate::App;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::reply::Reply;

pub fn routes() -> Vec<Route> {
    vec![
        route!(POST, "/change-email", change_email).ready(),
        route!(POST, "/send-verification-email", send_verification_email).ready(),
        route!(GET, "/verify-email", verify_email).ready(),
        route!(POST, "/email-otp/send-verification-otp", send_code).ready(),
        route!(POST, "/email-otp/verify-email", verify_code).ready(),
    ]
}

/* ── Codes ──────────────────────────────────────────────────────────────── */

const CODE_AGE_MS: i64 = 600_000;
const MOST_ATTEMPTS: i64 = 5;
/// `VERIFY_CODES_PER_HOUR`, in the key Node counts in.
const CODE_MAILS: Limit = Limit {
    most: 5.0,
    window: Duration::from_secs(60 * 60),
    name: "verify-code",
    by_member: true,
    message: "",
    exact: true,
};

fn name_of(kind: &str, email: &str) -> String {
    format!("{kind}-otp-{email}")
}

fn hash_of(code: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(code.as_bytes()))
}

/// The id of a code's row is made of its name, so that there is one row for a name (`deriveVerificationId`).
fn id_of(identifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(&Sha256::digest(format!("verification:{identifier}").as_bytes())[..24])
}

/// `issueOTP`: a new code under the name, its hash in the row. The one before stops working.
async fn issue(app: &App, identifier: &str) -> Result<String, Stop> {
    let code = random_of(b"0123456789", 6);
    let (name, now) = (identifier.to_owned(), At::now());
    app.db.all("auth.verification.delete", "delete from verification where identifier = $1", &[&name]).await?;
    let sql = r#"insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $5)
        on conflict (id) do update set value = excluded.value, "expiresAt" = excluded."expiresAt",
            "createdAt" = excluded."createdAt", "updatedAt" = excluded."updatedAt""#;
    let value = format!("{}:0", hash_of(&code));
    app.db.all("auth.code.create", sql, &[&id_of(&name), &name, &value, &now.plus(CODE_AGE_MS), &now]).await?;
    Ok(code)
}

/// Whether the account's state lets a code confirm it, and so sign in: never confirmed, no second step.
fn may_confirm(user: &User) -> bool {
    user.email_verified != Some(true) && user.two_factor_enabled != Some(true)
}

fn invalid_code() -> Stop {
    refused(400, "INVALID_OTP", "Invalid OTP")
}

/// `onVerificationCodeRequested`: the code is mailed only to an account it can confirm, and so many an hour.
async fn mail_code(app: &App, user: User, code: String) -> Result<(), Fail> {
    let Some(email) = user.email.clone() else { return Ok(()) };
    if !may_confirm(&user) || !any_credential(app, &user.id).await? {
        return Ok(());
    }
    if app.limiter.check(&CODE_MAILS, &user.id).await.is_none() {
        mail::code(app, &email, &code).await;
    }
    Ok(())
}

/// `/email-otp/send-verification-otp` once its body is checked. A code is made for any address and kept only for an
/// account's; only the code that confirms an address is ever mailed.
async fn make_code(app: &std::sync::Arc<App>, kind: &str, email: &str) -> Result<(), Stop> {
    let identifier = name_of(kind, email);
    let code = issue(app, &identifier).await?;
    let Some(user) = by_address(app, email).await? else {
        let sql = "delete from verification where identifier = $1";
        app.db.all("auth.verification.delete", sql, &[&identifier]).await?;
        return Ok(());
    };
    if kind == "email-verification" {
        let app = app.clone();
        hooks::beside(async move {
            if let Err(fail) = mail_code(&app, user, code).await {
                eprintln!("[auth] verification code send failed: {fail:?}");
            }
        });
    }
    Ok(())
}

/// `findUserByEmail`, where there is no request to ask with.
async fn by_address(app: &std::sync::Arc<App>, email: &str) -> Result<Option<User>, Stop> {
    let request = super::super::Request {
        method: http::Method::GET,
        path: String::new(),
        params: Vec::new(),
        query: Vec::new(),
        headers: std::sync::Arc::default(),
        body: None,
    };
    user_by_email(&Cx::new(app.clone(), request), email).await
}

/// `auth.api.sendVerificationOTP` as sign-up and sign-in of an unconfirmed address call it. It fails nothing.
pub async fn send_verification_code(app: std::sync::Arc<App>, email: String) {
    let email = email.to_lowercase();
    if !is_email(&email) {
        return;
    }
    if make_code(&app, "email-verification", &email).await.is_err() {
        eprintln!("[auth] verification code send failed");
    }
}

async fn send_code(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let email = checks.string(request, "email").to_owned();
    let kind = request.text("type").unwrap_or_default().to_owned();
    if !matches!(kind.as_str(), "email-verification" | "sign-in" | "forget-password" | "change-email") {
        checks.issue(
            "type",
            r#"Invalid option: expected one of "email-verification"|"sign-in"|"forget-password"|"change-email""#,
        );
    }
    checks.done()?;
    origin::check_form(&cx.app.auth, &cx.request)?;
    let email = email.to_lowercase();
    if !is_email(&email) {
        return Err(refused(400, "INVALID_EMAIL", "Invalid email"));
    }
    if kind == "change-email" {
        return Err(said(400, Some("Invalid OTP type"), None));
    }
    make_code(&cx.app, &kind, &email).await?;
    #[derive(Serialize)]
    struct Out {
        success: bool,
    }
    ok(&Out { success: true })
}

struct Taken {
    value: String,
    expires_at: At,
    created_at: At,
}

/// `consumeVerificationValue`, with when the row was made, which a wrong guess writes back.
async fn take(app: &App, identifier: &str) -> Result<Option<Taken>, Stop> {
    let name = identifier.to_owned();
    let tx = app.db.begin().await?;
    let sql = r#"select id from verification where identifier = $1 order by "createdAt" desc, id limit 1 for update"#;
    let Some(latest) = tx.one("auth.verification.latest", sql, &[&name]).await? else { return Ok(None) };
    let id: String = latest.try_get(0)?;
    let sql = r#"delete from verification where identifier = $1 and id <> $2
        and "createdAt" <= (select "createdAt" from verification where id = $2)"#;
    tx.all("auth.verification.older", sql, &[&name, &id]).await?;
    let sql = r#"delete from verification where id = $1 returning value, "expiresAt", "createdAt""#;
    let Some(row) = tx.one("auth.code.take", sql, &[&id]).await? else { return Ok(None) };
    let taken = Taken { value: row.try_get(0)?, expires_at: row.try_get(1)?, created_at: row.try_get(2)? };
    tx.commit().await?;
    Ok((taken.expires_at >= At::now()).then_some(taken))
}

/// `atomicVerifyOTP`: the row is taken while it is looked at, so that guesses at once cannot share an attempt. A wrong
/// guess puts it back with one attempt fewer.
async fn use_code(app: &App, identifier: &str, given: &str) -> Result<(), Stop> {
    let found = super::super::verification::find(app, identifier).await?;
    if found.is_some_and(|row| row.expires_at < At::now()) {
        return Err(refused(400, "OTP_EXPIRED", "OTP expired"));
    }
    let taken = take(app, identifier).await?.ok_or_else(invalid_code)?;
    let (hash, attempts) = taken.value.rsplit_once(':').unwrap_or((&taken.value, ""));
    let used: i64 = attempts.parse().unwrap_or(0);
    if used >= MOST_ATTEMPTS {
        return Err(refused(403, "TOO_MANY_ATTEMPTS", "Too many attempts"));
    }
    if secrets::same(hash_of(given).as_bytes(), hash.as_bytes()) {
        return Ok(());
    }
    // Unless a newer code holds the name by now.
    let sql = r#"insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6) on conflict (id) do nothing"#;
    let value = format!("{hash}:{}", used + 1);
    let name = identifier.to_owned();
    app.db
        .all(
            "auth.code.back",
            sql,
            &[&id_of(identifier), &name, &value, &taken.expires_at, &taken.created_at, &At::now()],
        )
        .await?;
    Err(invalid_code())
}

/// Marks an address confirmed or changes it, and gives the row back (`updateUser`).
async fn set_address(cx: &Cx, user_id: &str, email: &str, verified: bool) -> Result<User, Stop> {
    let sql = r#"update "user" set email = $2, "emailVerified" = $3, "updatedAt" = $4 where id = $1 returning 1"#;
    cx.db.one("auth.user.setEmail", sql, &[&user_id.to_owned(), &email.to_lowercase(), &verified, &At::now()]).await?;
    let user = user_by_id(cx, user_id).await?.ok_or_else(|| Stop::Broke(Fail::broke("the member is gone")))?;
    stripe::sync_email(&user).await;
    Ok(user)
}

async fn verify_code(cx: &mut Cx) -> Result<Reply, Stop> {
    // `refuseCodeForAccount`, before anything else: a code opens no account but one it may confirm, and no attempt is
    // spent on another.
    if let Some(email) = cx.request.text("email")
        && let Some(user) = user_by_email(cx, email).await?
        && (!may_confirm(&user) || !any_credential(&cx.app, &user.id).await?)
    {
        return Err(invalid_code());
    }
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let email = checks.string(request, "email").to_owned();
    let code = checks.string(request, "otp").to_owned();
    checks.done()?;
    let email = email.to_lowercase();
    if !is_email(&email) {
        return Err(refused(400, "INVALID_EMAIL", "Invalid email"));
    }
    use_code(&cx.app, &name_of("email-verification", &email), &code).await?;
    let user = user_by_email(cx, &email).await?.ok_or_else(|| refused(400, "USER_NOT_FOUND", "User not found"))?;
    // `beforeEmailVerification`.
    if !may_confirm(&user) {
        return Err(invalid_code());
    }
    let user = set_address(cx, &user.id, &email, true).await?;
    let made = session::create(cx, &user.id, false).await?;
    session::set_cookies(cx, &made, &user, None)?;
    #[derive(Serialize)]
    struct Out<'a> {
        status: bool,
        token: &'a str,
        user: UserRow<'a>,
    }
    ok(&Out { status: true, token: &made.token, user: UserRow::of(&user) })
}

/* ── Signed links ───────────────────────────────────────────────────────── */

const LINK_AGE: i64 = 3600;

/// What a link says: `{ email, updateTo, requestType, userId }`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Claims<'a> {
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    update_to: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    request_type: Option<&'a str>,
    user_id: &'a str,
    iat: i64,
    exp: i64,
}

/// `createEmailVerificationToken`: a JWT signed with the secret (HS256).
fn token(
    app: &App,
    email: &str,
    update_to: Option<&str>,
    request_type: Option<&str>,
    user_id: &str,
) -> Result<String, Stop> {
    let now = At::now().0.div_euclid(1000);
    let (email, update_to) = (email.to_lowercase(), update_to.map(str::to_lowercase));
    let claims =
        Claims { email: &email, update_to: update_to.as_deref(), request_type, user_id, iat: now, exp: now + LINK_AGE };
    let said = URL_SAFE_NO_PAD.encode(js::stringify(&claims)?);
    let signed = format!("{}.{said}", URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256"}"#));
    let signature = URL_SAFE_NO_PAD.encode(app.keys.hmac(signed.as_bytes()));
    Ok(format!("{signed}.{signature}"))
}

enum Read {
    Good(Json),
    Over,
    Bad,
}

/// `jwtVerify(token, secret, { algorithms: ['HS256'] })`.
fn read(app: &App, token: &str) -> Read {
    let mut parts = token.split('.');
    let (Some(head), Some(said), Some(signature), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Read::Bad;
    };
    let json = |part: &str| URL_SAFE_NO_PAD.decode(part).ok().and_then(|bytes| Json::parse(&bytes));
    let Some(header) = json(head) else { return Read::Bad };
    if header.get("alg").and_then(Json::as_str) != Some("HS256") || header.get("crit").is_some() {
        return Read::Bad;
    }
    let Ok(signature) = URL_SAFE_NO_PAD.decode(signature) else { return Read::Bad };
    if !secrets::same(&app.keys.hmac(format!("{head}.{said}").as_bytes()), &signature) {
        return Read::Bad;
    }
    let Some(claims) = json(said).filter(|claims| claims.as_object().is_some()) else { return Read::Bad };
    let now = At::now().0.div_euclid(1000) as f64;
    let time = |name: &str| claims.get(name).map(|value| value.as_f64());
    if matches!(time("iat"), Some(None)) || matches!(time("nbf"), Some(None)) || matches!(time("exp"), Some(None)) {
        return Read::Bad;
    }
    if time("nbf").flatten().is_some_and(|from| from > now) {
        return Read::Bad;
    }
    if time("exp").flatten().is_some_and(|until| until <= now) {
        return Read::Over;
    }
    Read::Good(claims)
}

fn link(app: &App, token: &str, callback: &str) -> String {
    format!("{}/verify-email?token={token}&callbackURL={}", app.auth.base(), js::encode_component(callback))
}

/// `callbackURL ? encodeURIComponent(callbackURL) : '/'`.
fn or_home(callback: Option<&str>) -> &str {
    callback.filter(|callback| !callback.is_empty()).unwrap_or("/")
}

/// `sendVerificationEmail` of `lib/auth.ts`, which goes on beside the answer: an account's own address is confirmed by
/// a code; a link goes only to an address no one of this account holds yet.
fn send_verification(app: &std::sync::Arc<App>, user_id: String, email: String, url: String) {
    let app = app.clone();
    hooks::beside(async move {
        let sql = r#"select id from "user" where email = $1 limit 1"#;
        let owner = match app.db.one("auth.user.owner", sql, &[&email]).await {
            Ok(row) => row.and_then(|row| row.try_get::<_, String>(0).ok()),
            Err(fail) => {
                eprintln!("[auth] verification email failed: {fail:?}");
                return;
            }
        };
        if owner.as_deref() == Some(user_id.as_str()) {
            send_verification_code(app, email).await;
        } else {
            mail::confirm_change(&app, &email, &url).await;
        }
    });
}

async fn send_verification_email(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let email = checks.string(request, "email").to_owned();
    if request.text("email").is_some() && !is_email(&email) {
        checks.issue("email", "Invalid email address");
    }
    let callback = checks.optional_string(request, "callbackURL").map(str::to_owned);
    checks.done()?;
    let url_for = |cx: &Cx, user: &User| -> Result<(String, String), Stop> {
        let email = user.email.clone().unwrap_or_default();
        let token = token(&cx.app, &email, None, None, &user.id)?;
        Ok((email, link(&cx.app, &token, or_home(callback.as_deref()))))
    };
    let Some(signed) = session::current(cx, false).await? else {
        // Never quicker than this, whether there is an account to write to or not.
        let start = Instant::now();
        let found = user_by_email(cx, &email).await?;
        if let Some(user) = found.filter(|user| user.email_verified != Some(true)) {
            let (email, url) = url_for(cx, &user)?;
            send_verification(&cx.app, user.id, email, url);
        }
        tokio::time::sleep(Duration::from_millis(500).saturating_sub(start.elapsed())).await;
        return done();
    };
    if signed.user.email.as_deref().map(str::to_lowercase) != Some(email.to_lowercase()) {
        return Err(refused(400, "EMAIL_MISMATCH", "Email mismatch"));
    }
    if signed.user.email_verified == Some(true) {
        return Err(refused(400, "EMAIL_ALREADY_VERIFIED", "Email is already verified"));
    }
    let (email, url) = url_for(cx, &signed.user)?;
    send_verification(&cx.app, signed.user.id, email, url);
    done()
}

async fn change_email(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let new = checks.string(request, "newEmail").to_owned();
    if request.text("newEmail").is_some() && !is_email(&new) {
        checks.issue("newEmail", "Invalid email address");
    }
    let callback = checks.optional_string(request, "callbackURL").map(str::to_owned);
    checks.done()?;
    let signed = session::required_from_row(cx).await?;
    let user = signed.user;
    let current = user.email.clone().unwrap_or_default();
    let new = new.to_lowercase();
    if new == current {
        return Err(said(400, Some("Email is the same"), None));
    }
    // An address that has an account is answered like any other.
    if user_by_email(cx, &new).await?.is_some() {
        return done();
    }
    // A confirmed address approves the move first; an unconfirmed one has the new address confirmed at once.
    let approve = user.email_verified == Some(true);
    let kind = if approve { "change-email-confirmation" } else { "change-email-verification" };
    let token = token(&cx.app, &current, Some(&new), Some(kind), &user.id)?;
    let url = link(&cx.app, &token, or_home(callback.as_deref()));
    if approve {
        mail::approve_change(&cx.app, &current, &new, &url).await;
    } else {
        send_verification(&cx.app, user.id, new, url);
    }
    done()
}

/// `appendQueryParams(callback, { error })`.
fn with_error(callback: &str, code: &str) -> Option<String> {
    const NOWHERE: &str = "http://better-auth.invalid";
    let relative = callback.starts_with('/');
    let mut url = if relative { Url::parse(NOWHERE).ok()?.join(callback).ok()? } else { Url::parse(callback).ok()? };
    if relative && url.origin().ascii_serialization() != NOWHERE {
        return None;
    }
    let added = form_urlencoded::Serializer::new(String::new()).append_pair("error", code).finish();
    let query = match url.query().filter(|query| !query.is_empty()) {
        Some(query) if query.ends_with('&') => format!("{query}{added}"),
        Some(query) => format!("{query}&{added}"),
        None => added,
    };
    url.set_query(Some(&query));
    let origin = url.origin().ascii_serialization();
    let text = String::from(url);
    Some(if relative { text.strip_prefix(&origin).unwrap_or(&text).to_owned() } else { text })
}

/// `redirectOnError`: back to the page with the code, or a 401 where there is none to go back to.
fn link_refused(callback: Option<&str>, code: &str, message: &str) -> Result<Reply, Stop> {
    match callback {
        Some(callback) => match with_error(callback, code) {
            Some(to) => Ok(sent_to(&to)),
            None => Err(Stop::Broke(Fail::broke("a callbackURL that is no address"))),
        },
        None => Err(refused(401, code, message)),
    }
}

#[derive(Serialize)]
struct Verified<'a> {
    status: bool,
    user: Option<UserRow<'a>>,
}

async fn verify_email(cx: &mut Cx) -> Result<Reply, Stop> {
    let [given, callback] = query(&cx.request, [("token", true), ("callbackURL", false)])?;
    let callback = callback.filter(|callback| !callback.is_empty());
    let callback = callback.as_deref();
    origin::require_may_go(&cx.app.auth, callback.unwrap_or_default(), "callbackURL")?;
    let claims = match read(&cx.app, &given.unwrap_or_default()) {
        Read::Good(claims) => claims,
        Read::Over => return link_refused(callback, "TOKEN_EXPIRED", "Token expired"),
        Read::Bad => return link_refused(callback, "INVALID_TOKEN", "Invalid token"),
    };
    // What zod would throw over is Node's bare 500.
    let broke = || Stop::Broke(Fail::broke("a signed link of another shape"));
    let optional = |name: &str| match claims.get(name) {
        None => Ok(None),
        Some(value) => value.as_str().map(|text| Some(text.to_owned())).ok_or_else(broke),
    };
    let email = optional("email")?.filter(|email| is_email(email)).ok_or_else(broke)?;
    let (update_to, request_type, user_id) = (optional("updateTo")?, optional("requestType")?, optional("userId")?);
    let user_id = user_id.filter(|id| !id.is_empty());
    let invalid_link = || link_refused(callback, "INVALID_TOKEN", "Invalid token");
    let gone = || link_refused(callback, "USER_NOT_FOUND", "User not found");
    let went = |reply: Result<Reply, Stop>| match callback {
        Some(callback) => Ok(sent_to(callback)),
        None => reply,
    };

    let Some(update_to) = update_to.filter(|to| !to.is_empty()) else {
        let Some(user) = user_by_email(cx, &email).await? else { return gone() };
        if user_id.is_some_and(|id| id != user.id) {
            return invalid_link();
        }
        if user.email_verified == Some(true) {
            return went(ok(&Verified { status: true, user: None }));
        }
        if !may_confirm(&user) {
            return Err(invalid_code());
        }
        let sql = r#"update "user" set "emailVerified" = true, "updatedAt" = $2 where email = $1 returning 1"#;
        cx.db.one("auth.user.confirm", sql, &[&email.to_lowercase(), &At::now()]).await?;
        let current = session::current(cx, false).await?;
        match current.filter(|current| current.user.email.as_deref() == Some(email.as_str())) {
            Some(current) => {
                let user = User { email_verified: Some(true), ..current.user };
                session::set_cookies(cx, &current.session, &user, None)?;
            }
            None => {
                let made = session::create(cx, &user.id, false).await?;
                let user = User { email_verified: Some(true), ..user };
                session::set_cookies(cx, &made, &user, None)?;
            }
        }
        return went(ok(&Verified { status: true, user: None }));
    };

    let Some(user_id) = user_id else { return invalid_link() };
    let Some(bound) = user_by_id(cx, &user_id).await? else { return gone() };
    let current_email = bound.email.clone().unwrap_or_default();
    if current_email.to_lowercase() != email {
        return invalid_link();
    }
    // A link to move the address does not outlive a reset of the password made after it was written.
    let written = claims.get("iat").and_then(Json::as_f64).unwrap_or_default();
    let sql = r#"select 1 from security_event
        where "userId" = $1 and kind = 'password_reset_completed' and "createdAt" >= $2 limit 1"#;
    if cx.db.one("auth.link.reset", sql, &[&bound.id, &At((written as i64).saturating_mul(1000))]).await?.is_some() {
        return invalid_link();
    }
    let signed = session::current(cx, false).await?;
    if signed.as_ref().is_some_and(|signed| signed.user.id != bound.id) {
        return link_refused(callback, "INVALID_USER", "Invalid user");
    }
    #[derive(Serialize)]
    struct Status {
        status: bool,
    }
    match request_type.as_deref() {
        // The old address has approved: the new one is asked.
        Some("change-email-confirmation") => {
            let next = token(&cx.app, &email, Some(&update_to), Some("change-email-verification"), &bound.id)?;
            let url = link(&cx.app, &next, callback.unwrap_or("/"));
            send_verification(&cx.app, bound.id, update_to, url);
            went(ok(&Status { status: true }))
        }
        kind => {
            // A link with no type is the old flow: the address moves unconfirmed and is then confirmed.
            let verified = kind == Some("change-email-verification") && bound.email_verified == Some(true);
            let updated = set_address(cx, &bound.id, &update_to, verified).await?;
            if kind != Some("change-email-verification") {
                let next = token(&cx.app, &update_to, None, None, &bound.id)?;
                let url = link(&cx.app, &next, callback.unwrap_or("/"));
                send_verification(&cx.app, bound.id.clone(), update_to.to_lowercase(), url);
            }
            if let Some(signed) = signed {
                let verified = match kind {
                    Some("change-email-verification") => bound.email_verified,
                    _ => Some(false),
                };
                let user = User { email: Some(update_to), email_verified: verified, ..signed.user };
                session::set_cookies(cx, &signed.session, &user, None)?;
            }
            went(ok(&Verified { status: true, user: Some(UserRow::of(&updated)) }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_is_added_to_a_callback_as_node_adds_it() {
        assert_eq!(with_error("/x?y=%201", "INVALID_TOKEN").as_deref(), Some("/x?y=%201&error=INVALID_TOKEN"));
        assert_eq!(with_error("/x?", "A").as_deref(), Some("/x?error=A"));
        assert_eq!(with_error("/x#h", "A").as_deref(), Some("/x?error=A#h"));
    }
}
