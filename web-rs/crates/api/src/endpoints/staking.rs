//! The coin vault (`lib/staking/staking.server.ts`): a principal that earns interest, rolled up whenever it is touched.

use http::Method;
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY};
use crate::ledger::{self, Entry, Paid};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/staking", vault),
        endpoint(Method::POST, "/api/staking/deposit", deposit).limit(Limit::new("stake-deposit", 20.0, 60_000)),
        endpoint(Method::POST, "/api/staking/withdraw", withdraw).limit(Limit::new("stake-withdraw", 20.0, 60_000)),
        endpoint(Method::POST, "/api/staking/settings", settings).limit(Limit::new("stake-settings", 20.0, 60_000)),
    ]
}

const APR: f64 = 0.12;
/// `MAX_TRANSACTION`, so that a whole vault can be taken out in one movement.
const MOST: i64 = 10_000_000_000_000;
const YEAR: f64 = (365 * DAY) as f64;

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
struct View {
    principal: i64,
    accrued: i64,
    apr: f64,
    auto_reinvest: bool,
}

fn view(principal: i64, accrued: i64, auto_reinvest: bool) -> View {
    View { principal, accrued, apr: APR, auto_reinvest }
}

#[derive(Clone, Copy)]
struct Stake {
    principal: i64,
    accrued: i64,
    auto_reinvest: bool,
    last_accrued: At,
}

/// `pendingInterest`.
fn simple(principal: i64, since: At, now: At) -> i64 {
    if principal <= 0 {
        return 0;
    }
    let elapsed = (now.0 - since.0).max(0) as f64;
    ((principal as f64 * APR * elapsed) / YEAR).floor() as i64
}

/// `compoundedInterest`: daily, prorated. V8's `Math.pow` is the C library's, as `powf` is.
fn compounded(principal: i64, since: At, now: At) -> i64 {
    if principal <= 0 {
        return 0;
    }
    let days = (now.0 - since.0).max(0) as f64 / DAY as f64;
    (principal as f64 * ((1.0 + APR / 365.0).powf(days) - 1.0)).floor() as i64
}

/// `roll`: what has been earned until now, as principal and as interest waiting.
fn roll(stake: &Stake, now: At) -> (i64, i64) {
    if !stake.auto_reinvest {
        return (stake.principal, stake.accrued.saturating_add(simple(stake.principal, stake.last_accrued, now)));
    }
    let grown = stake.principal.saturating_add(compounded(stake.principal, stake.last_accrued, now));
    let principal = grown.min(MOST);
    (principal, stake.accrued.saturating_add(grown - principal))
}

const SELECT: &str = r#"select principal, accrued, "autoReinvest", "lastAccrued" from coin_stake where "userId" = $1"#;

fn read(row: &tokio_postgres::Row) -> Result<Stake, Fail> {
    Ok(Stake {
        principal: row.try_get(0)?,
        accrued: row.try_get(1)?,
        auto_reinvest: row.try_get(2)?,
        last_accrued: row.try_get(3)?,
    })
}

/// `lockStake`, then the row: every write of a vault is read, roll, write.
async fn locked(tx: &Tx, user: &str) -> Result<Option<Stake>, Fail> {
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("staking.lock", lock, &[&format!("staking:{user}")]).await?;
    tx.one("coinStake.find", SELECT, &[&user]).await?.map(|row| read(&row)).transpose()
}

#[derive(Serialize)]
struct Vault {
    #[serde(flatten)]
    stake: View,
    balance: i64,
}

async fn vault(ctx: Ctx, (): ()) -> Result<Json<Vault>, Fail> {
    let user = &ctx.me()?.id;
    let coins = r#"select coins from user_profile where "userId" = $1"#;
    let args: [&dyn Arg; 1] = [user];
    let (stake, profile) = tokio::try_join!(
        ctx.db.one("coinStake.find", SELECT, &args),
        ctx.db.one("userProfile.coins", coins, &args),
    )?;
    let stake = match stake {
        None => view(0, 0, false),
        Some(row) => {
            let stake = read(&row)?;
            let (principal, accrued) = roll(&stake, At::now());
            view(principal, accrued, stake.auto_reinvest)
        }
    };
    let balance = profile.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    Ok(Json(Vault { stake, balance }))
}

