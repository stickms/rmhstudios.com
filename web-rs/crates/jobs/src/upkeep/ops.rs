//! `communities.modlog-prune` (`pruneModLog`), `ops.cohort-retention` (`lib/ops/cohorts.server.ts`) and
//! `ops.deepseek-balance` (`runDeepseekBalanceJob`).

use std::time::Duration;

use serde_json::Value;
use site_api::fail::Fail;
use site_api::js::{self, At, DAY};
use site_api::{id, outbound};

use crate::Ctx;

/// `MOD_LOG_RETENTION_DAYS`, `MOD_LOG_PRUNE_BATCH`.
const MOD_LOG_MS: i64 = 365 * DAY;
const MOD_LOG_BATCH: i64 = 1000;
/// `COHORT_WEEKS`.
const COHORT_WEEKS: i64 = 12;
/// `DEEPSEEK_RETENTION_DAYS`, `DEEPSEEK_FETCH_TIMEOUT_MS`, and the most of an answer that is read.
const BALANCE_MS: i64 = 400 * DAY;
const PATIENCE: Duration = Duration::from_secs(10);
const MOST: usize = 64 * 1024;

pub async fn modlog(ctx: &Ctx) -> Result<(), Fail> {
    let before = ctx.now.plus(-MOD_LOG_MS);
    loop {
        let gone = ctx
            .db
            .all(
                "jobs.modlog",
                r#"delete from community_mod_action where id in
                     (select id from community_mod_action where "createdAt" < $1 order by id limit $2)
                   returning 1"#,
                &[&before, &MOD_LOG_BATCH],
            )
            .await?;
        if (gone.len() as i64) < MOD_LOG_BATCH || *ctx.stopping.borrow() {
            return Ok(());
        }
    }
}

/// Weekly signup cohorts by how many weeks later they were active, rewritten for the window. As in Node, rows of the
/// week the window starts in the middle of are not deleted first.
pub async fn cohorts(ctx: &Ctx) -> Result<(), Fail> {
    let start = At((ctx.now.0.div_euclid(DAY) - COHORT_WEEKS * 7) * DAY);
    let tx = ctx.db.begin().await?;
    // The joins can outrun the pool's limit on a statement (Node lifts it here too).
    tx.all("jobs.cohorts.limit", "set local statement_timeout = 120000", &[]).await?;
    tx.all(
        "jobs.cohorts.clear",
        r#"delete from cohort_retention where "cohortWeek" >= $1::timestamp::date"#,
        &[&start],
    )
    .await?;
    tx.all(
        "jobs.cohorts.write",
        r#"with u as (
             select id, date_trunc('week', "createdAt") as cw from "user" where "createdAt" >= $1 and "isBot" = false
           ), sizes as (select cw, count(*) as size from u group by 1),
           act as (
             select "userId", "at" as ts from activity where "at" >= $1
             union all select "userId", "createdAt" from session where "createdAt" >= $1
           ), active as (
             select u.cw, floor(extract(epoch from (date_trunc('week', act.ts) - u.cw)) / 604800)::int as wk,
                    count(distinct u.id) as n
             from u join act on act."userId" = u.id and act.ts >= u.cw group by 1, 2
           )
           insert into cohort_retention ("cohortWeek", "weeksLater", "cohortSize", active, "computedAt")
           select s.cw::date, w, s.size::int, coalesce(a.n, 0)::int, $2
           from sizes s
           cross join lateral generate_series(
             0, least(floor(extract(epoch from ($2::timestamp - s.cw)) / 604800)::int, $3::int)) as w
           left join active a on a.cw = s.cw and a.wk = w"#,
        &[&start, &ctx.now, &(COHORT_WEEKS as i32)],
    )
    .await?;
    tx.commit().await
}

struct Balance {
    currency: String,
    total: f64,
    granted: f64,
    topped_up: f64,
}

/// What `fetchDeepseekBalance` takes: else a word for the log, never the key or the answer.
fn balances(body: &[u8]) -> Option<(bool, Vec<Balance>)> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let available = answer.get("is_available")?.as_bool()?;
    let amount = |of: &Value, field: &str| {
        let text = js::trim(of.get(field)?.as_str()?);
        let number = js::number(text);
        (!text.is_empty() && number.is_finite()).then_some(number)
    };
    let rows = answer.get("balance_infos")?.as_array()?.iter().map(|of| {
        let currency = of.get("currency")?.as_str()?;
        (1..=8).contains(&js::len(currency)).then_some(())?;
        Some(Balance {
            currency: currency.to_owned(),
            total: amount(of, "total_balance")?,
            granted: amount(of, "granted_balance")?,
            topped_up: amount(of, "topped_up_balance")?,
        })
    });
    Some((available, rows.collect::<Option<Vec<_>>>()?))
}

/// One row per currency and hour, the latest reading kept.
async fn record(ctx: &Ctx, key: &str) -> Result<(), String> {
    let set = std::env::var("DEEPSEEK_BASE_URL").ok();
    let base = set.as_deref().map(js::trim).filter(|base| !base.is_empty()).unwrap_or("https://api.deepseek.com");
    let base = base.trim_end_matches('/');
    let url = format!("{}/user/balance", base.strip_suffix("/v1").unwrap_or(base));
    let (status, body) = outbound::get_json(&url, &format!("Bearer {key}"), MOST, PATIENCE)
        .await
        .map_err(|_| "unreachable".to_owned())?;
    if !(200..300).contains(&status) {
        return Err(format!("http_{status}"));
    }
    let (available, rows) = balances(&body).ok_or("invalid_response")?;
    let hour = At(ctx.now.0.div_euclid(3_600_000) * 3_600_000);
    for row in rows {
        ctx.db
            .all(
                "jobs.deepseek.keep",
                r#"insert into deepseek_balance_snapshot
                     (id, "createdAt", "hourBucket", currency, "isAvailable",
                      "totalBalance", "grantedBalance", "toppedUpBalance", source)
                   values ($1, $2, $3, $4, $5, $6::text::numeric, $7::text::numeric, $8::text::numeric, 'cron')
                   on conflict (currency, "hourBucket", source) do update set
                     "createdAt" = excluded."createdAt", "isAvailable" = excluded."isAvailable",
                     "totalBalance" = excluded."totalBalance", "grantedBalance" = excluded."grantedBalance",
                     "toppedUpBalance" = excluded."toppedUpBalance""#,
                &[
                    &id::cuid(),
                    &ctx.now,
                    &hour,
                    &row.currency,
                    &available,
                    &row.total.to_string(),
                    &row.granted.to_string(),
                    &row.topped_up.to_string(),
                ],
            )
            .await
            .map_err(|_| "unexpected".to_owned())?;
    }
    Ok(())
}

/// Without a key, nothing at all. A failed reading is said, and old rows are still pruned.
pub async fn deepseek(ctx: &Ctx) -> Result<(), Fail> {
    let set = std::env::var("DEEPSEEK_API_KEY").unwrap_or_default();
    let key = js::trim(&set);
    if key.is_empty() {
        return Ok(());
    }
    if let Err(code) = record(ctx, key).await {
        eprintln!("[jobs] deepseek-balance: fetch failed: {code}");
    }
    ctx.db
        .all(
            "jobs.deepseek.prune",
            r#"delete from deepseek_balance_snapshot where "createdAt" < $1"#,
            &[&ctx.now.plus(-BALANCE_MS)],
        )
        .await?;
    Ok(())
}
