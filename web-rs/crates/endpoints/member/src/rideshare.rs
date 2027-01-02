//! RMH Rideshare (`lib/rideshare/api/`): where a driver is, trips and their chat, earnings and ratings. Who may see
//! or change a row is in the statement or checked right after it, as Node's handlers do. Booking a ride, acting on
//! one and writing in its chat send notifications, and the address lookups call other sites: those stay Node's.

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Arg;
use crate::developer_input;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Value};
use crate::limit::{Limit, WRITE};
use crate::reply::{Json, Reply};
use crate::{valid, visible};

/// `RIDE_CLASSES` (`lib/rideshare/classes.ts`).
const RIDE_CLASSES: [&str; 7] = ["RMH_X", "RMH_BIKE", "RMH_XL", "RMH_COMFORT", "RMH_GREEN", "RMH_BLACK", "RMH_HELI"];
/// `PAYOUT_RATES` (`lib/rideshare/geo.ts`).
const SERVICE_FEE_RATE: f64 = 0.2;
const INSURANCE_RATE: f64 = 0.06;
const INSURANCE_MIN_CENTS: f64 = 100.0;
const MAX_PLACES: i64 = 12;

const LOCATION: Limit = Limit::new("rideshare-location", 20.0, 60_000);
const APPLY: Limit = Limit::new("rideshare-driver-apply", 5.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rideshare/driver", driver),
        endpoint(Method::PATCH, "/api/rideshare/driver", set_online).empty_body(),
        // Node reads this body itself and stops at no size. Ten million bytes is this side's own stop.
        endpoint(Method::POST, "/api/rideshare/driver", apply).empty_body().most_body(10_000_000),
        endpoint(Method::GET, "/api/rideshare/earnings", earnings),
        endpoint(Method::POST, "/api/rideshare/location", location),
        endpoint(Method::GET, "/api/rideshare/places", places),
        endpoint(Method::POST, "/api/rideshare/places", save_place),
        endpoint(Method::DELETE, "/api/rideshare/places/$id", remove_place),
        endpoint(Method::GET, "/api/rideshare/rides", rides),
        endpoint(Method::POST, "/api/rideshare/rides/$id/rate", rate).limit(WRITE),
        endpoint(Method::GET, "/api/rideshare/rides/$id/sync", sync),
    ]
}

// ─── What was sent ───────────────────────────────────────────────────────

/// What Zod says a value is that is none of what was asked for.
fn kind(value: Option<&Value>) -> &'static str {
    match value {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(n)) if n.is_infinite() => "Infinity",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

fn expected(what: &str, value: Option<&Value>) -> String {
    format!("Invalid input: expected {what}, received {}", kind(value))
}

/// `String(value)` of an item of a list, as far as `Number` of the list cares.
fn joined(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(yes) => yes.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(joined).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

/// `Number(value)`.
fn number_of(value: Option<&Value>) -> f64 {
    match value {
        None | Some(Value::Object(_)) => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(yes)) => f64::from(u8::from(*yes)),
        Some(Value::Number(n)) => *n,
        Some(Value::String(text)) => js::number(text),
        Some(list @ Value::Array(_)) => js::number(&joined(list)),
    }
}

/// `z.coerce.number().int().min(least).max(most)`.
fn coerced(value: Option<&Value>, least: i64, most: i64) -> Result<i32, String> {
    let number = number_of(value);
    let text = match number {
        n if n.is_nan() => "NaN".to_owned(),
        n if n.is_infinite() => format!("{}Infinity", if n < 0.0 { "-" } else { "" }),
        n => n.to_string(),
    };
    let checked = developer_input::whole(Some(&text), least, most)?;
    checked.map(|n| n as i32).ok_or_else(|| expected("number", value))
}

/// `z.string().trim().min(1).max(most)`.
fn trimmed(value: Option<&Value>, most: usize) -> Result<String, String> {
    let text = value.and_then(Value::as_str).ok_or_else(|| expected("string", value))?;
    let text = js::trim(text);
    // Zod counts characters, not UTF-16 units.
    match js::points(text) {
        0 => Err("Too small: expected string to have >=1 characters".to_owned()),
        length if length > most => Err(format!("Too big: expected string to have <={most} characters")),
        _ => Ok(text.to_owned()),
    }
}

fn saying(why: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, why)))
}

// ─── Refusals (`lib/errors/codes.ts`) ────────────────────────────────────

fn not_found() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

fn forbidden() -> Fail {
    Reply::code(403, "FORBIDDEN", "You don't have access to this").into()
}

fn conflict() -> Fail {
    Reply::code(409, "CONFLICT", "Someone else changed this first").into()
}

