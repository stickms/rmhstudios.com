//! The desk's decisions that move coins: a redemption (`lib/creator/earnings.server.ts`), a market let through or
//! resolved (`lib/predictions`), and a wager adjudicated (`lib/wager`). Each claims its row by the status it read, in
//! one transaction with the coins, so that two admins at once leave one winner.

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use crate::coins::{self, Kind, Move};
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    let post = |endpoint: Endpoint| endpoint.for_whom(Who::Admin).limit(WRITE.by_member());
    vec![
        post(endpoint(Method::POST, "/api/admin/redemptions/$id", redemption).empty_body()),
        post(endpoint(Method::POST, "/api/admin/predictions/$id/moderate", moderate)),
        post(endpoint(Method::POST, "/api/admin/predictions/$id/resolve", resolve)),
        post(endpoint(Method::POST, "/api/admin/wager/$id/resolve", wager)),
    ]
}

fn invalid() -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, "Invalid input")))
}

fn failed(error: coins::Error) -> Fail {
    match error {
        coins::Error::Fail(fail) => fail,
        other => Fail::broke(format_args!("{other:?}")),
    }
}

struct Review {
    action: &'static str,
    note: Option<String>,
    reference: Option<String>,
}

impl Input for Review {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Self, No> {
            let body = object(given.body)?;
            Ok(Review {
                action: body.must("action", one_of(&["approve", "reject", "fulfill"]))?,
                note: body.maybe("note", text(0..=500))?.map(str::to_owned),
                reference: body.maybe("externalRef", text(0..=120))?.map(str::to_owned),
            })
        };
        read().map_err(|_| invalid())
    }
}

#[derive(Serialize)]
struct Reviewed<'a> {
    ok: bool,
    status: &'a str,
}

fn reviewed(status: &str) -> Result<Reply, Fail> {
    Reply::json(&Reviewed { ok: true, status })
}

struct Request {
    user: String,
    kind: String,
    amount: i32,
    tier: Option<String>,
    months: Option<i32>,
    status: String,
}

/// `getCreatorEarnings`, as far as a review asks: whether more was redeemed than was earned.
async fn overdrawn(tx: &Tx, user: &str) -> Result<bool, Fail> {
    let sql = r#"select
        coalesce((select sum(amount) from coin_transaction where "recipientId" = $1 and amount > 0
            and (type::text in ('TIP', 'MEMBERSHIP') or type::text = 'PURCHASE'
                and "entityType" in ('storefront', 'rmhark', 'build'))), 0)::bigint,
        coalesce((select sum("amountCoins") from redemption_request where "userId" = $1
            and status::text <> 'REJECTED'), 0)::bigint"#;
    let row = tx.one("redemption.earnings", sql, &[&user]).await?.ok_or_else(|| Fail::broke("no sums"))?;
    Ok(row.try_get::<_, i64>(1)? > row.try_get::<_, i64>(0)?)
}

/// `grantSubMonths`: months on top of a plan of the same tier that still runs.
async fn grant(tx: &Tx, user: &str, tier: &str, months: i32) -> Result<(), Fail> {
    let now = At::now();
    let sql = r#"select id, "expiresAt" from gift_membership where "userId" = $1 and tier = $2 and "expiresAt" > $3
        order by "expiresAt" desc limit 1"#;
    let existing = tx.one("giftMembership.running", sql, &[&user, &tier, &now]).await?;
    let added = i64::from(months) * 30 * DAY;
    match existing {
        Some(row) => {
            let id: String = row.try_get(0)?;
            let until: At = row.try_get(1)?;
            let until = until.plus(added);
            let sql = r#"update gift_membership set "expiresAt" = $2 where id = $1"#;
            tx.all("giftMembership.extend", sql, &[&id, &until]).await?;
        }
        None => {
            let until = now.plus(added);
            let sql = r#"insert into gift_membership (id, "userId", "gifterId", tier, "expiresAt")
                values ($1, $2, null, $3, $4)"#;
            tx.all("giftMembership.create", sql, &[&id::cuid(), &user, &tier, &until]).await?;
        }
    }
    Ok(())
}

