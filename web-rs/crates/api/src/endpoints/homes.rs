//! RMHHomes (`lib/homes`): a listing, the saved homes, the price alerts and notes on them, the watches and the roommate
//! quiz.
//!
//! What asks another site is Node's: the search by place, the address finder, the pictures made by AI, and a listing that
//! is posted or edited (its address is looked up and its watchers are told). Of `GET /api/homes/listings` only the
//! member's own two lists are answered here; the search is left to Node (`Fail::Node`).

use std::ops::RangeInclusive;

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{self, No};

pub fn endpoints() -> Vec<Endpoint> {
    const WATCH: Limit = Limit::new("mutation:homes/watches", 30.0, 60_000).by_member();
    vec![
        endpoint(Method::GET, "/api/homes/listings", listings).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/homes/listings/$id", listing).for_whom(Who::Anybody),
        endpoint(Method::DELETE, "/api/homes/listings/$id", delete_listing),
        endpoint(Method::POST, "/api/homes/listings/$id/favorite", favorite)
            .limit(Limit::new("homes-favorite", 60.0, 60_000).saying("Too many requests.")),
        endpoint(Method::DELETE, "/api/homes/listings/$id/favorite", unfavorite),
        endpoint(Method::PUT, "/api/homes/listings/$id/favorite/alerts", set_alerts).limit(WRITE),
        endpoint(Method::PUT, "/api/homes/listings/$id/favorite/note", set_note).limit(WRITE),
        endpoint(Method::GET, "/api/homes/listings/$id/prices", prices).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/homes/listings/$id/roommate", roommate_match).limit(Limit::new(
            "homes-roommate-match",
            30.0,
            60_000,
        )),
        endpoint(Method::GET, "/api/homes/roommate", roommate).limit(READ),
        endpoint(Method::PUT, "/api/homes/roommate", save_roommate).limit(Limit::new(
            "homes-roommate-quiz",
            10.0,
            3_600_000,
        )),
        endpoint(Method::GET, "/api/homes/compare", compare).limit(READ),
        endpoint(Method::GET, "/api/homes/watches", watches),
        endpoint(Method::POST, "/api/homes/watches", create_watch)
            .limit(Limit::new("homes-watch", 20.0, 60_000).saying("Too many requests.")),
        endpoint(Method::PATCH, "/api/homes/watches", set_watch).limit(WATCH),
        endpoint(Method::DELETE, "/api/homes/watches", delete_watch).limit(WATCH),
    ]
}

/// `z.string().min(…).max(…)`: Zod counts characters, not the UTF-16 units that `valid::text` counts.
fn string(length: RangeInclusive<usize>) -> impl Fn(&Json) -> Result<&str, No> {
    move |value| value.as_str().filter(|text| length.contains(&text.chars().count())).ok_or(No)
}

/// `text.slice(0, most)` as the database gets it: half of a character of two units is written as U+FFFD.
fn sliced(text: &str, most: usize) -> String {
    let head = js::head(text, most);
    let half = head.len() < text.len() && js::len(head) < most;
    format!("{head}{}", if half { "\u{fffd}" } else { "" })
}

/// `Math.round`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/* ── A listing as it is shown (`toDTO`, `lib/homes/listings.server.ts`) ── */

/// What `read_row` reads, of `FROM` with the viewer as `$1` (empty for nobody).
const COLUMNS: &str = r#"l.id, l.status::text, l."listingType"::text, l."propertyType"::text, l.title, l.description,
    l."priceCents", l.beds, l.baths, l.sqft, l.address, l.city, l.state, l."postalCode", l.lat, l.lng,
    coalesce(l.amenities, '{}'), l."petsAllowed", l."availableFrom", coalesce(l.images, '{}'),
    coalesce(l."aiImages", '{}'), coalesce(l."imageAlts", '{}'), l."viewsCount", l."createdAt", l."updatedAt",
    l."authorId", l."moderatedAt" is not null, l."priceDroppedAt", u.id, u.name, u.handle, u.username, u.image,
    f.id, f."priceAlerts", f.note"#;
