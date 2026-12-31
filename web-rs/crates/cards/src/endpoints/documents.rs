//! Calendar files of one event each, and `/api/embed/oembed`.

use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;
use site_api::db::Arg;
use site_api::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::limit::{Limit, READ};
use site_api::people::{self, Person};
use site_api::reply::Reply;

use crate::Env;
use crate::documents::{Event, SITE, calendar, post_of, preview_text, xml_escape};

const OEMBED: Limit = Limit::new("oembed-provider", 60.0, 60_000);
const PRIVATE: &str = "private, no-store";
const PUBLIC: &str = "public, max-age=300";

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let env = env.clone();
    vec![
        endpoint(Method::GET, "/api/when/$id/ics", |ctx, ()| poll(ctx)).limit(READ),
        endpoint(Method::GET, "/api/office-hours/bookings/$id/ics", |ctx, ()| booking(ctx)).limit(READ),
        endpoint(Method::GET, "/api/events/$id/ics", |ctx, ()| event(ctx)).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/rmhtube/parties/$roomId/ics", |ctx, ()| party(ctx))
            .for_whom(Who::Unasked)
            .limit(READ),
        endpoint(Method::GET, "/api/embed/oembed", move |ctx, query: Query| oembed(env.clone(), ctx, query))
            .for_whom(Who::Unasked)
            .limit(OEMBED),
    ]
}

fn file(event: &Event, name: &str, cache: &str) -> Reply {
    let body = calendar(event, At::now()).into();
    Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body }
        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, &format!("attachment; filename=\"{name}\""))
        .header(header::CACHE_CONTROL, cache)
}

fn missing() -> Reply {
    Reply::error(404, "Not found")
}

/// The time a poll was locked to, for its creator, its invitees and who answered it.
async fn poll(ctx: Ctx) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let sql = r#"select p."creatorId", p.title, p.description, p."lockedStartMin", p."lockedEndMin",
        exists(select 1 from availability_poll_invitee i where i."pollId" = p.id and i."userId" = $2)
        or exists(select 1 from availability_poll_response r where r."pollId" = p.id and r."userId" = $2)
        from availability_poll p where p.id = $1"#;
    let Some(row) = ctx.db.one("when.ics", sql, &[&id, &me]).await? else { return Ok(missing()) };
    let (Some(start), Some(end)) = (row.get::<_, Option<i32>>(3), row.get::<_, Option<i32>>(4)) else {
        return Ok(missing());
    };
    if row.get::<_, String>(0) != me && !row.get::<_, bool>(5) {
        return Ok(missing());
    }
    let event = Event {
        id: format!("poll-{id}"),
        title: row.get(1),
        description: Some(row.get(2)),
        starts: At(i64::from(start) * 60_000),
        ends: Some(At(i64::from(end) * 60_000)),
        location: None,
        url: Some(format!("{SITE}/when/{id}")),
        canceled: false,
        sequence: 0,
        alarm_minutes: 0,
    };
    Ok(file(&event, "poll.ics", PRIVATE))
}

/// A booking of office hours, for its host and its guest.
async fn booking(ctx: Ctx) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    // The guest is the first whole answer to the event.
    let sql = r#"select e."hostId", e."startsAt", e."endsAt", e.description, e."canceledAt",
        (select r."userId" from rsvp r where r."eventId" = e.id and r."occurrenceAt" = $2 order by r.id limit 1)
        from event e where e.id = $1 and e.kind = 'office-hours' limit 1"#;
    let whole = At(0);
    let Some(row) = ctx.db.one("officeHours.ics", sql, &[&id, &whole]).await? else { return Ok(missing()) };
    let (host, guest): (Option<String>, Option<String>) = (row.get(0), row.get(5));
    let (Some(host), Some(guest)) = (host, guest) else { return Ok(missing()) };
    if host != me && guest != me {
        return Ok(missing());
    }
    let other = if me == host { guest } else { host.clone() };
    let sql = format!("select {} from {} where u.id = $1", people::COLUMNS, people::FROM);
    let other = match ctx.db.one("officeHours.other", &sql, &[&other]).await? {
        Some(row) => {
            let person = Person::read(&ctx.app, &row, 0)?;
            person.name.or(person.handle)
        }
        None => None,
    };
    let starts: At = row.get(1);
    let event = Event {
        id: format!("office-hours-{id}"),
        title: format!("Office hours with {}", other.as_deref().unwrap_or("a member")),
        description: Some(row.get(3)),
        starts,
        ends: Some(row.get::<_, Option<At>>(2).unwrap_or(starts)),
        location: None,
        url: Some(format!("{SITE}/office-hours/{host}")),
        canceled: row.get::<_, Option<At>>(4).is_some(),
        sequence: 0,
        alarm_minutes: 0,
    };
    Ok(file(&event, "office-hours.ics", PRIVATE))
}

