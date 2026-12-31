//! Office hours (`lib/calendar/office-hours.server.ts`): a member's own settings and bookings, whether somebody offers
//! them, and a booking as a calendar file. What counts slots in a time zone or books one stays
//! Node's.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, header};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::endpoint::{Cached, Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/office-hours", own).limit(READ),
        endpoint(Method::GET, "/api/office-hours/host/$id/summary", summary)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(60).shared(60).stale(300))
            .not_micro(),
        endpoint(Method::GET, "/api/office-hours/bookings/$id/ics", ics).limit(READ),
        endpoint(Method::DELETE, "/api/office-hours/bookings/$id", cancel).limit(WRITE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    weekday: i32,
    start_minute: i32,
    end_minute: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    title: String,
    blurb: String,
    tz: String,
    slot_min: i32,
    max_per_week: Option<i32>,
    enabled: bool,
    windows: Vec<Window>,
}

#[derive(Clone, Serialize)]
struct Guest {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Booking {
    id: String,
    starts_at: At,
    ends_at: At,
    note: String,
    host: Guest,
    guest: Guest,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Own {
    config: Option<Config>,
    as_host: Vec<Booking>,
    as_guest: Vec<Booking>,
}

/// An office-hours event and the first of its whole-event answers, who is the guest.
const BOOKING: &str = r#"select e.id, e."hostId", g."userId", e."startsAt", coalesce(e."endsAt", e."startsAt"),
        e.description, e."canceledAt"
    from event e left join lateral (select "userId" from rsvp
        where "eventId" = e.id and "occurrenceAt" = 'epoch' order by id limit 1) g on true
    where e.kind = 'office-hours'"#;

struct Stored {
    id: String,
    host: String,
    guest: String,
    starts: At,
    ends: At,
    note: String,
    canceled: Option<At>,
}

/// `toBookingRow`: none without a host and a guest.
fn stored(row: &Row) -> Result<Option<Stored>, Fail> {
    let (host, guest): (Option<String>, Option<String>) = (row.try_get(1)?, row.try_get(2)?);
    let (Some(host), Some(guest)) = (host, guest) else { return Ok(None) };
    Ok(Some(Stored {
        id: row.try_get(0)?,
        host,
        guest,
        starts: row.try_get(3)?,
        ends: row.try_get(4)?,
        note: row.try_get(5)?,
        canceled: row.try_get(6)?,
    }))
}

async fn people_of(ctx: &Ctx, rows: &[Stored]) -> Result<HashMap<String, Arc<Person>>, Fail> {
    let mut ids: Vec<String> = rows.iter().flat_map(|row| [row.host.clone(), row.guest.clone()]).collect();
    ids.sort();
    ids.dedup();
    people::fresh(ctx, &ids).await
}

fn shown(person: &Person) -> Guest {
    let person = person.clone();
    Guest { id: person.id, name: person.name, handle: person.handle, image: person.image }
}

async fn views(ctx: &Ctx, rows: Vec<Row>) -> Result<Vec<Booking>, Fail> {
    let rows: Vec<Stored> = rows.iter().filter_map(|row| stored(row).transpose()).collect::<Result<_, _>>()?;
    let people = people_of(ctx, &rows).await?;
    let view = |row: Stored| {
        let (host, guest) = (people.get(&row.host)?, people.get(&row.guest)?);
        Some(Booking {
            starts_at: row.starts,
            ends_at: row.ends,
            note: row.note,
            host: shown(host),
            guest: shown(guest),
            id: row.id,
        })
    };
    Ok(rows.into_iter().filter_map(view).collect())
}

async fn own(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let sql = r#"select id, title, blurb, tz, "slotMin", "maxPerWeek", enabled from office_hours_config
        where "userId" = $1"#;
    let config = match ctx.db.one("officeHoursConfig.mine", sql, &[&me]).await? {
        None => None,
        Some(row) => {
            let sql = r#"select weekday, "startMinute", "endMinute" from office_hours_window where "configId" = $1
                order by weekday, "startMinute", id limit 14"#;
            let windows = ctx.db.all("officeHoursWindow.of", sql, &[&row.try_get::<_, String>(0)?]).await?;
            let window = |row: &Row| {
                Ok(Window { weekday: row.try_get(0)?, start_minute: row.try_get(1)?, end_minute: row.try_get(2)? })
            };
            Some(Config {
                title: row.try_get(1)?,
                blurb: row.try_get(2)?,
                tz: row.try_get(3)?,
                slot_min: row.try_get(4)?,
                max_per_week: row.try_get(5)?,
                enabled: row.try_get(6)?,
                windows: windows.iter().map(window).collect::<Result<_, Fail>>()?,
            })
        }
    };
    let now = At::now();
    let host = format!(
        r#"{BOOKING} and e."canceledAt" is null and e."hostId" = $1 and e."startsAt" >= $2
            order by e."startsAt", e.id limit 50"#
    );
    let guest = format!(
        r#"{BOOKING} and e."canceledAt" is null and e."startsAt" >= $2 and exists (select 1 from rsvp r
            where r."eventId" = e.id and r."userId" = $1 and r."occurrenceAt" = 'epoch')
            order by e."startsAt", e.id limit 50"#
    );
    let args: [&dyn crate::db::Arg; 2] = [&me, &now];
    let (host, guest) =
        tokio::try_join!(ctx.db.all("event.bookedMe", &host, &args), ctx.db.all("event.bookedByMe", &guest, &args),)?;
    let (as_host, as_guest) = tokio::try_join!(views(&ctx, host), views(&ctx, guest))?;
    let body = Own { config, as_host, as_guest };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize, Deserialize)]
struct Offered {
    available: bool,
    title: String,
}

