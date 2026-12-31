//! What is on (`lib/schedule/grid.server.ts`, `lib/calendar/{recurrence,event-model}.ts`, `lib/events/occurrences.ts`) and
//! the admin's slots on it. A member's own half of the calendar draws on their ladder and their bookings, and stays Node's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Arg;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, integer, object, one_of, trimmed};
use crate::zone::{self, Zone};

const MOST_DAYS: i64 = 31;
const MOST_EXPANDED: usize = 120;
const MARGIN: i64 = 40 * DAY;
const KINDS: &[&str] = &[
    "daily-puzzle",
    "tournament",
    "community-event",
    "premiere",
    "featured-build",
    "company-report",
    "season",
    "maintenance",
    "game-night",
];
const REPEATS: &[&str] = &["once", "daily", "weekly"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/schedule", grid)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(Cached::public(60).shared(300)),
        endpoint(Method::GET, "/api/schedule/admin", slots).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/schedule/admin", create).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::DELETE, "/api/schedule/admin", unpublish).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// `z.string().datetime()`: a day and a time to the second, in UTC.
fn moment(text: &str) -> Option<At> {
    let body = text.strip_suffix('Z')?;
    let (clock, fraction) = body.split_once('.').map_or((body, None), |(clock, rest)| (clock, Some(rest)));
    let shaped = clock.len() == 19
        && clock.bytes().enumerate().all(|(at, b)| match at {
            4 | 7 => b == b'-',
            10 => b == b'T',
            13 | 16 => b == b':',
            _ => b.is_ascii_digit(),
        })
        && fraction.is_none_or(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
    if !shaped || zone::parse_key(&clock[..10]).is_none() || &clock[11..13] > "23" {
        return None;
    }
    At::parse(text)
}

// ── The grid ──

struct Window {
    days: Option<i64>,
    from: Option<At>,
}

impl Input for Window {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let from = match given.query.last("from") {
            Some(text) => Some(moment(text).ok_or(Invalid::Query)?),
            None => None,
        };
        Ok(Window { days: given.query.integer("days", 1..=MOST_DAYS)?, from })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Occurrence {
    slot_id: String,
    kind: String,
    title: String,
    href: Option<String>,
    starts_at: At,
    ends_at: At,
}

#[derive(Serialize)]
struct Day {
    day: At,
    occurrences: Vec<Occurrence>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Grid {
    from: At,
    days: i64,
    next: Option<Occurrence>,
    by_day: Vec<Day>,
}

struct Series {
    rule: String,
    zone: Zone,
    first: At,
    until: Option<At>,
}

/// The day of a month that is its `n`th of a weekday (0 is Sunday), 5 for the last. `first` is the month's first day.
fn nth_weekday(first: i64, after: i64, weekday: i64, n: i64) -> i64 {
    let weekday_of = |day: i64| (day + 4).rem_euclid(7);
    let hit = 1 + (weekday - weekday_of(first) + 7) % 7;
    if n >= 5 {
        let day = hit + 28;
        return if day > after - first { day - 7 } else { day };
    }
    hit + (n - 1) * 7
}

/// The first day of the month `months` months after the year 0, as days since 1970.
fn month_start(months: i64) -> i64 {
    let text = format!("{:04}-{:02}-01", months.div_euclid(12), months.rem_euclid(12) + 1);
    zone::parse_key(&text).unwrap_or(0)
}

impl Series {
    /// `occurrencesBetween`: the starts within `from` and `to`, the oldest first.
    async fn between(&self, ctx: &Ctx, from: At, to: At) -> Result<Vec<At>, Fail> {
        let hard_end = self.until.map_or(to.0, |until| to.0.min(until.0 + DAY - 1));
        let local = self.first.0 + self.zone.offset_at(&ctx.app, self.first.0).await?;
        let day = local.div_euclid(DAY);
        // The wall clock is read to the minute.
        let clock = local.rem_euclid(DAY) / 60_000 * 60_000;
        let delta = from.0 - self.first.0;
        let step = match self.rule.as_str() {
            "D" => DAY,
            "W" => 7 * DAY,
            _ => 31 * DAY,
        };
        let start = if delta <= 0 { 0 } else { (delta / step - 1).max(0) };
        let (year, month, date) = At(day * DAY).date();
        let weekday = (day + 4).rem_euclid(7);
        let mut out = Vec::new();
        let mut k = start;
        while out.len() < MOST_EXPANDED {
            let on = match self.rule.as_str() {
                "D" => day + k,
                "W" => day + 7 * k,
                _ => {
                    let months = year * 12 + month - 1 + k;
                    let first = month_start(months);
                    let n = ((date + 6) / 7).min(5);
                    first + nth_weekday(first, month_start(months + 1), weekday, n) - 1
                }
            };
            let at = self.zone.wall_to_utc(&ctx.app, on * DAY + clock).await?;
            if at.0 > hard_end {
                break;
            }
            if at >= from {
                out.push(at);
            }
            if k - start > 5000 {
                break;
            }
            k += 1;
        }
        Ok(out)
    }
}

struct Moved {
    skip: bool,
    starts: Option<At>,
    ends: Option<At>,
}

async fn events(ctx: &Ctx, from: At, to: At) -> Result<Vec<Occurrence>, Fail> {
    let sql = r#"select e.id, e.kind, e.title, e.href, e."hostId", e."pollId", e."startsAt", e."endsAt", e.recurrence,
            e."recurUntil", e."recurTz", c.slug
        from event e left join community c on c.id = e."communityId"
        where e.visibility::text = 'PUBLIC' and e."canceledAt" is null
          and (e."communityId" is null or not c."isPrivate")
          and ((e.recurrence is null and e."startsAt" >= $1 and e."startsAt" <= $2)
            or (e.recurrence is not null and e."startsAt" <= $2
                and (e."recurUntil" is null or e."recurUntil" >= $3)))
        order by e."startsAt" asc, e.id asc limit 300"#;
    let args: [&dyn Arg; 3] = [&from, &to, &from.plus(-DAY)];
    let rows = ctx.db.all("event.grid", sql, &args).await?;
    let repeating: Vec<String> = rows
        .iter()
        .filter(|row| row.try_get::<_, Option<&str>>(8).ok().flatten().is_some_and(|rule| !rule.is_empty()))
        .map(|row| row.try_get(0))
        .collect::<Result<_, _>>()?;
    let mut overrides: HashMap<String, HashMap<At, Moved>> = HashMap::new();
    if !repeating.is_empty() {
        let sql = r#"select "eventId", "occurrenceAt", kind, "startsAt", "endsAt" from event_occurrence_override
            where "eventId" = any($1) order by "occurrenceAt" asc, id asc"#;
        for row in ctx.db.all("eventOccurrenceOverride.of", sql, &[&repeating]).await? {
            let moved =
                Moved { skip: row.try_get::<_, &str>(2)? == "skip", starts: row.try_get(3)?, ends: row.try_get(4)? };
            overrides.entry(row.try_get(0)?).or_default().insert(row.try_get(1)?, moved);
        }
    }
    let mut out = Vec::new();
    for row in &rows {
        out.extend(occurrences(ctx, row, &overrides, from, to).await?);
    }
    Ok(out)
}

async fn occurrences(
    ctx: &Ctx,
    row: &Row,
    overrides: &HashMap<String, HashMap<At, Moved>>,
    from: At,
    to: At,
) -> Result<Vec<Occurrence>, Fail> {
    let id: String = row.try_get(0)?;
    let kind: String = row.try_get(1)?;
    let filled = |at: usize| -> Result<Option<String>, Fail> {
        Ok(row.try_get::<_, Option<String>>(at)?.filter(|text| !text.is_empty()))
    };
    // `eventHref`.
    let href = match (filled(3)?, filled(4)?, filled(5)?, filled(11)?) {
        (Some(href), ..) => href,
        _ if kind == "game-night" => "/calendar#game-night".to_owned(),
        (_, Some(host), ..) if kind == "office-hours" => format!("/office-hours/{host}"),
        (_, _, Some(poll), _) => format!("/when/{poll}"),
        (_, _, _, Some(slug)) => format!("/c/{slug}"),
        _ => "/communities?tab=events".to_owned(),
    };
    let first: At = row.try_get(6)?;
    let ends: Option<At> = row.try_get(7)?;
    let span = ends.map_or(0, |ends| (ends.0 - first.0).max(0));
    let series = match row.try_get::<_, Option<&str>>(8)? {
        Some(rule @ ("D" | "W" | "M")) => {
            let zone = match filled(10)? {
                // Whether a text that is no zone here is one at all, Node says.
                Some(name) => Zone::find(&ctx.app, &name).await?.ok_or(Fail::Node)?,
                None => Zone::UTC,
            };
            Some(Series { rule: rule.to_owned(), zone, first, until: row.try_get(9)? })
        }
        _ => None,
    };
    let starts = async |from: At, to: At| -> Result<Vec<At>, Fail> {
        match &series {
            Some(series) => series.between(ctx, from, to).await,
            None => Ok(if first >= from && first <= to { vec![first] } else { Vec::new() }),
        }
    };
    let title: String = row.try_get(2)?;
    let kind = if kind == "event" { "community-event".to_owned() } else { kind };
    let made = |starts_at: At, ends_at: At| Occurrence {
        slot_id: id.clone(),
        kind: kind.clone(),
        title: title.clone(),
        href: Some(href.clone()),
        starts_at,
        ends_at,
    };
    let Some(moved) = overrides.get(&id) else {
        return Ok(starts(from, to).await?.into_iter().map(|at| made(at, at.plus(span))).collect());
    };
    // Skipped dates leave and moved ones appear where they now are: expanded a little wider, then cut to the window.
    let mut out = Vec::new();
    for at in starts(from.plus(-MARGIN), to.plus(MARGIN)).await? {
        let (starts_at, ends_at) = match moved.get(&at) {
            Some(change) if change.skip => continue,
            Some(change) => {
                let starts = change.starts.unwrap_or(at);
                (starts, change.ends.unwrap_or(starts.plus(span)))
            }
            None => (at, at.plus(span)),
        };
        out.push(made(starts_at, ends_at));
    }
    out.sort_by_key(|occurrence| occurrence.starts_at);
    out.retain(|occurrence| occurrence.starts_at >= from && occurrence.starts_at <= to);
    Ok(out)
}

async fn grid(ctx: Ctx, asked: Window) -> Result<Json<Grid>, Fail> {
    let from = asked.from.unwrap_or_else(At::now);
    let days = asked.days.unwrap_or(7);
    let start = At(from.0.div_euclid(DAY) * DAY);
    let end = start.plus(days * DAY);
    let tournaments_sql = r#"select id, name, "startsAt" from tournament where "startsAt" >= $1 and "startsAt" <= $2
        order by "startsAt" asc, id asc limit 100"#;
    let args: [&dyn Arg; 2] = [&start, &end];
    let (mut all, tournaments) =
        tokio::try_join!(events(&ctx, start, end), ctx.db.all("tournament.grid", tournaments_sql, &args),)?;
    for row in &tournaments {
        let id: String = row.try_get(0)?;
        let starts_at: At = row.try_get(2)?;
        all.push(Occurrence {
            slot_id: format!("tournament:{id}"),
            kind: "tournament".to_owned(),
            title: row.try_get(1)?,
            href: Some(format!("/tournaments/{id}")),
            starts_at,
            ends_at: starts_at.plus(90 * 60_000),
        });
    }
    all.sort_by_key(|occurrence| occurrence.starts_at);
    let next = all.iter().find(|occurrence| occurrence.ends_at >= from).cloned();
    let mut by_day: Vec<Day> = (0..days).map(|n| Day { day: start.plus(n * DAY), occurrences: Vec::new() }).collect();
    for occurrence in all {
        let index = (occurrence.starts_at.0 - start.0).div_euclid(DAY);
        if let Some(day) = usize::try_from(index).ok().and_then(|index| by_day.get_mut(index)) {
            day.occurrences.push(occurrence);
        }
    }
    Ok(Json(Grid { from: start, days, next, by_day }))
}

// ── The admin's slots ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Slot {
    id: String,
    kind: String,
    title: String,
    href: Option<String>,
    starts_at: At,
    duration_minutes: i64,
    recurrence: &'static str,
    until: Option<At>,
    published: bool,
    created_by_id: Option<String>,
    created_at: At,
    updated_at: At,
}

const SLOT: &str = r#"id, kind, title, href, "startsAt", "endsAt", recurrence, "recurUntil", visibility::text,
    "createdById", "createdAt", "updatedAt""#;

fn slot(row: &Row) -> Result<Slot, Fail> {
    let starts_at: At = row.try_get(4)?;
    let ends: Option<At> = row.try_get(5)?;
    let span = ends.map_or(0, |ends| (ends.0 - starts_at.0).max(0));
    Ok(Slot {
        id: row.try_get(0)?,
        kind: row.try_get(1)?,
        title: row.try_get(2)?,
        href: row.try_get(3)?,
        starts_at,
        // `Math.round`.
        duration_minutes: (span + 30_000) / 60_000,
        recurrence: match row.try_get::<_, Option<&str>>(6)? {
            Some("D") => "daily",
            Some("W") => "weekly",
            _ => "once",
        },
        until: row.try_get::<_, Option<At>>(7)?.map(|until| until.plus(DAY - 1)),
        published: row.try_get::<_, &str>(8)? == "PUBLIC",
        created_by_id: row.try_get(9)?,
        created_at: row.try_get(10)?,
        updated_at: row.try_get(11)?,
    })
}

#[derive(Serialize)]
struct Slots {
    slots: Vec<Slot>,
}

async fn slots(ctx: Ctx, (): ()) -> Result<Json<Slots>, Fail> {
    let sql = format!(
        r#"select {SLOT} from event where owner::text = 'PLATFORM' and kind <> 'game-night'
            order by "startsAt" desc, id asc limit 200"#
    );
    let rows = ctx.db.all("event.slots", &sql, &[]).await?;
    Ok(Json(Slots { slots: rows.iter().map(slot).collect::<Result<_, Fail>>()? }))
}

struct NewSlot {
    kind: &'static str,
    title: String,
    href: Option<String>,
    starts_at: At,
    minutes: i64,
    repeat: &'static str,
    until: Option<At>,
}

fn dated(value: &Any) -> Result<At, No> {
    value.as_str().and_then(moment).ok_or(No)
}

impl Input for NewSlot {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewSlot {
            kind: fields.must("kind", one_of(KINDS))?,
            title: fields.must("title", trimmed(1..=120))?.to_owned(),
            href: fields.nullable("href", trimmed(0..=200))?.flatten().map(str::to_owned),
            starts_at: fields.must("startsAt", dated)?,
            minutes: fields.maybe("durationMinutes", integer(0..=24 * 60))?.unwrap_or(0),
            repeat: fields.maybe("recurrence", one_of(REPEATS))?.unwrap_or("once"),
            until: fields.nullable("until", dated)?.flatten(),
        })
    }
}

async fn create(ctx: Ctx, new: NewSlot) -> Result<Json<Slot>, Fail> {
    let me = ctx.me()?.id.clone();
    let rule = match new.repeat {
        "daily" => Some("D"),
        "weekly" => Some("W"),
        _ => None,
    };
    let ends = (new.minutes > 0).then(|| new.starts_at.plus(new.minutes * 60_000));
    let until = new.until.filter(|_| rule.is_some()).map(|until| until.plus(1 - DAY));
    let sql = format!(
        r#"insert into event (id, owner, kind, title, href, "startsAt", "endsAt", recurrence, "recurTz", "recurUntil",
                "createdById", "updatedAt")
            values ($1, 'PLATFORM', $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) returning {SLOT}"#
    );
    let tz = rule.map(|_| "UTC");
    let args: [&dyn Arg; 11] = [
        &id::cuid(),
        &new.kind,
        &js::trim(&new.title).to_owned(),
        &new.href,
        &new.starts_at,
        &ends,
        &rule,
        &tz,
        &until,
        &me,
        &At::now(),
    ];
    let row = ctx.db.one("event.createSlot", &sql, &args).await?.ok_or_else(|| Fail::broke("no row"))?;
    Ok(Json(slot(&row)?))
}

struct Slotted(String);

impl Input for Slotted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Slotted(object(given.body)?.must("id", crate::valid::text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Unpublished {
    unpublished: bool,
}

async fn unpublish(ctx: Ctx, Slotted(id): Slotted) -> Result<Reply, Fail> {
    let sql = r#"update event set visibility = 'DRAFT', "updatedAt" = $2
        where id = $1 and owner::text = 'PLATFORM' and kind <> 'game-night' returning 1"#;
    let rows = ctx.db.all("event.unpublish", sql, &[&id, &At::now()]).await?;
    Reply::json(&Unpublished { unpublished: !rows.is_empty() })
}
