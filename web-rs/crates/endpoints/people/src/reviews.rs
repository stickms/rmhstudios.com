//! Whether a game's review helped (`lib/games/meta.server.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::Reply;
use crate::valid;

const VOTE: Limit = Limit::new("review-vote", 30.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/reviews/$id/vote", vote).limit(VOTE),
        endpoint(Method::DELETE, "/api/reviews/$id/vote", unvote),
    ]
}

/// `reviewVoteSchema`.
struct Vote(bool);

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Vote(valid::object(given.body)?.must("helpful", valid::boolean)?))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn vote(ctx: Ctx, Vote(helpful): Vote) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let review = ctx.param("id");
    let sql = r#"select "userId", "moderatedAt" is not null from game_review where id = $1"#;
    let found = ctx.db.one("gameReview.one", sql, &[&review]).await?;
    let author = match found {
        Some(row) if !row.try_get::<_, bool>(1)? => row.try_get::<_, String>(0)?,
        _ => return Ok(Reply::error(404, "NOT_FOUND")),
    };
    if author == *me {
        return Ok(Reply::error(400, "OWN_REVIEW"));
    }
    let sql = r#"insert into game_review_vote ("reviewId", "userId", helpful) values ($1, $2, $3)
        on conflict ("reviewId", "userId") do update set helpful = excluded.helpful"#;
    ctx.db.all("gameReviewVote.upsert", sql, &[&review, me, &helpful]).await?;
    Reply::json(&Done { ok: true })
}

async fn unvote(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from game_review_vote where "reviewId" = $1 and "userId" = $2"#;
    ctx.db.all("gameReviewVote.delete", sql, &[&ctx.param("id"), me]).await?;
    Reply::json(&Done { ok: true })
}
