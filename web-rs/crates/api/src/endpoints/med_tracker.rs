//! The writes of the private tracker (`features/medschools/api/tracker.server.ts`, `lists.server.ts`'s
//! `addListToTracker`) and the one writer for anonymous sharing (`share-sync.server.ts`). Every tracker row is reached
//! through a cycle that carries the member's id; a missing row and another's are the same answer. After every
//! transaction the RMH events equal the shareable milestones under their cycle's flag.

use std::collections::{BTreeMap, HashMap, HashSet};

use hmac::{Hmac, KeyInit, Mac};
use http::{Method, StatusCode};
use serde::Serialize;
use sha2::Sha256;

use super::med;
use super::med_member;
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::{cuid, uuid_v4};
use crate::js::{self, At, Json};
use crate::limit::{Limit, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, integer, object, one_of, text};

const WRITES: Limit = Limit::new("mutation:medschools/tracker", WRITE.most, 60_000).by_member();
const SHARE: Limit = Limit::new("medschools-share", 10.0, 60_000).by_member();
const ADD_TO_TRACKER: Limit = Limit::new("medschools-add-to-tracker", 10.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    let cycle = "/api/medschools/me/tracker/cycle";
    let one = "/api/medschools/me/tracker/applications/$id";
    let milestone = "/api/medschools/me/tracker/applications/$id/milestones/$type";
    vec![
        endpoint(Method::PUT, cycle, put_cycle).limit(SHARE),
        endpoint(Method::DELETE, cycle, delete_cycle).limit(SHARE),
        endpoint(Method::POST, "/api/medschools/me/tracker/applications", add_application).limit(WRITES),
        endpoint(Method::PATCH, one, patch_application).limit(WRITES),
        endpoint(Method::DELETE, one, delete_application).limit(SHARE),
        endpoint(Method::PUT, milestone, put_milestone).limit(WRITES),
        endpoint(Method::DELETE, milestone, delete_milestone).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/tracker/import/save", import_save).limit(WRITES),
        endpoint(Method::POST, "/api/medschools/me/lists/$id/add-to-tracker", add_to_tracker).limit(ADD_TO_TRACKER),
    ]
}

