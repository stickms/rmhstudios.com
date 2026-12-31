//! Each job's statements, as the TypeScript named above it makes them. A change to either is a change to both, and
//! `scripts/web-rs/__tests__/rust-jobs.db.test.ts` compares what the two leave in a database.

use std::collections::HashSet;

use site_api::db::{Args, Db};
use site_api::fail::Fail;
use site_api::js::{self, At};

const DAY: i64 = js::DAY;

/// The first column of the first row, a count.
async fn number(db: &Db, name: &'static str, sql: &str, args: Args<'_>) -> Result<i64, Fail> {
    let row = db.one(name, sql, args).await?.ok_or_else(|| Fail::broke(format_args!("{name} counted nothing")))?;
    Ok(row.try_get::<_, i64>(0)?)
}

/// Deletes from `table` what meets `condition` (of `$1`, the moment), `batch` rows at a time: pick ids, delete those that
/// still meet it, and go on while a whole batch was picked.
async fn sweep(
    db: &Db,
    name: &'static str,
    table: &str,
    condition: &str,
    order: &str,
    moment: At,
    batch: i64,
    most: usize,
) -> Result<(), Fail> {
    let sql = format!(
        "with picked as (select id from {table} t where {condition} {order} limit $2), \
         gone as (delete from {table} t where id in (select id from picked) and {condition} returning 1) \
         select (select count(*) from picked), (select count(*) from gone)"
    );
    for _ in 0..most {
        if number(db, name, &sql, &[&moment, &batch]).await? < batch {
            break;
        }
    }
    Ok(())
}

/// Runs a delete that takes the moment and the batch until it removes less than a batch, at most `most` times.
async fn repeat(db: &Db, name: &'static str, delete: &str, args: Args<'_>, batch: i64, most: i64) -> Result<(), Fail> {
    let sql = format!("with gone as ({delete} returning 1) select count(*) from gone");
    for _ in 0..most {
        if number(db, name, &sql, args).await? < batch {
            break;
        }
    }
    Ok(())
}

/// `lib/jobs/maintenance.server.ts`, `rollUpAchievementRarity`.
pub async fn rarity(db: &Db) -> Result<(), Fail> {
    let sql = r#"
    INSERT INTO achievement_rarity ("achievementId", holders, pct, "computedAt")
    SELECT ua."achievementId",
           COUNT(DISTINCT ua."userId")::int,
           COUNT(DISTINCT ua."userId")::float8 / GREATEST((
             SELECT COUNT(*) FROM "user"
             WHERE "bannedUntil" IS NULL OR "bannedUntil" < now()
           ), 1)::float8,
           now()
    FROM "user_achievement" ua
    JOIN "user" u ON u.id = ua."userId"
    WHERE u."bannedUntil" IS NULL OR u."bannedUntil" < now()
    GROUP BY ua."achievementId"
    ON CONFLICT ("achievementId") DO UPDATE
      SET holders = EXCLUDED.holders,
          pct = EXCLUDED.pct,
          "computedAt" = now()
    "#;
    db.all("jobs.rarity", sql, &[]).await?;
    Ok(())
}

