//! Awards on a post, a comment, a build or a review (`lib/awards/awards.server.ts`).

use http::Method;
use serde::Serialize;

use crate::coins::{self, Kind, Move};
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::limit::Limit;
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json, Reply};
use crate::valid::{self, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/awards", awards).for_whom(Who::Unasked),
        endpoint(Method::POST, "/api/awards", give).limit(Limit::new("awards", 20.0, 60_000)),
        endpoint(Method::POST, "/api/awards/$id/hide", hide)
            .limit(Limit::new("mutation:awards/:id.hide", 30.0, 60_000).by_member()),
    ]
}

const AWARD_ENTITY_TYPES: [&str; 5] = ["rmhark", "comment", "build", "guide", "review"];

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

/// The query is read here and not by an `Input`: Node's handler refuses it itself, so the refusal has the headers of
/// an answer.
async fn awards(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let kind = query.first("entityType").filter(|kind| AWARD_ENTITY_TYPES.contains(kind));
    let id = query.first("entityId").filter(|id| !id.is_empty());
    let (Some(kind), Some(id)) = (kind, id) else { return Ok(Reply::error(400, "Invalid input")) };
    let sql = r#"select "awardId", count("awardId") from content_award
        where "entityType" = $1 and "entityId" = $2 and not hidden group by "awardId""#;
    let args: [&dyn Arg; 2] = [&kind, &id];
    let rows = ctx.db.all("contentAward.groups", sql, &args).await?;
    let mut groups = rows
        .iter()
        .map(|row| Ok(Group { award_id: row.try_get(0)?, count: row.try_get(1)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    groups.sort_by_key(|group| std::cmp::Reverse(group.count));
    let total = groups.iter().map(|group| group.count).sum();
    Reply::json(&Awards { groups, total })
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
    let kind: String = award.try_get(0)?;
    let entity: String = award.try_get(1)?;
    let recipient = recipient(&ctx, &kind, &entity).await?;
    if recipient.as_ref() != Some(me) {
        return Err(Reply::error(403, "FORBIDDEN").into());
    }
    ctx.db.all("contentAward.hide", r#"update content_award set hidden = true where id = $1"#, &[&id]).await?;
    Ok(Json(Done { ok: true }))
}

/// `resolveRecipient`. A guide has no recipient yet, and a review that was taken down none any more.
async fn recipient(ctx: &Ctx, kind: &str, entity: &str) -> Result<Option<String>, Fail> {
    let sql = match kind {
        "rmhark" => r#"select "userId" from rmheet where id = $1"#,
        "comment" => r#"select "userId" from rmheet_comment where id = $1"#,
        "build" => r#"select "userId" from user_build where id = $1"#,
        "review" => r#"select "userId" from game_review where id = $1 and "moderatedAt" is null"#,
        _ => return Ok(None),
    };
    let row = ctx.db.one("contentAward.recipient", sql, &[&entity]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `AWARD_CATALOG`: id, name, emoji, price and the recipient's share in basis points.
const AWARDS: [(&str, &str, &str, i64, i64); 6] = [
    ("bronze", "Bronze", "\u{1f949}", 100, 6000),
    ("silver", "Silver", "\u{1f948}", 250, 6000),
    ("gold", "Gold", "\u{1f947}", 500, 6000),
    ("star", "Star", "\u{2b50}", 150, 6000),
    ("heart", "Heart", "\u{2764}\u{fe0f}", 120, 6000),
    ("rocket", "Rocket", "\u{1f680}", 300, 6000),
];

struct Gift {
    award: String,
    kind: &'static str,
    entity: String,
    anonymous: bool,
}

impl Input for Gift {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Gift {
            award: fields.must("awardId", valid::text(1..=32))?.to_owned(),
            kind: fields.must("entityType", valid::one_of(&AWARD_ENTITY_TYPES))?,
            entity: fields.must("entityId", valid::text(1..=64))?.to_owned(),
            anonymous: fields.maybe("anonymous", valid::boolean)?.unwrap_or(false),
        })
    }
}

#[derive(Serialize)]
struct Receipt {
    ok: bool,
    balance: i64,
}

/// `giveAward`.
async fn give(ctx: Ctx, gift: Gift) -> Result<Json<Receipt>, Fail> {
    let me = ctx.me()?.id.clone();
    let refused = |status, error| Fail::from(Reply::error(status, error));
    let Some(&(award, name, emoji, price, share)) = AWARDS.iter().find(|known| known.0 == gift.award) else {
        return Err(refused(400, "UNKNOWN_AWARD"));
    };
    let Some(to) = recipient(&ctx, gift.kind, &gift.entity).await?.filter(|to| !to.is_empty()) else {
        return Err(refused(404, "ENTITY_NOT_FOUND"));
    };
    if to == me {
        return Err(refused(400, "SELF_AWARD"));
    }
    let tx = ctx.db.begin().await?;
    let note = format!("Award: {name}");
    let moved = Move::new(Kind::Tip).note(&note).about(gift.kind, &gift.entity);
    match coins::transfer(&tx, &me, &to, price, price - price * share / 10_000, moved).await {
        Ok(_) => {}
        Err(coins::Error::Insufficient { .. }) => return Err(refused(400, "INSUFFICIENT_COINS")),
        Err(error) => return Err(error.into()),
    }
    let sql = r#"select coins from user_profile where "userId" = $1"#;
    let balance = match tx.one("userProfile.coins", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    let sql = r#"insert into content_award (id, "awardId", "giverId", anonymous, "entityType", "entityId")
        values ($1, $2, $3, $4, $5, $6)"#;
    let row = id::cuid();
    let args: [&dyn Arg; 6] = [&row, &award, &me, &gift.anonymous, &gift.kind, &gift.entity];
    tx.all("contentAward.create", sql, &args).await?;
    tx.commit().await?;
    let target = if gift.kind == "rmhark" { "post" } else { gift.kind };
    let preview = Preview::key(
        "award-received",
        vec![("target", target.into()), ("award", name.into()), ("emoji", emoji.into())],
    );
    notify::dispatch(
        &ctx.app,
        &Notice {
            actor: Some(me.as_str()).filter(|_| !gift.anonymous),
            entity: Some((gift.kind, &gift.entity)),
            category: Some(notify::Category::Economy),
            preview,
            ..Notice::new(&to, Type::System)
        },
        false,
    )
    .await;
    Ok(Json(Receipt { ok: true, balance }))
}