const FROM: &str = r#"home_listing l left join "user" u on u.id = l."authorId"
    left join home_favorite f on f."listingId" = l.id and f."userId" = $1"#;

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    status: String,
    listing_type: String,
    property_type: String,
    title: String,
    description: String,
    price: f64,
    beds: i32,
    baths: f64,
    sqft: Option<i32>,
    address: Option<String>,
    city: String,
    state: String,
    postal_code: Option<String>,
    lat: f64,
    lng: f64,
    amenities: Vec<Option<String>>,
    pets_allowed: bool,
    available_from: Option<At>,
    images: Vec<Option<String>>,
    ai_images: Vec<Option<String>>,
    image_alts: Vec<String>,
    views_count: i32,
    created_at: At,
    updated_at: At,
    author: Option<Author>,
    favorited: bool,
    is_owner: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    removed_by_moderator: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reduced_by_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    price_alerts: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<Option<String>>,
}

/// One row of `COLUMNS`, and what the list needs beside it.
struct Loaded {
    listing: Listing,
    moderated: bool,
    author_id: Option<String>,
    dropped_at: Option<At>,
}

/// `cleanAlt` (`lib/homes/photos.ts`), no longer than a description may be.
fn clean_alt(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut broke = false;
    for c in value.chars() {
        if matches!(c, '\t' | '\r' | '\n') {
            if !broke {
                out.push(' ');
            }
            broke = true;
            continue;
        }
        broke = false;
        if !c.is_control() {
            out.push(c);
        }
    }
    sliced(js::trim(&out), 1000)
}

fn read_row(row: &Row, viewer: Option<&str>) -> Result<Loaded, Fail> {
    let images: Vec<Option<String>> = row.try_get(19)?;
    let alts: Vec<Option<String>> = row.try_get(21)?;
    let cents: i32 = row.try_get(6)?;
    let author_id: Option<String> = row.try_get(25)?;
    let moderated: bool = row.try_get(26)?;
    let author = match row.try_get::<_, Option<String>>(28)? {
        Some(id) => Some(Author {
            id,
            name: row.try_get(29)?,
            handle: row.try_get::<_, Option<String>>(30)?.or(row.try_get(31)?),
            image: row.try_get(32)?,
        }),
        None => None,
    };
    let saved = row.try_get::<_, Option<String>>(33)?.is_some() && viewer.is_some();
    let is_owner = viewer.is_some() && viewer == author_id.as_deref();
    let listing = Listing {
        id: row.try_get(0)?,
        status: row.try_get(1)?,
        listing_type: row.try_get(2)?,
        property_type: row.try_get(3)?,
        title: row.try_get(4)?,
        description: row.try_get(5)?,
        price: f64::from(cents) / 100.0,
        beds: row.try_get(7)?,
        baths: row.try_get(8)?,
        sqft: row.try_get(9)?,
        address: row.try_get(10)?,
        city: row.try_get(11)?,
        state: row.try_get(12)?,
        postal_code: row.try_get(13)?,
        lat: row.try_get(14)?,
        lng: row.try_get(15)?,
        amenities: row.try_get(16)?,
        pets_allowed: row.try_get(17)?,
        available_from: row.try_get(18)?,
        image_alts: (0..images.len())
            .map(|i| clean_alt(alts.get(i).and_then(Option::as_deref).unwrap_or_default()))
            .collect(),
        images,
        ai_images: row.try_get(20)?,
        views_count: row.try_get(22)?,
        created_at: row.try_get(23)?,
        updated_at: row.try_get(24)?,
        author,
        favorited: saved,
        is_owner,
        removed_by_moderator: (moderated && is_owner).then_some(true),
        reduced_by_cents: None,
        price_alerts: match viewer {
            Some(_) => Some(row.try_get::<_, Option<bool>>(34)?.unwrap_or(true)),
            None => None,
        },
        note: if saved { Some(row.try_get(35)?) } else { None },
    };
    Ok(Loaded { listing, moderated, author_id, dropped_at: row.try_get(27)? })
}

/// `isPriceDrop`: below the old price by at least one percent.
fn is_drop(old: i64, new: i64) -> bool {
    old > 0 && new >= 0 && new < old && (old - new) * 100 >= old
}

