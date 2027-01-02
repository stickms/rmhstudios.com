//! An admin adds or takes coins, or undoes that (`lib/economy/adjustments.server.ts`). The coins, the ledger row, the
//! adjustment and the audit row are one transaction; an attempt is made under the key the dialog sends, so a repeat
//! moves nothing.

use http::{Method, StatusCode};
use serde::Serialize;

use super::admin::record_action;
use crate::coins::{self, Kind, Move};
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Big};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, integer, object, one_of, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/users/$id/coins", adjust).for_whom(Who::Admin).limit(WRITE.by_member()),
        endpoint(Method::POST, "/api/admin/users/$id/coins/$adjustmentId/reverse", reverse)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member()),
    ]
}

struct Adjust {
    add: bool,
    amount: i64,
    reason: &'static str,
    note: Option<String>,
    key: String,
}

impl Input for Adjust {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let direction = body.must("direction", one_of(&["add", "remove"]))?;
        let amount = body.must("amount", integer(1..=1_000_000))?;
        let reason = body.must("reason", one_of(&["correction", "goodwill", "compensation", "exploit_clawback"]))?;
        let note = body.maybe("note", trimmed(0..=280))?.filter(|note| !note.is_empty()).map(str::to_owned);
        let confirm = body.maybe("confirmAmount", integer(-js::MAX_SAFE_INTEGER..=js::MAX_SAFE_INTEGER))?;
        let key = body.must("key", |value| {
            value
                .as_str()
                .filter(|key| {
                    (8..=64).contains(&key.len())
                        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                })
                .ok_or(No)
        })?;
        if reason == "correction" && note.is_none() || amount > 100_000 && confirm != Some(amount) {
            return Err(Invalid::Body);
        }
        Ok(Adjust { add: direction == "add", amount, reason, note, key: key.to_owned() })
    }
}

struct Row {
    id: String,
    delta: i32,
    reason: String,
    note: Option<String>,
    created_at: At,
    admin: Option<String>,
    reversed: bool,
    reversal: bool,
    user: String,
}

const COLUMNS: &str = r#"id, delta, reason::text, note, "createdAt", "adminId", "reversedById" is not null,
    "reversesId" is not null, "userId""#;

fn row(row: &tokio_postgres::Row) -> Result<Row, Fail> {
    Ok(Row {
        id: row.try_get(0)?,
        delta: row.try_get(1)?,
        reason: row.try_get(2)?,
        note: row.try_get(3)?,
        created_at: row.try_get(4)?,
        admin: row.try_get(5)?,
        reversed: row.try_get(6)?,
        reversal: row.try_get(7)?,
        user: row.try_get(8)?,
    })
}

#[derive(Serialize)]
struct Admin {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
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
struct Adjusted {
    adjustment: View,
    balance: Big,
    #[serde(skip_serializing_if = "Option::is_none")]
    replayed: Option<bool>,
}

#[derive(Serialize)]
struct Short<'a> {
    error: &'a str,
    balance: Big,
}

fn short(error: &str, balance: i64) -> Result<Reply, Fail> {
    Ok(Reply::json(&Short { error, balance: Big(balance) })?.status(StatusCode::CONFLICT))
}

fn known(reason: &str) -> &'static str {
    ["correction", "goodwill", "compensation", "exploit_clawback", "reversal"]
        .into_iter()
        .find(|known| *known == reason)
        .unwrap_or("correction")
}

async fn view(ctx: &Ctx, row: Row) -> Result<View, Fail> {
    let admin = match row.admin.filter(|admin| !admin.is_empty()) {
        Some(admin) => {
            let sql = r#"select coalesce(name, handle, 'Admin') from "user" where id = $1"#;
            let found = ctx.db.one("user.adminName", sql, &[&admin]).await?;
            let name = found.map(|found| found.try_get(0)).transpose()?.unwrap_or_else(|| "Admin".to_owned());
            Some(Admin { id: admin, name })
        }
        None => None,
    };
    Ok(View {
        id: row.id,
        delta: row.delta,
        reason: known(&row.reason),
        note: row.note,
        created_at: row.created_at,
        admin,
        reversed: row.reversed,
        is_reversal: row.reversal,
    })
}