const TYPES: &[&str] = &[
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
/// `SHAREABLE`: a type that leaves the private tables leaves as an event of the same name.
const SHARED: &[&str] = &["SECONDARY", "INTERVIEW", "WAITLIST", "REJECTION", "ACCEPTANCE", "WITHDRAWN", "HOLD"];
const PER_CYCLE: usize = 60;
const NOTES: usize = 1000;
const MIN_AGE_DAYS: i64 = 7;
const DAY_MS: i64 = 86_400_000;

// ── refusals ─────────────────────────────────────────────────────────────

enum Stop {
    Sharing,
    TooNew,
    Broke(Fail),
}

impl From<Fail> for Stop {
    fn from(fail: Fail) -> Stop {
        Stop::Broke(fail)
    }
}

impl From<tokio_postgres::Error> for Stop {
    fn from(error: tokio_postgres::Error) -> Stop {
        Stop::Broke(error.into())
    }
}

#[derive(Serialize)]
struct TooNew {
    error: String,
    code: &'static str,
    days: i64,
}

/// `sharingGuard`.
fn guard(done: Result<Reply, Stop>) -> Result<Reply, Fail> {
    match done {
        Ok(reply) => Ok(reply),
        Err(Stop::Sharing) => {
            Ok(Reply::code(503, "MEDSCHOOLS_SHARING_UNAVAILABLE", "Sharing is not available right now"))
        }
        Err(Stop::TooNew) => Ok(Reply::json(&TooNew {
            error: format!("Sharing needs an account at least {MIN_AGE_DAYS} days old"),
            code: "MEDSCHOOLS_ACCOUNT_TOO_NEW",
            days: MIN_AGE_DAYS,
        })?
        .status(StatusCode::CONFLICT)),
        Err(Stop::Broke(fail)) => Err(fail),
    }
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
    Ok(Reply::json(&Capped {
        error: format!("You can track up to {PER_CYCLE} schools in one cycle"),
        code: "MEDSCHOOLS_CAP",
        max: PER_CYCLE,
        existing: counts.map(|counts| counts.0),
        adding: counts.map(|counts| counts.1),
    })?
    .status(StatusCode::CONFLICT))
}

fn not_found() -> Reply {
    Reply::error(404, "Not found")
}

fn bad_input() -> Reply {
    Reply::error(400, "Invalid input")
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

// ── days ─────────────────────────────────────────────────────────────────

fn is_day_shape(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// A day that is on the calendar.
fn on_calendar(day: &str) -> bool {
    is_day_shape(day)
        && At::parse(day).is_some_and(|at| {
            let (year, month, date) = at.date();
            format!("{year:04}-{month:02}-{date:02}") == day
        })
}

/// `milestoneDateProblem(…) !== null`.
fn date_problem(cycle: i32, day: &str, now: At) -> bool {
    let (year, month, date) = now.plus(DAY_MS).date();
    let tomorrow = format!("{year:04}-{month:02}-{date:02}");
    !on_calendar(day)
        || day < format!("{}-05-01", cycle - 1).as_str()
        || day > format!("{cycle}-08-31").as_str()
        || day > tomorrow.as_str()
}

/// `!cycleYearProblem`.
fn in_window(year: i64, now: At) -> bool {
    let current = med::current_cycle(now);
    year >= current - 3 && year <= current + 1
}

// ── the sharing writer ───────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
struct Scope<'a> {
    year: Option<i32>,
    application: Option<&'a str>,
    milestone: Option<&'a str>,
}

struct Milestone {
    id: String,
    kind: String,
    day: String,
    school: String,
    program: String,
    year: i32,
    sharing: bool,
    ever: bool,
}

/// `school, program, cycle, day, type`.
type Cell = (String, String, i32, String, String);

impl Milestone {
    /// `cellKey(toSharedEvent(…))`.
    fn event(&self, sharing: bool) -> Option<Cell> {
        (sharing && SHARED.contains(&self.kind.as_str()))
            .then(|| (self.school.clone(), self.program.clone(), self.year, self.day.clone(), self.kind.clone()))
    }
}

fn secret() -> Option<String> {
    std::env::var("MEDSCHOOLS_DEDUPE_SECRET").ok().filter(|secret| js::len(secret) >= 16)
}

fn hash_of(secret: &str, milestone: &str) -> Result<String, Fail> {
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    let bytes = mac.chain_update(format!("RMH:milestone:{milestone}")).finalize().into_bytes();
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

async fn read_milestones(tx: &Tx, member: &str, scope: Scope<'_>) -> Result<Vec<Milestone>, Fail> {
    let sql = r#"select m.id, m.type::text, to_char(m.date, 'YYYY-MM-DD'), a."schoolId", a.program::text,
            c."cycleYear", c."shareAnonymously", c."everShared" or c."shareAnonymously"
        from med_tracker_cycle c
        join med_tracker_application a on a."cycleId" = c.id
        join med_tracker_milestone m on m."applicationId" = a.id
        where c."userId" = $1 and ($2::int4 is null or c."cycleYear" = $2) and ($3::text is null or a.id = $3)
            and ($4::text is null or m.type::text = $4)"#;
    let rows =
        tx.all("medTracker.milestones", sql, &[&member, &scope.year, &scope.application, &scope.milestone]).await?;
    rows.iter()
        .map(|row| {
            Ok(Milestone {
                id: row.try_get(0)?,
                kind: row.try_get(1)?,
                day: row.try_get(2)?,
                school: row.try_get(3)?,
                program: row.try_get(4)?,
                year: row.try_get(5)?,
                sharing: row.try_get(6)?,
                ever: row.try_get(7)?,
            })
        })
        .collect()
}

/// An event's columns, in the order of `EVENT`.
const EVENT: &str = r#""schoolId", program::text, "cycleYear", to_char("occurredAt", 'YYYY-MM-DD'), "eventType"::text"#;

fn cell(row: &tokio_postgres::Row, at: usize) -> Result<Cell, Fail> {
    Ok((
        row.try_get(at)?,
        row.try_get::<_, Option<String>>(at + 1)?.unwrap_or_else(|| "null".to_owned()),
        row.try_get(at + 2)?,
        row.try_get(at + 3)?,
        row.try_get(at + 4)?,
    ))
}

/// `rollupRmhCells`: the count rows of these cells, from the events. The caller holds the school locks.
async fn roll_up(tx: &Tx, cells: &HashSet<Cell>) -> Result<(), Fail> {
    let mut schools: BTreeMap<&str, Vec<&Cell>> = BTreeMap::new();
    for cell in cells {
        schools.entry(cell.0.as_str()).or_default().push(cell);
    }
    for (school, list) in schools {
        let days: Vec<String> = list.iter().map(|cell| cell.3.clone()).collect();
        let sql = r#"select "schoolId", program::text, "cycleYear", to_char("occurredAt", 'YYYY-MM-DD'),
                "eventType"::text, count(*) from med_cycle_event
            where "schoolId" = $1 and source::text = 'RMH' and "occurredAt" = any($2::text[]::timestamp[])
            group by 1, 2, 3, "occurredAt", 5"#;
        let mut counted: HashMap<Cell, i32> = HashMap::new();
        for row in &tx.all("medCycleEvent.cells", sql, &[&school, &days]).await? {
            *counted.entry(cell(row, 0)?).or_default() += row.try_get::<_, i64>(5)? as i32;
        }
        let sql = r#"select "schoolId", program::text, "cycleYear", to_char(date, 'YYYY-MM-DD'), "eventType"::text,
                id, count, contributors from med_cycle_count
            where "schoolId" = $1 and source::text = 'RMH' and date = any($2::text[]::date[])"#;
        let mut existing: HashMap<Cell, (String, i32, Option<i32>)> = HashMap::new();
        for row in &tx.all("medCycleCount.cells", sql, &[&school, &days]).await? {
            existing.insert(cell(row, 0)?, (row.try_get(5)?, row.try_get(6)?, row.try_get(7)?));
        }
        for wanted in list {
            let count = counted.get(wanted).copied().unwrap_or(0);
            match existing.get(wanted) {
                None if count == 0 => {}
                None => {
                    let sql = r#"insert into med_cycle_count (id, "schoolId", program, "cycleYear", date,
                            "eventType", source, count, contributors)
                        values ($1, $2, $3::text::"MedProgram", $4, $5::text::date, $6::text::"MedEventType",
                            'RMH', $7, $7)"#;
                    let id = uuid_v4();
                    tx.all(
                        "medCycleCount.create",
                        sql,
                        &[&id, &school, &wanted.1, &wanted.2, &wanted.3, &wanted.4, &count],
                    )
                    .await?;
                }
                Some((id, was, contributors)) if *was != count || *contributors != Some(count) => {
                    let sql = "update med_cycle_count set count = $2, contributors = $2 where id = $1";
                    tx.all("medCycleCount.update", sql, &[id, &count]).await?;
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

async fn school_locks(tx: &Tx, cells: &HashSet<Cell>) -> Result<(), Fail> {
    let mut schools: Vec<&str> = cells.iter().map(|cell| cell.0.as_str()).collect();
    schools.sort_unstable();
    schools.dedup();
    for school in schools {
        med::lock(tx, &format!("med-rmh:{school}")).await?;
    }
    Ok(())
}

/// Q8: sharing needs an account a week old.
async fn old_enough(tx: &Tx, member: &str) -> Result<(), Stop> {
    let sql = r#"select "createdAt" from "user" where id = $1"#;
    let made = tx.one("user.createdAt", sql, &[&member]).await?;
    let made: Option<At> = made.map(|row| row.try_get(0)).transpose()?;
    match made {
        Some(made) if At::now().0 - made.0 >= MIN_AGE_DAYS * DAY_MS => Ok(()),
        _ => Err(Stop::TooNew),
    }
}

/// `syncEvents`.
async fn sync_events(tx: &Tx, member: &str, milestones: &[Milestone], keep: bool) -> Result<(), Stop> {
    let desired: Vec<(&Milestone, Cell)> = milestones
        .iter()
        .filter_map(|m| (keep && m.sharing).then(|| m.event(true)).flatten().map(|e| (m, e)))
        .collect();
    if milestones.is_empty() {
        return Ok(());
    }
    let Some(secret) = secret() else {
        // Fail closed: with no secret, succeed only when no event could exist for these.
        if !desired.is_empty() {
            return Err(Stop::Sharing);
        }
        let possible: HashSet<Cell> = milestones.iter().filter(|m| m.ever).filter_map(|m| m.event(true)).collect();
        if !possible.is_empty() {
            let schools: Vec<String> = possible.iter().map(|cell| cell.0.clone()).collect();
            let days: Vec<String> = possible.iter().map(|cell| cell.3.clone()).collect();
            let sql = format!(
                r#"select {EVENT} from med_cycle_event where source::text = 'RMH' and "schoolId" = any($1)
                    and "occurredAt" = any($2::text[]::timestamp[])"#
            );
            for row in &tx.all("medCycleEvent.possible", &sql, &[&schools, &days]).await? {
                if possible.contains(&cell(row, 0)?) {
                    return Err(Stop::Sharing);
                }
            }
        }
        return Ok(());
    };
    if !desired.is_empty() {
        old_enough(tx, member).await?;
    }
    let mut hashes: HashMap<&str, String> = HashMap::new();
    for m in milestones {
        hashes.insert(m.id.as_str(), hash_of(&secret, &m.id)?);
    }
    let all: Vec<String> = hashes.values().cloned().collect();
    let sql = format!(
        r#"select {EVENT}, id, "dedupeHash" from med_cycle_event
            where source::text = 'RMH' and "dedupeHash" = any($1)"#
    );
    let mut cells = HashSet::new();
    let mut stored: HashMap<String, (String, Cell)> = HashMap::new();
    for row in &tx.all("medCycleEvent.mine", &sql, &[&all]).await? {
        let was = cell(row, 0)?;
        cells.insert(was.clone());
        stored.insert(row.try_get(6)?, (row.try_get(5)?, was));
    }
    cells.extend(desired.iter().map(|(_, e)| e.clone()));
    school_locks(tx, &cells).await?;

    let wanted: HashSet<&str> = desired.iter().filter_map(|(m, _)| hashes.get(m.id.as_str())).map(|h| &**h).collect();
    let stale: Vec<String> =
        stored.iter().filter(|(hash, _)| !wanted.contains(hash.as_str())).map(|(_, (id, _))| id.clone()).collect();
    if !stale.is_empty() {
        tx.all("medCycleEvent.delete", "delete from med_cycle_event where id = any($1)", &[&stale]).await?;
    }
    for (m, e) in &desired {
        let hash = hashes.get(m.id.as_str()).ok_or_else(|| Fail::broke("no hash"))?;
        let day = &e.3;
        match stored.get(hash) {
            None => {
                let sql = r#"insert into med_cycle_event (id, "schoolId", "cycleYear", program, "eventType",
                        "occurredAt", "ingestedAt", source, "dedupeHash", "inState")
                    values ($1, $2, $3, $4::text::"MedProgram", $5::text::"MedEventType", $6::text::timestamp,
                        $6::text::timestamp, 'RMH', $7, null)"#;
                let id = uuid_v4();
                tx.all("medCycleEvent.create", sql, &[&id, &e.0, &e.2, &e.1, &e.4, day, hash]).await?;
            }
            Some((id, had)) if had != e => {
                let sql = r#"update med_cycle_event set "schoolId" = $2, "cycleYear" = $3,
                        program = $4::text::"MedProgram", "eventType" = $5::text::"MedEventType",
                        "occurredAt" = $6::text::timestamp, "ingestedAt" = $6::text::timestamp where id = $1"#;
                tx.all("medCycleEvent.update", sql, &[id, &e.0, &e.2, &e.1, &e.4, day]).await?;
            }
            Some(_) => {}
        }
    }
    roll_up(tx, &cells).await?;
    Ok(())
}

/// The transaction of one member's tracker, under their lock.
async fn locked(ctx: &Ctx, member: &str) -> Result<Tx, Fail> {
    let tx = ctx.db.begin().await?;
    med::lock(&tx, &format!("med-tracker:{member}")).await?;
    Ok(tx)
}

/// The end of `withShared`: the events follow what was written, and it all stands or none of it.
async fn reconcile(tx: Tx, member: &str, scope: Scope<'_>) -> Result<(), Stop> {
    let milestones = read_milestones(&tx, member, scope).await?;
    sync_events(&tx, member, &milestones, true).await?;
    tx.commit().await?;
    Ok(())
}

/// The end of `withSharedErase`: the events of what went, go.
async fn erased(tx: Tx, member: &str, scope: Scope<'_>, before: Vec<Milestone>) -> Result<(), Stop> {
    let after = read_milestones(&tx, member, scope).await?;
    let left: HashSet<&str> = after.iter().map(|m| m.id.as_str()).collect();
    let gone: Vec<Milestone> = before.into_iter().filter(|m| !left.contains(m.id.as_str())).collect();
    if !gone.is_empty() {
        sync_events(&tx, member, &gone, false).await?;
        sync_events(&tx, member, &after, true).await?;
    }
    tx.commit().await?;
    Ok(())
}

// ── rows ─────────────────────────────────────────────────────────────────

/// The cycle's year and id of an application that is the member's.
async fn owned(tx: &Tx, member: &str, application: &str) -> Result<Option<(String, i32)>, Fail> {
    let sql = r#"select c.id, c."cycleYear" from med_tracker_application a
        join med_tracker_cycle c on c.id = a."cycleId" where a.id = $1 and c."userId" = $2"#;
    let row = tx.one("medTrackerApplication.owned", sql, &[&application, &member]).await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

async fn cycle_of(tx: &Tx, member: &str, year: i32) -> Result<Option<String>, Fail> {
    let sql = r#"select id from med_tracker_cycle where "userId" = $1 and "cycleYear" = $2"#;
    let row = tx.one("medTrackerCycle.byYear", sql, &[&member, &year]).await?;
    row.map(|row| row.try_get(0).map_err(Fail::from)).transpose()
}

/// `upsertCycleRow`; `home` of None leaves the home state alone.
async fn upsert_cycle(tx: &Tx, member: &str, year: i32, share: bool, home: Option<Option<String>>) -> Result<(), Fail> {
    let sql = r#"insert into med_tracker_cycle as c (id, "userId", "cycleYear", "homeState", "shareAnonymously",
            "everShared", "updatedAt") values ($1, $2, $3, $4, $5, $5, $6)
        on conflict ("userId", "cycleYear") do update set "shareAnonymously" = $5,
            "everShared" = c."everShared" or $5,
            "homeState" = case when $7 then $4 else c."homeState" end, "updatedAt" = $6"#;
    let (id, now, says) = (cuid(), At::now(), home.is_some());
    let home = home.flatten();
    tx.all("medTrackerCycle.upsert", sql, &[&id, &member, &year, &home, &share, &now, &says]).await?;
    Ok(())
}

async fn create_application(tx: &Tx, cycle: &str, school: &str, program: &str) -> Result<String, Fail> {
    let sql = r#"insert into med_tracker_application (id, "cycleId", "schoolId", program)
        values ($1, $2, $3, $4::text::"MedProgram")"#;
    let id = cuid();
    tx.all("medTrackerApplication.create", sql, &[&id, &cycle, &school, &program]).await?;
    Ok(id)
}

async fn upsert_milestone(tx: &Tx, application: &str, kind: &str, day: &str) -> Result<(), Fail> {
    let sql = r#"insert into med_tracker_milestone (id, "applicationId", type, date, "updatedAt")
        values ($1, $2, $3::text::"MedMilestoneType", $4::text::date, $5)
        on conflict ("applicationId", type) do update set date = excluded.date, "updatedAt" = excluded."updatedAt""#;
    let (id, now) = (cuid(), At::now());
    tx.all("medTrackerMilestone.upsert", sql, &[&id, &application, &kind, &day, &now]).await?;
    Ok(())
}

/// `applicationDto`.
async fn application(ctx: &Ctx, member: &str, id: &str) -> Result<Option<med_member::Application>, Fail> {
    let sql = r#"select c.id from med_tracker_application a join med_tracker_cycle c on c.id = a."cycleId"
        where a.id = $1 and c."userId" = $2"#;
    let Some(row) = ctx.db.one("medTrackerApplication.cycle", sql, &[&id, &member]).await? else {
        return Ok(None);
    };
    let cycle: String = row.try_get(0)?;
    Ok(med_member::applications(ctx, &cycle).await?.into_iter().find(|app| app.id == id))
}

/// `getPrefs(…).homeState`.
async fn home_of(ctx: &Ctx, member: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select "homeState" from med_user_prefs where "userId" = $1"#;
    let row = ctx.db.one("medUserPrefs.home", sql, &[&member]).await?;
    let home: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    Ok(med::home_state(home.as_deref()).unwrap_or(None))
}

// ── cycles ───────────────────────────────────────────────────────────────

fn window_year(value: &Json) -> Result<i32, No> {
    let year = integer(1000..=9999)(value)?;
    if in_window(year, At::now()) { Ok(year as i32) } else { Err(No) }
}

struct NewCycle {
    year: i32,
    home: Option<Option<String>>,
    share: bool,
}

impl Input for NewCycle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "homeState", "shareAnonymously"])?;
        let home = fields.nullable("homeState", text(0..=8))?;
        let home = match home {
            None => None,
            Some(home) => Some(med::home_state(home)?),
        };
        Ok(NewCycle {
            year: fields.must("cycleYear", window_year)?,
            home,
            share: fields.must("shareAnonymously", boolean)?,
        })
    }
}

async fn put_cycle(ctx: Ctx, new: NewCycle) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let done = async {
        let tx = locked(&ctx, &member).await?;
        if new.share {
            if secret().is_none() {
                return Err(Stop::Sharing);
            }
            old_enough(&tx, &member).await?;
        }
        upsert_cycle(&tx, &member, new.year, new.share, new.home).await?;
        reconcile(tx, &member, Scope { year: Some(new.year), ..Scope::default() }).await?;
        Ok(med_member::tracker_reply(&ctx, Some(new.year.into())).await?)
    };
    guard(done.await)
}

struct KnownYear(i32);

impl Input for KnownYear {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["cycleYear"])?;
        Ok(KnownYear(given.query.integer("cycleYear", 2000..=2100)?.ok_or(Invalid::Query)? as i32))
    }
}