/// The listings with "Reduced" on them (`reductionsFor`): one read for the page.
async fn shown(ctx: &Ctx, mut loaded: Vec<Loaded>) -> Result<Vec<Listing>, Fail> {
    let since = At::now().plus(-30 * DAY);
    let ids: Vec<String> = loaded
        .iter()
        .filter(|one| one.dropped_at.is_some_and(|at| at >= since))
        .map(|one| one.listing.id.clone())
        .collect();
    if !ids.is_empty() {
        let sql = r#"select "listingId", "oldCents", "newCents" from home_listing_price_change
            where "listingId" = any($1) and "changedAt" >= $2 order by "changedAt" desc"#;
        let rows = ctx.db.all("homeListingPriceChange.reductions", sql, &[&ids, &since]).await?;
        let mut seen: Vec<String> = Vec::new();
        for row in rows {
            let id: String = row.try_get(0)?;
            if seen.contains(&id) {
                continue;
            }
            let (old, new): (i32, i32) = (row.try_get(1)?, row.try_get(2)?);
            let by = is_drop(old.into(), new.into()).then(|| i64::from(old) - i64::from(new));
            if let Some(one) = loaded.iter_mut().find(|one| one.listing.id == id) {
                one.listing.reduced_by_cents = by;
            }
            seen.push(id);
        }
    }
    Ok(loaded.into_iter().map(|one| one.listing).collect())
}

/* ── Listings ──────────────────────────────────────────────────────────── */

async fn listings(ctx: Ctx, query: crate::endpoint::Query) -> Result<Reply, Fail> {
    let scope = query.first("scope").unwrap_or("browse");
    // The search counts in Node's own memory and may ask a geocoder.
    if scope != "mine" && scope != "favorites" {
        return Err(Fail::Node);
    }
    let Some(viewer) = ctx.member().map(|user| user.id.clone()) else {
        return Ok(Reply::error(401, "Unauthorized").header(header::CACHE_CONTROL, "private, no-store"));
    };
    let found = own_listings(&ctx, &viewer, scope == "mine").await;
    match found {
        Ok(listings) => {
            #[derive(Serialize)]
            struct Listings {
                listings: Vec<Listing>,
            }
            // Node's route says nothing of who may keep it, and so does this: no `Vary: Cookie`.
            Ok(Reply::json(&Listings { listings })?.header(header::CACHE_CONTROL, "private, no-store"))
        }
        Err(error) => {
            if let Fail::Broke(broke) = &error {
                crate::metrics::error("GET /api/homes/listings", &broke.why, None);
            }
            Ok(Reply::error(502, "Search is unavailable right now.").header(header::CACHE_CONTROL, "private, no-store"))
        }
    }
}

async fn own_listings(ctx: &Ctx, viewer: &str, mine: bool) -> Result<Vec<Listing>, Fail> {
    let sql = if mine {
        format!(
            r#"select {COLUMNS} from {FROM} where l."authorId" = $1 order by l."createdAt" desc, l.id asc limit 200"#
        )
    } else {
        // What a moderator removed drops out of everybody's saved list.
        format!(
            r#"select {COLUMNS} from {FROM} where f."userId" = $1 and l."moderatedAt" is null
            order by f."createdAt" desc, f.id asc limit 500"#
        )
    };
    let rows = ctx.db.all("homeListing.own", &sql, &[&viewer]).await?;
    shown(ctx, rows.iter().map(|row| read_row(row, Some(viewer))).collect::<Result<_, _>>()?).await
}

const NO_LISTING: &str = "Listing not found";

async fn listing(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = format!("select {COLUMNS} from {FROM} where l.id = $2");
    let asker = viewer.clone().unwrap_or_default();
    let Some(row) = ctx.db.one("homeListing.byId", &sql, &[&asker, &id]).await? else {
        return Ok(Reply::error(404, NO_LISTING));
    };
    let loaded = read_row(&row, viewer.as_deref())?;
    if loaded.moderated && viewer != loaded.author_id {
        return Ok(Reply::error(404, NO_LISTING));
    }
    // A view counts unless it is the owner's. One that cannot be written is let go.
    if viewer != loaded.author_id {
        let sql = r#"update home_listing set "viewsCount" = "viewsCount" + 1, "updatedAt" = $2 where id = $1"#;
        drop(ctx.db.all("homeListing.view", sql, &[&id, &At::now()]).await);
    }
    #[derive(Serialize)]
    struct One {
        listing: Option<Listing>,
    }
    Reply::json(&One { listing: shown(&ctx, vec![loaded]).await?.pop() })
}

