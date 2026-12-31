//! Sign-up and sign-in with an e-mail address and a password, and the limit on wrong passwords of one address
//! (`lib/auth/sign-in-throttle.server.ts`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::header;
use serde::Serialize;
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use super::account::{mail, send_verification_code, stripe};
use super::session::{self, UserRow, random_id};
use super::wire::{Checks, Cx, Stop, ok, refused};
use super::{Route, effects, hooks, origin, route, secrets};
use crate::js::{self, At, Json};
use crate::reply::Reply;
use crate::session::User;

pub fn routes() -> Vec<Route> {
    vec![route!(POST, "/sign-in/email", sign_in).form().ready(), route!(POST, "/sign-up/email", sign_up).form().ready()]
}

/* ── One address's wrong passwords ──────────────────────────────────────── */

const MOST_FAILURES: i64 = 10;
const WINDOW: Duration = Duration::from_secs(15 * 60);

/// Where Redis does not say: how many, and until when.
static LOCAL: LazyLock<Mutex<HashMap<String, (i64, i64)>>> = LazyLock::new(Mutex::default);

fn key_of(email: &str) -> String {
    let hash = Sha256::digest(js::trim(email).to_lowercase().as_bytes());
    format!("sign-in-fail:{}", URL_SAFE_NO_PAD.encode(hash))
}

fn local_add(key: &str, by: i64) -> i64 {
    let now = At::now().0;
    let mut counts = LOCAL.lock().unwrap_or_else(PoisonError::into_inner);
    if counts.len() >= 20_000 {
        counts.retain(|_, (_, until)| now < *until);
        if counts.len() >= 20_000 {
            counts.clear();
        }
    }
    let kept = counts.get(key).copied().filter(|(_, until)| now < *until);
    if kept.is_none() && by <= 0 {
        return 0;
    }
    let next = match kept {
        Some((count, until)) => ((count + by).max(0), until),
        None => (by, now + WINDOW.as_millis() as i64),
    };
    counts.insert(key.to_owned(), next);
    next.0
}

/// `reserveSignInAttempt`: one of the address's attempts is taken before the password is looked at, so that requests
/// at once cannot all pass.
async fn reserve(cx: &Cx, key: &str) -> Result<(), Stop> {
    let shared = match &cx.app.redis {
        Some(redis) => redis.incr_by(key, 1, WINDOW).await,
        None => None,
    };
    if shared.unwrap_or_else(|| local_add(key, 1)) <= MOST_FAILURES {
        return Ok(());
    }
    let text = "Too many wrong passwords for this account. Try again in 15 minutes, sign in another way, or reset your password.";
    Err(refused(429, "SIGN_IN_LOCKED", text))
}

/// `releaseSignInAttempt`: the attempt was neither a wrong password nor a sign-in.
async fn release(cx: &Cx, key: &str) {
    let shared = match &cx.app.redis {
        Some(redis) => redis.incr_by(key, -1, WINDOW).await,
        None => None,
    };
    match shared {
        None => drop(local_add(key, -1)),
        // The window ended between, and this made a fresh counter below nothing: it must not give more next time.
        Some(left) if left < 0 => {
            if let Some(redis) = &cx.app.redis {
                redis.get_del(key).await;
            }
        }
        Some(_) => {}
    }
}

/// `clearSignInFailures`: a right password, or a reset.
pub async fn clear_failures(cx: &Cx, email: &str) {
    if email.is_empty() {
        return;
    }
    let key = key_of(email);
    LOCAL.lock().unwrap_or_else(PoisonError::into_inner).remove(&key);
    if let Some(redis) = &cx.app.redis {
        redis.get_del(&key).await;
    }
}

/* ── Checks ─────────────────────────────────────────────────────────────── */

