//! The public Med Schools reads (`features/medschools/api/{read,live-summary}.server.ts`). Nobody is asked who they
//! are, and every body is the same for everybody. What keeps a member's tracker private is here as it is there: an
//! RMH count is shown only from its daily snapshot, with three contributors or more, and never for today; an RMH
//! event is never shown by itself. A search by name is Node's, which matches with typos and acronyms.

use std::collections::HashMap;

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use http::Method;
use serde::Serialize;

use super::med;
use crate::db::{Args, Sql};
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::READ;
use crate::reply::Reply;

pub(super) const MINUTE: Cached = Cached::public(30).shared(60).stale(120);
const LIVE: Cached = Cached::public(15).shared(15).stale(30);
pub(super) const SLOW: Cached = Cached::public(60).shared(300).stale(600);
const DAILY: Cached = Cached::public(300).shared(600).stale(1800);

pub fn endpoints() -> Vec<Endpoint> {
    let public = |endpoint: Endpoint, cached| endpoint.for_whom(Who::Unasked).limit(READ).cached(cached);
    vec![
        public(endpoint(Method::GET, "/api/medschools/schools", schools), MINUTE),
        public(endpoint(Method::GET, "/api/medschools/today", today), MINUTE),
        public(endpoint(Method::GET, "/api/medschools/live", live), LIVE),
        public(endpoint(Method::GET, "/api/medschools/live/summary", summary), LIVE),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/activity", activity), MINUTE),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/history", history), MINUTE),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/forecast", forecast), DAILY),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/arrivals", arrivals), SLOW),
    ]
}

// The engine's rules (`engine/{public-read,floor,cycle,programs}.ts`, `engine/stats/waves.ts`).

const PRIMARY: [&str; 5] = ["CYCLETRACK", "ADMIT", "SDN", "RMH", "MDAPPLICANTS"];
const CHARTED: [&str; 5] = ["INTERVIEW", "SECONDARY", "WAITLIST", "REJECTION", "ACCEPTANCE"];
const EVENTS: [&str; 7] = ["SECONDARY", "INTERVIEW", "WAITLIST", "REJECTION", "ACCEPTANCE", "WITHDRAWN", "HOLD"];
const PROGRAMS: [&str; 4] = ["md", "md-phd", "do", "do-phd"];
const PAIRS: [(&str, &str); 4] = [("MD", "REG"), ("MD", "PHD"), ("DO", "REG"), ("DO", "PHD")];
const K: i32 = 3;

/// `floorWhere`, for the count rows that are `c` in a statement whose parameter `today` is the day as text.
pub(super) fn floor(today: &str) -> String {
    format!(
        r#"(c.source <> 'RMH' or (c.source = 'RMH' and c."publishedContributors" >= {K} and c.date < {today}::text::date))"#
    )
}

pub(super) fn day(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// The number of a `YYYY-MM-DD` among the days.
pub(super) fn index(date: &str) -> Result<i64, Fail> {
    At::parse(date).map(|at| at.0.div_euclid(js::DAY)).ok_or_else(|| Fail::broke("no date"))
}

pub(super) fn add_days(date: &str, days: i64) -> Result<String, Fail> {
    Ok(day(At((index(date)? + days) * js::DAY)))
}

/// `cycleYearOf(date, type)`: the month from 1 at which the type belongs to the next entry year.
fn turns_in(event: &str) -> i64 {
    match event {
        "SECONDARY" => 6,
        "INTERVIEW" => 7,
        _ => 9,
    }
}

fn cycle_of(at: At, event: &str) -> i64 {
    let (year, month, _) = at.date();
    if month < turns_in(event) { year } else { year + 1 }
}

/// `toISOString()` of the minute.
fn to_minute(at: At) -> At {
    At(at.0 - at.0.rem_euclid(60_000))
}

pub(super) fn programs_of(program: Option<&str>) -> Vec<String> {
    match program {
        Some("REG") => vec!["REG".to_owned()],
        Some("PHD") => vec!["PHD".to_owned()],
        _ => vec!["REG".to_owned(), "PHD".to_owned()],
    }
}

fn source_of(source: Option<&str>) -> Option<&'static str> {
    match source {
        Some("admit") => Some("ADMIT"),
        Some("cycletrack") => Some("CYCLETRACK"),
        _ => None,
    }
}

/// The first of the primary order that is there, the reader's choice before the rest.
fn pick<'a>(present: &[&'a str], prefer: Option<&str>) -> Option<&'a str> {
    prefer.into_iter().chain(PRIMARY).find_map(|wanted| present.iter().copied().find(|source| *source == wanted))
}

/// One count as it may be shown: an RMH row's published figures, any other row's own.
#[derive(Clone)]
struct Cell {
    source: String,
    date: String,
    event: String,
    count: i64,
}

/// Rows of `source, date, eventType, count, contributors, publishedCount, publishedContributors`, from column `at`, as
/// `publicCell` and `applyKFloor` leave them.
fn cell(row: &tokio_postgres::Row, at: usize, today: &str) -> Result<Option<Cell>, Fail> {
    let source: String = row.try_get(at)?;
    let date: String = row.try_get(at + 1)?;
    let (count, contributors): (Option<i32>, Option<i32>) = if source == "RMH" {
        (row.try_get(at + 5)?, row.try_get(at + 6)?)
    } else {
        (row.try_get(at + 3)?, row.try_get(at + 4)?)
    };
    let Some(count) = count else { return Ok(None) };
    if source == "RMH" && (contributors.is_none_or(|n| n < K) || date.as_str() >= today) {
        return Ok(None);
    }
    Ok(Some(Cell { source, date, event: row.try_get(at + 2)?, count: i64::from(count) }))
}

const CELLS: &str = r#"c.source::text, to_char(c.date, 'YYYY-MM-DD'), c."eventType"::text, c.count, c.contributors,
    c."publishedCount", c."publishedContributors""#;

/// REG and PHD of one source, day and type added together. Never two sources.
fn summed<'a>(cells: impl Iterator<Item = &'a Cell>) -> Vec<Cell> {
    let mut out: Vec<Cell> = Vec::new();
    let mut places: HashMap<(String, String, String), usize> = HashMap::new();
    for c in cells {
        let key = (c.source.clone(), c.date.clone(), c.event.clone());
        match places.get(&key) {
            Some(place) => out[*place].count += c.count,
            None => {
                places.insert(key, out.len());
                out.push(c.clone());
            }
        }
    }
    out
}

#[derive(Serialize, Clone)]
struct Day {
    date: String,
    count: i64,
}

#[derive(Serialize)]
struct SourceDays {
    source: String,
    days: Vec<Day>,
    total: i64,
}

struct Series {
    primary: Option<String>,
    sources: Vec<SourceDays>,
}

