//! `notify.quiet-hours-flush` (`lib/notify/held.server.ts`): each member whose quiet hours are over gets one push for
//! everything that was held, and the rows are marked.

use std::collections::HashSet;

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::{At, Json};
use site_api::notify::Payload;
use site_api::push;

/// Holds older than this are marked and not delivered.
const OLDEST: i64 = 24 * 3_600_000;

pub async fn flush_due(db: &Db, now: At) -> Result<(), Fail> {
    let sql = r#"select "userId" from held_notification where "flushedAt" is null and "heldAt" <= $1
                 group by "userId" order by min("heldAt"), "userId" limit 500"#;
    for row in &db.all("heldNotification.pending", sql, &[&now]).await? {
        let user: String = row.try_get(0)?;
        let work = async {
            if still_quiet(db, &user, now).await? {
                return Ok(());
            }
            flush(db, &user, now).await
        };
        let done: Result<(), Fail> = work.await;
        if let Err(error) = done {
            eprintln!("[rmh-jobs] notify: flush failed: {error:?}");
        }
    }
    Ok(())
}

/// `inQuietHours(minutesInTz(now, tz), start, end)`. The database knows the time zones; an offset (`+05:30`), which
/// `Intl` takes too, is read here.
async fn still_quiet(db: &Db, user: &str, now: At) -> Result<bool, Fail> {
    let sql = r#"select "quietStart", "quietEnd", tz from notification_preference where "userId" = $1"#;
    let Some(row) = db.one("notificationPreference.quiet", sql, &[&user]).await? else { return Ok(false) };
    let start: Option<i32> = row.try_get(0)?;
    let end: Option<i32> = row.try_get(1)?;
    let (Some(start), Some(end)) = (start, end) else { return Ok(false) };
    if start == end {
        return Ok(false);
    }
    let tz: Option<String> = row.try_get(2)?;
    let tz = tz.as_deref().filter(|tz| !tz.is_empty()).unwrap_or("UTC");
    let minutes = match offset(tz) {
        Some(offset) => i32::try_from((now.0.div_euclid(60_000) + offset).rem_euclid(1440)).unwrap_or(0),
        None => {
            let sql = r#"select (extract(hour from t) * 60 + extract(minute from t))::int4 from (
                     select ($2::timestamp at time zone 'UTC')
                       at time zone coalesce((select name from pg_timezone_names where lower(name) = lower($1) limit 1), 'UTC') as t
                   ) as here"#;
            let row = db.one("notify.minutes", sql, &[&tz, &now]).await?;
            row.ok_or_else(|| Fail::broke("no time"))?.try_get(0)?
        }
    };
    Ok(if start < end { minutes >= start && minutes < end } else { minutes >= start || minutes < end })
}

/// The minutes east of UTC of a zone written as `+HH`, `+HHMM` or `+HH:MM`.
fn offset(tz: &str) -> Option<i64> {
    let sign = match tz.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let rest = tz[1..].replace(':', "");
    if !matches!(rest.len(), 2 | 4) || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = rest[..2].parse().ok()?;
    let minutes: i64 = rest.get(2..).filter(|m| !m.is_empty()).map_or(Some(0), |m| m.parse().ok())?;
    (hours < 24 && minutes < 60).then_some(sign * (hours * 60 + minutes))
}

async fn flush(db: &Db, user: &str, now: At) -> Result<(), Fail> {
    let sql = r#"select id, channel, payload, "dedupeKey", "heldAt" from held_notification
                 where "userId" = $1 and "flushedAt" is null and "heldAt" <= $2 order by "heldAt", id limit 500"#;
    let rows = db.all("heldNotification.ofUser", sql, &[&user, &now]).await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut groups = HashSet::new();
    let mut total = 0;
    // Of the newest row that is delivered. It is read only when there is one group.
    let mut newest = None;
    for row in &rows {
        let (channel, held): (String, At) = (row.try_get(1)?, row.try_get(4)?);
        if channel != "push" || held.0 < now.0 - OLDEST {
            continue;
        }
        let dedupe: Option<String> = row.try_get(3)?;
        groups.insert(match dedupe {
            Some(key) => key,
            None => format!("id:{}", row.try_get::<_, i64>(0)?),
        });
        total += 1;
        newest = Some(row.try_get::<_, Json>(2)?);
    }
    if let Some(payload) = newest {
        let text = |key: &str| payload.get(key).and_then(Json::as_str);
        let title = text("title").filter(|title| !title.is_empty()).unwrap_or("RMH Studios");
        let url = Some(text("url").unwrap_or("/notifications"));
        let tag = text("tag").filter(|tag| !tag.is_empty());
        let counted;
        let sent = if groups.len() > 1 {
            counted = format!("{total} notifications arrived during quiet hours");
            Payload {
                title: "While you were away",
                body: Some(&counted),
                url: Some("/notifications"),
                tag: Some("held-flush"),
            }
        } else if total == 1 {
            Payload { title, body: text("body").filter(|body| !body.is_empty()), url, tag }
        } else {
            counted = format!("{total} new while you were away");
            Payload { title, body: Some(&counted), url, tag }
        };
        push::to_user(db, user, &sent).await;
    }
    let sql = r#"update held_notification set "flushedAt" = $2
                 where "userId" = $1 and "flushedAt" is null and "heldAt" <= $2"#;
    db.all("heldNotification.flushed", sql, &[&user, &now]).await?;
    Ok(())
}