/// zod's `z.email()`.
pub fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else { return false };
    let plain = |c: char| c.is_ascii_alphanumeric() || "_+-".contains(c);
    let local_ok = !local.starts_with('.')
        && !local.contains("..")
        && local.ends_with(plain)
        && local.chars().all(|c| plain(c) || c == '\'' || c == '.');
    let mut labels: Vec<&str> = domain.split('.').collect();
    let Some(last) = labels.pop() else { return false };
    local_ok
        && !labels.is_empty()
        && labels.iter().all(|label| {
            label.starts_with(|c: char| c.is_ascii_alphanumeric())
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        && last.len() >= 2
        && last.chars().all(|c| c.is_ascii_alphabetic())
}

pub fn invalid_email() -> Stop {
    refused(400, "INVALID_EMAIL", "Invalid email")
}

pub fn wrong_password() -> Stop {
    refused(401, "INVALID_EMAIL_OR_PASSWORD", "Invalid email or password")
}

pub const MOST_PASSWORD: usize = 128;
pub const LEAST_PASSWORD: usize = 8;

/// `assertPasswordNotTooShort`, `assertPasswordNotTooLong`.
pub fn password_length(password: &str, least: bool) -> Result<(), Stop> {
    if least && js::len(password) < LEAST_PASSWORD {
        return Err(refused(400, "PASSWORD_TOO_SHORT", "Password too short"));
    }
    if js::len(password) > MOST_PASSWORD {
        return Err(refused(400, "PASSWORD_TOO_LONG", "Password too long"));
    }
    Ok(())
}

/* ── Members ────────────────────────────────────────────────────────────── */

const USER_COLUMNS: &str = r#"u.id, u.name, u.email, u."emailVerified", u.image, u."createdAt", u."updatedAt",
    u."twoFactorEnabled", u."stripeCustomerId", u.username, u.handle, u."isAdmin", u."isVerified", u."bannedUntil""#;

fn read_user(row: &tokio_postgres::Row) -> Result<User, Stop> {
    Ok(User {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        email: row.try_get(2)?,
        email_verified: row.try_get(3)?,
        image: row.try_get(4)?,
        created_at: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        two_factor_enabled: row.try_get(7)?,
        stripe_customer_id: row.try_get(8)?,
        username: row.try_get(9)?,
        handle: row.try_get(10)?,
        is_admin: row.try_get(11)?,
        is_verified: row.try_get(12)?,
        banned_until: row.try_get(13)?,
    })
}

pub async fn user_by_id(cx: &Cx, id: &str) -> Result<Option<User>, Stop> {
    let sql = format!(r#"select {USER_COLUMNS} from "user" u where u.id = $1"#);
    cx.db.one("auth.user.byId", &sql, &[&id.to_owned()]).await?.map(|row| read_user(&row)).transpose()
}

/// `findUserByEmail`: the row of the address, and not one whose address the database alone takes for the same.
pub async fn user_by_email(cx: &Cx, email: &str) -> Result<Option<User>, Stop> {
    let sql = format!(r#"select {USER_COLUMNS} from "user" u where u.email = $1 limit 1"#);
    let found = cx.db.one("auth.user.byEmail", &sql, &[&email.to_lowercase()]).await?;
    let user = found.map(|row| read_user(&row)).transpose()?;
    let plain = |text: &str| text.nfc().collect::<String>().to_lowercase();
    Ok(user.filter(|user| user.email.as_deref().is_some_and(|found| plain(found) == plain(email))))
}

/// The password of an account that has one: `providerId = 'credential'`, under the member's own id.
pub async fn credential(cx: &Cx, user_id: &str) -> Result<Option<Option<String>>, Stop> {
    let sql = r#"select password from account where "userId" = $1 and "providerId" = 'credential' and "accountId" = $1
        limit 1"#;
    let found = cx.db.one("auth.account.credential", sql, &[&user_id.to_owned()]).await?;
    Ok(found.map(|row| row.try_get(0)).transpose()?)
}

/* ── Sign-in ────────────────────────────────────────────────────────────── */

async fn sign_in(cx: &mut Cx) -> Result<Reply, Stop> {
    let email = cx.request.text("email").filter(|email| !email.is_empty()).map(str::to_owned);
    let key = email.as_deref().map(key_of);
    if let Some(key) = &key {
        reserve(cx, key).await?;
    }
    let done = sign_in_checked(cx).await;
    match (&done, email, key) {
        (Ok(_), Some(email), _) => clear_failures(cx, &email).await,
        // Only a wrong password counts against the address.
        (Err(Stop::Said(reply)), _, Some(key)) if !is_wrong_password(reply) => release(cx, &key).await,
        (Err(Stop::Broke(_)), _, Some(key)) => release(cx, &key).await,
        _ => {}
    }
    done
}

fn is_wrong_password(reply: &Reply) -> bool {
    Json::parse(&reply.body)
        .is_some_and(|body| body.get("code").and_then(Json::as_str) == Some("INVALID_EMAIL_OR_PASSWORD"))
}

async fn sign_in_checked(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let email = checks.string(request, "email").to_owned();
    let password = checks.string(request, "password").to_owned();
    let callback = checks.optional_string(request, "callbackURL").map(str::to_owned);
    let remember = checks.optional_bool(request, "rememberMe");
    checks.done()?;
    origin::check_form(&cx.app.auth, &cx.request)?;
    if !is_email(&email) {
        return Err(invalid_email());
    }
    password_length(&password, false)?;

    let user = user_by_email(cx, &email).await?;
    let hash = match &user {
        Some(user) => credential(cx, &user.id).await?.flatten().filter(|hash| !hash.is_empty()),
        None => None,
    };
    let (Some(user), Some(hash)) = (user, hash) else {
        // As long as a wrong password takes, so that the time says nothing of who has an account.
        secrets::hash_password(&password).await?;
        return Err(wrong_password());
    };
    if !secrets::verify_password(&hash, &password).await? {
        return Err(wrong_password());
    }
    // An address is to be confirmed where mail goes out; signing in before sends a fresh code (`sendOnSignIn`).
    if cx.app.auth.email && user.email_verified != Some(true) {
        let (app, email) = (cx.app.clone(), user.email.clone().unwrap_or_default());
        hooks::beside(send_verification_code(app, email));
        return Err(refused(403, "EMAIL_NOT_VERIFIED", "Email not verified"));
    }

    let dont_remember = remember == Some(false);
    let session = session::create(cx, &user.id, dont_remember).await?;
    session::set_cookies(cx, &session, &user, Some(dont_remember))?;
    if let Some(url) = callback.as_deref().filter(|url| !url.is_empty()) {
        cx.set_header(header::LOCATION, url);
    }
    // The second step, for who has one: it takes the session back and asks for a code.
    if let Some(reply) = super::two_factor::after_password(cx, &user, &session).await? {
        return Ok(reply);
    }
    hooks::signed_in(cx, &session);
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Out<'a> {
        redirect: bool,
        token: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<&'a str>,
        user: UserRow<'a>,
    }
    ok(&Out {
        redirect: callback.as_deref().is_some_and(|url| !url.is_empty()),
        token: &session.token,
        url: callback.as_deref(),
        user: UserRow::of(&user),
    })
}

/* ── Sign-up ────────────────────────────────────────────────────────────── */

/// A site path under `/images/`, with no way out of it.
pub fn is_site_image(path: &str) -> bool {
    js::len(path) <= 512
        && path.strip_prefix("/images/").is_some_and(|rest| {
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || "._/-".contains(c))
        })
        && !path.contains("..")
        && !path.contains("//")
}

pub const NAME_MAX: usize = 50;

/// A refusal of `assertAuthUserInput`, which names its code first.
pub fn bad_input(code: &str, message: &str) -> Stop {
    #[derive(Serialize)]
    struct Said<'a> {
        code: &'a str,
        message: &'a str,
    }
    let body = js::stringify(&Said { code, message }).unwrap_or_default();
    Stop::Said(Box::new(super::wire::bare(400, body.into())))
}

