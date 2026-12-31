//! Two-step verification: Better Auth's `twoFactor` plugin (`plugins/two-factor`) with `TWO_FACTOR_OPTIONS`
//! (`lib/auth/two-factor.server.ts`). A code from an authenticator app or a backup code after the password, never one
//! by e-mail (`/two-factor/send-otp` and `verify-otp` are disabled). The secret and the codes are encrypted as Node
//! encrypts them, so what one server set up the other checks.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha1::Sha1;

use super::session::{self, Signed, UserRow, random_id, random_of};
use super::wire::{Checks, Cx, Stop, ok, refused};
use super::{Route, passwords, route, secrets, verification};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;
use crate::session::{Session, User};

pub fn routes() -> Vec<Route> {
    vec![
        route!(POST, "/two-factor/enable", enable).ready(),
        route!(POST, "/two-factor/disable", disable).ready(),
        route!(POST, "/two-factor/get-totp-uri", totp_uri).ready(),
        route!(POST, "/two-factor/verify-totp", verify_totp).ready(),
        route!(POST, "/two-factor/verify-backup-code", verify_backup_code).ready(),
        route!(POST, "/two-factor/generate-backup-codes", generate_backup_codes).ready(),
    ]
}

const ISSUER: &str = "RMH Studios";
/// What `get-totp-uri` says instead: it reads `totpOptions.issuer`, which is not set, and so Better Auth's `appName`.
const APP_NAME: &str = "Better Auth";
const DIGITS: u32 = 6;
/// Seconds a code is for.
const PERIOD: i64 = 30;
const BACKUP_CODES: usize = 10;
/// "Trust this device": 30 days, in seconds.
const TRUST_AGE: i64 = 30 * 86_400;
/// How long the code step waits after a right password, in seconds.
const CHALLENGE_AGE: i64 = 10 * 60;
/// Wrong codes that end one challenge.
const MOST_ATTEMPTS: u64 = 5;
/// Wrong codes in a row that lock code entry for the account, and for how long.
const MOST_FAILURES: i32 = 10;
const LOCK_MS: i64 = 15 * 60 * 1000;

/// `generateRandomString` of Better Auth's own alphabet.
const ANY: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
/// The alphabet of a backup code.
const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/* ── Refusals ───────────────────────────────────────────────────────────── */

fn invalid_password() -> Stop {
    refused(400, "INVALID_PASSWORD", "Invalid password")
}

fn invalid_cookie() -> Stop {
    refused(401, "INVALID_TWO_FACTOR_COOKIE", "Invalid two factor cookie")
}

fn totp_not_enabled() -> Stop {
    refused(400, "TOTP_NOT_ENABLED", "TOTP not enabled")
}

fn not_enabled() -> Stop {
    refused(400, "TWO_FACTOR_NOT_ENABLED", "Two factor isn't enabled")
}

/* ── The row ────────────────────────────────────────────────────────────── */

/// One row of `two_factor`.
struct Kept {
    id: String,
    secret: String,
    backup_codes: String,
    verified: Option<bool>,
    locked_until: Option<At>,
}

async fn kept(cx: &Cx, user_id: &str) -> Result<Option<Kept>, Stop> {
    let sql =
        r#"select id, secret, "backupCodes", verified, "lockedUntil" from two_factor where "userId" = $1 limit 1"#;
    let Some(row) = cx.db.one("auth.twoFactor.find", sql, &[&user_id.to_owned()]).await? else { return Ok(None) };
    Ok(Some(Kept {
        id: row.try_get(0)?,
        secret: row.try_get(1)?,
        backup_codes: row.try_get(2)?,
        verified: row.try_get(3)?,
        locked_until: row.try_get(4)?,
    }))
}

/// `assertTwoFactorNotLocked`: refused while the lock lasts, and a lock that is over is taken off.
async fn assert_not_locked(cx: &Cx, kept: &Kept) -> Result<(), Stop> {
    let Some(until) = kept.locked_until else { return Ok(()) };
    let now = At::now();
    if until > now {
        let text = "Too many failed verification attempts. Your account is temporarily locked. Please try again later.";
        return Err(refused(429, "ACCOUNT_TEMPORARILY_LOCKED", text));
    }
    let sql = r#"update two_factor set "failedVerificationCount" = 0, "lockedUntil" = null
        where id = $1 and "lockedUntil" <= $2"#;
    cx.db.all("auth.twoFactor.unlock", sql, &[&kept.id, &now]).await?;
    Ok(())
}

