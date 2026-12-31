//! The developer API's reads of a key owner's notifications, communities and RMHTube (`lib/api/v1/*.server.ts`), and
//! the removal of a saved video.

use std::collections::HashMap;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, scope, v1};
use crate::developer_input::{filled, last, one_of, text, whole};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/me/notifications", scope("read:notifications"), notifications),
        v1(Method::GET, "/api/v1/me/communities", scope("read:communities"), memberships),
        v1(Method::GET, "/api/v1/communities/$slug", scope("read:communities"), community),
        v1(Method::GET, "/api/v1/communities/$slug/rules", scope("read:communities"), rules),
        v1(Method::GET, "/api/v1/me/rmhtube/stats", scope("read:rmhtube"), watch_stats),
        v1(Method::GET, "/api/v1/me/rmhtube/watch-later", scope("read:rmhtube"), watch_later),
        v1(Method::DELETE, "/api/v1/me/rmhtube/watch-later/$id", scope("write:rmhtube").idempotent(), unsave),
    ]
}

#[derive(Serialize)]
struct Data<T> {
    data: Vec<T>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Paged<T> {
    data: Vec<T>,
    next_cursor: Option<String>,
}

fn invalid(dev: &Dev, message: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("invalid_request", message, 400))
}

macro_rules! read {
    ($dev:expr, $value:expr) => {
        match $value {
            Ok(value) => value,
            Err(why) => return invalid(&$dev, &why),
        }
    };
}

// ─── Notifications ───────────────────────────────────────────────────────

/// `NO_STORE`.
fn kept_by_nobody(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

/// `<time>|<id>`, or the old bare time (`decodeNotificationCursor`).
fn notification_cursor(raw: &str) -> Option<(At, Option<&str>)> {
    let (iso, id) = raw.split_once('|').map_or((raw, None), |(iso, id)| (iso, Some(id)));
    if id.is_some_and(|id| id.is_empty() || js::len(id) > 64) {
        return None;
    }
    Some((At::parse(iso)?, id))
}

struct Inbox<'a> {
    limit: i64,
    cursor: Option<&'a str>,
    unread: bool,
}

fn inbox_query(dev: &Dev) -> Result<Inbox<'_>, String> {
    let asked = last(dev, "limit").and_then(js::parse_int);
    let limit = asked.filter(|n| n.is_finite() && *n > 0.0).map_or(20.0, |n| n.min(50.0));
    let cursor = text(last(dev, "cursor"), 0, 120)?.filter(|cursor| !cursor.is_empty());
    if cursor.is_some_and(|cursor| notification_cursor(cursor).is_none()) {
        return Err("Invalid cursor.".to_owned());
    }
    let unread = one_of(last(dev, "unread"), &["true", "false"])? == Some("true");
    Ok(Inbox { limit: limit as i64, cursor, unread })
}

