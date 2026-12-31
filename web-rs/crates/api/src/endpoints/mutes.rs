//! Whom a member has muted (`lib/moderation/api/moderation.mute.server.ts`). A mute hides without telling.

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY};
use crate::limit::Limit;
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/moderation/mute", list),
        endpoint(Method::POST, "/api/moderation/mute", toggle)
            .limit(Limit::new("moderation-mute", 30.0, 60_000))
            .empty_body(),
    ]
}

#[derive(Serialize)]
struct Muted {
    muted: Vec<String>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Json<Muted>, Fail> {
    // `activeMuteWhere`: one that has run out is not there.
    let sql = r#"select "mutedId" from user_mute where "muterId" = $1 and ("expiresAt" is null or "expiresAt" > $2)
        order by "createdAt" desc, id"#;
    let rows = ctx.db.all("userMute.active", sql, &[&ctx.me()?.id, &At::now()]).await?;
    let muted = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, tokio_postgres::Error>>()?;
    Ok(Json(Muted { muted }))
}

struct Asked {
    target: String,
    mute: Option<bool>,
    /// How long, in milliseconds. `forever` is no end.
    duration: Option<Option<i64>>,
}

impl Input for Asked {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let duration = fields.maybe("duration", one_of(&["day", "week", "month", "forever"]))?;
        Ok(Asked {
            target: fields.must("targetUserId", text(1..=64))?.to_owned(),
            mute: fields.maybe("mute", boolean)?,
            duration: duration.map(|duration| match duration {
                "day" => Some(DAY),
                "week" => Some(7 * DAY),
                "month" => Some(30 * DAY),
                _ => None,
            }),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    success: bool,
    muted: bool,
    expires_at: Option<At>,
}

fn state(muted: bool, expires_at: Option<At>) -> Result<Reply, Fail> {
    Reply::json(&State { success: true, muted, expires_at })
}

async fn toggle(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    if *me == asked.target {
        return Ok(Reply::error(400, "You cannot mute yourself"));
    }
    let sql = r#"select id, "expiresAt" from user_mute where "muterId" = $1 and "mutedId" = $2"#;
    let existing = ctx.db.one("userMute.byPair", sql, &[me, &asked.target]).await?;
    let existing: Option<(String, Option<At>)> = match existing {
        Some(row) => Some((row.try_get(0)?, row.try_get(1)?)),
        None => None,
    };
    let now = At::now();
    let active = existing.as_ref().is_some_and(|(_, until)| until.is_none_or(|until| until > now));
    // A time is an intent to be muted for that long.
    let want = asked.mute.or(asked.duration.map(|_| true));
    // `toggleAction`: delete, create or none.
    let deletes = match want {
        None => active,
        Some(want) => !want,
    };
    if deletes {
        if let Some((id, _)) = &existing {
            ctx.db.all("userMute.delete", "delete from user_mute where id = $1", &[id]).await?;
            hidden_changed(&ctx, me).await;
        }
        return state(false, None);
    }
    let kept = existing.as_ref().and_then(|(_, until)| *until);
    if want.is_some_and(|want| want == active) && asked.duration.is_none() {
        return state(active, kept.filter(|_| active));
    }
    let until = match asked.duration {
        Some(duration) => duration.map(|duration| now.plus(duration)),
        None => kept.filter(|_| active),
    };
    // A mute that had run out starts again.
    let sql = r#"insert into user_mute (id, "muterId", "mutedId", "expiresAt") values ($1, $2, $3, $4)
        on conflict ("muterId", "mutedId") do update set "expiresAt" = excluded."expiresAt",
            "createdAt" = case when $5 then user_mute."createdAt" else $6 end"#;
    ctx.db.all("userMute.upsert", sql, &[&id::cuid(), me, &asked.target, &until, &active, &now]).await?;
    hidden_changed(&ctx, me).await;
    state(true, until)
}

/// `invalidateHiddenAuthors`.
async fn hidden_changed(ctx: &Ctx, member: &str) {
    ctx.cache.drop_key(&format!("hidden-authors:v2:{member}")).await;
    ctx.cache.drop_key(&format!("blocked-authors:{member}")).await;
}