/// `buildTypeSeries` of cells that are already floored.
fn series(cells: &[&Cell], prefer: Option<&str>) -> Series {
    let sources: Vec<SourceDays> = PRIMARY
        .iter()
        .filter_map(|source| {
            let mut days: Vec<Day> = cells
                .iter()
                .filter(|c| c.source == *source)
                .map(|c| Day { date: c.date.clone(), count: c.count })
                .collect();
            if days.is_empty() {
                return None;
            }
            days.sort_by(|a, b| a.date.cmp(&b.date));
            let total = days.iter().map(|d| d.count).sum();
            Some(SourceDays { source: (*source).to_owned(), days, total })
        })
        .collect();
    let present: Vec<&str> = sources.iter().map(|s| s.source.as_str()).collect();
    let primary = pick(&present, prefer).map(str::to_owned);
    Series { primary, sources }
}

#[derive(Serialize)]
struct Wave {
    date: String,
    count: i64,
    baseline: f64,
}

/// `detectWaves`: a day with five reports or more and over three times the median of the fourteen before it, once
/// there are seven days to compare with. `days` are dates of one source.
fn waves(days: &[Day], day_zero: &str) -> Result<Vec<Wave>, Fail> {
    let zero = index(day_zero)?;
    let mut by_day: HashMap<i64, i64> = HashMap::new();
    for d in days {
        *by_day.entry(index(&d.date)? - zero).or_default() += d.count;
    }
    let (Some(first), Some(last)) = (by_day.keys().min().copied(), by_day.keys().max().copied()) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for at in first + 7..=last {
        let count = by_day.get(&at).copied().unwrap_or(0);
        if count < 5 {
            continue;
        }
        let mut before: Vec<i64> = ((at - 14).max(first)..at).map(|d| by_day.get(&d).copied().unwrap_or(0)).collect();
        before.sort_unstable();
        let place = (before.len().saturating_sub(1)) as f64 * 0.5;
        let low = before.get(place.floor() as usize).copied().unwrap_or(0) as f64;
        let high = before.get(place.ceil() as usize).copied().map_or(low, |v| v as f64);
        let baseline = low + (high - low) * (place - place.floor());
        if count as f64 > 3.0 * baseline {
            out.push(Wave { date: add_days(day_zero, at)?, count, baseline });
        }
    }
    Ok(out)
}

// Schools and cycles.

pub(super) struct Found {
    pub id: String,
    pub state: String,
    pub city: String,
}

pub(super) async fn find_school(ctx: &Ctx) -> Result<Option<Found>, Fail> {
    let slug = ctx.param("slug");
    if !med::is_slug(slug) {
        return Ok(None);
    }
    let sql = "select id, state, city from med_school where slug = $1 and active limit 1";
    let row = ctx.db.one("medSchool.open", sql, &[&slug]).await?;
    row.map(|row| Ok(Found { id: row.try_get(0)?, state: row.try_get(1)?, city: row.try_get(2)? })).transpose()
}

pub(super) fn not_found() -> Result<Reply, Fail> {
    Ok(Reply::error(404, "Not found"))
}

/// The one cycle the site shows: the newest with a floored interview anywhere, at most the one that began on the 1st
/// of June, unless one was asked for.
pub(super) async fn site_cycle(ctx: &Ctx, now: At, asked: Option<i64>) -> Result<i64, Fail> {
    let sql = format!(
        r#"select c."cycleYear" from med_cycle_count c
        where c."eventType" = 'INTERVIEW' and {} order by c."cycleYear" desc limit 1"#,
        floor("$1")
    );
    let latest = ctx.db.one("medCycleCount.latestCycle", &sql, &[&day(now)]).await?;
    let latest: Option<i32> = latest.map(|row| row.try_get(0)).transpose()?;
    let rollover = med::current_cycle(now);
    Ok(asked.unwrap_or_else(|| latest.map_or(rollover, |latest| rollover.min(i64::from(latest)))))
}

/// The cycle's day zero and whether it is a guess.
async fn day_zero(ctx: &Ctx, cycle: i32) -> Result<(String, bool), Fail> {
    let sql = r#"select to_char("dayZeroOn", 'YYYY-MM-DD'), "dateEstimated" from med_cycle where "cycleYear" = $1"#;
    Ok(match ctx.db.one("medCycle.one", sql, &[&cycle]).await? {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (format!("{}-06-01", cycle - 1), true),
    })
}

pub(super) fn cycle_arg(cycle: i64) -> Result<i32, Fail> {
    i32::try_from(cycle).map_err(Fail::broke)
}

// What the address may say (`read-schemas.ts`).

/// `programs=`: one to four of the keys, commas between.
fn program_list<'a>(given: &Given<'a>) -> Result<Option<&'a str>, Invalid> {
    let value = given.query.text("programs", 0..=40)?;
    match value {
        Some(list) if list.split(',').count() > 4 || !list.split(',').all(|key| PROGRAMS.contains(&key)) => {
            Err(Invalid::Query)
        }
        _ => Ok(value),
    }
}

/// `state=`: one to ten codes. Deduped and sorted, as the readers use them.
fn states(given: &Given<'_>) -> Result<Option<Vec<String>>, Invalid> {
    let Some(value) = given.query.text("state", 0..=30)? else { return Ok(None) };
    let codes: Vec<&str> = value.split(',').collect();
    let known = |code: &&str| {
        code.len() == 2
            && code.bytes().all(|b| b.is_ascii_uppercase())
            && matches!(med::home_state(Some(code)), Ok(Some(_)))
    };
    if codes.len() > 10 || !codes.iter().all(known) {
        return Err(Invalid::Query);
    }
    let mut codes: Vec<String> = codes.into_iter().map(str::to_owned).collect();
    codes.sort();
    codes.dedup();
    Ok(Some(codes))
}

/// `schools=`: up to three hundred slugs. Deduped and sorted.
fn slug_list(given: &Given<'_>) -> Result<Option<Vec<String>>, Invalid> {
    let Some(value) = given.query.text("schools", 0..=81 * 300)? else { return Ok(None) };
    let slugs: Vec<&str> = value.split(',').collect();
    if slugs.len() > 300 || !slugs.iter().all(|slug| med::is_slug(slug)) {
        return Err(Invalid::Query);
    }
    let mut slugs: Vec<String> = slugs.into_iter().map(str::to_owned).collect();
    slugs.sort();
    slugs.dedup();
    Ok(Some(slugs))
}

/// The (program, degree) pairs a set names, or nothing where every program is on.
fn pairs_of(set: &[&str]) -> Option<Vec<String>> {
    if PROGRAMS.iter().all(|key| set.contains(key)) {
        return None;
    }
    let pair = |key: &&str| PROGRAMS.iter().position(|known| known == key).map(|at| PAIRS[at]);
    Some(set.iter().filter_map(pair).map(|(degree, program)| format!("{program}:{degree}")).collect())
}

/// `parsePrograms` of a list the schema has passed.
fn parsed(list: &str) -> Vec<&'static str> {
    PROGRAMS.iter().copied().filter(|key| list.split(',').any(|word| word == *key)).collect()
}

// The index of schools.

struct SchoolsQuery {
    set: Vec<&'static str>,
    states: Option<Vec<String>>,
    prefer: Option<&'static str>,
    searched: bool,
}