/// `z.object({ amount: z.number().int().min(…).max(MAX_STAKE) })`.
struct Amount<const LEAST: i64>(i64);

impl<const LEAST: i64> Input for Amount<LEAST> {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Amount(fields.must("amount", valid::integer(LEAST..=MOST))?))
    }
}

/// The one write of a vault: both `upsert` and `update` of Node, whose row is there or not.
async fn keep(tx: &Tx, user: &str, principal: i64, accrued: i64, reinvest: bool, now: At) -> Result<(), Fail> {
    let sql = r#"insert into coin_stake
        (id, "userId", principal, accrued, "autoReinvest", "lastAccrued", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $6)
        on conflict ("userId") do update set principal = $3, accrued = $4, "autoReinvest" = $5,
            "lastAccrued" = $6, "updatedAt" = $6"#;
    tx.all("coinStake.keep", sql, &[&id::cuid(), &user, &principal, &accrued, &reinvest, &now]).await?;
    Ok(())
}

#[derive(Serialize)]
struct Done {
    success: bool,
    stake: View,
}

async fn deposit(ctx: Ctx, Amount(amount): Amount<1>) -> Result<Json<Done>, Fail> {
    let user = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let existing = locked(&tx, user).await?;
    let now = At::now();
    let (rolled, accrued) = existing.map_or((0, 0), |stake| roll(&stake, now));
    let principal = rolled.saturating_add(amount);
    if principal > MOST {
        return Err(Reply::error(400, "Vault is full").into());
    }
    let entry = Entry {
        kind: "REWARD",
        entity_type: Some("staking"),
        entity_id: Some("deposit"),
        note: Some("Staking deposit"),
        key: None,
    };
    if ledger::debit(&tx, user, amount, &entry, false).await? != Paid::Done {
        return Err(Reply::error(400, "Not enough coins").into());
    }
    let reinvest = existing.is_some_and(|stake| stake.auto_reinvest);
    keep(&tx, user, principal, accrued, reinvest, now).await?;
    tx.commit().await?;
    Ok(Json(Done { success: true, stake: view(principal, accrued, reinvest) }))
}

struct Reinvest(bool);

impl Input for Reinvest {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Reinvest(valid::object(given.body)?.must("autoReinvest", valid::boolean)?))
    }
}

async fn settings(ctx: Ctx, Reinvest(enabled): Reinvest) -> Result<Json<Done>, Fail> {
    let user = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let existing = locked(&tx, user).await?;
    let now = At::now();
    let (principal, accrued) = match existing {
        None => (0, 0),
        Some(stake) => {
            let (mut principal, mut accrued) = roll(&stake, now);
            if enabled {
                let moved = accrued.min(MOST - principal);
                principal += moved;
                accrued -= moved;
            }
            (principal, accrued)
        }
    };
    keep(&tx, user, principal, accrued, enabled, now).await?;
    tx.commit().await?;
    Ok(Json(Done { success: true, stake: view(principal, accrued, enabled) }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Withdrawn {
    success: bool,
    balance: i64,
    stake: View,
    paid_out: i64,
}

async fn withdraw(ctx: Ctx, Amount(amount): Amount<0>) -> Result<Json<Withdrawn>, Fail> {
    let user = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let Some(existing) = locked(&tx, user).await? else {
        return Err(Reply::error(400, "Nothing staked").into());
    };
    let now = At::now();
    let (principal, accrued) = roll(&existing, now);
    if amount > principal {
        return Err(Reply::error(400, "More than staked").into());
    }
    let paid_out = accrued.saturating_add(amount);
    let remaining = principal - amount;
    if paid_out > 0 {
        let entry = Entry {
            kind: "REWARD",
            entity_type: Some("staking"),
            entity_id: Some("withdraw"),
            note: Some("Staking withdrawal"),
            key: None,
        };
        ledger::credit(&tx, user, paid_out, &entry).await?;
    }
    let balance = ledger::balance(&tx, user).await?;
    keep(&tx, user, remaining, 0, existing.auto_reinvest, now).await?;
    tx.commit().await?;
    let stake = view(remaining, 0, existing.auto_reinvest);
    Ok(Json(Withdrawn { success: true, balance, stake, paid_out }))
}