async fn delete_cycle(ctx: Ctx, KnownYear(year): KnownYear) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let scope = Scope { year: Some(year), ..Scope::default() };
        let before = read_milestones(&tx, &member, scope).await?;
        let found = cycle_of(&tx, &member, year).await?;
        if let Some(cycle) = &found {
            tx.all("medTrackerCycle.delete", "delete from med_tracker_cycle where id = $1", &[cycle]).await?;
        }
        erased(tx, &member, scope, before).await?;
        Ok(match found {
            Some(_) => Reply::json(&Done { ok: true })?,
            None => not_found(),
        })
    };
    guard(done.await)
}

// ── applications ─────────────────────────────────────────────────────────

fn slug(value: &Json) -> Result<String, No> {
    value.as_str().filter(|slug| med::is_slug(slug)).map(str::to_owned).ok_or(No)
}

fn program(value: &Json) -> Result<&'static str, No> {
    one_of(&["REG", "PHD"])(value)
}

struct NewApplication {
    year: i32,
    school: String,
    program: &'static str,
}

impl Input for NewApplication {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "schoolSlug", "program"])?;
        Ok(NewApplication {
            year: fields.must("cycleYear", window_year)?,
            school: fields.must("schoolSlug", slug)?,
            program: fields.must("program", program)?,
        })
    }
}

