//! The coin ledger (`lib/economy/ledger-core.ts`): the only place a balance changes. Every movement is here, in the
//! transaction of whoever calls, with the guards Node runs inside it and in its order: the hold after a password
//! reset, the limits on stakes, the monthly budget, and then the write that refuses to go below zero.

use serde::Serialize;

use crate::db::Tx;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::reply::Reply;

/// `MAX_TRANSACTION`.
const MOST: i64 = 10_000_000_000_000;

/// What a row of the ledger says of a movement (`LedgerOptions`).
#[derive(Clone, Copy, Default)]
pub struct Entry<'a> {
    /// A `CoinTxnType`. Empty is what the movement is by itself: `REWARD` for a credit, `PURCHASE` for a debit.
    pub kind: &'a str,
    pub note: Option<&'a str>,
    pub entity_type: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    /// `idempotencyKey`: the same one again moves nothing.
    pub key: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Paid {
    Done,
    /// The key was used before.
    Replayed,
    /// The balance does not cover it, or is not low enough for a top-up.
    Not,
}

/// An `AppError` with what its message is filled with (`toBody`).
fn refused<T: Serialize>(status: u16, code: &str, error: &str, detail: T) -> Fail {
    #[derive(Serialize)]
    struct Body<'a, T> {
        error: &'a str,
        code: &'a str,
        detail: T,
    }
    match Reply::json(&Body { error, code, detail }) {
        Ok(mut reply) => {
            reply.status = http::StatusCode::from_u16(status).unwrap_or(http::StatusCode::FORBIDDEN);
            Fail::Thrown(Box::new(reply))
        }
        Err(fail) => fail,
    }
}

fn amount_is_one(amount: i64) -> Result<(), Fail> {
    if amount > 0 && amount <= MOST { Ok(()) } else { Err(Fail::broke("Invalid coin amount")) }
}

async fn replayed(tx: &Tx, entry: &Entry<'_>) -> Result<bool, Fail> {
    let Some(key) = entry.key else { return Ok(false) };
    let sql = r#"select id from coin_transaction where "idempotencyKey" = $1"#;
    Ok(tx.one("coinTransaction.byKey", sql, &[&key]).await?.is_some())
}

/// A profile for a member who has none yet, with the ten coins one begins with.
pub async fn ensure_profile(tx: &Tx, user: &str) -> Result<(), Fail> {
    let sql = r#"insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, 10, $3)
        on conflict ("userId") do nothing"#;
    tx.all("userProfile.ensure", sql, &[&id::cuid(), &user, &At::now()]).await?;
    Ok(())
}