/// `lib/auth/security-log.server.ts`, `pruneSecurityEvents` with `SECURITY_LOG_RETENTION_DAYS`.
pub async fn security_log(db: &Db, now: At) -> Result<(), Fail> {
    let before = At(now.0 - 365 * DAY);
    sweep(db, "jobs.securityLog", "security_event", r#"t."createdAt" < $1"#, "order by id", before, 5000, usize::MAX)
        .await
}

/// `lib/moderation/mute-expiry-jobs.server.ts`.
pub async fn mutes(db: &Db, now: At) -> Result<(), Fail> {
    sweep(db, "jobs.mutes", "user_mute", r#"t."expiresAt" <= $1"#, "order by id", now, 1000, usize::MAX).await
}

/// `lib/account/handle-change-jobs.server.ts`: only deleted accounts', past `HANDLE_RECLAIM_BLOCK_MS`.
pub async fn handle_changes(db: &Db, now: At) -> Result<(), Fail> {
    let condition = r#"t."createdAt" < $1 and exists
        (select 1 from "user" u where u.id = t."userId" and u."banReason" = 'account_deleted')"#;
    let cutoff = At(now.0 - 30 * DAY);
    sweep(db, "jobs.handleChanges", "handle_change", condition, "order by id", cutoff, 1000, usize::MAX).await
}

/// `lib/sync/tombstones.server.ts`, `pruneTombstones`.
pub async fn tombstones(db: &Db, now: At) -> Result<(), Fail> {
    let cutoff = At(now.0 - 90 * DAY);
    sweep(db, "jobs.tombstones", "sync_tombstone", r#"t."deletedAt" < $1"#, "order by id", cutoff, 5000, usize::MAX)
        .await
}

/// `lib/messages/edit-history.server.ts`, `pruneMessageEdits`.
pub async fn message_edits(db: &Db, now: At) -> Result<(), Fail> {
    let delete = r#"
    DELETE FROM "chat_message_edit"
     WHERE "id" IN (
       SELECT e."id"
         FROM "chat_message_edit" e
        WHERE e."replacedAt" < $1
          AND NOT EXISTS (
            SELECT 1
              FROM "content_report" r
             WHERE r."entityType" = 'dm'
               AND r."entityId" = e."messageId"
               AND r."status" IN ('PENDING', 'REVIEWING')
          )
        LIMIT $2
     )"#;
    let (cutoff, batch) = (At(now.0 - 30 * DAY), 1000_i64);
    repeat(db, "jobs.messageEdits", delete, &[&cutoff, &batch], batch, 1000).await
}

/// `lib/rmhtube/chat-reports.server.ts`, `pruneRoomChat`.
pub async fn tube_chat(db: &Db, now: At) -> Result<(), Fail> {
    let delete = r#"
    DELETE FROM "rmhtube_chat_message"
     WHERE "id" IN (
       SELECT ranked."id"
         FROM (
           SELECT m."id", m."createdAt",
                  ROW_NUMBER() OVER (PARTITION BY m."roomId" ORDER BY m."createdAt" DESC, m."id" DESC) AS "rank"
             FROM "rmhtube_chat_message" m
         ) ranked
        WHERE ranked."rank" > $3
          AND ranked."createdAt" < $1
          AND NOT EXISTS (
            SELECT 1
              FROM "content_report" r
             WHERE r."entityType" = 'tube-chat'
               AND r."entityId" = ranked."id"
               AND r."status" IN ('PENDING', 'REVIEWING')
          )
        LIMIT $2
     )"#;
    let (cutoff, batch, newest) = (At(now.0 - 90 * DAY), 1000_i64, 200_i64);
    repeat(db, "jobs.tubeChat", delete, &[&cutoff, &batch, &newest], batch, 1000).await
}

/// `features/dream-rift/engine/coop-runs.server.ts`, `pruneUnfinishedCoopRuns`.
pub async fn coop_runs(db: &Db, now: At) -> Result<(), Fail> {
    let condition = r#"t."finishedAt" is null and t."startedAt" < $1"#;
    sweep(db, "jobs.coopRuns", r#""DreamRiftCoopRun""#, condition, "", At(now.0 - DAY), 1000, 100).await
}

/// `lib/profile/plus.server.ts`, `sweepProfileVisits`. `day` is a date, and Node compares it with the date of its moment.
pub async fn profile_visits(db: &Db, now: At) -> Result<(), Fail> {
    let cutoff = At(now.0 - 2 * DAY);
    db.all("jobs.profileVisits", r#"delete from profile_visit_day where day < $1::date"#, &[&cutoff]).await?;
    Ok(())
}

/// `lib/chat-plus/expiry.server.ts`, `sweepExpiredMessages`. A direct message with a pending report is kept.
pub async fn expired_messages(db: &Db, now: At) -> Result<(), Fail> {
    const BATCH: usize = 500;
    let direct = r#"
      DELETE FROM "chat_message" WHERE "id" IN (
        SELECT m."id" FROM "chat_message" m
        JOIN "chat" c ON c."id" = m."chatId" AND c."kind" = 'dm'
        WHERE m."expiresAt" IS NOT NULL AND m."expiresAt" <= $1
          AND NOT EXISTS (
            SELECT 1 FROM "content_report" r
            WHERE r."entityType" = 'dm' AND r."entityId" = m."id" AND r."status" = 'PENDING')
        LIMIT 500)
      RETURNING "id""#;
    let group = r#"
      DELETE FROM "chat_message" WHERE "id" IN (
        SELECT m."id" FROM "chat_message" m
        JOIN "chat" c ON c."id" = m."chatId" AND c."kind" = 'group'
        WHERE m."expiresAt" IS NOT NULL AND m."expiresAt" <= $1
        LIMIT 500)
      RETURNING "id""#;
    let mut gone: Vec<String> = Vec::new();
    for sql in [direct, group] {
        for _ in 0..20 {
            let rows = db.all("jobs.expiredMessages", sql, &[&now]).await?;
            for row in &rows {
                gone.push(row.try_get(0)?);
            }
            if rows.len() < BATCH {
                break;
            }
        }
    }
    // Pins have no foreign key to the message.
    for ids in gone.chunks(1000) {
        let ids = ids.to_vec();
        db.all("jobs.expiredPins", r#"delete from chat_pin where "messageId" = any($1)"#, &[&ids]).await?;
    }
    Ok(())
}

/// An autosave of a chart, as the pruning rule needs it.
pub struct Autosave {
    pub id: i64,
    pub at: i64,
}

/// `features/slice-it/engine/revision-prune.server.ts`, `autosaveIdsToDelete`: the newest 30 stay, and the newest of each
/// UTC day of the last 30.
pub fn autosaves_to_delete(mut rows: Vec<Autosave>, now: At) -> Vec<i64> {
    rows.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
    let cutoff = now.0 - 30 * DAY;
    let mut kept_days = HashSet::new();
    let mut doomed = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let in_window = row.at >= cutoff;
        let day = row.at.div_euclid(DAY);
        if index < 30 {
            if in_window {
                kept_days.insert(day);
            }
        } else if !(in_window && kept_days.insert(day)) {
            doomed.push(row.id);
        }
    }
    doomed
}

pub async fn revisions(db: &Db, now: At) -> Result<(), Fail> {
    let charts_sql = r#"
    SELECT "chartId"::text
      FROM "ChartRevision"
     WHERE "kind" = 'autosave'
       AND ($1::text::uuid IS NULL OR "chartId" > $1::text::uuid)
     GROUP BY "chartId"
    HAVING COUNT(*) > 30
     ORDER BY "chartId"
     LIMIT 200"#;
    let rows_sql = r#"
      SELECT "id", "createdAt"
        FROM "ChartRevision"
       WHERE "chartId" = $1::text::uuid
         AND "kind" = 'autosave'
       ORDER BY "createdAt" DESC, "id" DESC"#;
    let delete_sql = r#"
        DELETE FROM "ChartRevision"
         WHERE "id" = ANY($1)
           AND "chartId" = $2::text::uuid
           AND "kind" = 'autosave'"#;
    let mut after: Option<String> = None;
    loop {
        let charts = db.all("jobs.revisionCharts", charts_sql, &[&after]).await?;
        for chart in &charts {
            let chart: String = chart.try_get(0)?;
            let mut saves = Vec::new();
            for row in db.all("jobs.revisionRows", rows_sql, &[&chart]).await? {
                saves.push(Autosave { id: row.try_get(0)?, at: row.try_get::<_, At>(1)?.0 });
            }
            for ids in autosaves_to_delete(saves, now).chunks(1000) {
                let ids = ids.to_vec();
                db.all("jobs.revisionDelete", delete_sql, &[&ids, &chart]).await?;
            }
            after = Some(chart);
        }
        if charts.len() < 200 {
            return Ok(());
        }
    }
}

/// What `cleanupOptionsFromEnv` reads (`lib/cleanup.server.ts`).
pub struct Cleanup {
    pub notification_days: f64,
    pub notifications_per_user: f64,
    pub comment_view_days: f64,
    pub soft_delete_days: f64,
    pub hard_delete_posts: bool,
    pub batch: f64,
    pub most_batches: f64,
}

impl Cleanup {
    pub fn from_env() -> Cleanup {
        Cleanup::from(|name| std::env::var(name).ok())
    }

    pub fn from(value: impl Fn(&str) -> Option<String>) -> Cleanup {
        // `Number(value)`, where a whole number that is not below zero counts.
        let int = |name: &str, fallback: f64| {
            let read = value(name).map_or(f64::NAN, |text| js::number(&text));
            if read.is_finite() && read.fract() == 0.0 && read >= 0.0 { read } else { fallback }
        };
        Cleanup {
            notification_days: int("CLEANUP_NOTIFICATION_RETENTION_DAYS", 90.0),
            notifications_per_user: int("CLEANUP_NOTIFICATION_MAX_PER_USER", 1000.0),
            comment_view_days: int("CLEANUP_COMMENT_VIEW_RETENTION_DAYS", 90.0),
            soft_delete_days: int("CLEANUP_SOFT_DELETE_GRACE_DAYS", 30.0),
            hard_delete_posts: value("CLEANUP_HARD_DELETE_POSTS").as_deref() == Some("true"),
            batch: int("CLEANUP_BATCH_SIZE", 5000.0).max(1.0),
            most_batches: int("CLEANUP_MAX_BATCHES", 200.0).max(1.0),
        }
    }
}

/// `daysAgo`. A number of days that no date can hold fails the step, as it fails Node's query.
fn days_ago(now: At, days: f64) -> Result<At, Fail> {
    if days > 700_000.0 {
        return Err(Fail::broke("so many days ago is no date"));
    }
    Ok(At(now.0 - days as i64 * DAY))
}

/// `lib/cleanup-job.server.ts` and `lib/cleanup.server.ts`. Each step stands alone: one that fails is logged and the
/// job still ends well.
pub async fn cleanup(db: &Db, now: At, options: &Cleanup) -> Result<(), Fail> {
    let batch = options.batch as i64;
    let most = options.most_batches as i64;
    let older = async |name: &'static str, table: &str, column: &str, cutoff: Result<At, Fail>| {
        let cutoff = cutoff?;
        let delete = format!(
            r#"DELETE FROM "{table}" WHERE "id" IN (SELECT "id" FROM "{table}" WHERE "{column}" < $1 LIMIT $2)"#
        );
        repeat(db, name, &delete, &[&cutoff, &batch], batch, most).await
    };
    let report = |step: &str, result: Result<(), Fail>| {
        if let Err(why) = result {
            eprintln!("[cleanup] {step} failed: {why:?}");
        }
    };
    report("expired sessions", older("jobs.sessions", "session", "expiresAt", Ok(now)).await);
    report("expired verifications", older("jobs.verifications", "verification", "expiresAt", Ok(now)).await);
    let cutoff = days_ago(now, options.notification_days);
    report("old notifications", older("jobs.notifications", "notification", "createdAt", cutoff).await);
    if options.notifications_per_user > 0.0 {
        let delete = r#"
    DELETE FROM "notification"
     WHERE "id" IN (
       SELECT "id" FROM (
         SELECT "id",
                ROW_NUMBER() OVER (
                  PARTITION BY "userId"
                  ORDER BY "createdAt" DESC, "id" DESC
                ) AS rn
         FROM "notification"
       ) ranked
       WHERE ranked.rn > $1
       LIMIT $2
     )"#;
        let keep = options.notifications_per_user as i64;
        let result = repeat(db, "jobs.notificationCap", delete, &[&keep, &batch], batch, most).await;
        report("per-user notification cap", result);
    }
    let cutoff = days_ago(now, options.comment_view_days);
    report("old comment views", older("jobs.commentViews", "rmheet_comment_view", "createdAt", cutoff).await);
    if options.hard_delete_posts {
        let delete = r#"
    DELETE FROM "rmheet"
     WHERE "id" IN (
       SELECT "id" FROM "rmheet"
       WHERE "deletedAt" IS NOT NULL
         AND "deletedAt" < $1
         AND "deletedByAdmin" = false
       LIMIT $2
     )"#;
        let result = match days_ago(now, options.soft_delete_days) {
            Ok(cutoff) => repeat(db, "jobs.softDeleted", delete, &[&cutoff, &batch], batch, most).await,
            Err(why) => Err(why),
        };
        report("soft-deleted posts", result);
    }
    // `VIBE_LAUNCH_RETENTION_MS`.
    let launched = At(now.0 - 30 * 60 * 1000);
    let delete = r#"delete from discord_vibe_launch where "createdAt" < $1"#;
    report("vibe launch prune", db.all("jobs.vibeLaunches", delete, &[&launched]).await.map(drop));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_thirty_autosaves_and_one_a_day_stay() {
        let now = At(100 * DAY + DAY / 2);
        // 40 of today, one of yesterday, two of the day before, one long ago.
        let mut rows: Vec<Autosave> = (0..40).map(|i| Autosave { id: i, at: now.0 - i }).collect();
        rows.push(Autosave { id: 100, at: now.0 - DAY });
        rows.push(Autosave { id: 101, at: now.0 - 2 * DAY });
        rows.push(Autosave { id: 102, at: now.0 - 2 * DAY - 1 });
        rows.push(Autosave { id: 103, at: now.0 - 31 * DAY });
        let mut doomed = autosaves_to_delete(rows, now);
        doomed.sort_unstable();
        assert_eq!(doomed, (30..40).chain([102, 103]).collect::<Vec<i64>>());
    }

    #[test]
    fn the_cleanup_reads_its_settings_as_node_does() {
        let of = |text: &'static str| Cleanup::from(move |_| Some(text.to_owned())).notification_days;
        // `Number('')` is 0.
        assert_eq!([of(""), of(" 7 "), of("1.5"), of("-1"), of("x")], [0.0, 7.0, 90.0, 90.0, 90.0]);
        assert!(!Cleanup::from(|_| None).hard_delete_posts);
    }
}
