//! Community goal pots: the list and an admin's new one (`lib/economy/community-goal.server.ts`). A pledge, a cancel
//! and a delivery move coins or tell the pledgers, and stay Node's.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};

use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{self, No};
use crate::zod;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/community-goals", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/community-goals", open).for_whom(Who::Admin).limit(WRITE),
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