enum Added {
    Made(String),
    Duplicate,
    Cap,
    Missing,
}

async fn add_application(ctx: Ctx, new: NewApplication) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let added = 'added: {
            let Some(cycle) = cycle_of(&tx, &member, new.year).await? else { break 'added Added::Missing };
            let sql = "select id, active from med_school where slug = $1";
            let school = tx.one("medSchool.bySlug", sql, &[&new.school]).await?;
            let school = match school {
                Some(row) if row.try_get::<_, bool>(1)? => row.try_get::<_, String>(0)?,
                _ => break 'added Added::Missing,
            };
            let sql = r#"select 1 from med_tracker_application
                where "cycleId" = $1 and "schoolId" = $2 and program::text = $3"#;
            if tx.one("medTrackerApplication.same", sql, &[&cycle, &school, &new.program]).await?.is_some() {
                break 'added Added::Duplicate;
            }
            let sql = r#"select count(*) from med_tracker_application where "cycleId" = $1"#;
            let count: i64 = tx.must("medTrackerApplication.count", sql, &[&cycle]).await?.try_get(0)?;
            if count >= PER_CYCLE as i64 {
                break 'added Added::Cap;
            }
            Added::Made(create_application(&tx, &cycle, &school, new.program).await?)
        };
        reconcile(tx, &member, Scope { year: Some(new.year), ..Scope::default() }).await?;
        Ok(match added {
            Added::Made(id) => match application(&ctx, &member, &id).await? {
                Some(made) => Reply::json(&made)?,
                None => not_found(),
            },
            Added::Duplicate => Reply::code(409, "MEDSCHOOLS_DUPLICATE", "That school is already in this cycle"),
            Added::Cap => capped(None)?,
            Added::Missing => not_found(),
        })
    };
    guard(done.await)
}

