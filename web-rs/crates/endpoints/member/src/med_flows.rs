//! School-to-school interview flows (`engine/flows.ts`) and "people like you" (`cohort.server.ts`), from the Admit
//! members' rows that no response shows. A person is a hash that stays here. A school pair, the base, a week and an
//! outcome are shown only with three different people or more; the nearest members only as a group of five to thirty.

use std::collections::{BTreeMap, HashMap, HashSet};

use hmac::{Hmac, KeyInit, Mac};
use http::Method;
use serde::Serialize;
use sha2::Sha256;

use super::med;
use super::med_member;
use super::med_public::{self, SLOW};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;

/// `FLOW_K_FLOOR`.
const FLOOR: usize = 3;
const COHORT_K: usize = 30;
const COHORT_MIN: usize = 5;
const CHUNK: usize = 500;
/// The decisions, from the one that wins a tie on a day to the one that loses it.
const OUTCOMES: [&str; 4] = ["ACCEPTANCE", "WAITLIST", "REJECTION", "WITHDRAWN"];
const PERSON_EVENTS: [&str; 5] = ["INTERVIEW", "ACCEPTANCE", "WAITLIST", "REJECTION", "WITHDRAWN"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/medschools/schools/$slug/flows", flows)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(SLOW),
        // The write limit: a probe with another tracker is a write in spirit.
        endpoint(Method::GET, "/api/medschools/me/cohort", cohort).limit(WRITE),
    ]
}

