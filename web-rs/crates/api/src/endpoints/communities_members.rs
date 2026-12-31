//! A community's members: who they are, what each has chosen, who asks to be one
//! (`lib/communities/api/communities.$slug.{members,my-standing,alerts,join-requests,invites,contributors}.server.ts`).

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Value};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{array, object, one_of, text};

use super::community_guard as guard;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/members", members).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug/my-standing", my_standing).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/alerts", alerts).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/join-requests", join_requests).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/invites", invites).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/contributors", contributors).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/communities/$slug/alerts", set_alerts).limit(WRITE),
        endpoint(Method::PUT, "/api/communities/$slug/flair-follows", follow_flairs).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Members {
    viewer_role: Option<String>,
    created_by_id: String,
    members: Vec<Member>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    role: String,
    joined_at: At,
}

async fn members(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let sql = r#"select u.id, u.name, u.handle, u.image, m.role::text, m."joinedAt"
        from community_member m join "user" u on u.id = m."userId"
        where m."communityId" = $1 order by m.role desc, m."joinedAt", m.id limit 500"#;
    let rows = ctx.db.all("communityMember.roster", sql, &[&community.id]).await?;
    let member = |row: &Row| {
        Ok(Member {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            image: row.try_get(3)?,
            role: row.try_get(4)?,
            joined_at: row.try_get(5)?,
        })
    };
    Reply::json(&Members {
        viewer_role: community.role,
        created_by_id: community.created_by_id,
        members: rows.iter().map(member).collect::<Result<_, Fail>>()?,
    })
}

#[derive(Serialize)]
struct Standing {
    standing: Option<Held>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    kind: &'static str,
    ends_at: Option<At>,
}

