//! Two things a member reads about their own applications: the chance of an interview invite (`chances.server.ts`,
//! from their tracker and the stored wait curves, which are drawn from twenty members or more) and what their schools
//! say of rolling admissions (`rolling-guidance.server.ts`). There is no id of a member to give.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;

use super::med;
use super::med_member::{self, READS};
use super::med_public;
use super::med_secondaries::{Own, own_list};
use crate::db::Args;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/medschools/me/chances", chances).limit(READS),
        endpoint(Method::GET, "/api/medschools/me/rolling", rolling).limit(READS),
    ]
}

// The chances.

struct ChancesQuery {
    school: Option<String>,
    cycle: Option<i64>,
}

impl Input for ChancesQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["school", "cycle"])?;
        let school = given.query.text("school", 0..=80)?;
        if school.is_some_and(|school| !med::is_slug(school)) {
            return Err(Invalid::Query);
        }
        // `cycleYearProblem`: the window around the current cycle.
        let current = med::current_cycle(At::now());
        let cycle = given.query.integer("cycle", current - 3..=current + 1)?;
        Ok(ChancesQuery { school: school.map(str::to_owned), cycle })
    }
}

/// The share still waiting after each step, in days.
struct Curve {
    t: Vec<f64>,
    s: Vec<f64>,
}

fn curve_of(json: &Json) -> Option<Curve> {
    let numbers = |key| json.get(key).and_then(Json::as_array)?.iter().map(Json::as_f64).collect::<Option<Vec<_>>>();
    let curve = Curve { t: numbers("t")?, s: numbers("s")? };
    (curve.t.len() == curve.s.len()).then_some(curve)
}

fn survival_at(c: &Curve, t: f64) -> f64 {
    let mut value = 1.0;
    for (step, share) in c.t.iter().zip(&c.s) {
        if *step > t {
            break;
        }
        value = *share;
    }
    value
}

/// Whole weeks, rounded up.
fn week_ceil(days: i64) -> i64 {
    7 * days.div_euclid(7) + if days.rem_euclid(7) > 0 { 7 } else { 0 }
}

