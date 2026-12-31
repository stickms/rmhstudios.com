//! The take meter of a post (`lib/feed/take.server.ts`).

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};
use crate::valid::{object, one_of};
use crate::visible;

const TAKE_VOTE: Limit = Limit::new("take-vote", 30.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/take", take_state).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/rmharks/$id/take", vote_take).limit(TAKE_VOTE),
    ]
}

/// An answer that nobody may keep.
fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Take {
    is_take: bool,
    is_author: bool,
    my_vote: Option<&'static str>,
    /// The split is for the author and for who has voted. Nobody else is sent it.
    counts: Option<Split>,
}

#[derive(Serialize)]
struct Split {
    agree: i32,
    disagree: i32,
}

/// A take that the viewer may see (`canViewPost`, which asks of no block).
async fn take(app: &App, viewer: Option<&str>, post: &str) -> Result<Option<(String, i32, i32)>, Fail> {
    let mut sql =
        Sql::new(r#"select p."userId", p."takeAgreeCount", p."takeDisagreeCount" from rmheet p where p.id = "#);
    let post = sql.arg(post.to_owned());
    sql.push(&format!(r#"{post} and p."deletedAt" is null and p."isTake""#));
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    let row = sql.one(&app.db, "rmheet.take").await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?))).transpose()
}

async fn told(app: &App, viewer: Option<&str>, post: &str, of: (String, i32, i32)) -> Result<Take, Fail> {
    let (author, agree, disagree) = of;
    let my_vote = match viewer {
        Some(viewer) => {
            let sql = r#"select agree from rmheet_take_vote where "rmheetId" = $1 and "userId" = $2"#;
            let args: [&dyn Arg; 2] = [&post, &viewer];
            let row = app.db.one("rmheetTakeVote.own", sql, &args).await?;
            row.map(|row| row.try_get::<_, bool>(0)).transpose()?.map(|agree| if agree { "agree" } else { "disagree" })
        }
        None => None,
    };
    let is_author = viewer == Some(author.as_str());
    let counts = (is_author || my_vote.is_some()).then_some(Split { agree, disagree });
    Ok(Take { is_take: true, is_author, my_vote, counts })
}

fn no_take() -> Fail {
    Reply::error(404, "Take not found").into()
}

async fn take_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let post = ctx.param("id");
    let Some(of) = take(&ctx, viewer, post).await? else { return Err(no_take()) };
    unkept(&told(&ctx, viewer, post, of).await?)
}

struct Vote {
    agree: bool,
}

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let vote = object(given.body)?.must("vote", one_of(&["agree", "disagree"]))?;
        Ok(Vote { agree: vote == "agree" })
    }
}

/// One vote each, which cannot be changed, and none for the author.
async fn vote_take(ctx: Ctx, vote: Vote) -> Result<Json<Take>, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let Some((author, ..)) = take(&ctx, Some(me), post).await? else { return Err(no_take()) };
    if author == *me {
        return Err(Reply::error(403, "You cannot vote on your own take").into());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into rmheet_take_vote (id, "rmheetId", "userId", agree) values ($1, $2, $3, $4) returning id"#;
    let row = id::cuid();
    let args: [&dyn Arg; 4] = [&row, &post, me, &vote.agree];
    match tx.all("rmheetTakeVote.create", sql, &args).await {
        Ok(_) => {
            let column = if vote.agree { "takeAgreeCount" } else { "takeDisagreeCount" };
            let sql = format!(r#"update rmheet set "{column}" = "{column}" + 1, "updatedAt" = $2 where id = $1"#);
            let now = At::now();
            let args: [&dyn Arg; 2] = [&post, &now];
            tx.all("rmheet.countTake", &sql, &args).await?;
            tx.commit().await?;
        }
        // They have voted already, and are told of the vote that stands.
        Err(fail) if fail.is_unique_violation() => drop(tx),
        Err(fail) => return Err(fail),
    }
    let Some(of) = take(&ctx, Some(me), post).await? else { return Err(no_take()) };
    Ok(Json(told(&ctx, Some(me), post, of).await?))
}
