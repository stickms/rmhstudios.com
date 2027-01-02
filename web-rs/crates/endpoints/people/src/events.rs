//! Parts of an event: its updates (`lib/events/updates.server.ts`), its waitlist (`waitlist.server.ts`) and its
//! co-hosts (`cohosts.server.ts`). Who may see an event is `canViewEvent`, who may run it `canManageEvent`. Whatever
//! queues or counts the dates of a repeating event is Node's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::{App, valid};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/events/$id/updates", updates).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/events/$id/updates/$updateId", delete_update).limit(WRITE),
        endpoint(Method::GET, "/api/events/$id/waitlist", waitlist).limit(READ),
        endpoint(Method::DELETE, "/api/events/$id/waitlist", remove_waiting).limit(WRITE),
        endpoint(Method::GET, "/api/events/$id/cohosts", cohosts).limit(READ),
        endpoint(Method::DELETE, "/api/events/$id/cohosts", remove_cohost).limit(WRITE),
        endpoint(Method::POST, "/api/events/$id/cohosts", invite_cohost).limit(WRITE),
        endpoint(Method::POST, "/api/events/$id/cohosts/respond", respond_cohost).limit(WRITE),
    ]
}

/// `canViewEvent`, of an event that is there. A draft is nobody's.
async fn may_view(app: &App, event: &str, viewer: Option<&str>) -> Result<bool, Fail> {
    let sql = r#"select 1 from event e where e.id = $1 and e.visibility <> 'DRAFT'
        and (e.visibility <> 'PRIVATE' or (e."hostId" = $2
            or exists (select 1 from event_cohost h where h."eventId" = e.id and h."userId" = $2)
            or exists (select 1 from rsvp r where r."eventId" = e.id and r."userId" = $2)
            or exists (select 1 from availability_poll p where p.id = e."pollId" and (p."creatorId" = $2
                or exists (select 1 from availability_poll_invitee i where i."pollId" = p.id and i."userId" = $2)
                or exists (select 1 from availability_poll_response a where a."pollId" = p.id and a."userId" = $2)))))
        and (e."communityId" is null or exists (select 1 from community c where c.id = e."communityId"
            and (not c."isPrivate" or exists (select 1 from community_member m
                where m."communityId" = c.id and m."userId" = $2))))"#;
    Ok(app.db.one("event.mayView", sql, &[&event, &viewer]).await?.is_some())
}

/// Who `actor` is to an event (`roleOn`): its host, or a co-host who has accepted and still stands in its community, a
/// member there with no ban or timeout.
async fn role(
    app: &App,
    event: &str,
    host: Option<&str>,
    community: Option<&str>,
    actor: &str,
) -> Result<Option<&'static str>, Fail> {
    if host == Some(actor) {
        return Ok(Some("host"));
    }
    let sql = r#"select 1 from event_cohost h where h."eventId" = $1 and h."userId" = $2 and h.status = 'accepted'
        and ($3::text is null or (exists (select 1 from community_member m
                where m."communityId" = $3 and m."userId" = $2)
            and not exists (select 1 from community_ban b where b."communityId" = $3 and b."userId" = $2
                and b."liftedAt" is null and (b."endsAt" is null or b."endsAt" > $4))))"#;
    let found = app.db.one("eventCohost.standing", sql, &[&event, &actor, &community, &At::now()]).await?;
    Ok(found.map(|_| "cohost"))
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Update {
    id: String,
    occurrence_at: Option<At>,
    body: String,
    created_at: At,
    author: Option<Author>,
    can_delete: bool,
}

#[derive(Serialize)]
struct Updates {
    updates: Vec<Update>,
}

/// `UPDATE_DELETE_WINDOW_MS`.
const DELETABLE: i64 = 10 * 60_000;