fn not_ready() -> Fail {
    Reply::code(409, "RIDE_NOT_READY", "This trip is not ready for that yet").into()
}

fn not_approved() -> Fail {
    Reply::code(403, "RIDE_DRIVER_NOT_APPROVED", "You must be an approved driver").into()
}

// ─── The driver ──────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Driver {
    status: String,
    vehicle_make: String,
    vehicle_model: String,
    vehicle_year: i32,
    vehicle_color: String,
    license_plate: String,
    vehicle_class: String,
    seats: i32,
    is_online: bool,
    rating_count: i32,
    rating_avg: Option<f64>,
    rejection_reason: Option<String>,
    created_at: At,
    reviewed_at: Option<At>,
}

#[derive(Serialize)]
struct Application {
    driver: Option<Driver>,
}

/// What `publicDriver` shows: never the licence number.
const PUBLIC_DRIVER: &str = r#"status::text, "vehicleMake", "vehicleModel", "vehicleYear", "vehicleColor",
    "licensePlate", "vehicleClass"::text, seats, "isOnline", "ratingCount", "ratingTotal", "rejectionReason",
    "createdAt", "reviewedAt""#;

fn average(total: i32, count: i32) -> Option<f64> {
    (count > 0).then(|| f64::from(total) / f64::from(count))
}

fn public_driver(row: &Row) -> Result<Driver, Fail> {
    let rating_count: i32 = row.try_get(9)?;
    Ok(Driver {
        status: row.try_get(0)?,
        vehicle_make: row.try_get(1)?,
        vehicle_model: row.try_get(2)?,
        vehicle_year: row.try_get(3)?,
        vehicle_color: row.try_get(4)?,
        license_plate: row.try_get(5)?,
        vehicle_class: row.try_get(6)?,
        seats: row.try_get(7)?,
        is_online: row.try_get(8)?,
        rating_count,
        rating_avg: average(row.try_get(10)?, rating_count),
        rejection_reason: row.try_get(11)?,
        created_at: row.try_get(12)?,
        reviewed_at: row.try_get(13)?,
    })
}

async fn driver(ctx: Ctx, (): ()) -> Result<Json<Application>, Fail> {
    let sql = format!(r#"select {PUBLIC_DRIVER} from rideshare_driver where "userId" = $1"#);
    let row = ctx.db.one("rideshare.driver", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Application { driver: row.as_ref().map(public_driver).transpose()? }))
}

