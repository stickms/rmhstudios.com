//! Joining an empty account to one that is already there: the endpoints of `lib/auth/consolidation.server.ts`, with the
//! rules of `merge-rules.ts` and the look for history of `account-history.server.ts`. The recent sign-in that `start`
//! needs is checked with the other such paths (`auth::NEEDS_RECENT`).

use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::sync::OnceCell;

use super::effects::{self, Change};
use super::session::{self, Signed};
use super::wire::{self, Cx, Stop, ok};
use super::{RECENT_MS, Route, hooks, route, secrets};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub fn routes() -> Vec<Route> {
    vec![
        route!(GET, "/account-merge/eligibility", eligibility).ready(),
        route!(POST, "/account-merge/start", start).ready(),
        route!(GET, "/account-merge/pending", pending).ready(),
        route!(POST, "/account-merge/confirm", confirm).ready(),
        route!(POST, "/account-merge/cancel", cancel).ready(),
    ]
}

/// How long a started merge stays open, in seconds.
const TTL: i64 = 15 * 60;
const PREFIX: &str = "account-merge:";
const COOKIE: &str = "account_merge";

/* ── History ────────────────────────────────────────────────────────────── */

/// Tables a new account has rows in without doing anything, or that the merge itself handles
/// (`EMPTY_ACCOUNT_ALLOWED_TABLES`).
const ALLOWED: [&str; 4] = ["account", "passkey", "session", "security_event"];

/// A column that points at `user(id)`: quoted as the catalogue quotes it, and the table's bare name.
struct Reference {
    table: String,
    column: String,
    name: String,
}

/// Every single-column foreign key to `user(id)`, the indexed ones first. Read once: the schema changes only with a
/// deploy.
async fn references(cx: &Cx) -> Result<&'static [Reference], Fail> {
    static ALL: OnceCell<Vec<Reference>> = OnceCell::const_new();
    let all = ALL.get_or_try_init(|| async {
        let sql = r#"select quote_ident(ns.nspname) || '.' || quote_ident(cl.relname), quote_ident(att.attname),
                cl.relname::text,
                exists (select 1 from pg_index ix where ix.indrelid = con.conrelid and ix.indkey[0] = con.conkey[1])
                    as indexed
            from pg_constraint con
            join pg_class cl on cl.oid = con.conrelid
            join pg_namespace ns on ns.oid = cl.relnamespace
            join pg_attribute att on att.attrelid = con.conrelid and att.attnum = con.conkey[1]
            where con.contype = 'f' and con.confrelid = 'public."user"'::regclass and array_length(con.conkey, 1) = 1
            order by 4 desc, 1, 2"#;
        let rows = cx.db.all("auth.merge.references", sql, &[]).await?;
        rows.iter()
            .map(|row| Ok(Reference { table: row.try_get(0)?, column: row.try_get(1)?, name: row.try_get(2)? }))
            .collect::<Result<Vec<_>, Fail>>()
    });
    Ok(all.await?)
}

/// `findAccountHistory`: whether a table outside the allowlist holds a row of this member. An error is the caller's to
/// take as "has history".
async fn has_history(cx: &Cx, user_id: &str) -> Result<bool, Fail> {
    let looks: Vec<String> = references(cx)
        .await?
        .iter()
        .filter(|reference| !ALLOWED.contains(&reference.name.as_str()))
        .enumerate()
        .map(|(at, Reference { table, column, .. })| {
            format!("select {at} as i where exists (select 1 from {table} where {column} = $1)")
        })
        .collect();
    if looks.is_empty() {
        return Ok(false);
    }
    let sql = format!("select i from ({}) as hit limit 1", looks.join(" union all "));
    let tx = cx.db.begin().await?;
    tx.all("auth.merge.timeout", "set local statement_timeout = 5000", &[]).await?;
    let found = tx.one("auth.merge.history", &sql, &[&user_id.to_owned()]).await?.is_some();
    tx.commit().await?;
    Ok(found)
}

/// Why an account may not be merged away, or the sign-ins that would move (`mergeEligibility`).
async fn eligibility_of(cx: &Cx, user_id: &str) -> Result<Result<Vec<String>, &'static str>, Stop> {
    let methods = methods_of(cx, user_id).await?;
    let history = has_history(cx, user_id).await;
    if methods.is_empty() {
        return Ok(Err("no_movable_method"));
    }
    Ok(match history {
        Ok(false) => Ok(methods),
        Ok(true) => Err("has_history"),
        Err(fail) => {
            eprintln!("[auth] account history check failed: {fail:?}");
            Err("history_unknown")
        }
    })
}

