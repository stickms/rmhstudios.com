//! What the site remembers about a member (`lib/ai/memory`). Every statement names the member.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/memory", recall).limit(READ),
        endpoint(Method::POST, "/api/memory", remember).limit(WRITE),
        endpoint(Method::DELETE, "/api/memory", forget).limit(WRITE).empty_body(),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Memory {
    key: String,
    value: String,
    source: String,
    confirmed: bool,
    updated_at: At,
}

#[derive(Serialize)]
struct Memories {
    memories: Vec<Memory>,
}

async fn recall(ctx: Ctx, (): ()) -> Result<Json<Memories>, Fail> {
    let sql = r#"select key, value, source, "confirmedAt" is not null, "updatedAt" from member_memory
        where "userId" = $1 and ("expiresAt" is null or "expiresAt" > $2) order by "updatedAt" desc, id asc limit 60"#;
    let member = ctx.me()?.id.clone();
    let args: [&dyn Arg; 2] = [&member, &At::now()];
    let rows = ctx.db.all("memory.recall", sql, &args).await?;
    let memories = rows.iter().map(|row| {
        Ok::<_, Fail>(Memory {
            key: row.try_get(0)?,
            value: row.try_get(1)?,
            source: row.try_get(2)?,
            confirmed: row.try_get(3)?,
            updated_at: row.try_get(4)?,
        })
    });
    Ok(Json(Memories { memories: memories.collect::<Result<_, _>>()? }))
}

struct New {
    key: String,
    value: String,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(New {
            key: fields.must("key", valid::text(1..=64))?.to_owned(),
            value: fields.must("value", valid::trimmed(1..=400))?.to_owned(),
        })
    }
}

/// `new AppError('INVALID_INPUT', { field: 'key' })`.
fn bad_key() -> Fail {
    #[derive(Serialize)]
    struct Field {
        field: &'static str,
    }
    #[derive(Serialize)]
    struct Body {
        error: &'static str,
        code: &'static str,
        detail: Field,
    }
    let body = Body { error: "Check the form and try again", code: "INVALID_INPUT", detail: Field { field: "key" } };
    match Reply::json(&body) {
        Ok(reply) => Fail::Thrown(Box::new(reply.status(http::StatusCode::BAD_REQUEST))),
        Err(fail) => fail,
    }
}

/// `isValidKey`: a family of the vocabulary and at least one part after it.
fn is_key(key: &str) -> bool {
    let mut parts = key.split('.');
    let family = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    let part = |part: &&str| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    js::len(key) <= 64
        && ["prefers", "goal", "milestone", "context"].contains(&family)
        && !rest.is_empty()
        && rest.iter().all(part)
}

#[derive(Serialize)]
struct Ok_ {
    ok: bool,
}

/// `remember(…, 'member')`: the member's own word, which overwrites any and never expires.
async fn remember(ctx: Ctx, new: New) -> Result<Json<Ok_>, Fail> {
    let member = ctx.me()?.id.clone();
    if !is_key(&new.key) {
        return Err(bad_key());
    }
    let value = js::head(js::trim(&new.value), 400).to_owned();
    if value.is_empty() {
        return Err(bad_key());
    }
    let sql = r#"insert into member_memory (id, "userId", key, value, source, "expiresAt", "confirmedAt", "updatedAt")
        values ($1, $2, $3, $4, 'member', null, $5, $5)
        on conflict ("userId", key) do update set value = excluded.value, source = excluded.source,
        "expiresAt" = null, "confirmedAt" = excluded."confirmedAt", "updatedAt" = excluded."updatedAt""#;
    let args: [&dyn Arg; 5] = [&crate::id::cuid(), &member, &new.key, &value, &At::now()];
    ctx.db.all("memory.remember", sql, &args).await?;
    Ok(Json(Ok_ { ok: true }))
}

/// `body?.key`: none, or an empty one, is all of them.
struct Which(Option<String>);

impl Input for Which {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let key = valid::object(given.body)?.maybe("key", valid::text(0..=64))?;
        Ok(Which(key.filter(|key| !key.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Forgotten {
    forgotten: usize,
}

async fn forget(ctx: Ctx, Which(key): Which) -> Result<Json<Forgotten>, Fail> {
    let member = ctx.me()?.id.clone();
    let forgotten = match &key {
        Some(key) => {
            let sql = r#"delete from member_memory where "userId" = $1 and key = $2 returning id"#;
            let args: [&dyn Arg; 2] = [&member, key];
            usize::from(!ctx.db.all("memory.forget", sql, &args).await?.is_empty())
        }
        None => {
            let sql = r#"delete from member_memory where "userId" = $1 returning id"#;
            ctx.db.all("memory.forgetAll", sql, &[&member]).await?.len()
        }
    };
    Ok(Json(Forgotten { forgotten }))
}