/// The member's application, when they have one.
async fn standing(ctx: &Ctx, member: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select status::text from rideshare_driver where "userId" = $1"#;
    let row = ctx.db.one("rideshare.standing", sql, &[&member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn approved(ctx: &Ctx, member: &str) -> Result<bool, Fail> {
    Ok(standing(ctx, member).await?.as_deref() == Some("APPROVED"))
}

struct Online(bool);

impl Input for Online {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let online = valid::object(given.body).and_then(|fields| fields.must("isOnline", valid::boolean));
        online.map(Online).map_err(|_| saying("isOnline boolean required"))
    }
}

async fn set_online(ctx: Ctx, Online(online): Online) -> Result<Reply, Fail> {
    let sql = r#"update rideshare_driver set "isOnline" = $2, "updatedAt" = $3
        where "userId" = $1 and status = 'APPROVED' returning id"#;
    let args: [&dyn Arg; 3] = [&ctx.me()?.id, &online, &At::now()];
    if ctx.db.all("rideshare.online", sql, &args).await?.is_empty() {
        return Ok(Reply::error(403, "Not an approved driver."));
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Now {
        is_online: bool,
    }
    Reply::json(&Now { is_online: online })
}

struct Vehicle {
    make: String,
    model: String,
    year: i32,
    color: String,
    plate: String,
    licence: String,
    class: String,
    seats: i32,
}

/// `driverApplicationBody`, the first thing wrong in the order of its fields.
fn vehicle(body: &Value) -> Result<Vehicle, String> {
    if body.as_object().is_none() {
        return Err(expected("object", Some(body)));
    }
    let next_year = At::now().date().0 + 2;
    Ok(Vehicle {
        make: trimmed(body.get("vehicleMake"), 60)?,
        model: trimmed(body.get("vehicleModel"), 60)?,
        year: coerced(body.get("vehicleYear"), 1980, next_year)?,
        color: trimmed(body.get("vehicleColor"), 30)?,
        plate: trimmed(body.get("licensePlate"), 16)?,
        licence: trimmed(body.get("licenseNumber"), 40)?,
        class: {
            let value = body.get("vehicleClass");
            let class = value.and_then(Value::as_str).ok_or_else(|| expected("string", value))?;
            if !RIDE_CLASSES.contains(&class) {
                return Err("Invalid ride class".to_owned());
            }
            class.to_owned()
        },
        seats: coerced(body.get("seats"), 1, 8)?,
    })
}

/// Not checked until the handler says so: Node answers 409 before it looks at the body.
async fn apply(ctx: Ctx, body: Value) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    if let Some(refused) = ctx.limiter.check_here(&APPLY, &ctx.ip()) {
        let again = refused.headers.get(header::RETRY_AFTER).and_then(|v| v.to_str().ok()).unwrap_or_default();
        return Ok(Reply::error(429, "Too many attempts. Please try again later.").header(header::RETRY_AFTER, again));
    }
    match standing(&ctx, &member).await?.as_deref() {
        None | Some("REJECTED") => {}
        Some(status) => {
            let why = if status == "APPROVED" {
                "You are already an approved driver."
            } else {
                "Your application is already under review."
            };
            return Ok(Reply::error(409, why));
        }
    }
    let new = match vehicle(&body) {
        Ok(new) => new,
        Err(why) => return Ok(Reply::error(400, &why)),
    };
    let sql = format!(
        r#"insert into rideshare_driver (id, "userId", "vehicleMake", "vehicleModel", "vehicleYear", "vehicleColor",
            "licensePlate", "licenseNumber", "vehicleClass", seats, status, "reviewedById", "reviewedAt",
            "rejectionReason", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9::text::"RideClass", $10, 'PENDING', null, null, null, $11)
        on conflict ("userId") do update set "vehicleMake" = excluded."vehicleMake",
            "vehicleModel" = excluded."vehicleModel", "vehicleYear" = excluded."vehicleYear",
            "vehicleColor" = excluded."vehicleColor", "licensePlate" = excluded."licensePlate",
            "licenseNumber" = excluded."licenseNumber", "vehicleClass" = excluded."vehicleClass",
            seats = excluded.seats, status = excluded.status, "reviewedById" = null, "reviewedAt" = null,
            "rejectionReason" = null, "updatedAt" = excluded."updatedAt"
        returning {PUBLIC_DRIVER}"#
    );
    let (id, now) = (crate::id::cuid(), At::now());
    let args: [&dyn Arg; 11] = [
        &id,
        &member,
        &new.make,
        &new.model,
        &new.year,
        &new.color,
        &new.plate,
        &new.licence,
        &new.class,
        &new.seats,
        &now,
    ];
    let row = ctx.db.one("rideshare.apply", &sql, &args).await?.ok_or_else(|| Fail::broke("nothing made"))?;
    Reply::json(&Application { driver: Some(public_driver(&row)?) })
}

// ─── Where the driver is ─────────────────────────────────────────────────

struct Position {
    lat: f64,
    lng: f64,
}

impl Input for Position {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let finite = |name: &str| given.body.get(name).and_then(Value::as_f64).filter(|n| n.is_finite());
        match (finite("lat"), finite("lng")) {
            (Some(lat), Some(lng)) => Ok(Position { lat, lng }),
            _ => Err(saying("Invalid coordinates")),
        }
    }
}

impl Position {
    /// `isValidLatLng`.
    fn is_on_earth(&self) -> bool {
        (-90.0..=90.0).contains(&self.lat) && (-180.0..=180.0).contains(&self.lng)
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn location(ctx: Ctx, position: Position) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    if ctx.limiter.check_here(&LOCATION, &ctx.ip()).is_some() {
        #[derive(Serialize)]
        struct Throttled {
            ok: bool,
            throttled: bool,
        }
        return Reply::json(&Throttled { ok: true, throttled: true });
    }
    if !position.is_on_earth() {
        return Ok(Reply::error(400, "Invalid coordinates"));
    }
    // Kept only while a trip is under way, whose rider is the one reader.
    let sql = r#"select id from ride where "driverId" = $1 and status in ('ACCEPTED', 'IN_PROGRESS') limit 1"#;
    if ctx.db.all("rideshare.live", sql, &[&member]).await?.is_empty() {
        return Err(not_ready());
    }
    let sql = r#"update rideshare_driver set "lastLat" = $2, "lastLng" = $3, "locationUpdatedAt" = $4,
        "updatedAt" = $4 where "userId" = $1 and status = 'APPROVED' returning id"#;
    let args: [&dyn Arg; 4] = [&member, &position.lat, &position.lng, &At::now()];
    if ctx.db.all("rideshare.position", sql, &args).await?.is_empty() {
        return Ok(Reply::error(403, "Not an approved driver."));
    }
    Reply::json(&Done { ok: true })
}

// ─── Saved places ────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Place {
    id: String,
    label: String,
    address: String,
    lat: f64,
    lng: f64,
}

