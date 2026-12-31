//! What the site does beside Better Auth (`databaseHooks` and `hooks` of `lib/auth.ts`): the security log, the handle of
//! a new member, what a sign-in sets off.

use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use super::deletion;
use super::effects::{self, Change};
use super::secrets::hex;
use super::session::{Session, Signed, find};
use super::wire::Cx;
use crate::App;
use crate::client_ip::client_ip;
use crate::js::{self, At};

/// What a handler made of its request.
#[derive(Default)]
pub struct Made {
    /// The session a cookie was set for (`ctx.context.newSession`).
    pub new_session: Option<Signed>,
    /// An app's request to sign in that this request carried (`provider::before`, or a social sign-in's state).
    pub oauth: Option<super::provider::Carried>,
}

/// Work that goes on beside the answer.
pub fn beside(work: impl Future<Output = ()> + Send + 'static) {
    crate::WORK.spawn(work);
}

/* ── The device ─────────────────────────────────────────────────────────── */

/// `deviceFingerprint`: "Chrome on macOS", or less.
pub fn device(user_agent: Option<&str>) -> String {
    const UNKNOWN: &str = "Unknown device";
    let Some(agent) = user_agent else { return UNKNOWN.to_owned() };
    let agent: String = agent.chars().map(|c| if c <= '\u{1f}' || c == '\u{7f}' { ' ' } else { c }).collect();
    let agent = agent.split(js::is_space).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ").to_lowercase();
    if agent.is_empty() {
        return UNKNOWN.to_owned();
    }
    // `\b` of the patterns: what stands before is no letter, digit or `_`.
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let found = |name: &str, then: &str, whole: bool| {
        agent.match_indices(name).any(|(at, _)| {
            let rest = &agent[at + name.len()..];
            !word(agent[..at].chars().next_back())
                && if whole { !word(rest.chars().next()) } else { rest.starts_with(|c| then.contains(c)) }
        })
    };
    let slash = |name: &str| found(name, "/", false);
    let browser = if ["edg", "edga", "edgios", "edge"].iter().any(|name| slash(name)) {
        Some("Edge")
    } else if slash("opr") || ["opera", "operagx", "operamini"].iter().any(|name| found(name, "/ ", false)) {
        Some("Opera")
    } else if slash("samsungbrowser") {
        Some("Samsung Internet")
    } else if slash("vivaldi") {
        Some("Vivaldi")
    } else if slash("brave") {
        Some("Brave")
    } else if slash("duckduckgo") {
        Some("DuckDuckGo")
    } else if slash("firefox") || slash("fxios") {
        Some("Firefox")
    } else if slash("crios") || slash("chrome") || slash("chromium") {
        Some("Chrome")
    } else if slash("safari") {
        Some("Safari")
    } else {
        None
    };
    let platforms: [(&[&str], &str); 7] = [
        (&["iphone"], "iPhone"),
        (&["ipad"], "iPad"),
        (&["android"], "Android"),
        (&["cros"], "ChromeOS"),
        (&["windows"], "Windows"),
        (&["mac os x", "macintosh"], "macOS"),
        (&["linux", "x11"], "Linux"),
    ];
    let platform =
        platforms.iter().find(|(names, _)| names.iter().any(|name| found(name, "", true))).map(|(_, label)| *label);
    match (browser, platform) {
        (Some(browser), Some(platform)) => format!("{browser} on {platform}"),
        (Some(one), None) | (None, Some(one)) => one.to_owned(),
        (None, None) => UNKNOWN.to_owned(),
    }
}

/// `hashIp` (`lib/hash-ip.server.ts`).
pub fn hash_ip(app: &App, ip: &str) -> String {
    let mac = |key: &[u8], text: &[u8]| {
        Hmac::<Sha256>::new_from_slice(key)
            .map(|mac| mac.chain_update(text).finalize().into_bytes().to_vec())
            .unwrap_or_default()
    };
    hex(&mac(&mac(app.auth.ip_secret.as_bytes(), b"rmh-ip-hash-v1"), ip.as_bytes()))
}

/// What a request tells of who sent it, as the log and the session list keep it.
#[derive(Clone, Debug)]
pub struct From {
    pub device: String,
    pub ip_hash: String,
}

impl Cx {
    pub fn sender(&self) -> From {
        From {
            device: device(self.request.header("user-agent").as_deref()),
            ip_hash: hash_ip(&self.app, &client_ip(&self.request.headers, self.app.trusted_hops)),
        }
    }
}

/* ── The security log ───────────────────────────────────────────────────── */

/// One row of `security_event`.
pub struct Event {
    pub user_id: String,
    pub kind: &'static str,
    pub from: Option<From>,
    pub session_id: Option<String>,
    /// JSON, already in the form `sanitizeDetail` gives it.
    pub detail: Option<String>,
}