pub fn bad_name(message: &str) -> Stop {
    bad_input("INVALID_NAME", message)
}

pub fn bad_image() -> Stop {
    bad_input("INVALID_IMAGE", "Choose a profile picture from your profile.")
}

/// `assertAuthUserInput` for `/sign-up/email`, and the refusal of an address a provider without e-mail stands in.
fn sign_up_hooks(cx: &Cx) -> Result<(), Stop> {
    let request = &cx.request;
    if request.body.as_ref().is_some_and(|body| !body.is_null() && body.as_object().is_none()) {
        return Err(bad_name("Invalid input: expected object, received array"));
    }
    if let Some(name) = request.field("name") {
        match name.as_str() {
            Some(name) if js::len(js::trim(name)) <= NAME_MAX => {}
            Some(_) => return Err(bad_name(&format!("Display name must be at most {NAME_MAX} characters"))),
            None => {
                let kind = super::wire::type_of(Some(name));
                return Err(bad_name(&format!("Invalid input: expected string, received {kind}")));
            }
        }
    }
    if let Some(image) = request.field("image")
        && !image.is_null()
        && !image.as_str().is_some_and(is_site_image)
    {
        return Err(bad_image());
    }
    if request.text("email").is_some_and(effects::is_placeholder) {
        return Err(super::wire::said(400, Some("Enter a valid email address."), None));
    }
    Ok(())
}