/// `userText(trackerNotes)`, then `cleanText`.
struct Notes(Option<String>);

fn notes(value: &Json) -> Result<Option<String>, No> {
    if value.is_null() {
        return Ok(None);
    }
    let raw = text(0..=NOTES * 4 + 64)(value)?;
    let clean = med::clean_text(raw, NOTES);
    if clean.is_none() && med::clean_text(raw, usize::MAX).is_some() { Err(No) } else { Ok(clean) }
}

impl Input for Notes {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Notes(object(given.body)?.only(&["notes"])?.must("notes", notes)?))
    }
}

async fn patch_application(ctx: Ctx, new: Notes) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let found = owned(&tx, &member, id).await?.is_some();
        if found {
            let sql = "update med_tracker_application set notes = $2 where id = $1";
            tx.all("medTrackerApplication.notes", sql, &[&id, &new.0]).await?;
        }
        reconcile(tx, &member, Scope { application: Some(id), ..Scope::default() }).await?;
        let shown = if found { application(&ctx, &member, id).await? } else { None };
        Ok(match shown {
            Some(app) => Reply::json(&app)?,
            None => not_found(),
        })
    };
    guard(done.await)
}

async fn delete_application(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let scope = Scope { application: Some(id), ..Scope::default() };
        let before = read_milestones(&tx, &member, scope).await?;
        let found = owned(&tx, &member, id).await?.is_some();
        if found {
            tx.all("medTrackerApplication.delete", "delete from med_tracker_application where id = $1", &[&id]).await?;
        }
        erased(tx, &member, scope, before).await?;
        Ok(if found { Reply::json(&Done { ok: true })? } else { not_found() })
    };
    guard(done.await)
}