impl Input for SchoolsQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let q = given.query.text("q", 0..=80)?;
        let degree = given.query.one_of("degree", &["MD", "DO"])?;
        let program = given.query.one_of("program", &["ALL", "REG", "PHD"])?;
        let set = match program_list(&given)? {
            Some(list) => parsed(list),
            None => PROGRAMS
                .iter()
                .zip(PAIRS)
                .filter(|(_, (d, p))| {
                    degree.is_none_or(|degree| degree == *d)
                        && !matches!(program, Some(program) if program != "ALL" && program != *p)
                })
                .map(|(key, _)| *key)
                .collect(),
        };
        Ok(SchoolsQuery {
            set,
            states: states(&given)?,
            prefer: source_of(given.query.one_of("source", &["cycletrack", "admit"])?),
            searched: q.is_some_and(|q| !js::trim(q).is_empty()),
        })
    }
}

#[derive(Serialize)]
struct Reported {
    source: String,
    count: i64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Latest {
    event_type: String,
    occurred_at: At,
    day_only: bool,
}

#[derive(Serialize, Clone, Copy)]
struct Accounted {
    counted: i64,
    of: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexSchool {
    slug: String,
    name: String,
    short_name: String,
    degree: String,
    city: String,
    state: String,
    reported: Option<Reported>,
    latest: Option<Latest>,
    accounted: Option<Accounted>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    cycle_year: i64,
    program: &'static str,
    states: Vec<String>,
    schools: Vec<IndexSchool>,
}

async fn schools(ctx: Ctx, query: SchoolsQuery) -> Result<Reply, Fail> {
    if query.searched {
        return Err(Fail::Node);
    }
    let now = At::now();
    let set = &query.set;
    let pairs: Vec<(&str, &str)> =
        PROGRAMS.iter().zip(PAIRS).filter(|(key, _)| set.contains(key)).map(|(_, pair)| pair).collect();
    let all_sql = r#"select id, slug, name, "shortName", degree::text, city, state from med_school
        where active order by name"#;
    let (all, cycle) = tokio::try_join!(ctx.db.all("medSchool.index", all_sql, &[]), site_cycle(&ctx, now, None))?;
    let cycle_int = cycle_arg(cycle)?;
    let programs: Vec<String> = pairs.iter().map(|(_, p)| (*p).to_owned()).collect();
    let sums_sql = format!(
        r#"select c."schoolId", c.source::text, c.program::text, sum(c.count), sum(c."publishedCount")
        from med_cycle_count c
        where c."cycleYear" = $1 and c."eventType" = 'INTERVIEW' and c.program::text = any($2) and {}
        group by c."schoolId", c.source, c.program"#,
        floor("$3")
    );
    let today = day(now);
    let sums = ctx.db.all("medCycleCount.indexSums", &sums_sql, &[&cycle_int, &programs, &today]).await?;

    let mut degrees: HashMap<String, String> = HashMap::new();
    for row in &all {
        degrees.insert(row.try_get(0)?, row.try_get(4)?);
    }
    let mut by_school: HashMap<String, Vec<(String, i64)>> = HashMap::new();
    for row in &sums {
        let school: String = row.try_get(0)?;
        let source: String = row.try_get(1)?;
        let program: String = row.try_get(2)?;
        // An MD school never adds DO's.
        let Some(degree) = degrees.get(&school) else { continue };
        if !pairs.iter().any(|(d, p)| d == degree && *p == program) {
            continue;
        }
        let count: Option<i64> = row.try_get(if source == "RMH" { 4 } else { 3 })?;
        let list = by_school.entry(school).or_default();
        match list.iter_mut().find(|(known, _)| *known == source) {
            Some((_, sum)) => *sum += count.unwrap_or(0),
            None => list.push((source, count.unwrap_or(0))),
        }
    }

    let latest_sql = r#"select distinct on (e."schoolId") e."schoolId", e."eventType"::text, e."occurredAt"
        from med_cycle_event e join med_school s on s.id = e."schoolId"
        where e."cycleYear" = $1 and e.source in ('ADMIT', 'SDN') and s.active
            and ($2 or (e.program::text || ':' || s.degree::text) = any($3))
        order by e."schoolId", e."occurredAt" desc, e.id desc"#;
    let every = pairs_of(set).is_none();
    let wanted = pairs_of(set).unwrap_or_default();
    let totals_sql = r#"select "schoolId", interviews from med_admit_cycle_total
        where "cycleYear" = $1 and interviews > 0"#;
    let held_sql = r#"select "schoolId", count(*) from med_cycle_event
        where "cycleYear" = $1 and source = 'ADMIT' and "eventType" = 'INTERVIEW' group by "schoolId""#;
    let of_latest: Args<'_> = &[&cycle_int, &every, &wanted];
    let of_totals: Args<'_> = &[&cycle_int];
    let (latest_rows, totals, held) = tokio::try_join!(
        ctx.db.all("medCycleEvent.latestOfSchools", latest_sql, of_latest),
        ctx.db.all("medAdmitCycleTotal.ofCycle", totals_sql, of_totals),
        ctx.db.all("medCycleEvent.heldOfSchools", held_sql, of_totals),
    )?;
    let mut latest: HashMap<String, Latest> = HashMap::new();
    for row in &latest_rows {
        let at: At = row.try_get(2)?;
        let event =
            Latest { event_type: row.try_get(1)?, occurred_at: to_minute(at), day_only: at.0.rem_euclid(js::DAY) == 0 };
        latest.insert(row.try_get(0)?, event);
    }
    let mut counted: HashMap<String, i64> = HashMap::new();
    for row in &held {
        counted.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let mut accounted: HashMap<String, Accounted> = HashMap::new();
    for row in &totals {
        let school: String = row.try_get(0)?;
        let of: Option<i32> = row.try_get(1)?;
        let n = counted.get(&school).copied().unwrap_or(0);
        accounted.insert(school, Accounted { counted: n, of: i64::from(of.unwrap_or(0)).max(n) });
    }

    let mut every_state = Vec::new();
    let mut listed = Vec::new();
    for row in &all {
        let id: String = row.try_get(0)?;
        let degree: String = row.try_get(4)?;
        let state: String = row.try_get(6)?;
        every_state.push(state.clone());
        let in_states = query.states.as_ref().is_none_or(|states| states.contains(&state.to_uppercase()));
        if !in_states || !pairs.iter().any(|(d, _)| *d == degree) {
            continue;
        }
        let sums = by_school.get(&id).map(Vec::as_slice).unwrap_or_default();
        let present: Vec<&str> = sums.iter().map(|(source, _)| source.as_str()).collect();
        let reported = pick(&present, query.prefer).map(|source| Reported {
            source: source.to_owned(),
            count: sums.iter().find(|(known, _)| known == source).map_or(0, |(_, count)| *count),
        });
        listed.push(IndexSchool {
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            short_name: row.try_get(3)?,
            degree,
            city: row.try_get(5)?,
            state,
            reported,
            latest: latest.get(&id).cloned(),
            accounted: accounted.get(&id).copied(),
        });
    }
    every_state.sort_by(|a, b| js::compare_ids(a, b));
    every_state.dedup();
    // `legacyOf`.
    let program = match () {
        () if set.len() == 4 || set.is_empty() => "ALL",
        () if pairs.iter().all(|(_, p)| *p == "REG") => "REG",
        () if pairs.iter().all(|(_, p)| *p == "PHD") => "PHD",
        () => "ALL",
    };
    Reply::json(&Index { cycle_year: cycle, program, states: every_state, schools: listed })
}

// Today.

struct TodayQuery {
    program: &'static str,
    degree: Option<&'static str>,
}

impl Input for TodayQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(TodayQuery {
            program: given.query.one_of("program", &["ALL", "REG", "PHD"])?.unwrap_or("ALL"),
            degree: given.query.one_of("degree", &["MD", "DO"])?,
        })
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct TodaySchool {
    slug: String,
    short_name: String,
    name: String,
    city: String,
    state: String,
    count: i64,
    source: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    date: Option<String>,
    is_today: bool,
    program: &'static str,
    schools: Vec<TodaySchool>,
}

/// A school by its id, and each source's count.
type Counted = (String, TodaySchool, Vec<(String, i64)>);

async fn today(ctx: Ctx, query: TodayQuery) -> Result<Reply, Fail> {
    let now = At::now();
    let cycle = cycle_arg(site_cycle(&ctx, now, None).await?)?;
    let today = day(now);
    let programs = programs_of(Some(query.program));
    let degree = query.degree.map(str::to_owned);
    // Positive on the figure the public sees: the published count for RMH.
    let seen = format!(
        r#"from med_cycle_count c join med_school s on s.id = c."schoolId"
        where c."cycleYear" = $1 and c."eventType" = 'INTERVIEW' and c.program::text = any($2) and s.active
            and ($3::text is null or s.degree::text = $3) and {}
            and ((c.source <> 'RMH' and c.count > 0) or (c.source = 'RMH' and c."publishedCount" > 0))"#,
        floor("$4")
    );
    let sql = format!(
        "select to_char(c.date, 'YYYY-MM-DD') {seen} and c.date <= $4::text::date order by c.date desc limit 1"
    );
    let latest = ctx.db.one("medCycleCount.latestDay", &sql, &[&cycle, &programs, &degree, &today]).await?;
    let Some(date) = latest.map(|row| row.try_get::<_, String>(0)).transpose()? else {
        return Reply::json(&Today { date: None, is_today: false, program: query.program, schools: Vec::new() });
    };
    let sql = format!(
        r#"select c."schoolId", c.source::text, c.count, c."publishedCount",
            s.slug, s."shortName", s.name, s.city, s.state
        {seen} and c.date = $5::text::date order by s.name collate "en-x-icu", s.id"#
    );
    let rows = ctx.db.all("medCycleCount.ofDay", &sql, &[&cycle, &programs, &degree, &today, &date]).await?;
    let mut of_school: Vec<Counted> = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let source: String = row.try_get(1)?;
        let count: Option<i32> = row.try_get(if source == "RMH" { 3 } else { 2 })?;
        let count = i64::from(count.unwrap_or(0));
        if of_school.last().is_none_or(|(known, ..)| *known != id) {
            let school = TodaySchool {
                slug: row.try_get(4)?,
                short_name: row.try_get(5)?,
                name: row.try_get(6)?,
                city: row.try_get(7)?,
                state: row.try_get(8)?,
                count: 0,
                source: String::new(),
            };
            of_school.push((id, school, Vec::new()));
        }
        if let Some((.., counts)) = of_school.last_mut() {
            match counts.iter_mut().find(|(known, _)| *known == source) {
                Some((_, sum)) => *sum += count,
                None => counts.push((source, count)),
            }
        }
    }
    let mut schools: Vec<TodaySchool> = of_school
        .into_iter()
        .filter_map(|(_, mut school, counts)| {
            let present: Vec<&str> = counts.iter().map(|(source, _)| source.as_str()).collect();
            let source = pick(&present, None)?.to_owned();
            school.count = counts.iter().find(|(known, _)| *known == source).map_or(0, |(_, count)| *count);
            school.source = source;
            Some(school)
        })
        .collect();
    schools.sort_by_key(|a| std::cmp::Reverse(a.count));
    let is_today = date == today;
    Reply::json(&Today { date: Some(date), is_today, program: query.program, schools })
}

// The live feed.

/// Filters the live feed and its summary share.
struct Narrow {
    /// (program, degree) pairs, or none where no program set narrows.
    pairs: Option<Vec<String>>,
    states: Option<Vec<String>>,
    slugs: Option<Vec<String>>,
}

struct LiveQuery {
    narrow: Narrow,
    types: Option<Vec<String>>,
    school: Option<String>,
    degree: Option<&'static str>,
    program: &'static str,
    /// Whether `programs` was sent, which carries its own degrees.
    set: bool,
    cursor: Option<(At, String)>,
    limit: i64,
    searched: bool,
}

/// `atob` of base64url, which wants no padding and minds no loose bits.
const CURSOR: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new()
        .with_encode_padding(false)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

fn decode_cursor(text: &str) -> Option<(At, String)> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return None;
    }
    let raw = String::from_utf8(CURSOR.decode(text).ok()?).ok()?;
    let (ms, id) = raw.split_once('.')?;
    let digits = (1..=15).contains(&ms.len()) && ms.bytes().all(|b| b.is_ascii_digit());
    let named = (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    (digits && named).then(|| Some((At(ms.parse().ok()?), id.to_owned())))?
}

impl Input for LiveQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("type", &EVENTS)?;
        let school = given.query.text("school", 0..=80)?;
        if school.is_some_and(|school| !med::is_slug(school)) {
            return Err(Invalid::Query);
        }
        let degree = given.query.one_of("degree", &["MD", "DO"])?;
        let program = given.query.one_of("program", &["ALL", "REG", "PHD", "NONE"])?.unwrap_or("ALL");
        let list = program_list(&given)?;
        let q = given.query.trimmed("q", 1..=80)?;
        let states = states(&given)?;
        let slugs = slug_list(&given)?;
        let types = given.query.text("types", 0..=80)?;
        let types = types
            .map(|list| {
                let words: Vec<String> = list.split(',').map(str::to_ascii_uppercase).collect();
                let letters = list.split(',').all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphabetic()));
                let known = words.iter().all(|w| EVENTS.contains(&w.as_str()));
                if words.len() > 7 || !letters || !known { Err(Invalid::Query) } else { Ok(words) }
            })
            .transpose()?;
        let cursor = given.query.text("cursor", 0..=200)?;
        let cursor = cursor.map(|c| decode_cursor(c).ok_or(Invalid::Query)).transpose()?;
        let limit = given.query.integer("limit", 1..=100)?.unwrap_or(50);
        Ok(LiveQuery {
            narrow: Narrow { pairs: list.and_then(|list| pairs_of(&parsed(list))), states, slugs },
            types: types.or_else(|| kind.map(|kind| vec![kind.to_owned()])),
            school: school.map(str::to_owned),
            degree,
            program,
            set: list.is_some(),
            cursor,
            limit,
            searched: q.is_some(),
        })
    }
}

