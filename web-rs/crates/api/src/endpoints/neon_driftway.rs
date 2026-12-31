//! Neon Driftway's board and a member's livery. Its score route goes through the games' shared pipeline, which is Node's.

use http::{Method, header};
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::object;
use crate::{App, visible};

pub fn endpoints() -> Vec<Endpoint> {
    const BOARD: Limit = Limit::new("neon-driftway-leaderboard", 20.0, 60_000);
    vec![
        endpoint(Method::GET, "/api/neon-driftway/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(BOARD)
            .cached(LEADERBOARD),
        endpoint(Method::GET, "/api/neon-driftway/livery", livery).limit(READ),
        endpoint(Method::PUT, "/api/neon-driftway/livery", save_livery).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Best {
    username: String,
    high_score: i32,
}

async fn top(app: &App) -> Result<Vec<Best>, Fail> {
    let hidden = visible::hidden_from_boards(app).await?;
    let mut sql = Sql::new(r#"select username, "highScore" from "NeonDriftwayPlayer""#);
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" where "userId" is null or "userId" <> all({hidden})"#));
    }
    sql.push(r#" order by "highScore" desc, id limit 10"#);
    let rows = sql.all(&app.db, "neonDriftwayPlayer.top").await?;
    rows.iter().map(|row| Ok(Best { username: row.try_get(0)?, high_score: row.try_get(1)? })).collect()
}

async fn leaderboard(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match top(&ctx).await {
        Ok(best) => Reply::json(&best),
        Err(error) => {
            eprintln!("[api] neon driftway board: {error:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
    }
}

#[derive(Serialize)]
struct Livery {
    code: Option<String>,
}

async fn livery(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select code from ndw_livery where "userId" = $1"#;
    let row = ctx.db.one("ndwLivery.ofMember", sql, &[&ctx.me()?.id]).await?;
    let code = row.map(|row| row.try_get(0)).transpose()?;
    Ok(Reply::json(&Livery { code })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `LIVERY_CODE_RE`: `ND1-`, three colours of six small hex digits, and a stripe from 0 to 4.
fn is_code(code: &str) -> bool {
    let parts: Vec<&str> = code.split('-').collect();
    let colour = |part: &str| part.len() == 6 && part.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    matches!(parts[..], ["ND1", a, b, c, "0" | "1" | "2" | "3" | "4"] if colour(a) && colour(b) && colour(c))
}

struct Code(String);

impl Input for Code {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let code = object(given.body)?.get("code").and_then(|value| value.as_str()).filter(|code| is_code(code));
        Ok(Code(code.ok_or(Invalid::Body)?.to_owned()))
    }
}

async fn save_livery(ctx: Ctx, Code(code): Code) -> Result<Json<Livery>, Fail> {
    let sql = r#"insert into ndw_livery ("userId", code, "updatedAt") values ($1, $2, $3)
        on conflict ("userId") do update set code = $2, "updatedAt" = $3"#;
    ctx.db.all("ndwLivery.save", sql, &[&ctx.me()?.id, &code, &At::now()]).await?;
    Ok(Json(Livery { code: Some(code) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_livery_code_is_whole_or_nothing() {
        assert!(is_code("ND1-00c8ff-ffffff-ff3366-0"));
        for bad in
            ["nd1-00c8ff-ffffff-ff3366-0", "ND1-00C8FF-ffffff-ff3366-0", "ND1-00c8ff-ffffff-ff3366-5", "ND1-0-0-0-0"]
        {
            assert!(!is_code(bad), "{bad}");
        }
    }
}