/// `recordTwoFactorFailure`: counted in one statement, so that wrong codes at once are all counted.
async fn record_failure(cx: &Cx, kept: &Kept) -> Result<(), Stop> {
    let sql = r#"update two_factor set "failedVerificationCount" = "failedVerificationCount" + 1 where id = $1
        returning "failedVerificationCount""#;
    let row = cx.db.one("auth.twoFactor.failed", sql, &[&kept.id]).await?;
    let count: Option<i32> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    if count.unwrap_or(0) >= MOST_FAILURES {
        let sql = r#"update two_factor set "lockedUntil" = $3 where id = $1 and "failedVerificationCount" >= $2"#;
        let until = At::now().plus(LOCK_MS);
        cx.db.all("auth.twoFactor.lock", sql, &[&kept.id, &MOST_FAILURES, &until]).await?;
    }
    Ok(())
}

async fn reset_failures(cx: &Cx, kept: &Kept) -> Result<(), Stop> {
    let sql = r#"update two_factor set "failedVerificationCount" = 0, "lockedUntil" = null where id = $1"#;
    cx.db.all("auth.twoFactor.passed", sql, &[&kept.id]).await?;
    Ok(())
}

/* ── Codes ──────────────────────────────────────────────────────────────── */

/// RFC 4226 with SHA-1, six digits.
fn hotp(secret: &[u8], counter: u64) -> Result<String, Fail> {
    let mac = Hmac::<Sha1>::new_from_slice(secret).map_err(Fail::broke)?;
    let digest = mac.chain_update(counter.to_be_bytes()).finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 15);
    let mut four = [0u8; 4];
    four.copy_from_slice(&digest[offset..offset + 4]);
    let number = (u32::from_be_bytes(four) & 0x7fff_ffff) % 10u32.pow(DIGITS);
    Ok(format!("{number:06}"))
}

/// `createOTP(secret).verify(code)`: this half minute, the one before and the one after.
fn totp_is(secret: &[u8], code: &str, now: At) -> Result<bool, Fail> {
    let counter = now.0.div_euclid(PERIOD * 1000);
    let mut matched = false;
    for step in -1..=1 {
        matched |= secrets::same(code.as_bytes(), hotp(secret, (counter + step) as u64)?.as_bytes());
    }
    Ok(matched)
}

const BASE32: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32(bytes: &[u8]) -> String {
    let (mut text, mut buffer, mut bits) = (String::new(), 0u32, 0);
    for byte in bytes {
        buffer = (buffer << 8 | u32::from(*byte)) & 0xffff;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            text.push(char::from(BASE32[(buffer >> bits & 31) as usize]));
        }
    }
    if bits > 0 {
        text.push(char::from(BASE32[(buffer << (5 - bits) & 31) as usize]));
    }
    text
}

fn from_base32(text: &str) -> Option<Vec<u8>> {
    let (mut bytes, mut buffer, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.bytes().take_while(|c| *c != b'=') {
        let value = BASE32.iter().position(|known| *known == c)?;
        buffer = (buffer << 5 | value as u32) & 0xffff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits & 255) as u8);
        }
    }
    Some(bytes)
}

/// `decryptTOTPSecret`: the key of the codes. An imported secret says `base32:` in front.
fn totp_key(cx: &Cx, sealed: &str) -> Result<Vec<u8>, Fail> {
    let secret = secrets::decrypt(&cx.app.auth.secret, sealed)?;
    match secret.strip_prefix("base32:") {
        None => Ok(secret.into_bytes()),
        Some(encoded) => from_base32(&encoded.to_uppercase()).ok_or_else(|| Fail::broke("Invalid Base32 character")),
    }
}

/// `createOTP(secret).url(issuer, account)`.
fn otpauth(secret: &[u8], issuer: &str, account: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("secret", &base32(secret))
        .append_pair("issuer", issuer)
        .append_pair("digits", &DIGITS.to_string())
        .append_pair("period", &PERIOD.to_string())
        .finish();
    format!("otpauth://totp/{}:{}?{query}", js::encode_component(issuer), js::encode_component(account))
}