// ── milestones ───────────────────────────────────────────────────────────

struct Day(String);

impl Input for Day {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["date"])?;
        let date = fields.must("date", |v| v.as_str().filter(|day| is_day_shape(day)).ok_or(No))?;
        Ok(Day(date.to_owned()))
    }
}

async fn put_milestone(ctx: Ctx, Day(day): Day) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let kind = ctx.param("type");
    if !TYPES.contains(&kind) {
        return Ok(bad_input());
    }
    let done = async {
        let tx = locked(&ctx, &member).await?;
        // None is missing, Some(false) a day that is not the cycle's.
        let written = match owned(&tx, &member, id).await? {
            None => None,
            Some((_, year)) if date_problem(year, &day, At::now()) => Some(false),
            Some(_) => {
                upsert_milestone(&tx, id, kind, &day).await?;
                Some(true)
            }
        };
        reconcile(tx, &member, Scope { application: Some(id), milestone: Some(kind), ..Scope::default() }).await?;
        Ok(match written {
            None => not_found(),
            Some(false) => bad_input(),
            Some(true) => match application(&ctx, &member, id).await? {
                Some(app) => Reply::json(&app)?,
                None => not_found(),
            },
        })
    };
    guard(done.await)
}

async fn delete_milestone(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let kind = ctx.param("type");
    if !TYPES.contains(&kind) {
        return Ok(bad_input());
    }
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let scope = Scope { application: Some(id), milestone: Some(kind), ..Scope::default() };
        let before = read_milestones(&tx, &member, scope).await?;
        let found = owned(&tx, &member, id).await?.is_some();
        if found {
            let sql = r#"delete from med_tracker_milestone where "applicationId" = $1 and type::text = $2"#;
            tx.all("medTrackerMilestone.delete", sql, &[&id, &kind]).await?;
        }
        erased(tx, &member, scope, before).await?;
        let shown = if found { application(&ctx, &member, id).await? } else { None };
        Ok(match shown {
            Some(app) => Reply::json(&app)?,
            None => not_found(),
        })
    };
    guard(done.await)
}

