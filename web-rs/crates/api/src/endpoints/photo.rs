//! Voting on the photo of the day and taking one down (`castVote`, `removeNomination`, `lib/delight/photo.server.ts`).
//! The board and putting a photo up deal in pictures and stay with Node.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::{Json, Reply};
use crate::valid::{object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/photo-of-the-day/vote", vote).limit(WRITE),
        endpoint(Method::DELETE, "/api/photo-of-the-day/$id", remove).limit(WRITE),
    ]
}

struct Ballot(String);

impl Input for Ballot {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Ballot(object(given.body)?.must("nominationId", text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// One vote a member a day, never for their own.
async fn vote(ctx: Ctx, Ballot(nomination): Ballot) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let today = At::now().to_string()[..10].to_owned();
    let sql = r#"select "userId", "dayKey"::text from photo_nomination where id = $1"#;
    let row = ctx.db.one("photoNomination.one", sql, &[&nomination]).await?;
    let found: Option<(String, String)> =
        row.map(|row| Ok::<_, Fail>((row.try_get(0)?, row.try_get(1)?))).transpose()?;
    let Some((owner, _)) = found.filter(|(_, day)| *day == today) else {
        return Err(Reply::error(404, "That photo is not on today’s board").into());
    };
    if &owner == me {
        return Err(Reply::error(400, "You cannot vote for your own photo").into());
    }
    let written = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into photo_vote (id, "nominationId", "userId", "dayKey") values ($1, $2, $3, $4)"#;
        let args: [&dyn Arg; 4] = [&id::cuid(), &nomination, me, &today];
        tx.all("photoVote.add", sql, &args).await?;
        let sql = r#"update photo_nomination set votes = votes + 1 where id = $1"#;
        tx.all("photoNomination.vote", sql, &[&nomination]).await?;
        tx.commit().await
    };
    // Node calls every failure here a second vote: it is the unique day's.
    if written.await.is_err() {
        return Err(Reply::error(409, "You already voted today").into());
    }
    Ok(Json(Done { ok: true }))
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let mine = if ctx.is_admin() { "" } else { r#" and "userId" = $2"# };
    let sql = format!("delete from photo_nomination where id = $1{mine} returning id");
    let id = ctx.param("id");
    let args: [&dyn Arg; 2] = [&id, &ctx.me()?.id];
    let args = if ctx.is_admin() { &args[..1] } else { &args[..] };
    if ctx.db.all("photoNomination.remove", &sql, args).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}