async fn updates(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let event = ctx.param("id").to_owned();
    if !may_view(&ctx, &event, viewer.as_deref()).await? {
        // Node says "Not found" here, not the code's own sentence.
        let body = Missing { error: "Not found", code: "NOT_FOUND" };
        return Err(Reply::json(&body)?.status(http::StatusCode::NOT_FOUND).into());
    }
    let sql = r#"select id, "occurrenceAt", body, "createdAt", "authorId" from event_update
        where "eventId" = $1 and "deletedAt" is null order by "createdAt" desc, id limit 50"#;
    let rows = ctx.db.all("eventUpdate.of", sql, &[&event]).await?;
    let mut ids = Vec::new();
    for row in &rows {
        ids.extend(row.try_get::<_, Option<String>>(4)?);
    }
    ids.sort();
    ids.dedup();
    let authors: HashMap<_, _> = people::fresh(&ctx, &ids).await?;
    let now = At::now();
    let update = |row: &tokio_postgres::Row| {
        let author: Option<String> = row.try_get(4)?;
        let created: At = row.try_get(3)?;
        let own = viewer.is_some() && author == viewer;
        let person = author.as_ref().and_then(|id| authors.get(id));
        Ok(Update {
            id: row.try_get(0)?,
            occurrence_at: row.try_get(1)?,
            body: row.try_get(2)?,
            created_at: created,
            author: person.map(|p| Author { id: p.id.clone(), name: p.name.clone(), handle: p.handle.clone() }),
            can_delete: now.0 - created.0 < DELETABLE && (ctx.is_admin() || own),
        })
    };
    Reply::json(&Updates { updates: rows.iter().map(update).collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RefusedUpdate {
    error: &'static str,
    refusal: &'static str,
    code: &'static str,
    next_at: Option<At>,
}

fn refused(status: u16, code: &'static str) -> Fail {
    let body =
        RefusedUpdate { error: "That update could not be posted", refusal: "EVENT_UPDATE_FAILED", code, next_at: None };
    match Reply::json(&body) {
        Ok(reply) => reply.status(http::StatusCode::from_u16(status).unwrap_or(http::StatusCode::BAD_REQUEST)).into(),
        Err(fail) => fail,
    }
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn delete_update(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let (event, update) = (ctx.param("id").to_owned(), ctx.param("updateId").to_owned());
    let sql = r#"select "authorId", "createdAt" from event_update
        where id = $1 and "eventId" = $2 and "deletedAt" is null"#;
    let Some(row) = ctx.db.one("eventUpdate.byId", sql, &[&update, &event]).await? else {
        return Err(refused(404, "NOT_FOUND"));
    };
    if !ctx.is_admin() && row.try_get::<_, Option<String>>(0)?.as_deref() != Some(&me) {
        return Err(refused(403, "FORBIDDEN"));
    }
    if At::now().0 - row.try_get::<_, At>(1)?.0 >= DELETABLE {
        return Err(refused(409, "TOO_LATE"));
    }
    let sql = r#"update event_update set "deletedAt" = $2 where id = $1 and "deletedAt" is null"#;
    ctx.db.all("eventUpdate.delete", sql, &[&update, &At::now()]).await?;
    Reply::json(&Done { success: true })
}

/// `assertHostOrAdmin` for a waitlist: an event that does not repeat, run by the caller or looked at by an admin.
/// When it starts.
async fn run_by(ctx: &Ctx, event: &str, actor: &str) -> Result<At, Fail> {
    let sql = r#"select "hostId", "communityId", "startsAt", coalesce(recurrence, '') <> '' from event where id = $1"#;
    let Some(row) = ctx.db.one("event.forHost", sql, &[&event]).await? else { return Err(not_found()) };
    if row.try_get(3)? {
        return Err(not_found());
    }
    let (host, community): (Option<String>, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
    if !ctx.is_admin() && role(ctx, event, host.as_deref(), community.as_deref(), actor).await?.is_none() {
        return Err(not_found());
    }
    Ok(row.try_get(2)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    user_id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    waitlisted_at: At,
    position: usize,
}

#[derive(Serialize)]
struct Waitlist {
    closed: bool,
    waitlist: Vec<Waiting>,
}

async fn queue(ctx: &Ctx, event: &str, starts: At) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select r."waitlistedAt", {} from rsvp r join {} on u.id = r."userId"
            where r."eventId" = $1 and r."occurrenceAt" = 'epoch' and r.status = 'waitlist'
                and r."waitlistedAt" is not null
            order by r."waitlistedAt", r."userId" limit 200"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("rsvp.waitlist", &sql, &[&event]).await?;
    let waiting = |(i, row): (usize, &tokio_postgres::Row)| {
        let person = Person::read(ctx, row, 1)?;
        Ok(Waiting {
            user_id: person.id,
            name: person.name,
            handle: person.handle,
            image: person.image,
            waitlisted_at: row.try_get(0)?,
            position: i + 1,
        })
    };
    let waitlist = rows.iter().enumerate().map(waiting).collect::<Result<_, Fail>>()?;
    Reply::json(&Waitlist { closed: At::now() >= starts, waitlist })
}

async fn waitlist(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let starts = run_by(&ctx, &event, &me).await?;
    queue(&ctx, &event, starts).await
}

struct Whom(String);

impl Input for Whom {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Whom(given.query.text("userId", 1..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

async fn remove_waiting(ctx: Ctx, Whom(user): Whom) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let starts = run_by(&ctx, &event, &me).await?;
    let sql = r#"delete from rsvp where "eventId" = $1 and "userId" = $2 and "occurrenceAt" = 'epoch'
        and status = 'waitlist'"#;
    ctx.db.all("rsvp.leaveWaitlist", sql, &[&event, &user]).await?;
    queue(&ctx, &event, starts).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Cohost {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    status: &'static str,
    invited_at: At,
}

#[derive(Serialize)]
struct Cohosts {
    cohosts: Vec<Cohost>,
    max: u32,
}

fn unknown_event() -> Fail {
    Reply::code(404, "not-found", "Not found").into()
}

/// The host and the community of a member's event that is no draft (`readEvent`).
async fn member_event(ctx: &Ctx, event: &str) -> Result<(Option<String>, Option<String>), Fail> {
    let sql = r#"select "hostId", "communityId" from event
        where id = $1 and kind = 'event' and owner in ('COMMUNITY', 'USER') and visibility <> 'DRAFT'"#;
    let Some(row) = ctx.db.one("event.member", sql, &[&event]).await? else { return Err(unknown_event()) };
    Ok((row.try_get(0)?, row.try_get(1)?))
}

/// The host removes anybody, a co-host or an invited member themself. Nobody is told.
async fn remove_cohost(ctx: Ctx, Whom(user): Whom) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let (host, community) = member_event(&ctx, &event).await?;
    if host.as_deref() != Some(&me) && me != user {
        return Err(match role(&ctx, &event, host.as_deref(), community.as_deref(), &me).await? {
            Some("cohost") => Reply::code(403, "not-host", "Only the host can do that").into(),
            _ => unknown_event(),
        });
    }
    let tx = ctx.db.begin().await?;
    let lock = format!("event-cohost:{event}");
    tx.all("eventCohost.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&lock]).await?;
    let sql = r#"delete from event_cohost where "eventId" = $1 and "userId" = $2"#;
    tx.all("eventCohost.remove", sql, &[&event, &user]).await?;
    tx.commit().await?;
    Reply::json(&Done { success: true })
}

async fn cohosts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let (host, community) = member_event(&ctx, &event).await?;
    let Some(role) = role(&ctx, &event, host.as_deref(), community.as_deref(), &me).await? else {
        return Err(unknown_event());
    };
    let sql = format!(
        r#"select h.status, h."invitedAt", {} from event_cohost h join {} on u.id = h."userId"
            where h."eventId" = $1 and ($2 or h.status = 'accepted') order by h."invitedAt", h."userId" limit 5"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("eventCohost.of", &sql, &[&event, &(role == "host")]).await?;
    let cohost = |row: &tokio_postgres::Row| {
        let person = Person::read(&ctx, row, 2)?;
        Ok(Cohost {
            id: person.id,
            name: person.name,
            handle: person.handle,
            image: person.image,
            status: if row.try_get::<_, String>(0)? == "accepted" { "accepted" } else { "invited" },
            invited_at: row.try_get(1)?,
        })
    };
    Reply::json(&Cohosts { cohosts: rows.iter().map(cohost).collect::<Result<_, Fail>>()?, max: 5 })
}

/// `REFUSALS` of `lib/events/cohosts.ts`.
fn refuse_cohost(code: &'static str) -> Result<Reply, Fail> {
    let (status, text) = match code {
        "not-host" => (403, "Only the host can do that"),
        "self" => (400, "You already host this event"),
        "full" => (409, "An event can have at most 5 co-hosts"),
        "blocked" => (403, "That member can't be invited"),
        "banned" => (403, "That member can't be invited right now"),
        "not-member" => (400, "That member has to join the community first"),
        "canceled" => (409, "This event was canceled"),
        "user-not-found" => (404, "Member not found"),
        "no-invite" => (404, "There is no invitation to answer"),
        "already-accepted" => (409, "You are already a co-host. Step down instead."),
        _ => (404, "Not found"),
    };
    Ok(Reply::code(status, code, text))
}

struct Facts {
    title: String,
    host: Option<String>,
    community: Option<String>,
    canceled: bool,
}

/// `readEvent`.
async fn facts(ctx: &Ctx, event: &str) -> Result<Option<Facts>, Fail> {
    let sql = r#"select title, "hostId", "communityId", "canceledAt" is not null from event
        where id = $1 and kind = 'event' and owner in ('COMMUNITY', 'USER') and visibility <> 'DRAFT'"#;
    let Some(row) = ctx.db.one("event.cohostFacts", sql, &[&event]).await? else { return Ok(None) };
    Ok(Some(Facts {
        title: row.try_get(0)?,
        host: row.try_get(1)?,
        community: row.try_get(2)?,
        canceled: row.try_get(3)?,
    }))
}

/// `ineligibility`.
async fn ineligible(tx: &Tx, event: &Facts, user: &str) -> Result<Option<&'static str>, Fail> {
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let Some(row) = tx.one("user.bannedUntil", sql, &[&user]).await? else { return Ok(Some("user-not-found")) };
    if row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()) {
        return Ok(Some("banned"));
    }
    if let Some(host) = &event.host {
        let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
            or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
        if tx.one("userBlock.between", sql, &[host, &user]).await?.is_some() {
            return Ok(Some("blocked"));
        }
    }
    if let Some(community) = &event.community {
        let sql = r#"select 1 from community_member where "communityId" = $1 and "userId" = $2"#;
        if tx.one("communityMember.there", sql, &[community, &user]).await?.is_none() {
            return Ok(Some("not-member"));
        }
    }
    Ok(None)
}

async fn lock_cohosts(tx: &Tx, event: &str) -> Result<(), Fail> {
    let lock = format!("event-cohost:{event}");
    tx.all("eventCohost.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&lock]).await?;
    Ok(())
}

/// The notice to `to` of what `by` did. It fails nothing.
async fn tell(ctx: &Ctx, key: &'static str, event: &str, title: &str, to: &str, by: &str) {
    let people = match people::fresh(ctx, &[by.to_owned()]).await {
        Ok(people) => people,
        Err(fail) => return eprintln!("[event-cohosts] notification failed: {fail:?}"),
    };
    let person = people.get(by);
    let name = person.and_then(|person| person.name.as_deref()).map(js::trim).filter(|name| !name.is_empty());
    let handle = person.and_then(|person| person.handle.as_deref()).filter(|handle| !handle.is_empty());
    let name = match (name, handle) {
        (Some(name), _) => name.to_owned(),
        (None, Some(handle)) => format!("@{handle}"),
        (None, None) => "A member".to_owned(),
    };
    let notice = Notice {
        actor: Some(by),
        entity: Some(("event_cohost", event)),
        preview: Preview::key(key, vec![("name", name.into()), ("title", title.to_owned().into())]),
        link: Some("/communities?tab=events"),
        ..Notice::new(to, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
}

struct Invitee(String);

impl Input for Invitee {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Invitee(valid::object(given.body)?.must("userId", valid::text(1..=64))?.to_owned()))
    }
}

async fn invite_cohost(ctx: Ctx, Invitee(user): Invitee) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let Some(found) = facts(&ctx, &event).await? else { return refuse_cohost("not-found") };
    if found.host.as_deref() != Some(&me) {
        // An invited member is somebody to the event too; a co-host who was sent away is not.
        let sql = r#"select status from event_cohost where "eventId" = $1 and "userId" = $2"#;
        let row = ctx.db.one("eventCohost.status", sql, &[&event, &me]).await?;
        let known = match row.map(|row| row.try_get::<_, String>(0)).transpose()?.as_deref() {
            Some("invited") => true,
            Some("accepted") => role(&ctx, &event, None, found.community.as_deref(), &me).await?.is_some(),
            _ => false,
        };
        return refuse_cohost(if known { "not-host" } else { "not-found" });
    }
    if found.canceled {
        return refuse_cohost("canceled");
    }
    if found.host.as_deref() == Some(&user) {
        return refuse_cohost("self");
    }
    let sql = format!(
        r#"select h.status, h."invitedAt", {} from event_cohost h join {} on u.id = h."userId"
            where h."eventId" = $1 and h."userId" = $2"#,
        people::COLUMNS,
        people::FROM
    );
    let tx = ctx.db.begin().await?;
    lock_cohosts(&tx, &event).await?;
    let existing = tx.one("eventCohost.one", &sql, &[&event, &user]).await?;
    let created = existing.is_none();
    let row = match existing {
        Some(row) => row,
        None => {
            if let Some(code) = ineligible(&tx, &found, &user).await? {
                return refuse_cohost(code);
            }
            let count = r#"select count(*) from event_cohost where "eventId" = $1"#;
            let row = tx.one("eventCohost.count", count, &[&event]).await?;
            if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 5 {
                return refuse_cohost("full");
            }
            let insert = r#"insert into event_cohost ("eventId", "userId", status) values ($1, $2, 'invited')"#;
            tx.all("eventCohost.create", insert, &[&event, &user]).await?;
            let row = tx.one("eventCohost.one", &sql, &[&event, &user]).await?;
            row.ok_or_else(|| Fail::broke("no co-host was written"))?
        }
    };
    let person = Person::read(&ctx, &row, 2)?;
    let cohost = Cohost {
        id: person.id,
        name: person.name,
        handle: person.handle,
        image: person.image,
        status: if row.try_get::<_, String>(0)? == "accepted" { "accepted" } else { "invited" },
        invited_at: row.try_get(1)?,
    };
    tx.commit().await?;
    if created {
        tell(&ctx, "event-cohost-invited", &event, &found.title, &user, &me).await;
    }

    #[derive(Serialize)]
    struct Invited {
        cohost: Cohost,
    }
    Reply::json(&Invited { cohost })
}

struct Answer(bool);

impl Input for Answer {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Answer(valid::object(given.body)?.must("accept", valid::boolean)?))
    }
}

async fn respond_cohost(ctx: Ctx, Answer(accept): Answer) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let event = ctx.param("id").to_owned();
    let Some(found) = facts(&ctx, &event).await? else { return refuse_cohost("not-found") };
    let tx = ctx.db.begin().await?;
    lock_cohosts(&tx, &event).await?;
    let sql = r#"select status from event_cohost where "eventId" = $1 and "userId" = $2"#;
    let Some(row) = tx.one("eventCohost.status", sql, &[&event, &me]).await? else {
        return refuse_cohost("no-invite");
    };
    let accepted = row.try_get::<_, String>(0)? == "accepted";
    if accepted && !accept {
        return refuse_cohost("already-accepted");
    }
    let mut told = false;
    if !accept {
        let sql = r#"delete from event_cohost where "eventId" = $1 and "userId" = $2 and status = 'invited'"#;
        tx.all("eventCohost.decline", sql, &[&event, &me]).await?;
    } else if !accepted {
        if found.canceled {
            return refuse_cohost("canceled");
        }
        if let Some(code) = ineligible(&tx, &found, &me).await? {
            return refuse_cohost(code);
        }
        let sql = r#"update event_cohost set status = 'accepted', "respondedAt" = $3
            where "eventId" = $1 and "userId" = $2 and status = 'invited' returning 1"#;
        told = tx.all("eventCohost.accept", sql, &[&event, &me, &At::now()]).await?.len() == 1;
    }
    tx.commit().await?;
    if let (true, Some(host)) = (told, &found.host) {
        tell(&ctx, "event-cohost-accepted", &event, &found.title, host, &me).await;
    }

    #[derive(Serialize)]
    struct Answered {
        success: bool,
        accept: bool,
    }
    Reply::json(&Answered { success: true, accept })
}

#[derive(serde::Serialize)]
struct Missing {
    error: &'static str,
    code: &'static str,
}