async fn delete_listing(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"delete from home_listing where id = $1 and "authorId" = $2 returning id"#;
    if ctx.db.all("homeListing.delete", sql, &[&ctx.param("id"), &me]).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&Done { ok: true })
}

/* ── Saved homes ───────────────────────────────────────────────────────── */

async fn favorite(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let sql = r#"select 1 from home_listing where id = $1 and "moderatedAt" is null"#;
    if ctx.db.one("homeListing.savable", sql, &[&id]).await?.is_none() {
        return Ok(Reply::error(404, NO_LISTING));
    }
    let sql = r#"insert into home_favorite (id, "userId", "listingId") values ($1, $2, $3)
        on conflict ("userId", "listingId") do nothing"#;
    ctx.db.all("homeFavorite.upsert", sql, &[&crate::id::cuid(), &me, &id]).await?;
    Reply::json(&Done { ok: true })
}

async fn unfavorite(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"delete from home_favorite where "userId" = $1 and "listingId" = $2"#;
    ctx.db.all("homeFavorite.delete", sql, &[&me, &ctx.param("id")]).await?;
    Reply::json(&Done { ok: true })
}

/// `refusalBody('NOT_FOUND')`.
fn not_found() -> Reply {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

struct Alerts(bool);

impl Input for Alerts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Alerts(valid::object(given.body)?.must("enabled", valid::boolean)?))
    }
}

async fn set_alerts(ctx: Ctx, Alerts(enabled): Alerts) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"update home_favorite set "priceAlerts" = $3 where "userId" = $1 and "listingId" = $2 returning id"#;
    if ctx.db.all("homeFavorite.alerts", sql, &[&me, &ctx.param("id"), &enabled]).await?.is_empty() {
        return Ok(not_found());
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Set {
        ok: bool,
        price_alerts: bool,
    }
    Reply::json(&Set { ok: true, price_alerts: enabled })
}

/// `normalizeNote`: no control characters but line breaks, trimmed, and nothing for an empty one.
fn normal_note(raw: &str) -> Option<String> {
    let lines = raw.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = lines.chars().filter(|&c| c == '\n' || (c >= ' ' && c != '\u{7f}')).collect();
    Some(js::trim(&cleaned).to_owned()).filter(|note| !note.is_empty())
}

struct Note(Option<String>);

impl Input for Note {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let note = normal_note(valid::object(given.body)?.must("note", string(0..=4000))?);
        if note.as_ref().is_some_and(|note| note.chars().count() > 1000) {
            return Err(Invalid::Body);
        }
        Ok(Note(note))
    }
}

async fn set_note(ctx: Ctx, Note(note): Note) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"update home_favorite set note = $3 where "userId" = $1 and "listingId" = $2 returning id"#;
    if ctx.db.all("homeFavorite.note", sql, &[&me, &ctx.param("id"), &note]).await?.is_empty() {
        return Ok(not_found());
    }
    #[derive(Serialize)]
    struct Set {
        ok: bool,
        note: Option<String>,
    }
    Reply::json(&Set { ok: true, note })
}