async fn summary(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let host = ctx.param("id").to_owned();
    let load = async || {
        let sql = r#"select c.enabled and exists (select 1 from office_hours_window w where w."configId" = c.id),
            c.title from office_hours_config c where c."userId" = $1"#;
        Ok(match ctx.db.one("officeHoursConfig.summary", sql, &[&host]).await? {
            None => Offered { available: false, title: String::new() },
            Some(row) => Offered { available: row.try_get(0)?, title: row.try_get(1)? },
        })
    };
    let offered = ctx.cache.get(&format!("office-hours:summary:{host}"), Keep::ms(60_000).here(), load).await?;
    Reply::json(&*offered)
}

/// A TEXT value of a calendar file (RFC 5545 §3.3.11).
pub(super) fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

/// `20261231T235959Z`.
pub(super) fn stamp(at: At) -> String {
    let text = at.to_string();
    let whole = text.split('.').next().unwrap_or_default();
    format!("{}Z", whole.replace(['-', ':'], ""))
}

/// Lines of at most 75 bytes, the next ones behind a space, no character cut. Control characters but the tab are gone.
pub(super) fn fold(line: &str) -> String {
    let mut folded = String::new();
    let (mut bytes, mut most) = (0, 75);
    for c in line.chars().filter(|c| !matches!(c, '\0'..='\u{8}' | '\n'..='\u{1f}' | '\u{7f}')) {
        if bytes + c.len_utf8() > most {
            folded.push_str("\r\n ");
            (bytes, most) = (0, 74);
        }
        folded.push(c);
        bytes += c.len_utf8();
    }
    folded
}

async fn ics(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let sql = format!("{BOOKING} and e.id = $1");
    let found = ctx.db.one("event.booking", &sql, &[&id]).await?.map(|row| stored(&row)).transpose()?.flatten();
    let Some(booking) = found.filter(|booking| booking.host == me || booking.guest == me) else {
        return Err(Reply::error(404, "Not found").into());
    };
    let people = people_of(&ctx, std::slice::from_ref(&booking)).await?;
    let other = people.get(if me == booking.host { &booking.guest } else { &booking.host });
    let other = other.and_then(|other| other.name.as_deref().or(other.handle.as_deref())).unwrap_or("a member");
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//RMH Studios//RMHEvents//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:office-hours-{}@rmhstudios.com", booking.id),
        format!("DTSTAMP:{}", stamp(At::now())),
        format!("DTSTART:{}", stamp(booking.starts)),
        format!("DTEND:{}", stamp(booking.ends)),
        format!("SUMMARY:{}", escape(&format!("Office hours with {other}"))),
    ];
    if !booking.note.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(&booking.note)));
    }
    let url = url::Url::parse(&format!("https://rmhstudios.com/office-hours/{}", booking.host));
    lines.push(format!("URL:{}", url.map_err(Fail::broke)?));
    lines.push(format!("STATUS:{}", if booking.canceled.is_some() { "CANCELLED" } else { "CONFIRMED" }));
    lines.extend(["END:VEVENT".to_owned(), "END:VCALENDAR".to_owned()]);
    let body = lines.iter().map(|line| fold(line)).collect::<Vec<_>>().join("\r\n") + "\r\n";
    let reply =
        Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: body.into(), stream: None };
    Ok(reply
        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, "attachment; filename=\"office-hours.ics\"")
        .header(header::CACHE_CONTROL, "private, no-store"))
}

/// `cancelBooking`: the host or the guest, and the other is told.
async fn cancel(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let booking = ctx.param("id");
    let sql = r#"select e."hostId", e."startsAt",
            (select r."userId" from rsvp r where r."eventId" = e.id and r."occurrenceAt" = 'epoch' limit 1)
        from event e where e.id = $1 and e.kind = 'office-hours' and e."canceledAt" is null"#;
    let row = ctx.db.one("officeHours.booking", sql, &[&booking]).await?;
    let found = match &row {
        Some(row) => {
            let (host, guest): (Option<String>, Option<String>) = (row.try_get(0)?, row.try_get(2)?);
            let starts: At = row.try_get(1)?;
            host.zip(guest).filter(|(host, guest)| host == me || guest == me).map(|of| (of, starts))
        }
        None => None,
    };
    let Some(((host, guest), starts)) = found else { return Ok(Reply::error(404, "Not found")) };
    let sql = r#"update event set "canceledAt" = $2, "slotKey" = null, "updatedAt" = $2
        where id = $1 and "canceledAt" is null"#;
    ctx.db.all("officeHours.cancel", sql, &[&booking, &At::now()]).await?;
    let other = if host == *me { &guest } else { &host };
    let people = people::fresh(&ctx, std::slice::from_ref(me)).await?;
    let name = people.get(me).and_then(|person| person.name.clone()).unwrap_or_else(|| "Someone".to_owned());
    let link = format!("/office-hours/{host}");
    let notice = Notice {
        actor: Some(me),
        entity: Some(("office-hours", booking)),
        preview: Preview::key("office-hours-cancelled", vec![("name", name.into()), ("startsAt", starts.into())]),
        link: Some(&link),
        ..Notice::new(other, Type::System)
    };
    notify::create(&ctx.app, &notice).await;

    #[derive(Serialize)]
    struct Done {
        ok: bool,
    }
    Reply::json(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calendar_line_is_written_as_node_writes_it() {
        assert_eq!(escape("a,b;c\\d\r\ne"), "a\\,b\\;c\\\\d\\ne");
        assert_eq!(stamp(At(0)), "19700101T000000Z");
        let long = format!("{}é", "a".repeat(74));
        assert_eq!(fold(&long), format!("{}\r\n é", "a".repeat(74)));
        assert_eq!(fold("a\rb\tc"), "ab\tc");
    }
}
