//! `outbox.drain` (`lib/outbox/outbox.server.ts`). **No handler is registered for any topic in the Node workers**
//! (`registerOutboxHandler` has no caller; the comparison test fails when it gets one), so a drain counts an attempt
//! against each due event, backs it off and marks it dead after the last. A topic that gets a handler needs it here,
//! or this queue back in Node.

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;

const BACKOFF: [i64; 7] = [1_000, 5_000, 30_000, 2 * 60_000, 10 * 60_000, 3_600_000, 6 * 3_600_000];
const LEASE: i64 = 5 * 60_000;

pub async fn drain(db: &Db, now: At) -> Result<(), Fail> {
    for _ in 0..20 {
        if pass(db, now).await? == 0 {
            break;
        }
    }
    Ok(())
}

/// How many were due.
async fn pass(db: &Db, now: At) -> Result<usize, Fail> {
    let sql = r#"select id, topic, attempts, "nextAttempt" from outbox_event
                 where "deliveredAt" is null and "deadAt" is null and "nextAttempt" <= $1
                 order by "nextAttempt", id limit 50"#;
    let due = db.all("outbox.due", sql, &[&now]).await?;
    for row in &due {
        let id: i64 = row.try_get(0)?;
        let topic: String = row.try_get(1)?;
        let attempts: i32 = row.try_get(2)?;
        let next: At = row.try_get(3)?;
        // The lease: of two drains that read the row, one moves it on.
        let sql = r#"update outbox_event set "nextAttempt" = $3
                     where id = $1 and "deliveredAt" is null and "deadAt" is null and "nextAttempt" = $2 returning 1"#;
        if db.all("outbox.claim", sql, &[&id, &next, &now.plus(LEASE)]).await?.is_empty() {
            continue;
        }
        let made = attempts + 1;
        let at = usize::try_from(made).unwrap_or(0).min(BACKOFF.len() - 1);
        let dead = (made >= BACKOFF.len() as i32).then_some(now);
        let why = format!("no handler registered for topic {topic}");
        let sql = r#"update outbox_event set attempts = $3, "deadAt" = $4, "nextAttempt" = $5, "lastError" = $6
                     where id = $1 and "deliveredAt" is null and attempts = $2"#;
        let why = site_api::js::head(&why, 500);
        db.all("outbox.backOff", sql, &[&id, &attempts, &made, &dead, &now.plus(BACKOFF[at]), &why]).await?;
    }
    Ok(due.len())
}
