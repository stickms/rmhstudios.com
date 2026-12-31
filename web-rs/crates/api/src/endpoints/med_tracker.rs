//! A member's tracker as it is written, and the anonymous events shared from it
//! (`features/medschools/api/{tracker,share-sync}.server.ts`, `addListToTracker` of `lists.server.ts`).
//!
//! **The second writer of these rows, beside `share-sync.server.ts`: a change to either is a change to both.** After
//! every transaction the `RMH` events are the shareable milestones of the cycles that share, one each, and the `RMH`
//! count rows are those events by cell, with `contributors = count`. An event holds no member: it is found again only
//! through the HMAC of its milestone's id under `MEDSCHOOLS_DEDUPE_SECRET`, so the ids are read before anything is
//! deleted, and what cannot be erased without the secret is refused. `publishedCount` and `publishedContributors` are
//! the daily job's alone.
//!
//! Every transaction takes `med-tracker:<member>` first and then `med-rmh:<school>` in ascending order.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::Duration;

use hmac::{Hmac, KeyInit, Mac};
use http::{Method, StatusCode};
use serde::Serialize;
use sha2::Sha256;

use super::med::{self, is_slug};
use super::med_member::{Application, Tracker, read_tracker, sharing_available};
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::{cuid, uuid_v4};
use crate::js::{self, At, DAY, Json};
use crate::limit::{Limit, WRITE};
use crate::reply::Reply;
use crate::valid::{No, boolean, integer, object, one_of, text};

const WRITES: Limit = Limit::new("mutation:medschools/tracker", WRITE.most, 60_000).by_member();
const SHARES: Limit = Limit::new("medschools-share", 10.0, 60_000).by_member();
const FROM_LIST: Limit = Limit::new("medschools-add-to-tracker", 10.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    const APPLICATION: &str = "/api/medschools/me/tracker/applications/$id";
    const MILESTONE: &str = "/api/medschools/me/tracker/applications/$id/milestones/$type";
    vec![
        endpoint(Method::PUT, "/api/medschools/me/tracker/cycle", put_cycle).limit(SHARES),
        endpoint(Method::DELETE, "/api/medschools/me/tracker/cycle", delete_cycle).limit(SHARES),
        endpoint(Method::POST, "/api/medschools/me/tracker/applications", add_application).limit(WRITES),
        endpoint(Method::PATCH, APPLICATION, patch_application).limit(WRITES),
        endpoint(Method::DELETE, APPLICATION, delete_application).limit(SHARES),
        endpoint(Method::PUT, MILESTONE, put_milestone).limit(WRITES),
        endpoint(Method::DELETE, MILESTONE, delete_milestone).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/lists/$id/add-to-tracker", add_list).limit(FROM_LIST),
    ]
}

/// `LIMITS.applicationsPerCycle` and `LIMITS.trackerNotes`.
const APPLICATIONS: usize = 60;
const NOTES: usize = 1000;
/// `SHARE_MIN_ACCOUNT_AGE_DAYS`.
const MIN_AGE_DAYS: i64 = 7;
/// `SHARE_TX_OPTIONS.timeout`: a full tracker that starts to share writes hundreds of rows.
const SHARE_TX: Duration = Duration::from_secs(30);
/// `MILESTONE_TYPES`.
const TYPES: [&str; 11] = [
    "SUBMITTED",
    "COMPLETE",
    "SECONDARY",
    "SECONDARY_SUBMITTED",
    "INTERVIEW",
    "WAITLIST",
    "REJECTION",
    "ACCEPTANCE",
    "MATRICULATED",
    "WITHDRAWN",
    "HOLD",
];
/// The types of `SHAREABLE` that leave the private tables, each as the event of the same name. The others never do.
const SHAREABLE: [&str; 7] = ["SECONDARY", "INTERVIEW", "WAITLIST", "REJECTION", "ACCEPTANCE", "WITHDRAWN", "HOLD"];

// What the bodies may say (`me-schemas.ts`).

/// `windowedCycleYear`: from three cycles ago to the next.
fn windowed_year(value: &Json) -> Result<i32, No> {
    let current = med::current_cycle(At::now());
    integer(current - 3..=current + 1)(value).and_then(|year| i32::try_from(year).map_err(|_| No))
}

fn slug(value: &Json) -> Result<String, No> {
    value.as_str().filter(|slug| is_slug(slug)).map(str::to_owned).ok_or(No)
}

struct PutCycle {
    year: i32,
    /// Not there leaves it alone.
    home_state: Option<Option<String>>,
    share: bool,
}

impl Input for PutCycle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "homeState", "shareAnonymously"])?;
        let home = |value: &Json| med::home_state(Some(text(0..=8)(value)?));
        Ok(PutCycle {
            year: fields.must("cycleYear", windowed_year)?,
            home_state: fields.nullable("homeState", home)?.map(Option::flatten),
            share: fields.must("shareAnonymously", boolean)?,
        })
    }
}

struct DeleteCycle(i32);

