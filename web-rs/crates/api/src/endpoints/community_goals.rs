//! The community goals and what the reader pledged to them (`lib/economy/community-goal.server.ts`,
//! `listCommunityGoals`). Read only: pledging and refunding stay with Node.

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/community-goals", goals).for_whom(Who::Anybody).limit(READ)]
}

#[derive(Serialize)]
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
    my_pledge: i64,
    my_refunded: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Goals {
    goals: Vec<Goal>,
    viewer_is_admin: bool,
}

async fn goals(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select g.id, g.title, g.description, g.unlock, g."targetCoins", g."raisedCoins", g.deadline, g.status,
            (select count(distinct p."userId") from community_goal_pledge p where p."goalId" = g.id)
        from community_goal g order by g."createdAt" desc, g.id limit 20"#;
    let rows = ctx.db.all("communityGoal.list", sql, &[]).await?;
    let mut mine: HashMap<String, (i64, i64)> = HashMap::new();
    if let Some(user) = ctx.member()
        && !rows.is_empty()
    {
        let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
        let sql = r#"select "goalId", coins, "refundedAt" is not null from community_goal_pledge
            where "userId" = $1 and "goalId" = any($2) order by id limit 500"#;
        for row in ctx.db.all("communityGoalPledge.mine", sql, &[&user.id, &ids]).await? {
            let sums = mine.entry(row.try_get(0)?).or_default();
            let coins = i64::from(row.try_get::<_, i32>(1)?);
            if row.try_get(2)? {
                sums.1 += coins;
            } else {
                sums.0 += coins;
            }
        }
    }
    let goal = |row: &Row| {
        let id: String = row.try_get(0)?;
        let (my_pledge, my_refunded) = mine.get(&id).copied().unwrap_or_default();
        Ok(Goal {
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            unlock: row.try_get(3)?,
            target_coins: row.try_get(4)?,
            raised_coins: row.try_get(5)?,
            deadline: row.try_get(6)?,
            status: row.try_get(7)?,
            pledgers: row.try_get(8)?,
            my_pledge,
            my_refunded,
            id,
        })
    };
    let goals = Goals { goals: rows.iter().map(goal).collect::<Result<_, Fail>>()?, viewer_is_admin: ctx.is_admin() };
    Ok(Reply::json(&goals)?.header(header::CACHE_CONTROL, "private, no-store"))
}
