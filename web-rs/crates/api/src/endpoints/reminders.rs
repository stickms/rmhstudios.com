//! What a member asked to be reminded of (`lib/reminders/reminders.server.ts`).

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/reminders", pending).limit(READ),
        endpoint(Method::POST, "/api/reminders", remind).limit(WRITE),
        endpoint(Method::DELETE, "/api/reminders/$id", cancel).limit(WRITE),
    ]
}

const MOST_PENDING: i64 = 200;
const FURTHEST: i64 = 366 * DAY;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    id: String,
    kind: String,
    target_id: String,
    label: String,
    url: String,
    note: Option<String>,
    remind_at: At,
}

const COLUMNS: &str = r#"id, kind, "targetId", label, url, note, "remindAt""#;

impl Reminder {
    fn read(row: &tokio_postgres::Row) -> Result<Reminder, Fail> {
        Ok(Reminder {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            target_id: row.try_get(2)?,
            label: row.try_get(3)?,
            url: row.try_get(4)?,
            note: row.try_get(5)?,
            remind_at: row.try_get(6)?,
        })
    }
}

#[derive(Serialize)]
struct Reminders {
    reminders: Vec<Reminder>,
}

async fn pending(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {COLUMNS} from reminder where "userId" = $1 and "firedAt" is null order by "remindAt", id limit $2"#
    );
    let rows = ctx.db.all("reminder.pending", &sql, &[&ctx.me()?.id, &MOST_PENDING]).await?;
    let reminders = rows.iter().map(Reminder::read).collect::<Result<_, _>>()?;
    Ok(Reply::json(&Reminders { reminders })?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct New {
    kind: &'static str,
    target: String,
    label: String,
    url: String,
    note: Option<String>,
    at: At,
}

/// `isSiteRelativePath`: a path of this site and no address of another.
fn is_path(url: &str) -> bool {
    let mut chars = url.chars();
    chars.next() == Some('/')
        && !matches!(chars.next(), Some('/' | '\\'))
        && !url.chars().any(js::is_space)
        && js::len(url) <= 512
}

/// `z.string().datetime({ offset: true })`: a day that there is, a time with its seconds, and `Z` or an offset.
fn moment(text: &str) -> Option<At> {
    let offset = text.len().checked_sub(6).and_then(|at| text.split_at_checked(at));
    let in_utc = match offset {
        Some((time, offset)) if offset.starts_with(['+', '-']) => {
            let digits = offset.as_bytes();
            let in_range = &digits[1..3] <= b"23".as_slice() && &digits[4..6] <= b"59".as_slice() && digits[3] == b':';
            (in_range && [1, 2, 4, 5].iter().all(|at| digits[*at].is_ascii_digit())).then(|| format!("{time}Z"))?
        }
        _ => text.to_owned(),
    };
    super::saves::is_datetime(&in_utc).then(|| At::parse(text))?
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let url = |value: &js::Json| value.as_str().filter(|url| is_path(url)).map(str::to_owned).ok_or(No);
        Ok(New {
            kind: fields.must("kind", one_of(&["post", "notification", "event", "listing", "page"]))?,
            target: fields.must("targetId", text(1..=128))?.to_owned(),
            label: fields.must("label", trimmed(1..=140))?.to_owned(),
            url: fields.must("url", url)?,
            note: fields.maybe("note", trimmed(0..=140))?.filter(|note| !note.is_empty()).map(str::to_owned),
            at: fields.must("remindAt", |value| value.as_str().and_then(moment).ok_or(No))?,
        })
    }
}

#[derive(Serialize)]
struct Set {
    reminder: Reminder,
}

async fn remind(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let (me, now) = (&ctx.me()?.id, At::now());
    if new.at < now.plus(30_000) {
        return Ok(Reply::error(400, "Pick a time in the future"));
    }
    if new.at > now.plus(FURTHEST) {
        return Ok(Reply::error(400, "Pick a time within a year"));
    }
    // Moving a pending reminder does not change how many there are. Only a new one can be one too many.
    let sql = r#"select "firedAt" from reminder where "userId" = $1 and kind = $2 and "targetId" = $3"#;
    let found = ctx.db.one("reminder.existing", sql, &[me, &new.kind, &new.target]).await?;
    let is_pending = match &found {
        Some(row) => row.try_get::<_, Option<At>>(0)?.is_none(),
        None => false,
    };
    if !is_pending {
        let sql = r#"select count(*) from reminder where "userId" = $1 and "firedAt" is null"#;
        let row = ctx.db.one("reminder.countPending", sql, &[me]).await?;
        if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_PENDING {
            return Ok(Reply::error(429, "Too many pending reminders"));
        }
    }
    let sql = format!(
        r#"insert into reminder (id, "userId", kind, "targetId", label, url, note, "remindAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)
        on conflict ("userId", kind, "targetId") do update set label = $5, url = $6, note = $7, "remindAt" = $8,
            "firedAt" = null
        returning {COLUMNS}"#
    );
    let id = cuid();
    let args: [&dyn Arg; 8] = [&id, me, &new.kind, &new.target, &new.label, &new.url, &new.note, &new.at];
    let row = ctx.db.one("reminder.set", &sql, &args).await?;
    let reminder = Reminder::read(&row.ok_or_else(|| Fail::broke("nothing was written"))?)?;
    // A notification that is put off leaves the unread until it comes back.
    if new.kind == "notification" {
        let sql = r#"update notification set read = true where id = $1 and "userId" = $2 and not read returning id"#;
        let read = ctx.db.all("notification.snooze", sql, &[&new.target, me]).await?.len() as i64;
        if read > 0 {
            super::notifications::adjust_unread(&ctx, me, -read).await;
        }
    }
    Ok(Reply::json(&Set { reminder })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn cancel(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from reminder where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("reminder.cancel", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Err(Reply::error(404, "Not found").into());
    }
    Ok(Json(Done { ok: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_has_seconds_and_says_where() {
        for good in ["2027-01-02T03:04:05Z", "2027-01-02T03:04:05.5+01:30", "2027-01-02T03:04:05-23:59"] {
            assert!(moment(good).is_some(), "{good}");
        }
        for bad in
            ["2027-01-02T03:04Z", "2027-01-02T03:04:05", "2027-02-30T03:04:05Z", "2027-01-02T03:04:05+24:00", "é"]
        {
            assert!(moment(bad).is_none(), "{bad}");
        }
        assert!(is_path("/a?b") && !is_path("//a") && !is_path("/\\a") && !is_path("a") && !is_path("/a b"));
    }
}