/* ── Price changes (`lib/homes/prices.server.ts`) ──────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    id: String,
    old_price: f64,
    new_price: f64,
    percent: f64,
    source: &'static str,
    changed_at: At,
}

const CHANGE_COLUMNS: &str = r#"id, "oldCents", "newCents", source, "changedAt", "listingId""#;

fn change(row: &Row) -> Result<Change, Fail> {
    let (old, new): (i32, i32) = (row.try_get(1)?, row.try_get(2)?);
    let (old, new) = (f64::from(old), f64::from(new));
    let percent = if old > 0.0 { round((new - old) / old * 1000.0) / 10.0 } else { 0.0 };
    let source: String = row.try_get(3)?;
    Ok(Change {
        id: row.try_get(0)?,
        old_price: old / 100.0,
        new_price: new / 100.0,
        // Never -0.
        percent: if percent == 0.0 { 0.0 } else { percent },
        source: if source == "feed" { "feed" } else { "author" },
        changed_at: row.try_get(4)?,
    })
}

async fn prices(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let viewer = ctx.member().map(|user| user.id.as_str());
    let sql = r#"select status::text, "authorId" from home_listing where id = $1"#;
    let Some(row) = ctx.db.one("homeListing.status", sql, &[&id]).await? else { return Ok(not_found()) };
    let (status, author): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
    if status != "ACTIVE" && !(viewer.is_some() && viewer == author.as_deref()) {
        return Ok(not_found());
    }
    let sql = format!(
        r#"select {CHANGE_COLUMNS} from home_listing_price_change where "listingId" = $1
        order by "changedAt" desc, id asc limit 20"#
    );
    let rows = ctx.db.all("homeListingPriceChange.history", &sql, &[&id]).await?;
    #[derive(Serialize)]
    struct Changes {
        changes: Vec<Change>,
    }
    Reply::json(&Changes { changes: rows.iter().map(change).collect::<Result<_, _>>()? })
}

/* ── Side by side (`compareFavorites`) ─────────────────────────────────── */

/// `?ids=`, of the characters an id list has.
struct Ids(String);

impl Input for Ids {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = given.query.last("ids").filter(|ids| ids.chars().count() <= 1000).ok_or(Invalid::Query)?;
        let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ',' | '-') || js::is_space(c);
        if !ids.chars().all(known) {
            return Err(Invalid::Query);
        }
        Ok(Ids(ids.to_owned()))
    }
}

/// An object as JavaScript keeps one: keys that are list places first.
fn keyed(mut fields: Vec<(String, Json)>) -> Json {
    let place = |key: &str| key.parse::<u32>().ok().filter(|n| *n < u32::MAX && n.to_string() == key);
    fields.sort_by_key(|(key, _)| place(key).map_or(u64::MAX, u64::from));
    Json::Object(fields)
}

#[derive(Serialize)]
struct Comparison {
    listings: Vec<Listing>,
    notes: Json,
    changes: Json,
    missing: usize,
}

async fn compare(ctx: Ctx, Ids(raw): Ids) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let mut wanted: Vec<String> = Vec::new();
    let mut invalid = 0;
    for id in raw.split(',').map(js::trim).filter(|id| !id.is_empty()) {
        let shaped = id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if !shaped {
            invalid += 1;
        } else if !wanted.iter().any(|known| known == id) {
            wanted.push(id.to_owned());
        }
    }
    if wanted.len() > 4 {
        #[derive(Serialize)]
        struct TooMany {
            error: &'static str,
            code: &'static str,
            max: u32,
        }
        let body = TooMany { error: "Compare at most 4 homes at a time", code: "HOME_COMPARE_TOO_MANY", max: 4 };
        return Ok(Reply::json(&body)?.status(http::StatusCode::BAD_REQUEST));
    }
    let mut loaded: Vec<Loaded> = Vec::new();
    if !wanted.is_empty() {
        let sql = format!(
            r#"select {COLUMNS} from {FROM} where f."userId" = $1 and l.id = any($2) and l."moderatedAt" is null"#
        );
        for row in ctx.db.all("homeFavorite.compare", &sql, &[&me, &wanted]).await? {
            loaded.push(read_row(&row, Some(&me))?);
        }
    }
    // In the order asked.
    loaded.sort_by_key(|one| wanted.iter().position(|id| *id == one.listing.id));
    let found: Vec<String> = loaded.iter().map(|one| one.listing.id.clone()).collect();
    let notes = loaded
        .iter()
        .map(|one| {
            let note = one.listing.note.clone().flatten().map_or(Json::Null, Json::String);
            (one.listing.id.clone(), note)
        })
        .collect();
    let listings = shown(&ctx, loaded).await?;
    let mut changes: Vec<(String, Json)> = found.iter().map(|id| (id.clone(), Json::Null)).collect();
    if !found.is_empty() {
        let sql = format!(
            r#"select {CHANGE_COLUMNS} from home_listing_price_change where "listingId" = any($1)
            order by "changedAt" desc"#
        );
        for row in ctx.db.all("homeListingPriceChange.last", &sql, &[&found]).await? {
            let listing: String = row.try_get(5)?;
            if let Some((_, last)) = changes.iter_mut().find(|(id, last)| *id == listing && last.is_null()) {
                *last =
                    Json::parse(&js::stringify(&change(&row)?)?).ok_or_else(|| Fail::broke("a change is no JSON"))?;
            }
        }
    }
    let missing = wanted.len() - found.len() + invalid;
    Reply::json(&Comparison { listings, notes: keyed(notes), changes: keyed(changes), missing })
}

