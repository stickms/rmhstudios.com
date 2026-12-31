//! Saving the rows of a tracker import (`importMilestones` in `features/medschools/api/tracker.server.ts`). The two
//! previews (`me/tracker/import/parse`, `me/lists/import/parse`) stay Node's: they read PDFs with pdf.js, whose text
//! this server cannot make byte for byte, and a write cannot be handed on once its body is read.

use http::Method;
use serde::Serialize;

use super::{med, med_tracker};
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, WRITE};
use crate::reply::Reply;
use crate::valid::{No, array, boolean, object, one_of};

const WRITES: Limit = Limit::new("mutation:medschools/tracker", WRITE.most, 60_000).by_member();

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
/// `LIMITS.applicationsPerCycle`.
const PER_CYCLE: usize = 60;
/// `IMPORT_LIMITS.schools`.
const SCHOOLS: usize = 60;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/medschools/me/tracker/import/save", save).limit(WRITES)]
}

struct NewMilestone {
    kind: &'static str,
    date: String,
    overwrite: bool,
}

struct NewRow {
    slug: String,
    program: &'static str,
    milestones: Vec<NewMilestone>,
}

/// `importSaveBody`.
struct Import {
    cycle_year: i64,
    rows: Vec<NewRow>,
}

/// `/^\d{4}-\d{2}-\d{2}$/`.
fn day_shape(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// `cycleYearProblem`, turned about: a whole number within three back and one ahead of the cycle in progress.
fn cycle_year(value: &Json) -> Result<i64, No> {
    let year = value.as_f64().ok_or(No)?;
    let current = med::current_cycle(At::now());
    let near = year.fract() == 0.0 && year >= (current - 3) as f64 && year <= (current + 1) as f64;
    if near { Ok(year as i64) } else { Err(No) }
}

fn milestone(value: &Json) -> Result<NewMilestone, No> {
    let fields = object(value)?.only(&["type", "date", "overwrite"])?;
    Ok(NewMilestone {
        kind: fields.must("type", one_of(&TYPES))?,
        date: fields.must("date", |value| value.as_str().filter(|text| day_shape(text)).ok_or(No))?.to_owned(),
        overwrite: fields.must("overwrite", boolean)?,
    })
}

fn row(value: &Json) -> Result<NewRow, No> {
    let fields = object(value)?.only(&["slug", "program", "milestones"])?;
    Ok(NewRow {
        slug: fields.must("slug", |value| value.as_str().filter(|text| med::is_slug(text)).ok_or(No))?.to_owned(),
        program: fields.must("program", one_of(&["REG", "PHD"]))?,
        milestones: fields.must("milestones", array(1..=TYPES.len(), milestone))?,
    })
}

impl Input for Import {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["cycleYear", "rows"])?;
        Ok(Import {
            cycle_year: fields.must("cycleYear", cycle_year)?,
            rows: fields.must("rows", array(1..=SCHOOLS, row))?,
        })
    }
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    cycle_year: i64,
    schools_added: usize,
    added: usize,
    overwritten: usize,
    unchanged: usize,
    conflicts: usize,
    invalid: usize,
}

enum Outcome {
    Saved(Saved),
    Cap { existing: usize, adding: usize },
}

#[derive(Serialize)]
struct CapRefusal {
    error: String,
    code: &'static str,
    max: usize,
    existing: usize,
    adding: usize,
}

/// One school and program of the body, however often it was named. The first date of a type counts.
struct Wanted<'a> {
    slug: &'a str,
    program: &'static str,
    milestones: Vec<&'a NewMilestone>,
}

fn wanted(rows: &[NewRow]) -> Vec<Wanted<'_>> {
    let mut wanted: Vec<Wanted<'_>> = Vec::new();
    for row in rows {
        let at = match wanted.iter().position(|w| w.slug == row.slug && w.program == row.program) {
            Some(at) => at,
            None => {
                wanted.push(Wanted { slug: &row.slug, program: row.program, milestones: Vec::new() });
                wanted.len() - 1
            }
        };
        let milestones = &mut wanted[at].milestones;
        for new in &row.milestones {
            if !milestones.iter().any(|known| known.kind == new.kind) {
                milestones.push(new);
            }
        }
    }
    wanted
}

