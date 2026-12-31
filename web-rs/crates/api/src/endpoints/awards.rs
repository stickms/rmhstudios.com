//! Awards on a post, a comment, a build or a review (`lib/awards/awards.server.ts`). Giving one moves coins and notifies,
//! so it is Node's.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::limit::Limit;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/awards", awards).for_whom(Who::Unasked),
        endpoint(Method::POST, "/api/awards/$id/hide", hide)
            .limit(Limit::new("mutation:awards/:id.hide", 30.0, 60_000).by_member()),
    ]
}

const AWARD_ENTITY_TYPES: [&str; 5] = ["rmhark", "comment", "build", "guide", "review"];

struct Of {
    kind: String,
    id: String,
}

impl Input for Of {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.first("entityType").filter(|kind| AWARD_ENTITY_TYPES.contains(kind));
        let id = given.query.first("entityId").filter(|id| !id.is_empty());
        match (kind, id) {
            (Some(kind), Some(id)) => Ok(Of { kind: kind.to_owned(), id: id.to_owned() }),
            _ => Err(Invalid::Saying(Box::new(Reply::error(400, "Invalid input")))),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    award_id: String,
    count: i64,
}

#[derive(Serialize)]
struct Awards {
    groups: Vec<Group>,
    total: i64,
}

async fn awards(ctx: Ctx, of: Of) -> Result<Json<Awards>, Fail> {
    let sql = r#"select "awardId", count("awardId") from content_award
        where "entityType" = $1 and "entityId" = $2 and not hidden group by "awardId""#;
    let args: [&dyn Arg; 2] = [&of.kind, &of.id];
    let rows = ctx.db.all("contentAward.groups", sql, &args).await?;
    let mut groups = rows
        .iter()
        .map(|row| Ok(Group { award_id: row.try_get(0)?, count: row.try_get(1)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    let total = groups.iter().map(|group| group.count).sum();
    Ok(Json(Awards { groups, total }))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn hide(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select "entityType", "entityId" from content_award where id = $1"#;
    let Some(award) = ctx.db.one("contentAward.entity", sql, &[&id]).await? else {
        return Err(Reply::error(404, "NOT_FOUND").into());
    };
    // `resolveRecipient`. A guide has no recipient yet, and a review that was taken down none any more.
    let sql = match award.try_get::<_, &str>(0)? {
        "rmhark" => Some(r#"select "userId" from rmheet where id = $1"#),
        "comment" => Some(r#"select "userId" from rmheet_comment where id = $1"#),
        "build" => Some(r#"select "userId" from user_build where id = $1"#),
        "review" => Some(r#"select "userId" from game_review where id = $1 and "moderatedAt" is null"#),
        _ => None,
    };
    let recipient: Option<String> = match sql {
        Some(sql) => {
            let entity: String = award.try_get(1)?;
            let row = ctx.db.one("contentAward.recipient", sql, &[&entity]).await?;
            row.map(|row| row.try_get(0)).transpose()?
        }
        None => None,
    };
    if recipient.as_ref() != Some(me) {
        return Err(Reply::error(403, "FORBIDDEN").into());
    }
    ctx.db.all("contentAward.hide", r#"update content_award set hidden = true where id = $1"#, &[&id]).await?;
    Ok(Json(Done { ok: true }))
}
