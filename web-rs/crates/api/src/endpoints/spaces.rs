//! Live spaces (`lib/spaces.server.ts`): the titled rooms of `group_call`. Making one is Node's, which says what is wrong
//! with a body in its schema's own words.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::Reply;

const START: Limit = Limit::new("space-start", 20.0, 60_000);
const END: Limit = Limit::new("space-end", 20.0, 60_000);
/// How long a member is said to be somewhere without saying so again (`ACTIVITY_TTL_MS`).
const ACTIVITY: Duration = Duration::from_secs(120);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/spaces", listed).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/spaces/live", live).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/spaces/$id", one).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/spaces/$id/start", start).limit(START),
        endpoint(Method::POST, "/api/spaces/$id/end", end).limit(END),
    ]
}

#[derive(Serialize)]
struct Community {
    id: String,
    slug: String,
    name: String,
    icon: Option<String>,
    color: Option<String>,
}

#[derive(Serialize)]
struct Pinned {
    kind: String,
    r#ref: String,
}

/// `parseSpacePinned`.
fn pinned(value: Option<&Any>) -> Option<Pinned> {
    let value = value?;
    let r#ref = value.get("ref")?.as_str().filter(|r#ref| (1..=500).contains(&js::len(r#ref)))?;
    let kind = value.get("kind")?.as_str().filter(|kind| matches!(*kind, "post" | "url" | "tube_room"))?;
    Some(Pinned { kind: kind.to_owned(), r#ref: r#ref.to_owned() })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Space {
    id: String,
    host_id: String,
    community_id: Option<String>,
    title: String,
    status: &'static str,
    scheduled_at: Option<At>,
    started_at: Option<At>,
    ended_at: Option<At>,
    pinned: Option<Pinned>,
    record_chat: bool,
    created_at: At,
    host: Arc<Person>,
    community: Option<Community>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transcript: Option<Vec<Said>>,
}

const SELECT: &str = r#"select g.id, g."hostId", g."communityId", coalesce(g.title, ''), g.status::text,
    g."scheduledAt", g."startedAt", g."endedAt", g.pinned, g."recordChat", g."createdAt",
    c.id, c.slug, c.name, c.icon, c.color"#;
const FROM: &str = r#"group_call g left join community c on c.id = g."communityId""#;
const WIDTH: usize = 16;

/// The room's status in the words of a space.
fn status(of: &str) -> &'static str {
    match of {
        "SCHEDULED" => "SCHEDULED",
        "ACTIVE" | "RINGING" => "LIVE",
        _ => "ENDED",
    }
}

async fn shaped(app: &App, rows: &[tokio_postgres::Row]) -> Result<Vec<Space>, Fail> {
    let hosts = rows.iter().map(|row| row.try_get(1)).collect::<Result<Vec<String>, _>>()?;
    let people: HashMap<String, Arc<Person>> = people::fresh(app, &hosts).await?;
    rows.iter()
        .zip(hosts)
        .map(|(row, host_id)| {
            let stored: Option<js::Json> = row.try_get(8)?;
            let community = match row.try_get::<_, Option<String>>(11)? {
                Some(id) => Some(Community {
                    id,
                    slug: row.try_get(12)?,
                    name: row.try_get(13)?,
                    icon: row.try_get(14)?,
                    color: row.try_get(15)?,
                }),
                None => None,
            };
            let host = people.get(&host_id).cloned().ok_or_else(|| Fail::broke("a host is not there"))?;
            Ok(Space {
                id: row.try_get(0)?,
                community_id: row.try_get(2)?,
                title: row.try_get(3)?,
                status: status(row.try_get(4)?),
                scheduled_at: row.try_get(5)?,
                started_at: row.try_get(6)?,
                ended_at: row.try_get(7)?,
                pinned: pinned(stored.as_ref()),
                record_chat: row.try_get(9)?,
                created_at: row.try_get(10)?,
                host,
                community,
                host_id,
                transcript: None,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    #[serde(flatten)]
    space: Space,
    audience_count: Option<i32>,
    voice_count: i64,
    voice_only: bool,
}

#[derive(Serialize)]
struct Spaces {
    spaces: Vec<Open>,
}

/// `listLiveSpaces`: the open spaces, and the voice rooms of public communities that somebody is in.
async fn open_rooms(app: &App) -> Result<Spaces, Fail> {
    let public = r#"exists (select 1 from community p where p.id = g."communityId" and not p."isPrivate")"#;
    let sql = format!(
        r#"{SELECT}, (select count(*) from group_call_participant v where v."callId" = g.id and v.status = 'JOINED'),
            g.title is null
        from {FROM} where g.status = 'ACTIVE' and g."endedAt" is null
            and ((g.title is not null and (g."communityId" is null or {public}))
                or (g.title is null and g.origin = 'COMMUNITY' and {public} and exists (select 1
                    from group_call_participant j where j."callId" = g.id and j.status = 'JOINED')))
        order by g."startedAt" desc, g.id limit 20"#
    );
    let rows = app.db.all("groupCall.live", &sql, &[]).await?;
    let spaces = shaped(app, &rows).await?;
    let spaces = spaces
        .into_iter()
        .zip(&rows)
        .map(|(space, row)| {
            Ok(Open {
                space,
                audience_count: None,
                voice_count: row.try_get(WIDTH)?,
                voice_only: row.try_get(WIDTH + 1)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Spaces { spaces })
}

async fn listed(ctx: Ctx, query: crate::endpoint::Query) -> Result<Reply, Fail> {
    if query.first("live") != Some("1") {
        return Ok(Reply::error(400, "Pass ?live=1 to list live spaces"));
    }
    Reply::json(&open_rooms(&ctx).await?)
}

async fn live(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let reply = Reply::json(&open_rooms(&ctx).await?)?;
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=5, stale-while-revalidate=20"))
}

#[derive(Serialize)]
struct Writer {
    id: String,
    username: Option<String>,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Said {
    id: String,
    body: String,
    created_at: At,
    author: Writer,
}

#[derive(Serialize)]
struct One {
    space: Space,
}

async fn titled(app: &App, id: &str) -> Result<Option<Space>, Fail> {
    let sql = format!("{SELECT} from {FROM} where g.id = $1 and g.title is not null");
    let rows = app.db.all("groupCall.space", &sql, &[&id]).await?;
    Ok(shaped(app, &rows).await?.pop())
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let not_found = || Reply::error(404, "Not found");
    let Some(mut space) = titled(&ctx, id).await? else { return Ok(not_found()) };
    // A space of a private community is only its members' to see.
    if let Some(community) = &space.community_id {
        let viewer = ctx.member().map(|member| member.id.as_str());
        let sql = r#"select 1 from community p where p.id = $1 and p."isPrivate" and not exists
            (select 1 from community_member m where m."communityId" = p.id and m."userId" = $2::text)"#;
        if ctx.db.one("community.closedTo", sql, &[community, &viewer]).await?.is_some() {
            return Ok(not_found());
        }
    }
    if space.status == "ENDED" && space.record_chat {
        let sql = r#"select m.id, m.body, m."createdAt", u.id, u.username, u.handle,
                coalesce(p."displayName", u.name), coalesce(p."customImage", u.image)
            from group_call_message m join "user" u on u.id = m."userId"
            left join user_profile p on p."userId" = u.id
            where m."callId" = $1 order by m."createdAt", m.id limit 1000"#;
        let rows = ctx.db.all("groupCallMessage.transcript", sql, &[&id]).await?;
        let said = rows
            .iter()
            .map(|row| {
                Ok(Said {
                    id: row.try_get(0)?,
                    body: row.try_get(1)?,
                    created_at: row.try_get(2)?,
                    author: Writer {
                        id: row.try_get(3)?,
                        username: row.try_get(4)?,
                        handle: row.try_get(5)?,
                        name: row.try_get(6)?,
                        image: row.try_get(7)?,
                    },
                })
            })
            .collect::<Result<_, Fail>>()?;
        space.transcript = Some(said);
    }
    Reply::json(&One { space })
}

/// The host of a space, its status and when it began.
async fn mine(app: &App, id: &str) -> Result<Option<(String, &'static str, Option<At>)>, Fail> {
    let sql = r#"select "hostId", status::text, "startedAt" from group_call where id = $1 and title is not null"#;
    let Some(row) = app.db.one("groupCall.host", sql, &[&id]).await? else { return Ok(None) };
    Ok(Some((row.try_get(0)?, status(row.try_get(1)?), row.try_get(2)?)))
}

async fn start(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let Some((host, state, began)) = mine(&ctx, id).await? else {
        return Ok(Reply::error(404, "Space not found"));
    };
    if host != *me {
        return Ok(Reply::error(403, "Only the host can start this Space"));
    }
    let ended = || Reply::error(400, "This Space has already ended");
    if state == "ENDED" {
        return Ok(ended());
    }
    // Only one that has not ended meanwhile.
    let sql = r#"update group_call set status = 'ACTIVE', "startedAt" = $2
        where id = $1 and status in ('SCHEDULED', 'ACTIVE') returning 1"#;
    let began = began.unwrap_or_else(At::now);
    if ctx.db.all("groupCall.start", sql, &[&id, &began]).await?.is_empty() {
        return Ok(ended());
    }
    let space = titled(&ctx, id).await?.ok_or_else(|| Fail::broke("the space is gone"))?;
    if let Some(redis) = &ctx.redis {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Activity<'a> {
            kind: &'static str,
            space_id: &'a str,
            label: String,
        }
        let activity = Activity { kind: "space", space_id: id, label: format!("Live: {}", space.title) };
        redis.set(&format!("presence:activity:{me}"), &js::stringify(&activity)?, ACTIVITY).await;
    }
    Reply::json(&One { space })
}

async fn end(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let Some((host, state, _)) = mine(&ctx, id).await? else { return Ok(Reply::error(404, "Space not found")) };
    if host != *me {
        return Ok(Reply::error(403, "Only the host can end this Space"));
    }
    // Ending twice keeps the first end.
    let ending = state != "ENDED";
    if ending {
        let sql = r#"update group_call set status = 'ENDED', "endedAt" = $2 where id = $1"#;
        ctx.db.all("groupCall.end", sql, &[&id, &At::now()]).await?;
    }
    let Some(space) = titled(&ctx, id).await? else { return Ok(Reply::error(404, "Space not found")) };
    if ending && let Some(redis) = &ctx.redis {
        redis.delete(&format!("presence:activity:{me}")).await;
    }
    Reply::json(&One { space })
}
