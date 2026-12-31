//! The claims of a finished quest (`lib/battlepass/api/quests.$id.claim.server.ts`) and of a day's arcade challenge
//! (`lib/arcade/api/arcade.claim.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::progress::{self, Reward};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/quests/$id/claim", quest).limit(Limit::new("quest-claim", 30.0, 60_000)),
        endpoint(Method::POST, "/api/arcade/claim", challenge)
            .limit(Limit::new("arcade-claim", 30.0, 60_000))
            .empty_body(),
    ]
}

#[derive(Serialize)]
struct Claimed {
    success: bool,
    xp: i64,
    coins: i64,
}

fn claimed(reward: Option<Reward>, no: &str) -> Result<Reply, Fail> {
    match reward {
        Some(Reward { xp, coins }) => Reply::json(&Claimed { success: true, xp, coins }),
        None => Ok(Reply::error(400, no)),
    }
}

async fn quest(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let reward = progress::claim_quest(&ctx.app, &ctx.me()?.id, ctx.param("id")).await?;
    claimed(reward, "Quest not claimable")
}

struct Challenge(String);

impl Input for Challenge {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body).map_err(|_| Invalid::Body)?;
        let id = body.must("challengeId", valid::text(1..=64)).map_err(|_| Invalid::Body)?;
        Ok(Challenge(id.to_owned()))
    }
}

async fn challenge(ctx: Ctx, asked: Challenge) -> Result<Reply, Fail> {
    let reward = progress::claim_challenge(&ctx.app, &ctx.me()?.id, &asked.0).await?;
    claimed(reward, "Challenge not claimable")
}