/// `generateBackupCodes`: the codes, and what is kept of them.
fn new_backup_codes(cx: &Cx) -> Result<(Vec<String>, String), Stop> {
    let codes: Vec<String> = (0..BACKUP_CODES)
        .map(|_| {
            let code = random_of(LETTERS, 10);
            format!("{}-{}", &code[..5], &code[5..])
        })
        .collect();
    let sealed = seal_codes(cx, &codes)?;
    Ok((codes, sealed))
}

fn seal_codes(cx: &Cx, codes: &[String]) -> Result<String, Stop> {
    let text = String::from_utf8_lossy(&js::stringify(&codes)?).into_owned();
    Ok(secrets::encrypt(&cx.app.auth.secret, &text)?)
}

/// The codes that are left when `code` is one of them.
fn without(cx: &Cx, sealed: &str, code: &str) -> Result<Option<Vec<String>>, Stop> {
    let text = secrets::decrypt(&cx.app.auth.secret, sealed)?;
    let Some(codes) = Json::parse(text.as_bytes()) else { return Ok(None) };
    let codes = codes.as_array().ok_or_else(|| Fail::broke("the backup codes are no list"))?;
    let codes: Vec<&str> = codes.iter().filter_map(Json::as_str).collect();
    if !codes.contains(&code) {
        return Ok(None);
    }
    Ok(Some(codes.into_iter().filter(|known| *known != code).map(str::to_owned).collect()))
}

/* ── Who asks ───────────────────────────────────────────────────────────── */

/// `validatePassword`, which `enable` and `disable` use.
async fn validate_password(cx: &Cx, user_id: &str, password: &str) -> Result<(), Stop> {
    if password.is_empty() {
        return Err(invalid_password());
    }
    passwords::password_length(password, false)?;
    let hash = passwords::credential(cx, user_id).await?.flatten().filter(|hash| !hash.is_empty());
    match hash {
        Some(hash) if secrets::verify_password(&hash, password).await? => Ok(()),
        _ => Err(invalid_password()),
    }
}

/// `password.checkPassword`, which the other two use: as long for an account without a password as for one with.
async fn check_password(cx: &Cx, user_id: &str, password: &str) -> Result<(), Stop> {
    if password.is_empty() {
        return Err(invalid_password());
    }
    passwords::password_length(password, false)?;
    let Some(hash) = passwords::credential(cx, user_id).await?.flatten().filter(|hash| !hash.is_empty()) else {
        secrets::hash_password(password).await?;
        return Err(invalid_password());
    };
    if !secrets::verify_password(&hash, password).await? {
        return Err(invalid_password());
    }
    Ok(())
}

/// `z.object({ password: z.string() })`.
fn password_of(cx: &Cx) -> Result<String, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let password = checks.string(&cx.request, "password").to_owned();
    checks.done()?;
    Ok(password)
}

/// `sessionMiddleware`, then the row (`getAuthoritativeSessionFromCtx`).
async fn member(cx: &mut Cx) -> Result<Signed, Stop> {
    session::required(cx).await?;
    session::required_from_row(cx).await
}

/// `updateUser(id, { twoFactorEnabled })`.
async fn set_enabled(cx: &Cx, user_id: &str, enabled: bool) -> Result<User, Stop> {
    let sql = r#"update "user" set "twoFactorEnabled" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    cx.db.one("auth.twoFactor.user", sql, &[&user_id.to_owned(), &enabled, &At::now()]).await?;
    passwords::user_by_id(cx, user_id).await?.ok_or_else(|| Fail::broke("the member is gone").into())
}

/// `replaceSession`: a new session of the same member in place of this one. It keeps when the old one was made and from
/// where, so it is not a sign-in and is no fresher than what it replaces.
async fn replace_session(cx: &mut Cx, old: &Session, user: &User) -> Result<(), Stop> {
    let now = At::now();
    let new = Session {
        id: random_id(32),
        user_id: user.id.clone(),
        token: random_id(32),
        expires_at: now.plus(session::EXPIRES_IN * 1000),
        created_at: old.created_at,
        updated_at: now,
        ip_address: old.ip_address.clone(),
        user_agent: old.user_agent.clone(),
    };
    let sql = r#"insert into session (id, "userId", token, "expiresAt", "ipAddress", "userAgent", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    cx.db
        .all(
            "auth.twoFactor.session",
            sql,
            &[
                &new.id,
                &new.user_id,
                &new.token,
                &new.expires_at,
                &new.ip_address,
                &new.user_agent,
                &new.created_at,
                &new.updated_at,
            ],
        )
        .await?;
    session::set_cookies(cx, &new, user, None)?;
    session::delete(&cx.app, &old.token).await
}