/// One row of `med_admit_person_event`, its moment as the number of its day.
struct Row {
    person: String,
    school: String,
    event: String,
    day: i64,
    program: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Edge {
    slug: String,
    name: String,
    people: usize,
    pct: i64,
    median_gap_days: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    week_start: String,
    people: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Outcome {
    event_type: &'static str,
    people: usize,
    pct: i64,
}

/// What `buildFlows` makes, with the true counts.
#[derive(Default)]
struct Built {
    base: usize,
    /// (school, people, pct, median gap)
    edges: Vec<(String, usize, i64, i64)>,
    weeks: Vec<(i64, usize)>,
    outcomes: Vec<(&'static str, usize, i64)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Flows {
    cycle_year: i64,
    base: Option<usize>,
    edges: Vec<Edge>,
    weeks: Vec<Week>,
    outcomes: Vec<Outcome>,
}

impl Flows {
    fn empty(cycle_year: i64) -> Flows {
        Flows { cycle_year, base: None, edges: Vec::new(), weeks: Vec::new(), outcomes: Vec::new() }
    }
}

/// `shownCount`: exact to 20, then down to a multiple of 5.
fn shown(n: usize) -> usize {
    if n > 20 { n - n % 5 } else { n }
}

/// `Math.round` of `part` in `whole` hundredths.
fn percent(part: usize, whole: usize) -> i64 {
    (part as f64 / whole as f64 * 100.0 + 0.5).floor() as i64
}

fn median(mut values: Vec<i64>) -> i64 {
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        ((values[mid - 1] + values[mid]) as f64 / 2.0 + 0.5).floor() as i64
    }
}

fn build<'a>(rows: impl Iterator<Item = &'a Row>, school: &str) -> Built {
    // The earliest interview day of each person at each school.
    let mut earliest: HashMap<&str, HashMap<&str, i64>> = HashMap::new();
    // The latest decision of each person at this school: (day, rank, type).
    let mut decided: HashMap<&str, (i64, usize, &'static str)> = HashMap::new();
    for r in rows {
        if r.event == "INTERVIEW" {
            let day = earliest.entry(&r.person).or_default().entry(&r.school).or_insert(r.day);
            *day = (*day).min(r.day);
        } else if r.school == school
            && let Some(at) = OUTCOMES.iter().position(|known| *known == r.event)
        {
            let new = (r.day, OUTCOMES.len() - at, OUTCOMES[at]);
            let prior = decided.entry(&r.person).or_insert(new);
            if (new.0, new.1) > (prior.0, prior.1) {
                *prior = new;
            }
        }
    }
    let people: Vec<(&str, &HashMap<&str, i64>)> =
        earliest.iter().filter(|(_, schools)| schools.contains_key(school)).map(|(p, s)| (*p, s)).collect();
    let base = people.len();
    if base < FLOOR {
        return Built::default();
    }
    let mut gaps: HashMap<&str, Vec<i64>> = HashMap::new();
    let mut weeks: BTreeMap<i64, usize> = BTreeMap::new();
    for (_, schools) in &people {
        let here = schools[school];
        // The Monday of that week; day 0 was a Thursday.
        *weeks.entry(here - (here + 3).rem_euclid(7)).or_default() += 1;
        for (other, day) in schools.iter() {
            if *other != school {
                gaps.entry(other).or_default().push(day - here);
            }
        }
    }
    let mut edges: Vec<(String, usize, i64, i64)> = gaps
        .into_iter()
        .filter(|(_, gaps)| gaps.len() >= FLOOR)
        .map(|(other, gaps)| (other.to_owned(), gaps.len(), percent(gaps.len(), base), median(gaps)))
        .collect();
    edges.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut tally: BTreeMap<&'static str, usize> = BTreeMap::new();
    for (person, _) in &people {
        if let Some((.., kind)) = decided.get(person)
            && *kind != "WITHDRAWN"
        {
            *tally.entry(kind).or_default() += 1;
        }
    }
    let mut outcomes: Vec<(&str, usize, i64)> =
        tally.into_iter().filter(|(_, n)| *n >= FLOOR).map(|(kind, n)| (kind, n, percent(n, base))).collect();
    outcomes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    Built { base, edges, weeks: weeks.into_iter().filter(|(_, n)| *n >= FLOOR).collect(), outcomes }
}

/// `toFlowsRes`: the schools by name, the counts as they are shown.
async fn response(ctx: &Ctx, built: Built, cycle_year: i64) -> Result<Flows, Fail> {
    if built.base == 0 {
        return Ok(Flows::empty(cycle_year));
    }
    let ids: Vec<&str> = built.edges.iter().map(|edge| edge.0.as_str()).collect();
    let sql = "select id, slug, name from med_school where id = any($1) and active";
    let rows = ctx.db.all("medSchool.ofFlows", sql, &[&ids]).await?;
    let mut names: HashMap<String, (String, String)> = HashMap::new();
    for row in &rows {
        names.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
    }
    let edges = built
        .edges
        .into_iter()
        .filter_map(|(id, people, pct, gap)| {
            let (slug, name) = names.get(&id)?.clone();
            Some(Edge { slug, name, people: shown(people), pct, median_gap_days: Some(gap) })
        })
        .collect();
    Ok(Flows {
        cycle_year,
        base: Some(shown(built.base)),
        edges,
        weeks: built
            .weeks
            .into_iter()
            .map(|(monday, n)| Week { week_start: med_public::day(At(monday * js::DAY)), people: shown(n) })
            .collect(),
        outcomes: built
            .outcomes
            .into_iter()
            .map(|(event_type, n, pct)| Outcome { event_type, people: shown(n), pct })
            .collect(),
    })
}

/// The interview rows of one school and cycle.
async fn interviews(ctx: &Ctx, school: &str, cycle: i32) -> Result<Vec<Row>, Fail> {
    let sql = r#"select "personHash", "schoolId", "eventType"::text, "occurredAt", program::text
        from med_admit_person_event where "schoolId" = $1 and "cycleYear" = $2 and "eventType" = 'INTERVIEW'"#;
    let rows = ctx.db.all("medAdmitPersonEvent.interviews", sql, &[&school, &cycle]).await?;
    rows.iter().map(row_of).collect()
}

fn row_of(row: &tokio_postgres::Row) -> Result<Row, Fail> {
    let at: At = row.try_get(3)?;
    Ok(Row {
        person: row.try_get(0)?,
        school: row.try_get(1)?,
        event: row.try_get(2)?,
        day: at.0.div_euclid(js::DAY),
        program: row.try_get(4)?,
    })
}

/// Each person once, in the order of their first row.
fn people_of(rows: &[Row]) -> Vec<String> {
    let mut seen = HashSet::new();
    rows.iter().filter(|r| seen.insert(r.person.as_str())).map(|r| r.person.clone()).collect()
}

/// What these people did in the cycle, at every school.
async fn events_of(ctx: &Ctx, people: &[String], cycle: i32) -> Result<Vec<Row>, Fail> {
    let kinds: Vec<String> = PERSON_EVENTS.iter().map(|kind| (*kind).to_owned()).collect();
    let sql = r#"select "personHash", "schoolId", "eventType"::text, "occurredAt", program::text
        from med_admit_person_event
        where "personHash" = any($1) and "cycleYear" = $2 and "eventType"::text = any($3)"#;
    let mut out = Vec::new();
    for chunk in people.chunks(CHUNK) {
        for row in ctx.db.all("medAdmitPersonEvent.ofPeople", sql, &[&chunk, &cycle, &kinds]).await? {
            out.push(row_of(&row)?);
        }
    }
    Ok(out)
}

/// `getSchoolFlows`, of a school that is there.
async fn school_flows(ctx: &Ctx, school: &str, cycle_year: i64) -> Result<Flows, Fail> {
    let cycle = med_public::cycle_arg(cycle_year)?;
    let people = people_of(&interviews(ctx, school, cycle).await?);
    if people.len() < FLOOR {
        return Ok(Flows::empty(cycle_year));
    }
    let rows = events_of(ctx, &people, cycle).await?;
    response(ctx, build(rows.iter(), school), cycle_year).await
}

struct FlowsQuery(Option<i64>);

impl Input for FlowsQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(FlowsQuery(given.query.integer("cycle", 2000..=2100)?))
    }
}