/// `canViewEvent` and the event, for anybody with the link to a public one.
async fn event(ctx: Ctx) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let viewer: Option<String> = ctx.member().map(|user| user.id.clone());
    // A private event (a poll's) is for its host, co-hosts, whoever answered it and whoever its poll knows; a private
    // community's for its members; a draft for nobody.
    let sql = r#"select e.title, e.description, e."startsAt", e."endsAt", e."venueKind"::text, e."venueRef", e.href,
        e."canceledAt", c.name,
        (coalesce(c."isPrivate", false) or e.visibility::text <> 'PUBLIC'),
        e.visibility::text <> 'DRAFT'
        and (e.visibility::text <> 'PRIVATE' or ($2::text is not null and (
            e."hostId" = $2
            or exists(select 1 from event_cohost h where h."eventId" = e.id and h."userId" = $2)
            or exists(select 1 from rsvp r where r."eventId" = e.id and r."userId" = $2)
            or exists(select 1 from availability_poll p where p.id = e."pollId" and (p."creatorId" = $2
                or exists(select 1 from availability_poll_invitee i where i."pollId" = p.id and i."userId" = $2)
                or exists(select 1 from availability_poll_response a where a."pollId" = p.id and a."userId" = $2))))))
        and (coalesce(e."communityId", '') = '' or (c.id is not null and (not c."isPrivate"
            or exists(select 1 from community_member m where m."communityId" = c.id and m."userId" = $2))))
        from event e left join community c on c.id = e."communityId" where e.id = $1"#;
    let Some(row) = ctx.db.one("events.ics", sql, &[&id, &viewer]).await? else { return Ok(missing()) };
    if !row.get::<_, bool>(10) {
        return Ok(missing());
    }
    let kind: Option<String> = row.get(4);
    let venue: Option<String> = row.get::<_, Option<String>>(5).filter(|venue| !venue.is_empty());
    let by_address = kind.as_deref() == Some("URL");
    let location = match (&venue, by_address) {
        (_, true) => row.get(5),
        (Some(venue), false) => Some(format!("{}: {venue}", kind.as_deref().unwrap_or("null"))),
        (None, false) => row.get(8),
    };
    let url = match &venue {
        Some(venue) if by_address => venue.clone(),
        _ => format!("{SITE}{}", row.get::<_, Option<String>>(6).as_deref().unwrap_or("/calendar")),
    };
    let event = Event {
        id: id.clone(),
        title: row.get(0),
        description: Some(row.get(1)),
        starts: row.get(2),
        ends: row.get(3),
        location,
        url: Some(url),
        canceled: row.get::<_, Option<At>>(7).is_some(),
        sequence: 0,
        alarm_minutes: 0,
    };
    Ok(file(&event, "event.ics", if row.get(9) { PRIVATE } else { PUBLIC }))
}

/// One watch party. The room's code is what lets somebody add a link-only one.
async fn party(ctx: Ctx) -> Result<Reply, Fail> {
    #[derive(Serialize)]
    struct Refused {
        error: &'static str,
        reason: &'static str,
    }
    let refused = || {
        let body = Refused { error: "Request not allowed", reason: "NOT_FOUND" };
        Reply::json(&body).map(|reply| reply.status(http::StatusCode::NOT_FOUND))
    };
    let room = ctx.param("roomId").to_uppercase();
    if room.len() != 6 || !room.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
        return refused();
    }
    // No calendar file for a removed room.
    let sql = r#"select id, name, description, "scheduledFor", "updatedAt", "closedAt", "isPublic"
        from rmhtube_room where id = $1 and "moderatedAt" is null limit 1"#;
    let Some(row) = ctx.db.one("rmhtube.party.ics", sql, &[&room as &dyn Arg]).await? else { return refused() };
    let Some(starts) = row.get::<_, Option<At>>(3) else { return refused() };
    let id: String = row.get(0);
    let name = row.get::<_, Option<String>>(1);
    let name = name.as_deref().map(js::trim).filter(|name| !name.is_empty()).unwrap_or("RMH Tube watch party");
    let event = Event {
        id: format!("rmhtube-party-{id}"),
        title: name.to_owned(),
        description: row.get(2),
        starts,
        ends: Some(starts.plus(2 * 60 * 60 * 1000)),
        location: Some(format!("RMH Tube room {id}")),
        url: Some(format!("{SITE}/rmhtube/party/{id}")),
        canceled: row.get::<_, Option<At>>(5).is_some(),
        // A calendar replaces a held copy only when this rises.
        sequence: row.get::<_, At>(4).0.div_euclid(1000),
        alarm_minutes: 15,
    };
    let cache = if row.get(6) { PUBLIC } else { PRIVATE };
    Ok(file(&event, &format!("rmhtube-party-{id}.ics"), cache))
}

