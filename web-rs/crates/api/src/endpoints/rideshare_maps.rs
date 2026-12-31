//! The map questions of a ride (`lib/rideshare/api/rideshare.{geocode,reverse,directions}.server.ts`,
//! `lib/rideshare/osm.server.ts`): OpenStreetMap's Nominatim and OSRM, at the places the site names.

use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, header};
use http_body_util::Full;
use serde::Serialize;
use url::Url;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json as Value};
use crate::limit::Limit;
use crate::outbound;
use crate::reply::Reply;

const AGENT: &str = "RMHRideshare/1.0 (https://rmhstudios.com; rideshare@rmhstudios.com)";
const PATIENCE: Duration = Duration::from_secs(8);
const GEOCODE: Limit = Limit::new("rideshare-geocode", 30.0, 60_000);
const REVERSE: Limit = Limit::new("rideshare-reverse", 30.0, 60_000);
const DIRECTIONS: Limit = Limit::new("rideshare-directions", 40.0, 60_000);
/// `fareMultiplier` of each of `RIDE_CLASSES`.
const MULTIPLIERS: [(&str, f64); 7] = [
    ("RMH_X", 1.0),
    ("RMH_BIKE", 0.55),
    ("RMH_XL", 1.6),
    ("RMH_COMFORT", 1.3),
    ("RMH_GREEN", 1.15),
    ("RMH_BLACK", 2.4),
    ("RMH_HELI", 12.0),
];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rideshare/geocode", geocode),
        endpoint(Method::GET, "/api/rideshare/reverse", reverse),
        endpoint(Method::GET, "/api/rideshare/directions", directions),
    ]
}

/// The routes' own count, in this process, and their own words.
fn too_often(ctx: &Ctx, limit: &Limit, why: &str) -> Option<Reply> {
    let refused = ctx.limiter.check_here(limit, &ctx.ip())?;
    let mut reply = Reply::error(429, why);
    if let Some(wait) = refused.headers.get(header::RETRY_AFTER) {
        reply.headers.insert(header::RETRY_AFTER, wait.clone());
    }
    Some(reply)
}

fn number(value: f64) -> String {
    ryu_js::Buffer::new().format(value).to_owned()
}

/// `new URL(path, base)` with these parameters, asked as Node asks: the answer's JSON, or nothing for any failure.
async fn ask(variable: &str, usual: &str, path: &str, query: &[(&str, &str)]) -> Result<Value, Fail> {
    let base = std::env::var(variable).ok().filter(|base| !base.is_empty()).unwrap_or_else(|| usual.to_owned());
    let mut url = Url::parse(&base).and_then(|base| base.join(path)).map_err(Fail::broke)?;
    url.query_pairs_mut().extend_pairs(query);
    let request = Request::get(url.as_str())
        .header(header::USER_AGENT, AGENT)
        .header(header::ACCEPT, "application/json")
        .body(Full::new(Bytes::new()))
        .map_err(Fail::broke)?;
    let response = outbound::send(request, PATIENCE).await?;
    if !response.status().is_success() {
        return Err(Fail::broke(format!("{variable} answered {}", response.status())));
    }
    let body = outbound::read(response.into_body(), 8 << 20, PATIENCE).await?;
    Value::parse(&body).ok_or_else(|| Fail::broke("no JSON"))
}

fn nominatim(path: &str, query: &[(&str, &str)]) -> impl Future<Output = Result<Value, Fail>> {
    ask("OSM_NOMINATIM_URL", "https://nominatim.openstreetmap.org", path, query)
}

fn unavailable(what: &str, why: Fail, said: &str) -> Reply {
    eprintln!("[api] rideshare {what}: {why:?}");
    Reply::error(502, said)
}

#[derive(Serialize)]
struct Found {
    label: String,
    lat: f64,
    lng: f64,
}

#[derive(Serialize)]
struct Results {
    results: Vec<Found>,
}

async fn geocode(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if let Some(refused) = too_often(&ctx, &GEOCODE, "Too many searches. Please slow down.") {
        return Ok(refused);
    }
    let q = js::trim(ctx.query.first("q").unwrap_or_default());
    if js::len(q) < 3 {
        return Reply::json(&Results { results: Vec::new() });
    }
    let query = [("q", q), ("format", "jsonv2"), ("addressdetails", "0"), ("limit", "5")];
    let said = "Location search is unavailable right now.";
    let data = match nominatim("/search", &query).await {
        Ok(data) => data,
        Err(why) => return Ok(unavailable("geocode", why, said)),
    };
    let Some(items) = data.as_array() else {
        return Ok(unavailable("geocode", Fail::broke("no list"), said));
    };
    let results = items
        .iter()
        .filter_map(|item| {
            let text = |name: &str| item.get(name).and_then(Value::as_str).unwrap_or_default();
            let at = |name: &str| Some(text(name)).filter(|text| !text.is_empty()).map_or(f64::NAN, js::number);
            let found = Found { label: text("display_name").to_owned(), lat: at("lat"), lng: at("lon") };
            (!found.label.is_empty() && found.lat.is_finite() && found.lng.is_finite()).then_some(found)
        })
        .collect();
    Reply::json(&Results { results })
}