/// `(12345).toLocaleString('en-US')`.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `notifyMember`: without the admin's name or note.
async fn tell(ctx: &Ctx, user: &str, adjustment: &View) {
    let key = if adjustment.delta >= 0 { "coins-added" } else { "coins-removed" };
    let amount = grouped(u64::from(adjustment.delta.unsigned_abs()));
    let reason = adjustment.reason.replacen('_', " ", 1);
    let notice = Notice {
        entity: Some(("coin_adjustment", &adjustment.id)),
        preview: Preview::key(key, vec![("amount", amount.as_str().into()), ("reason", reason.as_str().into())]),
        link: Some("/wallet"),
        ..Notice::new(user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
}

async fn balance(tx: &Tx, user: &str) -> Result<i64, Fail> {
    let row = tx.one("coins.balance", r#"select coins from user_profile where "userId" = $1"#, &[&user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}

/// `moveCoins`: through the ledger, under the adjustment's key.
async fn move_coins(
    tx: &Tx,
    user: &str,
    delta: i64,
    key: &str,
    reason: &str,
    adjustment: &str,
) -> Result<coins::Moved, coins::Error> {
    let note = format!("Adjustment · {}", reason.replacen('_', " ", 1));
    let opts = Move::new(Kind::Admin).note(&note).about("coin_adjustment", adjustment).key(key);
    if delta > 0 { coins::credit(tx, user, delta, opts).await } else { coins::debit(tx, user, -delta, opts).await }
}

/// What a guard or the database said of a move, but for too few coins.
fn failed(error: coins::Error) -> Fail {
    match error {
        coins::Error::Fail(fail) => fail,
        other => Fail::broke(format_args!("{other:?}")),
    }
}

#[derive(PartialEq)]
enum Target {
    Fine,
    Missing,
    Deleted,
}

async fn target(ctx: &Ctx, user: &str) -> Result<Target, Fail> {
    if user == "deleted-user" {
        return Ok(Target::Deleted);
    }
    let sql = r#"select "banReason" from "user" where id = $1"#;
    let Some(found) = ctx.db.one("user.banReason", sql, &[&user]).await? else { return Ok(Target::Missing) };
    let reason: Option<String> = found.try_get(0)?;
    Ok(if reason.as_deref() == Some("account_deleted") { Target::Deleted } else { Target::Fine })
}

async fn lock(tx: &Tx, user: &str) -> Result<(), Fail> {
    let key = format!("coin-adjust:{user}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

async fn audit(tx: &Tx, admin: &str, action: &str, made: &Row) -> Result<(), Fail> {
    let sign = if made.delta > 0 { "+" } else { "" };
    let detail = format!("{sign}{} {} (adjustment {})", made.delta, made.reason, made.id);
    record_action(tx, admin, action, "user", &made.user, Some(&detail)).await
}

async fn adjust(ctx: Ctx, asked: Adjust) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    let missing = || Ok(Reply::error(404, "User not found"));
    if !(1..=64).contains(&js::len(user)) {
        return missing();
    }
    match target(&ctx, user).await? {
        Target::Fine => {}
        Target::Missing => return missing(),
        Target::Deleted => return Ok(Reply::error(409, "This account has been deleted")),
    }
    let delta = if asked.add { asked.amount } else { -asked.amount };
    let adjustment = id::uuid_v4();
    let key = format!("coin-adjustment:{}", asked.key);
    let conflict = || Ok(Reply::error(409, "That request key was already used"));
    let tx = ctx.db.begin().await?;
    lock(&tx, user).await?;
    let moved = match move_coins(&tx, user, delta, &key, asked.reason, &adjustment).await {
        Ok(moved) => moved,
        Err(coins::Error::Insufficient { .. }) => {
            drop(tx);
            let now = coins::balance(&ctx.app, user).await?;
            return short(&format!("The member does not have that many coins (balance: {now})"), now);
        }
        Err(other) => return Err(failed(other)),
    };
    let (made, now, replayed) = if moved.replayed {
        let sql = format!(r#"select {COLUMNS} from coin_adjustment where "transactionId" = $1"#);
        let transaction = moved.transaction.unwrap_or_default();
        let found = tx.one("coinAdjustment.byTransaction", &sql, &[&transaction]).await?;
        let found = found.as_ref().map(row).transpose()?;
        let same = found.filter(|found| {
            found.user == user
                && i64::from(found.delta) == delta
                && found.reason == asked.reason
                && found.note == asked.note
        });
        let Some(same) = same else { return conflict() };
        (same, balance(&tx, user).await?, true)
    } else {
        let sql = format!(
            r#"insert into coin_adjustment (id, "userId", "adminId", delta, reason, note, "transactionId")
                values ($1, $2, $3, $4, $5, $6, $7) returning {COLUMNS}"#
        );
        let delta = i32::try_from(delta).map_err(Fail::broke)?;
        let transaction = moved.transaction.unwrap_or_default();
        let made = tx
            .one(
                "coinAdjustment.create",
                &sql,
                &[&adjustment, &user, &admin, &delta, &asked.reason, &asked.note, &transaction],
            )
            .await?;
        let made = row(&made.ok_or_else(|| Fail::broke("no row"))?)?;
        audit(&tx, &admin, "coins.adjust", &made).await?;
        (made, balance(&tx, user).await?, false)
    };
    tx.commit().await?;
    let shown = view(&ctx, made).await?;
    if !replayed {
        tell(&ctx, user, &shown).await;
    }
    Reply::json(&Adjusted { adjustment: shown, balance: Big(now), replayed: Some(replayed) })
}

async fn reverse(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    let original = ctx.param("adjustmentId");
    let missing = || Ok(Reply::error(404, "Adjustment not found"));
    let fits = |id: &str| (1..=64).contains(&js::len(id));
    if !fits(user) || !fits(original) || target(&ctx, user).await? != Target::Fine {
        return missing();
    }
    let reversal = id::uuid_v4();
    let done = || Ok(Reply::error(409, "That adjustment was already reversed"));
    let tx = ctx.db.begin().await?;
    lock(&tx, user).await?;
    let sql = format!("select {COLUMNS} from coin_adjustment where id = $1");
    let found = tx.one("coinAdjustment.byId", &sql, &[&original]).await?;
    let Some(found) = found.as_ref().map(row).transpose()?.filter(|found| found.user == user) else {
        return missing();
    };
    if found.reversal {
        return Ok(Reply::error(409, "A reversal cannot be reversed"));
    }
    let sql = r#"update coin_adjustment set "reversedById" = $2 where id = $1 and "reversedById" is null returning 1"#;
    if tx.all("coinAdjustment.claim", sql, &[&original, &reversal]).await?.is_empty() {
        return done();
    }
    let delta = -i64::from(found.delta);
    let key = format!("coin-adjustment-reversal:{original}");
    let moved = match move_coins(&tx, user, delta, &key, "reversal", &reversal).await {
        Ok(moved) => moved,
        Err(coins::Error::Insufficient { .. }) => {
            drop(tx);
            let now = coins::balance(&ctx.app, user).await?;
            return short("The member has spent those coins", now);
        }
        Err(other) => return Err(failed(other)),
    };
    if moved.replayed {
        return done();
    }
    let sql = format!(
        r#"insert into coin_adjustment (id, "userId", "adminId", delta, reason, "transactionId", "reversesId")
            values ($1, $2, $3, $4, 'reversal', $5, $6) returning {COLUMNS}"#
    );
    let delta = i32::try_from(delta).map_err(Fail::broke)?;
    let transaction = moved.transaction.unwrap_or_default();
    let made =
        tx.one("coinAdjustment.create", &sql, &[&reversal, &user, &admin, &delta, &transaction, &original]).await?;
    let made = row(&made.ok_or_else(|| Fail::broke("no row"))?)?;
    audit(&tx, &admin, "coins.reverse", &made).await?;
    let now = balance(&tx, user).await?;
    tx.commit().await?;
    let shown = view(&ctx, made).await?;
    tell(&ctx, user, &shown).await;
    Reply::json(&Adjusted { adjustment: shown, balance: Big(now), replayed: None })
}