/// `getBalance`: nothing for who has no profile.
pub async fn balance(tx: &Tx, user: &str) -> Result<i64, Fail> {
    let sql = r#"select coins from user_profile where "userId" = $1"#;
    let row = tx.one("userProfile.coins", sql, &[&user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}

async fn write(
    tx: &Tx,
    sender: Option<&str>,
    recipient: Option<&str>,
    amount: i64,
    kind: &str,
    entry: &Entry<'_>,
) -> Result<(), Fail> {
    let sql = r#"insert into coin_transaction
        (id, "senderId", "recipientId", amount, type, note, "entityType", "entityId", "idempotencyKey")
        values ($1, $2, $3, $4, $5::text::"CoinTxnType", $6, $7, $8, $9)"#;
    let note = entry.note.map(|note| js::head(note, 280));
    tx.all(
        "coinTransaction.create",
        sql,
        &[&id::cuid(), &sender, &recipient, &amount, &kind, &note, &entry.entity_type, &entry.entity_id, &entry.key],
    )
    .await?;
    Ok(())
}

/// `creditCoins`: new coins for a member.
pub async fn credit(tx: &Tx, user: &str, amount: i64, entry: &Entry<'_>) -> Result<Paid, Fail> {
    amount_is_one(amount)?;
    if replayed(tx, entry).await? {
        return Ok(Paid::Replayed);
    }
    let sql = r#"insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, 10 + $3::bigint, $4)
        on conflict ("userId") do update set coins = user_profile.coins + $3::bigint, "updatedAt" = $4"#;
    tx.all("userProfile.credit", sql, &[&id::cuid(), &user, &amount, &At::now()]).await?;
    let kind = if entry.kind.is_empty() { "REWARD" } else { entry.kind };
    write(tx, None, Some(user), amount, kind, entry).await?;
    Ok(Paid::Done)
}

/// `creditCoins` with `onlyIfBalanceBelow`: the threshold is in the write, so two at once cannot both be paid. On
/// `Not` the caller rolls back, as Node does.
pub async fn top_up(tx: &Tx, user: &str, amount: i64, below: i64, entry: &Entry<'_>) -> Result<Paid, Fail> {
    amount_is_one(amount)?;
    if replayed(tx, entry).await? {
        return Ok(Paid::Replayed);
    }
    ensure_profile(tx, user).await?;
    let sql = r#"update user_profile set coins = coins + $2, "updatedAt" = $4
        where "userId" = $1 and coins < $3 returning 1"#;
    if tx.all("userProfile.topUp", sql, &[&user, &amount, &below, &At::now()]).await?.is_empty() {
        return Ok(Paid::Not);
    }
    let kind = if entry.kind.is_empty() { "REWARD" } else { entry.kind };
    write(tx, None, Some(user), amount, kind, entry).await?;
    Ok(Paid::Done)
}

/// `debitCoins`: coins that leave. `to_member` is Node's `toMember`: what is paid for ends up with another member.
/// A refusal of a guard is an `Err` that says so, and nothing has moved.
pub async fn debit(tx: &Tx, user: &str, amount: i64, entry: &Entry<'_>, to_member: bool) -> Result<Paid, Fail> {
    amount_is_one(amount)?;
    if replayed(tx, entry).await? {
        return Ok(Paid::Replayed);
    }
    if entry.kind == "GIFT" || to_member {
        no_recovery_hold(tx, user).await?;
    }
    if entry.kind == "WAGER" {
        play_allowed(tx, user, amount).await?;
    }
    let kind = if entry.kind.is_empty() { "PURCHASE" } else { entry.kind };
    spend_allowed(tx, user, amount, kind).await?;
    ensure_profile(tx, user).await?;
    let sql = r#"update user_profile set coins = coins - $2, "updatedAt" = $3
        where "userId" = $1 and coins >= $2 returning 1"#;
    if tx.all("userProfile.debit", sql, &[&user, &amount, &At::now()]).await?.is_empty() {
        return Ok(Paid::Not);
    }
    write(tx, Some(user), None, amount, kind, entry).await?;
    Ok(Paid::Done)
}

/// `RECOVERY_HOLD_MS`.
const HOLD: i64 = 3 * DAY;

/// `assertNoRecoveryHoldOn`.
pub async fn no_recovery_hold(tx: &Tx, user: &str) -> Result<(), Fail> {
    let sql = r#"select "createdAt" from admin_audit_log
        where action = 'account.recovery.completed' and "targetType" = 'user' and "targetId" = $1 and "createdAt" >= $2
        order by "createdAt" desc limit 1"#;
    let Some(row) = tx.one("adminAuditLog.recovered", sql, &[&user, &At::now().plus(-HOLD)]).await? else {
        return Ok(());
    };
    #[derive(Serialize)]
    struct Until {
        until: At,
    }
    let until = row.try_get::<_, At>(0)?.plus(HOLD);
    let text = "This account's password was reset recently. Coin transfers, payout changes and redemptions are paused for 72 hours.";
    Err(refused(403, "RECOVERY_HOLD", text, Until { until }))
}

fn month_start(year: i64, month: i64) -> Result<At, Fail> {
    At::parse(&format!("{year:04}-{month:02}-01")).ok_or_else(|| Fail::broke("no such month"))
}

/// `assertPlayAllowedOn`: what a member asked to be refused.
async fn play_allowed(tx: &Tx, user: &str, amount: i64) -> Result<(), Fail> {
    let sql = r#"select "dailyCoinCap", "selfExcludedUntil", "coolOffUntil", "pendingCap", "pendingCapAt"
        from user_play_limits where "userId" = $1"#;
    let Some(row) = tx.one("userPlayLimits.play", sql, &[&user]).await? else { return Ok(()) };
    let now = At::now();
    #[derive(Serialize)]
    struct Until {
        until: At,
    }
    if let Some(until) = row.try_get::<_, Option<At>>(1)?.filter(|until| *until > now) {
        let text = "You've excluded yourself from staking coins";
        return Err(refused(403, "SELF_EXCLUDED", text, Until { until }));
    }
    if let Some(until) = row.try_get::<_, Option<At>>(2)?.filter(|until| *until > now) {
        let text = "You're taking a break from staking coins";
        return Err(refused(403, "COOL_OFF_ACTIVE", text, Until { until }));
    }
    let matured = row.try_get::<_, Option<At>>(4)?.is_some_and(|at| at <= now);
    let Some(cap) = row.try_get::<_, Option<i32>>(if matured { 3 } else { 0 })? else { return Ok(()) };
    let cap = i64::from(cap);
    let sql = r#"select coalesce(sum(amount), 0)::bigint from coin_transaction
        where "senderId" = $1 and type = 'WAGER' and "createdAt" >= $2"#;
    let since = At(now.0.div_euclid(DAY) * DAY);
    let row = tx.one("coinTransaction.staked", sql, &[&user, &since]).await?;
    let staked: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if staked + amount > cap {
        #[derive(Serialize)]
        struct Staked {
            cap: i64,
            staked: i64,
            remaining: i64,
        }
        let detail = Staked { cap, staked, remaining: (cap - staked).max(0) };
        return Err(refused(403, "STAKE_LIMIT_REACHED", "You've reached the limit you set", detail));
    }
    Ok(())
}

/// `assertSpendAllowedOn`: the budget a member set for a month. The lock makes one member's spends wait for each
/// other, so that two cannot both see the same total.
async fn spend_allowed(tx: &Tx, user: &str, amount: i64, kind: &str) -> Result<(), Fail> {
    if !matches!(kind, "PURCHASE" | "TIP" | "GIFT" | "MEMBERSHIP" | "MARKET") {
        return Ok(());
    }
    let sql = r#"select "monthlySpendCap", "pendingSpendCap", "pendingSpendCapAt", "spendNoticeMonth"
        from user_play_limits where "userId" = $1"#;
    let Some(row) = tx.one("userPlayLimits.budget", sql, &[&user]).await? else { return Ok(()) };
    let now = At::now();
    let matured = row.try_get::<_, Option<At>>(2)?.is_some_and(|at| at <= now);
    let Some(cap) = row.try_get::<_, Option<i32>>(usize::from(matured))? else { return Ok(()) };
    let cap = i64::from(cap);
    let noticed: Option<String> = row.try_get(3)?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("spend.lock", lock, &[&format!("spend:{user}")]).await?;

    let (year, month, _) = now.date();
    let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let sql = r#"select coalesce(sum(amount), 0)::bigint from coin_transaction
        where "senderId" = $1 and type in ('PURCHASE', 'TIP', 'GIFT', 'MEMBERSHIP', 'MARKET')
        and "createdAt" >= $2 and "createdAt" < $3"#;
    let row = tx
        .one("coinTransaction.spent", sql, &[&user, &month_start(year, month)?, &month_start(next_year, next_month)?])
        .await?;
    let spent: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if spent + amount > cap {
        #[derive(Serialize)]
        struct Spent {
            cap: i64,
            spent: i64,
            remaining: i64,
        }
        let detail = Spent { cap, spent, remaining: (cap - spent).max(0) };
        return Err(refused(403, "SPEND_BUDGET_REACHED", "This would go over your monthly budget", detail));
    }

    // Once a month, on the spend that takes it past four fifths.
    let month = format!("{year:04}-{month:02}");
    let line = cap * 80;
    if noticed.as_deref() != Some(month.as_str()) && spent * 100 < line && (spent + amount) * 100 >= line {
        let sql = r#"update user_play_limits set "spendNoticeMonth" = $2, "updatedAt" = $3
            where "userId" = $1 and ("spendNoticeMonth" is null or "spendNoticeMonth" <> $2) returning 1"#;
        if !tx.all("userPlayLimits.noticed", sql, &[&user, &month, &now]).await?.is_empty() {
            let sql = r#"insert into notification
                (id, "userId", type, "entityType", "entityId", preview, "previewKey", "previewParams", link)
                values ($1, $2, 'SYSTEM', 'spend-budget', $3, 'You have used 80% of your spending budget',
                    'spend-budget-80', '{}', '/wallet')"#;
            tx.all("notification.budget", sql, &[&id::cuid(), &user, &month]).await?;
        }
    }
    Ok(())
}