/* ── The roommate quiz (`lib/homes/roommate.server.ts`) ────────────────── */

#[derive(Serialize)]
struct Profile {
    sleep: i32,
    guests: i32,
    cleanliness: i32,
    noise: i32,
    pets: String,
}

async fn profile_of(ctx: &Ctx, member: &str) -> Result<Option<Profile>, Fail> {
    let sql = r#"select sleep, guests, cleanliness, noise, pets from home_roommate_profile where "userId" = $1"#;
    let Some(row) = ctx.db.one("homeRoommateProfile.byUser", sql, &[&member]).await? else { return Ok(None) };
    Ok(Some(Profile {
        sleep: row.try_get(0)?,
        guests: row.try_get(1)?,
        cleanliness: row.try_get(2)?,
        noise: row.try_get(3)?,
        pets: row.try_get(4)?,
    }))
}

async fn roommate(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    #[derive(Serialize)]
    struct Mine {
        profile: Option<Profile>,
    }
    let mine = Mine { profile: profile_of(&ctx, &me).await? };
    Ok(Reply::json(&mine)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `roommateProfileSchema`.
struct Answers {
    scales: [i32; 4],
    pets: &'static str,
}

impl Input for Answers {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let mut scales = [0; 4];
        for (scale, name) in scales.iter_mut().zip(["sleep", "guests", "cleanliness", "noise"]) {
            *scale = fields.must(name, valid::integer(1..=5))? as i32;
        }
        Ok(Answers { scales, pets: fields.must("pets", valid::one_of(&["has", "fine", "no"]))? })
    }
}

async fn save_roommate(ctx: Ctx, Answers { scales, pets }: Answers) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let [sleep, guests, cleanliness, noise] = scales;
    let sql = r#"insert into home_roommate_profile ("userId", sleep, guests, cleanliness, noise, pets, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7)
        on conflict ("userId") do update set sleep = excluded.sleep, guests = excluded.guests,
            cleanliness = excluded.cleanliness, noise = excluded.noise, pets = excluded.pets,
            "updatedAt" = excluded."updatedAt""#;
    ctx.db
        .all("homeRoommateProfile.upsert", sql, &[&me, &sleep, &guests, &cleanliness, &noise, &pets, &At::now()])
        .await?;
    #[derive(Serialize)]
    struct Saved {
        success: bool,
    }
    Reply::json(&Saved { success: true })
}

/// `compatibility` (`lib/homes/roommate.ts`).
fn compatibility(a: &Profile, b: &Profile) -> f64 {
    let scales = [
        (0.2, a.sleep, b.sleep),
        (0.2, a.guests, b.guests),
        (0.25, a.cleanliness, b.cleanliness),
        (0.2, a.noise, b.noise),
    ];
    let mut score = 0.0;
    for (weight, a, b) in scales {
        score += weight * (1.0 - f64::from((a - b).abs()) / 4.0);
    }
    let clash = (a.pets == "has" && b.pets == "no") || (a.pets == "no" && b.pets == "has");
    score += 0.15 * if clash { 0.0 } else { 1.0 };
    round(score * 100.0)
}

#[derive(Serialize)]
struct Match {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<f64>,
}