const PLACE: &str = "id, label, address, lat, lng";

fn place(row: &Row) -> Result<Place, Fail> {
    Ok(Place {
        id: row.try_get(0)?,
        label: row.try_get(1)?,
        address: row.try_get(2)?,
        lat: row.try_get(3)?,
        lng: row.try_get(4)?,
    })
}

async fn places(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"select {PLACE} from ride_saved_place where "userId" = $1 order by "createdAt" asc"#);
    let rows = ctx.db.all("rideshare.places", &sql, &[&ctx.me()?.id]).await?;
    #[derive(Serialize)]
    struct Places {
        places: Vec<Place>,
    }
    Reply::json(&Places { places: rows.iter().map(place).collect::<Result<_, _>>()? })
}

struct NewPlace {
    label: String,
    address: String,
    at: Position,
}

/// `savedPlaceBody`, the first thing wrong in the order of its fields.
fn new_place(body: &Value) -> Result<NewPlace, String> {
    if body.as_object().is_none() {
        return Err(expected("object", Some(body)));
    }
    let number = |name: &str| {
        let value = body.get(name);
        value.and_then(Value::as_f64).filter(|n| n.is_finite()).ok_or_else(|| expected("number", value))
    };
    Ok(NewPlace {
        label: trimmed(body.get("label"), 40)?,
        address: trimmed(body.get("address"), 300)?,
        at: Position { lat: number("lat")?, lng: number("lng")? },
    })
}

impl Input for NewPlace {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        new_place(given.body).map_err(|why| saying(&why))
    }
}

async fn save_place(ctx: Ctx, new: NewPlace) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    if !new.at.is_on_earth() {
        return Ok(Reply::error(400, "Invalid coordinates"));
    }
    let sql = r#"select count(*) from ride_saved_place where "userId" = $1"#;
    let row = ctx.db.one("rideshare.placeCount", sql, &[&member]).await?.ok_or_else(|| Fail::broke("no count"))?;
    if row.try_get::<_, i64>(0)? >= MAX_PLACES {
        return Ok(Reply::error(409, "You can save up to 12 places."));
    }
    let sql = format!(
        r#"insert into ride_saved_place (id, "userId", label, address, lat, lng)
        values ($1, $2, $3, $4, $5, $6) returning {PLACE}"#
    );
    let id = crate::id::cuid();
    let args: [&dyn Arg; 6] = [&id, &member, &new.label, &new.address, &new.at.lat, &new.at.lng];
    let row = ctx.db.one("rideshare.placeSave", &sql, &args).await?.ok_or_else(|| Fail::broke("nothing made"))?;
    #[derive(Serialize)]
    struct Saved {
        place: Place,
    }
    Reply::json(&Saved { place: place(&row)? })
}

async fn remove_place(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"delete from ride_saved_place where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &member];
    if ctx.db.all("rideshare.placeRemove", sql, &args).await?.is_empty() {
        return Ok(Reply::error(404, "Place not found"));
    }
    Reply::json(&Done { ok: true })
}

// ─── Trips ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Person {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Chauffeur<C> {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    #[serde(rename = "rideshareDriver")]
    car: Option<C>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Car {
    vehicle_make: String,
    vehicle_model: String,
    vehicle_color: String,
    vehicle_year: i32,
    license_plate: String,
    seats: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    ride_class: String,
    status: String,
    pickup_label: String,
    pickup_lat: f64,
    pickup_lng: f64,
    dropoff_label: String,
    dropoff_lat: f64,
    dropoff_lng: f64,
    distance_meters: Option<i32>,
    duration_seconds: Option<i32>,
    estimated_fare_cents: i32,
    tip_cents: i32,
    scheduled_for: Option<At>,
    notes: Option<String>,
    requested_at: At,
    accepted_at: Option<At>,
    completed_at: Option<At>,
    cancelled_at: Option<At>,
    rider: Person,
    driver: Option<Chauffeur<Car>>,
}

/// The rider, the driver and the driver's car beside a row of `ride` as `r`. Never the licence number.
const LISTED: &str = r#"select r.id, r."rideClass"::text, r.status::text, r."pickupLabel", r."pickupLat",
    r."pickupLng", r."dropoffLabel", r."dropoffLat", r."dropoffLng", r."distanceMeters", r."durationSeconds",
    r."estimatedFareCents", r."tipCents", r."scheduledFor", r.notes, r."requestedAt", r."acceptedAt",
    r."completedAt", r."cancelledAt", p.id, p.name, p.handle, p.image, d.id, d.name, d.handle, d.image,
    v."vehicleMake", v."vehicleModel", v."vehicleColor", v."vehicleYear", v."licensePlate", v.seats
    from ride r join "user" p on p.id = r."riderId" left join "user" d on d.id = r."driverId"
    left join rideshare_driver v on v."userId" = d.id"#;