// ── the import and the list ──────────────────────────────────────────────

struct Dated {
    kind: &'static str,
    day: String,
    overwrite: bool,
}

struct ImportRow {
    slug: String,
    program: &'static str,
    milestones: Vec<Dated>,
}

fn dated(value: &Json) -> Result<Dated, No> {
    let fields = object(value)?.only(&["type", "date", "overwrite"])?;
    let day = fields.must("date", |v| v.as_str().filter(|day| is_day_shape(day)).ok_or(No))?;
    Ok(Dated {
        kind: fields.must("type", |v| TYPES.iter().find(|t| v.as_str() == Some(**t)).copied().ok_or(No))?,
        day: day.to_owned(),
        overwrite: fields.must("overwrite", boolean)?,
    })
}

fn import_row(value: &Json) -> Result<ImportRow, No> {
    let fields = object(value)?.only(&["slug", "program", "milestones"])?;
    Ok(ImportRow {
        slug: fields.must("slug", slug)?,
        program: fields.must("program", program)?,
        milestones: fields.must("milestones", array(1..=TYPES.len(), dated))?,
    })
}

struct Import {
    year: i32,
    rows: Vec<ImportRow>,
}

impl Input for Import {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "rows"])?;
        Ok(Import {
            year: fields.must("cycleYear", window_year)?,
            rows: fields.must("rows", array(1..=60, import_row))?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    cycle_year: i32,
    schools_added: usize,
    added: usize,
    overwritten: usize,
    unchanged: usize,
    conflicts: usize,
    invalid: usize,
}

async fn import_save(ctx: Ctx, new: Import) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let now = At::now();
    if !in_window(new.year.into(), now) {
        return Ok(bad_input());
    }
    let home = home_of(&ctx, &member).await?;
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let mut out = Saved {
            cycle_year: new.year,
            schools_added: 0,
            added: 0,
            overwritten: 0,
            unchanged: 0,
            conflicts: 0,
            invalid: 0,
        };
        // The same school and program twice in the body is one application, and the first date of a type wins.
        let mut wanted: Vec<(&str, &str, Vec<&Dated>)> = Vec::new();
        for row in &new.rows {
            let at = match wanted.iter().position(|w| w.0 == row.slug && w.1 == row.program) {
                Some(at) => at,
                None => {
                    wanted.push((&row.slug, row.program, Vec::new()));
                    wanted.len() - 1
                }
            };
            for m in &row.milestones {
                if !wanted[at].2.iter().any(|known| known.kind == m.kind) {
                    wanted[at].2.push(m);
                }
            }
        }
        let slugs: Vec<String> = wanted.iter().map(|w| w.0.to_owned()).collect();
        let sql = "select slug, id from med_school where slug = any($1) and active";
        let mut schools: HashMap<String, String> = HashMap::new();
        for row in &tx.all("medSchool.active", sql, &[&slugs]).await? {
            schools.insert(row.try_get(0)?, row.try_get(1)?);
        }
        let mut cycle = cycle_of(&tx, &member, new.year).await?;
        let mut applications: HashMap<(String, String), String> = HashMap::new();
        if let Some(cycle) = &cycle {
            let sql = r#"select "schoolId", program::text, id from med_tracker_application where "cycleId" = $1"#;
            for row in &tx.all("medTrackerApplication.ofCycleIds", sql, &[cycle]).await? {
                applications.insert((row.try_get(0)?, row.try_get(1)?), row.try_get(2)?);
            }
        }
        let creating = wanted
            .iter()
            .filter(|w| {
                schools.get(w.0).is_some_and(|school| {
                    !applications.contains_key(&(school.clone(), w.1.to_owned()))
                        && w.2.iter().any(|m| !date_problem(new.year, &m.day, now))
                })
            })
            .count();
        if applications.len() + creating > PER_CYCLE {
            reconcile(tx, &member, Scope { year: Some(new.year), ..Scope::default() }).await?;
            return Ok(capped(Some((applications.len(), creating)))?);
        }
        out.invalid += wanted.iter().filter(|w| !schools.contains_key(w.0)).map(|w| w.2.len()).sum::<usize>();
        for (slug, program, dates) in &wanted {
            let Some(school) = schools.get(*slug) else { continue };
            let good: Vec<&&Dated> = dates.iter().filter(|m| !date_problem(new.year, &m.day, now)).collect();
            out.invalid += dates.len() - good.len();
            if good.is_empty() {
                continue;
            }
            let key = (school.clone(), (*program).to_owned());
            let application = match applications.get(&key) {
                Some(id) => id.clone(),
                None => {
                    // The cycle is made when the first school needs it.
                    let cycle_id = match &cycle {
                        Some(id) => id.clone(),
                        None => {
                            upsert_cycle(&tx, &member, new.year, false, Some(home.clone())).await?;
                            let Some(id) = cycle_of(&tx, &member, new.year).await? else {
                                return Err(Fail::broke("cycle was not created").into());
                            };
                            cycle = Some(id.clone());
                            id
                        }
                    };
                    out.schools_added += 1;
                    create_application(&tx, &cycle_id, school, program).await?
                }
            };
            let sql = r#"select type::text, to_char(date, 'YYYY-MM-DD') from med_tracker_milestone
                where "applicationId" = $1"#;
            let mut have: HashMap<String, String> = HashMap::new();
            for row in &tx.all("medTrackerMilestone.ofApplication", sql, &[&application]).await? {
                have.insert(row.try_get(0)?, row.try_get(1)?);
            }
            for m in good {
                match have.get(m.kind) {
                    Some(was) if *was == m.day => out.unchanged += 1,
                    Some(_) if !m.overwrite => out.conflicts += 1,
                    was => {
                        upsert_milestone(&tx, &application, m.kind, &m.day).await?;
                        if was.is_none() {
                            out.added += 1;
                        } else {
                            out.overwritten += 1;
                        }
                    }
                }
            }
        }
        reconcile(tx, &member, Scope { year: Some(new.year), ..Scope::default() }).await?;
        Ok(Reply::json(&out)?)
    };
    guard(done.await)
}