/// `inviteChance`, to the nearest five percent; nothing past the last week with ten at risk.
fn invite_chance(c: &Curve, max_day: i64, elapsed: i64, horizon: i64) -> Option<f64> {
    let week = week_ceil(elapsed);
    let target = week + week_ceil(horizon);
    if target > max_day {
        return None;
    }
    let now = survival_at(c, week as f64);
    if now < 0.02 {
        return None;
    }
    let raw = (1.0 - survival_at(c, target as f64) / now).clamp(0.0, 1.0);
    let step = 5.0 / 100.0;
    let round = |x: f64| (x + 0.5).floor();
    Some(round(round(raw / step) * step * 100.0) / 100.0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Typical {
    half_week: i64,
    most_week: i64,
    last_week: i64,
    basis: i64,
}

/// `typicalWait`: the weeks by which half and most of the invites seen had come.
fn typical_wait(c: &Curve, max_day: i64, basis: i64) -> Option<Typical> {
    if max_day <= 0 {
        return None;
    }
    let last = 1.0 - survival_at(c, max_day as f64);
    // Also a NaN, which is not above nothing.
    if last.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let week_at = |share: f64| {
        for (t, s) in c.t.iter().zip(&c.s) {
            if *t > max_day as f64 {
                return None;
            }
            if 1.0 - s >= share * last - 1e-9 {
                return Some((t / 7.0 + 0.5).floor() as i64);
            }
        }
        None
    };
    let (half_week, most_week) = (week_at(0.5)?, week_at(0.8)?);
    Some(Typical { half_week, most_week, last_week: (max_day as f64 / 7.0 + 0.5).floor() as i64, basis })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChanceSchool {
    slug: String,
    short_name: String,
    name: String,
    active: bool,
}

#[derive(Serialize)]
struct Point {
    on: String,
    percent: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chance {
    application_id: String,
    school: ChanceSchool,
    program: String,
    status: &'static str,
    complete_on: Option<String>,
    complete_from: Option<&'static str>,
    invited_on: Option<String>,
    as_of: Option<String>,
    basis: Option<i64>,
    points: Vec<Point>,
    waiting_weeks: Option<i64>,
    typical: Option<Typical>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Chances {
    cycle_year: Option<i32>,
    chances: Vec<Chance>,
}

struct Wait {
    curve: Curve,
    max_day: i64,
    members: i64,
    as_of: String,
}

const CLOSING: [&str; 4] = ["REJECTION", "WITHDRAWN", "ACCEPTANCE", "MATRICULATED"];

async fn chances(ctx: Ctx, query: ChancesQuery) -> Result<Reply, Fail> {
    let (_, cycle) = med_member::read_tracker(&ctx, query.cycle).await?;
    let Some(cycle) = cycle else { return Reply::json(&Chances { cycle_year: None, chances: Vec::new() }) };
    let today = med_public::day(At::now());
    let apps: Vec<_> = cycle
        .applications
        .into_iter()
        .filter(|a| a.school.active && query.school.as_ref().is_none_or(|slug| *slug == a.school.slug))
        .collect();
    // Only the schools still waited on need a curve.
    let slugs: Vec<&str> = apps
        .iter()
        .filter(|a| {
            a.milestones.iter().any(|m| m.r#type == "COMPLETE" || m.r#type == "SECONDARY_SUBMITTED")
                && !a.milestones.iter().any(|m| m.r#type == "INTERVIEW" || CLOSING.contains(&m.r#type.as_str()))
        })
        .map(|a| a.school.slug.as_str())
        .collect();
    let mut curves: HashMap<(String, String), Wait> = HashMap::new();
    if !slugs.is_empty() {
        let sql = r#"select s.slug, w.program::text, w.curve, w."maxDay", w.members, to_char(w."asOf", 'YYYY-MM-DD')
            from med_wait_curve w join med_school s on s.id = w."schoolId" where s.slug = any($1)"#;
        for row in ctx.db.all("medWaitCurve.ofSchools", sql, &[&slugs]).await? {
            let json: Json = row.try_get(2)?;
            let Some(curve) = curve_of(&json) else { continue };
            curves.insert(
                (row.try_get(0)?, row.try_get(1)?),
                Wait {
                    curve,
                    max_day: row.try_get::<_, i32>(3)?.into(),
                    members: row.try_get::<_, i32>(4)?.into(),
                    as_of: row.try_get(5)?,
                },
            );
        }
    }
    let number = |date: &str| {
        At::parse(date).map(|at| at.0.div_euclid(js::DAY)).ok_or_else(|| Fail::broke("no date"))
    };
    let mut out = Vec::new();
    for a in apps {
        let find = |kind: &str| a.milestones.iter().find(|m| m.r#type == kind).map(|m| m.date.clone());
        // COMPLETE, or the day the secondary went in where no COMPLETE was entered.
        let complete = find("COMPLETE")
            .map(|on| (on, "complete"))
            .or_else(|| find("SECONDARY_SUBMITTED").map(|on| (on, "secondary-submitted")));
        let invited = find("INTERVIEW");
        let closed = a.milestones.iter().any(|m| CLOSING.contains(&m.r#type.as_str()));
        let mut chance = Chance {
            application_id: a.id.clone(),
            school: ChanceSchool {
                slug: a.school.slug.clone(),
                short_name: a.school.short_name.clone(),
                name: a.school.name.clone(),
                active: a.school.active,
            },
            program: a.program.clone(),
            status: "no-complete",
            complete_on: complete.as_ref().map(|c| c.0.clone()),
            complete_from: complete.as_ref().map(|c| c.1),
            invited_on: None,
            as_of: None,
            basis: None,
            points: Vec::new(),
            waiting_weeks: None,
            typical: None,
        };
        if invited.is_some() {
            chance.status = "invited";
            chance.invited_on = invited;
        } else if closed {
            chance.status = "closed";
        } else if let Some((on, _)) = &complete {
            if *on > today {
                // A day still to come is no wait yet.
                chance.status = "not-complete-yet";
            } else {
                let elapsed = (number(&today)? - number(on)?).max(0);
                chance.waiting_weeks = Some(elapsed / 7);
                chance.status = "thin";
                if let Some(wait) = curves.get(&(a.school.slug.clone(), a.program.clone())) {
                    let basis = 20.max(wait.members / 10 * 10);
                    chance.typical = typical_wait(&wait.curve, wait.max_day, basis);
                    let zero = number(&today)?;
                    for horizon in [7, 14, 30, 60] {
                        if let Some(c) = invite_chance(&wait.curve, wait.max_day, elapsed, horizon) {
                            let on = med_public::day(At((zero + horizon) * js::DAY));
                            chance.points.push(Point { on, percent: (100.0 * c + 0.5).floor() as i64 });
                        }
                    }
                    if chance.points.is_empty() {
                        chance.status = "beyond";
                    } else {
                        chance.status = "estimate";
                        chance.as_of = Some(wait.as_of.clone());
                        chance.basis = Some(basis);
                    }
                }
            }
        }
        out.push(chance);
    }
    Reply::json(&Chances { cycle_year: Some(cycle.cycle_year), chances: out })
}

// Rolling admissions.

/// One item of the list or tracker.
struct Wanted {
    school: String,
    program: String,
    submitted: Option<bool>,
}

#[derive(Clone)]
struct Policy {
    rolling: bool,
    evidence: String,
    url: String,
    checked_on: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    slug: String,
    school_name: String,
    degree: String,
    program: &'static str,
    kind: &'static str,
    evidence: Option<String>,
    url: Option<String>,
    checked_on: Option<String>,
    submitted: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rolling {
    cycle_year: i64,
    source: &'static str,
    entries: Vec<Entry>,
    school_count: usize,
}

async fn items(ctx: &Ctx, own: &Own, cycle: i64) -> Result<Option<Vec<Wanted>>, Fail> {
    let mut out = Vec::new();
    if let Some(list) = &own.list {
        let Some(list) = own_list(ctx, list).await? else { return Ok(None) };
        let sql = r#"select "schoolId", program::text, position from med_school_list_item where "listId" = $1"#;
        let mut rows = Vec::new();
        for row in ctx.db.all("medSchoolListItem.positions", sql, &[&list]).await? {
            rows.push((row.try_get::<_, i32>(2)?, row.try_get(0)?, row.try_get(1)?));
        }
        rows.sort_by_key(|row| row.0);
        let listed = rows.into_iter().take(med::ITEMS_PER_LIST);
        out.extend(listed.map(|(_, school, program)| Wanted { school, program, submitted: None }));
    } else {
        let sql = r#"select a.id, a."schoolId", a.program::text, a."createdAt",
                exists (select 1 from med_tracker_milestone m where m."applicationId" = a.id)
            from med_tracker_application a join med_tracker_cycle c on c.id = a."cycleId"
            where c."userId" = $1 and c."cycleYear" = $2"#;
        let mut rows: Vec<(At, String, Wanted)> = Vec::new();
        let cycle = med_public::cycle_arg(cycle)?;
        for row in ctx.db.all("medTrackerApplication.steps", sql, &[&ctx.me()?.id, &cycle]).await? {
            let wanted = Wanted { school: row.try_get(1)?, program: row.try_get(2)?, submitted: row.try_get(4)? };
            rows.push((row.try_get(3)?, row.try_get(0)?, wanted));
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| js::compare_ids(&a.1, &b.1)));
        out.extend(rows.into_iter().map(|row| row.2));
    }
    Ok(Some(out))
}

async fn rolling(ctx: Ctx, own: Own) -> Result<Reply, Fail> {
    // The secondary cycle.
    let cycle = med::current_cycle(At::now());
    let Some(wanted) = items(&ctx, &own, cycle).await? else { return med_public::not_found() };
    let ids: Vec<&str> = wanted.iter().map(|w| w.school.as_str()).collect::<HashSet<_>>().into_iter().collect();
    // (slug, name, degree) by id.
    let mut known: HashMap<String, (String, String, String)> = HashMap::new();
    // By school and whether it is the combined program's.
    let mut policies: HashMap<(String, bool), Policy> = HashMap::new();
    if !ids.is_empty() {
        let school_sql = "select id, slug, name, degree::text from med_school where id = any($1) and active";
        let policy_sql = r#"select "schoolId", program::text, rolling, evidence, url,
                to_char("checkedOn", 'YYYY-MM-DD')
            from med_school_admissions_policy where "schoolId" = any($1)"#;
        let of: Args<'_> = &[&ids];
        let (schools, rows) = tokio::try_join!(
            ctx.db.all("medSchool.rolling", school_sql, of),
            ctx.db.all("medSchoolAdmissionsPolicy.ofSchools", policy_sql, of),
        )?;
        for row in &schools {
            known.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?));
        }
        for row in &rows {
            let program: &str = row.try_get(1)?;
            let policy = Policy {
                rolling: row.try_get(2)?,
                evidence: row.try_get(3)?,
                url: row.try_get(4)?,
                checked_on: row.try_get(5)?,
            };
            policies.insert((row.try_get(0)?, program == "PHD"), policy);
        }
    }
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for w in &wanted {
        let Some((slug, name, degree)) = known.get(&w.school) else { continue };
        // A PHD item reads the PHD fact; REG and ANY the REG fact. One school and program is one entry.
        let phd = w.program == "PHD";
        if !seen.insert((slug.clone(), phd)) {
            continue;
        }
        let policy = policies.get(&(w.school.clone(), phd));
        entries.push(Entry {
            slug: slug.clone(),
            school_name: name.clone(),
            degree: degree.clone(),
            program: if phd { "PHD" } else { "REG" },
            kind: match policy {
                Some(policy) if policy.rolling => "rolling",
                Some(_) => "set-dates",
                None => "unknown",
            },
            evidence: policy.map(|p| p.evidence.clone()),
            url: policy.map(|p| p.url.clone()),
            checked_on: policy.map(|p| p.checked_on.clone()),
            submitted: w.submitted,
        });
    }
    // Rolling, then set dates, then unknown; inside a kind one with a step recorded comes last.
    let rank = |kind: &str| match kind {
        "rolling" => 0,
        "set-dates" => 1,
        _ => 2,
    };
    entries.sort_by_key(|e| (rank(e.kind), e.submitted == Some(true)));
    let school_count = known.len();
    Reply::json(&Rolling { cycle_year: cycle, source: own.source, entries, school_count })
}