async fn my_standing(ctx: Ctx, (): ()) -> Result<Json<Standing>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::find(&ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    let held = guard::sanction(&ctx, &community.id, me).await?;
    Ok(Json(Standing { standing: held.map(|held| Held { kind: held.kind, ends_at: held.ends_at }) }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Alerts {
    level: &'static str,
    too_large: bool,
}

/// `MAX_ALERT_RECIPIENTS`.
const MOST_ALERTED: i32 = 5000;

/// `getPostAlerts`. None when they are not a member.
async fn alerts_of(ctx: &Ctx, community: &str, user: &str) -> Result<Option<Alerts>, Fail> {
    let sql = r#"select m."postAlerts", c."memberCount" from community_member m
        join community c on c.id = m."communityId" where m."communityId" = $1 and m."userId" = $2"#;
    let row = ctx.db.one("communityMember.postAlerts", sql, &[&community, &user]).await?;
    row.map(|row| {
        let level: String = row.try_get(0)?;
        let too_large = row.try_get::<_, i32>(1)? > MOST_ALERTED;
        Ok(Alerts { level: if level == "all" { "all" } else { "off" }, too_large })
    })
    .transpose()
}

fn join_first() -> Fail {
    Reply::code(403, "COMMUNITY_JOIN_REQUIRED", "Join the community first").into()
}

async fn alerts(ctx: Ctx, (): ()) -> Result<Json<Alerts>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::member(&ctx, ctx.param("slug"), me).await?;
    alerts_of(&ctx, &community.id, me).await?.map(Json).ok_or_else(join_first)
}

struct Level(&'static str);

impl Input for Level {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Level(object(given.body)?.must("level", one_of(&["off", "all"]))?))
    }
}

async fn set_alerts(ctx: Ctx, Level(level): Level) -> Result<Json<Alerts>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::member(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"update community_member set "postAlerts" = $3 where "communityId" = $1 and "userId" = $2
        returning id"#;
    let written = ctx.db.all("communityMember.setPostAlerts", sql, &[&community.id, me, &level]).await?;
    if written.is_empty() {
        return Err(join_first());
    }
    alerts_of(&ctx, &community.id, me).await?.map(Json).ok_or_else(join_first)
}

/// `FLAIR_MAX_PER_COMMUNITY`.
const MOST_FLAIRS: usize = 20;

struct Followed(Vec<String>);

impl Input for Followed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = object(given.body)?.must("flairIds", array(0..=MOST_FLAIRS, text(0..=64)))?;
        Ok(Followed(ids.into_iter().map(str::to_owned).collect()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Following {
    followed_flair_ids: Vec<String>,
}

async fn follow_flairs(ctx: Ctx, Followed(asked): Followed) -> Result<Json<Following>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::member(&ctx, ctx.param("slug"), me).await?;
    // `listFlairs`: the community's own and the one a challenge's winner is given.
    let sql = r#"select id from community_flair where "communityId" = $1 order by position, "createdAt", id limit $2"#;
    let rows = ctx.db.all("communityFlair.ids", sql, &[&community.id, &(MOST_FLAIRS as i64 + 1)]).await?;
    let there = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let mut next: Vec<String> = Vec::new();
    for id in asked {
        if there.contains(&id) && !next.contains(&id) {
            next.push(id);
        }
    }
    let sql = r#"update community_member set "followedFlairIds" = $3 where "communityId" = $1 and "userId" = $2
        returning id"#;
    let written = ctx.db.all("communityMember.followFlairs", sql, &[&community.id, me, &next]).await?;
    if written.is_empty() {
        return Err(Reply::error(404, "Join the community first").into());
    }
    Ok(Json(Following { followed_flair_ids: next }))
}

#[derive(Serialize)]
struct Requests {
    requests: Vec<Request>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    message: Option<String>,
    created_at: At,
    user: Person,
}

async fn join_requests(ctx: Ctx, (): ()) -> Result<Json<Requests>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let sql = r#"select id::text, message, "createdAt", "userId" from community_join_request
        where "communityId" = $1 and status = 'PENDING' order by id limit 100"#;
    let rows = ctx.db.all("communityJoinRequest.pending", sql, &[&community.id]).await?;
    let ids = rows.iter().map(|row| row.try_get(3)).collect::<Result<Vec<String>, _>>()?;
    let known = people::fresh(&ctx, &ids).await?;
    let request = |(row, id): (&Row, &String)| {
        Ok(Request {
            id: row.try_get(0)?,
            message: row.try_get(1)?,
            created_at: row.try_get(2)?,
            user: known.get(id).map_or_else(|| Person::nameless(id), |person| (**person).clone()),
        })
    };
    Ok(Json(Requests { requests: rows.iter().zip(&ids).map(request).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Invites {
    invites: Vec<Invite>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invite {
    id: String,
    code: String,
    max_uses: Option<i32>,
    uses: i32,
    expires_at: Option<At>,
    created_at: At,
    created_by: Chip,
    state: &'static str,
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

async fn invites(ctx: Ctx, (): ()) -> Result<Json<Invites>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let now = At::now();
    let sql = r#"select i.id::text, i.code, i."maxUses", i.uses, i."expiresAt", i."createdAt", u.id, u.name, u.handle
        from community_invite i join "user" u on u.id = i."createdById"
        where i."communityId" = $1 and i."revokedAt" is null order by i.id desc limit 100"#;
    let rows = ctx.db.all("communityInvite.live", sql, &[&community.id]).await?;
    let invite = |row: &Row| {
        let (max_uses, uses, expires_at): (Option<i32>, i32, Option<At>) =
            (row.try_get(2)?, row.try_get(3)?, row.try_get(4)?);
        let state = if expires_at.is_some_and(|at| at <= now) {
            "expired"
        } else if max_uses.is_some_and(|most| uses >= most) {
            "exhausted"
        } else {
            "active"
        };
        Ok(Invite {
            id: row.try_get(0)?,
            code: row.try_get(1)?,
            max_uses,
            uses,
            expires_at,
            created_at: row.try_get(5)?,
            created_by: Chip { id: row.try_get(6)?, name: row.try_get(7)?, handle: row.try_get(8)? },
            state,
        })
    };
    Ok(Json(Invites { invites: rows.iter().map(invite).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
struct Contributors {
    contributors: Vec<Contributor>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contributor {
    user: Person,
    star_posts: i32,
    challenge_wins: i32,
    score: i32,
    role_tags: Value,
}

/// The ten who helped most, without those left off every board (`leaderboardHiddenUserIds`). Node keeps the ranking
/// for five minutes and that list for one in its own memory; here both are read each time, so neither is behind.
async fn contributors(ctx: Ctx, (): ()) -> Result<Json<Contributors>, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let sql = r#"select s."userId", s."starPosts", s."challengeWins", s.score,
            coalesce(to_jsonb(m."roleTags"), '[]'::jsonb)
        from community_contributor_score s
        join "user" u on u.id = s."userId"
        left join user_profile up on up."userId" = s."userId"
        left join community_member m on m."communityId" = s."communityId" and m."userId" = s."userId"
        where s."communityId" = $1 and s.score > 0 and not coalesce(up."hideFromLeaderboards", false)
            and not coalesce(u."bannedUntil" > $2, false) and u."deletionScheduledAt" is null
        order by s.score desc, s."userId" limit 10"#;
    let rows = ctx.db.all("communityContributorScore.top", sql, &[&community.id, &At::now()]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let known = people::fresh(&ctx, &ids).await?;
    let contributor = |(row, id): (&Row, &String)| {
        Ok(Contributor {
            user: known.get(id).map_or_else(|| Person::nameless(id), |person| (**person).clone()),
            star_posts: row.try_get(1)?,
            challenge_wins: row.try_get(2)?,
            score: row.try_get(3)?,
            role_tags: row.try_get(4)?,
        })
    };
    Ok(Json(Contributors { contributors: rows.iter().zip(&ids).map(contributor).collect::<Result<_, Fail>>()? }))
}