/// `cycleYear`, or the current one.
struct IntoCycle(Option<i32>);

impl Input for IntoCycle {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear"])?;
        Ok(IntoCycle(fields.maybe("cycleYear", window_year)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Copied {
    cycle_year: i32,
    added: usize,
    skipped: usize,
}

async fn add_to_tracker(ctx: Ctx, IntoCycle(asked): IntoCycle) -> Result<Reply, Fail> {
    let member = ctx.me()?.id.clone();
    let list = ctx.param("id");
    let now = At::now();
    let year = asked.unwrap_or_else(|| med::current_cycle(now) as i32);
    if !in_window(year.into(), now) {
        return Ok(not_found());
    }
    let sql = r#"select 1 from med_school_list where id = $1 and "userId" = $2"#;
    if ctx.db.one("medSchoolList.owned", sql, &[&list, &member]).await?.is_none() {
        return Ok(not_found());
    }
    let sql = r#"select "schoolId", program::text from med_school_list_item where "listId" = $1
        order by position, id collate "C""#;
    let mut wanted: Vec<(String, &str)> = Vec::new();
    for row in &ctx.db.all("medSchoolListItem.ofList", sql, &[&list]).await? {
        let program = if row.try_get::<_, &str>(1)? == "PHD" { "PHD" } else { "REG" };
        let item = (row.try_get::<_, String>(0)?, program);
        if !wanted.contains(&item) {
            wanted.push(item);
        }
    }
    let home = home_of(&ctx, &member).await?;
    let done = async {
        let tx = locked(&ctx, &member).await?;
        let cycle = cycle_of(&tx, &member, year).await?;
        let mut have: HashSet<(String, String)> = HashSet::new();
        let mut existing = 0;
        if let Some(cycle) = &cycle {
            let sql = r#"select "schoolId", program::text from med_tracker_application where "cycleId" = $1"#;
            for row in &tx.all("medTrackerApplication.ofCycleSchools", sql, &[cycle]).await? {
                have.insert((row.try_get(0)?, row.try_get(1)?));
                existing += 1;
            }
        }
        let adding: Vec<&(String, &str)> = wanted
            .iter()
            .filter(|(school, program)| !have.contains(&(school.clone(), (*program).to_owned())))
            .collect();
        let scope = Scope { year: Some(year), ..Scope::default() };
        if existing + adding.len() > PER_CYCLE {
            reconcile(tx, &member, scope).await?;
            return Ok(capped(Some((existing, adding.len())))?);
        }
        let cycle = match cycle {
            Some(id) => id,
            None => {
                upsert_cycle(&tx, &member, year, false, Some(home.clone())).await?;
                let Some(id) = cycle_of(&tx, &member, year).await? else {
                    return Err(Fail::broke("cycle was not created").into());
                };
                id
            }
        };
        for (school, program) in &adding {
            create_application(&tx, &cycle, school, program).await?;
        }
        reconcile(tx, &member, scope).await?;
        Ok(Reply::json(&Copied { cycle_year: year, added: adding.len(), skipped: wanted.len() - adding.len() })?)
    };
    guard(done.await)
}
