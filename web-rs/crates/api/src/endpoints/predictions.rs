//! What is said about a prediction market (`lib/forecasting`, `lib/predictions`). The list of the markets is Node's: to
//! ask for it also settles those that are due, which pays coins out.

use http::{Method, header};
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/predictions/$id/comments", comments).for_whom(Who::Anybody).limit(READ)]
}

/// `COMMENT_PAGE_SIZE`.
const PAGE_SIZE: usize = 20;

/// The last comment of the page before.
struct From(Option<(At, String)>);

impl Input for From {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(From(given.query.text("cursor", 0..=80)?.and_then(place)))
    }
}

/// `decodeCommentCursor`. What is no cursor is the first page.
fn place(cursor: &str) -> Option<(At, String)> {
    let (at, id) = cursor.split_once('.').filter(|(at, id)| !at.is_empty() && !id.is_empty())?;
    let at = js::number(at);
    // The last moment of JavaScript's calendar.
    let is_date = at.fract() == 0.0 && (0.0..=8.64e15).contains(&at);
    is_date.then(|| (At(at as i64), id.to_owned()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    comments: Vec<Comment>,
    next_cursor: Option<String>,
    ai_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    body: String,
    side: Option<String>,
    shares: i32,
    created_at: At,
    user: Author,
}

#[derive(Serialize)]
struct Author {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn comments(ctx: Ctx, From(from): From) -> Result<Reply, Fail> {
    let (market, viewer) = (ctx.param("id"), ctx.member().map(|user| user.id.as_str()));
    // One that nobody has let through yet, or that was refused, is its maker's alone.
    let sql = r#"select 1 from prediction where id = $1 and (status not in ('PENDING', 'DENIED') or "creatorId" = $2)"#;
    let viewer_id = viewer.map(str::to_owned);
    if ctx.db.one("prediction.visible", sql, &[&market, &viewer_id]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    let hidden = visible::hidden(&ctx, viewer).await;
    let mut sql = Sql::new(
        r#"select c.id, c.body, c.side, c.shares, c."createdAt", u.id, u.handle, u.name, u.image
            from prediction_comment c join "user" u on u.id = c."userId""#,
    );
    let (market, now) = (sql.arg(market.to_owned()), sql.arg(At::now()));
    sql.push(&format!(
        r#" where c."predictionId" = {market} and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#
    ));
    visible::not_by(&mut sql, "c", hidden);
    if let Some((at, id)) = from {
        // Node writes a year of five digits in a way that its database does not read.
        if at.date().0 > 9999 {
            return Err(Fail::broke("a cursor of a year past 9999"));
        }
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (c."createdAt", c.id) < ({at}, {id})"#));
    }
    sql.push(&format!(r#" order by c."createdAt" desc, c.id desc limit {}"#, PAGE_SIZE + 1));
    let rows = sql.all(&ctx.db, "predictionComment.page").await?;
    let comment = |row: &tokio_postgres::Row| {
        Ok(Comment {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            side: row.try_get(2)?,
            shares: row.try_get(3)?,
            created_at: row.try_get(4)?,
            user: Author {
                id: row.try_get(5)?,
                handle: row.try_get(6)?,
                name: row.try_get(7)?,
                image: row.try_get(8)?,
            },
        })
    };
    let comments = rows.iter().take(PAGE_SIZE).map(comment).collect::<Result<Vec<_>, Fail>>()?;
    let last = comments.last().filter(|_| rows.len() > PAGE_SIZE);
    let page = Page {
        next_cursor: last.map(|last| format!("{}.{}", last.created_at.0, last.id)),
        comments,
        ai_available: std::env::var("DEEPSEEK_API_KEY").is_ok_and(|key| !key.is_empty()),
    };
    Ok(Reply::json(&page)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_a_moment_and_an_id() {
        assert_eq!(place("12.c.d"), Some((At(12), "c.d".to_owned())));
        for text in ["", "12", "12.", ".c", "-1.c", "x.c", "1e99.c", "NaN.c"] {
            assert_eq!(place(text), None, "{text}");
        }
    }
}
