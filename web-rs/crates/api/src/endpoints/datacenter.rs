//! The load of RMH Datacenter and the compute it sells (`lib/datacenter`). The packs and their prices are the build's.

use http::Method;
use serde::{Deserialize, Serialize};

use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::ledger::{self, Entry, Paid};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/datacenter/compute", load)
            .for_whom(Who::Anybody)
            .limit(READ)
            .cached(Cached::private(30)),
        endpoint(Method::POST, "/api/datacenter/compute", buy).limit(WRITE),
    ]
}

/// `ComputePack`.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub coins: i64,
    pub ai_micros: i32,
    pub image_gens: i32,
    pub library_slots: i32,
}

#[derive(Serialize)]
struct Meter {
    id: &'static str,
    used: i64,
    capacity: i64,
    utilisation: f64,
}

fn meter(id: &'static str, used: i64, capacity: i64) -> Meter {
    let utilisation = if capacity <= 0 { 0.0 } else { (used as f64 / capacity as f64).clamp(0.0, 1.0) };
    Meter { id, used, capacity, utilisation }
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Holdings {
    packs: usize,
    ai_micros: i64,
    image_gens: i64,
    library_slots: i64,
}

const HELD: &str = r#"select "aiMicros", "imageGens", "librarySlots" from compute_grant
    where "userId" = $1 and month = $2"#;

fn holdings(rows: &[tokio_postgres::Row]) -> Result<Holdings, Fail> {
    let mut held = Holdings { packs: rows.len(), ..Holdings::default() };
    for row in rows {
        held.ai_micros += i64::from(row.try_get::<_, i32>(0)?);
        held.image_gens += i64::from(row.try_get::<_, i32>(1)?);
        held.library_slots += i64::from(row.try_get::<_, i32>(2)?);
    }
    Ok(held)
}

/// `monthKey`, and the one after it.
fn months(now: At) -> (String, String) {
    let (year, month, _) = now.date();
    let next = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (format!("{year}-{month:02}"), format!("{}-{:02}", next.0, next.1))
}

/// `readLoad`.
async fn meters(ctx: &Ctx) -> Result<[Meter; 3], Fail> {
    let (month, next) = months(At::now());
    let start = At::parse(&format!("{month}-01")).ok_or_else(|| Fail::broke("no such month"))?;
    let spent = async {
        let sql = r#"select coalesce(sum("costMicros"), 0)::bigint from ai_usage where "createdAt" >= $1"#;
        ctx.db.one("aiUsage.month", sql, &[&start]).await
    };
    let images = async {
        let sql = "select coalesce(sum(count), 0)::bigint from image_gen_budget where day >= $1 and day < $2";
        ctx.db.one("imageGenBudget.month", sql, &[&month, &next]).await
    };
    let pages = async { ctx.db.one("vibePage.count", "select count(*) from vibe_page", &[]).await };
    let granted = async {
        let sql = r#"select coalesce(sum("aiMicros"), 0)::bigint from compute_grant where month = $1"#;
        ctx.db.one("computeGrant.month", sql, &[&month]).await
    };
    let (spent, images, pages, granted) = tokio::try_join!(spent, images, pages, granted)?;
    let number = |row: Option<tokio_postgres::Row>| -> Result<i64, Fail> {
        Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
    };
    Ok([
        meter("compute", number(spent)?, 200_000_000 + number(granted)?),
        meter("render", number(images)?, 50_000),
        meter("hosting", number(pages)?, 25_000),
    ])
}

#[derive(Serialize)]
struct Load<'a> {
    meters: [Meter; 3],
    packs: &'a [Pack],
    mine: Option<Holdings>,
}

async fn load(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if ctx.build.compute_packs.is_empty() {
        return Err(Fail::Node);
    }
    let meters = meters(&ctx).await?;
    let mine = match ctx.member() {
        Some(user) => {
            let (month, _) = months(At::now());
            Some(holdings(&ctx.db.all("computeGrant.mine", HELD, &[&user.id, &month]).await?)?)
        }
        None => None,
    };
    Reply::json(&Load { meters, packs: &ctx.build.compute_packs, mine })
}

/// `buySchema`.
struct Buy(String);

impl Input for Buy {
    const BODY: bool = true;

    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Buy(fields.must("packId", valid::text(1..=24))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Bought {
    mine: Holdings,
}

/// `buyPack`: the coins and the compute move together, one buyer at a time.
async fn buy(ctx: Ctx, Buy(pack): Buy) -> Result<Reply, Fail> {
    let user = ctx.member().map(|user| user.id.clone()).ok_or_else(|| Fail::broke("no member"))?;
    let now = At::now();
    let Some(pack) = ctx.build.compute_packs.iter().find(|known| known.id == pack) else {
        return Err(Fail::thrown(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    };
    let most = ctx.build.most_compute_packs;
    let (month, _) = months(now);

    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("computeGrant.lock", lock, &[&format!("compute-pack:{user}")]).await?;
    let sql = r#"select count(*) from compute_grant where "userId" = $1 and month = $2"#;
    let held = tx.one("computeGrant.count", sql, &[&user, &month]).await?;
    let held: i64 = held.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if held >= most {
        return Err(full(most)?);
    }

    let note = format!("RMH Datacenter — {}", pack.name);
    let key = format!("compute:{user}:{}:{}", pack.id, now.0.div_euclid(60_000));
    let entry = Entry {
        kind: "PURCHASE",
        note: Some(&note),
        entity_type: Some("compute-pack"),
        entity_id: Some(&pack.id),
        key: Some(&key),
    };
    match ledger::debit(&tx, &user, pack.coins, &entry, false).await? {
        // The same purchase sent twice: what is held already, and no second grant.
        Paid::Replayed => {}
        // Node's ledger throws here, and nothing of its wrapper knows that error.
        Paid::Not => return Err(Fail::broke("INSUFFICIENT_COINS")),
        Paid::Done => {
            let sql = r#"insert into compute_grant
                (id, "userId", month, "aiMicros", "imageGens", "librarySlots", "coinsPaid")
                values ($1, $2, $3, $4, $5, $6, $7)"#;
            let coins = i32::try_from(pack.coins).map_err(Fail::broke)?;
            tx.all(
                "computeGrant.create",
                sql,
                &[&id::cuid(), &user, &month, &pack.ai_micros, &pack.image_gens, &pack.library_slots, &coins],
            )
            .await?;
        }
    }
    let mine = holdings(&tx.all("computeGrant.held", HELD, &[&user, &month]).await?)?;
    tx.commit().await?;
    Reply::json(&Bought { mine })
}

/// `new AppError('QUOTA_EXCEEDED', { limit })`.
fn full(limit: i64) -> Result<Fail, Fail> {
    #[derive(Serialize)]
    struct Detail {
        limit: i64,
    }
    #[derive(Serialize)]
    struct Body {
        error: &'static str,
        code: &'static str,
        detail: Detail,
    }
    let body = Body { error: "You're out of storage", code: "QUOTA_EXCEEDED", detail: Detail { limit } };
    let mut reply = Reply::json(&body)?;
    reply.status = http::StatusCode::PAYLOAD_TOO_LARGE;
    Ok(Fail::Thrown(Box::new(reply)))
}
