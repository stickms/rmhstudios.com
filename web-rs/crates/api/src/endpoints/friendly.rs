//! Answering an unranked challenge (`actOnFriendly`, `lib/competitive/friendly.server.ts`). No rating is read or
//! written. Sending one notifies, and the list builds launch addresses from the games' catalogue: both stay with Node.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::WRITE;
use crate::reply::{Json, Reply};
use crate::valid::{object, one_of};

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/friendly/$id", act).limit(WRITE)]
}

enum Action {
    Accept,
    Decline,
    Report { won: bool },
}

impl Input for Action {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(match fields.must("action", one_of(&["accept", "decline", "report"]))? {
            "accept" => Action::Accept,
            "decline" => Action::Decline,
            _ => Action::Report { won: fields.must("result", one_of(&["win", "loss"]))? == "win" },
        })
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn act(ctx: Ctx, action: Action) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let sql = r#"select "challengerId", "opponentId", status::text from friendly_challenge where id = $1"#;
    let row = ctx.db.one("friendlyChallenge.one", sql, &[&id]).await?;
    let not_found = || Fail::from(Reply::error(404, "Challenge not found"));
    let row = row.ok_or_else(not_found)?;
    let (challenger, opponent): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let status: String = row.try_get(2)?;
    if &challenger != me && &opponent != me {
        return Err(not_found());
    }
    match action {
        Action::Accept | Action::Decline => {
            if &opponent != me {
                return Err(Reply::error(403, "Only the opponent can respond").into());
            }
            if status != "pending" {
                return Err(Reply::error(409, "Already answered").into());
            }
            let answer = if matches!(action, Action::Accept) { "accepted" } else { "declined" };
            let sql = r#"update friendly_challenge set status = $2 where id = $1 and status = 'pending'"#;
            ctx.db.all("friendlyChallenge.answer", sql, &[&id, &answer]).await?;
        }
        Action::Report { won } => {
            if status != "accepted" {
                return Err(Reply::error(409, "Challenge is not active").into());
            }
            let other = if &challenger == me { &opponent } else { &challenger };
            let winner = if won { me } else { other };
            let sql = r#"update friendly_challenge set status = 'done', "winnerId" = $2, "resolvedAt" = $3
                where id = $1 and status = 'accepted'"#;
            let args: [&dyn Arg; 3] = [&id, winner, &At::now()];
            ctx.db.all("friendlyChallenge.report", sql, &args).await?;
        }
    }
    Ok(Json(Done { ok: true }))
}
