//! `/api/og/profile/$id`, by handle or id.

use std::sync::Arc;

use http::Method;
use site_api::endpoint::{Ctx, Endpoint, Who, endpoint};
use site_api::fail::Fail;
use site_api::reply::Reply;

use crate::profile::{self, Profile};
use crate::{Env, OG_LIMIT, TEN_MINUTES_HOUR_DAY, not_found, png, undrawn};

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let env = env.clone();
    vec![
        endpoint(Method::GET, "/api/og/profile/$id", move |ctx, ()| card(env.clone(), ctx))
            .for_whom(Who::Unasked)
            .limit(OG_LIMIT),
    ]
}

async fn card(env: Arc<Env>, ctx: Ctx) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let id = id.strip_prefix('@').unwrap_or(id);
    let select = r#"select u.id, coalesce(p."displayName", u.name), u.handle, u.username,
            coalesce(p."customImage", u.image), p.bio, u."followerCount", u."deletionScheduledAt" is not null
        from "user" u left join user_profile p on p."userId" = u.id where "#;
    let by_handle = format!("{select}u.handle = $1");
    let by_id = format!("{select}u.id = $1");
    let found = match ctx.db.one("og.profile.byHandle", &by_handle, &[&id]).await? {
        Some(row) => Some(row),
        None => ctx.db.one("og.profile.byId", &by_id, &[&id]).await?,
    };
    // An account in its deletion grace period is hidden at once, like its profile page.
    let Some(row) = found.filter(|row| !row.get::<_, bool>(7)) else { return Ok(not_found()) };
    let user: String = row.try_get(0)?;
    let sql = r#"select count(*) from rmheet where "userId" = $1 and "deletedAt" is null"#;
    let posts = ctx.db.one("og.profile.posts", sql, &[&user]).await?;
    let posts = posts.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0);

    let name: Option<String> = row.try_get(1)?;
    let handle: Option<String> = row.try_get(2)?;
    let data = Profile {
        id: user,
        name: name.filter(|name| !name.is_empty()).unwrap_or_else(|| "RMH Studios".to_owned()),
        handle: handle.or(row.try_get(3)?),
        image: row.try_get(4)?,
        bio: row.try_get(5)?,
        followers: i64::from(row.try_get::<_, i32>(6)?),
        posts,
    };
    let body = profile::png(&env, data).await.map_err(undrawn)?;
    Ok(png(body, TEN_MINUTES_HOUR_DAY))
}