/// `recordSecurityEvent`: it never fails the request.
pub async fn record(app: &App, event: Event) {
    let cut = |text: &str, most: usize| js::head(text, most).to_owned();
    let device = event.from.as_ref().map(|from| cut(&from.device, 80));
    let ip_hash = event.from.as_ref().map(|from| from.ip_hash.clone());
    let session = event.session_id.as_deref().map(|id| cut(id, 64));
    let sql = r#"insert into security_event ("userId", kind, device, "ipHash", "sessionId", detail)
        values ($1, $2, $3, $4, $5, $6::text::jsonb) returning 1"#;
    let done = app
        .db
        .one(
            "auth.securityEvent",
            sql,
            &[&event.user_id, &event.kind.to_owned(), &device, &ip_hash, &session, &event.detail],
        )
        .await;
    if let Err(fail) = done {
        eprintln!("[security-log] could not record an event: {fail:?}");
    }
}

/// The event of a path of its own (`AUTH_PATH_EVENTS`).
pub fn event_of(path: &str) -> Option<&'static str> {
    Some(match path {
        "/sign-out" => "sign_out",
        "/revoke-session" => "session_revoked",
        "/revoke-sessions" | "/revoke-other-sessions" => "other_sessions_revoked",
        "/change-password" => "password_changed",
        "/change-email" => "email_changed",
        "/passkey/verify-registration" => "passkey_added",
        "/passkey/delete-passkey" => "passkey_removed",
        "/two-factor/verify-totp" => "two_factor_enabled",
        "/two-factor/disable" => "two_factor_disabled",
        "/two-factor/generate-backup-codes" => "backup_codes_regenerated",
        _ => return None,
    })
}

/// The events that the account is also told of (`NOTIFIED_EVENTS`).
fn notice_of(kind: &str) -> Option<Change> {
    Some(match kind {
        "passkey_added" => Change::PasskeyAdded,
        "passkey_removed" => Change::PasskeyRemoved,
        "password_changed" => Change::PasswordChanged,
        "two_factor_enabled" => Change::TwoFactorEnabled,
        "two_factor_disabled" => Change::TwoFactorDisabled,
        "backup_codes_regenerated" => Change::BackupCodesRegenerated,
        _ => return None,
    })
}

/// Who acts, found before the handler ends the session (`captureSecurityActor`).
pub struct Actor {
    pub user_id: String,
    pub session_id: String,
    /// `/revoke-session`: the session being ended, and its device.
    revoked: Option<(String, Option<String>)>,
}

pub async fn actor(cx: &Cx) -> Option<Actor> {
    event_of(&cx.request.path)?;
    let token = cx.signed_cookie("session_token")?;
    let (session, user) = find(&cx.app, &token).await.ok()??;
    let mut actor = Actor { user_id: user.id, session_id: session.id, revoked: None };
    if cx.request.path == "/revoke-session"
        && let Some(target) = cx.request.text("token")
        && let Ok(Some((target, _))) = find(&cx.app, target).await
        && target.user_id == actor.user_id
    {
        let sql = r#"select "deviceFp" from session where id = $1"#;
        let device = cx.db.one("auth.session.device", sql, &[&target.id]).await.ok().flatten();
        actor.revoked = Some((target.id, device.and_then(|row| row.try_get(0).ok())));
    }
    Some(actor)
}

/// `recordSecurityAfter`, once the handler has succeeded.
pub fn succeeded(cx: &Cx, actor: Actor) {
    let Some(kind) = event_of(&cx.request.path) else { return };
    let mut from = cx.sender();
    let mut session_id = actor.session_id;
    if cx.request.path == "/revoke-session" {
        // A token that is not the caller's ends nothing and so records nothing.
        let Some((id, device)) = actor.revoked else { return };
        session_id = id;
        // The other session's own label, or, with none, this request's (`input.device ?? null` then asks the request).
        if let Some(device) = device {
            from.device = device;
        }
    }
    let app: Arc<App> = cx.app.clone();
    let user_id = actor.user_id;
    beside(async move {
        let event =
            Event { user_id: user_id.clone(), kind, from: Some(from), session_id: Some(session_id), detail: None };
        record(&app, event).await;
        if let Some(change) = notice_of(kind) {
            effects::sign_in_changed(&app, &user_id, change).await;
        }
    });
}

/* ── A new session ──────────────────────────────────────────────────────── */