fn listed(row: &Row) -> Result<Listed, Fail> {
    let car = match row.try_get::<_, Option<String>>(27)? {
        Some(vehicle_make) => Some(Car {
            vehicle_make,
            vehicle_model: row.try_get(28)?,
            vehicle_color: row.try_get(29)?,
            vehicle_year: row.try_get(30)?,
            license_plate: row.try_get(31)?,
            seats: row.try_get(32)?,
        }),
        None => None,
    };
    let driver = match row.try_get::<_, Option<String>>(23)? {
        Some(id) => {
            Some(Chauffeur { id, name: row.try_get(24)?, handle: row.try_get(25)?, image: row.try_get(26)?, car })
        }
        None => None,
    };
    Ok(Listed {
        id: row.try_get(0)?,
        ride_class: row.try_get(1)?,
        status: row.try_get(2)?,
        pickup_label: row.try_get(3)?,
        pickup_lat: row.try_get(4)?,
        pickup_lng: row.try_get(5)?,
        dropoff_label: row.try_get(6)?,
        dropoff_lat: row.try_get(7)?,
        dropoff_lng: row.try_get(8)?,
        distance_meters: row.try_get(9)?,
        duration_seconds: row.try_get(10)?,
        estimated_fare_cents: row.try_get(11)?,
        tip_cents: row.try_get(12)?,
        scheduled_for: row.try_get(13)?,
        notes: row.try_get(14)?,
        requested_at: row.try_get(15)?,
        accepted_at: row.try_get(16)?,
        completed_at: row.try_get(17)?,
        cancelled_at: row.try_get(18)?,
        rider: Person {
            id: row.try_get(19)?,
            name: row.try_get(20)?,
            handle: row.try_get(21)?,
            image: row.try_get(22)?,
        },
        driver,
    })
}