/* ── Setting it up ──────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Enabled {
    method: &'static str,
    #[serde(rename = "totpURI")]
    totp_uri: String,
    backup_codes: Vec<String>,
}

/// A secret and backup codes, which count once a code of the secret was given (`verify-totp`).
async fn enable(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let password = checks.string(&cx.request, "password").to_owned();
    let method = match cx.request.field("method") {
        None => "totp",
        Some(value) => match value.as_str() {
            Some(method @ ("totp" | "otp")) => method,
            _ => {
                checks.issue("method", r#"Invalid option: expected one of "otp"|"totp""#);
                ""
            }
        },
    }
    .to_owned();
    let issuer = checks.optional_string(&cx.request, "issuer").map(str::to_owned);
    checks.done()?;

    let user = member(cx).await?.user;
    validate_password(cx, &user.id, &password).await?;
    if method == "otp" {
        return Err(refused(400, "OTP_NOT_CONFIGURED", "OTP is not available"));
    }
    let existing = kept(cx, &user.id).await?;
    if existing.as_ref().is_some_and(|kept| kept.verified != Some(false)) {
        return Err(refused(400, "TOTP_ALREADY_ENABLED", "TOTP is already enabled"));
    }
    let (backup_codes, sealed_codes) = new_backup_codes(cx)?;
    let secret = random_of(ANY, 32);
    let sealed = secrets::encrypt(&cx.app.auth.secret, &secret)?;
    match existing {
        Some(kept) => {
            let sql = r#"update two_factor set secret = $2, "backupCodes" = $3, verified = false where id = $1"#;
            cx.db.all("auth.twoFactor.renew", sql, &[&kept.id, &sealed, &sealed_codes]).await?;
        }
        None => {
            let sql = r#"insert into two_factor (id, secret, "backupCodes", "userId", verified, "failedVerificationCount")
                values ($1, $2, $3, $4, false, 0)"#;
            cx.db.all("auth.twoFactor.create", sql, &[&random_id(32), &sealed, &sealed_codes, &user.id]).await?;
        }
    }
    let issuer = issuer.filter(|issuer| !issuer.is_empty()).unwrap_or_else(|| ISSUER.to_owned());
    let totp_uri = otpauth(secret.as_bytes(), &issuer, user.email.as_deref().unwrap_or_default());
    ok(&Enabled { method: "totp", totp_uri, backup_codes })
}

async fn disable(cx: &mut Cx) -> Result<Reply, Stop> {
    let password = password_of(cx)?;
    let signed = session::required_from_row(cx).await?;
    validate_password(cx, &signed.user.id, &password).await?;
    let user = set_enabled(cx, &signed.user.id, false).await?;
    cx.db.all("auth.twoFactor.delete", r#"delete from two_factor where "userId" = $1"#, &[&user.id]).await?;
    replace_session(cx, &signed.session, &user).await?;
    // The browser that turns it off is trusted no longer.
    if let Some(value) = cx.signed_cookie("trust_device").filter(|value| !value.is_empty()) {
        if let Some(identifier) = value.split('!').nth(1).filter(|identifier| !identifier.is_empty()) {
            verification::delete(&cx.app, identifier).await?;
        }
        cx.expire_cookie("trust_device");
    }
    #[derive(Serialize)]
    struct Out {
        status: bool,
    }
    ok(&Out { status: true })
}

async fn totp_uri(cx: &mut Cx) -> Result<Reply, Stop> {
    let password = password_of(cx)?;
    let user = session::required(cx).await?.user;
    let kept = kept(cx, &user.id).await?.ok_or_else(totp_not_enabled)?;
    let key = totp_key(cx, &kept.secret)?;
    check_password(cx, &user.id, &password).await?;
    #[derive(Serialize)]
    struct Out {
        #[serde(rename = "totpURI")]
        totp_uri: String,
    }
    ok(&Out { totp_uri: otpauth(&key, APP_NAME, user.email.as_deref().unwrap_or_default()) })
}

async fn generate_backup_codes(cx: &mut Cx) -> Result<Reply, Stop> {
    let password = password_of(cx)?;
    let user = member(cx).await?.user;
    if user.two_factor_enabled != Some(true) {
        return Err(not_enabled());
    }
    check_password(cx, &user.id, &password).await?;
    let kept = kept(cx, &user.id).await?.ok_or_else(not_enabled)?;
    let (codes, sealed) = new_backup_codes(cx)?;
    let sql = r#"update two_factor set "backupCodes" = $2 where id = $1"#;
    cx.db.all("auth.twoFactor.codes", sql, &[&kept.id, &sealed]).await?;
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Out {
        status: bool,
        backup_codes: Vec<String>,
    }
    ok(&Out { status: true, backup_codes: codes })
}

/* ── A code ─────────────────────────────────────────────────────────────── */