async fn redemption(ctx: Ctx, review: Review) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let request = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let sql = r#"select "userId", kind::text, "amountCoins", "tierGranted", "monthsGranted", status::text
        from redemption_request where id = $1"#;
    let Some(row) = tx.one("redemptionRequest.byId", sql, &[&request]).await? else {
        return Ok(Reply::error(404, "Request not found"));
    };
    let found = Request {
        user: row.try_get(0)?,
        kind: row.try_get(1)?,
        amount: row.try_get(2)?,
        tier: row.try_get(3)?,
        months: row.try_get(4)?,
        status: row.try_get(5)?,
    };
    if found.status == "FULFILLED" || found.status == "REJECTED" {
        return reviewed(&found.status);
    }
    let now = At::now();
    let status = if review.action == "reject" {
        let sql = r#"update redemption_request set status = 'REJECTED', "reviewedById" = $3, "reviewNote" = $4,
            "reviewedAt" = $5 where id = $1 and status::text = $2 returning 1"#;
        let args: [&dyn crate::db::Arg; 5] = [&request, &found.status, &admin, &review.note, &now];
        if tx.all("redemptionRequest.reject", sql, &args).await?.is_empty() {
            return current(&tx, request, &found.status).await;
        }
        let key = format!("redemption-refund:{request}");
        let mut refund = Move::new(Kind::Reward).note("Redemption rejected refund").key(&key);
        refund.entity_type = Some("redemption");
        coins::credit(&tx, &found.user, i64::from(found.amount), refund).await.map_err(failed)?;
        "REJECTED"
    } else {
        let terminal = review.action == "fulfill" || found.kind == "SUB_CREDIT";
        if !terminal && found.status == "APPROVED" {
            return reviewed("APPROVED");
        }
        if found.status == "PENDING" {
            let key = format!("redeem:{}", found.user);
            tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
            if overdrawn(&tx, &found.user).await? {
                return Ok(Reply::error(
                    409,
                    "This request exceeds the coins the creator earned from creator activity. Reject it to refund them.",
                ));
            }
        }
        let status = if terminal { "FULFILLED" } else { "APPROVED" };
        let fulfilled = terminal.then_some(now);
        let sql = r#"update redemption_request set status = $3::text::"RedemptionStatus", "reviewedById" = $4,
            "reviewNote" = coalesce($5, "reviewNote"), "externalRef" = coalesce($6, "externalRef"), "reviewedAt" = $7,
            "fulfilledAt" = coalesce($8, "fulfilledAt") where id = $1 and status::text = $2 returning 1"#;
        let args: [&dyn crate::db::Arg; 8] =
            [&request, &found.status, &status, &admin, &review.note, &review.reference, &now, &fulfilled];
        if tx.all("redemptionRequest.review", sql, &args).await?.is_empty() {
            return current(&tx, request, &found.status).await;
        }
        if found.status == "PENDING"
            && found.kind == "SUB_CREDIT"
            && let Some(tier) = found.tier.as_deref().filter(|tier| !tier.is_empty())
            && let Some(months) = found.months.filter(|months| *months != 0)
        {
            grant(&tx, &found.user, tier, months).await?;
        }
        status
    };
    tx.commit().await?;
    let action = format!("redemption.{}", review.action);
    log_action(&ctx, &admin, &action, "redemption", request, None).await;
    if found.kind == "SUB_CREDIT" && status == "FULFILLED" {
        ctx.cache.drop_key(&format!("entitlements:tier:{}", found.user)).await;
    }
    let key = match status {
        "REJECTED" => "redemption-declined",
        "FULFILLED" => "redemption-fulfilled",
        _ => "redemption-approved",
    };
    let notice = Notice {
        entity: Some(("redemption", request)),
        preview: Preview::key(key, Vec::new()),
        link: Some("/create/earnings"),
        ..Notice::new(&found.user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    reviewed(status)
}

/// The status a lost race left behind.
async fn current(tx: &Tx, request: &str, fallback: &str) -> Result<Reply, Fail> {
    let sql = "select status::text from redemption_request where id = $1";
    let found = tx.one("redemptionRequest.status", sql, &[&request]).await?;
    let status = found.map(|row| row.try_get::<_, String>(0)).transpose()?;
    reviewed(status.as_deref().unwrap_or(fallback))
}

struct Moderate(bool);

impl Input for Moderate {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || object(given.body)?.must("action", one_of(&["approve", "deny"]));
        read().map(|action| Moderate(action == "approve")).map_err(|_| invalid())
    }
}

#[derive(Serialize)]
struct Moderated<'a> {
    ok: bool,
    status: &'a str,
}

async fn moderate(ctx: Ctx, Moderate(approve): Moderate) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let market = ctx.param("id");
    let not_pending = || Ok(Reply::error(400, "Only pending markets can be moderated"));
    let sql = "select status::text from prediction where id = $1";
    let Some(row) = ctx.db.one("prediction.status", sql, &[&market]).await? else {
        return Ok(Reply::error(404, "Market not found"));
    };
    if row.try_get::<_, String>(0)? != "PENDING" {
        return not_pending();
    }
    let status = if approve { "OPEN" } else { "DENIED" };
    let now = At::now();
    let sql = r#"update prediction set status = $2::text::"PredictionStatus", "updatedAt" = $3
        where id = $1 and status = 'PENDING' returning title"#;
    let Some(row) = ctx.db.one("prediction.moderate", sql, &[&market, &status, &now]).await? else {
        return not_pending();
    };
    let title: String = row.try_get(0)?;
    let action = if approve { "prediction.approve" } else { "prediction.deny" };
    log_action(&ctx, &admin, action, "prediction", market, Some(&title)).await;
    Reply::json(&Moderated { ok: true, status })
}

