//! The developer API's reads of a key owner's feeds and lists, saved homes and searches, job applications and the
//! watch parties they can see (`lib/api/v1/{feeds,homes,ladder,rmhtube}.server.ts`).

use std::collections::HashSet;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, scope, v1};
use crate::developer_input::{b64, filled, last, no_option, one_of, text, unb64, whole};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/me/feeds", scope("read:feeds"), feeds),
        v1(Method::GET, "/api/v1/me/feeds/$id", scope("read:feeds"), feed),
        v1(Method::GET, "/api/v1/me/homes/saved", scope("read:homes"), saved_homes),
        v1(Method::GET, "/api/v1/me/homes/searches", scope("read:homes"), searches),
        v1(Method::GET, "/api/v1/me/ladder/applications", scope("read:ladder"), applications),
        v1(Method::GET, "/api/v1/me/ladder/applications/$id", scope("read:ladder"), application),
        v1(Method::GET, "/api/v1/rmhtube/parties", scope("read:rmhtube"), parties),
        v1(Method::GET, "/api/v1/rmhtube/parties/$id", scope("read:rmhtube"), party),
    ]
}

#[derive(Serialize)]
struct Data<T> {
    data: T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Paged<T> {
    data: Vec<T>,
    next_cursor: Option<String>,
}

fn invalid(dev: &Dev, message: &str) -> Reply {
    dev.error_as("invalid_request", message, 400)
}

/// `NO_STORE`, of every answer a homes or ladder route gives itself.
fn kept_by_nobody(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

/// The rows of one page and whether there is another.
fn page(mut rows: Vec<Row>, limit: i64) -> (Vec<Row>, bool) {
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    (rows, more)
}

// ─── Feeds and lists ─────────────────────────────────────────────────────

const FEED_KINDS: [&str; 4] = ["feed", "list", "search", "alert"];
/// `MAX_MEMBERS`.
const MOST_MEMBERS: i64 = 500;

const FEED: &str = r#"select id, kind, name, description, visibility::text, pinned, coalesce(tags, '{}'),
    coalesce(keywords, '{}'), query, coalesce(types, '{}'), notify, "subscriberCount", "createdAt", "updatedAt"
    from custom_feed"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Feed {
    id: String,
    kind: String,
    name: String,
    description: Option<String>,
    visibility: String,
    pinned: bool,
    tags: Vec<String>,
    keywords: Vec<String>,
    query: Option<String>,
    types: Vec<String>,
    notify: bool,
    subscribers: i32,
    created_at: At,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    members: Option<Vec<String>>,
}

fn feed_of(row: &Row) -> Result<Feed, Fail> {
    Ok(Feed {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        name: row.try_get(2)?,
        description: row.try_get(3)?,
        visibility: row.try_get(4)?,
        pinned: row.try_get(5)?,
        tags: row.try_get(6)?,
        keywords: row.try_get(7)?,
        query: row.try_get(8)?,
        types: row.try_get(9)?,
        notify: row.try_get(10)?,
        subscribers: row.try_get(11)?,
        created_at: row.try_get(12)?,
        updated_at: row.try_get(13)?,
        members: None,
    })
}

async fn feeds(dev: Dev) -> Result<Reply, Fail> {
    let q = (|| {
        let limit = whole(filled(&dev, "limit"), 1, 50)?.unwrap_or(20);
        let cursor = text(filled(&dev, "cursor"), 0, 120)?;
        let kind = one_of(filled(&dev, "kind"), &FEED_KINDS)?;
        Ok::<_, String>((limit, cursor, kind))
    })();
    let (limit, cursor, kind) = match q {
        Ok(q) => q,
        Err(why) => return Ok(invalid(&dev, &why)),
    };
    // `decodeFeedsCursor`: `<time>|<id>` and nothing after.
    let after = match cursor {
        None => None,
        Some(raw) => {
            let mut parts = raw.split('|');
            let read = match (parts.next(), parts.next(), parts.next()) {
                (Some(iso), Some(id), None) if !id.is_empty() => At::parse(iso).map(|at| (at, id)),
                _ => None,
            };
            match read {
                Some(after) => Some(after),
                None => return Ok(invalid(&dev, "Invalid cursor.")),
            }
        }
    };
    let mut sql = Sql::new(FEED);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "ownerId" = {me}"#));
    if let Some(kind) = kind {
        let kind = sql.arg(kind);
        sql.push(&format!(" and kind = {kind}"));
    }
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(at), sql.arg(id.to_owned()));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {most}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.feeds.mine").await?, limit);
    let data = rows.iter().map(feed_of).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = data.last().filter(|_| more).map(|last| format!("{}|{}", last.created_at, last.id));
    dev.json(&Paged { data, next_cursor })
}

