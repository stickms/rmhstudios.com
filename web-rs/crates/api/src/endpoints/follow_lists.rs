//! Who follows a member and whom they follow (`app/routes/api/profile/$id/followers|following`,
//! `lib/social/follow-list-privacy.server.ts`). Every write to the graph tells somebody and stays with Node.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, StatusCode};
use serde::Serialize;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/profile/$id/followers", followers).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/profile/$id/following", following).for_whom(Who::Anybody),
    ]
}

/// `pageSize`: a whole number of the whole text, else twenty, and between one and fifty.
fn page_size(text: Option<&str>) -> i64 {
    let digits = |text: &str| {
        let bare = text.strip_prefix(['+', '-']).unwrap_or(text);
        !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit())
    };
    let number = text.map(js::trim).filter(|text| digits(text)).map(js::number);
    let number = number.filter(|n| n.abs() <= js::MAX_SAFE_INTEGER as f64).map_or(20, |n| n as i64);
    number.clamp(1, 50)
}

/// The owner's setting, and whether it lets this viewer in.
async fn may_browse(ctx: &Ctx, viewer: Option<&str>, owner: &str) -> Result<bool, Fail> {
    if viewer == Some(owner) {
        return Ok(true);
    }
    let sql = r#"select "followListVisibility"::text from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.followListVisibility", sql, &[&owner]).await?;
    let visibility: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let visibility = visibility.as_deref().unwrap_or("everyone");
    if visibility == "everyone" {
        return Ok(true);
    }
    let Some(viewer) = viewer else { return Ok(false) };
    let sql = r#"select u."isAdmin",
        exists (select 1 from follow where "followerId" = $1 and "followingId" = $2),
        exists (select 1 from follow where "followerId" = $2 and "followingId" = $1)
        from "user" u where u.id = $1"#;
    let args: [&dyn Arg; 2] = [&viewer, &owner];
    let Some(row) = ctx.db.one("follow.mutual", sql, &args).await? else { return Ok(false) };
    let admin: Option<bool> = row.try_get(0)?;
    let mutual = row.try_get::<_, bool>(1)? && row.try_get::<_, bool>(2)?;
    Ok(admin == Some(true) || visibility == "mutuals" && mutual)
}

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    person: Person,
    #[serde(rename = "isFollowing")]
    is_following: bool,
    #[serde(rename = "isOwnProfile")]
    is_own_profile: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    users: Vec<Listed>,
    next_cursor: Option<String>,
    has_more: bool,
}

#[derive(Serialize)]
struct Private {
    error: &'static str,
    code: &'static str,
}

/// `theirs` is the column that names the owner of the list, `others` the one that names the people in it.
async fn list(ctx: Ctx, query: Query, theirs: &str, others: &str) -> Result<Json<Page>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let viewer = viewer.as_deref();
    let asked = ctx.param("id").to_owned();
    let by_handle = ctx.db.one("user.byHandle", r#"select id from "user" where handle = $1"#, &[&asked]).await?;
    let id: String = match by_handle {
        Some(row) => row.try_get(0)?,
        None => asked,
    };
    let limit = page_size(query.first("limit"));
    if !may_browse(&ctx, viewer, &id).await? {
        // Node's handler writes this body itself: the code is not one of `lib/errors/codes.ts`.
        let body = Private { error: "This list is private", code: "LIST_PRIVATE" };
        return Err(Reply::json(&body)?.status(StatusCode::FORBIDDEN).into());
    }

    let mut sql = Sql::new(&format!(r#"select f.id, f."createdAt", f."{others}" from follow f where f."{theirs}" = "#));
    let owner = sql.arg(id);
    sql.push(&owner);
    // `<time>_<id>`, or a time alone. A time in another spelling than ours is Node's to read.
    if let Some(raw) = query.first("cursor").filter(|raw| !raw.is_empty()) {
        let (at, after) = match raw.split_once('_') {
            Some((at, after)) => (at, Some(after).filter(|after| !after.is_empty())),
            None => (raw, None),
        };
        let at = sql.arg(At::parse(at).ok_or(Fail::Node)?);
        match after {
            Some(after) => {
                let after = sql.arg(after.to_owned());
                sql.push(&format!(r#" and (f."createdAt" < {at} or (f."createdAt" = {at} and f.id < {after}))"#));
            }
            None => drop(sql.push(&format!(r#" and f."createdAt" < {at}"#))),
        }
    }
    sql.push(&format!(r#" order by f."createdAt" desc, f.id desc limit {limit}"#));
    let rows = sql.all(&ctx.db, "follow.list").await?;
    let has_more = rows.len() as i64 == limit;
    let next_cursor = match rows.last().filter(|_| has_more) {
        Some(row) => Some(format!("{}_{}", row.try_get::<_, At>(1)?, row.try_get::<_, String>(0)?)),
        None => None,
    };
    let mut ids: Vec<String> = rows.iter().map(|row| row.try_get(2)).collect::<Result<_, _>>()?;

    // An account in a blocked pair with the viewer is left out. The cursor is of the whole page.
    if let Some(viewer) = viewer.filter(|_| !ids.is_empty()) {
        let sql = r#"select "blockedId" from user_block where "blockerId" = $1 and "blockedId" = any($2)
            union select "blockerId" from user_block where "blockedId" = $1 and "blockerId" = any($2)"#;
        let args: [&dyn Arg; 2] = [&viewer, &ids];
        let rows = ctx.db.all("userBlock.among", sql, &args).await?;
        let hidden = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
        ids.retain(|id| !hidden.contains(id));
    }
    let mut followed = HashSet::new();
    if let Some(viewer) = viewer.filter(|_| !ids.is_empty()) {
        let sql = r#"select "followingId" from follow where "followerId" = $1 and "followingId" = any($2)"#;
        let args: [&dyn Arg; 2] = [&viewer, &ids];
        let rows = ctx.db.all("follow.ofViewer", sql, &args).await?;
        followed = rows.iter().map(|row| row.try_get(0)).collect::<Result<HashSet<String>, _>>()?;
    }
    let people: HashMap<String, Arc<Person>> = people::fresh(&ctx.app, &ids).await?;
    let users = ids
        .iter()
        .filter_map(|id| people.get(id))
        .map(|person| Listed {
            is_following: followed.contains(&person.id),
            is_own_profile: viewer == Some(person.id.as_str()),
            person: (**person).clone(),
        })
        .collect();
    Ok(Json(Page { users, next_cursor, has_more }))
}

async fn followers(ctx: Ctx, query: Query) -> Result<Json<Page>, Fail> {
    list(ctx, query, "followingId", "followerId").await
}

async fn following(ctx: Ctx, query: Query) -> Result<Json<Page>, Fail> {
    list(ctx, query, "followerId", "followingId").await
}
