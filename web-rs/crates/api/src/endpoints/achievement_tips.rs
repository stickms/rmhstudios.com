//! Tips on how an achievement is got (`lib/arcade/api/arcade.tips.server.ts`).

use http::{Method, StatusCode};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::restrictions;
use crate::valid::{object, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/arcade/tips", tips).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/arcade/tips", write).limit(WRITE),
        endpoint(Method::PUT, "/api/arcade/tips", vote).limit(WRITE),
    ]
}

fn known(ctx: &Ctx, achievement: &str) -> bool {
    ctx.build.achievements.iter().any(|one| one.id == achievement)
}

struct About(String);

impl Input for About {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("achievementId", 0..=64)?.map(|id| About(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    id: String,
    body: String,
    votes: i32,
    author: Person,
    is_mine: bool,
    voted: bool,
    removed: bool,
}

#[derive(Serialize)]
struct Tips {
    tips: Vec<Tip>,
}

async fn tips(ctx: Ctx, About(achievement): About) -> Result<Reply, Fail> {
    if !known(&ctx, &achievement) {
        return Ok(Reply::error(404, "Unknown achievement"));
    }
    let viewer = ctx.member().map(|me| me.id.clone());
    // A tip a moderator removed is only its author's to see.
    let sql = format!(
        r#"select t.id, t.body::text, t.votes, coalesce(t."userId" = $2, false),
            exists (select 1 from achievement_tip_vote v where v."tipId" = t.id and v."userId" = $2),
            t."moderatedAt" is not null, {}
            from achievement_tip t join "user" u on u.id = t."userId" left join user_profile up on up."userId" = u.id
            where t."achievementId" = $1 and (t."moderatedAt" is null or t."userId" = $2)
            order by t.votes desc, t."createdAt" desc, t.id limit 20"#,
        people::COLUMNS
    );
    let rows = ctx.db.all("achievementTip.list", &sql, &[&achievement, &viewer]).await?;
    let tips = rows.iter().map(|row| {
        Ok(Tip {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            votes: row.try_get(2)?,
            is_mine: row.try_get(3)?,
            voted: row.try_get(4)?,
            removed: row.try_get(5)?,
            author: Person::read(&ctx, row, 6)?,
        })
    });
    Reply::json(&Tips { tips: tips.collect::<Result<_, Fail>>()? })
}

struct NewTip {
    achievement: String,
    body: String,
}

impl Input for NewTip {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewTip {
            achievement: fields.must("achievementId", text(0..=64))?.to_owned(),
            body: fields.must("body", trimmed(8..=500))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Written {
    id: String,
}

async fn write(ctx: Ctx, new: NewTip) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    if let Some(refused) = restrictions::refusal(&ctx, &me, "comment").await? {
        return Ok(refused);
    }
    if !known(&ctx, &new.achievement) {
        return Ok(Reply::error(404, "Unknown achievement"));
    }
    let sql = r#"select count(*) from achievement_tip where "userId" = $1 and "achievementId" = $2"#;
    let row = ctx.db.one("achievementTip.count", sql, &[&me, &new.achievement]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= 3 {
        return Ok(Reply::error(409, "You can leave up to 3 tips per achievement."));
    }
    let sql = r#"insert into achievement_tip (id, "achievementId", "userId", body) values ($1, $2, $3, $4)"#;
    let id = cuid();
    ctx.db.all("achievementTip.create", sql, &[&id, &new.achievement, &me, &new.body]).await?;
    Ok(Reply::json(&Written { id })?.status(StatusCode::CREATED))
}

struct On(String);

impl Input for On {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(On(object(given.body)?.must("tipId", text(0..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Voted {
    voted: bool,
}

async fn vote(ctx: Ctx, On(tip): On) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select "userId", "moderatedAt" is not null from achievement_tip where id = $1"#;
    let row = ctx.db.one("achievementTip.one", sql, &[&tip]).await?;
    // A tip a moderator removed is gone to everyone else.
    let Some(row) = row.filter(|row| !row.try_get::<_, bool>(1).unwrap_or(true)) else {
        return Ok(Reply::error(404, "Unknown tip"));
    };
    if row.try_get::<_, String>(0)? == me {
        return Ok(Reply::error(409, "You can't vote on your own tip."));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from achievement_tip_vote where "tipId" = $1 and "userId" = $2 returning "tipId""#;
    let voted = tx.all("achievementTipVote.delete", sql, &[&tip, &me]).await?.is_empty();
    if voted {
        let sql = r#"insert into achievement_tip_vote ("tipId", "userId") values ($1, $2)"#;
        tx.all("achievementTipVote.create", sql, &[&tip, &me]).await?;
    }
    let sql = r#"update achievement_tip set votes = votes + $2 where id = $1"#;
    tx.all("achievementTip.vote", sql, &[&tip, &if voted { 1i32 } else { -1i32 }]).await?;
    tx.commit().await?;
    Reply::json(&Voted { voted })
}