async fn flows(ctx: Ctx, FlowsQuery(asked): FlowsQuery) -> Result<Reply, Fail> {
    let Some(found) = med_public::find_school(&ctx).await? else { return med_public::not_found() };
    let cycle = med_public::site_cycle(&ctx, At::now(), asked).await?;
    Reply::json(&school_flows(&ctx, &found.id, cycle).await?)
}

// The nearest members.

struct CohortQuery {
    school: String,
    cycle: Option<i64>,
}

impl Input for CohortQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["school", "cycle"])?;
        let school = given.query.text("school", 0..=80)?.filter(|school| med::is_slug(school));
        let school = school.ok_or(Invalid::Query)?.to_owned();
        Ok(CohortQuery { school, cycle: given.query.integer("cycle", 2000..=2100)? })
    }
}

/// What the reader is compared by: their own tracker and stats.
struct Viewer {
    program: Option<String>,
    schools: HashSet<String>,
    interview_days: HashMap<String, i64>,
    gpa: Option<f64>,
    mcat: Option<i32>,
}

struct Candidate {
    program: Option<String>,
    interview_days: HashMap<String, i64>,
    gpa: Option<f64>,
    mcat: Option<i32>,
}

/// The reader's GPA and the total of their latest MCAT that has one (`statsForBuilder`).
async fn own_figures(ctx: &Ctx) -> Result<(Option<f64>, Option<i32>), Fail> {
    let member = &ctx.me()?.id;
    let sql = r#"select p."gpaCumulative", (select a.total from med_mcat_attempt a
            where a."profileId" = p."userId" and a.total is not null
            order by a.year * 10000 + a.month * 100 + coalesce(a.day, 0) desc, a.position desc limit 1)
        from med_applicant_profile p where p."userId" = $1"#;
    Ok(match ctx.db.one("medApplicantProfile.figures", sql, &[member]).await? {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    })
}

