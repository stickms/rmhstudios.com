//! Nightrail's trick of the week (`lib/trick-week/api`). Scores themselves are written elsewhere.

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, integer, object, text};
use crate::{people, visible};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/nightrail/tricks", tricks).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/nightrail/tricks", submit).limit(WRITE),
        endpoint(Method::POST, "/api/nightrail/tricks/vote", vote).limit(WRITE),
    ]
}

/// `weekKey`: the Monday of the week, in UTC.
fn week(at: At) -> String {
    // 1970 began on a Thursday.
    let monday = At(at.0 - (at.0.div_euclid(DAY) + 3).rem_euclid(7) * DAY);
    let (year, month, day) = monday.date();
    format!("{year:04}-{month:02}-{day:02}")
}

#[derive(Serialize)]
struct Trick {
    id: String,
    author: Option<String>,
    level: i32,
    score: i32,
    multiplier: f64,
    chain: Vec<String>,
    votes: i32,
    mine: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tricks {
    week: String,
    tricks: Vec<Trick>,
    my_vote_trick_id: Option<String>,
}

async fn tricks(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let week = week(At::now());
    let me = ctx.member().map(|user| user.id.clone());
    // A viewer keeps their own trick, though they are on no board.
    let mut hidden = visible::hidden_from_boards(&ctx).await?.to_vec();
    hidden.retain(|id| Some(id) != me.as_ref());
    let sql = r#"select id, "authorId", level, score, multiplier, coalesce(chain, '{}'), votes from nightrail_trick
        where week = $1 and "authorId" <> all($2) order by votes desc, score desc, id limit 20"#;
    let my_vote = async {
        let Some(me) = &me else { return Ok(None) };
        let sql = r#"select "trickId" from nightrail_trick_vote where week = $1 and "userId" = $2"#;
        let row = ctx.db.one("nightrailTrickVote.mine", sql, &[&week, me]).await?;
        Ok::<Option<String>, Fail>(row.map(|row| row.try_get(0)).transpose()?)
    };
    let args: [&dyn Arg; 2] = [&week, &hidden];
    let (rows, my_vote_trick_id) = tokio::try_join!(ctx.db.all("nightrailTrick.week", sql, &args), my_vote)?;
    let authors = rows.iter().map(|row| Ok(row.try_get(1)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(&ctx, &authors).await?;
    let tricks = rows
        .iter()
        .zip(&authors)
        .map(|(row, author)| {
            Ok(Trick {
                id: row.try_get(0)?,
                author: people.get(author).and_then(|person| person.name.clone()),
                level: row.try_get(2)?,
                score: row.try_get(3)?,
                multiplier: row.try_get(4)?,
                chain: row.try_get(5)?,
                votes: row.try_get(6)?,
                mine: Some(author) == me.as_ref(),
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Reply::json(&Tricks { week, tricks, my_vote_trick_id })?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct NewTrick {
    level: i64,
    score: i64,
    multiplier: f64,
    chain: Vec<String>,
}

impl Input for NewTrick {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let multiplier = |v: &Any| v.as_f64().filter(|n| (1.0..=100.0).contains(n)).ok_or(No);
        let name = |v: &Any| v.as_str().map(str::to_owned).ok_or(No);
        Ok(NewTrick {
            level: fields.must("level", integer(1..=5))?,
            score: fields.must("score", integer(1..=100_000_000))?,
            multiplier: fields.must("multiplier", multiplier)?,
            chain: fields.must("chain", array(1..=12, name))?,
        })
    }
}

#[derive(Serialize)]
struct Entered {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kept: Option<bool>,
}

async fn submit(ctx: Ctx, new: NewTrick) -> Result<Reply, Fail> {
    // The schema's last word, which the build's list of tricks decides.
    if !new.chain.iter().all(|name| ctx.build.play.trick_names.contains(name)) {
        return Ok(Reply::error(400, "Invalid input"));
    }
    let me = &ctx.me()?.id;
    // A trick can be no larger than the best run that the score route has accepted.
    let sql = r#"select "highScore" from "NightrailPlayer" where "userId" = $1"#;
    let best = ctx.db.one("nightrailPlayer.highScore", sql, &[me]).await?;
    let best = best.map(|row| row.try_get::<_, i32>(0)).transpose()?;
    if best.is_none_or(|best| new.score > i64::from(best)) {
        return Ok(Reply::error(422, "score-not-recorded"));
    }
    let week = week(At::now());
    let sql = r#"select id, score from nightrail_trick where week = $1 and "authorId" = $2"#;
    // One entry per member per week; a better trick replaces it and keeps its votes.
    if let Some(row) = ctx.db.one("nightrailTrick.mine", sql, &[&week, me]).await? {
        let (id, score): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
        if new.score <= i64::from(score) {
            return Reply::json(&Entered { id, kept: Some(true) });
        }
        let sql = r#"update nightrail_trick set level = $2, score = $3, multiplier = $4, chain = $5 where id = $1
            returning id"#;
        let args: [&dyn Arg; 5] = [&id, &new.level, &new.score, &new.multiplier, &new.chain];
        ctx.db.one("nightrailTrick.better", sql, &args).await?.ok_or_else(|| Fail::broke("the trick is gone"))?;
        return Reply::json(&Entered { id, kept: None });
    }
    let sql = r#"insert into nightrail_trick (id, week, "authorId", level, score, multiplier, chain, votes, "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7, 0, $8)"#;
    let (id, now) = (cuid(), At::now());
    ctx.db
        .all("nightrailTrick.create", sql, &[&id, &week, me, &new.level, &new.score, &new.multiplier, &new.chain, &now])
        .await?;
    Ok(Reply::json(&Entered { id, kept: None })?.status(StatusCode::CREATED))
}

struct Choice(String);

impl Input for Choice {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Choice(object(given.body)?.must("trickId", text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voted {
    my_vote_trick_id: Option<String>,
}

async fn vote(ctx: Ctx, Choice(trick): Choice) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let week = week(At::now());
    let sql = r#"select week, "authorId" from nightrail_trick where id = $1"#;
    let Some(row) = ctx.db.one("nightrailTrick.ofVote", sql, &[&trick]).await? else {
        return Ok(Reply::error(404, "not-found"));
    };
    let (of_week, author): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    if of_week != week {
        return Ok(Reply::error(409, "week-closed"));
    }
    if author == *me {
        return Ok(Reply::error(403, "own-trick"));
    }

    let gone = || Fail::broke("the vote changed while it was moved");
    let tx = ctx.db.begin().await?;
    let sql = r#"select "trickId" from nightrail_trick_vote where week = $1 and "userId" = $2"#;
    let previous = tx.one("nightrailTrickVote.mine", sql, &[&week, me]).await?;
    let previous = previous.map(|row| row.try_get::<_, String>(0)).transpose()?;
    let count = r#"update nightrail_trick set votes = votes + $2 where id = $1 returning id"#;
    let mut now_on = Some(trick.clone());
    if let Some(previous) = &previous {
        let sql = r#"delete from nightrail_trick_vote where "trickId" = $1 and "userId" = $2 returning "trickId""#;
        tx.one("nightrailTrickVote.delete", sql, &[previous, me]).await?.ok_or_else(gone)?;
        tx.one("nightrailTrick.votes", count, &[previous, &-1i32]).await?.ok_or_else(gone)?;
        if *previous == trick {
            now_on = None;
        }
    }
    if now_on.is_some() {
        let sql = r#"insert into nightrail_trick_vote ("trickId", "userId", week, "createdAt")
            values ($1, $2, $3, $4)"#;
        tx.all("nightrailTrickVote.create", sql, &[&trick, me, &week, &At::now()]).await?;
        tx.one("nightrailTrick.votes", count, &[&trick, &1i32]).await?.ok_or_else(gone)?;
    }
    tx.commit().await?;
    Reply::json(&Voted { my_vote_trick_id: now_on })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_week_begins_on_its_monday() {
        let of = |day: &str| week(At::parse(day).unwrap());
        assert_eq!(of("2026-12-30T12:00:00Z"), "2026-12-28");
        assert_eq!(of("2026-12-28T00:00:00Z"), "2026-12-28");
        assert_eq!(of("2027-01-03T23:59:59Z"), "2026-12-28");
    }
}
