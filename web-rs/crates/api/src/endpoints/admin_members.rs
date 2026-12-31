//! What the admin desk reads of accounts: the list (`lib/admin/api/admin.users.server.ts`), a member's strikes and
//! timeouts, their coins (`lib/economy/adjustments.server.ts`) and what "secure this account" would take away
//! (`lib/admin/secure-account.server.ts`). Every change to an account stays Node's: each tells the member, moves coins
//! or ends sessions.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Big};
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/users", users).for_whom(Who::Admin),
        endpoint(Method::GET, "/api/admin/users/$id/moderation", moderation).for_whom(Who::Admin).not_micro(),
        endpoint(Method::GET, "/api/admin/users/$id/coins", coins).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/users/$id/secure", secure).for_whom(Who::Admin).limit(READ),
    ]
}

#[derive(Serialize)]
struct Profile {
    coins: Big,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Counted {
    user_builds: i64,
    rmharks: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: String,
    name: Option<String>,
    username: Option<String>,
    handle: Option<String>,
    email: Option<String>,
    image: Option<String>,
    is_admin: bool,
    is_verified: bool,
    is_bot: bool,
    created_at: At,
    banned_until: Option<At>,
    #[serde(rename = "_count")]
    count: Counted,
    profile: Option<Profile>,
    deleted: bool,
    active_strikes: i64,
    active_restrictions: i64,
    banned: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Accounts {
    items: Vec<Account>,
    next_cursor: Option<String>,
    has_more: bool,
}

async fn users(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let limit = js::page_size(query.first("limit"), 50, 100);
    let mut sql = Sql::new(
        r#"select u.id, u.name, u.username, u.handle, u.email, u.image, u."isAdmin", u."isVerified", u."isBot",
            u."createdAt", u."bannedUntil", u."banReason", p.coins::bigint,
            (select count(*) from user_build b where b."userId" = u.id),
            (select count(*) from rmheet r where r."userId" = u.id)
            from "user" u left join user_profile p on p."userId" = u.id where true"#,
    );
    if let Some(search) = query.first("q").filter(|search| !search.is_empty()) {
        let search = sql.arg(format!("%{search}%"));
        sql.push(&format!(
            " and (u.name ilike {search} or u.username ilike {search} or u.handle ilike {search}
                or u.email ilike {search})"
        ));
    }
    match query.first("accounts") {
        Some("bots") => {
            sql.push(r#" and u."isBot" = true"#);
        }
        Some("people") => {
            sql.push(r#" and u."isBot" = false"#);
        }
        _ => {}
    }
    if let Some(cursor) = query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        let found = r#"select "createdAt" from "user" where id = $1"#;
        if let Some(row) = ctx.db.one("user.cursor", found, &[&cursor]).await? {
            let at = sql.arg(row.try_get::<_, At>(0)?);
            let id = sql.arg(cursor.to_owned());
            sql.push(&format!(r#" and (u."createdAt" < {at} or u."createdAt" = {at} and u.id < {id})"#));
        }
    }
    sql.push(&format!(r#" order by u."createdAt" desc, u.id desc limit {}"#, limit + 1));
    let mut rows = sql.all(&ctx.db, "user.adminPage").await?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(usize::try_from(limit).unwrap_or(0));
    let ids = rows.iter().map(|row| row.try_get::<_, String>(0)).collect::<Result<Vec<_>, _>>()?;
    let now = At::now();
    let mut strikes: HashMap<String, i64> = HashMap::new();
    let mut restrictions: HashMap<String, i64> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select "userId", count(*) from user_strike where "userId" = any($1)
            and "appealStatus"::text <> 'OVERTURNED' and ("expiresAt" is null or "expiresAt" > $2) group by "userId""#;
        for row in ctx.db.all("userStrike.active", sql, &[&ids, &now]).await? {
            strikes.insert(row.try_get(0)?, row.try_get(1)?);
        }
        let sql = r#"select "userId", count(*) from feature_restriction where "userId" = any($1)
            and "liftedAt" is null and ("expiresAt" is null or "expiresAt" > $2) group by "userId""#;
        for row in ctx.db.all("featureRestriction.counts", sql, &[&ids, &now]).await? {
            restrictions.insert(row.try_get(0)?, row.try_get(1)?);
        }
    }
    let mut items = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let banned_until: Option<At> = row.try_get(10)?;
        let reason: Option<String> = row.try_get(11)?;
        let coins: Option<i64> = row.try_get(12)?;
        items.push(Account {
            name: row.try_get(1)?,
            username: row.try_get(2)?,
            handle: row.try_get(3)?,
            email: row.try_get(4)?,
            image: row.try_get(5)?,
            is_admin: row.try_get(6)?,
            is_verified: row.try_get(7)?,
            is_bot: row.try_get(8)?,
            created_at: row.try_get(9)?,
            banned_until,
            count: Counted { user_builds: row.try_get(13)?, rmharks: row.try_get(14)? },
            profile: coins.map(|coins| Profile { coins: Big(coins) }),
            deleted: reason.as_deref() == Some("account_deleted") || id == "deleted-user",
            active_strikes: strikes.get(&id).copied().unwrap_or(0),
            active_restrictions: restrictions.get(&id).copied().unwrap_or(0),
            banned: banned_until.is_some_and(|until| until > now),
            id,
        });
    }
    let next_cursor = items.last().filter(|_| has_more).map(|last| last.id.clone());
    Reply::json(&Accounts { items, next_cursor, has_more })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Strike {
    id: String,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    active: bool,
    appeal_status: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
}

/// `toView` (`lib/moderation/restrictions.server.ts`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Restriction {
    id: String,
    feature: String,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    lifted_at: Option<At>,
    active: bool,
}

/// `RESTRICTABLE_FEATURES`.
const FEATURES: [&str; 7] = ["post", "comment", "message", "community", "space", "vibe", "persona"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Moderation {
    active_strikes: usize,
    strikes: Vec<Strike>,
    restrictions: Vec<Restriction>,
    banned_until: Option<At>,
    ban_reason: Option<String>,
}

async fn moderation(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let now = At::now();
    let sql = r#"select "bannedUntil", "banReason" from "user" where id = $1"#;
    let Some(user) = ctx.db.one("user.banFacts", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let sql = r#"select id, reason, "createdAt", "expiresAt", "appealStatus"::text, "entityType", "entityId"
        from user_strike where "userId" = $1 order by "createdAt" desc, id limit 100"#;
    let mut strikes = Vec::new();
    for row in ctx.db.all("userStrike.ofUser", sql, &[&id]).await? {
        let expires: Option<At> = row.try_get(3)?;
        let appeal: String = row.try_get(4)?;
        strikes.push(Strike {
            id: row.try_get(0)?,
            reason: row.try_get(1)?,
            created_at: row.try_get(2)?,
            expires_at: expires,
            active: expires.is_none_or(|until| until > now) && appeal != "OVERTURNED",
            appeal_status: appeal,
            entity_type: row.try_get(5)?,
            entity_id: row.try_get(6)?,
        });
    }
    let sql = r#"select id, feature, reason, "createdAt", "expiresAt", "liftedAt" from feature_restriction
        where "userId" = $1 order by "createdAt" desc, id limit 100"#;
    let mut restrictions = Vec::new();
    for row in ctx.db.all("featureRestriction.ofUser", sql, &[&id]).await? {
        let feature: String = row.try_get(1)?;
        if !FEATURES.contains(&feature.as_str()) {
            continue;
        }
        let expires: Option<At> = row.try_get(4)?;
        let lifted: Option<At> = row.try_get(5)?;
        restrictions.push(Restriction {
            id: row.try_get(0)?,
            feature,
            reason: row.try_get(2)?,
            created_at: row.try_get(3)?,
            expires_at: expires,
            lifted_at: lifted,
            active: lifted.is_none() && expires.is_none_or(|until| until > now),
        });
    }
    let banned_until: Option<At> = user.try_get(0)?;
    let banned = banned_until.is_some_and(|until| until > now);
    Reply::json(&Moderation {
        active_strikes: strikes.iter().filter(|strike| strike.active).count(),
        strikes,
        restrictions,
        banned_until: banned_until.filter(|_| banned),
        ban_reason: if banned { user.try_get(1)? } else { None },
    })
}

#[derive(Serialize)]
struct Admin {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Adjustment {
    id: String,
    delta: i32,
    reason: &'static str,
    note: Option<String>,
    created_at: At,
    admin: Option<Admin>,
    reversed: bool,
    is_reversal: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reconciliation {
    ledger_balance: Big,
    drift: Big,
    ok: bool,
}

#[derive(Serialize)]
struct Coins {
    balance: Big,
    reconciliation: Reconciliation,
    adjustments: Vec<Adjustment>,
}

const REASONS: [&str; 5] = ["correction", "goodwill", "compensation", "exploit_clawback", "reversal"];
/// `STARTING_BALANCE` (`lib/economy/ledger-core.ts`).
const STARTING_BALANCE: i64 = 10;

async fn coins(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let missing = || Ok(Reply::error(404, "User not found"));
    if !(1..=64).contains(&js::len(id)) || id == "deleted-user" {
        return missing();
    }
    if ctx.db.one("user.exists", r#"select id from "user" where id = $1"#, &[&id]).await?.is_none() {
        return missing();
    }
    let sql = r#"select coalesce((select coins from user_profile where "userId" = $1), 0)::bigint,
        coalesce((select sum(amount) from coin_transaction where "recipientId" = $1), 0)::bigint,
        coalesce((select sum(amount) from coin_transaction where "senderId" = $1), 0)::bigint"#;
    let row = ctx.db.one("coinTransaction.reconcile", sql, &[&id]).await?;
    let row = row.ok_or_else(|| Fail::broke("no sums"))?;
    let balance: i64 = row.try_get(0)?;
    let ledger = STARTING_BALANCE + row.try_get::<_, i64>(1)? - row.try_get::<_, i64>(2)?;
    // `adminNames`: the name, the handle or "Admin". An admin who is gone is "Admin" too.
    let sql = r#"select a.id, a.delta, a.reason::text, a.note, a."createdAt", a."adminId", a."reversedById",
        a."reversesId", coalesce(u.name, u.handle, 'Admin')
        from coin_adjustment a left join "user" u on u.id = a."adminId"
        where a."userId" = $1 order by a."createdAt" desc, a.id desc limit 20"#;
    let mut adjustments = Vec::new();
    for row in ctx.db.all("coinAdjustment.ofUser", sql, &[&id]).await? {
        let reason: String = row.try_get(2)?;
        let admin: Option<String> = row.try_get(5)?;
        adjustments.push(Adjustment {
            id: row.try_get(0)?,
            delta: row.try_get(1)?,
            reason: REASONS.iter().find(|known| **known == reason).copied().unwrap_or("correction"),
            note: row.try_get(3)?,
            created_at: row.try_get(4)?,
            admin: match admin.filter(|admin| !admin.is_empty()) {
                Some(admin) => Some(Admin { id: admin, name: row.try_get(8)? }),
                None => None,
            },
            reversed: row.try_get::<_, Option<String>>(6)?.is_some(),
            is_reversal: row.try_get::<_, Option<String>>(7)?.is_some(),
        });
    }
    let drift = balance - ledger;
    Reply::json(&Coins {
        balance: Big(balance),
        reconciliation: Reconciliation { ledger_balance: Big(ledger), drift: Big(drift), ok: drift == 0 },
        adjustments,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Passkey {
    id: String,
    name: Option<String>,
    created_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Linked {
    id: String,
    provider_id: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    sessions: i64,
    api_keys: i64,
    rmh_code_tokens: i64,
    webhooks: i64,
    calendar_feed: bool,
    passkeys: Vec<Passkey>,
    accounts: Vec<Linked>,
}

async fn secure(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let actor = ctx.me()?.id.clone();
    let id = ctx.param("id");
    if id == actor {
        return Ok(Reply::error(400, "Use your own settings to secure your account"));
    }
    let sql = r#"select "isAdmin", "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.secureTarget", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let reason: Option<String> = target.try_get(1)?;
    if reason.as_deref() == Some("account_deleted") || id == "deleted-user" {
        return Ok(Reply::error(409, "This account has been deleted"));
    }
    if target.try_get::<_, bool>(0)? {
        return Ok(Reply::error(403, "Cannot secure an admin account"));
    }
    let now = At::now();
    let sql = r#"select (select count(*) from session where "userId" = $1 and "expiresAt" > $2),
        (select count(*) from developer_api_key where "userId" = $1 and "revokedAt" is null),
        (select count(*) from rmhcode_token where "userId" = $1 and "revokedAt" is null),
        (select count(*) from webhook_endpoint where "userId" = $1 and enabled),
        (select count(*) from calendar_feed where "userId" = $1)"#;
    let row = ctx.db.one("user.secureCounts", sql, &[&id, &now]).await?;
    let row = row.ok_or_else(|| Fail::broke("no counts"))?;
    let sql = r#"select id, name, "createdAt" from passkey where "userId" = $1
        order by "createdAt" desc, id limit 50"#;
    let mut passkeys = Vec::new();
    for passkey in ctx.db.all("passkey.ofUser", sql, &[&id]).await? {
        passkeys.push(Passkey { id: passkey.try_get(0)?, name: passkey.try_get(1)?, created_at: passkey.try_get(2)? });
    }
    let sql = r#"select id, "providerId", "createdAt" from account where "userId" = $1
        order by "createdAt" desc, id limit 50"#;
    let mut accounts = Vec::new();
    for account in ctx.db.all("account.ofUser", sql, &[&id]).await? {
        accounts.push(Linked {
            id: account.try_get(0)?,
            provider_id: account.try_get(1)?,
            created_at: account.try_get(2)?,
        });
    }
    Reply::json(&Preview {
        sessions: row.try_get(0)?,
        api_keys: row.try_get(1)?,
        rmh_code_tokens: row.try_get(2)?,
        webhooks: row.try_get(3)?,
        calendar_feed: row.try_get::<_, i64>(4)? > 0,
        passkeys,
        accounts,
    })
}