/// `viewerOf`: nothing without an application in that cycle; and what the comparison rests on.
async fn viewer(ctx: &Ctx, cycle_year: i64) -> Result<Option<(Viewer, Vec<&'static str>)>, Fail> {
    let (_, cycle) = med_member::read_tracker(ctx, Some(cycle_year)).await?;
    let apps = cycle.map(|cycle| cycle.applications).unwrap_or_default();
    if apps.is_empty() {
        return Ok(None);
    }
    let slugs: Vec<&str> = apps.iter().map(|app| app.school.slug.as_str()).collect();
    let sql = "select id, slug from med_school where slug = any($1) and active";
    let mut ids: HashMap<String, String> = HashMap::new();
    for row in ctx.db.all("medSchool.ofViewer", sql, &[&slugs]).await? {
        ids.insert(row.try_get(1)?, row.try_get(0)?);
    }
    let zero = At::parse(&format!("{}-06-01", cycle_year - 1)).ok_or_else(|| Fail::broke("no day zero"))?;
    let zero = zero.0.div_euclid(js::DAY);
    let mut interview_days = HashMap::new();
    for app in &apps {
        let interview = app.milestones.iter().find(|m| m.r#type == "INTERVIEW");
        if let (Some(id), Some(interview)) = (ids.get(&app.school.slug), interview) {
            let date = At::parse(&interview.date).ok_or_else(|| Fail::broke("no date"))?;
            interview_days.insert(id.clone(), date.0.div_euclid(js::DAY) - zero);
        }
    }
    let programs: HashSet<&str> = apps.iter().map(|app| app.program.as_str()).collect();
    let program = programs.iter().next().filter(|_| programs.len() == 1).map(|p| (*p).to_owned());
    let (gpa, mcat) = own_figures(ctx).await?;
    let mut basis = vec!["schools"];
    if program.is_some() {
        basis.push("program");
    }
    if !interview_days.is_empty() {
        basis.push("timing");
    }
    if gpa.is_some() || mcat.is_some() {
        basis.push("stats");
    }
    let schools = ids.into_values().collect();
    Ok(Some((Viewer { program, schools, interview_days, gpa, mcat }, basis)))
}

fn closeness(difference: f64, cap: f64) -> f64 {
    (1.0 - difference.abs() / cap).max(0.0)
}

/// `score` of `similarity.ts`, from 0 to 1, its sums in the same order.
fn score(v: &Viewer, c: &Candidate) -> f64 {
    let mine: HashSet<&str> = v.schools.iter().chain(v.interview_days.keys()).map(String::as_str).collect();
    let shared = c.interview_days.keys().filter(|school| mine.contains(school.as_str())).count();
    let union = mine.len() + c.interview_days.len() - shared;
    let schools = if union == 0 { 0.0 } else { shared as f64 / union as f64 };
    let program = match (&v.program, &c.program) {
        (None, None) => 1.0,
        (None, _) | (_, None) => 0.5,
        (Some(a), Some(b)) => f64::from(u8::from(a == b)),
    };
    let gaps: Vec<i64> = v
        .interview_days
        .iter()
        .filter_map(|(school, day)| c.interview_days.get(school).map(|other| (day - other).abs()))
        .collect();
    let timing =
        if gaps.is_empty() { 0.0 } else { closeness(gaps.iter().sum::<i64>() as f64 / gaps.len() as f64, 30.0) };
    let mut stats = Vec::new();
    if let (Some(a), Some(b)) = (v.gpa, c.gpa) {
        stats.push(closeness(a - b, 0.5));
    }
    if let (Some(a), Some(b)) = (v.mcat, c.mcat) {
        stats.push(closeness(f64::from(a - b), 10.0));
    }
    let stats_score = if stats.is_empty() { 0.0 } else { stats.iter().fold(0.0, |a, b| a + b) / stats.len() as f64 };
    // A program alone does not make a stranger a match.
    let program_part = if shared > 0 || stats_score > 0.0 { 0.15 * program } else { 0.0 };
    let total = 0.5 * schools + program_part + 0.2 * timing + 0.15 * stats_score;
    total.clamp(0.0, 1.0)
}

/// Orders two who score alike: a keyed hash of the pseudonym, or the pseudonym where there is no secret.
fn tie(secret: &str, person: &str) -> Result<String, Fail> {
    if js::len(secret) < 16 {
        return Ok(person.to_owned());
    }
    let mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).map_err(Fail::broke)?;
    let bytes = mac.chain_update(format!("ADMIT:cohort:{person}")).finalize().into_bytes();
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// `nearest`: thirty who score, and none under five.
fn nearest<'a>(v: &Viewer, candidates: &'a HashMap<String, Candidate>) -> Result<Option<HashSet<&'a str>>, Fail> {
    let secret = std::env::var("MEDSCHOOLS_PERSON_SECRET").unwrap_or_default();
    let mut scored = Vec::new();
    for (person, candidate) in candidates {
        let points = score(v, candidate);
        if points > 0.0 {
            scored.push((points, tie(&secret, person)?, person.as_str()));
        }
    }
    if scored.len() < COHORT_MIN {
        return Ok(None);
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Ok(Some(scored.iter().take(COHORT_K).map(|(.., person)| *person).collect()))
}

