//! Around a deck: its pace (`lib/study/pace.server.ts`), the member's statistics (`stats.server.ts`), the daily reminder
//! (`reminders.server.ts`), ratings (`deck-ratings.server.ts`) and the editors (`deck-editors.server.ts`). Inviting and
//! accepting tell somebody, and stay Node's.

use std::collections::{BTreeSet, HashMap};

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use super::decks::{self, NAME, NAMED, Named, Rating, rating, role};
use super::review::{self, Pace, REVIEWABLE};
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, boolean, integer, object, text};

use crate::zone::{self, Zone};

const FORECAST_DAYS: i64 = 30;
const HEATMAP_DAYS: i64 = 365;
const NEEDED_REVIEWS: i64 = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/study/decks/$id/pace", pace).limit(READ),
        endpoint(Method::PATCH, "/api/study/decks/$id/pace", set_pace).limit(WRITE),
        endpoint(Method::GET, "/api/study/stats", stats).limit(READ),
        endpoint(Method::GET, "/api/study/reminders", reminder).limit(READ),
        endpoint(Method::PUT, "/api/study/reminders", save_reminder).limit(WRITE),
        endpoint(Method::GET, "/api/study/decks/$id/rating", my_rating).limit(READ),
        endpoint(Method::PUT, "/api/study/decks/$id/rating", rate).limit(WRITE),
        endpoint(Method::DELETE, "/api/study/decks/$id/rating", unrate).limit(WRITE),
        endpoint(Method::GET, "/api/study/decks/$id/editors", editors).limit(READ),
        endpoint(Method::DELETE, "/api/study/decks/$id/editors/$userId", remove_editor).limit(WRITE),
        endpoint(Method::POST, "/api/study/decks/$id/leave", leave).limit(WRITE),
        endpoint(Method::GET, "/api/study/decks/$id/suggestions", suggestions).limit(READ),
        endpoint(Method::DELETE, "/api/study/suggestions/$id", withdraw).limit(WRITE),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

const DONE: Json<Success> = Json(Success { success: true });

// ── The pace ──

struct Settings {
    per_day: Option<i32>,
    test_date: Option<String>,
    extra_day: Option<String>,
    extra: i32,
}

impl Settings {
    fn pace(&self) -> Pace<'_> {
        Pace { per_day: self.per_day, extra_day: self.extra_day.as_deref(), extra: self.extra }
    }
}