impl Input for DeleteCycle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["cycleYear"])?;
        let year = given.query.integer("cycleYear", 2000..=2100)?.ok_or(Invalid::Query)?;
        Ok(DeleteCycle(i32::try_from(year).map_err(|_| Invalid::Query)?))
    }
}

struct AddApplication {
    year: i32,
    school: String,
    program: &'static str,
}

impl Input for AddApplication {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "schoolSlug", "program"])?;
        Ok(AddApplication {
            year: fields.must("cycleYear", windowed_year)?,
            school: fields.must("schoolSlug", slug)?,
            program: fields.must("program", one_of(&["REG", "PHD"]))?,
        })
    }
}

/// The notes as they are stored: cleaned, and `None` when nothing is left.
struct Notes(Option<String>);

impl Input for Notes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["notes"])?;
        let note = |value: &Json| {
            if value.is_null() {
                return Ok(None);
            }
            let note = text(0..=NOTES * 4 + 64)(value)?;
            match med::clean_text(note, NOTES) {
                Some(clean) => Ok(Some(clean)),
                None if med::clean_text(note, usize::MAX).is_none() => Ok(None),
                None => Err(No),
            }
        };
        Ok(Notes(fields.must("notes", note)?))
    }
}

/// `YYYY-MM-DD` by its shape alone.
struct Day(String);

impl Input for Day {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["date"])?;
        let day = |value: &Json| {
            let day = value.as_str().ok_or(No)?;
            let shaped = day.len() == 10
                && day
                    .bytes()
                    .enumerate()
                    .all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() });
            if shaped { Ok(day.to_owned()) } else { Err(No) }
        };
        Ok(Day(fields.must("date", day)?))
    }
}

struct ListYear(Option<i32>);

impl Input for ListYear {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear"])?;
        Ok(ListYear(fields.maybe("cycleYear", windowed_year)?))
    }
}

// Dates.