async fn roommate_match(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select "authorId", "listingType" = 'RENT' and "propertyType" = 'ROOM' and status = 'ACTIVE'
        from home_listing where id = $1"#;
    let row = ctx.db.one("homeListing.roommate", sql, &[&ctx.param("id")]).await?;
    let poster = match &row {
        Some(row) if row.try_get::<_, bool>(1)? => row.try_get::<_, Option<String>>(0)?.filter(|id| *id != me),
        _ => None,
    };
    let said = match poster {
        None => Match { status: "not-applicable", percent: None },
        Some(poster) => match tokio::try_join!(profile_of(&ctx, &me), profile_of(&ctx, &poster))? {
            (None, _) => Match { status: "no-quiz", percent: None },
            (_, None) => Match { status: "poster-no-quiz", percent: None },
            (Some(mine), Some(theirs)) => Match { status: "match", percent: Some(compatibility(&mine, &theirs)) },
        },
    };
    Ok(Reply::json(&said)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/* ── Watches (`lib/homes/watches.server.ts`) ───────────────────────────── */

const MOST_WATCHES: i64 = 50;
const PROPERTY_TYPES: [&str; 6] = ["APARTMENT", "HOUSE", "CONDO", "TOWNHOUSE", "ROOM", "OTHER"];

const WATCH_COLUMNS: &str = r#"id, label, "listingType"::text, coalesce("propertyTypes"::text[], '{}'),
    "locationLabel", lat, lng, "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired",
    active, "createdAt""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Watch {
    id: String,
    label: String,
    listing_type: Option<String>,
    property_types: Vec<Option<String>>,
    location_label: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    radius_km: Option<i32>,
    min_price: Option<f64>,
    max_price: Option<f64>,
    min_beds: Option<i32>,
    min_baths: Option<f64>,
    pets_required: bool,
    active: bool,
    created_at: At,
}

fn watch(row: &Row) -> Result<Watch, Fail> {
    let dollars = |cents: Option<i32>| cents.map(|cents| f64::from(cents) / 100.0);
    Ok(Watch {
        id: row.try_get(0)?,
        label: row.try_get(1)?,
        listing_type: row.try_get(2)?,
        property_types: row.try_get(3)?,
        location_label: row.try_get(4)?,
        lat: row.try_get(5)?,
        lng: row.try_get(6)?,
        radius_km: row.try_get(7)?,
        min_price: dollars(row.try_get(8)?),
        max_price: dollars(row.try_get(9)?),
        min_beds: row.try_get(10)?,
        min_baths: row.try_get(11)?,
        pets_required: row.try_get(12)?,
        active: row.try_get(13)?,
        created_at: row.try_get(14)?,
    })
}

async fn watches(ctx: Ctx, _: ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = format!(
        r#"select {WATCH_COLUMNS} from home_watch where "userId" = $1 order by "createdAt" desc, id asc limit 50"#
    );
    let rows = ctx.db.all("homeWatch.mine", &sql, &[&me]).await?;
    #[derive(Serialize)]
    struct Mine {
        watches: Vec<Watch>,
    }
    Reply::json(&Mine { watches: rows.iter().map(watch).collect::<Result<_, _>>()? })
}

/// `createWatchBody`, as `createWatch` then writes it.
struct NewWatch {
    label: String,
    listing_type: Option<&'static str>,
    property_types: Vec<String>,
    location: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    radius: Option<i32>,
    min_cents: Option<i32>,
    max_cents: Option<i32>,
    min_beds: Option<i32>,
    min_baths: Option<f64>,
    pets: bool,
}

fn number(least: f64, most: f64) -> impl Fn(&Json) -> Result<f64, No> {
    move |value| value.as_f64().filter(|n| (least..=most).contains(n)).ok_or(No)
}

fn new_watch(body: &Json) -> Result<NewWatch, No> {
    let fields = valid::object(body)?;
    let type_of = valid::one_of(&PROPERTY_TYPES);
    let dollars = |name: &str| -> Result<Option<i32>, No> {
        let value = fields.nullable(name, number(0.0, 100_000_000.0))?.flatten();
        // More cents than the column holds fail Node's statement; they are refused here before it.
        Ok(value.map(|value| round(value * 100.0).min(f64::from(i32::MAX)) as i32))
    };
    Ok(NewWatch {
        label: fields
            .get("label")
            .and_then(Json::as_str)
            .map(js::trim)
            .filter(|label| (1..=120).contains(&label.chars().count()))
            .map(|label| sliced(label, 120))
            .ok_or(No)?,
        listing_type: fields.nullable("listingType", valid::one_of(&["RENT", "SALE"]))?.flatten(),
        property_types: fields
            .maybe("propertyTypes", valid::array(0..=6, type_of))?
            .unwrap_or_default()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        location: fields
            .nullable("locationLabel", string(0..=200))?
            .flatten()
            .filter(|label| !label.is_empty())
            .map(|label| sliced(label, 200)),
        lat: fields.nullable("lat", number(-90.0, 90.0))?.flatten(),
        lng: fields.nullable("lng", number(-180.0, 180.0))?.flatten(),
        radius: fields.nullable("radiusKm", number(1.0, 500.0))?.flatten().map(|km| round(km).clamp(1.0, 500.0) as i32),
        min_cents: dollars("minPrice")?,
        max_cents: dollars("maxPrice")?,
        min_beds: fields.nullable("minBeds", valid::integer(0..=50))?.flatten().map(|beds| beds as i32),
        min_baths: fields.nullable("minBaths", number(0.0, 50.0))?.flatten(),
        pets: fields.maybe("petsRequired", valid::boolean)?.unwrap_or(false),
    })
}

impl Input for NewWatch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        new_watch(given.body)
            .map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Please check the watch details."))))
    }
}

