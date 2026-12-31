//! The contract board of Velum2099 (`lib/velum2099`): delivery routes and the record of each. No coins ride on it.

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/velum2099/contracts", board).limit(READ),
        endpoint(Method::POST, "/api/velum2099/contracts", submit).limit(WRITE),
    ]
}

/// `CHUNK_SIZE`, `MAX_SPEED`, `ARRIVE_SLACK`, `WORLD_LIMIT` and `MAX_LEG` of `lib/velum2099/contracts.ts`.
const CHUNK: i64 = 60;
const MAX_SPEED: f64 = 55.0;
const SLACK: f64 = 20.0;
const WORLD: i64 = 60_000;
const MAX_LEG: f64 = 900.0;

#[derive(Clone, Copy)]
struct Route {
    pickup_x: i32,
    pickup_z: i32,
    drop_x: i32,
    drop_z: i32,
}

/// `Math.hypot` of two, as V8 adds it up: the last bit decides a run that is exactly as fast as can be.
fn hypot(x: f64, z: f64) -> f64 {
    let max = x.abs().max(z.abs());
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0_f64, 0.0_f64);
    for value in [x, z] {
        let n = value.abs() / max;
        let summand = n * n - compensation;
        let next = sum + summand;
        compensation = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}

/// `routeIsPlayable` and `minSeconds`.
fn plausible(route: Route, seconds: f64) -> bool {
    let length = hypot(f64::from(route.drop_x - route.pickup_x), f64::from(route.drop_z - route.pickup_z));
    let least = (length - SLACK).max(0.0) / MAX_SPEED;
    length >= CHUNK as f64 && length <= MAX_LEG && seconds >= least
}

/// `submitContractSchema`.
struct Submitted {
    route: Route,
    seconds: f64,
}

impl Input for Submitted {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let coordinate = |name: &str| {
            let value = fields.must(name, valid::integer(-WORLD..=WORLD))?;
            if value % CHUNK == 0 { Ok(value as i32) } else { Err(valid::No) }
        };
        let route = Route {
            pickup_x: coordinate("pickupX")?,
            pickup_z: coordinate("pickupZ")?,
            drop_x: coordinate("dropX")?,
            drop_z: coordinate("dropZ")?,
        };
        let seconds =
            fields.must("seconds", |value| value.as_f64().filter(|n| (5.0..=900.0).contains(n)).ok_or(valid::No))?;
        Ok(Submitted { route, seconds })
    }
}

#[derive(Serialize)]
struct Holder {
    name: Option<String>,
    username: Option<String>,
}

/// `ContractView`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contract {
    id: String,
    pickup_x: i32,
    pickup_z: i32,
    drop_x: i32,
    drop_z: i32,
    best_seconds: f64,
    runs: i32,
    holder: Option<Holder>,
    mine: bool,
    record_set_at: At,
}

const SELECT: &str = r#"select c.id, c."pickupX", c."pickupZ", c."dropX", c."dropZ", c."bestCentis", c.runs,
    c."holderId", c."recordSetAt", u.id, coalesce(p."displayName", u.name), u.username
    from velum_contract c left join "user" u on u.id = c."holderId" left join user_profile p on p."userId" = u.id"#;

fn view(row: &Row, viewer: &str) -> Result<Contract, Fail> {
    let holder = match row.try_get::<_, Option<String>>(9)? {
        Some(_) => Some(Holder { name: row.try_get(10)?, username: row.try_get(11)? }),
        None => None,
    };
    Ok(Contract {
        id: row.try_get(0)?,
        pickup_x: row.try_get(1)?,
        pickup_z: row.try_get(2)?,
        drop_x: row.try_get(3)?,
        drop_z: row.try_get(4)?,
        best_seconds: f64::from(row.try_get::<_, i32>(5)?) / 100.0,
        runs: row.try_get(6)?,
        holder,
        mine: row.try_get::<_, Option<String>>(7)?.as_deref() == Some(viewer),
        record_set_at: row.try_get(8)?,
    })
}

#[derive(Serialize)]
struct Board {
    contracts: Vec<Contract>,
}