#[derive(Serialize)]
struct Actor {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notice {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    entity_type: Option<String>,
    entity_id: Option<String>,
    preview: Option<String>,
    key: Option<String>,
    params: Option<Json>,
    link: Option<String>,
    read: bool,
    created_at: At,
    actor: Option<Actor>,
}

/// `paramsOf`: the texts and finite numbers of an object, and nothing else.
fn params_of(value: Option<Json>) -> Json {
    let fields = match value {
        Some(Json::Object(fields)) => fields,
        _ => Vec::new(),
    };
    let kept = |value: &Json| match value {
        Json::String(_) => true,
        Json::Number(n) => n.is_finite(),
        _ => false,
    };
    Json::Object(fields.into_iter().filter(|(_, value)| kept(value)).collect())
}

async fn notifications(dev: Dev) -> Result<Reply, Fail> {
    let q = match inbox_query(&dev) {
        Ok(q) => q,
        Err(why) => return Ok(kept_by_nobody(invalid(&dev, &why)?)),
    };
    let mut sql = Sql::new(
        r#"select n.id, n.type::text, n."entityType", n."entityId", n.preview, n."previewKey", n."previewParams",
        n.link, n.read, n."createdAt", u.id, coalesce(up."displayName", u.name), u.handle,
        coalesce(up."customImage", u.image)
        from notification n left join "user" u on u.id = n."actorId" left join user_profile up on up."userId" = u.id"#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where n."userId" = {me}"#));
    if q.unread {
        sql.push(" and not n.read");
    }
    if let Some((at, id)) = q.cursor.and_then(notification_cursor) {
        let at = sql.arg(at);
        match id {
            None => {
                sql.push(&format!(r#" and n."createdAt" < {at}"#));
            }
            Some(id) => {
                let id = sql.arg(id.to_owned());
                sql.push(&format!(r#" and (n."createdAt" < {at} or (n."createdAt" = {at} and n.id < {id}))"#));
            }
        }
    }
    let limit = sql.arg(q.limit);
    sql.push(&format!(r#" order by n."createdAt" desc, n.id desc limit {limit}"#));
    let rows = sql.all(&dev.db, "v1.notifications").await?;
    let data = rows
        .iter()
        .map(|row| {
            let key: Option<String> = row.try_get(5)?;
            let params =
                if key.as_deref().is_some_and(|key| !key.is_empty()) { Some(params_of(row.try_get(6)?)) } else { None };
            let actor = match row.try_get::<_, Option<String>>(10)? {
                Some(id) => {
                    Some(Actor { id, name: row.try_get(11)?, handle: row.try_get(12)?, image: row.try_get(13)? })
                }
                None => None,
            };
            Ok(Notice {
                id: row.try_get(0)?,
                kind: row.try_get(1)?,
                entity_type: row.try_get(2)?,
                entity_id: row.try_get(3)?,
                preview: row.try_get(4)?,
                key,
                params,
                link: row.try_get(7)?,
                read: row.try_get(8)?,
                created_at: row.try_get(9)?,
                actor,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor =
        data.last().filter(|_| data.len() as i64 == q.limit).map(|last| format!("{}|{}", last.created_at, last.id));
    Ok(kept_by_nobody(dev.json(&Paged { data, next_cursor })?))
}

// ─── Communities ─────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Membership {
    id: String,
    slug: String,
    name: String,
    icon: Option<String>,
    is_private: bool,
    member_count: i32,
    role: String,
    joined_at: At,
}

async fn memberships(dev: Dev) -> Result<Reply, Fail> {
    let limit = read!(dev, whole(filled(&dev, "limit"), 1, 50)).unwrap_or(20);
    let cursor = read!(dev, text(filled(&dev, "cursor"), 0, 64));
    let mut sql = Sql::new(
        r#"select m.id, c.id, c.slug, c.name, c.icon, c."isPrivate", c."memberCount", m.role::text, m."joinedAt"
        from community_member m join community c on c.id = m."communityId""#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where m."userId" = {me}"#));
    // Prisma's cursor: the place of its row, whosever it is, which is then left out.
    let skip = cursor.map(|cursor| {
        let cursor = sql.arg(cursor.to_owned());
        sql.push(&format!(
            r#" and exists (select 1 from community_member at where at.id = {cursor}
            and (m."joinedAt" < at."joinedAt" or (m."joinedAt" = at."joinedAt" and m.id <= at.id)))"#
        ));
    });
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by m."joinedAt" desc, m.id desc limit {most}"#));
    if skip.is_some() {
        sql.push(" offset 1");
    }
    let mut rows = sql.all(&dev.db, "v1.memberships").await?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let data = rows
        .iter()
        .map(|row| {
            Ok(Membership {
                id: row.try_get(1)?,
                slug: row.try_get(2)?,
                name: row.try_get(3)?,
                icon: row.try_get(4)?,
                is_private: row.try_get(5)?,
                member_count: row.try_get(6)?,
                role: row.try_get(7)?,
                joined_at: row.try_get(8)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let next_cursor = match rows.last() {
        Some(last) if more => Some(last.try_get(0)?),
        _ => None,
    };
    dev.json(&Paged { data, next_cursor })
}

/// `communityPath`, then `getCommunity`: the row, and the role of the key's owner in it. None for a community that
/// is not there, or is private and theirs to see only from outside.
async fn seen_community(dev: &Dev) -> Result<Result<Option<(Row, Option<String>)>, String>, Fail> {
    let slug = dev.param("slug");
    if slug.is_empty() {
        return Ok(Err("A community slug is required.".to_owned()));
    }
    if let Err(why) = text(Some(slug), 1, 80) {
        return Ok(Err(why));
    }
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    if !(slug.as_bytes()[0].is_ascii_alphanumeric() && slug.bytes().all(word)) {
        return Ok(Err("Not a community slug.".to_owned()));
    }
    let sql = r#"select c.id, c.slug, c.name, c.description, c.icon, c.color, c."isPrivate", c."memberCount",
        c."createdAt", c."verificationLevel", c."verificationValue", c."flairRequired", c."requireImageAlt",
        (select m.role::text from community_member m where m."communityId" = c.id and m."userId" = $2)
        from community c where c.slug = $1"#;
    let args: [&dyn Arg; 2] = [&slug, &dev.user_id];
    let Some(row) = dev.db.one("v1.community", sql, &args).await? else { return Ok(Ok(None)) };
    let role: Option<String> = row.try_get(13)?;
    if row.try_get::<_, bool>(6)? && role.is_none() {
        return Ok(Ok(None));
    }
    Ok(Ok(Some((row, role))))
}

fn no_community(dev: &Dev) -> Result<Reply, Fail> {
    Ok(dev.error_as("not_found", "Community not found.", 404))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    is_private: bool,
    member_count: i32,
    created_at: At,
    is_member: bool,
    role: Option<String>,
    posting: Posting,
    flairs: Vec<Flair>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Posting {
    verification: Verification,
    flair_required: bool,
    require_image_alt: bool,
}

#[derive(Serialize)]
struct Verification {
    level: &'static str,
    value: i32,
}

#[derive(Serialize)]
struct Flair {
    id: String,
    name: String,
    color: String,
}

async fn community(dev: Dev) -> Result<Reply, Fail> {
    let Some((row, role)) = read!(dev, seen_community(&dev).await?) else { return no_community(&dev) };
    let id: String = row.try_get(0)?;
    // `normalizeVerificationRule`.
    let stored: i32 = row.try_get(10)?;
    let (level, value) = match row.try_get::<_, &str>(9)? {
        "account_age" => ("account_age", stored.clamp(1, 365)),
        "member_age" => ("member_age", stored.clamp(1, 60 * 24 * 30)),
        "email" => ("email", 0),
        _ => ("none", 0),
    };
    let sql = r#"select id, name, color from community_flair where "communityId" = $1
        order by position asc, "createdAt" asc, id asc limit 21"#;
    let flairs = dev
        .db
        .all("v1.community.flairs", sql, &[&id])
        .await?
        .iter()
        .map(|row| {
            let color: String = row.try_get(2)?;
            let preset = ["accent", "success", "warning", "danger", "neutral"].contains(&color.as_str());
            let color = if preset { color } else { "accent".to_owned() };
            Ok(Flair { id: row.try_get(0)?, name: row.try_get(1)?, color })
        })
        .collect::<Result<_, Fail>>()?;
    dev.json(&Community {
        slug: row.try_get(1)?,
        name: row.try_get(2)?,
        description: row.try_get(3)?,
        icon: row.try_get(4)?,
        color: row.try_get(5)?,
        is_private: row.try_get(6)?,
        member_count: row.try_get(7)?,
        created_at: row.try_get(8)?,
        is_member: role.is_some(),
        role: role.filter(|role| matches!(role.as_str(), "MOD" | "ADMIN" | "MEMBER")),
        posting: Posting {
            verification: Verification { level, value },
            flair_required: row.try_get(11)?,
            require_image_alt: row.try_get(12)?,
        },
        flairs,
        id,
    })
}

#[derive(Serialize)]
struct Rule {
    id: String,
    position: i32,
    title: String,
    description: Option<String>,
}

async fn rules(dev: Dev) -> Result<Reply, Fail> {
    let Some((row, _)) = read!(dev, seen_community(&dev).await?) else { return no_community(&dev) };
    let id: String = row.try_get(0)?;
    let sql = r#"select id, position, title, description from community_rule where "communityId" = $1
        order by position asc, "createdAt" asc, id asc limit 15"#;
    let data = dev
        .db
        .all("v1.community.rules", sql, &[&id])
        .await?
        .iter()
        .map(|row| {
            Ok(Rule {
                id: row.try_get(0)?,
                position: row.try_get(1)?,
                title: row.try_get(2)?,
                description: row.try_get(3)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    dev.json(&Data { data })
}

// ─── RMHTube ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Counters {
    total_watch_time_minutes: i32,
    videos_watched: i32,
    rooms_created: i32,
    rooms_joined: i32,
    messages_sent: i32,
    reactions_used: i32,
}

#[derive(Serialize)]
struct WatchDay {
    day: String,
    minutes: i64,
}

#[derive(Serialize)]
struct Stats {
    counters: Counters,
    paused: bool,
    days: Vec<WatchDay>,
}

/// `getMyStats`.
async fn watch_stats(dev: Dev) -> Result<Reply, Fail> {
    let today = At::now().0.div_euclid(DAY) * DAY;
    let day = |back: i64| At(today - back * DAY).to_string()[..10].to_owned();
    let counted = r#"select "totalWatchTimeMinutes", "videosWatched", "roomsCreated", "roomsJoined", "messagesSent",
        "reactionsUsed", paused from rmhtube_user_stats where "userId" = $1"#;
    let watched = r#"select day, minutes from rmhtube_watch_day where "userId" = $1 and day >= $2"#;
    let from = day(29);
    let of_stats: [&dyn Arg; 1] = [&dev.user_id];
    let of_days: [&dyn Arg; 2] = [&dev.user_id, &from];
    let (row, rows) = tokio::try_join!(
        dev.db.one("v1.rmhtube.stats", counted, &of_stats),
        dev.db.all("v1.rmhtube.days", watched, &of_days),
    )?;
    let count =
        |at: usize| -> Result<i32, Fail> { Ok(row.as_ref().map(|row| row.try_get(at)).transpose()?.unwrap_or(0)) };
    let counters = Counters {
        total_watch_time_minutes: count(0)?,
        videos_watched: count(1)?,
        rooms_created: count(2)?,
        rooms_joined: count(3)?,
        messages_sent: count(4)?,
        reactions_used: count(5)?,
    };
    let paused = row.as_ref().map(|row| row.try_get(6)).transpose()?.unwrap_or(false);
    let mut minutes: HashMap<String, i64> = HashMap::new();
    for row in &rows {
        *minutes.entry(row.try_get(0)?).or_default() += i64::from(row.try_get::<_, i32>(1)?.max(0));
    }
    let days = (0..30)
        .rev()
        .map(|back| {
            let day = day(back);
            WatchDay { minutes: minutes.get(&day).copied().unwrap_or(0), day }
        })
        .collect();
    dev.json(&Stats { counters, paused, days })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    url: String,
    title: String,
    created_at: At,
}

async fn watch_later(dev: Dev) -> Result<Reply, Fail> {
    let limit = read!(dev, whole(filled(&dev, "limit"), 1, 50)).unwrap_or(50);
    let cursor = read!(dev, text(filled(&dev, "cursor"), 0, 120));
    let after = match cursor {
        None => None,
        Some(raw) => {
            let mut parts = raw.split('|');
            let read = match (parts.next(), parts.next(), parts.next()) {
                (Some(iso), Some(id), None) => {
                    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
                    let id = Some(id).filter(|id| (1..=40).contains(&id.len()) && id.bytes().all(word));
                    At::parse(iso).zip(id)
                }
                _ => None,
            };
            match read {
                Some(after) => Some(after),
                None => return invalid(&dev, "Invalid cursor."),
            }
        }
    };
    let mut sql = Sql::new(r#"select id, url, title, "createdAt" from rmhtube_watch_later"#);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(at), sql.arg(id.to_owned()));
        sql.push(&format!(r#" and ("createdAt" > {at} or ("createdAt" = {at} and id > {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by "createdAt" asc, id asc limit {most}"#));
    let mut rows = sql.all(&dev.db, "v1.rmhtube.watchLater").await?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let data = rows
        .iter()
        .map(|row| {
            Ok(Saved { id: row.try_get(0)?, url: row.try_get(1)?, title: row.try_get(2)?, created_at: row.try_get(3)? })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let next_cursor = data.last().filter(|_| more).map(|last| format!("{}|{}", last.created_at, last.id));
    dev.json(&Paged { data, next_cursor })
}

async fn unsave(dev: Dev) -> Result<Reply, Fail> {
    let id = dev.param("id").to_owned();
    if !(1..=40).contains(&js::points(&id)) {
        return invalid(&dev, "Invalid id.");
    }
    let sql = r#"delete from rmhtube_watch_later where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    if dev.db.all("v1.rmhtube.unsave", sql, &args).await?.is_empty() {
        return Ok(dev.error_as("not_found", "Not found.", 404));
    }
    Ok(dev.no_content())
}