#[derive(Serialize)]
struct Payload {
    version: &'static str,
    #[serde(rename = "type")]
    kind: &'static str,
    provider_name: &'static str,
    provider_url: &'static str,
    title: String,
    author_name: String,
    author_url: String,
    html: String,
    width: f64,
    height: f64,
    thumbnail_url: String,
    thumbnail_width: u32,
    thumbnail_height: u32,
    cache_age: u32,
}

async fn oembed(env: Arc<Env>, ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let url = query.first("url").filter(|url| !url.is_empty());
    let format = query.first("format").filter(|format| !format.is_empty()).unwrap_or("json").to_lowercase();
    let Some(url) = url else { return Ok(Reply::error(400, "Missing url parameter")) };
    if format != "json" && format != "xml" {
        return Ok(Reply::error(501, "Unsupported format"));
    }
    let Some(post) = post_of(url) else { return Ok(Reply::error(404, "Not a valid RMHark URL")) };
    match embed(&env, &ctx, &post, &query, format == "xml").await {
        Ok(reply) => Ok(reply),
        Err(why) => {
            eprintln!("[cards] oEmbed: {why:?}");
            Ok(Reply::error(500, "Internal Server Error"))
        }
    }
}

async fn embed(env: &Env, ctx: &Ctx, post: &str, query: &Query, xml: bool) -> Result<Reply, Fail> {
    // Only free, public, live posts.
    let sql = format!(
        r#"select p.id, p.content, p."contentWarning", {} from rmheet p
        join "user" u on u.id = p."userId" left join user_profile up on up."userId" = u.id
        left join community c on c.id = p."communityId"
        where p.id = $1 and p."deletedAt" is null and p.audience::text = 'PUBLIC'
        and not coalesce(c."isPrivate", false) and coalesce(p."unlockPrice", 0) <= 0"#,
        people::COLUMNS
    );
    let Some(row) = ctx.db.one("oembed.post", &sql, &[&post.to_owned()]).await? else {
        return Ok(Reply::error(404, "Post not embeddable"));
    };
    let author = Person::read(&ctx.app, &row, 3)?;
    let id: String = row.get(0);
    let asked = |name: &str| query.first(name).filter(|text| !text.is_empty()).and_then(js::parse_int);
    let width = asked("maxwidth").map_or(550.0, |n| n.clamp(220.0, 550.0));
    let height = asked("maxheight").map_or(480.0, |n| n.min(480.0));
    let text = preview_text(row.get::<_, Option<String>>(1).as_deref(), row.get::<_, Option<String>>(2).as_deref());
    let title = js::head(if text.is_empty() { "Post on RMH Studios" } else { text.as_str() }, 120).to_owned();
    let html = format!(
        "<iframe src=\"{SITE}/embed/post/{id}\" width=\"{width}\" height=\"{height}\" style=\"border:none;max-width:100%;\" frameborder=\"0\" scrolling=\"no\" title=\"{}\" allowfullscreen></iframe>",
        xml_escape(&title)
    );
    let payload = Payload {
        version: "1.0",
        kind: "rich",
        provider_name: "RMH Studios",
        provider_url: SITE,
        title,
        author_url: format!("{SITE}/u/{}", author.handle.as_deref().unwrap_or(&author.id)),
        author_name: author.name.unwrap_or_else(|| "Someone".to_owned()),
        html,
        width,
        height,
        thumbnail_url: format!("{SITE}/api/og/post/{}?v={}", js::encode_component(&id), env.data.version("post")),
        thumbnail_width: 1200,
        thumbnail_height: 630,
        cache_age: 3600,
    };
    let reply = if xml {
        let p = &payload;
        let fields = [
            ("version", p.version.to_owned()),
            ("type", p.kind.to_owned()),
            ("provider_name", p.provider_name.to_owned()),
            ("provider_url", p.provider_url.to_owned()),
            ("title", p.title.clone()),
            ("author_name", p.author_name.clone()),
            ("author_url", p.author_url.clone()),
            ("html", p.html.clone()),
            ("width", p.width.to_string()),
            ("height", p.height.to_string()),
            ("thumbnail_url", p.thumbnail_url.clone()),
            ("thumbnail_width", p.thumbnail_width.to_string()),
            ("thumbnail_height", p.thumbnail_height.to_string()),
            ("cache_age", p.cache_age.to_string()),
        ];
        let lines: Vec<String> =
            fields.iter().map(|(name, value)| format!("  <{name}>{}</{name}>", xml_escape(value))).collect();
        let body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<oembed>\n{}\n</oembed>\n", lines.join("\n"));
        Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: body.into() }
            .header(header::CONTENT_TYPE, "text/xml; charset=utf-8")
    } else {
        Reply::json(&payload)?
    };
    Ok(reply.header(header::CACHE_CONTROL, "public, max-age=3600, stale-while-revalidate=86400"))
}
