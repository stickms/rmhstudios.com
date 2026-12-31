//! A vote on a translation somebody suggested (`toggleVote`, `lib/delight/translate.server.ts`). Listing and suggesting
//! read every language's whole catalog, which the build does not hand to Rust: they are Node's.

use http::Method;
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::limit::WRITE;
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/translate/vote", vote).limit(WRITE)]
}

struct Suggestion(String);

impl Input for Suggestion {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Suggestion(valid::object(given.body)?.must("suggestionId", valid::text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Voted {
    voted: bool,
}

/// The vote and the count, together. False when the vote to take back has gone.
async fn toggle(tx: &Tx, had: Option<&String>, suggestion: &String, member: &String) -> Result<bool, Fail> {
    let step: i32 = match had {
        Some(vote) => {
            let sql = "delete from translation_vote where id = $1 returning id";
            if tx.all("translate.unvote", sql, &[vote]).await?.is_empty() {
                return Ok(false);
            }
            -1
        }
        None => {
            let sql = r#"insert into translation_vote (id, "suggestionId", "userId") values ($1, $2, $3)"#;
            let args: [&dyn Arg; 3] = [&crate::id::cuid(), suggestion, member];
            tx.all("translate.vote", sql, &args).await?;
            1
        }
    };
    let sql = "update translation_suggestion set votes = votes + $2 where id = $1 returning id";
    let args: [&dyn Arg; 2] = [suggestion, &step];
    Ok(!tx.all("translate.count", sql, &args).await?.is_empty())
}

async fn vote(ctx: Ctx, Suggestion(id): Suggestion) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let cannot = || Ok(Reply::error(400, "Cannot vote on that"));
    let sql = r#"select "userId", status from translation_suggestion where id = $1"#;
    let Some(row) = ctx.db.one("translate.suggestion", sql, &[&id]).await? else { return cannot() };
    if row.try_get::<_, String>(0)? == member || row.try_get::<_, String>(1)? != "open" {
        return cannot();
    }
    let sql = r#"select id from translation_vote where "suggestionId" = $1 and "userId" = $2"#;
    let args: [&dyn Arg; 2] = [&id, &member];
    let had: Option<String> = ctx.db.one("translate.had", sql, &args).await?.map(|row| row.try_get(0)).transpose()?;
    // Whatever goes wrong inside, a second vote at the same moment above all, is this refusal.
    let tx = ctx.db.begin().await?;
    if !matches!(toggle(&tx, had.as_ref(), &id, &member).await, Ok(true)) || tx.commit().await.is_err() {
        return cannot();
    }
    Reply::json(&Voted { voted: had.is_none() })
}