async fn sign_up(cx: &mut Cx) -> Result<Reply, Stop> {
    sign_up_hooks(cx)?;
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    let name = checks.string(request, "name").to_owned();
    let email = checks.string(request, "email").to_owned();
    if request.text("email").is_some() && !is_email(&email) {
        checks.issue("email", "Invalid email address");
    }
    let password = checks.string(request, "password").to_owned();
    if request.text("password") == Some("") {
        checks.issue("password", "Too small: expected string to have >=1 characters");
    }
    let image = checks.optional_string(request, "image").map(str::to_owned);
    checks.optional_string(request, "callbackURL");
    let remember = checks.optional_bool(request, "rememberMe");
    checks.done()?;
    origin::check_form(&cx.app.auth, &cx.request)?;
    password_length(&password, true)?;
    // The site's own columns are set by the site alone (`input: false`).
    for field in ["username", "handle", "bannedUntil", "stripeCustomerId"] {
        let set = cx.request.field(field).is_some_and(|value| {
            !value.is_null()
                && value.as_bool() != Some(false)
                && value.as_str() != Some("")
                && value.as_f64() != Some(0.0)
        });
        if set {
            return Err(refused(400, "FIELD_NOT_ALLOWED", &format!("{field} is not allowed to be set")));
        }
    }
    // With mail, an address must be confirmed, and an address that has an account is answered like a new one.
    let confirm = cx.app.auth.email;
    let email = email.to_lowercase();
    let now = At::now();
    let user = User {
        id: random_id(32),
        name: Some(name),
        email: Some(email.clone()),
        email_verified: Some(false),
        image,
        created_at: now,
        updated_at: now,
        two_factor_enabled: Some(false),
        stripe_customer_id: None,
        username: None,
        handle: None,
        is_admin: false,
        is_verified: false,
        banned_until: None,
    };
    #[derive(Serialize)]
    struct Out<'a> {
        token: Option<&'a str>,
        user: UserRow<'a>,
    }
    if let Some(known) = user_by_email(cx, &email).await? {
        if confirm {
            secrets::hash_password(&password).await?;
            // `onExistingUserSignUp`: the owner of the address is told how they sign in.
            let app = cx.app.clone();
            hooks::beside(async move {
                mail::existing_account(&app, &known.id, known.email.as_deref().unwrap_or_default()).await;
            });
            return ok(&Out { token: None, user: UserRow::of(&user) });
        }
        let text = "User already exists. Use another email.";
        return Err(refused(422, "USER_ALREADY_EXISTS_USE_ANOTHER_EMAIL", text));
    }
    let hash = secrets::hash_password(&password).await?;

    let failed = |fail: crate::fail::Fail| {
        crate::metrics::error("auth sign-up", &format!("{fail:?}"), None);
        refused(422, "FAILED_TO_CREATE_USER", "Failed to create user")
    };
    let tx = cx.db.begin().await?;
    let sql = r#"insert into "user" (id, name, email, "emailVerified", image, "createdAt", "updatedAt",
        "twoFactorEnabled", "isAdmin", "isVerified") values ($1, $2, $3, false, $4, $5, $5, false, false, false)"#;
    tx.all("auth.user.create", sql, &[&user.id, &user.name, &user.email, &user.image, &now]).await.map_err(failed)?;
    let sql = r#"insert into account (id, "userId", "accountId", "providerId", password, "createdAt", "updatedAt")
        values ($1, $2, $2, 'credential', $3, $4, $4)"#;
    tx.all("auth.account.create", sql, &[&random_id(32), &user.id, &hash, &At::now()]).await?;
    tx.commit().await.map_err(failed)?;
    hooks::give_handle(&cx.app, &user.id, user.name.as_deref().unwrap_or_default()).await;
    let (app, id, name) = (cx.app.clone(), user.id.clone(), user.name.clone().unwrap_or_default());
    let address = email.clone();
    hooks::beside(async move { stripe::create_customer(&app, &id, &address, &name).await });

    if confirm {
        // `sendOnSignUp`.
        hooks::beside(send_verification_code(cx.app.clone(), email));
        return ok(&Out { token: None, user: UserRow::of(&user) });
    }
    let dont_remember = remember == Some(false);
    let session = session::create(cx, &user.id, dont_remember).await?;
    session::set_cookies(cx, &session, &user, Some(dont_remember))?;
    ok(&Out { token: Some(&session.token), user: UserRow::of(&user) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_one_where_zod_says_so() {
        for good in ["a@b.co", "a.b+c@d-e.fg.hi", "o'x_@a1.com"] {
            assert!(is_email(good), "{good}");
        }
        for bad in ["", "a", "a@b", ".a@b.co", "a.@b.co", "a..b@c.de", "a@-b.co", "a@b.c1", "a @b.co", "a'@b.co"] {
            assert!(!is_email(bad), "{bad}");
        }
    }

    #[test]
    fn a_picture_is_one_of_the_sites() {
        assert!(is_site_image("/images/default/avatar.png"));
        for bad in ["/images/", "/images/../x", "/images//x", "https://x.test/a.png", "data:x", "/imagesx/a"] {
            assert!(!is_site_image(bad), "{bad}");
        }
    }
}
