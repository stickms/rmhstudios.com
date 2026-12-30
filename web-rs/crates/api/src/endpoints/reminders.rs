//! What a member asked to be reminded of (`lib/reminders/reminders.server.ts`). A job delivers them.

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::notifications::forget_unread;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::upsert::{Upsert, Val};
use crate::valid::{No, datetime, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/reminders", pending).limit(READ),
        endpoint(Method::POST, "/api/reminders", set).limit(WRITE),
        endpoint(Method::DELETE, "/api/reminders/$id", cancel).limit(WRITE),
    ]
}

const MOST_PENDING: i64 = 200;
const MOST_AHEAD: i64 = 366 * js::DAY;
const VIEW: &str = r#"id, kind, "targetId", label, url, note, "remindAt""#;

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

fn view(row: &Row) -> Result<Reminder, Fail> {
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

#[derive(Serialize)]
struct Pending {
    reminders: Vec<Reminder>,
}

async fn pending(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select {VIEW} from reminder where "userId" = $1 and "firedAt" is null order by "remindAt", id limit $2"#
    );
    let rows = ctx.db.all("reminder.pending", &sql, &[&ctx.me()?.id, &MOST_PENDING]).await?;
    let reminders = rows.iter().map(view).collect::<Result<_, _>>()?;
    Ok(Reply::json(&Pending { reminders })?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct NewReminder {
    kind: &'static str,
    target: String,
    label: String,
    url: String,
    note: Option<String>,
    at: At,
}

/// One leading slash, never `//host` or a backslash that a browser takes for it.
fn is_site_path(url: &str) -> bool {
    url.strip_prefix('/').is_some_and(|rest| !rest.starts_with(['/', '\\']) && !rest.contains(js::is_space))
        && js::len(url) <= 512
}

impl Input for NewReminder {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewReminder {
            kind: fields.must("kind", one_of(&["post", "notification", "event", "listing", "page"]))?,
            target: fields.must("targetId", text(1..=128))?.to_owned(),
            label: fields.must("label", trimmed(1..=140))?.to_owned(),
            url: fields.must("url", |url| url.as_str().filter(|url| is_site_path(url)).ok_or(No))?.to_owned(),
            note: fields.maybe("note", trimmed(0..=140))?.map(str::to_owned),
            at: fields.must("remindAt", |at| at.as_str().and_then(|at| datetime(at, true)).ok_or(No))?,
        })
    }
}

#[derive(Serialize)]
struct Set {
    reminder: Reminder,
}

async fn set(ctx: Ctx, new: NewReminder) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    if new.at < now.plus(30_000) {
        return Ok(Reply::error(400, "Pick a time in the future"));
    }
    if new.at > now.plus(MOST_AHEAD) {
        return Ok(Reply::error(400, "Pick a time within a year"));
    }
    let sql = r#"select "firedAt" from reminder where "userId" = $1 and kind = $2 and "targetId" = $3"#;
    let existing = ctx.db.one("reminder.existing", sql, &[me, &new.kind, &new.target]).await?;
    let is_pending = match &existing {
        Some(row) => row.try_get::<_, Option<At>>(0)?.is_none(),
        None => false,
    };
    // Moving one that is pending does not change how many there are.
    if !is_pending {
        let sql = r#"select count(*) from reminder where "userId" = $1 and "firedAt" is null"#;
        let row = ctx.db.one("reminder.countPending", sql, &[me]).await?;
        if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_PENDING {
            return Ok(Reply::error(429, "Too many pending reminders"));
        }
    }
    let row = Upsert {
        table: "reminder",
        key: &[("userId", Val::text(me)), ("kind", Val::text(new.kind)), ("targetId", Val::text(&new.target))],
        create_only: &[("id", Val::text(&cuid())), ("createdAt", Val::Time(Some(now)))],
        set: &[
            ("label", Val::text(&new.label)),
            ("url", Val::text(&new.url)),
            ("note", Val::Text(new.note.filter(|note| !note.is_empty()))),
            ("remindAt", Val::Time(Some(new.at))),
            ("firedAt", Val::Time(None)),
        ],
        updated_at: false,
        returning: VIEW,
    }
    .run(&ctx.db, "reminder.upsert")
    .await?;
    // Putting a notification off takes it out of the unread ones until it comes back.
    if new.kind == "notification" {
        let sql = r#"update notification set read = true where id = $1 and "userId" = $2 and not read returning id"#;
        if !ctx.db.all("notification.snooze", sql, &[&new.target, me]).await?.is_empty() {
            forget_unread(&ctx, me).await;
        }
    }
    Ok(Reply::json(&Set { reminder: view(&row)? })?.status(StatusCode::CREATED))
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