#[derive(Serialize)]
struct Cohort {
    #[serde(flatten)]
    flows: Flows,
    mode: &'static str,
    basis: Vec<&'static str>,
}

/// A member's program, GPA and MCAT.
type Figures = (Option<String>, Option<f64>, Option<i32>);

/// The flows of the reader's nearest, or nothing where there is no such group.
async fn like_you(ctx: &Ctx, school: &str, cycle_year: i64) -> Result<Option<Cohort>, Fail> {
    let Some((viewer, basis)) = viewer(ctx, cycle_year).await? else { return Ok(None) };
    let cycle = med_public::cycle_arg(cycle_year)?;
    let people = people_of(&interviews(ctx, school, cycle).await?);
    if people.len() < COHORT_MIN {
        return Ok(None);
    }
    let rows = events_of(ctx, &people, cycle).await?;
    let sql = r#"select "personHash", program::text, gpa, mcat from med_admit_person_profile
        where "personHash" = any($1)"#;
    let mut profiles: HashMap<String, Figures> = HashMap::new();
    for chunk in people.chunks(CHUNK) {
        for row in ctx.db.all("medAdmitPersonProfile.ofPeople", sql, &[&chunk]).await? {
            profiles.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?));
        }
    }
    let zero = At::parse(&format!("{}-06-01", cycle_year - 1)).ok_or_else(|| Fail::broke("no day zero"))?;
    let zero = zero.0.div_euclid(js::DAY);
    let mut candidates: HashMap<String, Candidate> = HashMap::new();
    for r in &rows {
        let candidate = candidates.entry(r.person.clone()).or_insert_with(|| {
            let (program, gpa, mcat) = profiles.get(&r.person).cloned().unwrap_or_default();
            Candidate { program, interview_days: HashMap::new(), gpa, mcat }
        });
        if candidate.program.is_none() {
            candidate.program.clone_from(&r.program);
        }
        if r.event == "INTERVIEW" {
            let day = candidate.interview_days.entry(r.school.clone()).or_insert(r.day - zero);
            *day = (*day).min(r.day - zero);
        }
    }
    let Some(chosen) = nearest(&viewer, &candidates)? else { return Ok(None) };
    let built = build(rows.iter().filter(|r| chosen.contains(r.person.as_str())), school);
    let flows = response(ctx, built, cycle_year).await?;
    Ok(Some(Cohort { flows, mode: "you", basis }))
}

async fn cohort(ctx: Ctx, query: CohortQuery) -> Result<Reply, Fail> {
    let sql = "select id from med_school where slug = $1 and active limit 1";
    let Some(row) = ctx.db.one("medSchool.open", sql, &[&query.school]).await? else { return med_public::not_found() };
    let school: String = row.try_get(0)?;
    let cycle = med_public::site_cycle(&ctx, At::now(), query.cycle).await?;
    let answer = match like_you(&ctx, &school, cycle).await? {
        Some(cohort) => cohort,
        None => Cohort { flows: school_flows(&ctx, &school, cycle).await?, mode: "school", basis: Vec::new() },
    };
    Reply::json(&answer)
}