async fn rides(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let scope = query.first("scope").unwrap_or("mine");
    let rows = if scope == "available" || scope == "driving" {
        if !approved(&ctx, &member).await? {
            return Err(not_approved());
        }
        if scope == "available" {
            // A rider who blocked this driver, or whom the driver blocked, is left out in the statement itself. A
            // block list that cannot be read fails the request.
            let mut left_out = visible::blocked(&ctx.app, Some(&member)).await?;
            left_out.push(member.clone());
            let sql = format!(
                r#"{LISTED} where r."driverId" is null and r."riderId" <> all($1)
                and (r.status = 'REQUESTED' or (r.status = 'SCHEDULED' and r."scheduledFor" <= $2))
                order by r."requestedAt" asc, r.id asc limit 50"#
            );
            let args: [&dyn Arg; 2] = [&left_out, &At::now().plus(60 * 60 * 1000)];
            ctx.db.all("rideshare.available", &sql, &args).await?
        } else {
            let sql = format!(
                r#"{LISTED} where r."driverId" = $1 and r.status in ('ACCEPTED', 'IN_PROGRESS')
                order by r."acceptedAt" desc, r.id asc limit 50"#
            );
            ctx.db.all("rideshare.driving", &sql, &[&member]).await?
        }
    } else {
        let sql = format!(r#"{LISTED} where r."riderId" = $1 order by r."requestedAt" desc, r.id asc limit 40"#);
        ctx.db.all("rideshare.mine", &sql, &[&member]).await?
    };
    #[derive(Serialize)]
    struct Rides {
        rides: Vec<Listed>,
    }
    Reply::json(&Rides { rides: rows.iter().map(listed).collect::<Result<_, _>>()? })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncCar {
    vehicle_make: String,
    vehicle_model: String,
    vehicle_color: String,
    vehicle_year: i32,
    license_plate: String,
    seats: i32,
    last_lat: Option<f64>,
    last_lng: Option<f64>,
    location_updated_at: Option<At>,
    rating_count: i32,
    rating_total: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    sender_id: String,
    content: String,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trip {
    id: String,
    status: String,
    ride_class: String,
    pickup_label: String,
    pickup_lat: f64,
    pickup_lng: f64,
    dropoff_label: String,
    dropoff_lat: f64,
    dropoff_lng: f64,
    distance_meters: Option<i32>,
    duration_seconds: Option<i32>,
    estimated_fare_cents: i32,
    tip_cents: i32,
    requested_at: At,
    accepted_at: Option<At>,
    completed_at: Option<At>,
    cancelled_at: Option<At>,
    rating_by_rider: Option<i32>,
    rating_by_driver: Option<i32>,
    rider: Person,
    driver: Option<Chauffeur<SyncCar>>,
    messages: Vec<Message>,
    chat_closed: bool,
}

/// `rideChatClosed`: off once the trip is not under way, or when either of the two has blocked the other.
async fn chat_closed(ctx: &Ctx, status: &str, other: Option<&str>, viewer: &str) -> Result<bool, Fail> {
    if status != "ACCEPTED" && status != "IN_PROGRESS" {
        return Ok(true);
    }
    let blocked = visible::blocked(&ctx.app, Some(viewer)).await?;
    Ok(other.is_none_or(|other| blocked.iter().any(|id| id == other)))
}

/// One trip, for its rider and its driver and nobody else.
async fn sync(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"select r.id, r.status::text, r."rideClass"::text, r."pickupLabel", r."pickupLat", r."pickupLng",
        r."dropoffLabel", r."dropoffLat", r."dropoffLng", r."distanceMeters", r."durationSeconds",
        r."estimatedFareCents", r."tipCents", r."requestedAt", r."acceptedAt", r."completedAt", r."cancelledAt",
        r."ratingByRider", r."ratingByDriver", r."riderId", r."driverId", p.id, p.name, p.handle, p.image,
        d.id, d.name, d.handle, d.image, v."vehicleMake", v."vehicleModel", v."vehicleColor", v."vehicleYear",
        v."licensePlate", v.seats, v."lastLat", v."lastLng", v."locationUpdatedAt", v."ratingCount", v."ratingTotal"
        from ride r join "user" p on p.id = r."riderId" left join "user" d on d.id = r."driverId"
        left join rideshare_driver v on v."userId" = d.id where r.id = $1"#;
    let row = ctx.db.one("rideshare.sync", sql, &[&id]).await?.ok_or_else(not_found)?;
    let rider_id: String = row.try_get(19)?;
    let driver_id: Option<String> = row.try_get(20)?;
    let is_rider = rider_id == member;
    let is_driver = driver_id.as_deref() == Some(member.as_str());
    if !is_rider && !is_driver {
        return Err(forbidden());
    }
    let status: String = row.try_get(1)?;
    let other = if is_rider { driver_id.as_deref() } else { Some(rider_id.as_str()) };
    let closed = chat_closed(&ctx, &status, other, &member).await?;
    let accepted: Option<At> = row.try_get(14)?;

    let mut car = match row.try_get::<_, Option<String>>(29)? {
        Some(vehicle_make) => Some(SyncCar {
            vehicle_make,
            vehicle_model: row.try_get(30)?,
            vehicle_color: row.try_get(31)?,
            vehicle_year: row.try_get(32)?,
            license_plate: row.try_get(33)?,
            seats: row.try_get(34)?,
            last_lat: row.try_get(35)?,
            last_lng: row.try_get(36)?,
            location_updated_at: row.try_get(37)?,
            rating_count: row.try_get(38)?,
            rating_total: row.try_get(39)?,
        }),
        None => None,
    };
    // The driver's position is one row for every trip they ever drive. Only this trip's rider sees it, only while
    // chat is open, and only a point written since this trip was accepted.
    if let Some(car) = &mut car {
        let since = matches!((car.location_updated_at, accepted), (Some(at), Some(accepted)) if at >= accepted);
        if !(is_rider && !closed && since) {
            (car.last_lat, car.last_lng, car.location_updated_at) = (None, None, None);
        }
    }
    let driver = match row.try_get::<_, Option<String>>(25)? {
        Some(id) => {
            Some(Chauffeur { id, name: row.try_get(26)?, handle: row.try_get(27)?, image: row.try_get(28)?, car })
        }
        None => None,
    };
    let sql = r#"select id, "senderId", content, "createdAt" from ride_message where "rideId" = $1
        order by "createdAt" asc limit 100"#;
    let messages = ctx.db.all("rideshare.messages", sql, &[&id]).await?;
    let messages = messages
        .iter()
        .map(|row| {
            Ok(Message {
                id: row.try_get(0)?,
                sender_id: row.try_get(1)?,
                content: row.try_get(2)?,
                created_at: row.try_get(3)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let ride = Trip {
        id: row.try_get(0)?,
        status,
        ride_class: row.try_get(2)?,
        pickup_label: row.try_get(3)?,
        pickup_lat: row.try_get(4)?,
        pickup_lng: row.try_get(5)?,
        dropoff_label: row.try_get(6)?,
        dropoff_lat: row.try_get(7)?,
        dropoff_lng: row.try_get(8)?,
        distance_meters: row.try_get(9)?,
        duration_seconds: row.try_get(10)?,
        estimated_fare_cents: row.try_get(11)?,
        tip_cents: row.try_get(12)?,
        requested_at: row.try_get(13)?,
        accepted_at: accepted,
        completed_at: row.try_get(15)?,
        cancelled_at: row.try_get(16)?,
        rating_by_rider: row.try_get(17)?,
        rating_by_driver: row.try_get(18)?,
        rider: Person {
            id: row.try_get(21)?,
            name: row.try_get(22)?,
            handle: row.try_get(23)?,
            image: row.try_get(24)?,
        },
        driver,
        messages,
        chat_closed: closed,
    };
    #[derive(Serialize)]
    struct Synced {
        ride: Trip,
        role: &'static str,
    }
    Reply::json(&Synced { ride, role: if is_rider { "rider" } else { "driver" } })
}

// ─── Ratings ─────────────────────────────────────────────────────────────

struct Rating(i32);

impl Input for Rating {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let rating = given.body.as_object().and_then(|_| coerced(given.body.get("rating"), 1, 5).ok());
        rating.map(Rating).ok_or_else(|| {
            let refused = Reply::code(400, "INVALID_INPUT", "Check the form and try again");
            Invalid::Saying(Box::new(refused))
        })
    }
}

async fn rate(ctx: Ctx, Rating(rating): Rating) -> Result<Reply, Fail> {
    let (member, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"select "riderId", "driverId", status::text, "ratingByRider", "ratingByDriver" from ride
        where id = $1"#;
    let row = ctx.db.one("rideshare.rating", sql, &[&id]).await?.ok_or_else(not_found)?;
    if row.try_get::<_, String>(2)? != "COMPLETED" {
        return Err(not_ready());
    }
    let rider_id: String = row.try_get(0)?;
    let driver_id: Option<String> = row.try_get(1)?;
    let is_rider = rider_id == member;
    if !is_rider && driver_id.as_deref() != Some(member.as_str()) {
        return Err(forbidden());
    }
    let now = At::now();
    let args: [&dyn Arg; 4] = [&id, &member, &rating, &now];
    if is_rider {
        if row.try_get::<_, Option<i32>>(3)?.is_some() {
            return Err(conflict());
        }
        // Compare-and-set on the unrated ride, so that requests at one moment add one rating to the driver's sum.
        let tx = ctx.db.begin().await?;
        let sql = r#"update ride set "ratingByRider" = $3, "updatedAt" = $4 where id = $1 and "riderId" = $2
            and status = 'COMPLETED' and "ratingByRider" is null returning id"#;
        if tx.all("rideshare.rateDriver", sql, &args).await?.len() != 1 {
            return Err(conflict());
        }
        if let Some(driver_id) = &driver_id {
            let sql = r#"update rideshare_driver set "ratingCount" = "ratingCount" + 1,
                "ratingTotal" = "ratingTotal" + $2, "updatedAt" = $3 where "userId" = $1 returning id"#;
            let args: [&dyn Arg; 3] = [driver_id, &rating, &now];
            // Node's `update` of a row that is not there throws, and the rating of the ride goes with it.
            if tx.all("rideshare.ratingSum", sql, &args).await?.is_empty() {
                return Err(Fail::broke("a ride's driver has no driver row"));
            }
        }
        tx.commit().await?;
    } else {
        if row.try_get::<_, Option<i32>>(4)?.is_some() {
            return Err(conflict());
        }
        let sql = r#"update ride set "ratingByDriver" = $3, "updatedAt" = $4 where id = $1 and "driverId" = $2
            and status = 'COMPLETED' and "ratingByDriver" is null returning id"#;
        if ctx.db.all("rideshare.rateRider", sql, &args).await?.len() != 1 {
            return Err(conflict());
        }
    }
    Reply::json(&Done { ok: true })
}

// ─── Earnings ────────────────────────────────────────────────────────────

/// `Math.round`.
fn round(number: f64) -> f64 {
    (number + 0.5).floor()
}

struct Payout {
    gross: f64,
    tips: f64,
    service_fee: f64,
    insurance: f64,
    earnings: f64,
}

/// `aggregatePayout`.
fn payout(gross: f64, tips: f64, trips: f64) -> Payout {
    let service_fee = round(gross * SERVICE_FEE_RATE);
    let insurance =
        (gross - service_fee).max(0.0).min((trips * INSURANCE_MIN_CENTS).max(round(gross * INSURANCE_RATE)));
    let base = (gross - service_fee - insurance).max(0.0);
    Payout { gross, tips, service_fee, insurance, earnings: base + tips }
}

/// `payoutBreakdown(fare, tip).driverEarningsCents`.
fn take_home(fare: i32, tip: i32) -> f64 {
    let fare = f64::from(fare).max(0.0);
    let service_fee = round(fare * SERVICE_FEE_RATE);
    let insurance = (fare - service_fee).max(0.0).min(INSURANCE_MIN_CENTS.max(round(fare * INSURANCE_RATE)));
    (fare - service_fee - insurance).max(0.0) + f64::from(tip).max(0.0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recent {
    id: String,
    ride_class: String,
    pickup_label: String,
    dropoff_label: String,
    distance_meters: Option<i32>,
    estimated_fare_cents: i32,
    tip_cents: i32,
    completed_at: Option<At>,
    rating_by_rider: Option<i32>,
    driver_earnings_cents: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Earnings {
    total_trips: i64,
    total_distance_meters: i64,
    gross_fares_cents: f64,
    tips_cents: f64,
    service_fee_cents: f64,
    insurance_cents: f64,
    earnings_cents: f64,
    week_trips: i64,
    week_earnings_cents: f64,
    rating_count: i32,
    rating_avg: Option<f64>,
    recent: Vec<Recent>,
}

async fn earnings(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let sql = r#"select status::text, "ratingCount", "ratingTotal" from rideshare_driver where "userId" = $1"#;
    let refused = || Ok(Reply::error(403, "You must be an approved driver."));
    let Some(driver) = ctx.db.one("rideshare.earner", sql, &[&member]).await? else { return refused() };
    if driver.try_get::<_, String>(0)? != "APPROVED" {
        return refused();
    }
    let week_ago = At::now().plus(-7 * js::DAY);
    let all_sql = r#"select count(*), sum("estimatedFareCents"), sum("tipCents"), sum("distanceMeters") from ride
        where "driverId" = $1 and status = 'COMPLETED'"#;
    let week_sql = r#"select count(*), sum("estimatedFareCents"), sum("tipCents") from ride
        where "driverId" = $1 and status = 'COMPLETED' and "completedAt" >= $2"#;
    let recent_sql = r#"select id, "rideClass"::text, "pickupLabel", "dropoffLabel", "distanceMeters",
        "estimatedFareCents", "tipCents", "completedAt", "ratingByRider" from ride
        where "driverId" = $1 and status = 'COMPLETED' order by "completedAt" desc, id asc limit 5"#;
    let week_args: [&dyn Arg; 2] = [&member, &week_ago];
    let all_args: [&dyn Arg; 1] = [&member];
    let (all, week, recent) = tokio::try_join!(
        ctx.db.one("rideshare.total", all_sql, &all_args),
        ctx.db.one("rideshare.week", week_sql, &week_args),
        ctx.db.all("rideshare.recent", recent_sql, &all_args),
    )?;
    let (all, week) = all.zip(week).ok_or_else(|| Fail::broke("no sums"))?;
    let sum = |row: &Row, at: usize| row.try_get::<_, Option<i64>>(at).map(|sum| sum.unwrap_or(0));
    let total_trips: i64 = all.try_get(0)?;
    let week_trips: i64 = week.try_get(0)?;
    let ever = payout(sum(&all, 1)? as f64, sum(&all, 2)? as f64, total_trips as f64);
    let lately = payout(sum(&week, 1)? as f64, sum(&week, 2)? as f64, week_trips as f64);
    let rating_count: i32 = driver.try_get(1)?;
    let recent = recent
        .iter()
        .map(|row| {
            let (fare, tip): (i32, i32) = (row.try_get(5)?, row.try_get(6)?);
            Ok(Recent {
                id: row.try_get(0)?,
                ride_class: row.try_get(1)?,
                pickup_label: row.try_get(2)?,
                dropoff_label: row.try_get(3)?,
                distance_meters: row.try_get(4)?,
                estimated_fare_cents: fare,
                tip_cents: tip,
                completed_at: row.try_get(7)?,
                rating_by_rider: row.try_get(8)?,
                driver_earnings_cents: take_home(fare, tip),
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Reply::json(&Earnings {
        total_trips,
        total_distance_meters: sum(&all, 3)?,
        gross_fares_cents: ever.gross,
        tips_cents: ever.tips,
        service_fee_cents: ever.service_fee,
        insurance_cents: ever.insurance,
        earnings_cents: ever.earnings,
        week_trips,
        week_earnings_cents: lately.earnings,
        rating_count,
        rating_avg: average(driver.try_get(2)?, rating_count),
        recent,
    })
}