/// The sign-ins of an account that can move: every provider, never the password.
async fn methods_of(cx: &Cx, user_id: &str) -> Result<Vec<String>, Stop> {
    let sql = r#"select "providerId" from account where "userId" = $1 and "providerId" <> 'credential'"#;
    let rows = cx.db.all("auth.merge.methods", sql, &[&user_id.to_owned()]).await?;
    Ok(rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?)
}

/* ── The intent ─────────────────────────────────────────────────────────── */

struct Intent {
    from: String,
    created_at: f64,
    expires_at: f64,
    /// The row it was read from.
    identifier: String,
}

/// `parseMergeIntent`.
fn parse(value: &str, identifier: String) -> Option<Intent> {
    let parsed = Json::parse(value.as_bytes())?;
    let from = parsed.get("fromUserId")?.as_str().filter(|from| !from.is_empty())?.to_owned();
    let created_at = parsed.get("createdAt")?.as_f64()?;
    let expires_at = parsed.get("expiresAt")?.as_f64()?;
    Some(Intent { from, created_at, expires_at, identifier })
}

fn identifier_of(token: &str) -> String {
    format!("{PREFIX}{}", secrets::hex(&Sha256::digest(token.as_bytes())))
}

/// `readIntent`: the signed cookie of this browser, and the row under its hash.
async fn read_intent(cx: &Cx) -> Result<Option<Intent>, Stop> {
    let Some(token) = cx.signed_cookie(COOKIE).filter(|token| !token.is_empty()) else { return Ok(None) };
    let identifier = identifier_of(&token);
    let sql = "select value from verification where identifier = $1 limit 1";
    let Some(row) = cx.db.one("auth.merge.intent", sql, &[&identifier]).await? else { return Ok(None) };
    let value: String = row.try_get(0)?;
    Ok(parse(&value, identifier))
}

async fn drop_intent(cx: &Cx, identifier: &str) -> Result<(), Stop> {
    let sql = "delete from verification where identifier = $1";
    cx.db.all("auth.merge.drop", sql, &[&identifier.to_owned()]).await?;
    Ok(())
}

/* ── Refusals ───────────────────────────────────────────────────────────── */

/// `new APIError(status, { code, message })`, the code first as this plugin writes it.
fn refused(status: u16, code: &str, message: &str) -> Stop {
    #[derive(Serialize)]
    struct Said<'a> {
        code: &'a str,
        message: &'a str,
    }
    let body = js::stringify(&Said { code, message }).unwrap_or_default();
    Stop::Said(Box::new(wire::bare(status, Bytes::from(body))))
}

fn not_eligible(reason: &str) -> Stop {
    refused(400, "MERGE_NOT_ELIGIBLE", reason)
}

/// The session read from its row, once for the request; `new APIError('UNAUTHORIZED')` without one.
async fn from_row(cx: &mut Cx) -> Result<Signed, Stop> {
    let known = match cx.session.clone() {
        Some(known) if !known.copied => Some(known),
        _ => session::current(cx, true).await?,
    };
    known.ok_or_else(|| wire::empty(401))
}

/* ── Endpoints ──────────────────────────────────────────────────────────── */