/// A sign-in that waits for its code: the `two_factor` cookie and the row it names.
struct Challenge {
    cookie: String,
    user: User,
    until: At,
}

/// Who gives a code (`verifyTwoFactor`): somebody signed in, who is setting up, or somebody signing in.
enum Who {
    Signed(Box<Signed>),
    SigningIn(Box<Challenge>),
}

impl Who {
    fn user(&self) -> &User {
        match self {
            Who::Signed(signed) => &signed.user,
            Who::SigningIn(challenge) => &challenge.user,
        }
    }
}

async fn who(cx: &mut Cx) -> Result<Who, Stop> {
    if let Some(signed) = session::current(cx, true).await? {
        return Ok(Who::Signed(Box::new(signed)));
    }
    let cookie = cx.signed_cookie("two_factor").filter(|cookie| !cookie.is_empty()).ok_or_else(invalid_cookie)?;
    let row = verification::find(&cx.app, &cookie).await?.filter(|row| row.expires_at > At::now());
    let row = row.ok_or_else(invalid_cookie)?;
    let user = passwords::user_by_id(cx, &row.value).await?.ok_or_else(invalid_cookie)?;
    Ok(Who::SigningIn(Box::new(Challenge { cookie, user, until: row.expires_at })))
}

/// One of a challenge's five tries (`beginAttempt`). The count is taken away while a code is looked at, so that codes
/// at once cannot share a try; `keep` puts it back.
struct Attempt {
    identifier: String,
    count: u64,
    until: At,
}

impl Attempt {
    async fn keep(&self, cx: &Cx, count: u64) {
        if let Err(why) = verification::create(&cx.app, &self.identifier, &count.to_string(), self.until).await {
            crate::metrics::error("auth two-factor attempt", &format!("{why:?}"), None);
        }
    }
}

async fn begin_attempt(cx: &mut Cx, challenge: &Challenge) -> Result<Attempt, Stop> {
    let identifier = format!("2fa-attempts-{}", challenge.cookie);
    let row = verification::consume(&cx.app, &identifier).await.ok().flatten().ok_or_else(invalid_cookie)?;
    let text = js::trim(&row.value);
    let count = if text.is_empty() { 0 } else { text.parse().unwrap_or(MOST_ATTEMPTS) };
    if count >= MOST_ATTEMPTS {
        let ended = verification::consume(&cx.app, &challenge.cookie).await;
        cx.expire_cookie("two_factor");
        if ended.is_err() {
            let text = "Failed to invalidate two-factor challenge";
            return Err(refused(500, "FAILED_TO_INVALIDATE_TWO_FACTOR_CHALLENGE", text));
        }
        let text = "Too many attempts. Please request a new code.";
        return Err(refused(400, "TOO_MANY_ATTEMPTS_REQUEST_NEW_CODE", text));
    }
    Ok(Attempt { identifier, count, until: challenge.until })
}

#[derive(Serialize)]
struct Verified<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<&'a str>,
    user: UserRow<'a>,
}

/// "Trust this device": a cookie that names a row, signed for this member.
fn trust_signature(cx: &Cx, user_id: &str, identifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(cx.app.keys.hmac(format!("{user_id}!{identifier}").as_bytes()))
}

async fn trust(cx: &mut Cx, user_id: &str) -> Result<(), Stop> {
    let identifier = format!("trust-device-{}", random_of(ANY, 32));
    let signature = trust_signature(cx, user_id, &identifier);
    verification::create(&cx.app, &identifier, user_id, At::now().plus(TRUST_AGE / 86_400 * DAY)).await?;
    cx.set_signed_cookie("trust_device", &format!("{signature}!{identifier}"), Some(TRUST_AGE));
    Ok(())
}

