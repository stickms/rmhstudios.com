//! Community goal pots (`lib/economy/community-goal.server.ts`): the list, an admin's new one, a pledge, a cancel that
//! pays every pledge back and a delivery. The deadline sweep is the worker's.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::coins::{self, Kind, Move};
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{self, No};
use crate::zod;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/community-goals", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/community-goals", open).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/community-goals/$id/pledge", pledge)
            .limit(Limit::new("cgoal-pledge", 20.0, 60_000).by_member())
            .idempotent(),
        endpoint(Method::POST, "/api/community-goals/$id/admin", settle).for_whom(Who::Admin).limit(WRITE),
    ]
}

const LIST_KEY: &str = "cgoal:list";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Goal {
    id: String,
    title: String,
    description: String,
    unlock: String,
    target_coins: i32,
    raised_coins: i32,
    deadline: At,
    status: String,
    pledgers: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine<'a> {
    #[serde(flatten)]
    goal: &'a Goal,
    my_pledge: i64,
    my_refunded: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed<'a> {
    goals: Vec<Mine<'a>>,
    viewer_is_admin: bool,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let load = async || {
        let sql = r#"select g.id, g.title, g.description, g.unlock, g."targetCoins", g."raisedCoins", g.deadline,
                g.status, (select count(distinct p."userId") from community_goal_pledge p where p."goalId" = g.id)
            from community_goal g order by g."createdAt" desc, g.id limit 20"#;
        let rows = ctx.db.all("communityGoal.list", sql, &[]).await?;
        rows.iter()
            .map(|row| {
                Ok(Goal {
                    id: row.try_get(0)?,
                    title: row.try_get(1)?,
                    description: row.try_get(2)?,
                    unlock: row.try_get(3)?,
                    target_coins: row.try_get(4)?,
                    raised_coins: row.try_get(5)?,
                    deadline: row.try_get(6)?,
                    status: row.try_get(7)?,
                    pledgers: row.try_get(8)?,
                })
            })
            .collect::<Result<Vec<_>, Fail>>()
    };
    // In this process only, as Node keeps it; both forget it when either drops the key.
    let goals = ctx.cache.get(LIST_KEY, Keep::ms(10_000).here(), load).await?;
    let mut mine: HashMap<String, (i64, i64)> = HashMap::new();
    if let Some(user) = ctx.member()
        && !goals.is_empty()
    {
        let ids: Vec<&str> = goals.iter().map(|goal| goal.id.as_str()).collect();
        let sql = r#"select "goalId", coins, "refundedAt" is not null from community_goal_pledge
            where "userId" = $1 and "goalId" = any($2) limit 500"#;
        for row in ctx.db.all("communityGoalPledge.mine", sql, &[&user.id, &ids]).await? {
            let entry = mine.entry(row.try_get(0)?).or_default();
            let coins = i64::from(row.try_get::<_, i32>(1)?);
            if row.try_get(2)? {
                entry.1 += coins;
            } else {
                entry.0 += coins;
            }
        }
    }
    let goals = goals.iter().map(|goal| {
        let (my_pledge, my_refunded) = mine.get(&goal.id).copied().unwrap_or_default();
        Mine { goal, my_pledge, my_refunded }
    });
    let body = Listed { goals: goals.collect(), viewer_is_admin: ctx.is_admin() };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `createCommunityGoalSchema`.
struct New {
    title: String,
    description: String,
    unlock: String,
    target: i32,
    deadline: At,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let target = fields.must("targetCoins", valid::integer(100..=10_000_000))?;
        Ok(New {
            title: fields.must("title", valid::trimmed(3..=120))?.to_owned(),
            description: fields.maybe("description", valid::trimmed(0..=600))?.unwrap_or_default().to_owned(),
            unlock: fields.must("unlock", valid::trimmed(2..=160))?.to_owned(),
            target: i32::try_from(target).map_err(|_| No)?,
            deadline: fields.must("deadline", |v| v.as_str().and_then(zod::moment).ok_or(No))?,
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn open(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let ahead = new.deadline.0 - At::now().0;
    if !(3_600_000..=366 * DAY).contains(&ahead) {
        return Err(Reply::error(400, "BAD_DEADLINE").into());
    }
    let id = id::cuid();
    let sql = r#"insert into community_goal
            (id, title, description, unlock, "targetCoins", deadline, "createdById")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] =
        [&id, &new.title, &new.description, &new.unlock, &new.target, &new.deadline, &me];
    ctx.db.all("communityGoal.create", sql, &args).await?;
    ctx.cache.drop_key(LIST_KEY).await;
    // `logAdminAction`, which never fails the action.
    let detail = format!("{} — {} coins", new.title, new.target);
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, 'community_goal.create', 'community_goal', $3, $4)"#;
    let args: [&dyn crate::db::Arg; 4] = [&id::cuid(), &me, &id, &js::head(&detail, 500)];
    if let Err(fail) = ctx.db.all("adminAuditLog.create", sql, &args).await {
        eprintln!("[audit] failed to log action: {fail:?}");
    }
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

/// `pledgeSchema`.
struct Pledge(i64);

impl Input for Pledge {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Pledge(valid::object(given.body)?.must("coins", valid::integer(1..=1_000_000))?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pledged {
    ok: bool,
    raised_coins: i32,
    target_coins: i32,
    funded: bool,
    balance: i64,
}

#[derive(Serialize)]
struct Remaining {
    error: &'static str,
    remaining: i32,
}

/// `pledgeToGoal`: the pledge, the goal's total and the debit, together or not at all.
async fn pledge(ctx: Ctx, Pledge(coins): Pledge) -> Result<Reply, Fail> {
    let (me, goal) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let refused = |status, error| Fail::from(Reply::error(status, error));
    let amount = i32::try_from(coins).map_err(Fail::broke)?;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    let sql = r#"select status::text, deadline, "targetCoins", "raisedCoins" from community_goal where id = $1"#;
    let Some(row) = tx.one("communityGoal.forPledge", sql, &[&goal]).await? else {
        return Err(refused(404, "NOT_FOUND"));
    };
    let (status, deadline): (&str, At) = (row.try_get(0)?, row.try_get(1)?);
    let (target, raised): (i32, i32) = (row.try_get(2)?, row.try_get(3)?);
    if status != "OPEN" || deadline.0 <= now.0 {
        return Err(refused(400, "CLOSED"));
    }
    if amount > target - raised {
        let body = Remaining { error: "EXCEEDS_REMAINING", remaining: target - raised };
        return Err(Reply::json(&body)?.status(StatusCode::BAD_REQUEST).into());
    }
    let sql = r#"update community_goal set "raisedCoins" = "raisedCoins" + $2
        where id = $1 and status = 'OPEN' and deadline > $3 and "raisedCoins" <= $4 returning id"#;
    let args: [&dyn Arg; 4] = [&goal, &amount, &now, &(target - amount)];
    if tx.all("communityGoal.claim", sql, &args).await?.is_empty() {
        return Err(refused(409, "GOAL_CHANGED"));
    }
    let sql = r#"insert into community_goal_pledge ("goalId", "userId", coins) values ($1, $2, $3) returning id"#;
    let args: [&dyn Arg; 3] = [&goal, &me, &amount];
    let row = tx.one("communityGoalPledge.create", sql, &args).await?;
    let number: i64 = row.ok_or_else(|| Fail::broke("a pledge that was not written"))?.try_get(0)?;
    let key = format!("cgoal-pledge:{number}");
    let held = Move::new(Kind::Gift).note("Community goal pledge").about("cgoal", &goal).key(&key);
    match coins::debit(&tx, &me, coins, held).await {
        Ok(_) => {}
        Err(coins::Error::Insufficient { .. }) => return Err(refused(400, "INSUFFICIENT_COINS")),
        Err(error) => return Err(error.into()),
    }
    let sql = r#"select "raisedCoins" from community_goal where id = $1"#;
    let total = match tx.one("communityGoal.raised", sql, &[&goal]).await? {
        Some(row) => row.try_get(0)?,
        None => raised + amount,
    };
    let mut funded = false;
    if total >= target {
        let sql = r#"update community_goal set status = 'FUNDED', "fundedAt" = $2
            where id = $1 and status = 'OPEN' returning id"#;
        let args: [&dyn Arg; 2] = [&goal, &now];
        funded = !tx.all("communityGoal.funded", sql, &args).await?.is_empty();
    }
    let sql = r#"select coins from user_profile where "userId" = $1"#;
    let balance = match tx.one("userProfile.coins", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    tx.commit().await?;
    ctx.cache.drop_key(LIST_KEY).await;
    if funded {
        tell_pledgers(&ctx, &goal, "goal-funded").await;
    }
    Reply::json(&Pledged { ok: true, raised_coins: total, target_coins: target, funded, balance })
}

/// `notifyPledgers`, which never fails what it tells of.
async fn tell_pledgers(ctx: &Ctx, goal: &str, key: &str) {
    let sql = r#"select distinct "userId" from community_goal_pledge where "goalId" = $1 limit 500"#;
    let rows = match ctx.db.all("communityGoalPledge.pledgers", sql, &[&goal]).await {
        Ok(rows) => rows,
        Err(error) => return eprintln!("[community-goals] notify failed: {error:?}"),
    };
    let users: Vec<String> = rows.iter().filter_map(|row| row.try_get(0).ok()).collect();
    let notices = users.iter().map(|user| async move {
        let notice = Notice {
            entity: Some(("cgoal", goal)),
            preview: Preview::key(key, Vec::new()),
            link: Some("/wallet?tab=community"),
            ..Notice::new(user, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    });
    futures_util::future::join_all(notices).await;
}

/// `goalActionSchema`.
struct Action {
    cancel: bool,
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let action = valid::object(given.body)?.must("action", valid::one_of(&["cancel", "fulfil"]))?;
        Ok(Action { cancel: action == "cancel" })
    }
}

#[derive(Serialize)]
struct Settled {
    ok: bool,
}

/// `cancelCommunityGoal` and `fulfilCommunityGoal`.
async fn settle(ctx: Ctx, Action { cancel }: Action) -> Result<Reply, Fail> {
    let (me, goal) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let now = At::now();
    let claimed = if cancel {
        let sql = r#"update community_goal set status = 'REFUNDING'
            where id = $1 and status in ('OPEN', 'FUNDED') returning id"#;
        ctx.db.all("communityGoal.cancel", sql, &[&goal]).await?
    } else {
        let sql = r#"update community_goal set status = 'FULFILLED', "fulfilledAt" = $2
            where id = $1 and status = 'FUNDED' returning id"#;
        let args: [&dyn Arg; 2] = [&goal, &now];
        ctx.db.all("communityGoal.fulfil", sql, &args).await?
    };
    if claimed.is_empty() {
        let sql = "select id from community_goal where id = $1";
        return Ok(match ctx.db.one("communityGoal.exists", sql, &[&goal]).await? {
            Some(_) => Reply::error(409, "BAD_STATE"),
            None => Reply::error(404, "NOT_FOUND"),
        });
    }
    if !cancel {
        ctx.cache.drop_key(LIST_KEY).await;
    }
    // `logAdminAction`, which never fails the action.
    let action = if cancel { "community_goal.cancel" } else { "community_goal.fulfil" };
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId")
        values ($1, $2, $3, 'community_goal', $4)"#;
    let args: [&dyn Arg; 4] = [&id::cuid(), &me, &action, &goal];
    if let Err(fail) = ctx.db.all("adminAuditLog.create", sql, &args).await {
        eprintln!("[audit] failed to log action: {fail:?}");
    }
    if cancel {
        refund(&ctx, &goal, now).await?;
        ctx.cache.drop_key(LIST_KEY).await;
    } else {
        tell_pledgers(&ctx, &goal, "goal-delivered").await;
    }
    Reply::json(&Settled { ok: true })
}

/// `refundGoal`: every outstanding pledge in a transaction of its own, claimed and then paid, so that none is paid
/// twice and a run that stops halfway can be finished.
async fn refund(ctx: &Ctx, goal: &str, now: At) -> Result<(), Fail> {
    const BATCH: usize = 200;
    loop {
        let sql = r#"select id, "userId", coins from community_goal_pledge
            where "goalId" = $1 and "refundedAt" is null order by id limit 200"#;
        let rows = ctx.db.all("communityGoalPledge.outstanding", sql, &[&goal]).await?;
        let mut progressed = false;
        for row in &rows {
            let (pledge, user, coins): (i64, String, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let tx = ctx.db.begin().await?;
            let sql = r#"update community_goal_pledge set "refundedAt" = $2
                where id = $1 and "refundedAt" is null returning id"#;
            let args: [&dyn Arg; 2] = [&pledge, &now];
            if tx.all("communityGoalPledge.refunded", sql, &args).await?.is_empty() {
                continue;
            }
            let key = format!("cgoal-refund:{pledge}");
            let back = Move::new(Kind::Gift).note("Community goal refund").about("cgoal", goal).key(&key);
            coins::credit(&tx, &user, coins.into(), back).await?;
            tx.commit().await?;
            progressed = true;
        }
        if rows.len() < BATCH || !progressed {
            break;
        }
    }
    let sql = r#"select count(*) from community_goal_pledge where "goalId" = $1 and "refundedAt" is null"#;
    let owing: i64 = match ctx.db.one("communityGoalPledge.owing", sql, &[&goal]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if owing == 0 {
        let sql = r#"update community_goal set status = 'REFUNDED', "refundedAt" = $2
            where id = $1 and status = 'REFUNDING' returning id"#;
        let args: [&dyn Arg; 2] = [&goal, &now];
        if !ctx.db.all("communityGoal.refunded", sql, &args).await?.is_empty() {
            ctx.cache.drop_key(LIST_KEY).await;
            tell_pledgers(ctx, goal, "goal-refunded").await;
        }
    }
    Ok(())
}