struct Outcome(&'static str);

impl Input for Outcome {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || object(given.body)?.must("outcome", one_of(&["YES", "NO"]));
        read().map(Outcome).map_err(|_| invalid())
    }
}

#[derive(Serialize)]
struct Resolved {
    ok: bool,
    resolved: bool,
    payouts: i64,
}

async fn settle_market(ctx: &Ctx, market: &str, outcome: &str) -> Result<Option<Resolved>, Fail> {
    let tx = ctx.db.begin().await?;
    let sql = "select status::text from prediction where id = $1";
    let row = tx.one("prediction.status", sql, &[&market]).await?;
    let status: String = match row {
        Some(row) => row.try_get(0)?,
        None => return Err(Reply::error(404, "Market not found").into()),
    };
    if status == "RESOLVED_YES" || status == "RESOLVED_NO" {
        return Ok(None);
    }
    if status != "OPEN" {
        return Err(Reply::error(400, "Only open markets can be resolved").into());
    }
    let resolved = if outcome == "YES" { "RESOLVED_YES" } else { "RESOLVED_NO" };
    let now = At::now();
    let sql = r#"update prediction set status = $2::text::"PredictionStatus", "resolvedAt" = $3, "updatedAt" = $3
        where id = $1 and status = 'OPEN' returning 1"#;
    if tx.all("prediction.resolve", sql, &[&market, &resolved, &now]).await?.is_empty() {
        return Ok(None);
    }
    let sql = r#"select id, "userId", "yesShares", "noShares" from prediction_position where "predictionId" = $1"#;
    let mut total = 0;
    for position in tx.all("predictionPosition.of", sql, &[&market]).await? {
        let id: String = position.try_get(0)?;
        let user: String = position.try_get(1)?;
        let shares: f64 = position.try_get(if outcome == "YES" { 2 } else { 3 })?;
        let payout = (shares + 0.5).floor() as i64;
        if payout > 0 {
            total += payout;
            let key = format!("prediction-payout:{id}");
            let paid = Move::new(Kind::Wager).note("Prediction payout").about("prediction", market).key(&key);
            coins::credit(&tx, &user, payout, paid).await.map_err(failed)?;
        }
        let sql = r#"update prediction_position set settled = true, "updatedAt" = $2 where id = $1"#;
        tx.all("predictionPosition.settle", sql, &[&id, &At::now()]).await?;
    }
    tx.commit().await?;
    Ok(Some(Resolved { ok: true, resolved: true, payouts: total }))
}

async fn resolve(ctx: Ctx, Outcome(outcome): Outcome) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let market = ctx.param("id");
    let done = settle_market(&ctx, market, outcome).await?;
    let done = done.unwrap_or(Resolved { ok: true, resolved: false, payouts: 0 });
    let detail = format!("{outcome} (paid {} coins)", done.payouts);
    log_action(&ctx, &admin, "prediction.resolve", "prediction", market, Some(&detail)).await;
    Reply::json(&done)
}

struct Verdict {
    winner: Option<String>,
    note: Option<String>,
}

impl Input for Verdict {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Self, No> {
            let body = object(given.body)?;
            let winner =
                body.must("winnerId", |value| if value.is_null() { Ok(None) } else { text(1..=64)(value).map(Some) })?;
            let note = body.maybe("note", text(0..=500))?.filter(|note| !note.is_empty());
            Ok(Verdict { winner: winner.map(str::to_owned), note: note.map(str::to_owned) })
        };
        read().map_err(|_| invalid())
    }
}

#[derive(Serialize)]
struct Adjudicated {
    ok: bool,
    status: &'static str,
}

struct Match {
    challenger: String,
    opponent: Option<String>,
    stake: i32,
    pot: i32,
    rake_bps: i32,
    status: String,
}

async fn find(tx: &Tx, wager: &str) -> Result<Match, Fail> {
    let sql = r#"select "challengerId", "opponentId", "stakeCoins", "potCoins", "rakeBps", status::text
        from wager_match where id = $1"#;
    let Some(row) = tx.one("wagerMatch.byId", sql, &[&wager]).await? else {
        return Err(Reply::error(404, "Match not found").into());
    };
    Ok(Match {
        challenger: row.try_get(0)?,
        opponent: row.try_get(1)?,
        stake: row.try_get(2)?,
        pot: row.try_get(3)?,
        rake_bps: row.try_get(4)?,
        status: row.try_get(5)?,
    })
}

