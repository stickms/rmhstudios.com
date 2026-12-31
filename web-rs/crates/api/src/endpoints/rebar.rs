//! Rebar & Rutabaga's book (`lib/rebar-rutabaga`): what is free, taking a table, and cancelling, which asks for the
//! member who took it.

use http::Method;
use serde::Serialize;

use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::{id, valid};

const SEATINGS: [&str; 2] = ["17:30", "20:45"];
const COVERS: i64 = 22;
const MOST_PARTY: i64 = 6;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/services/rebar-reservations", availability).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/services/rebar-reservations", book).for_whom(Who::Anybody).limit(WRITE),
        endpoint(Method::DELETE, "/api/services/rebar-reservations", cancel).limit(WRITE),
    ]
}

/// The month in Gothenburg, counted from the year 0. Its months begin two hours before UTC's from April to October
/// (summer time, which starts and ends inside a month) and one hour before for the others.
fn month_at(now: At) -> i64 {
    let (year, month, _) = now.date();
    let next = year * 12 + month;
    let start = |of: i64| {
        let (year, month) = (of.div_euclid(12), of.rem_euclid(12) + 1);
        let midnight = At::parse(&format!("{year:04}-{month:02}-01")).map_or(i64::MAX, |at| at.0);
        midnight.saturating_sub(if (4..=10).contains(&month) { 2 } else { 1 } * 3_600_000)
    };
    if now.0 >= start(next) { next } else { next - 1 }
}

/// `bookableMonth`: the month after next.
fn bookable(now: At) -> String {
    let open = month_at(now) + 2;
    format!("{:04}-{:02}", open.div_euclid(12), open.rem_euclid(12) + 1)
}

/// `isServiceDateShape`: `YYYY-MM-DD` naming a day there is.
fn day_of(text: &str) -> Option<At> {
    crate::developer_input::is_day(text).then(|| At::parse(text)).flatten()
}

/// Wednesday to Saturday. 1970 began on a Thursday.
fn serves(day: At) -> bool {
    (3..=6).contains(&(day.0.div_euclid(DAY) + 4).rem_euclid(7))
}

