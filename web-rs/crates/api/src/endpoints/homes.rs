//! RMHHomes (`lib/homes`, `app/routes/api/homes/listings.ts`): listings, saved homes and their notes and price alerts,
//! watches, the roommate quiz, the place search and the listing picture.
//!
//! A listing a moderator removed is its author's alone. A community listing names its author's own photos only.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize, Serializer};
use tokio_postgres::Row;

use crate::App;
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::outbound;
use crate::picture::{self, Format, Want};
use crate::reply::{Json, Reply};
use crate::safe_fetch;
use crate::storage::keys;
use crate::valid::{self, No, object};

const BROWSE: Limit = Limit::new("homes-browse", 60.0, 60_000).saying("Too many searches. Please slow down.");
const CREATE: Limit = Limit::new("homes-create", 20.0, 60_000).saying("Too many requests.");
const EDIT: Limit = Limit::new("homes-edit", 30.0, 60_000).saying("Too many requests.");
const FAVORITE: Limit = Limit::new("homes-favorite", 60.0, 60_000).saying("Too many requests.");
const GEOCODE: Limit = Limit::new("homes-geocode", 30.0, 60_000).saying("Too many searches. Please slow down.");
const WATCH: Limit = Limit::new("homes-watch", 20.0, 60_000).saying("Too many requests.");
const WATCH_CHANGE: Limit = Limit::new("mutation:homes/watches", 30.0, 60_000).by_member();
const MATCH: Limit = Limit::new("homes-roommate-match", 30.0, 60_000);
const QUIZ: Limit = Limit::new("homes-roommate-quiz", 10.0, 3_600_000);
const PICTURE: Limit =
    Limit::new("homes-ai-image", 10.0, 60_000).by_member().saying("Slow down — too many image generations.");

const PROPERTY_TYPES: [&str; 6] = ["APARTMENT", "HOUSE", "CONDO", "TOWNHOUSE", "ROOM", "OTHER"];
const LISTING_TYPES: [&str; 2] = ["RENT", "SALE"];
const DAY: i64 = 86_400_000;
const ALT_MAX: usize = 1000;
const NOTE_MAX: usize = 1000;

pub fn endpoints() -> Vec<Endpoint> {
    let listings = "/api/homes/listings";
    let listing = "/api/homes/listings/$id";
    let favorite = "/api/homes/listings/$id/favorite";
    let watches = "/api/homes/watches";
    vec![
        endpoint(Method::GET, listings, browse).for_whom(Who::Anybody).not_micro(),
        endpoint(Method::POST, listings, create).limit(CREATE),
        endpoint(Method::GET, listing, one).for_whom(Who::Anybody),
        endpoint(Method::PATCH, listing, change).limit(EDIT),
        endpoint(Method::DELETE, listing, delete),
        endpoint(Method::POST, favorite, save).limit(FAVORITE),
        endpoint(Method::DELETE, favorite, unsave),
        endpoint(Method::PUT, "/api/homes/listings/$id/favorite/alerts", alerts).limit(WRITE),
        endpoint(Method::PUT, "/api/homes/listings/$id/favorite/note", note).limit(WRITE),
        endpoint(Method::GET, "/api/homes/listings/$id/prices", prices).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/homes/listings/$id/roommate", compatibility_with).limit(MATCH),
        endpoint(Method::GET, "/api/homes/roommate", profile).limit(READ),
        endpoint(Method::PUT, "/api/homes/roommate", save_profile).limit(QUIZ),
        endpoint(Method::GET, "/api/homes/compare", compare).limit(READ),
        endpoint(Method::GET, "/api/homes/geocode", geocode_endpoint).limit(GEOCODE),
        endpoint(Method::GET, watches, list_watches),
        endpoint(Method::POST, watches, create_watch).limit(WATCH),
        endpoint(Method::PATCH, watches, set_watch).limit(WATCH_CHANGE),
        endpoint(Method::DELETE, watches, delete_watch).limit(WATCH_CHANGE),
        endpoint(Method::GET, "/api/homes/ai-image", picture_available),
        endpoint(Method::POST, "/api/homes/ai-image", make_picture).limit(PICTURE),
    ]
}

/// `refusalBody(code, params)`: the sentence, the code and what filled it.
fn refusal(status: u16, code: &str, text: &str, extra: Option<(&str, usize)>) -> Reply {
    let mut body = serde_json::Map::new();
    body.insert("error".to_owned(), text.into());
    body.insert("code".to_owned(), code.into());
    if let Some((name, value)) = extra {
        body.insert(name.to_owned(), value.into());
    }
    match Reply::json(&body) {
        Ok(mut reply) => {
            reply.status = http::StatusCode::from_u16(status).unwrap_or(http::StatusCode::INTERNAL_SERVER_ERROR);
            reply
        }
        Err(_) => Reply::error(500, "Internal Server Error"),
    }
}