/// `milestoneDateProblem`: a day of the calendar, from May before the cycle's year to the end of its August, and no
/// later than tomorrow.
fn writable(cycle_year: i64, date: &str, now: At) -> bool {
    let part = |from: usize, to: usize| date.get(from..to).and_then(|text| text.parse::<i64>().ok()).unwrap_or(0);
    let (year, month, day) = (part(0, 4), part(5, 7), part(8, 10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    let (next_year, next_month, next_day) = now.plus(js::DAY).date();
    (1..=days).contains(&day)
        && date >= format!("{:04}-05-01", cycle_year - 1).as_str()
        && date <= format!("{cycle_year:04}-08-31").as_str()
        && date <= format!("{next_year:04}-{next_month:02}-{next_day:02}").as_str()
}

fn cycle_column(year: i64) -> Result<i32, Fail> {
    i32::try_from(year).map_err(Fail::broke)
}

/// What `importMilestones` does inside `withShared`, under the member's lock.
async fn write(tx: &Tx, member: &str, new: &Import, home: &Option<String>, now: At) -> Result<Outcome, Fail> {
    let year = cycle_column(new.cycle_year)?;
    let wanted = wanted(&new.rows);
    let slugs: Vec<&str> = wanted.iter().map(|w| w.slug).collect();
    let sql = "select id, slug from med_school where slug = any($1) and active";
    let schools = tx.all("medSchool.imported", sql, &[&slugs]).await?;
    let mut id_of = std::collections::HashMap::new();
    for school in &schools {
        id_of.insert(school.try_get::<_, String>(1)?, school.try_get::<_, String>(0)?);
    }

    let cycle_sql = r#"select id from med_tracker_cycle where "userId" = $1 and "cycleYear" = $2 limit 1"#;
    let mut cycle: Option<String> =
        tx.one("medTrackerCycle.own", cycle_sql, &[&member, &year]).await?.map(|row| row.try_get(0)).transpose()?;
    let mut existing = std::collections::HashMap::new();
    if let Some(cycle) = &cycle {
        let sql = r#"select id, "schoolId", program::text from med_tracker_application where "cycleId" = $1"#;
        for row in tx.all("medTrackerApplication.ofCycle", sql, &[cycle]).await? {
            let key = (row.try_get::<_, String>(1)?, row.try_get::<_, String>(2)?);
            existing.insert(key, row.try_get::<_, String>(0)?);
        }
    }
    let app_of = |school: &String, program: &str| existing.get(&(school.clone(), program.to_owned()));

    // Only a school that would get a date it can be given counts against the cap.
    let adding = wanted
        .iter()
        .filter(|w| {
            id_of.get(w.slug).is_some_and(|school| app_of(school, w.program).is_none())
                && w.milestones.iter().any(|m| writable(new.cycle_year, &m.date, now))
        })
        .count();
    if existing.len() + adding > PER_CYCLE {
        return Ok(Outcome::Cap { existing: existing.len(), adding });
    }

    let mut out = Saved { cycle_year: new.cycle_year, ..Saved::default() };
    for w in &wanted {
        let Some(school) = id_of.get(w.slug) else {
            out.invalid += w.milestones.len();
            continue;
        };
        let good: Vec<&&NewMilestone> =
            w.milestones.iter().filter(|m| writable(new.cycle_year, &m.date, now)).collect();
        out.invalid += w.milestones.len() - good.len();
        if good.is_empty() {
            continue;
        }
        let application = match app_of(school, w.program) {
            Some(id) => id.clone(),
            None => {
                // The cycle is made when the first school needs it.
                let cycle = match &cycle {
                    Some(id) => id.clone(),
                    None => {
                        let id = med_tracker::upsert_cycle(tx, member, year, false, Some(home)).await?;
                        cycle.insert(id).clone()
                    }
                };
                let id = med_tracker::new_application(tx, &cycle, school, w.program).await?;
                out.schools_added += 1;
                id
            }
        };
        let sql = r#"select type::text, date::text from med_tracker_milestone where "applicationId" = $1"#;
        let mut have = std::collections::HashMap::new();
        for row in tx.all("medTrackerMilestone.ofApplication", sql, &[&application]).await? {
            have.insert(row.try_get::<_, String>(0)?, row.try_get::<_, String>(1)?);
        }
        for m in good {
            let was = have.get(m.kind);
            if was == Some(&m.date) {
                out.unchanged += 1;
            } else if was.is_some() && !m.overwrite {
                out.conflicts += 1;
            } else {
                med_tracker::upsert_milestone(tx, &application, m.kind, &m.date).await?;
                if was.is_some() {
                    out.overwritten += 1;
                } else {
                    out.added += 1;
                }
            }
        }
    }
    Ok(Outcome::Saved(out))
}

async fn save(ctx: Ctx, new: Import) -> Result<Reply, Fail> {
    let member = &ctx.me()?.id;
    let now = At::now();
    let sql = r#"select "homeState" from med_user_prefs where "userId" = $1"#;
    let prefs = ctx.db.one("medUserPrefs.homeState", sql, &[member]).await?;
    let home: Option<String> = prefs.map(|row| row.try_get(0)).transpose()?.flatten();
    let home = med::home_state(home.as_deref()).unwrap_or(None);

    let (tx, member) = med_tracker::locked(&ctx).await?;
    let outcome = write(&tx, &member, &new, &home, now).await?;
    // Also after a refusal for the cap, as `withShared` does: the events are made equal to the milestones.
    let scope = med_tracker::Scope { year: Some(cycle_column(new.cycle_year)?), ..Default::default() };
    med_tracker::reconcile(&tx, &member, scope, now).await?;
    tx.commit().await?;

    match outcome {
        Outcome::Saved(saved) => Reply::json(&saved),
        Outcome::Cap { existing, adding } => {
            let body = CapRefusal {
                error: format!("You can track up to {PER_CYCLE} schools in one cycle"),
                code: "MEDSCHOOLS_CAP",
                max: PER_CYCLE,
                existing,
                adding,
            };
            Ok(Reply::json(&body)?.status(http::StatusCode::CONFLICT))
        }
    }
}