async fn eligibility(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::current(cx, false).await?.ok_or_else(|| wire::empty(401))?;
    #[derive(Serialize)]
    struct Out {
        eligible: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        methods: Option<Vec<String>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<&'static str>,
    }
    ok(&match eligibility_of(cx, &signed.user.id).await? {
        Ok(methods) => Out { eligible: true, methods: Some(methods), reason: None },
        Err(reason) => Out { eligible: false, methods: None, reason: Some(reason) },
    })
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// As the empty account: open an intent in this browser, and end every session of the account.
async fn start(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = from_row(cx).await?;
    let from = signed.user.id;
    if let Err(reason) = eligibility_of(cx, &from).await? {
        return Err(not_eligible(reason));
    }

    // One open intent for an account: a new start replaces the old one.
    let sql = "delete from verification where starts_with(identifier, $1) and strpos(value, $2) > 0";
    cx.db.all("auth.merge.replace", sql, &[&PREFIX.to_owned(), &format!("\"{from}\"")]).await?;

    let token = URL_SAFE_NO_PAD.encode(crate::id::random::<32>());
    let now = At::now();
    let expires_at = now.plus(TTL * 1000);
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Value<'a> {
        from_user_id: &'a str,
        created_at: i64,
        expires_at: i64,
    }
    let value = js::stringify(&Value { from_user_id: &from, created_at: now.0, expires_at: expires_at.0 })?;
    let value = String::from_utf8_lossy(&value).into_owned();
    let sql = r#"insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $5)"#;
    let args: &[&dyn crate::db::Arg] = &[&crate::id::cuid(), &identifier_of(&token), &value, &expires_at, &now];
    cx.db.all("auth.merge.open", sql, args).await?;
    cx.set_signed_cookie(COOKIE, &token, Some(TTL));

    // This account is done: every session ends, here and elsewhere, so that nothing is added to it meanwhile.
    cx.db.all("auth.merge.signOut", r#"delete from session where "userId" = $1"#, &[&from]).await?;
    session::delete_cookies(cx);
    ok(&Done { ok: true })
}

/// As the account that stays: what would move here.
async fn pending(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = session::current(cx, false).await?.ok_or_else(|| wire::empty(401))?;
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Pending {
        name: Option<String>,
        image: Option<String>,
        methods: Vec<String>,
        expires_at: Json,
    }
    #[derive(Serialize)]
    struct Out {
        pending: Option<Pending>,
    }
    let none = || ok(&Out { pending: None });
    let Some(intent) = read_intent(cx).await? else { return none() };
    if At::now().0 as f64 >= intent.expires_at || intent.from == signed.user.id {
        return none();
    }
    let sql = r#"select name, image from "user" where id = $1"#;
    let Some(row) = cx.db.one("auth.merge.from", sql, &[&intent.from]).await? else { return none() };
    let expires_at = Json::parse(intent.expires_at.to_string().as_bytes()).unwrap_or(Json::Null);
    let methods = methods_of(cx, &intent.from).await?;
    ok(&Out { pending: Some(Pending { name: row.try_get(0)?, image: row.try_get(1)?, methods, expires_at }) })
}

/// `checkMergeConfirm`: why the signed-in account may not finish this intent now.
fn refusal(intent: &Intent, target: &str, signed_in_at: At, now: At) -> Option<&'static str> {
    if now.0 as f64 >= intent.expires_at {
        return Some("expired");
    }
    if intent.from == target {
        return Some("same_account");
    }
    // Signed in during this flow, and recently: a session that was already open in this browser proves nothing.
    let stale = (signed_in_at.0 as f64) < intent.created_at || now.0 - signed_in_at.0 > RECENT_MS;
    stale.then_some("stale_sign_in")
}