fn gone() -> Reply {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

const DONE: Done = Done { ok: true };

/// An integer column. Out of its range the database refuses, as it does Node.
fn int(number: f64) -> Result<i32, Fail> {
    if number.fract() == 0.0 && number >= f64::from(i32::MIN) && number <= f64::from(i32::MAX) {
        Ok(number as i32)
    } else {
        Err(Fail::broke("a number that no integer column holds"))
    }
}

/// `Math.round(dollars * 100)`.
fn cents(dollars: f64) -> Result<i32, Fail> {
    int((dollars * 100.0 + 0.5).floor())
}

/* ── distances ───────────────────────────────────────────────────────────── */

fn haversine(a: (f64, f64), b: (f64, f64)) -> f64 {
    let rad = |degrees: f64| degrees * std::f64::consts::PI / 180.0;
    let (lat, lng) = (rad(b.0 - a.0), rad(b.1 - a.1));
    let h = (lat / 2.0).sin().powi(2) + rad(a.0).cos() * rad(b.0).cos() * (lng / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

/* ── the place search ────────────────────────────────────────────────────── */

#[derive(Serialize, Deserialize, Clone)]
struct Place {
    label: String,
    lat: f64,
    lng: f64,
}

/// OpenStreetMap's Nominatim, or the stand-in the environment names, and the name its usage policy asks for.
fn nominatim() -> (String, String) {
    let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let base = set("OSM_NOMINATIM_URL").unwrap_or_else(|| "https://nominatim.openstreetmap.org".to_owned());
    let agent = set("HOMES_USER_AGENT")
        .unwrap_or_else(|| "RMHHomes/1.0 (https://rmhstudios.com; homes@rmhstudios.com)".to_owned());
    (base, agent)
}

async fn ask_places(base: &str, agent: &str, query: &str, limit: u8) -> Result<Vec<Place>, Fail> {
    let mut address = url::Url::parse(base).and_then(|base| base.join("/search")).map_err(Fail::broke)?;
    address
        .query_pairs_mut()
        .append_pair("q", query)
        .append_pair("format", "jsonv2")
        .append_pair("addressdetails", "0")
        .append_pair("limit", &limit.to_string());
    let request = Request::get(address.as_str())
        .header(header::USER_AGENT, agent)
        .header(header::ACCEPT, "application/json")
        .body(Full::new(Bytes::new()))
        .map_err(Fail::broke)?;
    let patience = Duration::from_secs(8);
    let response = outbound::send(request, patience).await?;
    if !response.status().is_success() {
        return Err(Fail::broke(format!("Nominatim error {}", response.status())));
    }
    let body = outbound::read(response.into_body(), 1 << 20, patience).await?;
    let found = Any::parse(&body).ok_or_else(|| Fail::broke("Nominatim sent no JSON"))?;
    let found = found.as_array().ok_or_else(|| Fail::broke("Nominatim sent no list"))?;
    let number = |item: &Any, name: &str| item.get(name).and_then(Any::as_str).map_or(f64::NAN, coordinate);
    Ok(found
        .iter()
        .map(|item| Place {
            label: item.get("display_name").and_then(Any::as_str).unwrap_or_default().to_owned(),
            lat: number(item, "lat"),
            lng: number(item, "lon"),
        })
        .filter(|place| !place.label.is_empty() && place.lat.is_finite() && place.lng.is_finite())
        .collect())
}

/// `item.lat ? Number(item.lat) : NaN`.
fn coordinate(text: &str) -> f64 {
    if text.is_empty() { f64::NAN } else { js::number(text) }
}

/// `geocode`: under Node's key, for six hours.
async fn geocode(app: &App, query: &str, limit: u8) -> Result<Arc<Vec<Place>>, Fail> {
    let query = js::trim(query);
    if js::len(query) < 3 {
        return Ok(Arc::new(Vec::new()));
    }
    let key = format!("homes:geocode:{}:{limit}", query.to_lowercase());
    let (base, agent) = nominatim();
    app.cache.get(&key, Keep::ms(6 * 3_600_000), async || ask_places(&base, &agent, query, limit).await).await
}

#[derive(Serialize)]
struct Places {
    results: Vec<Place>,
}

async fn geocode_endpoint(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let q = js::trim(query.first("q").unwrap_or_default());
    if js::len(q) < 3 {
        return Reply::json(&Places { results: Vec::new() });
    }
    match geocode(&ctx.app, q, 5).await {
        Ok(found) => Reply::json(&Places { results: found.to_vec() }),
        Err(error) => {
            eprintln!("Homes geocode error: {error:?}");
            Ok(Reply::error(502, "Location search is unavailable right now."))
        }
    }
}

/* ── listings ────────────────────────────────────────────────────────────── */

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
    amenities: Vec<String>,
    pets_allowed: bool,
    available_from: Option<At>,
    images: Vec<String>,
    ai_images: Vec<String>,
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

/// A row, and what is asked of it before it is shown.
struct Read {
    listing: Listing,
    author_id: Option<String>,
    moderated: bool,
    dropped_at: Option<At>,
}

/// `$1` is the viewer, or `''`, whose favourite is nobody's.
const LISTING: &str = r#"select l.id, l.status::text, l."listingType"::text, l."propertyType"::text, l.title,
    l.description, l."priceCents", l.beds, l.baths, l.sqft, l.address, l.city, l.state, l."postalCode", l.lat, l.lng,
    coalesce(l.amenities, '{}'), l."petsAllowed", l."availableFrom", coalesce(l.images, '{}'),
    coalesce(l."aiImages", '{}'), coalesce(l."imageAlts", '{}'), l."viewsCount", l."createdAt", l."updatedAt",
    l."authorId", l."moderatedAt", l."priceDroppedAt", u.id, u.name, coalesce(u.handle, u.username), u.image,
    f.id is not null, f."priceAlerts", f.note
    from home_listing l left join "user" u on u.id = l."authorId"
    left join home_favorite f on f."listingId" = l.id and f."userId" = $1"#;

impl Read {
    fn of(row: &Row, viewer: &str) -> Result<Read, Fail> {
        let signed_in = !viewer.is_empty();
        let author_id: Option<String> = row.try_get(25)?;
        let moderated = row.try_get::<_, Option<At>>(26)?.is_some();
        let is_owner = signed_in && author_id.as_deref() == Some(viewer);
        let author = match row.try_get::<_, Option<String>>(28)? {
            Some(id) => Some(Author { id, name: row.try_get(29)?, handle: row.try_get(30)?, image: row.try_get(31)? }),
            None => None,
        };
        let favorited: bool = signed_in && row.try_get::<_, bool>(32)?;
        let images: Vec<String> = row.try_get(19)?;
        let alts: Vec<String> = row.try_get(21)?;
        let listing = Listing {
            id: row.try_get(0)?,
            status: row.try_get(1)?,
            listing_type: row.try_get(2)?,
            property_type: row.try_get(3)?,
            title: row.try_get(4)?,
            description: row.try_get(5)?,
            price: f64::from(row.try_get::<_, i32>(6)?) / 100.0,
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
            image_alts: normalize_alts(&images, &alts),
            images,
            ai_images: row.try_get(20)?,
            views_count: row.try_get(22)?,
            created_at: row.try_get(23)?,
            updated_at: row.try_get(24)?,
            author,
            favorited,
            is_owner,
            removed_by_moderator: (moderated && is_owner).then_some(true),
            reduced_by_cents: None,
            price_alerts: match signed_in {
                true => Some(row.try_get::<_, Option<bool>>(33)?.unwrap_or(true)),
                false => None,
            },
            note: match favorited {
                true => Some(row.try_get(34)?),
                false => None,
            },
        };
        Ok(Read { listing, author_id, moderated, dropped_at: row.try_get(27)? })
    }
}

/// `(oldCents - newCents) * 100 >= oldCents * 1`.
fn is_drop(old: i64, new: i64) -> bool {
    old > 0 && new >= 0 && new < old && (old - new) * 100 >= old
}

fn percent(old: i32, new: i32) -> f64 {
    if old <= 0 {
        return 0.0;
    }
    let pct = ((f64::from(new) - f64::from(old)) / f64::from(old) * 1000.0 + 0.5).floor() / 10.0;
    if pct == 0.0 { 0.0 } else { pct }
}

/// `toDTOs`: how much cheaper each is, with one read for the page.
async fn shown(ctx: &Ctx, rows: Vec<Read>) -> Result<Vec<Listing>, Fail> {
    let since = At::now().plus(-30 * DAY);
    let ids: Vec<String> = rows
        .iter()
        .filter(|row| row.dropped_at.is_some_and(|at| at >= since))
        .map(|row| row.listing.id.clone())
        .collect();
    let mut by = std::collections::HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select "listingId", "oldCents", "newCents" from home_listing_price_change
            where "listingId" = any($1) and "changedAt" >= $2 order by "changedAt" desc"#;
        let mut seen = HashSet::new();
        for row in ctx.db.all("homeListingPriceChange.page", sql, &[&ids, &since]).await? {
            let id: String = row.try_get(0)?;
            if !seen.insert(id.clone()) {
                continue;
            }
            let (old, new) = (i64::from(row.try_get::<_, i32>(1)?), i64::from(row.try_get::<_, i32>(2)?));
            if is_drop(old, new) {
                by.insert(id, old - new);
            }
        }
    }
    Ok(rows
        .into_iter()
        .map(|row| {
            let mut listing = row.listing;
            listing.reduced_by_cents = by.get(&listing.id).copied();
            listing
        })
        .collect())
}

#[derive(Serialize)]
struct Listings {
    listings: Vec<Listing>,
}

#[derive(Serialize)]
struct Center {
    lat: f64,
    lng: f64,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    listings: Vec<Listing>,
    total: usize,
    page: i64,
    page_size: i64,
    center: Option<Center>,
}

/// `parseFilters`.
struct Filters<'a> {
    location: String,
    at: Option<(f64, f64)>,
    radius: i64,
    listing_type: Option<&'a str>,
    property_types: Vec<&'a str>,
    min_price: Option<f64>,
    max_price: Option<f64>,
    min_beds: Option<f64>,
    min_baths: Option<f64>,
    pets: bool,
    reduced: bool,
    order: &'static str,
    page: i64,
    page_size: i64,
}

impl<'a> Filters<'a> {
    fn read(query: &'a Query) -> Filters<'a> {
        let clamp = |name: &str, low: i64, high: i64, fallback: i64| {
            let number = query.first(name).map_or(f64::NAN, |text| js::number(text).floor());
            if number.is_finite() { (number as i64).clamp(low, high) } else { fallback }
        };
        let positive = |name: &str| {
            let number = js::number(query.first(name).filter(|text| !text.is_empty())?);
            (number.is_finite() && number >= 0.0).then_some(number)
        };
        let coordinate =
            |name: &str| Some(js::number(query.first(name).filter(|text| !text.is_empty())?)).filter(|n| n.is_finite());
        Filters {
            location: js::stored(js::trim(query.first("location").unwrap_or_default()), 160),
            at: coordinate("lat").zip(coordinate("lng")),
            radius: clamp("radiusKm", 1, 400, 40),
            listing_type: query.first("type").filter(|kind| LISTING_TYPES.contains(kind)),
            property_types: query
                .first("propertyTypes")
                .unwrap_or_default()
                .split(',')
                .map(js::trim)
                .filter(|kind| PROPERTY_TYPES.contains(kind))
                .collect(),
            min_price: positive("minPrice"),
            max_price: positive("maxPrice"),
            min_beds: positive("minBeds"),
            min_baths: positive("minBaths"),
            pets: query.first("pets") == Some("1"),
            reduced: query.first("reduced") == Some("1"),
            order: match query.first("sort") {
                Some("price_asc") => r#"l."priceCents" asc"#,
                Some("price_desc") => r#"l."priceCents" desc"#,
                _ => r#"l."createdAt" desc"#,
            },
            page: clamp("page", 1, 500, 1),
            page_size: clamp("pageSize", 1, 60, 24),
        }
    }
}

async fn search(ctx: &Ctx, viewer: &str, query: &Query) -> Result<Search, Fail> {
    let filters = Filters::read(query);
    let center = match filters.at {
        Some((lat, lng)) => {
            let label = Some(filters.location.as_str()).filter(|l| !l.is_empty()).unwrap_or("Selected area");
            Some(Center { lat, lng, label: label.to_owned() })
        }
        None if !js::trim(&filters.location).is_empty() => geocode(&ctx.app, &filters.location, 1)
            .await?
            .first()
            .map(|top| Center { lat: top.lat, lng: top.lng, label: top.label.clone() }),
        None => None,
    };
    let mut sql = Sql::new(LISTING);
    sql.arg(viewer.to_owned());
    sql.push(r#" where l.status = 'ACTIVE' and l."moderatedAt" is null"#);
    if let Some(kind) = filters.listing_type {
        let kind = sql.arg(kind.to_owned());
        sql.push(&format!(r#" and l."listingType"::text = {kind}"#));
    }
    if !filters.property_types.is_empty() {
        let kinds: Vec<String> = filters.property_types.iter().map(|kind| (*kind).to_owned()).collect();
        let kinds = sql.arg(kinds);
        sql.push(&format!(r#" and l."propertyType"::text = any({kinds})"#));
    }
    if let Some(min) = filters.min_price {
        let min = sql.arg(cents(min)?);
        sql.push(&format!(r#" and l."priceCents" >= {min}"#));
    }
    if let Some(max) = filters.max_price {
        let max = sql.arg(cents(max)?);
        sql.push(&format!(r#" and l."priceCents" <= {max}"#));
    }
    if let Some(beds) = filters.min_beds {
        let beds = sql.arg(int(beds)?);
        sql.push(&format!(" and l.beds >= {beds}"));
    }
    if let Some(baths) = filters.min_baths {
        let baths = sql.arg(baths);
        sql.push(&format!(" and l.baths >= {baths}"));
    }
    if filters.pets {
        sql.push(r#" and l."petsAllowed""#);
    }
    if filters.reduced {
        let since = sql.arg(At::now().plus(-30 * DAY));
        sql.push(&format!(r#" and l."priceDroppedAt" >= {since}"#));
    }
    let radius = filters.radius as f64;
    if let Some(center) = &center {
        let lat = radius / 111.32;
        let lng = radius / (111.32 * (center.lat * std::f64::consts::PI / 180.0).cos().max(0.01));
        let (south, north) = (sql.arg(center.lat - lat), sql.arg(center.lat + lat));
        let (west, east) = (sql.arg(center.lng - lng), sql.arg(center.lng + lng));
        sql.push(&format!(" and l.lat >= {south} and l.lat <= {north} and l.lng >= {west} and l.lng <= {east}"));
    }
    sql.push(&format!(" order by {}, l.id asc limit 1000", filters.order));
    let mut matched = Vec::new();
    for row in sql.all(&ctx.db, "homeListing.browse").await? {
        let read = Read::of(&row, viewer)?;
        let near =
            center.as_ref().is_none_or(|c| haversine((read.listing.lat, read.listing.lng), (c.lat, c.lng)) <= radius);
        if near {
            matched.push(read);
        }
    }
    let total = matched.len();
    let start = usize::try_from((filters.page - 1) * filters.page_size).unwrap_or_default();
    let page = matched.into_iter().skip(start).take(usize::try_from(filters.page_size).unwrap_or_default()).collect();
    let listings = shown(ctx, page).await?;
    Ok(Search { listings, total, page: filters.page, page_size: filters.page_size, center })
}

/// The member's own (any state), or what they saved.
async fn own_or_saved(ctx: &Ctx, viewer: &str, saved: bool) -> Result<Vec<Listing>, Fail> {
    let which = if saved {
        r#" where f.id is not null and l."moderatedAt" is null order by f."createdAt" desc, f.id asc limit 500"#
    } else {
        r#" where l."authorId" = $1 order by l."createdAt" desc, l.id asc limit 200"#
    };
    let rows = ctx.db.all("homeListing.own", &format!("{LISTING}{which}"), &[&viewer]).await?;
    let rows = rows.iter().map(|row| Read::of(row, viewer)).collect::<Result<_, _>>()?;
    shown(ctx, rows).await
}

async fn browse(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone()).unwrap_or_default();
    let scope = query.first("scope").unwrap_or("browse");
    let done = if scope == "mine" || scope == "favorites" {
        if viewer.is_empty() {
            return Ok(Reply::error(401, "Unauthorized"));
        }
        match own_or_saved(&ctx, &viewer, scope == "favorites").await {
            Ok(listings) => Reply::json(&Listings { listings }),
            Err(error) => Err(error),
        }
    } else {
        // Node counts this one in its own process.
        if let Some(over) = ctx.limiter.check_here(&BROWSE, &ctx.ip()) {
            let refused = Reply::error(429, BROWSE.message);
            return Ok(match over.headers.get(header::RETRY_AFTER) {
                Some(wait) => refused.header(header::RETRY_AFTER, wait.to_str().unwrap_or("60")),
                None => refused,
            });
        }
        match search(&ctx, &viewer, &query).await {
            Ok(found) => Reply::json(&found),
            Err(error) => Err(error),
        }
    };
    done.or_else(|error| {
        eprintln!("Homes listings GET error: {error:?}");
        Ok(Reply::error(502, "Search is unavailable right now."))
    })
}

#[derive(Serialize)]
struct One {
    listing: Listing,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone()).unwrap_or_default();
    let id = ctx.param("id").to_owned();
    let sql = format!("{LISTING} where l.id = $2");
    let row = ctx.db.one("homeListing.one", &sql, &[&viewer, &id]).await?;
    let read = row.map(|row| Read::of(&row, &viewer)).transpose()?;
    let mine = |read: &Read| !viewer.is_empty() && read.author_id.as_deref() == Some(viewer.as_str());
    let Some(read) = read.filter(|read| !read.moderated || mine(read)) else {
        return Ok(Reply::error(404, "Listing not found"));
    };
    // A view is counted unless the owner looks. It waits for nothing.
    if !mine(&read) {
        let app = ctx.app.clone();
        tokio::spawn(async move {
            let sql = r#"update home_listing set "viewsCount" = "viewsCount" + 1, "updatedAt" = $2 where id = $1"#;
            let _ = app.db.all("homeListing.viewed", sql, &[&id, &At::now()]).await;
        });
    }
    match shown(&ctx, vec![read]).await?.pop() {
        Some(listing) => Reply::json(&One { listing }),
        None => Ok(Reply::error(404, "Listing not found")),
    }
}

/* ── photos ──────────────────────────────────────────────────────────────── */

/// `cleanAlt`: line breaks and tabs become one space, other controls go, the ends are trimmed.
fn clean_alt(value: &str) -> String {
    let mut out = String::new();
    let mut breaking = false;
    for c in value.chars() {
        if matches!(c, '\t' | '\r' | '\n') {
            if !breaking {
                out.push(' ');
            }
            breaking = true;
            continue;
        }
        breaking = false;
        if !c.is_control() {
            out.push(c);
        }
    }
    js::trim(&out).to_owned()
}

fn normalize_alts(images: &[String], alts: &[String]) -> Vec<String> {
    (0..images.len()).map(|at| js::stored(&clean_alt(alts.get(at).map_or("", String::as_str)), ALT_MAX)).collect()
}

/// `carryAlts`: each photo keeps its own description, matched by address.
fn carry_alts(images: &[String], old_images: &[String], old_alts: &[String]) -> Vec<String> {
    let mut used = HashSet::new();
    let carried: Vec<String> = images
        .iter()
        .map(|url| {
            let at = (0..old_images.len()).find(|at| old_images[*at] == *url && !used.contains(at));
            at.map_or_else(String::new, |at| {
                used.insert(at);
                old_alts.get(at).cloned().unwrap_or_default()
            })
        })
        .collect();
    normalize_alts(images, &carried)
}

fn alts_refusal(alts: &[String]) -> Option<Reply> {
    alts.iter().any(|alt| js::len(&clean_alt(alt)) > ALT_MAX).then(|| {
        let text = "A photo description can have at most 1000 characters";
        refusal(400, "LISTING_PHOTO_ALT_TOO_LONG", text, Some(("max", ALT_MAX)))
    })
}

fn origin_refusal(cdn: &str, images: &[String], author: &str) -> Option<Reply> {
    let foreign = images.iter().filter(|url| !keys::owns_feed_image(cdn, url, author)).count();
    (foreign > 0).then(|| {
        refusal(400, "LISTING_PHOTO_NOT_SITE", "Use photos uploaded to this listing", Some(("count", foreign)))
    })
}

/* ── writing a listing ───────────────────────────────────────────────────── */

/// The body's bytes, read by the handler as `request.json()` reads them.
struct Body(Bytes);

impl Input for Body {
    const BODY: bool = true;
    const RAW: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Body(given.raw.clone()))
    }
}

impl Body {
    /// What is no JSON is thrown.
    fn json(&self) -> Result<Any, Fail> {
        Any::parse(String::from_utf8_lossy(&self.0).as_bytes()).ok_or_else(|| Fail::broke("no JSON"))
    }
}

/// `listingInputSchema`.
struct Draft {
    listing_type: &'static str,
    property_type: &'static str,
    title: String,
    description: String,
    price: f64,
    beds: i64,
    baths: f64,
    sqft: Option<i64>,
    address: Option<String>,
    city: String,
    state: String,
    postal_code: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    amenities: Vec<String>,
    pets_allowed: bool,
    available_from: Option<String>,
    images: Vec<String>,
    ai_images: Vec<String>,
    image_alts: Option<Vec<String>>,
}

fn number(range: std::ops::RangeInclusive<f64>) -> impl Fn(&Any) -> Result<f64, No> {
    move |value| value.as_f64().filter(|n| range.contains(n)).ok_or(No)
}

fn strings<'a>(most: usize, length: usize) -> impl Fn(&'a Any) -> Result<Vec<String>, No> {
    move |value| {
        let items = valid::array(0..=most, valid::text(0..=length))(value)?;
        Ok(items.into_iter().map(str::to_owned).collect())
    }
}

/// `.nullish()` of a text of at most `most`.
fn said(fields: valid::Fields<'_>, name: &str, most: usize) -> Result<Option<String>, No> {
    Ok(fields.nullable(name, valid::text(0..=most))?.flatten().map(str::to_owned))
}

impl Draft {
    fn read(body: &Any) -> Result<Draft, No> {
        let f = object(body)?;
        let price = f.must("price", number(f64::MIN_POSITIVE..=100_000_000.0))?;
        Ok(Draft {
            listing_type: f.must("listingType", valid::one_of(&LISTING_TYPES))?,
            property_type: f.must("propertyType", valid::one_of(&PROPERTY_TYPES))?,
            title: f.must("title", valid::trimmed(3..=120))?.to_owned(),
            description: f.must("description", valid::trimmed(10..=4000))?.to_owned(),
            price,
            beds: f.must("beds", valid::integer(0..=50))?,
            baths: f.must("baths", number(0.0..=50.0))?,
            sqft: f.nullable("sqft", valid::integer(1..=1_000_000))?.flatten(),
            address: said(f, "address", 300)?,
            city: f.must("city", valid::trimmed(1..=120))?.to_owned(),
            state: f.must("state", valid::trimmed(1..=64))?.to_owned(),
            postal_code: said(f, "postalCode", 16)?,
            lat: f.maybe("lat", number(-90.0..=90.0))?,
            lng: f.maybe("lng", number(-180.0..=180.0))?,
            amenities: f.maybe("amenities", strings(40, 60))?.unwrap_or_default(),
            pets_allowed: f.maybe("petsAllowed", valid::boolean)?.unwrap_or(false),
            available_from: said(f, "availableFrom", 40)?,
            images: f.maybe("images", strings(12, 1000))?.unwrap_or_default(),
            ai_images: f.maybe("aiImages", strings(12, 1000))?.unwrap_or_default(),
            image_alts: f.maybe("imageAlts", strings(12, 4000))?,
        })
    }

    /// `resolveCoords`.
    async fn coordinates(&self, app: &App) -> Result<Option<(f64, f64)>, Fail> {
        if let (Some(lat), Some(lng)) = (self.lat, self.lng) {
            return Ok(Some((lat, lng)));
        }
        let parts = [self.address.as_deref(), Some(self.city.as_str()), Some(self.state.as_str())];
        let query: Vec<&str> = parts.into_iter().flatten().filter(|part| !part.is_empty()).collect();
        Ok(geocode(app, &query.join(", "), 1).await?.first().map(|top| (top.lat, top.lng)))
    }
}

/// `toCreateData`: what a listing's columns hold.
struct Columns {
    listing_type: String,
    property_type: String,
    title: String,
    description: String,
    price_cents: i32,
    beds: i32,
    baths: f64,
    sqft: Option<i32>,
    address: Option<String>,
    city: String,
    state: String,
    postal_code: Option<String>,
    lat: f64,
    lng: f64,
    amenities: Vec<String>,
    pets_allowed: bool,
    available_from: Option<At>,
    images: Vec<String>,
    image_alts: Vec<String>,
    ai_images: Vec<String>,
}

impl Columns {
    fn of(draft: &Draft, lat: f64, lng: f64) -> Result<Columns, Fail> {
        let kept = |text: &Option<String>, most: usize| {
            let text = text.as_deref().map(js::trim).map(|text| js::stored(text, most));
            text.filter(|text| !text.is_empty())
        };
        let available_from = match draft.available_from.as_deref().filter(|text| !text.is_empty()) {
            Some(text) => Some(At::parse(text).ok_or_else(|| Fail::broke("a date that cannot be read"))?),
            None => None,
        };
        let images = draft.images.clone();
        Ok(Columns {
            listing_type: draft.listing_type.to_owned(),
            property_type: draft.property_type.to_owned(),
            title: js::stored(js::trim(&draft.title), 120),
            description: js::stored(js::trim(&draft.description), 4000),
            price_cents: cents(draft.price.max(0.0))?,
            beds: int(draft.beds.max(0) as f64)?,
            baths: draft.baths.max(0.0),
            sqft: match draft.sqft.filter(|sqft| *sqft > 0) {
                Some(sqft) => Some(int(sqft as f64)?),
                None => None,
            },
            address: kept(&draft.address, 300),
            city: js::stored(js::trim(&draft.city), 120),
            state: js::stored(js::trim(&draft.state), 64),
            postal_code: kept(&draft.postal_code, 16),
            lat,
            lng,
            amenities: draft.amenities.iter().take(40).map(|a| js::stored(a, 60)).collect(),
            pets_allowed: draft.pets_allowed,
            available_from,
            image_alts: normalize_alts(&images, draft.image_alts.as_deref().unwrap_or_default()),
            ai_images: draft.ai_images.iter().filter(|url| images.contains(url)).take(12).cloned().collect(),
            images,
        })
    }

    /// The twenty, in the order both statements name them.
    fn args(&self) -> [&dyn Arg; 20] {
        [
            &self.listing_type,
            &self.property_type,
            &self.title,
            &self.description,
            &self.price_cents,
            &self.beds,
            &self.baths,
            &self.sqft,
            &self.address,
            &self.city,
            &self.state,
            &self.postal_code,
            &self.lat,
            &self.lng,
            &self.amenities,
            &self.pets_allowed,
            &self.available_from,
            &self.images,
            &self.image_alts,
            &self.ai_images,
        ]
    }
}

fn check_details() -> Reply {
    Reply::error(400, "Please check the listing details.")
}

#[derive(Serialize)]
struct Created {
    ok: bool,
    id: String,
}

async fn create(ctx: Ctx, body: Body) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Ok(mut draft) = Draft::read(&body.json()?) else { return Ok(check_details()) };
    let alts = draft.image_alts.get_or_insert_with(Vec::new);
    if let Some(refused) = alts_refusal(alts) {
        return Ok(refused);
    }
    if let Some(refused) = origin_refusal(&ctx.build.cdn, &draft.images, &me) {
        return Ok(refused);
    }
    let Some((lat, lng)) = draft.coordinates(&ctx.app).await? else {
        return Ok(Reply::error(400, "We couldn't locate that address. Try adding a city and state."));
    };
    let columns = Columns::of(&draft, lat, lng)?;
    let sql = r#"insert into home_listing ("listingType", "propertyType", title, description, "priceCents", beds, baths,
        sqft, address, city, state, "postalCode", lat, lng, amenities, "petsAllowed", "availableFrom", images,
        "imageAlts", "aiImages", id, "authorId", "updatedAt")
        values ($1::text::"HomeListingType", $2::text::"HomePropertyType", $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
        $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)"#;
    let (id, now) = (id::cuid(), At::now());
    let mut args: Vec<&dyn Arg> = columns.args().to_vec();
    args.extend([&id as &dyn Arg, &me, &now]);
    ctx.db.all("homeListing.create", sql, &args).await?;
    let (app, listing) = (ctx.app.clone(), id.clone());
    tokio::spawn(async move {
        if let Err(error) = tell_watchers(&app, &listing).await {
            eprintln!("notifyWatchersOfNewListing failed: {error:?}");
        }
    });
    Reply::json(&Created { ok: true, id })
}

/// `toLocaleString('en-US')` of `Math.round(cents / 100)`.
fn dollars(cents: i32) -> String {
    let whole = (f64::from(cents) / 100.0 + 0.5).floor() as i64;
    let digits = whole.unsigned_abs().to_string();
    let mut out = String::from(if whole < 0 { "-" } else { "" });
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `notifyWatchersOfNewListing` with `listingMatchesWatch`.
async fn tell_watchers(app: &Arc<App>, listing: &str) -> Result<(), Fail> {
    let sql = r#"select status::text, "authorId", "listingType"::text, "propertyType"::text, "priceCents", beds, baths,
        "petsAllowed", lat, lng, title, city, state from home_listing where id = $1"#;
    let Some(row) = app.db.one("homeListing.new", sql, &[&listing]).await? else { return Ok(()) };
    if row.try_get::<_, String>(0)? != "ACTIVE" {
        return Ok(());
    }
    let author: Option<String> = row.try_get(1)?;
    let (kind, property): (String, String) = (row.try_get(2)?, row.try_get(3)?);
    let (price, beds, baths): (i32, i32, f64) = (row.try_get(4)?, row.try_get(5)?, row.try_get(6)?);
    let (pets, lat, lng): (bool, f64, f64) = (row.try_get(7)?, row.try_get(8)?, row.try_get(9)?);
    let (title, city, state): (String, String, String) = (row.try_get(10)?, row.try_get(11)?, row.try_get(12)?);
    let sql = r#"select id, "userId", "listingType"::text, coalesce("propertyTypes"::text[], '{}'), lat, lng,
        "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired", label from home_watch
        where active and ($1::text is null or "userId" <> $1) order by id asc limit 2000"#;
    let price_said = dollars(price);
    let key = if kind == "RENT" { "home-watch-rental" } else { "home-watch-sale" };
    let link = format!("/homes/listing/{listing}");
    let mut told = Vec::new();
    for watch in app.db.all("homeWatch.active", sql, &[&author]).await? {
        let wanted: Option<String> = watch.try_get(2)?;
        let kinds: Vec<String> = watch.try_get(3)?;
        let center = watch.try_get::<_, Option<f64>>(4)?.zip(watch.try_get::<_, Option<f64>>(5)?);
        let near = center
            .zip(watch.try_get::<_, Option<i32>>(6)?)
            .is_none_or(|(center, radius)| haversine(center, (lat, lng)) <= f64::from(radius));
        let matches = wanted.is_none_or(|wanted| wanted == kind)
            && (kinds.is_empty() || kinds.contains(&property))
            && watch.try_get::<_, Option<i32>>(7)?.is_none_or(|min| price >= min)
            && watch.try_get::<_, Option<i32>>(8)?.is_none_or(|max| price <= max)
            && watch.try_get::<_, Option<i32>>(9)?.is_none_or(|min| beds >= min)
            && watch.try_get::<_, Option<f64>>(10)?.is_none_or(|min| baths >= min)
            && (!watch.try_get::<_, bool>(11)? || pets)
            && near;
        if !matches {
            continue;
        }
        let (id, member, label): (String, String, String) = (watch.try_get(0)?, watch.try_get(1)?, watch.try_get(12)?);
        let params = vec![
            ("label", label.as_str().into()),
            ("title", title.as_str().into()),
            ("price", price_said.as_str().into()),
            ("city", city.as_str().into()),
            ("state", state.as_str().into()),
        ];
        let notice = Notice {
            actor: author.as_deref(),
            entity: Some(("home_listing", listing)),
            preview: Preview::key(key, params),
            link: Some(&link),
            ..Notice::new(&member, Type::System)
        };
        notify::create(app, &notice).await;
        told.push(id);
    }
    if !told.is_empty() {
        let sql = r#"update home_watch set "lastNotifiedAt" = $2, "updatedAt" = $2 where id = any($1)"#;
        app.db.all("homeWatch.told", sql, &[&told, &At::now()]).await?;
    }
    Ok(())
}

/// What a price fell from and to.
struct Drop {
    listing: String,
    author: String,
    title: String,
    city: String,
    state: String,
    was: i32,
    now: i32,
}

/// `notifyPriceDrop`: at most one notice for a listing and a member in seven days, and none across a block.
async fn tell_of_drop(app: &Arc<App>, drop: &Drop) -> Result<(), Fail> {
    let now = At::now();
    let cutoff = now.plus(-7 * DAY);
    let sql = r#"select f.id, f."userId" from home_favorite f
        join home_listing l on l.id = f."listingId" and l.status = 'ACTIVE' and l."moderatedAt" is null
        join "user" u on u.id = f."userId" and (u."bannedUntil" is null or u."bannedUntil" <= $3)
        where f."listingId" = $1 and f."priceAlerts" and (f."priceNoticeAt" is null or f."priceNoticeAt" <= $2)
        and f."userId" <> $4
        and not exists (select 1 from user_block b where (b."blockerId" = $4 and b."blockedId" = f."userId")
            or (b."blockedId" = $4 and b."blockerId" = f."userId"))
        order by f."createdAt" asc, f.id asc limit 1000"#;
    let rows = app.db.all("homeFavorite.drop", sql, &[&drop.listing, &cutoff, &now, &drop.author]).await?;
    let (was, is) = (dollars(drop.was), dollars(drop.now));
    let link = format!("/homes/listing/{}", drop.listing);
    for row in rows {
        let (id, member): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        // The week is claimed first: of two drops at once, one tells.
        let claim = r#"update home_favorite set "priceNoticeAt" = $3 where id = $1 and "priceAlerts"
            and ("priceNoticeAt" is null or "priceNoticeAt" <= $2) returning id"#;
        match app.db.all("homeFavorite.claim", claim, &[&id, &cutoff, &now]).await {
            Ok(claimed) if claimed.len() == 1 => {}
            Ok(_) => continue,
            Err(error) => {
                eprintln!("notifyPriceDrop: one delivery failed: {error:?}");
                continue;
            }
        }
        let params = vec![
            ("title", drop.title.as_str().into()),
            ("city", drop.city.as_str().into()),
            ("state", drop.state.as_str().into()),
            ("was", was.as_str().into()),
            ("now", is.as_str().into()),
        ];
        let notice = Notice {
            actor: Some(&drop.author),
            entity: Some(("home_price_drop", &drop.listing)),
            preview: Preview::key("home-price-drop", params),
            link: Some(&link),
            ..Notice::new(&member, Type::System)
        };
        notify::create(app, &notice).await;
    }
    Ok(())
}

async fn change(ctx: Ctx, body: Body) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let body = body.json()?;
    // The state alone.
    if body.as_object().is_some_and(|_| body.get("title").is_none()) {
        const STATES: [&str; 4] = ["ACTIVE", "RENTED", "SOLD", "REMOVED"];
        let Ok(status) = object(&body).and_then(|f| f.must("status", valid::one_of(&STATES))) else {
            return Ok(Reply::error(400, "Invalid status"));
        };
        // A moderator's removal stands: only `REMOVED` is taken, in the one conditional write.
        let sql = r#"update home_listing set status = $3::text::"HomeListingStatus", "updatedAt" = $4
            where id = $1 and "authorId" = $2 and ($3 = 'REMOVED' or "moderatedAt" is null) returning id"#;
        if ctx.db.one("homeListing.status", sql, &[&id, &me, &status, &At::now()]).await?.is_some() {
            return Reply::json(&DONE);
        }
        if status != "REMOVED" {
            let sql = r#"select 1 from home_listing
                where id = $1 and "authorId" = $2 and "moderatedAt" is not null limit 1"#;
            if ctx.db.one("homeListing.removed", sql, &[&id, &me]).await?.is_some() {
                let text = "A moderator removed this, so it cannot be made public again";
                return Ok(Reply::code(409, "CONTENT_REMOVED_BY_MODERATOR", text));
            }
        }
        return Ok(Reply::error(404, "Not found"));
    }
    let Ok(draft) = Draft::read(&body) else { return Ok(check_details()) };
    if let Some(refused) = alts_refusal(draft.image_alts.as_deref().unwrap_or_default()) {
        return Ok(refused);
    }
    let sql = r#"select "authorId" from home_listing where id = $1"#;
    let author = ctx.db.one("homeListing.author", sql, &[&id]).await?;
    let author = author.map(|row| row.try_get::<_, Option<String>>(0)).transpose()?.flatten();
    if author.as_deref() != Some(me.as_str()) {
        return Ok(Reply::error(404, "Not found"));
    }
    if let Some(refused) = origin_refusal(&ctx.build.cdn, &draft.images, &me) {
        return Ok(refused);
    }
    let coordinates = draft.coordinates(&ctx.app).await?;
    let Some((lat, lng)) = coordinates else { return Ok(Reply::error(400, "We couldn't locate that address.")) };
    let mut columns = Columns::of(&draft, lat, lng)?;

    let tx = ctx.db.begin().await?;
    let lock = format!("home-price:{id}");
    tx.all("homeListing.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&lock]).await?;
    let sql = r#"select "priceCents", coalesce(images, '{}'), coalesce("imageAlts", '{}') from home_listing
        where id = $1 and "authorId" = $2 limit 1"#;
    let Some(before) = tx.one("homeListing.before", sql, &[&id, &me]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let old: i32 = before.try_get(0)?;
    // An edit with no descriptions keeps each photo's own.
    if draft.image_alts.is_none() {
        let (images, alts): (Vec<String>, Vec<String>) = (before.try_get(1)?, before.try_get(2)?);
        columns.image_alts = carry_alts(&columns.images, &images, &alts);
    }
    let sql = r#"update home_listing set "listingType" = $1::text::"HomeListingType",
        "propertyType" = $2::text::"HomePropertyType", title = $3, description = $4, "priceCents" = $5, beds = $6,
        baths = $7, sqft = $8, address = $9, city = $10, state = $11, "postalCode" = $12, lat = $13, lng = $14,
        amenities = $15, "petsAllowed" = $16, "availableFrom" = $17, images = $18, "imageAlts" = $19,
        "aiImages" = $20, "updatedAt" = $23 where id = $21 and "authorId" = $22"#;
    let now = At::now();
    let mut args: Vec<&dyn Arg> = columns.args().to_vec();
    args.extend([&id as &dyn Arg, &me, &now]);
    tx.all("homeListing.update", sql, &args).await?;
    let new = columns.price_cents;
    let dropped = old != new && is_drop(old.into(), new.into());
    if old != new {
        let sql = r#"insert into home_listing_price_change (id, "listingId", "oldCents", "newCents", source, "changedAt")
            values ($1, $2, $3, $4, 'author', $5)"#;
        tx.all("homeListingPriceChange.create", sql, &[&id::cuid(), &id, &old, &new, &now]).await?;
        if dropped {
            let sql = r#"update home_listing set "priceDroppedAt" = $2, "updatedAt" = $2 where id = $1"#;
            tx.must("homeListing.dropped", &format!("{sql} returning id"), &[&id, &now]).await?;
        }
    }
    tx.commit().await?;
    if dropped {
        let drop = Drop {
            listing: id,
            author: me,
            title: columns.title,
            city: columns.city,
            state: columns.state,
            was: old,
            now: new,
        };
        let app = ctx.app.clone();
        tokio::spawn(async move {
            if let Err(error) = tell_of_drop(&app, &drop).await {
                eprintln!("notifyPriceDrop failed: {error:?}");
            }
        });
    }
    Reply::json(&DONE)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from home_listing where id = $1 and "authorId" = $2 returning id"#;
    let gone = ctx.db.one("homeListing.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?;
    if gone.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    Reply::json(&DONE)
}

/* ── saved homes ─────────────────────────────────────────────────────────── */

async fn save(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, listing) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select 1 from home_listing where id = $1 and "moderatedAt" is null"#;
    if ctx.db.one("homeListing.exists", sql, &[&listing]).await?.is_none() {
        return Ok(Reply::error(404, "Listing not found"));
    }
    let sql = r#"insert into home_favorite (id, "userId", "listingId") values ($1, $2, $3)
        on conflict ("userId", "listingId") do nothing"#;
    ctx.db.all("homeFavorite.upsert", sql, &[&id::cuid(), me, &listing]).await?;
    Reply::json(&DONE)
}

async fn unsave(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from home_favorite where "userId" = $1 and "listingId" = $2"#;
    ctx.db.all("homeFavorite.delete", sql, &[&ctx.me()?.id, &ctx.param("id")]).await?;
    Ok(Json(DONE))
}

struct Alerts(bool);

impl Input for Alerts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Alerts(object(given.body)?.must("enabled", valid::boolean)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Switched {
    ok: bool,
    price_alerts: bool,
}

async fn alerts(ctx: Ctx, Alerts(enabled): Alerts) -> Result<Reply, Fail> {
    let sql = r#"update home_favorite set "priceAlerts" = $3 where "userId" = $1 and "listingId" = $2 returning id"#;
    let found = ctx.db.all("homeFavorite.alerts", sql, &[&ctx.me()?.id, &ctx.param("id"), &enabled]).await?;
    if found.is_empty() {
        return Ok(gone());
    }
    Reply::json(&Switched { ok: true, price_alerts: enabled })
}

/// `normalizeNote`: line ends as one, no other control, trimmed, and nothing for an empty note.
fn normalize_note(raw: &str) -> Option<String> {
    let text = raw.replace("\r\n", "\n").replace('\r', "\n");
    let kept: String = text.chars().filter(|c| *c == '\n' || (*c >= ' ' && *c != '\u{7f}')).collect();
    Some(js::trim(&kept).to_owned()).filter(|note| !note.is_empty())
}

struct NoteText(Option<String>);

impl Input for NoteText {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let note = object(given.body)?.must("note", valid::text(0..=NOTE_MAX * 4))?;
        let note = normalize_note(note);
        if note.as_deref().is_some_and(|note| note.chars().count() > NOTE_MAX) {
            return Err(Invalid::Body);
        }
        Ok(NoteText(note))
    }
}

#[derive(Serialize)]
struct Noted {
    ok: bool,
    note: Option<String>,
}

async fn note(ctx: Ctx, NoteText(note): NoteText) -> Result<Reply, Fail> {
    let sql = r#"update home_favorite set note = $3 where "userId" = $1 and "listingId" = $2 returning id"#;
    let stored = note.as_deref().and_then(normalize_note);
    let found = ctx.db.all("homeFavorite.note", sql, &[&ctx.me()?.id, &ctx.param("id"), &stored]).await?;
    if found.is_empty() {
        return Ok(gone());
    }
    Reply::json(&Noted { ok: true, note })
}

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

impl Change {
    /// The columns id, old, new, source, when.
    fn read(row: &Row) -> Result<Change, Fail> {
        let (old, new): (i32, i32) = (row.try_get(1)?, row.try_get(2)?);
        Ok(Change {
            id: row.try_get(0)?,
            old_price: f64::from(old) / 100.0,
            new_price: f64::from(new) / 100.0,
            percent: percent(old, new),
            source: if row.try_get::<_, String>(3)? == "feed" { "feed" } else { "author" },
            changed_at: row.try_get(4)?,
        })
    }
}

#[derive(Serialize)]
struct Changes {
    changes: Vec<Change>,
}

async fn prices(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let listing = ctx.param("id");
    let sql = r#"select status::text, "authorId" from home_listing where id = $1"#;
    let Some(row) = ctx.db.one("homeListing.status.of", sql, &[&listing]).await? else { return Ok(gone()) };
    let (status, author): (String, Option<String>) = (row.try_get(0)?, row.try_get(1)?);
    let owner = ctx.member().is_some_and(|user| author.as_deref() == Some(user.id.as_str()));
    if status != "ACTIVE" && !owner {
        return Ok(gone());
    }
    let sql = r#"select id, "oldCents", "newCents", source, "changedAt" from home_listing_price_change
        where "listingId" = $1 order by "changedAt" desc, id asc limit 20"#;
    let rows = ctx.db.all("homeListingPriceChange.history", sql, &[&listing]).await?;
    Reply::json(&Changes { changes: rows.iter().map(Change::read).collect::<Result<_, _>>()? })
}

/* ── comparing ───────────────────────────────────────────────────────────── */

struct Ids(String);

impl Input for Ids {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let ids = given.query.text("ids", 0..=1000)?.ok_or(Invalid::Query)?;
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ',' | '-') || js::is_space(c);
        if ids.chars().all(fits) { Ok(Ids(ids.to_owned())) } else { Err(Invalid::Query) }
    }
}

/// `parseCompareIds`: the distinct ids, and how many parts were none.
fn parse_ids(raw: &str) -> (Vec<&str>, usize) {
    let mut ids: Vec<&str> = Vec::new();
    let mut invalid = 0;
    for part in raw.split(',').map(js::trim).filter(|part| !part.is_empty()) {
        let fits = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
        if part.len() > 64 || !part.bytes().all(fits) {
            invalid += 1;
        } else if !ids.contains(&part) {
            ids.push(part);
        }
    }
    (ids, invalid)
}

/// An object whose keys are in the order they were given.
struct ById<T>(Vec<(String, T)>);

impl<T: Serialize> Serialize for ById<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(id, value)| (id, value)))
    }
}

#[derive(Serialize)]
struct Comparison {
    listings: Vec<Listing>,
    notes: ById<Option<String>>,
    changes: ById<Option<Change>>,
    missing: usize,
}

async fn compare(ctx: Ctx, Ids(raw): Ids) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let (ids, invalid) = parse_ids(&raw);
    if ids.len() > 4 {
        let text = "Compare at most 4 homes at a time";
        return Ok(refusal(400, "HOME_COMPARE_TOO_MANY", text, Some(("max", 4))));
    }
    let wanted: Vec<String> = ids.iter().map(|id| (*id).to_owned()).collect();
    let mut rows = Vec::new();
    if !wanted.is_empty() {
        let sql = format!(r#"{LISTING} where f.id is not null and l."moderatedAt" is null and l.id = any($2)"#);
        for row in ctx.db.all("homeFavorite.compare", &sql, &[&me, &wanted]).await? {
            rows.push(Read::of(&row, &me)?);
        }
    }
    // In the order asked.
    rows.sort_by_key(|row| wanted.iter().position(|id| *id == row.listing.id));
    let notes = rows.iter().map(|row| (row.listing.id.clone(), row.listing.note.clone().flatten())).collect();
    let found: Vec<String> = rows.iter().map(|row| row.listing.id.clone()).collect();
    let listings = shown(&ctx, rows).await?;
    let mut last = Vec::new();
    if !found.is_empty() {
        let sql = r#"select id, "oldCents", "newCents", source, "changedAt", "listingId" from home_listing_price_change
            where "listingId" = any($1) order by "changedAt" desc"#;
        for row in ctx.db.all("homeListingPriceChange.last", sql, &[&found]).await? {
            last.push((row.try_get::<_, String>(5)?, Change::read(&row)?));
        }
    }
    let mut changes = Vec::new();
    for id in &found {
        let at = last.iter().position(|(of, _)| of == id);
        changes.push((id.clone(), at.map(|at| last.remove(at).1)));
    }
    let missing = wanted.len() - found.len() + invalid;
    Reply::json(&Comparison { listings, notes: ById(notes), changes: ById(changes), missing })
}

/* ── watches ─────────────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Watch {
    id: String,
    label: String,
    listing_type: Option<String>,
    property_types: Vec<String>,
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

const WATCH_COLUMNS: &str = r#"id, label, "listingType"::text, coalesce("propertyTypes"::text[], '{}'),
    "locationLabel", lat, lng, "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired",
    active, "createdAt""#;

impl Watch {
    fn read(row: &Row) -> Result<Watch, Fail> {
        let price =
            |at: usize| row.try_get::<_, Option<i32>>(at).map(|cents| cents.map(|cents| f64::from(cents) / 100.0));
        Ok(Watch {
            id: row.try_get(0)?,
            label: row.try_get(1)?,
            listing_type: row.try_get(2)?,
            property_types: row.try_get(3)?,
            location_label: row.try_get(4)?,
            lat: row.try_get(5)?,
            lng: row.try_get(6)?,
            radius_km: row.try_get(7)?,
            min_price: price(8)?,
            max_price: price(9)?,
            min_beds: row.try_get(10)?,
            min_baths: row.try_get(11)?,
            pets_required: row.try_get(12)?,
            active: row.try_get(13)?,
            created_at: row.try_get(14)?,
        })
    }
}

#[derive(Serialize)]
struct Watches {
    watches: Vec<Watch>,
}

async fn list_watches(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {WATCH_COLUMNS} from home_watch where "userId" = $1 order by "createdAt" desc, id asc limit 50"#
    );
    let rows = ctx.db.all("homeWatch.list", &sql, &[&ctx.me()?.id]).await?;
    Reply::json(&Watches { watches: rows.iter().map(Watch::read).collect::<Result<_, _>>()? })
}

/// `createWatchBody`.
struct Wanted {
    label: String,
    listing_type: Option<String>,
    property_types: Vec<String>,
    location_label: Option<String>,
    lat: Option<f64>,
    lng: Option<f64>,
    radius_km: Option<f64>,
    min_price: Option<f64>,
    max_price: Option<f64>,
    min_beds: Option<i64>,
    min_baths: Option<f64>,
    pets_required: bool,
}

impl Wanted {
    fn of(body: &Any) -> Result<Wanted, No> {
        let f = object(body)?;
        let may = |name: &str, range| Ok::<_, No>(f.nullable(name, number(range))?.flatten());
        let kinds = f.maybe("propertyTypes", |value| valid::array(0..=6, valid::one_of(&PROPERTY_TYPES))(value))?;
        Ok(Wanted {
            label: f.must("label", valid::trimmed(1..=120))?.to_owned(),
            listing_type: f.nullable("listingType", valid::one_of(&LISTING_TYPES))?.flatten().map(str::to_owned),
            property_types: kinds.unwrap_or_default().into_iter().map(str::to_owned).collect(),
            location_label: said(f, "locationLabel", 200)?,
            lat: may("lat", -90.0..=90.0)?,
            lng: may("lng", -180.0..=180.0)?,
            radius_km: may("radiusKm", 1.0..=500.0)?,
            min_price: may("minPrice", 0.0..=100_000_000.0)?,
            max_price: may("maxPrice", 0.0..=100_000_000.0)?,
            min_beds: f.nullable("minBeds", valid::integer(0..=50))?.flatten(),
            min_baths: may("minBaths", 0.0..=50.0)?,
            pets_required: f.maybe("petsRequired", valid::boolean)?.unwrap_or(false),
        })
    }
}

impl Input for Wanted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Wanted::of(given.body)
            .map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Please check the watch details."))))
    }
}

#[derive(Serialize)]
struct Watching {
    ok: bool,
    watch: Watch,
}

async fn create_watch(ctx: Ctx, wanted: Wanted) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from home_watch where "userId" = $1"#;
    let count: i64 = match ctx.db.one("homeWatch.count", sql, &[me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= 50 {
        return Ok(Reply::error(409, "You have reached the maximum number of watches."));
    }
    let label = Some(js::stored(js::trim(&wanted.label), 120)).filter(|l| !l.is_empty());
    let label = label.unwrap_or_else(|| "Watch".to_owned());
    let location = wanted.location_label.as_deref().map(|l| js::stored(l, 200)).filter(|l| !l.is_empty());
    let radius = wanted.radius_km.map(|km| int((km + 0.5).floor().clamp(1.0, 500.0))).transpose()?;
    let min_price = wanted.min_price.map(cents).transpose()?;
    let max_price = wanted.max_price.map(cents).transpose()?;
    let min_beds = wanted.min_beds.map(|beds| int(beds as f64)).transpose()?;
    let sql = format!(
        r#"insert into home_watch (id, "userId", label, "listingType", "propertyTypes", "locationLabel", lat, lng,
        "radiusKm", "minPriceCents", "maxPriceCents", "minBeds", "minBaths", "petsRequired", "updatedAt")
        values ($1, $2, $3, $4::text::"HomeListingType", $5::text[]::"HomePropertyType"[], $6, $7, $8, $9, $10, $11,
        $12, $13, $14, $15) returning {WATCH_COLUMNS}"#
    );
    let kinds = &wanted.property_types;
    let args: [&dyn Arg; 15] = [
        &id::cuid(),
        me,
        &label,
        &wanted.listing_type,
        kinds,
        &location,
        &wanted.lat,
        &wanted.lng,
        &radius,
        &min_price,
        &max_price,
        &min_beds,
        &wanted.min_baths,
        &wanted.pets_required,
        &At::now(),
    ];
    let row = ctx.db.one("homeWatch.create", &sql, &args).await?;
    let row = row.ok_or_else(|| Fail::broke("a watch that was not written"))?;
    Reply::json(&Watching { ok: true, watch: Watch::read(&row)? })
}

struct Toggle(String, bool);

impl Input for Toggle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || {
            let f = object(given.body)?;
            Ok::<_, No>(Toggle(f.must("id", valid::text(1..=64))?.to_owned(), f.must("active", valid::boolean)?))
        };
        read().map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Invalid request"))))
    }
}

async fn set_watch(ctx: Ctx, Toggle(id, active): Toggle) -> Result<Json<Done>, Fail> {
    let sql = r#"update home_watch set active = $3, "updatedAt" = $4 where id = $1 and "userId" = $2"#;
    ctx.db.all("homeWatch.toggle", sql, &[&id, &ctx.me()?.id, &active, &At::now()]).await?;
    Ok(Json(DONE))
}

async fn delete_watch(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = query.last("id").map(js::trim).filter(|id| !id.is_empty());
    let Some(id) = id else { return Ok(Reply::error(400, "Missing id")) };
    ctx.db.all("homeWatch.delete", r#"delete from home_watch where id = $1 and "userId" = $2"#, &[&id, me]).await?;
    Reply::json(&DONE)
}

/* ── the roommate quiz ───────────────────────────────────────────────────── */

#[derive(Serialize)]
struct Answers {
    sleep: i32,
    guests: i32,
    cleanliness: i32,
    noise: i32,
    pets: String,
}

#[derive(Serialize)]
struct Profile {
    profile: Option<Answers>,
}

async fn answers(ctx: &Ctx, member: &str) -> Result<Option<Answers>, Fail> {
    let sql = "select sleep, guests, cleanliness, noise, pets from home_roommate_profile where \"userId\" = $1";
    let Some(row) = ctx.db.one("homeRoommateProfile.one", sql, &[&member]).await? else { return Ok(None) };
    Ok(Some(Answers {
        sleep: row.try_get(0)?,
        guests: row.try_get(1)?,
        cleanliness: row.try_get(2)?,
        noise: row.try_get(3)?,
        pets: row.try_get(4)?,
    }))
}

fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

async fn profile(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    Ok(private(Reply::json(&Profile { profile: answers(&ctx, &me).await? })?))
}

impl Input for Answers {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let f = object(given.body)?;
        let scale = |name: &str| Ok::<_, No>(f.must(name, valid::integer(1..=5))? as i32);
        Ok(Answers {
            sleep: scale("sleep")?,
            guests: scale("guests")?,
            cleanliness: scale("cleanliness")?,
            noise: scale("noise")?,
            pets: f.must("pets", valid::one_of(&["has", "fine", "no"]))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn save_profile(ctx: Ctx, a: Answers) -> Result<Json<Success>, Fail> {
    let sql = r#"insert into home_roommate_profile ("userId", sleep, guests, cleanliness, noise, pets, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7) on conflict ("userId") do update set sleep = excluded.sleep,
        guests = excluded.guests, cleanliness = excluded.cleanliness, noise = excluded.noise, pets = excluded.pets,
        "updatedAt" = excluded."updatedAt""#;
    let args: [&dyn Arg; 7] = [&ctx.me()?.id, &a.sleep, &a.guests, &a.cleanliness, &a.noise, &a.pets, &At::now()];
    ctx.db.all("homeRoommateProfile.upsert", sql, &args).await?;
    Ok(Json(Success { success: true }))
}

/// `compatibility`: a percentage, and never the answers.
fn compatibility(a: &Answers, b: &Answers) -> i64 {
    let scales = [
        (0.2, a.sleep, b.sleep),
        (0.2, a.guests, b.guests),
        (0.25, a.cleanliness, b.cleanliness),
        (0.2, a.noise, b.noise),
    ];
    let mut score = 0.0;
    for (weight, mine, theirs) in scales {
        score += weight * (1.0 - f64::from((mine - theirs).abs()) / 4.0);
    }
    let clash = (a.pets == "has" && b.pets == "no") || (a.pets == "no" && b.pets == "has");
    score += 0.15 * if clash { 0.0 } else { 1.0 };
    (score * 100.0 + 0.5).floor() as i64
}

#[derive(Serialize)]
struct Match {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<i64>,
}

async fn matched(ctx: &Ctx, viewer: &str, listing: &str) -> Result<Match, Fail> {
    let no = |status| Ok(Match { status, percent: None });
    let sql = r#"select "authorId", "listingType"::text, "propertyType"::text, status::text from home_listing
        where id = $1"#;
    let Some(row) = ctx.db.one("homeListing.roommate", sql, &[&listing]).await? else { return no("not-applicable") };
    let author = row.try_get::<_, Option<String>>(0)?.filter(|author| !author.is_empty() && author != viewer);
    let room = row.try_get::<_, String>(1)? == "RENT"
        && row.try_get::<_, String>(2)? == "ROOM"
        && row.try_get::<_, String>(3)? == "ACTIVE";
    let Some(author) = author.filter(|_| room) else { return no("not-applicable") };
    let (mine, theirs) = tokio::try_join!(answers(ctx, viewer), answers(ctx, &author))?;
    let Some(mine) = mine else { return no("no-quiz") };
    let Some(theirs) = theirs else { return no("poster-no-quiz") };
    Ok(Match { status: "match", percent: Some(compatibility(&mine, &theirs)) })
}

async fn compatibility_with(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    Ok(private(Reply::json(&matched(&ctx, &me, ctx.param("id")).await?)?))
}

/* ── a generated picture ────────────────────────────────────────────────── */

#[derive(Serialize)]
struct Available {
    available: bool,
}

/// The key, unless the switch is off.
fn picture_key() -> Option<String> {
    let off = std::env::var("XAI_IMAGE_ENABLED").is_ok_and(|on| on == "false");
    std::env::var("XAI_API_KEY").ok().filter(|key| !key.is_empty() && !off)
}

async fn picture_available(_: Ctx, (): ()) -> Result<Json<Available>, Fail> {
    Ok(Json(Available { available: picture_key().is_some() }))
}

struct Prompt(String);

impl Input for Prompt {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let prompt = object(given.body).and_then(|f| f.must("prompt", valid::text(1..=500)));
        prompt
            .map(|prompt| Prompt(prompt.to_owned()))
            .map_err(|_| Invalid::Saying(Box::new(Reply::error(400, "Enter a description to generate."))))
    }
}

/// `reserve` of `lib/rmhark-ai/image-budget.server.ts`: one of the day's, or no. It fails closed.
async fn reserve(app: &App, day: &str, most: i64) -> bool {
    let taken = async {
        let sql = r#"insert into image_gen_budget (day, count) values ($1, 0) on conflict (day) do nothing"#;
        app.db.all("imageGenBudget.day", sql, &[&day]).await?;
        let sql = "update image_gen_budget set count = count + 1 where day = $1 and count < $2::bigint returning day";
        Ok::<_, Fail>(app.db.all("imageGenBudget.take", sql, &[&day, &most]).await?.len() == 1)
    };
    taken.await.unwrap_or_else(|error| {
        eprintln!("image budget check failed (failing closed): {error:?}");
        false
    })
}

fn cap(name: &str, fallback: i64) -> i64 {
    let set = std::env::var(name).ok().map_or(f64::NAN, |text| js::number(&text));
    if set.is_finite() && set > 0.0 { set.floor() as i64 } else { fallback }
}

#[derive(Serialize)]
struct Made {
    url: String,
}

/// The picture's address, or the sentence that says why there is none.
async fn generate(app: &App, key: &str, member: &str, prompt: &str) -> Result<String, &'static str> {
    const AGAIN: &str = "Could not generate an image. Please try again.";
    let day: String = String::from_utf8_lossy(&js::stringify(&At::now()).map_err(|_| AGAIN)?)
        .trim_matches('"')
        .chars()
        .take(10)
        .collect();
    // The member's own allowance first, so one account cannot spend the site's.
    let own = format!("user:{member}:{day}");
    const SPENT: &str = "The daily AI-image limit has been reached. Try again later or upload a photo.";
    if !reserve(app, &own, cap("XAI_IMAGE_USER_DAILY_CAP", 5)).await {
        return Err(SPENT);
    }
    if !reserve(app, &day, cap("XAI_IMAGE_DAILY_CAP", 50)).await {
        let sql = "update image_gen_budget set count = count - 1 where day = $1 and count > 0";
        if let Err(error) = app.db.all("imageGenBudget.release", sql, &[&own]).await {
            eprintln!("image budget release failed: {error:?}");
        }
        return Err(SPENT);
    }
    let broke = |error: Fail| {
        eprintln!("generateListingImage failed: {error:?}");
        AGAIN
    };
    let model = std::env::var("XAI_IMAGE_MODEL").ok().filter(|model| !model.is_empty());
    let framed = format!(
        "Professional real-estate listing photograph. {prompt}. \
         Realistic, natural lighting, wide-angle interior or exterior as appropriate, \
         no people, no text, no watermark, no logos."
    );
    let body = serde_json::json!({
        "model": model.as_deref().unwrap_or("grok-imagine-image"),
        "prompt": framed,
        "n": 1,
    });
    let request = Request::post("https://api.x.ai/v1/images/generations")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .body(Full::new(Bytes::from(body.to_string())))
        .map_err(|error| broke(Fail::broke(error)))?;
    let patience = Duration::from_secs(60);
    let response = outbound::send(request, patience).await.map_err(broke)?;
    if !response.status().is_success() {
        return Err(broke(Fail::broke(format!("the image service answered {}", response.status()))));
    }
    let answer = outbound::read(response.into_body(), 1 << 20, patience).await.map_err(broke)?;
    let answer = Any::parse(&answer).ok_or(AGAIN)?;
    let first = answer.get("data").and_then(Any::as_array).and_then(<[Any]>::first);
    let Some(source) = first.and_then(|first| first.get("url")).and_then(Any::as_str) else {
        return Err("Could not generate an image. Try a different description.");
    };
    let options = safe_fetch::Options { timeout: Duration::from_secs(30), ..safe_fetch::Options::default() };
    let fetched = safe_fetch::fetch(source, options).await.map_err(|_| AGAIN)?;
    if !fetched.status.is_success() {
        return Err(AGAIN);
    }
    const INVALID: &str = "The generated image was invalid. Please try again.";
    let raw = fetched.bytes(10 * 1024 * 1024).await.map_err(|_| AGAIN)?.ok_or(INVALID)?;
    if crate::sniff::image_ext(&raw).is_none() {
        return Err(INVALID);
    }
    let want = Want { width: Some(1024), height: Some(768), quality: 82, format: Format::Webp, ..Want::default() };
    let made = picture::optimize(raw, want).await.map_err(|_| AGAIN)?;
    let mut random = [0; 4];
    getrandom::fill(&mut random).map_err(|_| AGAIN)?;
    let name = format!("{member}-{}-{}.webp", At::now().0, u32::from_le_bytes(random) % 1_000_000_000);
    let name = keys::with_dimensions(&name, made.width, made.height);
    app.storage.put(&format!("{}{name}", keys::FEED_IMAGES), made.data, "image/webp").await.map_err(broke)?;
    Ok(keys::feed_image_url(&app.build.cdn, &name))
}

async fn make_picture(ctx: Ctx, Prompt(prompt): Prompt) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(key) = picture_key() else {
        let text = "AI image generation is unavailable right now. You can upload a photo instead.";
        return Ok(Reply::error(502, text));
    };
    let clean = js::stored(&js::one_line(&prompt), 500);
    if js::len(&clean) < 3 {
        return Ok(Reply::error(502, "Describe the photo you want to generate (a few words is enough)."));
    }
    match generate(&ctx.app, &key, &me, &clean).await {
        Ok(url) => Reply::json(&Made { url }),
        Err(why) => Ok(Reply::error(502, why)),
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    #[tokio::test]
    async fn places_are_read_from_a_stand_in() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = vec![0; 4096];
            let n = stream.read(&mut asked).await.unwrap();
            assert!(String::from_utf8_lossy(&asked[..n]).starts_with("GET /search?q=Bay+St&format=jsonv2"));
            let reply = r#"[{"display_name":"A","lat":"1.5","lon":"-2"},{"display_name":"B","lat":"","lon":"1"}]"#;
            let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", reply.len());
            stream.write_all(format!("{head}{reply}").as_bytes()).await.unwrap();
        });
        let found = ask_places(&base, "test", "Bay St", 1).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].lat, found[0].lng), (1.5, -2.0));
    }

    #[test]
    fn small_rules_are_nodes() {
        assert_eq!((dollars(123_456_789), dollars(99)), ("1,234,568".to_owned(), "1".to_owned()));
        assert_eq!(clean_alt(" a\r\n\tb\u{1}c "), "a bc");
        assert_eq!(parse_ids("a, a,,b c,d"), (vec!["a", "d"], 1));
        assert!(is_drop(100, 99) && !is_drop(1000, 991));
        assert_eq!(normalize_note(" \r\n "), None);
        let a = Answers { sleep: 1, guests: 1, cleanliness: 1, noise: 1, pets: "has".to_owned() };
        let b = Answers { sleep: 5, guests: 5, cleanliness: 5, noise: 5, pets: "no".to_owned() };
        assert_eq!((compatibility(&a, &a), compatibility(&a, &b)), (100, 0));
    }
}