fn day_of(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// `milestoneDateProblem`: a day of the calendar, inside the cycle's window, and no later than tomorrow.
fn date_fits(cycle: i32, date: &str, now: At) -> bool {
    let part = |range: std::ops::Range<usize>| date.get(range).and_then(|p| p.parse::<i32>().ok()).unwrap_or(0);
    let (year, month, day) = (part(0..4), part(5..7), part(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    (1..=days).contains(&day)
        && date >= format!("{}-05-01", cycle - 1).as_str()
        && date <= format!("{cycle}-08-31").as_str()
        && date <= day_of(now.plus(DAY)).as_str()
}

// The refusals of `sharingGuard`.

#[derive(Serialize)]
struct TooNew {
    error: String,
    code: &'static str,
    days: i64,
}

fn unavailable() -> Fail {
    eprintln!("[medschools] sharing unavailable: MEDSCHOOLS_DEDUPE_SECRET is unset or too short");
    Reply::code(503, "MEDSCHOOLS_SHARING_UNAVAILABLE", "Sharing is not available right now").into()
}

fn too_new() -> Fail {
    let body = TooNew {
        error: format!("Sharing needs an account at least {MIN_AGE_DAYS} days old"),
        code: "MEDSCHOOLS_ACCOUNT_TOO_NEW",
        days: MIN_AGE_DAYS,
    };
    match Reply::json(&body) {
        Ok(reply) => reply.status(StatusCode::CONFLICT).into(),
        Err(failed) => failed,
    }
}

/// `shareSecret`.
fn secret() -> Option<String> {
    let secret = std::env::var_os("MEDSCHOOLS_DEDUPE_SECRET")?.to_string_lossy().into_owned();
    (js::len(&secret) >= 16).then_some(secret)
}

/// `dedupeHash(secret, 'RMH', 'milestone:<id>')`.
fn hash_of(secret: &str, milestone: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any length is a key");
    mac.update(format!("RMH:milestone:{milestone}").as_bytes());
    mac.finalize().into_bytes().iter().map(|byte| format!("{byte:02x}")).collect()
}

async fn old_enough(tx: &Tx, member: &str, now: At) -> Result<(), Fail> {
    let sql = r#"select "createdAt" from "user" where id = $1"#;
    let Some(row) = tx.one("user.createdAt", sql, &[&member]).await? else { return Err(too_new()) };
    let created: At = row.try_get(0)?;
    if now.0 - created.0 >= MIN_AGE_DAYS * DAY { Ok(()) } else { Err(too_new()) }
}

// Reading a member's milestones.

/// What of a member's tracker is looked at. All None is the whole of it.
#[derive(Clone, Copy, Default)]
pub(super) struct Scope<'a> {
    pub(super) year: Option<i32>,
    pub(super) application: Option<&'a str>,
    pub(super) milestone: Option<&'a str>,
}

struct Milestone {
    id: String,
    kind: String,
    day: String,
    school: String,
    program: String,
    year: i32,
    sharing: bool,
    /// Sharing was on at some time: only such a cycle can own an event.
    ever_shared: bool,
}

async fn read_milestones(tx: &Tx, member: &str, scope: Scope<'_>) -> Result<Vec<Milestone>, Fail> {
    let sql = r#"select m.id, m.type::text, to_char(m.date, 'YYYY-MM-DD'), a."schoolId", a.program::text,
            c."cycleYear", c."shareAnonymously", c."everShared"
        from med_tracker_cycle c
        join med_tracker_application a on a."cycleId" = c.id
        join med_tracker_milestone m on m."applicationId" = a.id
        where c."userId" = $1 and ($2::int4 is null or c."cycleYear" = $2) and ($3::text is null or a.id = $3)
            and ($4::text is null or m.type::text = $4)"#;
    let rows =
        tx.all("medTrackerMilestone.scope", sql, &[&member, &scope.year, &scope.application, &scope.milestone]).await?;
    rows.iter()
        .map(|row| {
            let sharing: bool = row.try_get(6)?;
            Ok(Milestone {
                id: row.try_get(0)?,
                kind: row.try_get(1)?,
                day: row.try_get(2)?,
                school: row.try_get(3)?,
                program: row.try_get(4)?,
                year: row.try_get(5)?,
                sharing,
                ever_shared: row.try_get::<_, bool>(7)? || sharing,
            })
        })
        .collect()
}

// Events and the cells they are counted in.

/// The count cell an event lands in.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Cell {
    school: String,
    program: String,
    year: i32,
    /// `YYYY-MM-DD`.
    day: String,
    event: String,
}

/// `toSharedEvent`, when the milestone's cycle shares or would.
fn cell_of(m: &Milestone) -> Option<Cell> {
    SHAREABLE.contains(&m.kind.as_str()).then(|| Cell {
        school: m.school.clone(),
        program: m.program.clone(),
        year: m.year,
        day: m.day.clone(),
        event: m.kind.clone(),
    })
}

struct Stored {
    id: String,
    hash: String,
    cell: Cell,
}

/// The distinct values of a part of the cells.
fn each<'a, T: Ord>(cells: &[&'a Cell], part: impl Fn(&'a Cell) -> T) -> Vec<T> {
    cells.iter().map(|cell| part(cell)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// `rollupRmhCells`: the `RMH` count rows of these cells, made equal to the events. A cell whose last event went keeps
/// its row at 0; the daily snapshot removes it. The caller holds the school locks.
async fn roll_up(tx: &Tx, cells: &BTreeSet<Cell>) -> Result<(), Fail> {
    let mut schools: BTreeMap<&str, Vec<&Cell>> = BTreeMap::new();
    for cell in cells {
        schools.entry(&cell.school).or_default().push(cell);
    }
    let mut fresh: Vec<(&Cell, i32)> = Vec::new();
    for (school, list) in &schools {
        let programs: Vec<String> = each(list, |c| c.program.clone());
        let years: Vec<i32> = each(list, |c| c.year);
        let events: Vec<String> = each(list, |c| c.event.clone());
        let days: Vec<String> = each(list, |c| c.day.clone());
        let cell = |row: &tokio_postgres::Row| -> Result<Cell, Fail> {
            Ok(Cell {
                school: (*school).to_owned(),
                program: row.try_get(0)?,
                year: row.try_get(1)?,
                event: row.try_get(2)?,
                day: row.try_get(3)?,
            })
        };

        let sql = r#"select program::text, "cycleYear", "eventType"::text, to_char("occurredAt", 'YYYY-MM-DD'),
                count(*)::int4
            from med_cycle_event
            where "schoolId" = $1 and source = 'RMH' and program::text = any($2) and "cycleYear" = any($3)
                and "eventType"::text = any($4) and "occurredAt" = any($5::text[]::date[]::timestamp[])
            group by program, "cycleYear", "eventType", "occurredAt""#;
        let mut counts: HashMap<Cell, i32> = HashMap::new();
        for row in tx.all("medCycleEvent.rmhCells", sql, &[school, &programs, &years, &events, &days]).await? {
            counts.insert(cell(&row)?, row.try_get(4)?);
        }

        let sql = r#"select program::text, "cycleYear", "eventType"::text, to_char(date, 'YYYY-MM-DD'), id, count,
                contributors
            from med_cycle_count
            where "schoolId" = $1 and source = 'RMH' and program::text = any($2) and "cycleYear" = any($3)
                and "eventType"::text = any($4) and date = any($5::text[]::date[])"#;
        let mut kept: HashMap<Cell, (String, i32, Option<i32>)> = HashMap::new();
        for row in tx.all("medCycleCount.rmhCells", sql, &[school, &programs, &years, &events, &days]).await? {
            kept.insert(cell(&row)?, (row.try_get(4)?, row.try_get(5)?, row.try_get(6)?));
        }

        for wanted in list {
            let count = counts.get(*wanted).copied().unwrap_or(0);
            match kept.get(*wanted) {
                None if count > 0 => fresh.push((wanted, count)),
                Some((id, have, contributors)) if *have != count || *contributors != Some(count) => {
                    let sql = "update med_cycle_count set count = $2, contributors = $2 where id = $1 returning id";
                    tx.must("medCycleCount.rmhUpdate", sql, &[id, &count]).await?;
                }
                _ => {}
            }
        }
    }
    if fresh.is_empty() {
        return Ok(());
    }
    // Random ids: a cuid holds the minute the row was made.
    let ids: Vec<String> = fresh.iter().map(|_| uuid_v4()).collect();
    let school: Vec<String> = fresh.iter().map(|(c, _)| c.school.clone()).collect();
    let program: Vec<String> = fresh.iter().map(|(c, _)| c.program.clone()).collect();
    let year: Vec<i32> = fresh.iter().map(|(c, _)| c.year).collect();
    let day: Vec<String> = fresh.iter().map(|(c, _)| c.day.clone()).collect();
    let event: Vec<String> = fresh.iter().map(|(c, _)| c.event.clone()).collect();
    let count: Vec<i32> = fresh.iter().map(|(_, count)| *count).collect();
    let sql = r#"insert into med_cycle_count
            (id, "schoolId", program, "cycleYear", date, "eventType", source, count, contributors)
        select n.id, n.school, n.program::"MedProgram", n.year, n.day::date, n.event::"MedEventType",
            'RMH'::"MedSource", n.count, n.count
        from unnest($1::text[], $2::text[], $3::text[], $4::int4[], $5::text[], $6::text[], $7::int4[])
            as n(id, school, program, year, day, event, count)"#;
    tx.all("medCycleCount.rmhCreate", sql, &[&ids, &school, &program, &year, &day, &event, &count]).await?;
    Ok(())
}

/// The school locks, in ascending order: two members at the same schools never wait on each other in a ring.
async fn lock_schools<'a>(tx: &Tx, cells: impl Iterator<Item = &'a Cell>) -> Result<(), Fail> {
    let schools: BTreeSet<&str> = cells.map(|cell| cell.school.as_str()).collect();
    for school in schools {
        med::lock(tx, &format!("med-rmh:{school}")).await?;
    }
    Ok(())
}

/// Whether an `RMH` event sits in a cell that one of these milestones could be in: asked when no hash can be computed.
async fn event_may_exist(tx: &Tx, ms: &[&Milestone]) -> Result<bool, Fail> {
    let possible: HashSet<Cell> = ms.iter().filter_map(|m| cell_of(m)).collect();
    if possible.is_empty() {
        return Ok(false);
    }
    let cells: Vec<&Cell> = possible.iter().collect();
    let schools: Vec<String> = each(&cells, |c| c.school.clone());
    let days: Vec<String> = each(&cells, |c| c.day.clone());
    let sql = r#"select "schoolId", program::text, "cycleYear", to_char("occurredAt", 'YYYY-MM-DD'), "eventType"::text
        from med_cycle_event
        where source = 'RMH' and "schoolId" = any($1) and "occurredAt" = any($2::text[]::date[]::timestamp[])"#;
    for row in tx.all("medCycleEvent.possible", sql, &[&schools, &days]).await? {
        let program: Option<String> = row.try_get(1)?;
        let Some(program) = program else { continue };
        let found = Cell {
            school: row.try_get(0)?,
            program,
            year: row.try_get(2)?,
            day: row.try_get(3)?,
            event: row.try_get(4)?,
        };
        if possible.contains(&found) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `syncEvents`: the events of `ms` made what their cycles' switches say, or none at all without `keep`. The caller
/// holds the member's lock.
async fn sync_events(tx: &Tx, member: &str, ms: &[&Milestone], keep: bool, now: At) -> Result<(), Fail> {
    if ms.is_empty() {
        return Ok(());
    }
    let desired: Vec<(&Milestone, Cell)> =
        ms.iter().filter(|m| keep && m.sharing).filter_map(|m| Some((*m, cell_of(m)?))).collect();
    let Some(secret) = secret() else {
        // Contributing needs the secret, and so does erasing: without it, only what cannot have an event goes through.
        if !desired.is_empty() {
            return Err(unavailable());
        }
        let ever: Vec<&Milestone> = ms.iter().filter(|m| m.ever_shared).copied().collect();
        if !ever.is_empty() && event_may_exist(tx, &ever).await? {
            return Err(unavailable());
        }
        return Ok(());
    };
    if !desired.is_empty() {
        old_enough(tx, member, now).await?;
    }

    let hashes: HashMap<&str, String> = ms.iter().map(|m| (m.id.as_str(), hash_of(&secret, &m.id))).collect();
    let all: Vec<String> = hashes.values().cloned().collect();
    let sql = r#"select id, "dedupeHash", "schoolId", program::text, "cycleYear", to_char("occurredAt", 'YYYY-MM-DD'),
            "eventType"::text
        from med_cycle_event where source = 'RMH' and "dedupeHash" = any($1)"#;
    let stored = tx
        .all("medCycleEvent.ofMilestones", sql, &[&all])
        .await?
        .iter()
        .map(|row| {
            Ok(Stored {
                id: row.try_get(0)?,
                hash: row.try_get(1)?,
                cell: Cell {
                    school: row.try_get(2)?,
                    program: row.try_get(3)?,
                    year: row.try_get(4)?,
                    day: row.try_get(5)?,
                    event: row.try_get(6)?,
                },
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;

    let cells: BTreeSet<Cell> =
        stored.iter().map(|s| s.cell.clone()).chain(desired.iter().map(|(_, cell)| cell.clone())).collect();
    lock_schools(tx, cells.iter()).await?;

    let wanted: HashSet<&String> = desired.iter().filter_map(|(m, _)| hashes.get(m.id.as_str())).collect();
    let stale: Vec<String> = stored.iter().filter(|s| !wanted.contains(&s.hash)).map(|s| s.id.clone()).collect();
    if !stale.is_empty() {
        tx.all("medCycleEvent.rmhDelete", "delete from med_cycle_event where id = any($1)", &[&stale]).await?;
    }

    let by_hash: HashMap<&str, &Stored> = stored.iter().map(|s| (s.hash.as_str(), s)).collect();
    let mut fresh: Vec<(&Cell, &String)> = Vec::new();
    for (m, cell) in &desired {
        let Some(hash) = hashes.get(m.id.as_str()) else { continue };
        match by_hash.get(hash.as_str()) {
            None => fresh.push((cell, hash)),
            Some(had) if had.cell != *cell => {
                let sql = r#"update med_cycle_event set "schoolId" = $2, "cycleYear" = $3,
                        program = $4::text::"MedProgram", "eventType" = $5::text::"MedEventType",
                        "occurredAt" = $6::text::date, "ingestedAt" = $6::text::date
                    where id = $1 returning id"#;
                let args: crate::db::Args<'_> =
                    &[&had.id, &cell.school, &cell.year, &cell.program, &cell.event, &cell.day];
                tx.must("medCycleEvent.rmhUpdate", sql, args).await?;
            }
            Some(_) => {}
        }
    }
    if !fresh.is_empty() {
        let ids: Vec<String> = fresh.iter().map(|_| uuid_v4()).collect();
        let school: Vec<String> = fresh.iter().map(|(c, _)| c.school.clone()).collect();
        let year: Vec<i32> = fresh.iter().map(|(c, _)| c.year).collect();
        let program: Vec<String> = fresh.iter().map(|(c, _)| c.program.clone()).collect();
        let event: Vec<String> = fresh.iter().map(|(c, _)| c.event.clone()).collect();
        let day: Vec<String> = fresh.iter().map(|(c, _)| c.day.clone()).collect();
        let hash: Vec<String> = fresh.iter().map(|(_, hash)| (*hash).clone()).collect();
        // Both times are the milestone's day: the default of `ingestedAt` would say when the member typed it.
        let sql = r#"insert into med_cycle_event
                (id, "schoolId", "cycleYear", program, "eventType", "occurredAt", "ingestedAt", source, "dedupeHash",
                    "inState")
            select n.id, n.school, n.year, n.program::"MedProgram", n.event::"MedEventType", n.day::date, n.day::date,
                'RMH'::"MedSource", n.hash, null
            from unnest($1::text[], $2::text[], $3::int4[], $4::text[], $5::text[], $6::text[], $7::text[])
                as n(id, school, year, program, event, day, hash)"#;
        tx.all("medCycleEvent.rmhCreate", sql, &[&ids, &school, &year, &program, &event, &day, &hash]).await?;
    }
    roll_up(tx, &cells).await
}

// The two transactions.

/// A transaction that holds the member's lock.
pub(super) async fn locked(ctx: &Ctx) -> Result<(Tx, String), Fail> {
    let member = ctx.me()?.id.clone();
    let tx = ctx.db.begin_within(SHARE_TX).await?;
    med::lock(&tx, &format!("med-tracker:{member}")).await?;
    Ok((tx, member))
}

/// The end of `withShared`: after rows were made or changed, and also after nothing was, the events of `scope` are made
/// equal to its milestones. What this refuses rolls the whole transaction back.
pub(super) async fn reconcile(tx: &Tx, member: &str, scope: Scope<'_>, now: At) -> Result<(), Fail> {
    let ms = read_milestones(tx, member, scope).await?;
    sync_events(tx, member, &ms.iter().collect::<Vec<_>>(), true, now).await
}

/// The end of `withSharedErase`. `before` is the scope as it was read before the rows were deleted: the events of what
/// is gone since then go, and what is left is reconciled.
async fn erase(tx: &Tx, member: &str, scope: Scope<'_>, before: Vec<Milestone>, now: At) -> Result<(), Fail> {
    let after = read_milestones(tx, member, scope).await?;
    let left: HashSet<&str> = after.iter().map(|m| m.id.as_str()).collect();
    let gone: Vec<&Milestone> = before.iter().filter(|m| !left.contains(m.id.as_str())).collect();
    if !gone.is_empty() {
        sync_events(tx, member, &gone, false, now).await?;
        sync_events(tx, member, &after.iter().collect::<Vec<_>>(), true, now).await?;
    }
    Ok(())
}

// The rows. Whose they are, the caps and the values are the caller's to check, under the member's lock.

/// The year of the cycle an application hangs from, when the cycle is this member's.
async fn owned(tx: &Tx, member: &str, application: &str) -> Result<Option<i32>, Fail> {
    let sql = r#"select c."cycleYear" from med_tracker_application a
        join med_tracker_cycle c on c.id = a."cycleId" where a.id = $1 and c."userId" = $2"#;
    let row = tx.one("medTrackerApplication.owned", sql, &[&application, &member]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn cycle_id(tx: &Tx, member: &str, year: i32) -> Result<Option<String>, Fail> {
    let sql = r#"select id from med_tracker_cycle where "userId" = $1 and "cycleYear" = $2"#;
    let row = tx.one("medTrackerCycle.own", sql, &[&member, &year]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// Its id. `home_state` None leaves it alone. `everShared` is set the first time sharing is on and never cleared.
pub(super) async fn upsert_cycle(
    tx: &Tx,
    member: &str,
    year: i32,
    share: bool,
    home_state: Option<&Option<String>>,
) -> Result<String, Fail> {
    let sql = r#"insert into med_tracker_cycle
            (id, "userId", "cycleYear", "shareAnonymously", "everShared", "homeState", "updatedAt")
        values ($1, $2, $3, $4, $4, $5, $7)
        on conflict ("userId", "cycleYear") do update set "shareAnonymously" = $4,
            "everShared" = med_tracker_cycle."everShared" or $4,
            "homeState" = case when $6 then $5 else med_tracker_cycle."homeState" end, "updatedAt" = $7
        returning id"#;
    let said = home_state.is_some();
    let home = home_state.cloned().flatten();
    let (id, now) = (cuid(), At::now());
    let row = tx.must("medTrackerCycle.upsert", sql, &[&id, &member, &year, &share, &home, &said, &now]).await?;
    Ok(row.try_get(0)?)
}

/// Its id.
pub(super) async fn new_application(tx: &Tx, cycle: &str, school: &str, program: &str) -> Result<String, Fail> {
    let id = cuid();
    let sql = r#"insert into med_tracker_application (id, "cycleId", "schoolId", program)
        values ($1, $2, $3, $4::text::"MedProgram")"#;
    tx.all("medTrackerApplication.create", sql, &[&id, &cycle, &school, &program]).await?;
    Ok(id)
}

/// One milestone of a type to an application: a second writing moves its date.
pub(super) async fn upsert_milestone(tx: &Tx, application: &str, kind: &str, day: &str) -> Result<(), Fail> {
    let sql = r#"insert into med_tracker_milestone (id, "applicationId", type, date, "updatedAt")
        values ($1, $2, $3::text::"MedMilestoneType", $4::text::date, $5)
        on conflict ("applicationId", type) do update set date = $4::text::date, "updatedAt" = $5"#;
    tx.all("medTrackerMilestone.upsert", sql, &[&cuid(), &application, &kind, &day, &At::now()]).await?;
    Ok(())
}

// The endpoints.

fn not_found() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Not found"))
}

fn bad_input() -> Result<Reply, Fail> {
    Ok(Reply::error(400, "Invalid input"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

/// `applicationDto`: the member's application, or a 404.
async fn shown(ctx: &Ctx, id: &str) -> Result<Reply, Fail> {
    let sql = r#"select c."cycleYear" from med_tracker_application a
        join med_tracker_cycle c on c.id = a."cycleId" where a.id = $1 and c."userId" = $2"#;
    let Some(row) = ctx.db.one("medTrackerApplication.year", sql, &[&id, &ctx.me()?.id]).await? else {
        return not_found();
    };
    let year: i32 = row.try_get(0)?;
    let (_, cycle) = read_tracker(ctx, Some(year.into())).await?;
    let application: Option<Application> = cycle.and_then(|c| c.applications.into_iter().find(|a| a.id == id));
    match application {
        Some(application) => Reply::json(&application),
        None => not_found(),
    }
}

async fn put_cycle(ctx: Ctx, new: PutCycle) -> Result<Reply, Fail> {
    let now = At::now();
    let (tx, member) = locked(&ctx).await?;
    if new.share {
        if secret().is_none() {
            return Err(unavailable());
        }
        old_enough(&tx, &member, now).await?;
    }
    upsert_cycle(&tx, &member, new.year, new.share, new.home_state.as_ref()).await?;
    reconcile(&tx, &member, Scope { year: Some(new.year), ..Scope::default() }, now).await?;
    tx.commit().await?;
    let (cycles, cycle) = read_tracker(&ctx, Some(new.year.into())).await?;
    Reply::json(&Tracker { sharing_available: sharing_available(), cycles, cycle })
}

async fn delete_cycle(ctx: Ctx, DeleteCycle(year): DeleteCycle) -> Result<Reply, Fail> {
    let now = At::now();
    let scope = Scope { year: Some(year), ..Scope::default() };
    let (tx, member) = locked(&ctx).await?;
    let before = read_milestones(&tx, &member, scope).await?;
    let found = cycle_id(&tx, &member, year).await?;
    if let Some(cycle) = &found {
        let sql = r#"delete from med_tracker_cycle where id = $1 and "userId" = $2"#;
        tx.all("medTrackerCycle.delete", sql, &[cycle, &member]).await?;
    }
    erase(&tx, &member, scope, before, now).await?;
    tx.commit().await?;
    if found.is_some() { Reply::json(&Done { ok: true }) } else { not_found() }
}

#[derive(Serialize)]
struct Refused {
    error: &'static str,
    code: &'static str,
}

#[derive(Serialize)]
struct Capped {
    error: String,
    code: &'static str,
    max: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    existing: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adding: Option<usize>,
}

fn capped(counts: Option<(usize, usize)>) -> Result<Reply, Fail> {
    let body = Capped {
        error: format!("You can track up to {APPLICATIONS} schools in one cycle"),
        code: "MEDSCHOOLS_CAP",
        max: APPLICATIONS,
        existing: counts.map(|(existing, _)| existing),
        adding: counts.map(|(_, adding)| adding),
    };
    Ok(Reply::json(&body)?.status(StatusCode::CONFLICT))
}

/// The id of the new application, or what is answered instead.
async fn try_add(tx: &Tx, member: &str, new: &AddApplication) -> Result<Result<String, Reply>, Fail> {
    let Some(cycle) = cycle_id(tx, member, new.year).await? else { return Ok(Err(not_found()?)) };
    let sql = "select id, active from med_school where slug = $1";
    let school = tx.one("medSchool.bySlug", sql, &[&new.school]).await?;
    let school: Option<(String, bool)> =
        school.map(|row| Ok::<_, Fail>((row.try_get(0)?, row.try_get(1)?))).transpose()?;
    let Some((school, true)) = school else { return Ok(Err(not_found()?)) };
    let sql = r#"select 1 from med_tracker_application
        where "cycleId" = $1 and "schoolId" = $2 and program::text = $3 limit 1"#;
    if tx.one("medTrackerApplication.same", sql, &[&cycle, &school, &new.program]).await?.is_some() {
        let body = Refused { error: "That school is already in this cycle", code: "MEDSCHOOLS_DUPLICATE" };
        return Ok(Err(Reply::json(&body)?.status(StatusCode::CONFLICT)));
    }
    let sql = r#"select count(*)::int4 from med_tracker_application where "cycleId" = $1"#;
    let count: i32 = tx.must("medTrackerApplication.count", sql, &[&cycle]).await?.try_get(0)?;
    if count as usize >= APPLICATIONS {
        return Ok(Err(capped(None)?));
    }
    Ok(Ok(new_application(tx, &cycle, &school, new.program).await?))
}

async fn add_application(ctx: Ctx, new: AddApplication) -> Result<Reply, Fail> {
    let now = At::now();
    let (tx, member) = locked(&ctx).await?;
    let made = try_add(&tx, &member, &new).await?;
    reconcile(&tx, &member, Scope { year: Some(new.year), ..Scope::default() }, now).await?;
    tx.commit().await?;
    match made {
        Ok(id) => shown(&ctx, &id).await,
        Err(refused) => Ok(refused),
    }
}

async fn patch_application(ctx: Ctx, Notes(notes): Notes) -> Result<Reply, Fail> {
    let now = At::now();
    let id = ctx.param("id").to_owned();
    let (tx, member) = locked(&ctx).await?;
    let found = owned(&tx, &member, &id).await?.is_some();
    if found {
        let sql = "update med_tracker_application set notes = $2 where id = $1 returning id";
        tx.must("medTrackerApplication.notes", sql, &[&id, &notes]).await?;
    }
    let scope = Scope { application: (!id.is_empty()).then_some(id.as_str()), ..Scope::default() };
    reconcile(&tx, &member, scope, now).await?;
    tx.commit().await?;
    if found { shown(&ctx, &id).await } else { not_found() }
}

async fn delete_application(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let id = ctx.param("id").to_owned();
    let scope = Scope { application: (!id.is_empty()).then_some(id.as_str()), ..Scope::default() };
    let (tx, member) = locked(&ctx).await?;
    let before = read_milestones(&tx, &member, scope).await?;
    let found = owned(&tx, &member, &id).await?.is_some();
    if found {
        tx.all("medTrackerApplication.delete", "delete from med_tracker_application where id = $1", &[&id]).await?;
    }
    erase(&tx, &member, scope, before, now).await?;
    tx.commit().await?;
    if found { Reply::json(&Done { ok: true }) } else { not_found() }
}

/// `milestoneTypeParam`.
fn milestone_type(ctx: &Ctx) -> Option<&'static str> {
    TYPES.iter().find(|known| **known == ctx.param("type")).copied()
}

async fn put_milestone(ctx: Ctx, Day(date): Day) -> Result<Reply, Fail> {
    let Some(kind) = milestone_type(&ctx) else { return bad_input() };
    let now = At::now();
    let id = ctx.param("id").to_owned();
    let (tx, member) = locked(&ctx).await?;
    let year = owned(&tx, &member, &id).await?;
    let fits = year.map(|year| date_fits(year, &date, now));
    if fits == Some(true) {
        upsert_milestone(&tx, &id, kind, &date).await?;
    }
    let scope =
        Scope { application: (!id.is_empty()).then_some(id.as_str()), milestone: Some(kind), ..Scope::default() };
    reconcile(&tx, &member, scope, now).await?;
    tx.commit().await?;
    match fits {
        None => not_found(),
        Some(false) => bad_input(),
        Some(true) => shown(&ctx, &id).await,
    }
}

async fn delete_milestone(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(kind) = milestone_type(&ctx) else { return bad_input() };
    let now = At::now();
    let id = ctx.param("id").to_owned();
    let scope =
        Scope { application: (!id.is_empty()).then_some(id.as_str()), milestone: Some(kind), ..Scope::default() };
    let (tx, member) = locked(&ctx).await?;
    let before = read_milestones(&tx, &member, scope).await?;
    let found = owned(&tx, &member, &id).await?.is_some();
    if found {
        let sql = r#"delete from med_tracker_milestone where "applicationId" = $1 and type::text = $2"#;
        tx.all("medTrackerMilestone.delete", sql, &[&id, &kind]).await?;
    }
    erase(&tx, &member, scope, before, now).await?;
    tx.commit().await?;
    if found { shown(&ctx, &id).await } else { not_found() }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Added {
    cycle_year: i32,
    added: usize,
    skipped: usize,
}

async fn add_list(ctx: Ctx, ListYear(asked): ListYear) -> Result<Reply, Fail> {
    let now = At::now();
    let year = match asked {
        Some(year) => year,
        None => i32::try_from(med::current_cycle(now)).map_err(Fail::broke)?,
    };
    let list = ctx.param("id").to_owned();
    let member = ctx.me()?.id.clone();
    let sql = r#"select 1 from med_school_list where id = $1 and "userId" = $2"#;
    if ctx.db.one("medSchoolList.owned", sql, &[&list, &member]).await?.is_none() {
        return not_found();
    }
    let sql = r#"select "schoolId", program::text from med_school_list_item where "listId" = $1
        order by position, id collate "C""#;
    let mut wanted: Vec<(String, &str)> = Vec::new();
    for row in ctx.db.all("medSchoolListItem.toTrack", sql, &[&list]).await? {
        // `ANY` is tracked as the regular program.
        let program = if row.try_get::<_, &str>(1)? == "PHD" { "PHD" } else { "REG" };
        let item = (row.try_get::<_, String>(0)?, program);
        if !wanted.contains(&item) {
            wanted.push(item);
        }
    }
    let sql = r#"select "homeState" from med_user_prefs where "userId" = $1"#;
    let row = ctx.db.one("medUserPrefs.homeState", sql, &[&member]).await?;
    let home: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let home_state = med::home_state(home.as_deref()).unwrap_or(None);

    let (tx, member) = locked(&ctx).await?;
    let cycle = cycle_id(&tx, &member, year).await?;
    let mut have: HashSet<(String, String)> = HashSet::new();
    if let Some(cycle) = &cycle {
        let sql = r#"select "schoolId", program::text from med_tracker_application where "cycleId" = $1"#;
        for row in tx.all("medTrackerApplication.schools", sql, &[cycle]).await? {
            have.insert((row.try_get(0)?, row.try_get(1)?));
        }
    }
    let to_add: Vec<&(String, &str)> =
        wanted.iter().filter(|(school, program)| !have.contains(&(school.clone(), (*program).to_owned()))).collect();
    let over = have.len() + to_add.len() > APPLICATIONS;
    if !over {
        // A cycle made here starts unshared.
        let cycle = match cycle {
            Some(cycle) => cycle,
            None => upsert_cycle(&tx, &member, year, false, Some(&home_state)).await?,
        };
        for (school, program) in &to_add {
            new_application(&tx, &cycle, school, program).await?;
        }
    }
    reconcile(&tx, &member, Scope { year: Some(year), ..Scope::default() }, now).await?;
    tx.commit().await?;
    if over {
        return capped(Some((have.len(), to_add.len())));
    }
    Reply::json(&Added { cycle_year: year, added: to_add.len(), skipped: wanted.len() - to_add.len() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_is_the_one_node_makes() {
        // createHmac('sha256', 'a-very-secret-value-0123456789').update('RMH:milestone:m1').digest('hex')
        let hash = hash_of("a-very-secret-value-0123456789", "m1");
        assert_eq!(hash, "a3910af49493fbe9ac0de2fdc39cae8c8fc857df384fb990d528a7343c49eb43");
    }

    #[test]
    fn a_date_is_on_the_calendar_in_the_cycle_and_not_ahead() {
        let now = At::parse("2026-03-01T23:00:00Z").unwrap();
        assert!(date_fits(2026, "2025-05-01", now) && date_fits(2026, "2026-03-02", now));
        assert!(!date_fits(2026, "2026-03-03", now) && !date_fits(2026, "2025-04-30", now));
        assert!(!date_fits(2026, "2026-02-29", now) && !date_fits(2026, "2025-13-01", now));
        assert!(date_fits(2024, "2024-02-29", now) && !date_fits(2024, "2024-09-01", now));
    }
}