/// `databaseHooks.session.create.after`: whether this new session is a sign-in. A password waits for the code step
/// (the handler calls `signed_in` itself), and turning two steps on or off replaces a session without one.
pub fn session_created(cx: &mut Cx, session: &Session) {
    let path = cx.request.path.as_str();
    let not_one = matches!(path, "/sign-in/email" | "/two-factor/enable" | "/two-factor/disable");
    // A code entered by somebody signed in sets two steps up; it signs nobody in.
    let set_up = matches!(path, "/two-factor/verify-totp" | "/two-factor/verify-backup-code") && cx.session.is_some();
    if !not_one && !set_up {
        signed_in(cx, session);
    }
}

/// `onSignedIn`: the alert for a new device and its row in the log, and a deletion that is waiting is called off.
pub fn signed_in(cx: &Cx, session: &Session) {
    let app = cx.app.clone();
    let from = cx.sender();
    let header = |name| cx.request.header(name);
    let locale = effects::locale_of(header("cookie").as_deref(), header("accept-language").as_deref());
    let (session_id, user_id) = (session.id.clone(), session.user_id.clone());
    beside(async move {
        let alerted = alert(&app, &session_id, &user_id, &from, locale).await.unwrap_or_else(|why| {
            eprintln!("[session-alert] failed: {why:?}");
            false
        });
        let kind = if alerted { "sign_in_new_device" } else { "sign_in" };
        let event = Event {
            user_id: user_id.clone(),
            kind,
            from: Some(from.clone()),
            session_id: Some(session_id),
            detail: None,
        };
        record(&app, event).await;
        if let Err(why) = cancel_deletion(&app, &user_id).await {
            eprintln!("[auth] deletion cancel failed: {why:?}");
        }
    });
}

/// `onSessionCreated`. True when the account was warned.
async fn alert(
    app: &Arc<App>,
    session_id: &str,
    user_id: &str,
    from: &From,
    locale: &str,
) -> Result<bool, crate::fail::Fail> {
    let (id, member) = (session_id.to_owned(), user_id.to_owned());
    let sql = r#"select 1 from session where "userId" = $1 and "deviceFp" = $2 and id <> $3 limit 1"#;
    let known = app.db.one("auth.alert.known", sql, &[&member, &from.device, &id]).await?.is_some();
    let now = At::now();
    let mut alerting = false;
    if !known {
        let sql = r#"select "createdAt" from "user" where id = $1"#;
        if let Some(row) = app.db.one("auth.alert.user", sql, &[&member]).await? {
            let created: At = row.try_get(0)?;
            let sql = r#"select 1 from session where "userId" = $1 and id <> $2 limit 1"#;
            // A new account's first session is the sign-up and not a strange device.
            alerting = now.0 - created.0 >= 5 * 60 * 1000
                || app.db.one("auth.alert.any", sql, &[&member, &id]).await?.is_some();
        }
    }
    let alerted_at = alerting.then_some(now);
    let sql = r#"update session set "deviceFp" = $2, "ipHash" = $3, "alertedAt" = coalesce($4, "alertedAt"),
        "updatedAt" = $5 where id = $1 returning 1"#;
    app.db.one("auth.alert.stamp", sql, &[&id, &from.device, &from.ip_hash, &alerted_at, &now]).await?;
    if alerting {
        effects::new_device(app, user_id, session_id, &from.device, locale).await;
    }
    Ok(alerting)
}

/// `cancelDeletion`. A hold left behind with nothing pending (a restore that failed, or a request that never got its
/// date) is retried at every sign-in.
async fn cancel_deletion(app: &Arc<App>, user_id: &str) -> Result<(), crate::fail::Fail> {
    let member = user_id.to_owned();
    let sql = r#"select "deletionScheduledAt" is not null, "banReason" is not distinct from 'account_deleted'
        from "user" where id = $1"#;
    let Some(row) = app.db.one("auth.deletion.pending", sql, &[&member]).await? else { return Ok(()) };
    let (pending, deleted): (bool, bool) = (row.try_get(0)?, row.try_get(1)?);
    if deleted {
        return Ok(());
    }
    if pending {
        // Conditional: a finalisation racing this sign-in has already cleared the date.
        let sql = r#"update "user" set "deletionScheduledAt" = null, "updatedAt" = $2
            where id = $1 and "deletionScheduledAt" is not null and "banReason" is distinct from 'account_deleted'
            returning 1"#;
        if app.db.one("auth.deletion.cancel", sql, &[&member, &At::now()]).await?.is_none() {
            return Ok(());
        }
        let event = Event { user_id: member, kind: "deletion_cancelled", from: None, session_id: None, detail: None };
        record(app, event).await;
        app.cache.drop_key("leaderboard:hidden-users").await;
    }
    // The sign-in does not fail on this; the hold stays until a restore succeeds.
    if let Err(why) = deletion::restore(app, user_id).await {
        eprintln!("[account] restore after cancel failed: {why:?}");
    }
    Ok(())
}