/// `Number(params.get(name))`: nothing said is zero.
fn coordinate(ctx: &Ctx, name: &str) -> f64 {
    ctx.query.first(name).map_or(0.0, js::number)
}

/// `isValidLatLng`.
fn valid((lat, lng): (f64, f64)) -> bool {
    lat.is_finite() && lng.is_finite() && (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lng)
}

#[derive(Serialize)]
struct Address {
    label: String,
    lat: f64,
    lng: f64,
}

async fn reverse(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if let Some(refused) = too_often(&ctx, &REVERSE, "Too many requests. Please slow down.") {
        return Ok(refused);
    }
    let (lat, lng) = (coordinate(&ctx, "lat"), coordinate(&ctx, "lng"));
    if !valid((lat, lng)) {
        return Ok(Reply::error(400, "Invalid coordinates"));
    }
    let (north, east) = (number(lat), number(lng));
    let query = [("lat", north.as_str()), ("lon", east.as_str()), ("format", "jsonv2"), ("zoom", "18")];
    let data = match nominatim("/reverse", &query).await {
        Ok(data) => data,
        Err(why) => return Ok(unavailable("reverse", why, "Location lookup is unavailable right now.")),
    };
    let label = data.get("display_name").and_then(Value::as_str).filter(|label| !label.is_empty());
    let Some(label) = label else {
        return Ok(Reply::error(404, "Could not find an address here."));
    };
    Reply::json(&Address { label: label.to_owned(), lat, lng })
}

fn haversine(from: (f64, f64), to: (f64, f64)) -> f64 {
    let radians = |degrees: f64| degrees * std::f64::consts::PI / 180.0;
    let (north, east) = (radians(to.0 - from.0), radians(to.1 - from.1));
    let (a, b) = (radians(from.0), radians(to.0));
    let squared = |x: f64| x * x;
    let h = squared(libm::sin(north / 2.0)) + libm::cos(a) * libm::cos(b) * squared(libm::sin(east / 2.0));
    2.0 * 6_371_000.0 * libm::asin(h.sqrt().min(1.0))
}

/// `Math.round`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Route {
    distance_meters: f64,
    duration_seconds: f64,
    precise: bool,
    geometry: Option<Vec<Value>>,
    fare_cents: Option<f64>,
}

/// `decimate`: at most 400 points of a line.
fn thinned(points: &[Value]) -> Vec<Value> {
    const MOST: usize = 400;
    if points.len() <= MOST {
        return points.to_vec();
    }
    let step = (points.len() - 1) as f64 / (MOST - 1) as f64;
    (0..MOST).map(|i| points[round(i as f64 * step) as usize].clone()).collect()
}

/// What OSRM says, or nothing where `routeEstimate` falls back to the straight line.
async fn driven(from: (f64, f64), to: (f64, f64)) -> Option<(f64, f64, Option<Vec<Value>>)> {
    let [a, b, c, d] = [from.1, from.0, to.1, to.0].map(number);
    let path = format!("/route/v1/driving/{a},{b};{c},{d}");
    let query = [("overview", "full"), ("geometries", "geojson"), ("alternatives", "false")];
    let data = ask("OSM_OSRM_URL", "https://router.project-osrm.org", &path, &query).await.ok()?;
    let route = data.get("routes")?.as_array()?.first()?;
    let (distance, duration) = (route.get("distance")?.as_f64()?, route.get("duration")?.as_f64()?);
    let line = route.get("geometry").and_then(|geometry| geometry.get("coordinates")).and_then(Value::as_array);
    Some((round(distance), round(duration), line.filter(|line| line.len() > 1).map(thinned)))
}

async fn directions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if let Some(refused) = too_often(&ctx, &DIRECTIONS, "Too many requests. Please slow down.") {
        return Ok(refused);
    }
    let from = (coordinate(&ctx, "fromLat"), coordinate(&ctx, "fromLng"));
    let to = (coordinate(&ctx, "toLat"), coordinate(&ctx, "toLng"));
    if !valid(from) || !valid(to) {
        return Ok(Reply::error(400, "Invalid coordinates"));
    }
    let class = ctx.query.first("class").and_then(|class| MULTIPLIERS.iter().find(|(id, _)| *id == class));
    let (distance_meters, duration_seconds, precise, geometry) = match driven(from, to).await {
        Some((distance, duration, geometry)) => (distance, duration, true, geometry),
        None => {
            let distance = round(haversine(from, to) * 1.25);
            (distance, round(distance / 1000.0 / 30.0 * 3600.0), false, None)
        }
    };
    // `estimateFareCents`, with no time.
    let fare_cents = class.map(|(_, times)| round((250.0 + 120.0 * (distance_meters / 1000.0)) * times).max(400.0));
    Reply::json(&Route { distance_meters, duration_seconds, precise, geometry, fare_cents })
}