/// `valid`: the code was right. Who was signing in gets their session, and the challenge is over.
async fn passed(cx: &mut Cx, who: &Who, trust_device: bool) -> Result<Reply, Stop> {
    let challenge = match who {
        // The session and the member as they were when the request began, also when the session was just replaced.
        Who::Signed(signed) => {
            return ok(&Verified { token: Some(&signed.session.token), user: UserRow::of(&signed.user) });
        }
        Who::SigningIn(challenge) => challenge,
    };
    let dont_remember = cx.signed_cookie("dont_remember").is_some_and(|value| !value.is_empty());
    let consumed = verification::consume(&cx.app, &challenge.cookie).await?;
    if consumed.is_none_or(|row| row.value != challenge.user.id) {
        cx.expire_cookie("two_factor");
        return Err(invalid_cookie());
    }
    let session = session::create(cx, &challenge.user.id, dont_remember).await?;
    session::set_cookies(cx, &session, &challenge.user, None)?;
    cx.expire_cookie("two_factor");
    if trust_device {
        trust(cx, &challenge.user.id).await?;
        cx.expire_cookie("dont_remember");
    }
    ok(&Verified { token: Some(&session.token), user: UserRow::of(&challenge.user) })
}

async fn verify_totp(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let code = checks.string(&cx.request, "code").to_owned();
    let trust_device = checks.optional_bool(&cx.request, "trustDevice") == Some(true);
    checks.done()?;

    let who = who(cx).await?;
    let kept = kept(cx, &who.user().id).await?.ok_or_else(totp_not_enabled)?;
    let attempt = match &who {
        Who::SigningIn(challenge) => {
            if kept.verified == Some(false) {
                return Err(totp_not_enabled());
            }
            assert_not_locked(cx, &kept).await?;
            Some(begin_attempt(cx, challenge).await?)
        }
        Who::Signed(_) => None,
    };
    let right = match totp_key(cx, &kept.secret).and_then(|key| totp_is(&key, &code, At::now())) {
        Ok(right) => right,
        Err(fail) => {
            if let Some(attempt) = &attempt {
                attempt.keep(cx, attempt.count).await;
            }
            return Err(fail.into());
        }
    };
    if !right {
        if let Some(attempt) = &attempt {
            attempt.keep(cx, attempt.count + 1).await;
            record_failure(cx, &kept).await?;
        }
        return Err(refused(401, "INVALID_CODE", "Invalid code"));
    }
    if attempt.is_some() {
        reset_failures(cx, &kept).await?;
    }
    // The first right code is what turns two steps on.
    if kept.verified != Some(true) {
        if who.user().two_factor_enabled != Some(true) {
            let Who::Signed(signed) = &who else {
                return Err(Fail::broke("no session to replace").into());
            };
            let user = set_enabled(cx, &signed.user.id, true).await?;
            replace_session(cx, &signed.session, &user).await?;
        }
        let sql = "update two_factor set verified = true where id = $1";
        cx.db.all("auth.twoFactor.verified", sql, &[&kept.id]).await?;
    }
    passed(cx, &who, trust_device).await
}

async fn verify_backup_code(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let code = checks.string(&cx.request, "code").to_owned();
    let disable_session = checks.optional_bool(&cx.request, "disableSession") == Some(true);
    let trust_device = checks.optional_bool(&cx.request, "trustDevice") == Some(true);
    checks.done()?;

    let who = who(cx).await?;
    let kept = kept(cx, &who.user().id)
        .await?
        .ok_or_else(|| refused(400, "BACKUP_CODES_NOT_ENABLED", "Backup codes aren't enabled"))?;
    let attempt = match &who {
        Who::SigningIn(challenge) => {
            assert_not_locked(cx, &kept).await?;
            Some(begin_attempt(cx, challenge).await?)
        }
        Who::Signed(_) => None,
    };
    let left = match without(cx, &kept.backup_codes, &code) {
        Ok(left) => left,
        Err(broke) => {
            if let Some(attempt) = &attempt {
                attempt.keep(cx, attempt.count).await;
            }
            return Err(broke);
        }
    };
    let Some(left) = left else {
        if let Some(attempt) = &attempt {
            attempt.keep(cx, attempt.count + 1).await;
            record_failure(cx, &kept).await?;
        }
        return Err(refused(401, "INVALID_BACKUP_CODE", "Invalid backup code"));
    };
    // Only over the codes that were read, so that one code given twice at once works once.
    let sealed = seal_codes(cx, &left)?;
    let sql = r#"update two_factor set "backupCodes" = $3 where id = $1 and "backupCodes" = $2 returning id"#;
    if cx.db.one("auth.twoFactor.spend", sql, &[&kept.id, &kept.backup_codes, &sealed]).await?.is_none() {
        return Err(super::wire::said(409, Some("Failed to verify backup code. Please try again."), None));
    }
    if attempt.is_some() {
        reset_failures(cx, &kept).await?;
    }
    if !disable_session {
        return passed(cx, &who, trust_device).await;
    }
    let token = match &who {
        Who::Signed(signed) => Some(signed.session.token.as_str()),
        Who::SigningIn(_) => None,
    };
    ok(&Verified { token, user: UserRow::of(who.user()) })
}