async fn board(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone()).unwrap_or_default();
    let sql = format!(r#"{SELECT} order by c."recordSetAt" desc, c.id asc limit 30"#);
    let rows = ctx.db.all("velumContract.board", &sql, &[]).await?;
    let contracts = rows.iter().map(|row| view(row, &viewer)).collect::<Result<_, _>>()?;
    Ok(Reply::json(&Board { contracts })?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Done {
    result: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous_seconds: Option<f64>,
    contract: Contract,
}

async fn find(ctx: &Ctx, route: Route) -> Result<Option<(String, i32)>, Fail> {
    let sql = r#"select id, "bestCentis" from velum_contract
        where "pickupX" = $1 and "pickupZ" = $2 and "dropX" = $3 and "dropZ" = $4"#;
    let args: [&dyn crate::db::Arg; 4] = [&route.pickup_x, &route.pickup_z, &route.drop_x, &route.drop_z];
    let row = ctx.db.one("velumContract.route", sql, &args).await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

async fn shown(ctx: &Ctx, id: &str, viewer: &str) -> Result<Contract, Fail> {
    let sql = format!("{SELECT} where c.id = $1");
    let row = ctx.db.one("velumContract.byId", &sql, &[&id]).await?;
    view(&row.ok_or_else(|| Fail::broke("the contract is gone"))?, viewer)
}

async fn submit(ctx: Ctx, Submitted { route, seconds }: Submitted) -> Result<Reply, Fail> {
    let user = ctx.member().map(|user| user.id.clone()).ok_or_else(|| Fail::broke("no member"))?;
    if !plausible(route, seconds) {
        return Ok(Reply::error(422, "implausible-run"));
    }
    // `Math.round`.
    let centis = (seconds * 100.0 + 0.5).floor() as i32;

    let existing = find(&ctx, route).await?;
    if existing.is_none() {
        let sql = r#"insert into velum_contract
            (id, "pickupX", "pickupZ", "dropX", "dropZ", "creatorId", "holderId", "bestCentis")
            values ($1, $2, $3, $4, $5, $6, $6, $7)"#;
        let new = id::cuid();
        let args: [&dyn crate::db::Arg; 7] =
            [&new, &route.pickup_x, &route.pickup_z, &route.drop_x, &route.drop_z, &user, &centis];
        // Lost to another who posted the same route: an attempt on the record they set.
        if ctx.db.all("velumContract.create", sql, &args).await.is_ok() {
            let contract = shown(&ctx, &new, &user).await?;
            let mut reply = Reply::json(&Done { result: "posted", previous_seconds: None, contract })?;
            reply.status = http::StatusCode::CREATED;
            return Ok(reply);
        }
    }
    let target = match existing {
        Some(found) => Some(found),
        None => find(&ctx, route).await?,
    };
    let Some((id, best)) = target else { return Ok(Reply::error(409, "conflict")) };

    // Only a strictly faster time takes the record, and of two at once only one does.
    let sql = r#"update velum_contract set "bestCentis" = $2, "holderId" = $3, "recordSetAt" = $4, runs = runs + 1
        where id = $1 and "bestCentis" > $2 returning 1"#;
    let won = !ctx.db.all("velumContract.record", sql, &[&id, &centis, &user, &At::now()]).await?.is_empty();
    if !won {
        let sql = "update velum_contract set runs = runs + 1 where id = $1 returning 1";
        if ctx.db.all("velumContract.run", sql, &[&id]).await?.is_empty() {
            return Err(Fail::broke("the contract is gone"));
        }
    }
    let contract = shown(&ctx, &id, &user).await?;
    let result = if won { "record" } else { "slower" };
    Reply::json(&Done { result, previous_seconds: Some(f64::from(best) / 100.0), contract })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(drop_x: i32, drop_z: i32) -> Route {
        Route { pickup_x: 0, pickup_z: 0, drop_x, drop_z }
    }

    #[test]
    fn a_leg_has_a_length_and_a_fastest_time() {
        assert_eq!(hypot(540.0, 720.0), 900.0);
        assert!(plausible(to(540, 720), 16.0) && !plausible(to(540, 720), 15.9));
        assert!(plausible(to(60, 0), 5.0) && !plausible(to(0, 0), 5.0) && !plausible(to(960, 0), 60.0));
    }
}