async fn feed(dev: Dev) -> Result<Reply, Fail> {
    let id = dev.param("id").to_owned();
    if let Err(why) = text(Some(&id), 1, 64) {
        return Ok(invalid(&dev, &why));
    }
    let sql = format!(r#"{FEED} where id = $1 and "ownerId" = $2"#);
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    let Some(row) = dev.db.all("v1.feeds.one", &sql, &args).await?.pop() else {
        return Ok(dev.error_as("not_found", "Feed not found.", 404));
    };
    let mut found = feed_of(&row)?;
    let mut members = Vec::new();
    if found.kind == "list" || found.kind == "feed" {
        let sql = r#"select u.handle from custom_feed_member m join "user" u on u.id = m."userId"
            where m."feedId" = $1 order by m."addedAt" desc, m."userId" limit $2"#;
        let args: [&dyn Arg; 2] = [&id, &MOST_MEMBERS];
        for row in dev.db.all("v1.feeds.members", sql, &args).await? {
            members.extend(row.try_get::<_, Option<String>>(0)?.filter(|handle| !handle.is_empty()));
        }
    }
    found.members = Some(members);
    dev.json(&found)
}

// ─── Saved homes and searches ────────────────────────────────────────────

/// `?limit&cursor` as the homes and ladder schemas read them.
fn keyset(dev: &Dev) -> Result<(i64, Option<&str>), String> {
    let limit = whole(last(dev, "limit"), 1, 50)?.unwrap_or(25);
    Ok((limit, text(last(dev, "cursor"), 1, 300)?))
}

/// `decodeSavedCursor` and `decodeApplicationCursor`: `<milliseconds>|<id>` in base64url. A number that is no date
/// is a database error in Node, and here.
fn position(raw: &str) -> Option<(f64, String)> {
    let text = unb64(raw)?;
    let (ms, id) = text.split_once('|')?;
    let number = js::number(ms);
    (!id.is_empty() && js::len(id) <= 64 && !ms.is_empty() && number.is_finite()).then(|| (number, id.to_owned()))
}

fn instant(ms: f64) -> Result<At, Fail> {
    if ms.abs() > 8.64e15 {
        return Err(Fail::broke("Invalid Date"));
    }
    Ok(At(ms.trunc() as i64))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PriceChange {
    old_cents: i32,
    new_cents: i32,
    changed_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    title: Option<String>,
    listing_type: Option<String>,
    property_type: Option<String>,
    price_cents: Option<i32>,
    beds: Option<i32>,
    baths: Option<f64>,
    sqft: Option<i32>,
    city: Option<String>,
    state: Option<String>,
    status: Option<String>,
    url: String,
    available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SavedHome {
    listing_id: String,
    saved_at: At,
    note: Option<String>,
    price_alerts: bool,
    listing: Listing,
    price_changes: Vec<PriceChange>,
}

async fn saved_homes(dev: Dev) -> Result<Reply, Fail> {
    let (limit, cursor) = match keyset(&dev) {
        Ok(q) => q,
        Err(why) => return Ok(kept_by_nobody(invalid(&dev, &why))),
    };
    let after = match cursor.map(position) {
        None => None,
        Some(Some((ms, id))) => Some((instant(ms)?, id)),
        Some(None) => return Ok(kept_by_nobody(invalid(&dev, "Invalid cursor."))),
    };
    let mut sql = Sql::new(
        r#"select f.id, f."listingId", f."createdAt", f."priceAlerts", f.note, l.title, l."listingType"::text,
        l."propertyType"::text, l."priceCents", l.beds, l.baths, l.sqft, l.city, l.state, l.status::text,
        l."authorId", l."moderatedAt" from home_favorite f join home_listing l on l.id = f."listingId""#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where f."userId" = {me}"#));
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (f."createdAt" < {at} or (f."createdAt" = {at} and f.id < {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by f."createdAt" desc, f.id desc limit {most}"#));
    let (rows, blocked) =
        tokio::try_join!(sql.all(&dev.db, "v1.homes.saved"), visible::blocked(&dev, Some(&dev.user_id)))?;
    let blocked: HashSet<String> = blocked.into_iter().collect();
    let (rows, more) = page(rows, limit);
    let mut data = Vec::with_capacity(rows.len());
    let mut lowest = None;
    for row in &rows {
        let listing_id: String = row.try_get(1)?;
        let saved_at: At = row.try_get(2)?;
        let author: Option<String> = row.try_get(15)?;
        let moderated: Option<At> = row.try_get(16)?;
        let available = moderated.is_none() && !author.is_some_and(|author| blocked.contains(&author));
        let url = format!("https://rmhstudios.com/homes/listing/{listing_id}");
        let mut price_changes = Vec::new();
        let listing = if available {
            let sql = r#"select "oldCents", "newCents", "changedAt" from home_listing_price_change
                where "listingId" = $1 order by "changedAt" desc, id desc limit 10"#;
            let args: [&dyn Arg; 1] = [&listing_id];
            for change in dev.db.all("v1.homes.priceChanges", sql, &args).await? {
                price_changes.push(PriceChange {
                    old_cents: change.try_get(0)?,
                    new_cents: change.try_get(1)?,
                    changed_at: change.try_get(2)?,
                });
            }
            Listing {
                title: row.try_get(5)?,
                listing_type: row.try_get(6)?,
                property_type: row.try_get(7)?,
                price_cents: row.try_get(8)?,
                beds: row.try_get(9)?,
                baths: row.try_get(10)?,
                sqft: row.try_get(11)?,
                city: row.try_get(12)?,
                state: row.try_get(13)?,
                status: row.try_get(14)?,
                url,
                available: true,
            }
        } else {
            Listing {
                title: None,
                listing_type: None,
                property_type: None,
                price_cents: None,
                beds: None,
                baths: None,
                sqft: None,
                city: None,
                state: None,
                status: None,
                url,
                available: false,
            }
        };
        lowest = Some((saved_at, row.try_get::<_, String>(0)?));
        data.push(SavedHome {
            listing_id,
            saved_at,
            note: row.try_get(4)?,
            price_alerts: row.try_get(3)?,
            listing,
            price_changes,
        });
    }
    let next_cursor = lowest.filter(|_| more).map(|(at, id)| b64(&format!("{}|{id}", at.0)));
    Ok(kept_by_nobody(dev.json(&Paged { data, next_cursor })?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    label: String,
    listing_type: Option<String>,
    property_types: Vec<String>,
    location_label: Option<String>,
    radius_km: Option<i32>,
    min_price_cents: Option<i32>,
    max_price_cents: Option<i32>,
    min_beds: Option<i32>,
    min_baths: Option<f64>,
    pets_required: bool,
    active: bool,
    created_at: At,
}

async fn searches(dev: Dev) -> Result<Reply, Fail> {
    let sql = r#"select id, label, "listingType"::text, coalesce("propertyTypes"::text[], '{}'), "locationLabel",
        "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired", active, "createdAt"
        from home_watch where "userId" = $1 order by "createdAt" desc, id desc limit 50"#;
    let args: [&dyn Arg; 1] = [&dev.user_id];
    let data = dev
        .db
        .all("v1.homes.searches", sql, &args)
        .await?
        .iter()
        .map(|row| {
            Ok(Search {
                id: row.try_get(0)?,
                label: row.try_get(1)?,
                listing_type: row.try_get(2)?,
                property_types: row.try_get(3)?,
                location_label: row.try_get(4)?,
                radius_km: row.try_get(5)?,
                min_price_cents: row.try_get(6)?,
                max_price_cents: row.try_get(7)?,
                min_beds: row.try_get(8)?,
                min_baths: row.try_get(9)?,
                pets_required: row.try_get(10)?,
                active: row.try_get(11)?,
                created_at: row.try_get(12)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(kept_by_nobody(dev.json(&Data { data })?))
}

// ─── Job applications ────────────────────────────────────────────────────

const STATUSES: [&str; 9] = [
    "not_applied",
    "planning",
    "applied",
    "networking",
    "interviewing",
    "final_round",
    "rejected",
    "offer",
    "withdrawn",
];

/// The key owner's applications whose job is the catalog's or their own, with only what a response may carry.
const APPLICATION: &str = r#"select a.id, a.status::text, a."appliedDate", a."followUpDate",
    coalesce(a."interviewDates", '{}'), a.notes, a."updatedAt", j.id, j.title, c.name, j."locationRaw",
    j."remoteStatus"::text, j."originalPostingUrl", j."applicationDeadline", j."ownerId"
    from ladder_application a join ladder_job j on j.id = a."jobId" join ladder_company c on c.id = j."companyId"
    where a."userId" = $1 and (j."ownerId" is null or j."ownerId" = $1)"#;

#[derive(Serialize)]
struct Job {
    id: String,
    title: String,
    company: String,
    location: Option<String>,
    remote: String,
    url: Option<String>,
    deadline: Option<String>,
    own: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    id: String,
    status: String,
    applied_date: Option<At>,
    follow_up_date: Option<At>,
    interview_dates: Vec<At>,
    notes: Option<String>,
    updated_at: At,
    job: Job,
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<Vec<Event>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    from_status: Option<String>,
    to_status: Option<String>,
    fields: Vec<String>,
    created_at: At,
}

fn application_of(row: &Row) -> Result<Application, Fail> {
    let deadline: Option<At> = row.try_get(13)?;
    let owner: Option<String> = row.try_get(14)?;
    Ok(Application {
        id: row.try_get(0)?,
        status: row.try_get(1)?,
        applied_date: row.try_get(2)?,
        follow_up_date: row.try_get(3)?,
        interview_dates: row.try_get(4)?,
        notes: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        job: Job {
            id: row.try_get(7)?,
            title: row.try_get(8)?,
            company: row.try_get(9)?,
            location: row.try_get(10)?,
            remote: row.try_get(11)?,
            url: row.try_get::<_, Option<String>>(12)?.filter(|url| !url.is_empty()),
            deadline: deadline.map(|at| at.to_string().chars().take(10).collect()),
            own: owner.is_some_and(|owner| !owner.is_empty()),
        },
        events: None,
    })
}

/// `?status=a,b`.
fn statuses(dev: &Dev) -> Result<Vec<String>, String> {
    let raw = text(last(dev, "status"), 0, 200)?.unwrap_or_default();
    let asked: Vec<&str> = raw.split(',').map(js::trim).filter(|status| !status.is_empty()).collect();
    if asked.iter().any(|status| !STATUSES.contains(status)) {
        return Err(no_option(&STATUSES));
    }
    if asked.len() > STATUSES.len() {
        return Err(format!("Too big: expected array to have <={} items", STATUSES.len()));
    }
    Ok(asked.into_iter().map(str::to_owned).collect())
}

async fn applications(dev: Dev) -> Result<Reply, Fail> {
    let q = keyset(&dev).and_then(|(limit, cursor)| Ok((limit, cursor, statuses(&dev)?)));
    let (limit, cursor, status) = match q {
        Ok(q) => q,
        Err(why) => return Ok(kept_by_nobody(invalid(&dev, &why))),
    };
    let after = match cursor.map(position) {
        None => None,
        Some(Some((ms, id))) => Some((instant(ms)?, id)),
        Some(None) => return Ok(kept_by_nobody(invalid(&dev, "Invalid cursor."))),
    };
    let mut sql = Sql::new(APPLICATION);
    sql.arg(dev.user_id.clone());
    if !status.is_empty() {
        let status = sql.arg(status);
        sql.push(&format!(" and a.status::text = any({status})"));
    }
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (a."updatedAt" < {at} or (a."updatedAt" = {at} and a.id < {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by a."updatedAt" desc, a.id desc limit {most}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.ladder.applications").await?, limit);
    let data = rows.iter().map(application_of).collect::<Result<Vec<_>, _>>()?;
    let next_cursor = data.last().filter(|_| more).map(|last| b64(&format!("{}|{}", last.updated_at.0, last.id)));
    Ok(kept_by_nobody(dev.json(&Paged { data, next_cursor })?))
}

async fn application(dev: Dev) -> Result<Reply, Fail> {
    let id = dev.param("id").to_owned();
    if let Err(why) = text(Some(&id), 1, 64) {
        return Ok(kept_by_nobody(invalid(&dev, &why)));
    }
    let sql = format!("{APPLICATION} and a.id = $2");
    let args: [&dyn Arg; 2] = [&dev.user_id, &id];
    let Some(row) = dev.db.all("v1.ladder.application", &sql, &args).await?.pop() else {
        return Ok(kept_by_nobody(dev.error_as("not_found", "Application not found.", 404)));
    };
    let mut found = application_of(&row)?;
    let sql = r#"select id, type, "fromStatus"::text, "toStatus"::text, data::text, "createdAt"
        from ladder_application_event where "applicationId" = $1 and "userId" = $2
        order by "createdAt" desc, id desc limit 50"#;
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    let mut events = Vec::new();
    for row in dev.db.all("v1.ladder.events", sql, &args).await? {
        let data = row.try_get::<_, Option<String>>(4)?.and_then(|text| Json::parse(text.as_bytes()));
        let fields = data.as_ref().and_then(|data| data.get("fields")).and_then(Json::as_array).unwrap_or_default();
        events.push(Event {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            from_status: row.try_get(2)?,
            to_status: row.try_get(3)?,
            fields: fields.iter().filter_map(Json::as_str).map(str::to_owned).collect(),
            created_at: row.try_get(5)?,
        });
    }
    found.events = Some(events);
    Ok(kept_by_nobody(dev.json(&Data { data: found })?))
}

// ─── Watch parties ───────────────────────────────────────────────────────

/// `$1` is the key owner. A room a moderator removed is no party, and one the owner may see is public, theirs or one
/// they answered.
const PARTY: &str = r#"select r.id, r.name, r.description, r."scheduledFor", r."isPublic", r."maxMembers",
    r."hostId", coalesce(up."displayName", u.name),
    (select count(*) from rmhtube_room_rsvp a where a."roomId" = r.id),
    exists(select 1 from rmhtube_room_rsvp a where a."roomId" = r.id and a."userId" = $1),
    r."closedAt" is not null
    from rmhtube_room r join "user" u on u.id = r."hostId" left join user_profile up on up."userId" = u.id
    where r."moderatedAt" is null and r."scheduledFor" is not null"#;

#[derive(Serialize)]
struct Host {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Party {
    id: String,
    name: String,
    description: String,
    starts_at: At,
    is_public: bool,
    max_members: i32,
    host: Host,
    going_count: i64,
    going: bool,
    is_host: bool,
    closed: bool,
}

fn party_of(row: &Row, me: &str) -> Result<Party, Fail> {
    let name: Option<String> = row.try_get(1)?;
    let host: String = row.try_get(6)?;
    Ok(Party {
        id: row.try_get(0)?,
        name: name.as_deref().map(js::trim).filter(|name| !name.is_empty()).unwrap_or("Watch party").to_owned(),
        description: row.try_get::<_, Option<String>>(2)?.unwrap_or_default(),
        starts_at: row.try_get(3)?,
        is_public: row.try_get(4)?,
        max_members: row.try_get(5)?,
        is_host: host == me,
        host: Host { id: host, name: row.try_get::<_, Option<String>>(7)?.unwrap_or_default() },
        going_count: row.try_get(8)?,
        going: row.try_get(9)?,
        closed: row.try_get(10)?,
    })
}

/// `filterBlocked`, asked of the table each time.
async fn unblocked(dev: &Dev, parties: Vec<Party>) -> Result<Vec<Party>, Fail> {
    let hosts: Vec<String> = parties.iter().map(|party| party.host.id.clone()).collect();
    let sql = r#"select "blockerId", "blockedId" from user_block
        where ("blockerId" = $1 and "blockedId" = any($2)) or ("blockerId" = any($2) and "blockedId" = $1)"#;
    let args: [&dyn Arg; 2] = [&dev.user_id, &hosts];
    let mut hidden = HashSet::new();
    for row in dev.db.all("v1.parties.blocks", sql, &args).await? {
        let (blocker, blocked): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        hidden.insert(if blocker == dev.user_id { blocked } else { blocker });
    }
    Ok(parties.into_iter().filter(|party| !hidden.contains(&party.host.id)).collect())
}

/// `listUpcoming`: the owner's own first, then the public ones of the next seven days, thirty of each at most.
async fn parties(dev: Dev) -> Result<Reply, Fail> {
    // `EXPIRE_AFTER_MS` and `UPCOMING_WINDOW_MS`.
    let now = At::now();
    let (since, until) = (now.plus(-DAY / 8), now.plus(7 * DAY));
    let mine = format!(
        r#"{PARTY} and r."closedAt" is null and r."scheduledFor" >= $2 and (r."hostId" = $1 or exists(
            select 1 from rmhtube_room_rsvp a where a."roomId" = r.id and a."userId" = $1))
        order by r."scheduledFor", r.id limit 30"#
    );
    let public = format!(
        r#"{PARTY} and r."closedAt" is null and r."isPublic" and r."scheduledFor" >= $2 and r."scheduledFor" <= $3
        order by r."scheduledFor", r.id limit 30"#
    );
    let mine_args: [&dyn Arg; 2] = [&dev.user_id, &since];
    let public_args: [&dyn Arg; 3] = [&dev.user_id, &since, &until];
    let (mine, public) = tokio::try_join!(
        dev.db.all("v1.parties.mine", &mine, &mine_args),
        dev.db.all("v1.parties.public", &public, &public_args),
    )?;
    let mut seen = HashSet::new();
    let mut data = Vec::new();
    for row in mine.iter().chain(&public) {
        let party = party_of(row, &dev.user_id)?;
        if seen.insert(party.id.clone()) {
            data.push(party);
        }
    }
    let data = unblocked(&dev, data).await?;
    dev.json(&Data { data })
}

async fn party(dev: Dev) -> Result<Reply, Fail> {
    // `roomIdFromParams`.
    let id = dev.param("id").to_uppercase();
    let is_code = id.len() == 6 && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let mut found = Vec::new();
    if is_code {
        let sql = format!("{PARTY} and r.id = $2");
        let args: [&dyn Arg; 2] = [&dev.user_id, &id];
        for row in dev.db.all("v1.parties.one", &sql, &args).await? {
            let party = party_of(&row, &dev.user_id)?;
            if party.is_public || party.going || party.is_host {
                found.push(party);
            }
        }
    }
    match unblocked(&dev, found).await?.pop() {
        Some(party) => dev.json(&party),
        None => Ok(dev.error_as("not_found", "Party not found.", 404)),
    }
}