/* ── Behind the password ────────────────────────────────────────────────── */

/// The plugin's hook behind `/sign-in/email`, the one path of this site it stops: None when the password is enough.
/// A passkey, a provider and a mailed code do not come here.
pub async fn after_password(cx: &mut Cx, user: &User, session: &Session) -> Result<Option<Reply>, Stop> {
    if user.two_factor_enabled != Some(true) {
        return Ok(None);
    }
    let trusted = cx.signed_cookie("trust_device").filter(|value| !value.is_empty());
    if let Some(value) = &trusted {
        let mut parts = value.split('!');
        if let (Some(signature), Some(identifier)) = (parts.next(), parts.next())
            && !identifier.is_empty()
            && secrets::same(signature.as_bytes(), trust_signature(cx, &user.id, identifier).as_bytes())
            && verification::find(&cx.app, identifier)
                .await?
                .is_some_and(|row| row.value == user.id && row.expires_at > At::now())
        {
            // Thirty days from this sign-in, under a new name.
            verification::delete(&cx.app, identifier).await?;
            trust(cx, &user.id).await?;
            return Ok(None);
        }
        cx.expire_cookie("trust_device");
    }

    // The session the password made goes, and the browser gets no cookie of it (`deleteSessionCookie(ctx, true)`,
    // which leaves `dont_remember` for the session the code will make).
    cx.expire_cookie("session_token");
    cx.expire_cookie("session_data");
    let prefix = cx.cookie_name("");
    for known in cx.cookie_parts("session_data") {
        let short = known.strip_prefix(&prefix).unwrap_or(&known).to_owned();
        cx.set_cookie(&short, "", super::wire::CookieOptions { max_age: Some(0), http_only: true });
    }
    session::delete(&cx.app, &session.token).await?;
    cx.made.new_session = None;

    let identifier = format!("2fa-{}", random_of(ANY, 20));
    let until = At::now().plus(CHALLENGE_AGE * 1000);
    verification::create(&cx.app, &identifier, &user.id, until).await?;
    let kept = kept(cx, &user.id).await?;
    verification::create(&cx.app, &format!("2fa-attempts-{identifier}"), "0", until).await?;
    cx.set_signed_cookie("two_factor", &identifier, Some(CHALLENGE_AGE));

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Out {
        two_factor_redirect: bool,
        two_factor_methods: Vec<&'static str>,
    }
    let totp = kept.is_some_and(|kept| kept.verified != Some(false));
    ok(&Out { two_factor_redirect: true, two_factor_methods: totp.then_some("totp").into_iter().collect() }).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_those_of_the_rfc() {
        let secret = b"12345678901234567890";
        assert_eq!(hotp(secret, 0).unwrap(), "755224");
        assert_eq!(hotp(secret, 9).unwrap(), "520489");
        assert!(totp_is(secret, "287082", At(59_000)).unwrap());
        assert!(totp_is(secret, "287082", At(89_000)).unwrap());
        assert!(!totp_is(secret, "287082", At(120_000)).unwrap());
        assert!(!totp_is(secret, "", At(59_000)).unwrap());
    }

    #[test]
    fn a_secret_is_written_for_the_app() {
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        assert_eq!(from_base32("MZXW6YTBOI").unwrap(), b"foobar");
        assert!(from_base32("1").is_none());
        let link = otpauth(b"foobar", ISSUER, "a+b@c.de");
        assert_eq!(
            link,
            "otpauth://totp/RMH%20Studios:a%2Bb%40c.de?secret=MZXW6YTBOI&issuer=RMH+Studios&digits=6&period=30"
        );
    }
}