/// `wagerEscrow.credit`: the coins and their row of the ledger.
async fn pay(tx: &Tx, user: &str, amount: i32, wager: &str, note: &str, key: &str) -> Result<(), Fail> {
    if amount <= 0 {
        return Ok(());
    }
    let now = At::now();
    let amount = i64::from(amount);
    let sql = r#"insert into user_profile (id, "userId", coins, "updatedAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set coins = user_profile.coins + $5, "updatedAt" = $4"#;
    let fresh = coins::STARTING_BALANCE + amount;
    tx.all("wager.credit", sql, &[&id::cuid(), &user, &fresh, &now, &amount]).await?;
    let sql = r#"insert into coin_transaction (id, "senderId", "recipientId", amount, type, note, "entityType",
        "entityId", "idempotencyKey") values ($1, null, $2, $3, 'WAGER', $4, 'wager', $5, $6)"#;
    let args: [&dyn crate::db::Arg; 6] =
        [&id::cuid(), &user, &amount, &js::head(note, 280), &js::head(wager, 64), &js::head(key, 128)];
    tx.all("wager.record", sql, &args).await?;
    Ok(())
}

async fn wager(ctx: Ctx, verdict: Verdict) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let wager = ctx.param("id");
    let sql = "select 1 from wager_match where id = $1";
    if ctx.db.one("wagerMatch.exists", sql, &[&wager]).await?.is_none() {
        return Ok(Reply::error(404, "Match not found"));
    }
    if let Some(note) = &verdict.note {
        let sql = r#"update wager_match set "adminNote" = $2, "updatedAt" = $3 where id = $1"#;
        ctx.db.all("wagerMatch.note", sql, &[&wager, note, &At::now()]).await?;
    }
    let mut won = None;
    let status = match &verdict.winner {
        None => {
            let tx = ctx.db.begin().await?;
            let found = find(&tx, wager).await?;
            if ["OPEN", "ACCEPTED", "LIVE", "DISPUTED"].contains(&found.status.as_str()) {
                let sql = r#"update wager_match set status = 'CANCELLED', "potCoins" = 0, "resultSource" = 'admin',
                    "updatedAt" = $3 where id = $1 and status::text = $2 returning 1"#;
                if !tx.all("wagerMatch.void", sql, &[&wager, &found.status, &At::now()]).await?.is_empty() {
                    let opponent = found.opponent.as_deref().filter(|_| found.status != "OPEN");
                    for user in [Some(found.challenger.as_str()), opponent].into_iter().flatten() {
                        let key = format!("wager:{wager}:refund:{user}");
                        pay(&tx, user, found.stake, wager, "Wager voided refund", &key).await?;
                    }
                }
            }
            tx.commit().await?;
            "voided"
        }
        Some(winner) => {
            let tx = ctx.db.begin().await?;
            let found = find(&tx, wager).await?;
            if found.status != "SETTLED" {
                if !["ACCEPTED", "LIVE", "DISPUTED"].contains(&found.status.as_str()) {
                    return Ok(Reply::error(409, "Match is not in a settleable state"));
                }
                if *winner != found.challenger && Some(winner) != found.opponent.as_ref() {
                    return Ok(Reply::error(400, "Winner must be a participant"));
                }
                let rake = (i64::from(found.pot) * i64::from(found.rake_bps)).div_euclid(10_000);
                let payout = i32::try_from(i64::from(found.pot) - rake).map_err(Fail::broke)?;
                let sql = r#"update wager_match set status = 'SETTLED', "winnerId" = $2, "resultSource" = 'admin',
                    "potCoins" = 0, "settledAt" = $3, "updatedAt" = $3
                    where id = $1 and status in ('ACCEPTED', 'LIVE', 'DISPUTED') returning 1"#;
                if !tx.all("wagerMatch.settle", sql, &[&wager, winner, &At::now()]).await?.is_empty() {
                    let key = format!("wager:{wager}:payout");
                    pay(&tx, winner, payout, wager, "Wager won (admin)", &key).await?;
                    won = Some((winner.clone(), payout));
                }
            }
            tx.commit().await?;
            "settled"
        }
    };
    if let Some((winner, payout)) = won {
        let notice = Notice {
            entity: Some(("wager", wager)),
            preview: Preview::key("wager-won", vec![("coins", crate::notify::Param::Number(f64::from(payout)))]),
            link: None,
            ..Notice::new(&winner, Type::System)
        };
        let link = format!("/wager/{wager}");
        notify::create(&ctx.app, &Notice { link: Some(&link), ..notice }).await;
    }
    let detail = verdict.winner.as_ref().map_or_else(|| "voided".to_owned(), |winner| format!("winner {winner}"));
    log_action(&ctx, &admin, "wager.adjudicate", "wager", wager, Some(&detail)).await;
    Reply::json(&Adjudicated { ok: true, status })
}