async fn create_watch(ctx: Ctx, new: NewWatch) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select count(*) from home_watch where "userId" = $1"#;
    let count: i64 = match ctx.db.one("homeWatch.count", sql, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= MOST_WATCHES {
        return Ok(Reply::error(409, "You have reached the maximum number of watches."));
    }
    // More cents than the column holds: Node's insert fails there.
    if [new.min_cents, new.max_cents].contains(&Some(i32::MAX)) {
        return Err(Fail::broke("a price past what the column holds"));
    }
    let mut sql = Sql::new(
        r#"insert into home_watch (id, "userId", label, "listingType", "propertyTypes", "locationLabel", lat, lng,
            "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired", "updatedAt") values ("#,
    );
    let places = [sql.arg(crate::id::cuid()), sql.arg(me), sql.arg(new.label)].join(", ");
    let listing_type = sql.arg(new.listing_type);
    let types = sql.arg(new.property_types);
    let rest = [
        sql.arg(new.location),
        sql.arg(new.lat),
        sql.arg(new.lng),
        sql.arg(new.radius),
        sql.arg(new.min_cents),
        sql.arg(new.max_cents),
        sql.arg(new.min_beds),
        sql.arg(new.min_baths),
        sql.arg(new.pets),
        sql.arg(At::now()),
    ]
    .join(", ");
    sql.push(&format!(
        r#"{places}, {listing_type}::text::"HomeListingType", {types}::text[]::"HomePropertyType"[], {rest})
        returning {WATCH_COLUMNS}"#
    ));
    let row = sql.one(&ctx.db, "homeWatch.create").await?.ok_or_else(|| Fail::broke("no watch came back"))?;
    #[derive(Serialize)]
    struct Created {
        ok: bool,
        watch: Watch,
    }
    Reply::json(&Created { ok: true, watch: watch(&row)? })
}

struct Toggle {
    id: String,
    active: bool,
}

impl Input for Toggle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || -> Result<Toggle, No> {
            let fields = valid::object(given.body)?;
            let id = fields.must("id", string(1..=64))?.to_owned();
            Ok(Toggle { id, active: fields.must("active", valid::boolean)? })
        };
        read().map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Invalid request"))))
    }
}

async fn set_watch(ctx: Ctx, Toggle { id, active }: Toggle) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"update home_watch set active = $3, "updatedAt" = $4 where id = $1 and "userId" = $2"#;
    ctx.db.all("homeWatch.active", sql, &[&id, &me, &active, &At::now()]).await?;
    Reply::json(&Done { ok: true })
}

async fn delete_watch(ctx: Ctx, query: crate::endpoint::Query) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = query.last("id").map(js::trim).unwrap_or_default();
    if id.is_empty() {
        return Ok(Reply::error(400, "Missing id"));
    }
    ctx.db.all("homeWatch.delete", r#"delete from home_watch where id = $1 and "userId" = $2"#, &[&id, &me]).await?;
    Reply::json(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_and_a_description_are_cleaned() {
        assert_eq!(normal_note("  a\r\nb\u{1}c\t\u{7f} ").as_deref(), Some("a\nbc"));
        assert_eq!(normal_note(" \u{2} "), None);
        assert_eq!(clean_alt(" a\t\r\n b\u{85}c "), "a  bc");
    }
}
