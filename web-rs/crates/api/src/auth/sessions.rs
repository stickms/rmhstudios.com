//! `get-session`, the list of a member's sessions, ending them, and `sign-out`.

use serde::Serialize;

use super::session::{self, Ask, SessionCopy, SessionRow, UserCopy, UserRow};
use super::wire::{Checks, Cx, Stop, ok};
use super::{Route, route};
use crate::db::Arg;
use crate::entitle;
use crate::js::At;
use crate::reply::Reply;
use crate::session::Session;

pub fn routes() -> Vec<Route> {
    vec![
        route!(GET, "/get-session", get_session).ready(),
        route!(GET, "/list-sessions", list_sessions).ready(),
        route!(POST, "/revoke-session", revoke_session).ready(),
        route!(POST, "/revoke-sessions", revoke_sessions).ready(),
        route!(POST, "/revoke-other-sessions", revoke_other_sessions).ready(),
        route!(POST, "/sign-out", sign_out).ready(),
    ]
}

/// `getSession` with `customSession` of `lib/auth.ts`: the member with their plan, then the session.
async fn get_session(cx: &mut Cx) -> Result<Reply, Stop> {
    session::not_to_be_kept(cx);
    let ask = Ask {
        disable_cookie_cache: cx.request.query("disableCookieCache").is_some_and(|value| !value.is_empty()),
        disable_refresh: cx.request.query("disableRefresh").is_some_and(|value| !value.is_empty()),
    };
    let Some(signed) = session::get(cx, ask).await? else { return ok(&()) };
    let tier = match entitle::tier(&cx.app, &signed.user.id).await? {
        entitle::Tier::Pro => "pro",
        entitle::Tier::Starter => "starter",
        _ => "free",
    };
    #[derive(Serialize)]
    struct Both<U, S> {
        user: U,
        session: S,
    }
    if signed.copied {
        let user = UserCopy { tier: Some(tier), ..UserCopy::of(&signed.user) };
        ok(&Both { user, session: SessionCopy::of(&signed.session) })
    } else {
        let user = UserRow { tier: Some(tier), ..UserRow::of(&signed.user) };
        ok(&Both { user, session: SessionRow::of(&signed.session) })
    }
}

/// A member's sessions that are not over. Node's order is the database's, so none is added here.
async fn open_sessions(cx: &Cx, user_id: &str) -> Result<Vec<Session>, Stop> {
    let sql = r#"select id, "userId", token, "expiresAt", "createdAt", "updatedAt", "ipAddress", "userAgent"
        from session where "userId" = $1 and "expiresAt" > $2 limit 100"#;
    let now = At::now();
    let member: &dyn Arg = &user_id.to_owned();
    let rows = cx.db.all("auth.sessions.list", sql, &[member, &now]).await?;
    let mut all = Vec::with_capacity(rows.len());
    for row in rows {
        all.push(Session {
            id: row.try_get(0)?,
            user_id: row.try_get(1)?,
            token: row.try_get(2)?,
            expires_at: row.try_get(3)?,
            created_at: row.try_get(4)?,
            updated_at: row.try_get(5)?,
            ip_address: row.try_get(6)?,
            user_agent: row.try_get(7)?,
        });
    }
    Ok(all)
}

async fn list_sessions(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::required_fresh(cx).await?;
    let all = open_sessions(cx, &signed.user.id).await?;
    ok(&all.iter().map(SessionRow::of).collect::<Vec<_>>())
}

#[derive(Serialize)]
struct Status {
    status: bool,
}

/// Ends one session, if it is the caller's. A token that is nobody's, or another's, is answered the same.
async fn revoke_session(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    let token = checks.string(&cx.request, "token").to_owned();
    checks.done()?;
    let signed = session::required_from_row(cx).await?;
    if session::find(&cx.app, &token).await?.is_some_and(|(session, _)| session.user_id == signed.user.id) {
        session::delete(&cx.app, &token).await?;
    }
    if token == signed.session.token {
        session::delete_cookies(cx);
    }
    ok(&Status { status: true })
}

async fn revoke_sessions(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::required_from_row(cx).await?;
    session::delete_all(&cx.app, &signed.user.id).await?;
    session::delete_cookies(cx);
    ok(&Status { status: true })
}

async fn revoke_other_sessions(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::required_from_row(cx).await?;
    for other in open_sessions(cx, &signed.user.id).await? {
        if other.token != signed.session.token {
            session::delete(&cx.app, &other.token).await?;
        }
    }
    ok(&Status { status: true })
}

async fn sign_out(cx: &mut Cx) -> Result<Reply, Stop> {
    // `signOutBodySchema.optional()`: no body, or an object of these.
    if cx.request.body.is_some() {
        let mut checks = Checks::object(&cx.request)?;
        checks.optional_string(&cx.request, "callbackURL");
        checks.optional_bool(&cx.request, "disableRedirect");
        checks.optional_string(&cx.request, "state");
        checks.done()?;
    }
    if let Some(token) = cx.signed_cookie("session_token")
        && !token.is_empty()
        && let Err(why) = session::delete(&cx.app, &token).await
    {
        crate::metrics::error("auth sign-out", &format!("{why:?}"), None);
    }
    session::delete_cookies(cx);
    #[derive(Serialize)]
    struct Out {
        success: bool,
    }
    ok(&Out { success: true })
}