/* ── A new member ───────────────────────────────────────────────────────── */

const HANDLE_BASE_MAX: usize = 15;
const RESERVED: [&str; 34] = [
    "admin",
    "api",
    "auth",
    "login",
    "signup",
    "register",
    "settings",
    "profile",
    "post",
    "messages",
    "notifications",
    "search",
    "explore",
    "help",
    "about",
    "terms",
    "privacy",
    "support",
    "feedback",
    "rmh",
    "rmhstudios",
    "mod",
    "moderator",
    "system",
    "null",
    "undefined",
    "home",
    "feed",
    "builds",
    "games",
    "blog",
    "research",
    "news",
    "rmhstudios",
];

/// `deriveHandleBase`.
pub fn handle_base(source: &str) -> String {
    const ACCENTS: &str = "àáâãäåèéêëìíîïòóôõöùúûüýÿñçß";
    const FOLDED: &[u8] = b"aaaaaaeeeeiiiiooooouuuuyyncs";
    let mut base = String::new();
    for c in source.to_lowercase().chars() {
        let folded = match c {
            '\u{c0}'..='\u{24f}' => ACCENTS.chars().position(|a| a == c).map_or('_', |at| char::from(FOLDED[at])),
            'a'..='z' | '0'..='9' | '_' => c,
            // Two code units in JavaScript, two underscores, and runs are collapsed anyway.
            _ => '_',
        };
        if !(folded == '_' && base.ends_with('_')) {
            base.push(folded);
        }
    }
    let mut base = base.trim_matches('_').to_owned();
    if !base.starts_with(|c: char| c.is_ascii_lowercase()) {
        base.insert(0, 'u');
    }
    base.truncate(HANDLE_BASE_MAX);
    base.trim_end_matches('_').to_owned()
}

fn valid_handle(handle: &str) -> bool {
    (3..=20).contains(&handle.len())
        && handle.starts_with(|c: char| c.is_ascii_lowercase())
        && handle.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && !RESERVED.contains(&handle)
}

/// `databaseHooks.user.create.after`: a handle from the name. Signing up matters more than the handle, so nothing here
/// fails the request. The answer is the handle it was given.
pub async fn give_handle(app: &App, user_id: &str, source: &str) -> Option<String> {
    let base = handle_base(source);
    let free = async |handle: &str| {
        let sql = r#"select 1 from "user" where handle = $1"#;
        app.db.one("auth.handle.taken", sql, &[&handle.to_owned()]).await.map(|row| row.is_none())
    };
    let mut handle = None;
    if valid_handle(&base) && free(&base).await.ok()? {
        handle = Some(base.clone());
    }
    for _ in 0..10 {
        if handle.is_some() {
            break;
        }
        let number = 1000 + u32::from_le_bytes(crate::id::random::<4>()) % 9000;
        let candidate = format!("{base}_{number}");
        if valid_handle(&candidate) && free(&candidate).await.ok()? {
            handle = Some(candidate);
        }
    }
    let handle = match handle {
        Some(handle) => handle,
        None => format!("u{}", crate::id::hex::<10>())[..20].to_owned(),
    };
    let sql = r#"update "user" set handle = $2, "updatedAt" = $3 where id = $1 returning 1"#;
    if let Err(fail) = app.db.one("auth.handle.give", sql, &[&user_id.to_owned(), &handle, &At::now()]).await {
        eprintln!("[auth] auto-handle assignment failed: {fail:?}");
        return None;
    }
    app.cache.drop_key(&format!("{{profile-miss}}:{handle}")).await;
    Some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_named_as_node_names_it() {
        let chrome = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/141 Safari/537.36";
        assert_eq!(device(Some(chrome)), "Chrome on macOS");
        let ios = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605 CriOS/141 Safari/604";
        assert_eq!(device(Some(ios)), "Chrome on iPhone");
        assert_eq!(device(Some("Mozilla/5.0 (Windows NT 10.0) Edg/1 Chrome/1 Safari/1")), "Edge on Windows");
        assert_eq!(device(Some("curl/8.5.0")), "Unknown device");
        assert_eq!(device(None), "Unknown device");
    }

    #[test]
    fn a_handle_comes_from_a_name_as_node_derives_it() {
        assert_eq!(handle_base("Probe One"), "probe_one");
        assert_eq!(handle_base("  José  Ünal!! "), "jose_unal");
        assert_eq!(handle_base("123"), "u123");
        assert_eq!(handle_base(""), "u");
        assert_eq!(handle_base("abcdefghijklmn opq"), "abcdefghijklmn");
    }
}
