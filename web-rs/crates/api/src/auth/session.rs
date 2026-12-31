//! Better Auth's sessions as its own endpoints make, read, extend and end them (`api/routes/session.mjs`,
//! `cookies/index.mjs`, `db/internal-adapter.mjs`). `crate::session` is how every other endpoint asks who is there; this
//! one also writes the cookies.

use std::net::{IpAddr, Ipv6Addr};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::header;
use serde::Serialize;

use super::wire::{CookieOptions, Cx, Stop, refused, said};
use crate::App;
use crate::db::Arg;
use crate::js::{self, At, DAY};
use crate::session::{COLUMNS, read};
pub use crate::session::{Session, User};

/// `session.expiresIn`, `updateAge`, `freshAge` and the cookie copy's `maxAge`, in seconds.
pub const EXPIRES_IN: i64 = 7 * 86_400;
const UPDATE_AGE: i64 = 86_400;
const FRESH_AGE: i64 = 86_400;
const COPY_AGE: i64 = 300;

/// A session and its member, as this request knows them.
#[derive(Clone, Debug)]
pub struct Signed {
    pub session: Session,
    pub user: User,
    /// Read from the copy in the cookie. Better Auth then writes the fields in another order.
    pub copied: bool,
}

/// The member as a row of the database is written out: the columns in the order of the schema.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRow<'a> {
    pub name: Option<&'a str>,
    pub email: Option<&'a str>,
    pub email_verified: Option<bool>,
    pub image: Option<&'a str>,
    pub created_at: At,
    pub updated_at: At,
    pub two_factor_enabled: Option<bool>,
    pub stripe_customer_id: Option<&'a str>,
    pub username: Option<&'a str>,
    pub handle: Option<&'a str>,
    pub is_admin: bool,
    pub is_verified: bool,
    pub banned_until: Option<At>,
    pub id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<&'a str>,
}

/// The member as the cookie's copy gives them back.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserCopy<'a> {
    pub id: &'a str,
    pub created_at: At,
    pub updated_at: At,
    pub email: Option<&'a str>,
    pub email_verified: Option<bool>,
    pub name: Option<&'a str>,
    pub image: Option<&'a str>,
    pub two_factor_enabled: Option<bool>,
    pub stripe_customer_id: Option<&'a str>,
    pub username: Option<&'a str>,
    pub handle: Option<&'a str>,
    pub is_admin: bool,
    pub is_verified: bool,
    pub banned_until: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow<'a> {
    pub expires_at: At,
    pub token: &'a str,
    pub created_at: At,
    pub updated_at: At,
    pub ip_address: Option<&'a str>,
    pub user_agent: Option<&'a str>,
    pub user_id: &'a str,
    pub id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCopy<'a> {
    pub id: &'a str,
    pub created_at: At,
    pub updated_at: At,
    pub user_id: &'a str,
    pub expires_at: At,
    pub token: &'a str,
    pub ip_address: Option<&'a str>,
    pub user_agent: Option<&'a str>,
}

impl<'a> UserRow<'a> {
    pub fn of(user: &'a User) -> Self {
        UserRow {
            name: user.name.as_deref(),
            email: user.email.as_deref(),
            email_verified: user.email_verified,
            image: user.image.as_deref(),
            created_at: user.created_at,
            updated_at: user.updated_at,
            two_factor_enabled: user.two_factor_enabled,
            stripe_customer_id: user.stripe_customer_id.as_deref(),
            username: user.username.as_deref(),
            handle: user.handle.as_deref(),
            is_admin: user.is_admin,
            is_verified: user.is_verified,
            banned_until: user.banned_until,
            id: &user.id,
            tier: None,
        }
    }
}

impl<'a> UserCopy<'a> {
    pub fn of(user: &'a User) -> Self {
        UserCopy {
            id: &user.id,
            created_at: user.created_at,
            updated_at: user.updated_at,
            email: user.email.as_deref(),
            email_verified: user.email_verified,
            name: user.name.as_deref(),
            image: user.image.as_deref(),
            two_factor_enabled: user.two_factor_enabled,
            stripe_customer_id: user.stripe_customer_id.as_deref(),
            username: user.username.as_deref(),
            handle: user.handle.as_deref(),
            is_admin: user.is_admin,
            is_verified: user.is_verified,
            banned_until: user.banned_until,
            tier: None,
        }
    }
}