async fn settings(ctx: &Ctx, me: &str, deck: &str) -> Result<Option<Settings>, Fail> {
    let sql = r#"select "newPerDay", "testDate", "extraNewDay", "extraNew" from flashcard_deck
        where id = $1 and "userId" = $2"#;
    let Some(row) = ctx.db.one("flashcardDeck.pace", sql, &[&deck.to_owned(), &me.to_owned()]).await? else {
        return Ok(None);
    };
    Ok(Some(Settings {
        per_day: row.try_get(0)?,
        test_date: row.try_get(1)?,
        extra_day: row.try_get(2)?,
        extra: row.try_get(3)?,
    }))
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum TestState {
    Passed,
    Today,
    Upcoming {
        #[serde(rename = "daysLeft")]
        days_left: i64,
        suggested: i64,
    },
}

#[derive(Serialize)]
struct Ahead {
    date: String,
    scheduled: i64,
    fresh: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PaceView {
    new_per_day: Option<i32>,
    test_date: Option<String>,
    today: String,
    new_remaining: i64,
    introduced_today: i64,
    extra_today: i64,
    test_state: Option<TestState>,
    forecast: Vec<Ahead>,
}

/// The cards due on each local day, overdue ones on `today`, for `days` days (`forecast`).
fn bucket(rows: &[Row], today: i64, days: i64) -> Result<Vec<i64>, Fail> {
    let mut out = vec![0; days as usize];
    for row in rows {
        let day: String = row.try_get(0)?;
        let count: i64 = row.try_get(1)?;
        let at = zone::parse_key(&day).map_or(0, |day| (day - today).max(0));
        if let Some(slot) = out.get_mut(at as usize) {
            *slot += count;
        }
    }
    Ok(out)
}

/// The cards of `me` due before `end`, by the day of the zone, which the database reads as Node's query gives it.
async fn due_days(ctx: &Ctx, me: &str, deck: Option<&str>, tz: &str, end: At) -> Result<Vec<Row>, Fail> {
    let mut sql = Sql::new("");
    let (tz, who, end) = (sql.arg(tz.to_owned()), sql.arg(me.to_owned()), sql.arg(end));
    sql.push(&format!(
        r#"select to_char(((r."dueAt" at time zone 'UTC') at time zone {tz}::text)::date, 'YYYY-MM-DD'), count(*)
            from flashcard_review r join flashcard c on c.id = r."cardId"
            where r."userId" = {who} and r."suspendedAt" is null and r."dueAt" < {end}"#
    ));
    if let Some(deck) = deck {
        let deck = sql.arg(deck.to_owned());
        sql.push(&format!(r#" and c."deckId" = {deck}"#));
    }
    sql.push(" group by 1");
    sql.all(&ctx.db, "flashcardReview.dueDays").await
}

struct Zoned(Option<String>);

impl Input for Zoned {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Zoned(given.query.text("tz", 1..=64)?.map(str::to_owned)))
    }
}

async fn pace(ctx: Ctx, Zoned(tz): Zoned) -> Result<Json<PaceView>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let held = settings(&ctx, &me, &deck).await?.ok_or_else(not_found)?;
    let zone = review::read_zone(&ctx, tz.as_deref()).await?;
    let now = At::now();
    let today = zone.day_of(&ctx.app, now).await?;
    let key = zone::key(today);
    let end = zone.wall_to_utc(&ctx.app, (today + 7) * DAY).await?;

    let sql = format!(
        r#"select count(*) from flashcard c where c."deckId" = $1 and {REVIEWABLE}
            and not exists (select 1 from flashcard_review r where r."cardId" = c.id and r."userId" = $2)"#
    );
    let remaining: i64 = match ctx.db.one("flashcard.newRemaining", &sql, &[&deck, &me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    let due = due_days(&ctx, &me, Some(&deck), tz.as_deref().unwrap_or("UTC"), end).await?;
    let introduced = match held.per_day {
        Some(_) => {
            let start = zone.wall_to_utc(&ctx.app, today * DAY).await?;
            review::introduced(&ctx, &me, std::slice::from_ref(&deck), start).await?.get(&deck).copied().unwrap_or(0)
        }
        None => 0,
    };
    let scheduled = bucket(&due, today, 7)?;
    // `newCardForecast`: what is left of today's allowance, then the full pace, never more than is new.
    let mut left = remaining.max(0);
    let forecast = (0..7)
        .map(|day| {
            let fresh = held.per_day.map_or(0, |per_day| {
                let room = match day {
                    0 => held.pace().allowance(&key, introduced).unwrap_or(0),
                    _ => i64::from(per_day),
                };
                let fresh = left.min(room);
                left -= fresh;
                fresh
            });
            Ahead { date: zone::key(today + day), scheduled: scheduled[day as usize], fresh }
        })
        .collect();
    let test_state = held.test_date.as_deref().filter(|date| !date.is_empty()).map(|date| {
        let days = zone::parse_key(date).map_or(0, |test| test - today);
        match days {
            0 => TestState::Today,
            _ if days < 0 => TestState::Passed,
            _ => TestState::Upcoming { days_left: days, suggested: ((remaining.max(0) + days - 1) / days).min(200) },
        }
    });
    Ok(Json(PaceView {
        new_per_day: held.per_day,
        extra_today: held.pace().extra_on(&key),
        test_date: held.test_date.clone(),
        today: key,
        new_remaining: remaining,
        introduced_today: introduced,
        test_state,
        forecast,
    }))
}

struct NewPace {
    per_day: Option<Option<i32>>,
    test_date: Option<Option<String>>,
    learn_more: bool,
    tz: Option<String>,
}

fn dated(value: &Any) -> Result<String, No> {
    let day = value.as_str().ok_or(No)?;
    let shaped = day.len() == 10
        && day.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
    if shaped { Ok(day.to_owned()) } else { Err(No) }
}

impl Input for NewPace {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let asked = NewPace {
            per_day: fields.nullable("newPerDay", |value| integer(0..=200)(value).map(|n| n as i32))?,
            test_date: fields.nullable("testDate", dated)?,
            learn_more: fields.maybe("learnMore", |value| value.as_bool().filter(|yes| *yes).ok_or(No))?.is_some(),
            tz: fields.maybe("tz", |value| text(1..=64)(value).map(str::to_owned))?,
        };
        let empty = asked.per_day.is_none() && asked.test_date.is_none();
        let fits = if asked.learn_more { empty } else { !empty };
        if fits { Ok(asked) } else { Err(Invalid::Body) }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Paced {
    success: bool,
    new_per_day: Option<i32>,
    test_date: Option<String>,
    extra_today: i64,
}

async fn set_pace(ctx: Ctx, asked: NewPace) -> Result<Json<Paced>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let zone = match &asked.tz {
        Some(name) => Zone::find(&ctx.app, name).await?.unwrap_or(Zone::UTC),
        None => Zone::UTC,
    };
    let now = At::now();
    let today = zone.day_of(&ctx.app, now).await?;
    let key = zone::key(today);
    if asked.learn_more {
        let base = r#"where id = $1 and "userId" = $2 and "newPerDay" is not null"#;
        let args: [&dyn Arg; 4] = [&deck, &me, &key, &now];
        let same = format!(
            r#"update flashcard_deck set "extraNew" = "extraNew" + 10, "updatedAt" = $4 {base} and "extraNewDay" = $3
                returning id"#
        );
        if ctx.db.all("flashcardDeck.learnMore", &same, &args).await?.is_empty() {
            let other = format!(
                r#"update flashcard_deck set "extraNewDay" = $3, "extraNew" = 10, "updatedAt" = $4 {base}
                    and ("extraNewDay" is null or "extraNewDay" <> $3) returning id"#
            );
            if ctx.db.all("flashcardDeck.learnMore", &other, &args).await?.is_empty() {
                return Err(not_found());
            }
        }
    } else {
        if let Some(Some(date)) = &asked.test_date
            && !(zone::parse_key(date).is_some() && *date >= key)
        {
            return Err(Reply::error(400, "Invalid test date").into());
        }
        let mut sql = Sql::new(r#"update flashcard_deck set "updatedAt" = "#);
        let at = sql.arg(now);
        sql.push(&at);
        if let Some(per_day) = asked.per_day {
            let place = sql.arg(per_day);
            sql.push(&format!(r#", "newPerDay" = {place}"#));
        }
        if let Some(date) = asked.test_date {
            let place = sql.arg(date);
            sql.push(&format!(r#", "testDate" = {place}"#));
        }
        let (id, who) = (sql.arg(deck.clone()), sql.arg(me.clone()));
        sql.push(&format!(r#" where id = {id} and "userId" = {who} returning id"#));
        if sql.all(&ctx.db, "flashcardDeck.setPace").await?.is_empty() {
            return Err(not_found());
        }
    }
    let held = settings(&ctx, &me, &deck).await?;
    Ok(Json(Paced {
        success: true,
        extra_today: held.as_ref().map_or(0, |held| held.pace().extra_on(&key)),
        new_per_day: held.as_ref().and_then(|held| held.per_day),
        test_date: held.and_then(|held| held.test_date),
    }))
}

// ── Statistics ──

struct Asked {
    deck: Option<String>,
    tz: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked {
            deck: given.query.text("deckId", 1..=64)?.map(str::to_owned),
            tz: given.query.text("tz", 1..=64)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Counted {
    date: String,
    count: i64,
}

#[derive(Serialize)]
struct Streak {
    current: i64,
    longest: i64,
}

#[derive(Serialize)]
struct Retention {
    rate: Option<f64>,
    samples: i64,
}

#[derive(Serialize)]
struct Ages {
    young: Retention,
    mature: Retention,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeckStats {
    id: String,
    title: String,
    cards: i64,
    new_cards: i64,
    learning: i64,
    young: i64,
    mature: i64,
    due_today: i64,
    last_studied: Option<At>,
}

#[derive(Serialize)]
struct Stats {
    today: String,
    since: Option<String>,
    days: Vec<Counted>,
    streak: Streak,
    forecast: Vec<Counted>,
    retention: Ages,
    decks: Vec<DeckStats>,
}

fn streak(days: &BTreeSet<i64>, today: i64) -> Streak {
    let (mut longest, mut run, mut previous) = (0, 0, None);
    for &day in days {
        run = if previous == Some(day - 1) { run + 1 } else { 1 };
        longest = longest.max(run);
        previous = Some(day);
    }
    let mut at = if days.contains(&today) { today } else { today - 1 };
    let mut current = 0;
    while days.contains(&at) {
        current += 1;
        at -= 1;
    }
    Streak { current, longest }
}

async fn stats(ctx: Ctx, asked: Asked) -> Result<Json<Stats>, Fail> {
    let me = ctx.me()?.id.clone();
    let tz = asked.tz.unwrap_or_else(|| "UTC".to_owned());
    // Whether a text that is no zone here is one at all, Node says.
    let zone = Zone::find(&ctx.app, &tz).await?.ok_or(Fail::Node)?;
    let now = At::now();
    let today = zone.day_of(&ctx.app, now).await?;
    let since = now.plus(-(HEATMAP_DAYS + 1) * DAY);
    let since30 = now.plus(-30 * DAY);
    let end = now.plus((FORECAST_DAYS + 1) * DAY);
    let deck = asked.deck;
    let only = |column: &str, at: &str| if deck.is_some() { format!(" and {column} = {at}") } else { String::new() };
    let edits = r#"exists (select 1 from deck_editor e where e."deckId" = d.id and e."userId" = $1
        and e.status = 'accepted' and not exists (select 1 from "user" u where u.id = e."userId" and u."bannedUntil" > now()))"#;

    let days_sql = format!(
        r#"select to_char((("reviewedAt" at time zone 'UTC') at time zone $2::text)::date, 'YYYY-MM-DD'), count(*)
            from flashcard_review_log where "userId" = $1 and "reviewedAt" >= $3{} group by 1"#,
        only(r#""deckId""#, "$4")
    );
    let first_sql = format!(
        r#"select "reviewedAt" from flashcard_review_log where "userId" = $1{} order by "reviewedAt" asc, id asc limit 1"#,
        only(r#""deckId""#, "$2")
    );
    let kept_sql = format!(
        r#"select case when prev >= 21 then 'mature' else 'young' end, count(*), count(*) filter (where grade >= 1)
            from (select grade, "reviewedAt",
                    lag("intervalDays") over (partition by "cardId" order by "reviewedAt", id) as prev
                from flashcard_review_log where "userId" = $1{}) x
            where "reviewedAt" >= $2 and prev >= 1 group by 1"#,
        only(r#""deckId""#, "$3")
    );
    let decks_sql = format!(
        r#"select d.id, d.title, count(c.id),
                count(*) filter (where r.id is null),
                count(*) filter (where r.id is not null and r."intervalDays" < 1),
                count(*) filter (where r.id is not null and r."intervalDays" between 1 and 20),
                count(*) filter (where r.id is not null and r."intervalDays" >= 21),
                count(*) filter (where r.id is null or (r."suspendedAt" is null and r."dueAt" <= now()))
            from flashcard_deck d
            join flashcard c on c."deckId" = d.id and not (c.kind = 'cloze' and c."sourceId" is null)
                and not (c.kind = 'occlusion' and c."sourceId" is null)
            left join flashcard_review r on r."cardId" = c.id and r."userId" = $1
            where (d."isPublic" or d."userId" = $1 or {edits})
              and (d."userId" = $1 or {edits}
                   or exists (select 1 from flashcard_review x join flashcard xc on xc.id = x."cardId"
                       where x."userId" = $1 and xc."deckId" = d.id))
            group by d.id, d.title order by d.title"#
    );
    let last_sql = r#"select "deckId", max("reviewedAt") from flashcard_review_log where "userId" = $1 group by 1"#;
    let owned = |deck: &Option<String>| deck.clone().unwrap_or_default();
    let (picked, extra) = (owned(&deck), usize::from(deck.is_some()));
    let days_args: [&dyn Arg; 4] = [&me, &tz, &since, &picked];
    let first_args: [&dyn Arg; 2] = [&me, &picked];
    let kept_args: [&dyn Arg; 3] = [&me, &since30, &picked];
    let (day_rows, first, kept, due, deck_rows, last) = tokio::try_join!(
        ctx.db.all("flashcardReviewLog.days", &days_sql, &days_args[..3 + extra]),
        ctx.db.all("flashcardReviewLog.first", &first_sql, &first_args[..1 + extra]),
        ctx.db.all("flashcardReviewLog.retention", &kept_sql, &kept_args[..2 + extra]),
        due_days(&ctx, &me, deck.as_deref(), &tz, end),
        ctx.db.all("flashcardDeck.stats", &decks_sql, &first_args[..1]),
        ctx.db.all("flashcardReviewLog.last", last_sql, &first_args[..1]),
    )?;

    let mut days: Vec<(i64, i64)> = Vec::new();
    for row in &day_rows {
        let key: String = row.try_get(0)?;
        if let Some(day) = zone::parse_key(&key).filter(|day| *day > today - HEATMAP_DAYS && *day <= today) {
            days.push((day, row.try_get(1)?));
        }
    }
    days.sort_unstable();
    let since = match first.first() {
        Some(row) => Some(zone::key(zone.day_of(&ctx.app, row.try_get(0)?).await?)),
        None => None,
    };
    let of = |kind: &str| -> Result<Retention, Fail> {
        for row in &kept {
            if row.try_get::<_, &str>(0)? == kind {
                let (samples, passed): (i64, i64) = (row.try_get(1)?, row.try_get(2)?);
                let rate = (samples >= 20).then_some(passed as f64 / samples as f64);
                return Ok(Retention { rate, samples });
            }
        }
        Ok(Retention { rate: None, samples: 0 })
    };
    let mut studied: HashMap<String, At> = HashMap::new();
    for row in &last {
        studied.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let decks = deck_rows
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            Ok(DeckStats {
                last_studied: studied.get(&id).copied(),
                title: row.try_get(1)?,
                cards: row.try_get(2)?,
                new_cards: row.try_get(3)?,
                learning: row.try_get(4)?,
                young: row.try_get(5)?,
                mature: row.try_get(6)?,
                due_today: row.try_get(7)?,
                id,
            })
        })
        .collect::<Result<_, Fail>>()?;
    let forecast = bucket(&due, today, FORECAST_DAYS)?;
    Ok(Json(Stats {
        today: zone::key(today),
        since,
        streak: streak(&days.iter().map(|(day, _)| *day).collect(), today),
        days: days.into_iter().map(|(day, count)| Counted { date: zone::key(day), count }).collect(),
        forecast: (today..).zip(forecast).map(|(day, count)| Counted { date: zone::key(day), count }).collect(),
        retention: Ages { young: of("young")?, mature: of("mature")? },
        decks,
    }))
}

// ── The daily reminder ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    enabled: bool,
    time: String,
    time_zone: String,
    next_at: Option<At>,
    paused: bool,
}

#[derive(Serialize)]
struct Reminded {
    reminder: Option<Reminder>,
}

/// The row as `toSettings` shows it.
fn shown(row: &Row) -> Result<Reminder, Fail> {
    let (enabled, paused): (bool, bool) = (row.try_get(0)?, row.try_get(4)?);
    let next: Option<At> = row.try_get(3)?;
    Ok(Reminder {
        enabled,
        time: row.try_get(1)?,
        time_zone: row.try_get(2)?,
        next_at: next.filter(|_| enabled && !paused),
        paused,
    })
}

const REMINDER: &str = r#"enabled, "localTime", "timeZone", "nextAt", paused"#;

async fn read_reminder(ctx: &Ctx, me: &str) -> Result<Option<Reminder>, Fail> {
    let sql = format!(r#"select {REMINDER} from flashcard_reminder where "userId" = $1"#);
    ctx.db.one("flashcardReminder.byUser", &sql, &[&me.to_owned()]).await?.map(|row| shown(&row)).transpose()
}

async fn reminder(ctx: Ctx, (): ()) -> Result<Json<Reminded>, Fail> {
    Ok(Json(Reminded { reminder: read_reminder(&ctx, &ctx.me()?.id).await? }))
}

struct Reminding {
    enabled: bool,
    time: String,
    /// Hour and minute of `time`.
    clock: i64,
    zone: String,
    resume: bool,
}

/// `HH:MM` on the 15-minute grid, as minutes since midnight.
fn grid(time: &str) -> Option<i64> {
    let (hour, minute) = time.split_once(':')?;
    let digits = |part: &str| part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(hour) || !digits(minute) {
        return None;
    }
    let (hour, minute): (i64, i64) = (hour.parse().ok()?, minute.parse().ok()?);
    (hour < 24 && minute < 60 && minute % 15 == 0).then_some(hour * 60 + minute)
}

impl Input for Reminding {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let time = fields.must("time", |value| value.as_str().ok_or(No))?;
        Ok(Reminding {
            enabled: fields.must("enabled", boolean)?,
            clock: grid(time).ok_or(Invalid::Body)?,
            time: time.to_owned(),
            zone: fields.must("timeZone", text(1..=64))?.to_owned(),
            resume: fields.maybe("resume", boolean)?.unwrap_or(false),
        })
    }
}

async fn save_reminder(ctx: Ctx, asked: Reminding) -> Result<Json<Reminded>, Fail> {
    let me = ctx.me()?.id.clone();
    // Node refuses an unknown zone with the body. What it knows and the database does not is refused here too.
    let Some(zone) = Zone::find(&ctx.app, &asked.zone).await? else {
        return Err(Reply::error(400, "Invalid input").into());
    };
    let existing = read_reminder(&ctx, &me).await?;
    let resume = asked.resume || (asked.enabled && !existing.as_ref().is_some_and(|held| held.enabled));
    let paused = !resume && existing.as_ref().is_some_and(|held| held.paused);
    let now = At::now();
    let mut next = None;
    if asked.enabled && !paused {
        let today = zone.day_of(&ctx.app, now).await?;
        // `nextReminderMs`: today's reading may have passed.
        for day in today..today + 3 {
            let at = zone.wall_to_utc(&ctx.app, day * DAY + asked.clock * 60_000).await?;
            if at > now {
                next = Some(at);
                break;
            }
        }
        if next.is_none() {
            return Err(Fail::broke("no reminder instant found"));
        }
    }
    let reset = if resume { r#", "sentSinceReview" = 0"# } else { "" };
    let sql = format!(
        r#"insert into flashcard_reminder ("userId", enabled, "localTime", "timeZone", "nextAt", paused, "updatedAt")
            values ($1, $2, $3, $4, $5, $6, $7)
            on conflict ("userId") do update set enabled = excluded.enabled, "localTime" = excluded."localTime",
                "timeZone" = excluded."timeZone", "nextAt" = excluded."nextAt", paused = excluded.paused,
                "updatedAt" = excluded."updatedAt"{reset}
            returning {REMINDER}"#
    );
    let args: [&dyn Arg; 7] = [&me, &asked.enabled, &asked.time, &asked.zone, &next, &paused, &now];
    let row = ctx.db.one("flashcardReminder.upsert", &sql, &args).await?.ok_or_else(|| Fail::broke("no row"))?;
    Ok(Json(Reminded { reminder: Some(shown(&row)?) }))
}

// ── Ratings ──

fn deck_gone() -> Fail {
    Reply::code(404, "STUDY_DECK_NOT_FOUND", "Deck not found").into()
}

struct Facts {
    sum: i32,
    count: i32,
    copies: i32,
    unavailable: bool,
    eligibility: &'static str,
    reviews: i64,
    stars: Option<i32>,
}

/// `readFacts`: None when the deck is not one they may meet as a member.
async fn facts(ctx: &Ctx, me: &str, deck: &str) -> Result<Option<Facts>, Fail> {
    let sql = r#"select "userId", "ratingSum", "ratingCount", "copyCount" from flashcard_deck
        where id = $1 and "isPublic" and "moderatedAt" is null"#;
    let Some(found) = ctx.db.one("flashcardDeck.rated", sql, &[&deck.to_owned()]).await? else { return Ok(None) };
    let owner: String = found.try_get(0)?;
    let is_owner = owner == me;
    if !is_owner {
        let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
            or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
        if ctx.db.one("userBlock.either", sql, &[&me.to_owned(), &owner]).await?.is_some() {
            return Ok(None);
        }
    }
    let sql = r#"select
        not exists (select 1 from "user" where id = $2 and "deletionScheduledAt" is null
            and ("bannedUntil" is null or "bannedUntil" <= $3)),
        exists (select 1 from deck_editor where "deckId" = $1 and "userId" = $2 and status = 'accepted'),
        (select id from flashcard_deck where "userId" = $2 and "clonedFromId" = $1 limit 1),
        (select stars from deck_rating where "deckId" = $1 and "userId" = $2)"#;
    let args: [&dyn Arg; 3] = [&deck.to_owned(), &me.to_owned(), &At::now()];
    let row = ctx.db.one("deckRating.facts", sql, &args).await?.ok_or_else(|| Fail::broke("no facts"))?;
    let editor: bool = row.try_get(1)?;
    let copy: Option<String> = row.try_get::<_, Option<String>>(2)?.filter(|_| !is_owner);
    let mut reviews = 0;
    if let Some(copy) = &copy {
        let sql = r#"select count(*) from flashcard_review_log where "userId" = $1 and "deckId" = $2"#;
        if let Some(row) = ctx.db.one("flashcardReviewLog.onCopy", sql, &[&me.to_owned(), copy]).await? {
            reviews = row.try_get(0)?;
        }
    }
    let eligibility = if is_owner {
        "own"
    } else if editor {
        "editor"
    } else if copy.is_none() {
        "no-copy"
    } else if reviews < NEEDED_REVIEWS {
        "not-studied"
    } else {
        "ok"
    };
    Ok(Some(Facts {
        sum: found.try_get(1)?,
        count: found.try_get(2)?,
        copies: found.try_get(3)?,
        unavailable: row.try_get(0)?,
        eligibility,
        reviews,
        stars: row.try_get(3)?,
    }))
}

#[derive(Serialize)]
struct RatingState {
    summary: Rating,
    copies: i32,
    stars: Option<i32>,
    eligibility: &'static str,
    reviews: i64,
    needed: i64,
}

async fn my_rating(ctx: Ctx, (): ()) -> Result<Json<RatingState>, Fail> {
    let facts = facts(&ctx, &ctx.me()?.id, ctx.param("id")).await?.ok_or_else(not_found)?;
    Ok(Json(RatingState {
        summary: rating(facts.sum, facts.count),
        copies: facts.copies,
        stars: facts.stars,
        eligibility: if facts.unavailable && facts.eligibility == "ok" { "not-studied" } else { facts.eligibility },
        reviews: facts.reviews,
        needed: NEEDED_REVIEWS,
    }))
}

struct Stars(i32);

impl Input for Stars {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Stars(object(given.body)?.must("stars", integer(1..=5))? as i32))
    }
}

#[derive(Serialize)]
struct Given5 {
    success: bool,
    stars: Option<i32>,
    summary: Rating,
}

const RATING_LOCK: &str = "select pg_advisory_xact_lock(hashtext($1))::text";

async fn rate(ctx: Ctx, Stars(stars): Stars) -> Result<Json<Given5>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let facts = facts(&ctx, &me, &deck).await?.ok_or_else(deck_gone)?;
    let forbidden = || -> Fail { Reply::code(403, "FORBIDDEN", "You don't have access to this").into() };
    if facts.unavailable || matches!(facts.eligibility, "own" | "editor") {
        return Err(forbidden());
    }
    if facts.eligibility != "ok" {
        let text = "Study your copy of this deck a little more before rating it";
        return Err(Reply::code(403, "DECK_RATING_NOT_STUDIED", text).into());
    }
    let tx = ctx.db.begin().await?;
    tx.all("deckRating.lock", RATING_LOCK, &[&format!("deck-ratings:{deck}")]).await?;
    let sql = r#"select 1 from flashcard_deck where id = $1 and "isPublic" and "moderatedAt" is null"#;
    if tx.one("flashcardDeck.live", sql, &[&deck]).await?.is_none() {
        return Err(deck_gone());
    }
    let sql = r#"select stars from deck_rating where "deckId" = $1 and "userId" = $2"#;
    let before: Option<i32> = match tx.one("deckRating.before", sql, &[&deck, &me]).await? {
        Some(row) => Some(row.try_get(0)?),
        None => None,
    };
    let now = At::now();
    let sql = r#"insert into deck_rating ("deckId", "userId", stars, "updatedAt") values ($1, $2, $3, $4)
        on conflict ("deckId", "userId") do update set stars = excluded.stars, "updatedAt" = excluded."updatedAt""#;
    tx.all("deckRating.upsert", sql, &[&deck, &me, &stars, &now]).await?;
    let sql = r#"update flashcard_deck set "ratingSum" = "ratingSum" + $2, "ratingCount" = "ratingCount" + $3,
        "updatedAt" = $4 where id = $1 returning "ratingSum", "ratingCount""#;
    let (more, new) = (stars - before.unwrap_or(0), i32::from(before.is_none()));
    let row = tx.one("flashcardDeck.rate", sql, &[&deck, &more, &new, &now]).await?.ok_or_else(deck_gone)?;
    let summary = rating(row.try_get(0)?, row.try_get(1)?);
    tx.commit().await?;
    Ok(Json(Given5 { success: true, stars: Some(stars), summary }))
}

async fn unrate(ctx: Ctx, (): ()) -> Result<Json<Given5>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let tx = ctx.db.begin().await?;
    tx.all("deckRating.lock", RATING_LOCK, &[&format!("deck-ratings:{deck}")]).await?;
    // A pending deletion reads the ratings itself.
    let sql = r#"select stars from deck_rating r where r."deckId" = $1 and r."userId" = $2
        and not exists (select 1 from "user" u where u.id = $2 and u."deletionScheduledAt" is not null)"#;
    if let Some(row) = tx.one("deckRating.before", sql, &[&deck, &me]).await? {
        let stars: i32 = row.try_get(0)?;
        let sql = r#"delete from deck_rating where "deckId" = $1 and "userId" = $2"#;
        tx.all("deckRating.delete", sql, &[&deck, &me]).await?;
        let sql = r#"update flashcard_deck set "ratingSum" = "ratingSum" - $2, "ratingCount" = "ratingCount" - 1,
            "updatedAt" = $3 where id = $1 and "ratingCount" > 0"#;
        tx.all("flashcardDeck.unrate", sql, &[&deck, &stars, &At::now()]).await?;
    }
    let sql = r#"select "ratingSum", "ratingCount" from flashcard_deck where id = $1"#;
    let row = tx.one("flashcardDeck.rating", sql, &[&deck]).await?;
    let summary = match &row {
        Some(row) => Some(rating(row.try_get(0)?, row.try_get(1)?)),
        None => None,
    };
    tx.commit().await?;
    Ok(Json(Given5 { success: true, stars: None, summary: summary.ok_or_else(deck_gone)? }))
}

// ── Editors ──

fn nobody() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Editor {
    user_id: String,
    name: String,
    handle: Option<String>,
    status: &'static str,
    invited_at: At,
    accepted_at: Option<At>,
}

#[derive(Serialize)]
#[serde(tag = "role", rename_all = "lowercase")]
enum Editors {
    Owner { max: i32, editors: Vec<Editor> },
    Editor { owner: Named, count: i64 },
}

async fn editors(ctx: Ctx, (): ()) -> Result<Json<Editors>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    match role(&ctx, &me, &deck).await? {
        None => Err(nobody()),
        Some("owner") => {
            let sql = format!(
                r#"select i."userId", {NAME}, u.handle, i.status, i."createdAt", i."acceptedAt" from deck_editor i
                    join {NAMED} on u.id = i."userId" where i."deckId" = $1
                    and (i.status = 'accepted' or (i.status = 'pending' and i."createdAt" >= $2))
                    order by i."createdAt" asc, i."userId" asc limit 60"#
            );
            let cutoff = At::now().plus(-14 * DAY);
            let rows = ctx.db.all("deckEditor.list", &sql, &[&deck, &cutoff]).await?;
            let editors = rows.iter().map(|row| {
                Ok(Editor {
                    user_id: row.try_get(0)?,
                    name: row.try_get(1)?,
                    handle: row.try_get(2)?,
                    status: if row.try_get::<_, &str>(3)? == "accepted" { "accepted" } else { "pending" },
                    invited_at: row.try_get(4)?,
                    accepted_at: row.try_get(5)?,
                })
            });
            Ok(Json(Editors::Owner { max: 10, editors: editors.collect::<Result<_, Fail>>()? }))
        }
        Some(_) => {
            let sql = format!(
                r#"select {NAME}, u.handle,
                    (select count(*) from deck_editor i where i."deckId" = d.id and i.status = 'accepted')
                    from flashcard_deck d join {NAMED} on u.id = d."userId" where d.id = $1"#
            );
            let row = ctx.db.one("deckEditor.forEditor", &sql, &[&deck]).await?.ok_or_else(nobody)?;
            let owner = Named { name: row.try_get(0)?, handle: row.try_get(1)? };
            Ok(Json(Editors::Editor { owner, count: row.try_get(2)? }))
        }
    }
}

async fn remove_editor(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if role(&ctx, &me, &deck).await? != Some("owner") {
        return Err(nobody());
    }
    let sql = r#"delete from deck_editor where "deckId" = $1 and "userId" = $2 returning 1"#;
    let editor = ctx.param("userId").to_owned();
    if ctx.db.all("deckEditor.remove", sql, &[&deck, &editor]).await?.is_empty() { Err(nobody()) } else { Ok(DONE) }
}

async fn leave(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"delete from deck_editor where "deckId" = $1 and "userId" = $2 and status = 'accepted' returning 1"#;
    if ctx.db.all("deckEditor.leave", sql, &[&deck, &me]).await?.is_empty() { Err(nobody()) } else { Ok(DONE) }
}

// ── Suggested fixes (`suggestions.server.ts`): reading them and taking one's own back ──
//
// Making one and deciding one tell somebody, and stay Node's.

fn refused(status: u16, reason: &str, error: &str) -> Fail {
    #[derive(Serialize)]
    struct Refused<'a> {
        error: &'a str,
        reason: &'a str,
    }
    match Reply::json(&Refused { error, reason }) {
        Ok(reply) => reply.status(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST)).into(),
        Err(fail) => fail,
    }
}

struct Scope(bool);

impl Input for Scope {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Scope(given.query.one_of("scope", &["author", "mine"])? == Some("author")))
    }
}

#[derive(Serialize)]
struct Suggester {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForAuthor {
    id: String,
    card_id: String,
    kind: &'static str,
    current_front: String,
    current_back: String,
    front: String,
    back: String,
    note: Option<String>,
    stale: bool,
    created_at: At,
    suggester: Suggester,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MySuggestion {
    id: String,
    card_id: String,
    front: String,
    back: String,
    note: Option<String>,
    status: String,
    decline_reason: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
struct Suggestions {
    author: Vec<ForAuthor>,
    mine: Vec<MySuggestion>,
}

async fn suggestions(ctx: Ctx, Scope(author): Scope) -> Result<Json<Suggestions>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let mut found = Suggestions { author: Vec::new(), mine: Vec::new() };
    if !author {
        let sql = r#"select id, "cardId", front, back, note, status, "declineReason", "createdAt" from deck_suggestion
            where "deckId" = $1 and "suggesterId" = $2 order by "createdAt" desc, id desc limit 50"#;
        for row in ctx.db.all("deckSuggestion.mine", sql, &[&deck, &me]).await? {
            found.mine.push(MySuggestion {
                id: row.try_get(0)?,
                card_id: row.try_get(1)?,
                front: row.try_get(2)?,
                back: row.try_get(3)?,
                note: row.try_get(4)?,
                status: row.try_get(5)?,
                decline_reason: row.try_get(6)?,
                created_at: row.try_get(7)?,
            });
        }
        return Ok(Json(found));
    }
    let own = r#"select 1 from flashcard_deck where id = $1 and "userId" = $2"#;
    if ctx.db.one("flashcardDeck.own", own, &[&deck, &me]).await?.is_none() {
        return Err(refused(404, "not-found", "Not found"));
    }
    let sql = r#"select s.id, s."cardId", s.front, s.back, s.note, s."baseHash", s."createdAt", c.kind, c.front, c.back,
            c."frontImageUrl", c."frontImageAlt", c."backImageUrl", c."backImageAlt", u.id,
            coalesce(up."displayName", u.name, '')
        from deck_suggestion s join flashcard c on c.id = s."cardId" join "user" u on u.id = s."suggesterId"
        left join user_profile up on up."userId" = u.id
        where s."deckId" = $1 and s.status = 'open' order by s."createdAt" asc, s.id asc limit 200"#;
    for row in ctx.db.all("deckSuggestion.open", sql, &[&deck]).await? {
        let card =
            decks::Source { id: row.try_get(1)?, kind: row.try_get(7)?, front: row.try_get(8)?, back: row.try_get(9)? };
        let pictures = [row.try_get(10)?, row.try_get(11)?, row.try_get(12)?, row.try_get(13)?];
        let base: String = row.try_get(5)?;
        found.author.push(ForAuthor {
            id: row.try_get(0)?,
            kind: review::card_kind(&card.kind),
            stale: decks::hash(&card, &pictures, None)? != base,
            current_front: card.front,
            current_back: card.back,
            card_id: card.id,
            front: row.try_get(2)?,
            back: row.try_get(3)?,
            note: row.try_get(4)?,
            created_at: row.try_get(6)?,
            suggester: Suggester { id: row.try_get(14)?, name: row.try_get(15)? },
        });
    }
    Ok(Json(found))
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let sql = r#"update deck_suggestion set status = 'withdrawn', "decidedAt" = $3
        where id = $1 and "suggesterId" = $2 and status = 'open' returning 1"#;
    let args: [&dyn Arg; 3] = [&id, &me, &At::now()];
    if !ctx.db.all("deckSuggestion.withdraw", sql, &args).await?.is_empty() {
        return Ok(DONE);
    }
    let sql = r#"select 1 from deck_suggestion where id = $1 and "suggesterId" = $2"#;
    match ctx.db.one("deckSuggestion.mineById", sql, &[&id, &me]).await? {
        Some(_) => Err(refused(409, "already-decided", "This suggestion was already decided")),
        None => Err(refused(404, "not-found", "Not found")),
    }
}
