//! `features/doctrine/engine/jobs.server.ts`: the Sahur sessions and the weekly decay.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use site_api::fail::Fail;
use site_api::id;
use site_api::js::DAY;

use crate::Ctx;

const SAHUR_HOUR: i32 = 3;
const ZONES_KEPT: Duration = Duration::from_secs(10 * 60);

/// The members' time zones, read again after ten minutes: it is a `distinct` over all of them.
static ZONES: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);

async fn zones(ctx: &Ctx) -> Result<Vec<String>, Fail> {
    if let Ok(kept) = ZONES.lock()
        && let Some((_, list)) = kept.as_ref().filter(|(at, _)| at.elapsed() < ZONES_KEPT)
    {
        return Ok(list.clone());
    }
    let list: Vec<String> = ctx
        .db
        .all(
            "jobs.doctrine.zones",
            r#"select distinct "doctrineTimezone" from "user" where "doctrineTimezone" is not null"#,
            &[],
        )
        .await?
        .iter()
        .map(|row| row.try_get(0))
        .collect::<Result<_, _>>()?;
    if let Ok(mut kept) = ZONES.lock() {
        *kept = Some((Instant::now(), list.clone()));
    }
    Ok(list)
}

/// Opens today's session for every time zone where it is between 3 and 4 in the night. A name the database does not
/// know opens none.
pub async fn sahur(ctx: &Ctx) -> Result<(), Fail> {
    let (year, month, day) = ctx.now.date();
    let today = format!("{year:04}-{month:02}-{day:02}");
    let zones = zones(ctx).await?;
    // Names by the time zone database, and offsets (`+05:30`), whose sign Postgres would read the other way about.
    let due = ctx
        .db
        .all(
            "jobs.doctrine.due",
            r#"select z from unnest($1::text[]) z, lateral (
                 select coalesce(
                   (select $2::timestamp at time zone 'UTC' at time zone n.name from pg_timezone_names n
                    where lower(n.name) = lower(z) and n.name not like 'posix/%' and n.name not like 'right/%' limit 1),
                   case when z ~ '^[+-]([01][0-9]|2[0-3])(:?[0-5][0-9])?$' then $2::timestamp
                     + (case left(z, 1) when '-' then -1 else 1 end) * make_interval(
                       hours => substr(z, 2, 2)::int, mins => coalesce(nullif(right(replace(substr(z, 4), ':', ''), 2), ''), '0')::int)
                   end) as here) t
               where extract(hour from t.here) = $3"#,
            &[&zones, &ctx.now, &SAHUR_HOUR],
        )
        .await?;
    for row in due {
        let zone: String = row.try_get(0)?;
        ctx.db
            .all(
                "jobs.doctrine.open",
                r#"insert into doctrine_sahur_session (id, "dateKey", timezone)
                   select $1, $2, $3 where not exists
                     (select 1 from doctrine_sahur_session where "dateKey" = $2 and timezone = $3)
                   on conflict do nothing"#,
                &[&id::cuid(), &today, &zone],
            )
            .await?;
    }
    Ok(())
}

const DECAY_REASON: &str = "Weekly inactivity decay (-5%)";

/// Takes 5% off whoever has not played for a week, once in a week of the calendar, with a ledger row each.
pub async fn decay(ctx: &Ctx) -> Result<(), Fail> {
    let not_yet = r#"not exists (select 1 from doctrine_reputation_ledger l
        where l."reputationId" = r.id and l.action = 'WEEKLY_DECAY' and l."createdAt" >= date_trunc('week', now()))"#;
    let tx = ctx.db.begin().await?;
    // The total must still be the one read, so XP awarded meanwhile is never written over.
    let updated = tx
        .all(
            "jobs.doctrine.decay",
            &format!(
                r#"update doctrine_reputation r set "totalXp" = floor(t.old * (1 - 0.05::float8))::int4
                   from (select r.id, r."totalXp" as old from doctrine_reputation r
                     where r."lastActiveAt" < $1 and r."totalXp" > 0 and {not_yet}) t
                   where r.id = t.id and r."totalXp" = t.old and {not_yet}
                   returning r.id, r."totalXp" - t.old"#
            ),
            &[&ctx.now.plus(-7 * DAY)],
        )
        .await?;
    for row in updated {
        let reputation: String = row.try_get(0)?;
        let delta: i32 = row.try_get(1)?;
        tx.all(
            "jobs.doctrine.ledger",
            r#"insert into doctrine_reputation_ledger (id, "reputationId", action, "xpDelta", reason)
               values ($1, $2, 'WEEKLY_DECAY', $3, $4)"#,
            &[&id::uuid_v4(), &reputation, &delta, &DECAY_REASON],
        )
        .await?;
    }
    tx.commit().await
}