impl<'a> SessionRow<'a> {
    pub fn of(session: &'a Session) -> Self {
        SessionRow {
            expires_at: session.expires_at,
            token: &session.token,
            created_at: session.created_at,
            updated_at: session.updated_at,
            ip_address: session.ip_address.as_deref(),
            user_agent: session.user_agent.as_deref(),
            user_id: &session.user_id,
            id: &session.id,
        }
    }
}

impl<'a> SessionCopy<'a> {
    pub fn of(session: &'a Session) -> Self {
        SessionCopy {
            id: &session.id,
            created_at: session.created_at,
            updated_at: session.updated_at,
            user_id: &session.user_id,
            expires_at: session.expires_at,
            token: &session.token,
            ip_address: session.ip_address.as_deref(),
            user_agent: session.user_agent.as_deref(),
        }
    }
}

/// `generateId(size)`: `a-z A-Z 0-9`, every one as likely as another.
pub fn random_id(size: usize) -> String {
    random_of(b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", size)
}

/// `size` characters of `of`, each as likely as another.
pub fn random_of(of: &[u8], size: usize) -> String {
    let most = 256 - 256 % of.len();
    let mut text = String::with_capacity(size);
    while text.len() < size {
        for byte in crate::id::random::<64>() {
            if usize::from(byte) < most && text.len() < size {
                text.push(char::from(of[usize::from(byte) % of.len()]));
            }
        }
    }
    text
}

/// `getIP` of Better Auth with this site's options (`lib/auth/client-ip.ts`): the rightmost hop of `x-forwarded-for`
/// that is not this machine, an IPv6 address cut to its /64. None when there is none to trust.
pub fn client_ip(forwarded: Option<&str>) -> Option<String> {
    let value = forwarded?;
    let hops: Vec<&str> = value.split(',').map(js::trim).filter(|hop| !hop.is_empty()).collect();
    for hop in hops.iter().rev() {
        let address: IpAddr = hop.parse().ok()?;
        let address = match address {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
            IpAddr::V4(_) => address,
        };
        match address {
            IpAddr::V4(v4) if v4.octets() == [127, 0, 0, 1] => continue,
            IpAddr::V6(v6) if v6 == Ipv6Addr::LOCALHOST => continue,
            IpAddr::V4(v4) => return Some(v4.to_string()),
            IpAddr::V6(v6) => {
                let groups = v6.segments();
                let text: Vec<String> = groups
                    .iter()
                    .enumerate()
                    .map(|(at, group)| format!("{:04x}", if at < 4 { *group } else { 0 }))
                    .collect();
                return Some(text.join(":"));
            }
        }
    }
    None
}

impl Cx {
    /// The address Better Auth writes on a session and counts its limits by.
    pub fn better_ip(&self) -> Option<String> {
        client_ip(self.request.header("x-forwarded-for").as_deref())
            .or_else(|| (!self.app.auth.production).then(|| "127.0.0.1".to_owned()))
    }
}

/// `internalAdapter.findSession`: the row of a token with its member, whether it is over or not.
pub async fn find(app: &App, token: &str) -> Result<Option<(Session, User)>, Stop> {
    let sql =
        format!(r#"select {COLUMNS} from session s join "user" u on u.id = s."userId" where s.token = $1 limit 1"#);
    let Some(row) = app.db.one("auth.session.find", &sql, &[&token]).await? else { return Ok(None) };
    Ok(Some(read(&row)?))
}

/// `internalAdapter.createSession`. What a sign-in does besides is the caller's: `hooks::session_created`.
pub async fn create(cx: &mut Cx, user_id: &str, dont_remember: bool) -> Result<Session, Stop> {
    let now = At::now();
    let session = Session {
        id: random_id(32),
        user_id: user_id.to_owned(),
        token: random_id(32),
        expires_at: now.plus(if dont_remember { DAY } else { EXPIRES_IN * 1000 }),
        created_at: now,
        updated_at: now,
        ip_address: Some(cx.better_ip().unwrap_or_default()),
        user_agent: Some(cx.request.header("user-agent").unwrap_or_default()),
    };
    let sql = r#"insert into session (id, "userId", token, "expiresAt", "ipAddress", "userAgent", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    cx.db
        .all(
            "auth.session.create",
            sql,
            &[
                &session.id,
                &session.user_id,
                &session.token,
                &session.expires_at,
                &session.ip_address,
                &session.user_agent,
                &session.created_at,
                &session.updated_at,
            ],
        )
        .await?;
    super::hooks::session_created(cx, &session);
    Ok(session)
}

/// What Better Auth's session hooks do when a session ends (the OAuth provider's back-channel logout): the app tokens it
/// issued are revoked, but for a refresh token that was given to live on (`offline_access`). Then the rows go.
/// `which`: a condition on `session`, with `$1`.
async fn end(app: &App, which: &str, value: &dyn Arg, now: At) -> Result<(), Stop> {
    let tx = app.db.begin().await?;
    end_in(&tx, which, value, now).await?;
    tx.commit().await?;
    Ok(())
}

/// The same within a transaction of the caller's.
async fn end_in(tx: &crate::db::Tx, which: &str, value: &dyn Arg, now: At) -> Result<(), Stop> {
    let ended = format!("select id from session where {which}");
    let sql =
        format!(r#"update oauth_access_token set revoked = $2 where revoked is null and "sessionId" in ({ended})"#);
    tx.all("auth.session.revokeAccess", &sql, &[value, &now]).await?;
    let sql = format!(
        r#"update oauth_refresh_token set revoked = $2
        where revoked is null and not ('offline_access' = any(scopes)) and "sessionId" in ({ended})"#
    );
    tx.all("auth.session.revokeRefresh", &sql, &[value, &now]).await?;
    tx.all("auth.session.delete", &format!("delete from session where {which}"), &[value]).await?;
    Ok(())
}

/// `internalAdapter.deleteSession`.
pub async fn delete(app: &App, token: &str) -> Result<(), Stop> {
    end(app, "token = $1", &token.to_owned(), At::now()).await
}

/// `internalAdapter.deleteUserSessions`.
pub async fn delete_all(app: &App, user_id: &str) -> Result<(), Stop> {
    end(app, r#""userId" = $1"#, &user_id.to_owned(), At::now()).await
}

/// `delete_all` as a part of a larger write.
pub async fn delete_all_in(tx: &crate::db::Tx, user_id: &str) -> Result<(), Stop> {
    end_in(tx, r#""userId" = $1"#, &user_id.to_owned(), At::now()).await
}

/// `setCookieCache`: the copy of the session in `session_data`, signed, in as many cookies as it needs.
pub fn set_copy(cx: &mut Cx, session: &Session, user: &User, copied: bool, dont_remember: bool) -> Result<(), Stop> {
    #[derive(Serialize)]
    #[serde(untagged)]
    enum Of<R, C> {
        Row(R),
        Copy(C),
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Data<'a, S, U> {
        session: &'a S,
        user: &'a U,
        updated_at: i64,
        version: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        expires_at: Option<i64>,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Envelope<'a, S, U> {
        session: Data<'a, S, U>,
        expires_at: i64,
        signature: String,
    }
    let now = At::now().0;
    let max_age = (!dont_remember).then_some(COPY_AGE);
    let expires_at = now + max_age.unwrap_or(60) * 1000;
    let (session_of, user_of) = if copied {
        (Of::Copy(SessionCopy::of(session)), Of::Copy(UserCopy::of(user)))
    } else {
        (Of::Row(SessionRow::of(session)), Of::Row(UserRow::of(user)))
    };
    let data = |expires_at| Data { session: &session_of, user: &user_of, updated_at: now, version: "1", expires_at };
    let signature = URL_SAFE_NO_PAD.encode(cx.app.keys.hmac(&js::stringify(&data(Some(expires_at)))?));
    let whole = js::stringify(&Envelope { session: data(None), expires_at, signature })?;
    let value = URL_SAFE_NO_PAD.encode(whole);

    // `sessionStore.chunk`: what the browser has under this name is taken away unless it is written anew.
    let name = cx.cookie_name("session_data");
    let secure = cx.app.auth.secure;
    let overhead = format!("{name}.99=; Max-Age={COPY_AGE}; Path=/; HttpOnly; SameSite=Lax").len()
        + if secure { "; Secure".len() } else { 0 }
        - if dont_remember { "; Max-Age=300".len() } else { 0 };
    let size = 4050 - overhead;
    let mut new: Vec<(String, &str)> = if value.len() <= size {
        vec![("session_data".to_owned(), value.as_str())]
    } else {
        value
            .as_bytes()
            .chunks(size)
            .enumerate()
            .map(|(at, part)| (format!("session_data.{at}"), std::str::from_utf8(part).unwrap_or_default()))
            .collect()
    };
    if new.len() > 100 {
        new.clear();
    }
    let had = cx.cookie_parts("session_data");
    let prefix = cx.cookie_name("");
    let mut writes: Vec<(String, &str, Option<i64>)> = Vec::new();
    for known in &had {
        let short = known.strip_prefix(&prefix).unwrap_or(known).to_owned();
        match new.iter().position(|(name, _)| *name == short) {
            Some(at) => {
                let (name, part) = new.remove(at);
                writes.push((name, part, max_age));
            }
            None => writes.push((short, "", Some(0))),
        }
    }
    writes.extend(new.into_iter().map(|(name, part)| (name, part, max_age)));
    for (short, part, max_age) in writes {
        cx.set_cookie(&short, part, CookieOptions { max_age, http_only: true });
    }
    Ok(())
}

/// `setSessionCookie`. `dont_remember`: what was asked, or None for what the browser already says.
pub fn set_cookies(cx: &mut Cx, session: &Session, user: &User, dont_remember: Option<bool>) -> Result<(), Stop> {
    set_cookies_for(cx, session, user, dont_remember, None)
}

fn set_cookies_for(
    cx: &mut Cx,
    session: &Session,
    user: &User,
    dont_remember: Option<bool>,
    max_age: Option<i64>,
) -> Result<(), Stop> {
    let said = cx.signed_cookie("dont_remember").is_some_and(|value| !value.is_empty());
    let dont = dont_remember.unwrap_or(said);
    let age = max_age.or_else(|| (!dont).then_some(EXPIRES_IN));
    cx.set_signed_cookie("session_token", &session.token, age);
    if dont {
        cx.set_signed_cookie("dont_remember", "true", None);
    } else if said {
        cx.expire_cookie("dont_remember");
    }
    set_copy(cx, session, user, false, dont)?;
    cx.made.new_session = Some(Signed { session: session.clone(), user: user.clone(), copied: false });
    Ok(())
}

/// `deleteSessionCookie`.
pub fn delete_cookies(cx: &mut Cx) {
    cx.expire_cookie("session_token");
    cx.expire_cookie("session_data");
    let prefix = cx.cookie_name("");
    for known in cx.cookie_parts("session_data") {
        let short = known.strip_prefix(&prefix).unwrap_or(&known).to_owned();
        cx.set_cookie(&short, "", CookieOptions { max_age: Some(0), http_only: true });
    }
    cx.expire_cookie("dont_remember");
}

/// What `get-session` is asked for.
#[derive(Clone, Copy, Default)]
pub struct Ask {
    pub disable_cookie_cache: bool,
    pub disable_refresh: bool,
}

/// The body of `get-session`, with what it does to the cookies and the row on the way.
pub async fn get(cx: &mut Cx, ask: Ask) -> Result<Option<Signed>, Stop> {
    let Some(token) = cx.signed_cookie("session_token").filter(|token| !token.is_empty()) else { return Ok(None) };
    let data = cx.cookies().whole(&cx.cookie_name("session_data")).filter(|data| !data.is_empty());
    let now = At::now();
    if !ask.disable_cookie_cache && data.is_some() {
        match cx.app.keys.copy(cx.cookies(), &token, now) {
            Some((session, user)) => return Ok(Some(Signed { session, user, copied: true })),
            None => cx.expire_cookie("session_data"),
        }
    }
    let dont_remember = cx.signed_cookie("dont_remember").is_some_and(|value| !value.is_empty());
    let found = find(&cx.app, &token).await?;
    let Some((session, user)) = found.clone().filter(|(session, _)| session.expires_at >= At::now()) else {
        delete_cookies(cx);
        if found.is_some() {
            delete(&cx.app, &token).await?;
        }
        return Ok(None);
    };
    let signed = |session| Ok(Some(Signed { session, user: user.clone(), copied: false }));
    if dont_remember || ask.disable_refresh {
        return signed(session);
    }
    let due = session.expires_at.0 - EXPIRES_IN * 1000 + UPDATE_AGE * 1000 <= At::now().0;
    if due {
        let now = At::now();
        let until = now.plus(EXPIRES_IN * 1000);
        let sql = r#"update session set "expiresAt" = $2, "updatedAt" = $3 where token = $1 returning id"#;
        if cx.db.one("auth.session.extend", sql, &[&token, &until, &now]).await?.is_none() {
            delete_cookies(cx);
            return Err(refused(401, "FAILED_TO_GET_SESSION", "Failed to get session"));
        }
        let session = Session { expires_at: until, updated_at: now, ..session };
        set_cookies_for(cx, &session, &user, Some(false), Some(EXPIRES_IN))?;
        return signed(session);
    }
    set_copy(cx, &session, &user, false, dont_remember)?;
    signed(session)
}

/// `getSessionFromCtx`: read once for a request. A session that could not be read is none, as Node catches the error.
pub async fn current(cx: &mut Cx, fresh_from_row: bool) -> Result<Option<Signed>, Stop> {
    if fresh_from_row {
        cx.session = None;
    }
    if let Some(known) = &cx.session {
        return Ok(Some(known.clone()));
    }
    let ask = Ask {
        disable_cookie_cache: fresh_from_row || cx.request.query("disableCookieCache").is_some_and(|v| !v.is_empty()),
        disable_refresh: cx.request.query("disableRefresh").is_some_and(|v| !v.is_empty()),
    };
    let found = match get(cx, ask).await {
        Ok(found) => found,
        Err(Stop::Broke(fail)) => {
            crate::metrics::error("auth getSession", &format!("{fail:?}"), None);
            None
        }
        Err(Stop::Said(_)) => None,
    };
    cx.session = found.clone();
    Ok(found)
}

/// `new APIError('UNAUTHORIZED', { message: 'Unauthorized', code: 'UNAUTHORIZED' })`.
pub fn unauthorized() -> Stop {
    said(401, Some("Unauthorized"), Some("UNAUTHORIZED"))
}

/// `sessionMiddleware`: the copy in the cookie will do.
pub async fn required(cx: &mut Cx) -> Result<Signed, Stop> {
    current(cx, false).await?.ok_or_else(unauthorized)
}

/// `sensitiveSessionMiddleware`: the row is asked.
pub async fn required_from_row(cx: &mut Cx) -> Result<Signed, Stop> {
    current(cx, true).await?.ok_or_else(unauthorized)
}

/// `freshSessionMiddleware`: made in the last day.
pub async fn required_fresh(cx: &mut Cx) -> Result<Signed, Stop> {
    let signed = required(cx).await?;
    if At::now().0 - signed.session.created_at.0 >= FRESH_AGE * 1000 {
        return Err(refused(403, "SESSION_NOT_FRESH", "Session is not fresh"));
    }
    Ok(signed)
}

/// `get-session`'s own headers.
pub fn not_to_be_kept(cx: &mut Cx) {
    cx.set_header(header::CACHE_CONTROL, "no-store");
    cx.set_header(header::PRAGMA, "no-cache");
}