/// Moves the sign-ins and closes the account, in one transaction with the row of the account held: of two confirms at
/// once one moves and the other finds it gone. None when the account is gone or in use again.
async fn moved(cx: &Cx, from: &str, to: &str) -> Result<Option<Vec<String>>, Stop> {
    let (from, to) = (from.to_owned(), to.to_owned());
    let tx = cx.db.begin().await?;
    let sql = r#"select id from "user" where id = $1 for update"#;
    if tx.one("auth.merge.lock", sql, &[&from]).await?.is_none() {
        return Ok(None);
    }
    // Its sessions were ended at the start. One now means someone signed in since.
    let sql = r#"select 1 from session where "userId" = $1 limit 1"#;
    if tx.one("auth.merge.inUse", sql, &[&from]).await?.is_some() {
        return Ok(None);
    }
    let sql = r#"update account set "userId" = $2, "updatedAt" = $3 where "userId" = $1 and "providerId" <> 'credential'
        returning "providerId""#;
    let rows = tx.all("auth.merge.accounts", sql, &[&from, &to, &At::now()]).await?;
    let methods = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let sql = r#"update passkey set "userId" = $2 where "userId" = $1"#;
    tx.all("auth.merge.passkeys", sql, &[&from, &to]).await?;
    tx.all("auth.merge.close", r#"delete from "user" where id = $1"#, &[&from]).await?;
    tx.commit().await?;
    Ok(Some(methods))
}

async fn confirm(cx: &mut Cx) -> Result<Reply, Stop> {
    let signed = from_row(cx).await?;
    let to = signed.user.id;
    let stored = read_intent(cx).await?;
    let verdict = match &stored {
        None => Some("no_intent"),
        Some(intent) => refusal(intent, &to, signed.session.created_at, At::now()),
    };
    if let Some(error) = verdict {
        return Err(match error {
            "stale_sign_in" => refused(403, "SESSION_NOT_FRESH", error),
            _ => refused(400, &format!("MERGE_{}", error.to_uppercase()), error),
        });
    }
    let Some(intent) = stored else { return Err(refused(400, "MERGE_NO_INTENT", "no_intent")) };

    // The intent is used up from here on, whatever happens next.
    drop_intent(cx, &intent.identifier).await?;
    cx.expire_cookie(COOKIE);

    // Still empty? Looked at again, not taken from the start.
    if let Err(reason) = eligibility_of(cx, &intent.from).await? {
        return Err(not_eligible(reason));
    }
    let Some(methods) = moved(cx, &intent.from, &to).await? else {
        return Err(refused(409, "MERGE_SOURCE_CHANGED", "source_changed"));
    };

    audit(cx, &to, &intent.from, &methods).await;
    effects::sign_in_changed(&cx.app, &to, Change::Merged(methods.clone())).await;
    record(cx, to, &methods)?;

    #[derive(Serialize)]
    struct Out {
        ok: bool,
        moved: Vec<String>,
    }
    ok(&Out { ok: true, moved: methods })
}

/// `logAdminAction`: best effort.
async fn audit(cx: &Cx, admin: &str, target: &str, methods: &[String]) {
    let detail = format!("moved {} from empty account {target}", methods.join(", "));
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, 'account.merge', 'user', $3, $4) returning 1"#;
    let args: &[&dyn crate::db::Arg] =
        &[&crate::id::cuid(), &admin.to_owned(), &target.to_owned(), &js::head(&detail, 500).to_owned()];
    if let Err(fail) = cx.db.one("auth.merge.audit", sql, args).await {
        eprintln!("[audit] failed to log action: {fail:?}");
    }
}

/// The security log's `account_merged`, beside the answer.
fn record(cx: &Cx, user_id: String, methods: &[String]) -> Result<(), Stop> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Detail<'a> {
        provider_ids: &'a [String],
    }
    let provider_ids = &methods[..methods.len().min(10)];
    let detail = if provider_ids.is_empty() {
        None
    } else {
        Some(String::from_utf8_lossy(&js::stringify(&Detail { provider_ids })?).into_owned())
    };
    let event = hooks::Event { user_id, kind: "account_merged", from: Some(cx.sender()), session_id: None, detail };
    let app = Arc::clone(&cx.app);
    hooks::beside(async move { hooks::record(&app, event).await });
    Ok(())
}

/// Drops the intent of this browser. It asks for no session: who holds the cookie may give it up.
async fn cancel(cx: &mut Cx) -> Result<Reply, Stop> {
    if let Some(intent) = read_intent(cx).await? {
        drop_intent(cx, &intent.identifier).await?;
    }
    cx.expire_cookie(COOKIE);
    ok(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_intent_is_finished_only_by_a_sign_in_made_for_it() {
        let intent = parse(r#"{"fromUserId":"b","createdAt":1000000,"expiresAt":1900000}"#, String::new()).unwrap();
        let at = |who: &str, signed: i64, now: i64| refusal(&intent, who, At(signed), At(now));
        assert_eq!(at("a", 1_000_000, 1_100_000), None);
        assert_eq!(at("a", 999_999, 1_100_000), Some("stale_sign_in"));
        assert_eq!(at("a", 1_000_000, 1_700_000), Some("stale_sign_in"));
        assert_eq!(at("a", 1_000_000, 1_900_000), Some("expired"));
        assert_eq!(at("b", 1_000_000, 1_100_000), Some("same_account"));
        assert!(parse(r#"{"fromUserId":"","createdAt":1,"expiresAt":2}"#, String::new()).is_none());
        assert!(parse(r#"{"fromUserId":"b","createdAt":"1","expiresAt":2}"#, String::new()).is_none());
    }
}