impl Narrow {
    /// Over `med_cycle_event e` and `med_school s`.
    fn onto(&self, sql: &mut Sql) {
        if let Some(pairs) = &self.pairs {
            let pairs = sql.arg(pairs.clone());
            sql.push(&format!(" and (e.program::text || ':' || s.degree::text) = any({pairs})"));
        }
        if let Some(states) = &self.states {
            let states = sql.arg(states.clone());
            sql.push(&format!(" and s.state = any({states})"));
        }
        if let Some(slugs) = &self.slugs {
            let slugs = sql.arg(slugs.clone());
            sql.push(&format!(" and s.slug = any({slugs})"));
        }
    }
}

/// `schoolWaves`: each school's wave days in these cycles, with that day's count, by slug.
async fn school_waves(
    ctx: &Ctx,
    slugs: &[String],
    cycles: &[i32],
    now: At,
) -> Result<HashMap<String, HashMap<String, i64>>, Fail> {
    let mut out = HashMap::new();
    if slugs.is_empty() || cycles.is_empty() {
        return Ok(out);
    }
    let today = day(now);
    let sql = format!(
        r#"select s.slug, c."cycleYear", {CELLS} from med_cycle_count c join med_school s on s.id = c."schoolId"
        where c."eventType" = 'INTERVIEW' and c."cycleYear" = any($1) and s.slug = any($2) and s.active and {}"#,
        floor("$3")
    );
    let rows = ctx.db.all("medCycleCount.ofWaves", &sql, &[&cycles, &slugs, &today]).await?;
    let mut cells: HashMap<(String, i32), Vec<Cell>> = HashMap::new();
    for row in &rows {
        if let Some(c) = cell(row, 2, &today)? {
            cells.entry((row.try_get(0)?, row.try_get(1)?)).or_default().push(c);
        }
    }
    for slug in slugs {
        let mut found: HashMap<String, i64> = HashMap::new();
        for cycle in cycles {
            let Some(of_cycle) = cells.get(&(slug.clone(), *cycle)) else { continue };
            let summed = summed(of_cycle.iter());
            let series = series(&summed.iter().collect::<Vec<_>>(), None);
            let Some(primary) = series.sources.iter().find(|s| Some(&s.source) == series.primary.as_ref()) else {
                continue;
            };
            let Some(base) = primary.days.first().map(|d| d.date.clone()) else { continue };
            for wave in waves(&primary.days, &base)? {
                found.insert(wave.date, wave.count);
            }
        }
        out.insert(slug.clone(), found);
    }
    Ok(out)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct LiveSchool {
    slug: String,
    short_name: String,
    name: String,
    degree: String,
    city: String,
    state: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    event_type: String,
    program: Option<String>,
    school: LiveSchool,
    occurred_at: At,
    source: String,
    wave: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Feed {
    events: Vec<Event>,
    next_cursor: Option<String>,
    as_of: At,
}

async fn live(ctx: Ctx, query: LiveQuery) -> Result<Reply, Fail> {
    if query.searched {
        return Err(Fail::Node);
    }
    let now = At::now();
    let mut sql = Sql::new(
        r#"select e.id, e."eventType"::text, e.program::text, e."occurredAt", e.source::text,
            s.slug, s."shortName", s.name, s.degree::text, s.city, s.state
        from med_cycle_event e join med_school s on s.id = e."schoolId"
        where e.source in ('ADMIT', 'SDN') and s.active"#,
    );
    if let Some(types) = &query.types {
        let types = sql.arg(types.clone());
        sql.push(&format!(r#" and e."eventType"::text = any({types})"#));
    }
    if !query.set && query.program == "NONE" {
        sql.push(" and e.program is null");
    } else if !query.set && query.program != "ALL" {
        let program = sql.arg(query.program.to_owned());
        sql.push(&format!(" and e.program::text = {program}"));
    }
    if let Some(school) = &query.school {
        let school = sql.arg(school.clone());
        sql.push(&format!(" and s.slug = {school}"));
    } else if let Some(degree) = query.degree.filter(|_| !query.set) {
        let degree = sql.arg(degree.to_owned());
        sql.push(&format!(" and s.degree::text = {degree}"));
    }
    query.narrow.onto(&mut sql);
    if let Some((at, id)) = &query.cursor {
        let at = sql.arg(*at);
        let id = sql.arg(id.clone());
        sql.push(&format!(r#" and (e."occurredAt" < {at} or (e."occurredAt" = {at} and e.id < {id}))"#));
    }
    let take = sql.arg(query.limit + 1);
    sql.push(&format!(r#" order by e."occurredAt" desc, e.id desc limit {take}"#));
    let rows = sql.all(&ctx.db, "medCycleEvent.live").await?;
    let shown = &rows[..rows.len().min(query.limit as usize)];

    let (mut cycles, mut slugs) = (Vec::new(), Vec::new());
    for row in shown {
        if row.try_get::<_, &str>(1)? == "INTERVIEW" {
            let cycle = cycle_arg(cycle_of(row.try_get(3)?, "INTERVIEW"))?;
            let slug: String = row.try_get(5)?;
            if !cycles.contains(&cycle) {
                cycles.push(cycle);
            }
            if !slugs.contains(&slug) {
                slugs.push(slug);
            }
        }
    }
    let waves = school_waves(&ctx, &slugs, &cycles, now).await?;
    let mut events = Vec::new();
    let mut last = None;
    for row in shown {
        let id: String = row.try_get(0)?;
        let event_type: String = row.try_get(1)?;
        let at: At = row.try_get(3)?;
        let slug: String = row.try_get(5)?;
        let wave = event_type == "INTERVIEW" && waves.get(&slug).is_some_and(|days| days.contains_key(&day(at)));
        last = Some((at, id.clone()));
        events.push(Event {
            id,
            event_type,
            program: row.try_get(2)?,
            occurred_at: to_minute(at),
            source: row.try_get(4)?,
            wave,
            school: LiveSchool {
                slug,
                short_name: row.try_get(6)?,
                name: row.try_get(7)?,
                degree: row.try_get(8)?,
                city: row.try_get(9)?,
                state: row.try_get(10)?,
            },
        });
    }
    let next_cursor = last.filter(|_| rows.len() > shown.len()).map(|(at, id)| CURSOR.encode(format!("{}.{id}", at.0)));
    Reply::json(&Feed { events, next_cursor, as_of: now })
}

// The "Today" column of the live page.

struct SummaryQuery(Narrow);

impl Input for SummaryQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let pairs = program_list(&given)?.and_then(|list| pairs_of(&parsed(list)));
        Ok(SummaryQuery(Narrow { pairs, states: states(&given)?, slugs: slug_list(&given)? }))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TypeCount {
    event_type: String,
    count: i64,
}

#[derive(Serialize, Clone)]
struct SchoolCount {
    school: LiveSchool,
    count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    as_of: At,
    since: At,
    counts: Vec<TypeCount>,
    waves: Vec<SchoolCount>,
    active: Vec<SchoolCount>,
}

async fn summary(ctx: Ctx, SummaryQuery(narrow): SummaryQuery) -> Result<Reply, Fail> {
    let now = At::now();
    let since = now.plus(-js::DAY);
    let cycle = cycle_arg(site_cycle(&ctx, now, None).await?)?;
    let mut sql = Sql::new(
        r#"select e."schoolId", e."eventType"::text, count(*), s.slug, s."shortName", s.name, s.degree::text, s.city,
            s.state
        from med_cycle_event e join med_school s on s.id = e."schoolId"
        where e.source in ('ADMIT', 'SDN') and s.active"#,
    );
    let from = sql.arg(since);
    let to = sql.arg(now);
    sql.push(&format!(r#" and e."occurredAt" >= {from} and e."occurredAt" <= {to}"#));
    narrow.onto(&mut sql);
    // By name as `localeCompare` sorts it, so that a stable sort by count leaves ties so.
    sql.push(r#" group by e."schoolId", e."eventType", s.id order by s.name collate "en-x-icu", s.id"#);
    let rows = sql.all(&ctx.db, "medCycleEvent.lastDay").await?;

    let mut counts: Vec<TypeCount> = Vec::new();
    let mut by_school: Vec<(String, SchoolCount, bool)> = Vec::new();
    for row in &rows {
        let id: String = row.try_get(0)?;
        let event_type: String = row.try_get(1)?;
        let n: i64 = row.try_get(2)?;
        if by_school.last().is_none_or(|(known, ..)| *known != id) {
            let school = LiveSchool {
                slug: row.try_get(3)?,
                short_name: row.try_get(4)?,
                name: row.try_get(5)?,
                degree: row.try_get(6)?,
                city: row.try_get(7)?,
                state: row.try_get(8)?,
            };
            by_school.push((id, SchoolCount { school, count: 0 }, false));
        }
        if let Some((_, school, invited)) = by_school.last_mut() {
            school.count += n;
            *invited |= event_type == "INTERVIEW";
        }
        match counts.iter_mut().find(|c| c.event_type == event_type) {
            Some(c) => c.count += n,
            None => counts.push(TypeCount { event_type, count: n }),
        }
    }
    counts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.event_type.cmp(&b.event_type)));
    let mut active: Vec<SchoolCount> = by_school.iter().map(|(_, school, _)| school.clone()).collect();
    active.sort_by_key(|a| std::cmp::Reverse(a.count));
    active.truncate(5);

    let invited: Vec<&LiveSchool> =
        by_school.iter().filter(|(.., invited)| *invited).map(|(_, school, _)| &school.school).collect();
    let slugs: Vec<String> = invited.iter().map(|school| school.slug.clone()).collect();
    let days = school_waves(&ctx, &slugs, &[cycle], now).await?;
    let today = day(now);
    let mut waves: Vec<SchoolCount> = invited
        .iter()
        .filter_map(|school| {
            let count = *days.get(&school.slug)?.get(&today)?;
            Some(SchoolCount { school: (*school).clone(), count })
        })
        .collect();
    waves.sort_by_key(|a| std::cmp::Reverse(a.count));
    waves.truncate(5);
    Reply::json(&Summary { as_of: now, since, counts, waves, active })
}

// A school's activity.

struct ActivityQuery {
    program: &'static str,
    cycle: Option<i64>,
    prefer: Option<&'static str>,
}

impl Input for ActivityQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(ActivityQuery {
            program: given.query.one_of("program", &["ALL", "REG", "PHD"])?.unwrap_or("ALL"),
            cycle: given.query.integer("cycle", 2000..=2100)?,
            prefer: source_of(given.query.one_of("source", &["cycletrack", "admit"])?),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TypeSeriesDto {
    event_type: &'static str,
    primary: Option<String>,
    sources: Vec<SourceDays>,
}

#[derive(Serialize)]
struct SourceTotal {
    source: String,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OtherTotal {
    event_type: &'static str,
    sources: Vec<SourceTotal>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Activity {
    cycle_year: i64,
    program: &'static str,
    day_zero_on: String,
    day_zero_estimated: bool,
    types: Vec<TypeSeriesDto>,
    other_totals: Vec<OtherTotal>,
    unreported_program: i64,
    unreported_program_source: Option<&'static str>,
    waves: Vec<Wave>,
}

async fn activity(ctx: Ctx, query: ActivityQuery) -> Result<Reply, Fail> {
    let Some(school) = find_school(&ctx).await? else { return not_found() };
    let now = At::now();
    let cycle = site_cycle(&ctx, now, query.cycle).await?;
    let cycle_int = cycle_arg(cycle)?;
    let today = day(now);
    let sql = format!(
        r#"select c.program::text, {CELLS} from med_cycle_count c
        where c."schoolId" = $1 and c."cycleYear" = $2 and c.program in ('REG', 'PHD')"#
    );
    let of_school: Args<'_> = &[&school.id, &cycle_int];
    let (rows, (day_zero_on, day_zero_estimated)) =
        tokio::try_join!(ctx.db.all("medCycleCount.ofSchool", &sql, of_school), day_zero(&ctx, cycle_int),)?;
    // Charted events that reported no program, of the first of these sources that has any. Never added together.
    let mut unreported = (0i64, None);
    for source in ["ADMIT", "SDN"] {
        let sql = r#"select count(*) from med_cycle_event where "schoolId" = $1 and "cycleYear" = $2
            and program is null and source::text = $3 and "eventType"::text = any($4)"#;
        let charted: Vec<String> = CHARTED.iter().map(|t| (*t).to_owned()).collect();
        let row = ctx.db.one("medCycleEvent.unreported", sql, &[&school.id, &cycle_int, &source, &charted]).await?;
        let n: i64 = row.map_or(Ok(0), |row| row.try_get(0))?;
        if n > 0 {
            unreported = (n, Some(source));
            break;
        }
    }
    let mut all = Vec::new();
    for row in &rows {
        if let Some(c) = cell(row, 1, &today)? {
            all.push((row.try_get::<_, String>(0)?, c));
        }
    }
    let shown = programs_of(Some(query.program));
    let cells = summed(all.iter().filter(|(program, _)| shown.contains(program)).map(|(_, c)| c));
    let other_totals = ["WITHDRAWN", "HOLD"]
        .into_iter()
        .filter_map(|event_type| {
            let mut sources: Vec<SourceTotal> = Vec::new();
            for c in cells.iter().filter(|c| c.event == event_type) {
                match sources.iter_mut().find(|s| s.source == c.source) {
                    Some(s) => s.total += c.count,
                    None => sources.push(SourceTotal { source: c.source.clone(), total: c.count }),
                }
            }
            (!sources.is_empty()).then_some(OtherTotal { event_type, sources })
        })
        .collect();
    let of_type = |cells: &[Cell], event: &'static str| {
        let of: Vec<&Cell> = cells.iter().filter(|c| c.event == event).collect();
        let series = series(&of, query.prefer);
        TypeSeriesDto { event_type: event, primary: series.primary, sources: series.sources }
    };
    let types: Vec<TypeSeriesDto> = CHARTED.iter().map(|event| of_type(&cells, event)).collect();
    // The waves follow REG and PHD together whatever the page shows.
    let interviews = of_type(&summed(all.iter().map(|(_, c)| c)), "INTERVIEW");
    let primary = interviews.sources.iter().find(|s| Some(&s.source) == interviews.primary.as_ref());
    let waves = primary.map_or(Ok(Vec::new()), |p| waves(&p.days, &day_zero_on))?;
    Reply::json(&Activity {
        cycle_year: cycle,
        program: query.program,
        day_zero_on,
        day_zero_estimated,
        types,
        other_totals,
        unreported_program: unreported.0,
        unreported_program_source: unreported.1,
        waves,
    })
}

// Past cycles.

struct Charted {
    program: Option<&'static str>,
    event: &'static str,
    prefer: Option<&'static str>,
}

fn charted(given: &Given<'_>, prefer: Option<&'static str>) -> Result<Charted, Invalid> {
    Ok(Charted {
        program: given.query.one_of("program", &["ALL", "REG", "PHD"])?,
        event: given.query.one_of("type", &CHARTED)?.unwrap_or("INTERVIEW"),
        prefer,
    })
}

struct History(Charted);

impl Input for History {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(History(charted(&given, None)?))
    }
}

struct Forecast(Charted);

impl Input for Forecast {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let prefer = source_of(given.query.one_of("source", &["cycletrack", "admit"])?);
        Ok(Forecast(charted(&given, prefer)?))
    }
}

#[derive(Serialize, Clone)]
struct Point {
    day: i64,
    cumulative: i64,
}

/// `toCumulativeByDay` of days already in order.
fn cumulative<'a>(days: impl Iterator<Item = &'a Day>, day_zero: &str) -> Result<Vec<Point>, Fail> {
    let zero = index(day_zero)?;
    let mut sum = 0;
    days.map(|d| {
        sum += d.count;
        Ok(Point { day: index(&d.date)? - zero, cumulative: sum })
    })
    .collect()
}

#[derive(Serialize)]
struct SourcePoints {
    source: String,
    points: Vec<Point>,
    total: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PastCycle {
    cycle_year: i32,
    day_zero_on: String,
    day_zero_estimated: bool,
    sources: Vec<SourcePoints>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Past {
    program: &'static str,
    event_type: &'static str,
    cycles: Vec<PastCycle>,
}

async fn history(ctx: Ctx, History(query): History) -> Result<Reply, Fail> {
    let Some(school) = find_school(&ctx).await? else { return not_found() };
    let now = At::now();
    let today = day(now);
    let programs = programs_of(query.program);
    let base = format!(
        r#"from med_cycle_count c
        where c."schoolId" = $1 and c.program::text = any($2) and c."eventType"::text = $3 and {}"#,
        floor("$4")
    );
    let sql = format!(r#"select distinct c."cycleYear" {base} order by c."cycleYear" desc limit 4"#);
    let rows = ctx.db.all("medCycleCount.years", &sql, &[&school.id, &programs, &query.event, &today]).await?;
    let years = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<i32>, _>>()?;
    let sql = format!(r#"select c."cycleYear", {CELLS} {base} and c."cycleYear" = any($5)"#);
    let rows =
        ctx.db.all("medCycleCount.ofYears", &sql, &[&school.id, &programs, &query.event, &today, &years]).await?;
    let mut cells: HashMap<i32, Vec<Cell>> = HashMap::new();
    for row in &rows {
        if let Some(c) = cell(row, 1, &today)? {
            cells.entry(row.try_get(0)?).or_default().push(c);
        }
    }
    let mut cycles = Vec::new();
    for year in years {
        let summed = summed(cells.get(&year).into_iter().flatten());
        let series = series(&summed.iter().collect::<Vec<_>>(), None);
        if series.sources.is_empty() {
            continue;
        }
        let (day_zero_on, day_zero_estimated) = day_zero(&ctx, year).await?;
        let sources = series
            .sources
            .into_iter()
            .map(|s| {
                let points = cumulative(s.days.iter(), &day_zero_on)?;
                Ok(SourcePoints { source: s.source, points, total: s.total })
            })
            .collect::<Result<Vec<_>, Fail>>()?;
        cycles.push(PastCycle { cycle_year: year, day_zero_on, day_zero_estimated, sources });
    }
    Reply::json(&Past { program: query.program.unwrap_or("ALL"), event_type: query.event, cycles })
}

// The forecast.

#[derive(Serialize)]
struct Band {
    day: f64,
    p10: f64,
    p50: f64,
    p90: f64,
}

/// The stored band as rows. Anything malformed reads as no band.
fn band_of(curve: &Json) -> Vec<Band> {
    let column = |name| curve.get(name).and_then(Json::as_array);
    let (Some(days), Some(p10), Some(p50), Some(p90)) = (column("days"), column("p10"), column("p50"), column("p90"))
    else {
        return Vec::new();
    };
    let number = |list: &[Json], at: usize| list.get(at).and_then(Json::as_f64);
    (0..days.len())
        .filter_map(|at| {
            Some(Band { day: number(days, at)?, p10: number(p10, at)?, p50: number(p50, at)?, p90: number(p90, at)? })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ForecastReply {
    program: &'static str,
    event_type: &'static str,
    cycle_year: i64,
    day_zero_on: String,
    day_zero_estimated: bool,
    end_on: String,
    status: &'static str,
    source: Option<String>,
    as_of: Option<String>,
    observed: Vec<Point>,
    band: Vec<Band>,
    summary: Option<Json>,
    basis: Json,
}

/// JavaScript's "truthy".
fn truthy(value: Option<&Json>) -> Option<&Json> {
    value.filter(|v| match v {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => *n != 0.0 && !n.is_nan(),
        Json::String(s) => !s.is_empty(),
        Json::Array(_) | Json::Object(_) => true,
    })
}

fn object_of(fields: Vec<(&str, Json)>) -> Json {
    Json::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

async fn forecast(ctx: Ctx, Forecast(query): Forecast) -> Result<Reply, Fail> {
    let Some(school) = find_school(&ctx).await? else { return not_found() };
    let program = if query.program == Some("PHD") { "PHD" } else { "REG" };
    let now = At::now();
    let cycle = site_cycle(&ctx, now, None).await?;
    let cycle_int = cycle_arg(cycle)?;
    let today = day(now);
    let rows_sql = r#"select mode::text, source::text, to_char("asOf", 'YYYY-MM-DD'), curve, summary from med_forecast
        where "schoolId" = $1 and program::text = $2 and "cycleYear" = $3 and "eventType"::text = $4"#;
    let counts_sql = format!(
        r#"select {CELLS} from med_cycle_count c
        where c."schoolId" = $1 and c."cycleYear" = $2 and c.program::text = $3 and c."eventType"::text = $4 and {}"#,
        floor("$5")
    );
    let of_forecast: Args<'_> = &[&school.id, &program, &cycle_int, &query.event];
    let of_counts: Args<'_> = &[&school.id, &cycle_int, &program, &query.event, &today];
    let (rows, (cycle_zero, day_zero_estimated), counts) = tokio::try_join!(
        ctx.db.all("medForecast.of", rows_sql, of_forecast),
        day_zero(&ctx, cycle_int),
        ctx.db.all("medCycleCount.ofForecast", &counts_sql, of_counts),
    )?;
    let mut sources = Vec::new();
    for row in &rows {
        sources.push(row.try_get::<_, &str>(1)?);
    }
    let chosen = pick(&sources, query.prefer);
    let row = chosen.and_then(|chosen| sources.iter().position(|s| *s == chosen)).map(|at| &rows[at]);
    let (mode, row_source, as_of, curve, summary): (Option<String>, Option<String>, Option<String>, Json, Json) =
        match row {
            Some(row) => {
                (Some(row.try_get(0)?), Some(row.try_get(1)?), Some(row.try_get(2)?), row.try_get(3)?, row.try_get(4)?)
            }
            None => (None, None, None, Json::Null, Json::Null),
        };
    // The days of a stored band count from the day zero the job used, so that one names the dates.
    let day_zero_on = summary.get("dayZeroOn").and_then(Json::as_str).map_or(cycle_zero, str::to_owned);
    let mut cells = Vec::new();
    for row in &counts {
        cells.extend(cell(row, 0, &today)?);
    }
    let cut = match &as_of {
        Some(as_of) => as_of.clone(),
        None => add_days(&today, -1)?,
    };
    let built = series(&cells.iter().collect::<Vec<_>>(), query.prefer);
    let wanted = row_source.clone().or(built.primary.clone());
    let shown = built.sources.iter().find(|s| Some(&s.source) == wanted.as_ref());
    let observed = cumulative(shown.into_iter().flat_map(|s| s.days.iter()).filter(|d| d.date <= cut), &day_zero_on)?;
    let series_source = row_source.clone().or_else(|| shown.map(|s| s.source.clone()));
    let end_on = add_days(&format!("{cycle:04}-{:02}-01", turns_in(query.event)), -1)?;
    let base = ForecastReply {
        program,
        event_type: query.event,
        cycle_year: cycle,
        day_zero_on: day_zero_on.clone(),
        day_zero_estimated,
        end_on,
        status: "no-data",
        source: series_source,
        as_of: None,
        observed,
        band: Vec::new(),
        summary: None,
        basis: Json::Array(Vec::new()),
    };
    let Some(mode) = mode else {
        let status = if base.observed.is_empty() { "no-data" } else { "pending" };
        return Reply::json(&ForecastReply { status, ..base });
    };
    // The band starts at the count the job saw. A source that has revised past days since would leave a step between
    // the line and the band: the band and the total move by the difference, never below what is observed.
    let mut band = if mode == "NONE" { Vec::new() } else { band_of(&curve) };
    let seen = band.first().map_or(0.0, |from| {
        base.observed.iter().rfind(|o| o.day as f64 <= from.day).map_or(0.0, |o| o.cumulative as f64)
    });
    let shift = band.first().map_or(0.0, |from| seen - from.p50);
    let lift = |v: f64| f64::max(seen, v + shift);
    if shift != 0.0 {
        for b in &mut band {
            *b = Band { day: b.day, p10: lift(b.p10), p50: lift(b.p50), p90: lift(b.p90) };
        }
    }
    let mut told = None;
    if mode != "NONE"
        && let (Some(total), Some(half)) = (truthy(summary.get("total")), truthy(summary.get("halfDay")))
    {
        let date = |name| -> Result<Json, Fail> {
            let days = half.get(name).and_then(Json::as_f64).ok_or_else(|| Fail::broke("no half day"))?;
            Ok(Json::String(add_days(&day_zero_on, days as i64)?))
        };
        let total = if shift == 0.0 {
            total.clone()
        } else {
            let of = |name| lift(total.get(name).and_then(Json::as_f64).unwrap_or(f64::NAN));
            object_of(vec![
                ("p10", Json::Number(of("p10"))),
                ("p50", Json::Number(of("p50"))),
                ("p90", Json::Number(of("p90"))),
            ])
        };
        let half_on = object_of(vec![("p10", date("p10")?), ("p50", date("p50")?), ("p90", date("p90")?)]);
        told = Some(object_of(vec![("total", total), ("halfOn", half_on)]));
    }
    let basis = summary.get("basis").filter(|b| mode != "NONE" && !b.is_null()).cloned();
    let status = match mode.as_str() {
        "FULL" => "ready",
        "EARLY" => "early",
        _ => "no-history",
    };
    let basis = basis.unwrap_or_else(|| Json::Array(Vec::new()));
    Reply::json(&ForecastReply { status, as_of, band, summary: told, basis, ..base })
}

// When results arrive.

struct Arrivals(Charted);

impl Input for Arrivals {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Arrivals(charted(&given, None)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArrivalCycle {
    cycle_year: i32,
    count: i32,
    first_on: String,
    median_on: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArrivalsReply {
    program: &'static str,
    event_type: &'static str,
    zone: &'static str,
    total: i64,
    weekdays: Vec<i64>,
    hours: Vec<i64>,
    cycles: Vec<ArrivalCycle>,
}

const ZONE: &str = "America/New_York";

async fn arrivals(ctx: Ctx, Arrivals(query): Arrivals) -> Result<Reply, Fail> {
    let Some(school) = find_school(&ctx).await? else { return not_found() };
    let program = query.program.unwrap_or("ALL");
    let programs = programs_of(Some(program));
    let all = program == "ALL";
    let timed = r#"from med_cycle_event
        where "schoolId" = $1 and "eventType"::text = $2 and source in ('ADMIT', 'SDN')
            and (program is null and $3 or program::text = any($4)) and "occurredAt"::time <> time '00:00:00'"#;
    let local = r#"(("occurredAt" at time zone 'UTC') at time zone $5)"#;
    let groups_sql = format!(
        "select extract(isodow from {local})::int, extract(hour from {local})::int, count(*)::int {timed} group by 1, 2"
    );
    let cycles_sql = format!(
        r#"select "cycleYear", count(*)::int, to_char(min({local}), 'YYYY-MM-DD'),
            to_char(((percentile_disc(0.5) within group (order by "occurredAt")) at time zone 'UTC') at time zone $5,
                'YYYY-MM-DD')
        {timed} group by "cycleYear" having count(*) >= 3 order by "cycleYear" desc limit 6"#
    );
    let of_arrivals: Args<'_> = &[&school.id, &query.event, &all, &programs, &ZONE];
    let (groups, per_cycle) = tokio::try_join!(
        ctx.db.all("medCycleEvent.arrivalHours", &groups_sql, of_arrivals),
        ctx.db.all("medCycleEvent.arrivalCycles", &cycles_sql, of_arrivals),
    )?;
    let (mut weekdays, mut hours, mut total) = (vec![0i64; 7], vec![0i64; 24], 0i64);
    for row in &groups {
        let (dow, hour, n): (i32, i32, i32) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if !(1..=7).contains(&dow) || !(0..=23).contains(&hour) || n <= 0 {
            continue;
        }
        weekdays[dow as usize - 1] += i64::from(n);
        hours[hour as usize] += i64::from(n);
        total += i64::from(n);
    }
    let mut cycles = Vec::new();
    if total >= 10 {
        for row in &per_cycle {
            cycles.push(ArrivalCycle {
                cycle_year: row.try_get(0)?,
                count: row.try_get(1)?,
                first_on: row.try_get(2)?,
                median_on: row.try_get(3)?,
            });
        }
    } else {
        (weekdays, hours) = (Vec::new(), Vec::new());
    }
    Reply::json(&ArrivalsReply { program, event_type: query.event, zone: ZONE, total, weekdays, hours, cycles })
}