/// `bookableDates`.
fn dates(month: &str) -> Vec<String> {
    (1..=31).map(|day| format!("{month}-{day:02}")).filter(|date| day_of(date).is_some_and(serves)).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Booking {
    id: String,
    service_date: String,
    seating: String,
    party_size: i32,
}

fn booking(row: &tokio_postgres::Row) -> Result<Booking, Fail> {
    Ok(Booking {
        id: row.try_get(0)?,
        service_date: row.try_get(1)?,
        seating: row.try_get(2)?,
        party_size: row.try_get(3)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seats {
    seating: &'static str,
    seats_left: i64,
}

#[derive(Serialize)]
struct Night {
    date: String,
    seatings: Vec<Seats>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Month {
    month: String,
    covers: i64,
    max_party_size: i64,
    nights: Vec<Night>,
}

#[derive(Serialize)]
struct Book {
    availability: Month,
    mine: Vec<Booking>,
}

async fn availability(ctx: Ctx, (): ()) -> Result<Json<Book>, Fail> {
    let month = bookable(At::now());
    let dates = dates(&month);
    let sql = r#"select "serviceDate", seating, coalesce(sum("partySize"), 0) from rebar_reservation
        where "serviceDate" = any($1) and status = 'booked' group by "serviceDate", seating"#;
    let rows = ctx.db.all("rebar.booked", sql, &[&dates]).await?;
    let booked = rows
        .iter()
        .map(|row| Ok::<_, Fail>((row.try_get::<_, String>(0)?, row.try_get::<_, String>(1)?, row.try_get(2)?)))
        .collect::<Result<Vec<(String, String, i64)>, _>>()?;
    let left = |date: &str, seating: &str| {
        let found = booked.iter().find(|(on, at, _)| on == date && at == seating);
        (COVERS - found.map_or(0, |(_, _, sum)| *sum)).max(0)
    };
    let nights = dates
        .into_iter()
        .map(|date| Night {
            seatings: SEATINGS.iter().map(|seating| Seats { seating, seats_left: left(&date, seating) }).collect(),
            date,
        })
        .collect();
    let mine = match ctx.member() {
        None => Vec::new(),
        Some(user) => {
            let sql = r#"select id, "serviceDate", seating, "partySize" from rebar_reservation
                where "userId" = $1 and status = 'booked' order by "createdAt" desc, id asc limit 20"#;
            ctx.db.all("rebar.mine", sql, &[&user.id]).await?.iter().map(booking).collect::<Result<_, _>>()?
        }
    };
    let availability = Month { month, covers: COVERS, max_party_size: MOST_PARTY, nights };
    Ok(Json(Book { availability, mine }))
}

struct Request {
    date: String,
    seating: String,
    party: i64,
    name: String,
    email: String,
    note: Option<String>,
}

/// Zod's `z.string().email()`.
fn is_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else { return false };
    let Some((before, last)) = domain.rsplit_once('.') else { return false };
    let label = |label: &str| {
        label.starts_with(|c: char| c.is_ascii_alphanumeric())
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    !local.starts_with('.')
        && !local.contains("..")
        && local.ends_with(|c: char| c.is_ascii_alphanumeric() || "_+-".contains(c))
        && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"_'+-.".contains(&b))
        && before.split('.').all(label)
        && last.len() >= 2
        && last.bytes().all(|b| b.is_ascii_alphabetic())
}

impl Input for Request {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let email = body.must("email", valid::trimmed(0..=160))?;
        if !is_email(email) {
            return Err(Invalid::Body);
        }
        Ok(Request {
            date: body.must("serviceDate", valid::text(10..=10))?.to_owned(),
            seating: body.must("seating", valid::text(0..=5))?.to_owned(),
            party: body.must("partySize", valid::integer(1..=MOST_PARTY))?,
            name: body.must("name", valid::trimmed(1..=80))?.to_owned(),
            email: email.to_owned(),
            note: body.maybe("note", valid::trimmed(0..=500))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    reason: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    seats_left: Option<i64>,
}

#[derive(Serialize)]
struct Refused {
    error: &'static str,
    code: &'static str,
    detail: Detail,
}

/// An `AppError` with what it says of the reason.
fn refused(
    status: u16,
    code: &'static str,
    error: &'static str,
    reason: &'static str,
    seats_left: Option<i64>,
) -> Result<Reply, Fail> {
    let mut reply = Reply::json(&Refused { error, code, detail: Detail { reason, seats_left } })?;
    reply.status = http::StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(reply)
}

fn invalid(reason: &'static str) -> Result<Reply, Fail> {
    refused(400, "INVALID_INPUT", "Check the form and try again", reason, None)
}

/// `book`. The seats are counted and then taken with no lock, as in Node; two bookings of one address for one sitting
/// are stopped by the index.
async fn book(ctx: Ctx, asked: Request) -> Result<Reply, Fail> {
    let Some(day) = day_of(&asked.date) else { return invalid("malformed") };
    if !serves(day) {
        return invalid("not-a-service-day");
    }
    if asked.date.get(..7) != Some(bookable(At::now()).as_str()) {
        return refused(410, "GONE", "That has expired", "outside-window", None);
    }
    let Some(seating) = SEATINGS.iter().find(|seating| **seating == asked.seating) else { return invalid("seating") };
    let email = js::trim(&asked.email).to_lowercase();
    let tx = ctx.db.begin().await?;
    let sql = r#"select coalesce(sum("partySize"), 0) from rebar_reservation
        where "serviceDate" = $1 and seating = $2 and status = 'booked'"#;
    let args: [&dyn Arg; 2] = [&asked.date, seating];
    let already: i64 = tx.must("rebar.taken", sql, &args).await?.try_get(0)?;
    let left = (COVERS - already).max(0);
    let party = i32::try_from(asked.party).map_err(Fail::broke)?;
    if left < asked.party {
        let why = "Someone else changed this first";
        return refused(409, "CONFLICT", why, "full", Some(left));
    }
    let row = id::cuid();
    let member = ctx.member().map(|user| user.id.clone());
    let note = asked.note.filter(|note| !note.is_empty());
    let name = js::trim(&asked.name);
    let sql = r#"insert into rebar_reservation
        (id, "userId", "serviceDate", seating, "partySize", name, email, note)
        values ($1, $2, $3, $4, $5, $6, $7, $8) returning id, "serviceDate", seating, "partySize""#;
    let args: [&dyn Arg; 8] = [&row, &member, &asked.date, seating, &party, &name, &email, &note];
    let made = match tx.must("rebar.book", sql, &args).await {
        Ok(row) => booking(&row)?,
        // The address holds a table for this sitting already: the index says so.
        Err(fail) if fail.is_unique_violation() => {
            return refused(409, "CONFLICT", "Someone else changed this first", "already-booked", None);
        }
        Err(fail) => return Err(fail),
    };
    tx.commit().await?;
    Reply::json(&made)
}

struct Cancel(String);

impl Input for Cancel {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cancel(valid::object(given.body)?.must("id", valid::text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Cancelled {
    cancelled: bool,
}

async fn cancel(ctx: Ctx, Cancel(id): Cancel) -> Result<Json<Cancelled>, Fail> {
    let member = ctx.me()?.id.clone();
    let sql = r#"update rebar_reservation set status = 'cancelled', "cancelledAt" = $3
        where id = $1 and "userId" = $2 and status = 'booked' returning id"#;
    let args: [&dyn Arg; 3] = [&id, &member, &At::now()];
    let cancelled = !ctx.db.all("rebar.cancel", sql, &args).await?.is_empty();
    Ok(Json(Cancelled { cancelled }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_turns_over_at_midnight_in_gothenburg() {
        let at = |text: &str| bookable(At::parse(text).unwrap());
        assert_eq!(at("2026-01-31T22:59:59Z"), "2026-03");
        assert_eq!(at("2026-01-31T23:00:00Z"), "2026-04");
        assert_eq!((at("2026-03-31T21:59:59Z"), at("2026-03-31T22:00:00Z")), ("2026-05".into(), "2026-06".into()));
        assert_eq!((at("2026-10-31T22:59:59Z"), at("2026-10-31T23:00:00Z")), ("2026-12".into(), "2027-01".into()));
        assert_eq!(at("2026-12-31T23:30:00Z"), "2027-03");
    }

    #[test]
    fn the_restaurant_serves_wednesday_to_saturday() {
        let days: Vec<String> = dates("2027-02").into_iter().take(5).collect();
        assert_eq!(days, ["2027-02-03", "2027-02-04", "2027-02-05", "2027-02-06", "2027-02-10"]);
    }
}
