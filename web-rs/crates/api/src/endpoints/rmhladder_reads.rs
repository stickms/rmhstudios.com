//! What a member reads of their own applications as a whole: the calendar file, the CSV export and the search insights
//! (`lib/rmhladder/api`, `insights.ts`).

use std::collections::{BTreeMap, HashMap};

use http::{HeaderValue, Method, StatusCode, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::READ;
use crate::reply::{self, Reply};

use super::rmhladder_offers::{OFFERS, OfferParts, day_key, offer};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmhladder/calendar", calendar),
        endpoint(Method::GET, "/api/rmhladder/export", export),
        endpoint(Method::GET, "/api/rmhladder/insights", insights).limit(READ),
    ]
}

/// The catalogue's jobs and the member's own, never another's (`ownerOrCatalogJobWhere`), of the job `j`.
const THEIRS: &str = r#"(j."ownerId" is null or j."ownerId" = $1)"#;

/// A file to save. It is nobody's to keep.
fn attachment(body: String, kind: &str, name: &str) -> Result<Reply, Fail> {
    let mut reply = Reply { status: StatusCode::OK, headers: Default::default(), body: body.into() };
    let disposition = format!(r#"attachment; filename="{name}""#);
    let disposition = HeaderValue::from_str(&disposition).map_err(Fail::broke)?;
    reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_str(kind).map_err(Fail::broke)?);
    reply.headers.insert(header::CONTENT_DISPOSITION, disposition);
    reply.headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(reply)
}

/* ---------------------------------------------------------------- calendar */

/// `20260131T120000Z`.
fn ics_date(at: At) -> String {
    let iso = at.to_string();
    let plain: String = iso.chars().filter(|c| !matches!(c, '-' | ':')).collect();
    format!("{}Z", plain.split('.').next().unwrap_or_default())
}

fn ics_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => out.push_str("\\n"),
            ',' => out.push_str("\\,"),
            ';' => out.push_str("\\;"),
            other => out.push(other),
        }
    }
    out
}

struct Applied {
    title: String,
    company: String,
    url: String,
    deadline: Option<At>,
    job: String,
}

async fn calendar(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // In no order, as Node asks: the applications alone, so that theirs is the order of the events.
    let applications = format!(
        r#"select a.id, a."jobId", a."followUpDate", coalesce(a."interviewDates", '{{}}') from ladder_application a
        where a."userId" = $1 and exists (select 1 from ladder_job j where j.id = a."jobId" and {THEIRS})"#
    );
    let jobs = format!(
        r#"select j.id, j.title, c.name, j."originalPostingUrl", j."applicationDeadline" from ladder_job j
        join ladder_company c on c.id = j."companyId"
        where j.id in (select "jobId" from ladder_application where "userId" = $1) and {THEIRS}"#
    );
    let args: [&dyn crate::db::Arg; 1] = [me];
    let (applications, jobs) = tokio::try_join!(
        ctx.db.all("ladderApplication.calendar", &applications, &args),
        ctx.db.all("ladderJob.calendar", &jobs, &args),
    )?;
    let jobs = jobs.iter().map(|row| {
        let job: String = row.try_get(0)?;
        let applied = Applied {
            title: row.try_get(1)?,
            company: row.try_get(2)?,
            url: row.try_get(3)?,
            deadline: row.try_get(4)?,
            job: job.clone(),
        };
        Ok((job, applied))
    });
    let jobs = jobs.collect::<Result<HashMap<_, _>, Fail>>()?;

    let stamp = ics_date(At::now());
    let mut calendar = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//RMH Studios//RMHLadder//EN\r\n".to_owned();
    let mut add = |uid: String, start: At, summary: String, description: &str| {
        calendar.push_str(&format!(
            "BEGIN:VEVENT\r\nUID:{}@rmhstudios.com\r\nDTSTAMP:{stamp}\r\nDTSTART:{}\r\nSUMMARY:{}\r\nDESCRIPTION:{}\r\nEND:VEVENT\r\n",
            ics_text(&uid),
            ics_date(start),
            ics_text(&summary),
            ics_text(description),
        ));
    };
    for row in &applications {
        let id: String = row.try_get(0)?;
        let job: String = row.try_get(1)?;
        let Some(job) = jobs.get(&job) else { continue };
        let label = format!("{} at {}", job.title, job.company);
        if let Some(follow) = row.try_get::<_, Option<At>>(2)? {
            add(format!("followup-{id}"), follow, format!("Follow up: {label}"), "RMHLadder follow-up reminder");
        }
        for (at, interview) in row.try_get::<_, Vec<At>>(3)?.into_iter().enumerate() {
            add(
                format!("interview-{id}-{at}"),
                interview,
                format!("Interview: {label}"),
                "RMHLadder interview reminder",
            );
        }
        if let Some(deadline) = job.deadline {
            add(format!("deadline-{}", job.job), deadline, format!("Deadline: {label}"), &job.url);
        }
    }
    calendar.push_str("END:VCALENDAR\r\n");
    attachment(calendar, "text/calendar; charset=utf-8", "rmhladder-calendar.ics")
}

/* ------------------------------------------------------------------ export */

/// A cell that no spreadsheet takes for a formula, quoted where it must be.
fn cell(value: &str) -> String {
    let safe = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{value}") } else { value.to_owned() };
    if safe.contains(['"', ',', '\n', '\r']) { format!("\"{}\"", safe.replace('"', "\"\"")) } else { safe }
}

fn line<'a>(cells: impl IntoIterator<Item = &'a str>) -> String {
    cells.into_iter().map(cell).collect::<Vec<_>>().join(",")
}

/// The currencies without minor units and with three (`Intl.NumberFormat`, for the codes of `CURRENCY_CODES`).
const WHOLE: [&str; 32] = [
    "AFN", "ALL", "BIF", "CLP", "COP", "DJF", "GNF", "HUF", "IDR", "IQD", "IRR", "ISK", "JPY", "KMF", "KPW", "KRW",
    "LAK", "LBP", "MGA", "MMK", "PKR", "PYG", "RWF", "SOS", "SYP", "UGX", "VND", "VUV", "XAF", "XOF", "XPF", "YER",
];
const THOUSANDTHS: [&str; 6] = ["BHD", "JOD", "KWD", "LYD", "OMR", "TND"];

/// Minor units as a plain number of major units. `value` is whole.
fn decimal(value: f64, currency: &str) -> String {
    let value = value as i64;
    let digits = if WHOLE.contains(&currency) {
        0
    } else if THOUSANDTHS.contains(&currency) {
        3
    } else {
        2
    };
    if digits == 0 {
        return value.to_string();
    }
    let scale = 10_i64.pow(digits);
    format!("{}.{:0width$}", value.div_euclid(scale), value % scale, width = digits as usize)
}

const OFFER_COLUMNS: &[&str] = &[
    "company",
    "role",
    "state",
    "currency",
    "basePay",
    "payPeriod",
    "annualBase",
    "targetBonus",
    "signOn",
    "equityPerYear",
    "firstYearTotal",
    "yearlyTotal",
    "location",
    "remote",
    "ptoDays",
    "startDate",
    "deadline",
    "notes",
];

fn offer_line(offer: &OfferParts<'_>) -> String {
    let round = |value: f64| (value + 0.5).floor();
    let base = match offer.pay_period {
        "month" => offer.base_pay * 12.0,
        "hour" => offer.base_pay * f64::from(offer.hours_per_week.unwrap_or(0)) * 52.0,
        _ => offer.base_pay,
    };
    let bonus = match (offer.bonus_amount, offer.bonus_percent) {
        (Some(amount), _) => amount,
        (None, Some(percent)) => round(base * f64::from(percent) / 100.0),
        (None, None) => 0.0,
    };
    let sign_on = offer.sign_on.unwrap_or(0.0);
    let equity = match (offer.equity_grant, offer.equity_years) {
        (Some(grant), Some(years)) if years != 0 => round(grant / f64::from(years)),
        _ => 0.0,
    };
    let money = |value: f64| decimal(value, offer.currency);
    let days = offer.pto_days.map(|days| days.to_string()).unwrap_or_default();
    let cells = [
        offer.company,
        offer.title,
        offer.state,
        offer.currency,
        &money(offer.base_pay),
        offer.pay_period,
        &money(base),
        &money(bonus),
        &money(sign_on),
        &money(equity),
        &money(base + bonus + sign_on + equity),
        &money(base + bonus + equity),
        offer.location.unwrap_or_default(),
        offer.remote.unwrap_or_default(),
        &days,
        offer.start_date.unwrap_or_default(),
        offer.deadline.unwrap_or_default(),
        offer.notes.unwrap_or_default(),
    ];
    line(cells)
}

struct Kind(&'static str);

impl Input for Kind {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Kind(given.query.one_of("kind", &["applications", "saved", "offers"])?.unwrap_or("applications")))
    }
}

async fn export(ctx: Ctx, Kind(kind): Kind) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let lines = match kind {
        "offers" => {
            let sql = format!(r#"{OFFERS} where o."userId" = $1 order by o."createdAt""#);
            let rows = ctx.db.all("ladderOffer.export", &sql, &[me]).await?;
            let mut lines = vec![line(OFFER_COLUMNS.iter().copied())];
            for row in &rows {
                lines.push(offer_line(&offer(row)?.parts()));
            }
            lines
        }
        "saved" => {
            let sql = r#"select j.id, j.title, c.name, j.city, j.state, j."originalPostingUrl", s."createdAt"
                from ladder_job_action s join ladder_job j on j.id = s."jobId"
                join ladder_company c on c.id = j."companyId"
                where s."userId" = $1 and s.action = 'saved' and (j."ownerId" is null or j."ownerId" = $1)
                order by s."createdAt" desc"#;
            let rows = ctx.db.all("ladderJobAction.export", sql, &[me]).await?;
            let mut lines = vec![line(["jobId", "title", "company", "location", "sourceUrl", "savedAt"])];
            for row in &rows {
                let place: [Option<String>; 2] = [row.try_get(3)?, row.try_get(4)?];
                let place = place.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(", ");
                let at: At = row.try_get(6)?;
                let text = |column: usize| row.try_get::<_, String>(column);
                let cells = [text(0)?, text(1)?, text(2)?, place, text(5)?, at.to_string()];
                lines.push(line(cells.iter().map(String::as_str)));
            }
            lines
        }
        _ => {
            let sql = format!(
                r#"select a."jobId", j.title, c.name, a.status::text, a."appliedDate", a."followUpDate",
                    coalesce(v.filename, a."resumeVersion"), a.notes, j."originalPostingUrl"
                from ladder_application a join ladder_job j on j.id = a."jobId"
                join ladder_company c on c.id = j."companyId"
                left join ladder_resume_version v on v.id = a."resumeVersionId"
                where a."userId" = $1 and {THEIRS} order by a."updatedAt" desc"#
            );
            let rows = ctx.db.all("ladderApplication.export", &sql, &[me]).await?;
            let names =
                ["jobId", "title", "company", "status", "appliedDate", "followUpDate", "resume", "notes", "sourceUrl"];
            let mut lines = vec![line(names)];
            for row in &rows {
                let date = |at: usize| {
                    Ok::<_, Fail>(row.try_get::<_, Option<At>>(at)?.map(|at| at.to_string()).unwrap_or_default())
                };
                let text = |at: usize| Ok::<_, Fail>(row.try_get::<_, Option<String>>(at)?.unwrap_or_default());
                let cells = [text(0)?, text(1)?, text(2)?, text(3)?, date(4)?, date(5)?, text(6)?, text(7)?, text(8)?];
                lines.push(line(cells.iter().map(String::as_str)));
            }
            lines
        }
    };
    let today = day_key(At::now());
    attachment(lines.join("\r\n"), "text/csv; charset=utf-8", &format!("rmhladder-{kind}-{today}.csv"))
}

/* ---------------------------------------------------------------- insights */

/// A group smaller than this is not compared.
const MIN_GROUP: usize = 5;
const MAX_WEEKS: usize = 52;
const BUCKETS: usize = 6;
const USUAL_ZONE: &str = "America/New_York";

struct Asked {
    range: &'static str,
    quiet: i64,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked {
            range: given.query.one_of("range", &["90d", "1y", "all"])?.unwrap_or("90d"),
            quiet: match given.query.one_of("quietDays", &["14", "21", "30"])? {
                Some("14") => 14,
                Some("30") => 30,
                _ => 21,
            },
        })
    }
}

#[derive(Serialize)]
struct Step {
    id: &'static str,
    count: usize,
    conversion: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Response {
    count: usize,
    median_days: Option<f64>,
    p75_days: Option<f64>,
    buckets: [usize; BUCKETS],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    week_start: String,
    applications: usize,
    responses: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    value: String,
    applications: usize,
    suppressed: bool,
    response_rate: Option<f64>,
    interview_rate: Option<f64>,
    offer_rate: Option<f64>,
}

#[derive(Serialize)]
struct Breakdown {
    dimension: &'static str,
    groups: Vec<Group>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quiet {
    application_id: String,
    job_id: String,
    company: String,
    title: String,
    applied_date: Option<String>,
    follow_up_date: Option<String>,
    days_quiet: i64,
}

#[derive(Serialize)]
struct Outcomes {
    offers: usize,
    accepted: usize,
    declined: usize,
    withdrawn: usize,
    rejected: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    range: &'static str,
    quiet_days: i64,
    time_zone: String,
    applications: usize,
    funnel: Vec<Step>,
    response: Response,
    weeks: Vec<Week>,
    breakdowns: Vec<Breakdown>,
    quiet: Vec<Quiet>,
    outcomes: Outcomes,
}

struct Application {
    id: String,
    job: String,
    status: String,
    referred: bool,
    follow_up: Option<At>,
    offer: Option<String>,
    title: String,
    program: String,
    source: String,
    company: String,
    /// Where the company's name sorts, as `localeCompare` has it.
    sorts: i64,
    /// Days since 1970: the typed applied date, and the day it was made in the member's zone.
    typed: Option<i64>,
    created: i64,
}

struct Change {
    from: Option<String>,
    to: Option<String>,
    day: i64,
}

struct History {
    /// The highest funnel rank ever reached; -1 when never applied.
    rank: i32,
    applied: Option<i64>,
    responded: Option<i64>,
    moved: Option<i64>,
}

/// How far up the funnel a status is. Rejected and networking are a response, not a climb.
fn rank(status: &str) -> Option<i32> {
    match status {
        "applied" => Some(0),
        "networking" | "rejected" => Some(1),
        "interviewing" => Some(2),
        "final_round" => Some(3),
        "offer" => Some(4),
        _ => None,
    }
}

fn history(app: &Application, events: &[Change]) -> History {
    let statuses: Vec<&str> = std::iter::once(app.status.as_str())
        .chain(events.iter().flat_map(|e| [e.from.as_deref(), e.to.as_deref()].into_iter().flatten()))
        .collect();
    // Rejected is not a rung: it counts only once the application was sent.
    let mut reached =
        statuses.iter().filter(|status| **status != "rejected").filter_map(|status| rank(status)).max().unwrap_or(-1);
    let entered = events.iter().find(|e| e.to.as_deref() == Some("applied"));
    let applied = app.typed.or_else(|| entered.map(|e| e.day));
    if applied.is_some() && reached < 0 {
        reached = 0;
    }
    if reached >= 0 && statuses.contains(&"rejected") {
        reached = reached.max(1);
    }
    let answered = |to: &str| matches!(to, "networking" | "interviewing" | "final_round" | "offer" | "rejected");
    History {
        rank: reached,
        applied,
        responded: events.iter().find(|e| e.to.as_deref().is_some_and(answered)).map(|e| e.day),
        moved: events.iter().rev().find(|e| e.to.as_deref() != Some("applied")).map(|e| e.day),
    }
}

/// Linear interpolation, so the median of an even set is the mean of the middle two.
fn percentile(sorted: &[i64], p: f64) -> Option<f64> {
    let at = (sorted.len().checked_sub(1)?) as f64 * p;
    let low = *sorted.get(at.floor() as usize)? as f64;
    let high = sorted.get(at.ceil() as usize).map_or(low, |high| *high as f64);
    Some(low + (high - low) * (at - at.floor()))
}

/// The Monday on or before a day. 1970 began on a Thursday.
fn week_of(day: i64) -> i64 {
    day - (day + 3).rem_euclid(7)
}

fn name_of_day(day: i64) -> String {
    day_key(At(day * DAY))
}

fn groups(items: &[(&str, i32)]) -> Vec<Group> {
    let mut by_key: Vec<(&str, Vec<i32>)> = Vec::new();
    for (key, rank) in items {
        match by_key.iter_mut().find(|(known, _)| known == key) {
            Some((_, ranks)) => ranks.push(*rank),
            None => by_key.push((key, vec![*rank])),
        }
    }
    by_key.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| js::compare_ids(a.0, b.0)));
    by_key
        .into_iter()
        .map(|(value, ranks)| {
            let suppressed = ranks.len() < MIN_GROUP;
            let rate = |least: i32| {
                let part = ranks.iter().filter(|rank| **rank >= least).count();
                (!suppressed).then(|| part as f64 / ranks.len() as f64)
            };
            Group {
                value: value.to_owned(),
                applications: ranks.len(),
                suppressed,
                response_rate: rate(1),
                interview_rate: rate(2),
                offer_rate: rate(4),
            }
        })
        .collect()
}

/// The member's time zone, if both Node and the database know it. Else the case is Node's.
async fn zone_of(ctx: &Ctx, user: &str) -> Result<String, Fail> {
    let sql = r#"select timezone from ladder_user_prefs where "userId" = $1"#;
    let row = ctx.db.one("ladderUserPrefs.zone", sql, &[&user]).await?;
    let zone: Option<String> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    let Some(zone) = zone.filter(|zone| !zone.is_empty() && zone != USUAL_ZONE) else { return Ok(USUAL_ZONE.into()) };
    let sql = r#"select 1 from "pg_timezone_names" as z where lower(name) = lower($1)
        and name not like 'posix%' and name <> 'Factory' limit 1"#;
    match ctx.db.one("timezone.known", sql, &[&zone]).await? {
        Some(_) => Ok(zone),
        None => Err(Fail::Node),
    }
}

async fn insights(ctx: Ctx, asked: Asked) -> Result<reply::Json<Insights>, Fail> {
    let me = &ctx.me()?.id;
    let zone = zone_of(&ctx, me).await?;
    let now = At::now();
    let since = match asked.range {
        "all" => None,
        range => Some(now.plus(-DAY * if range == "90d" { 90 } else { 365 })),
    };
    // Days are counted by the database, which has the time zones.
    let day = |of: &str| format!("(({of} at time zone 'UTC' at time zone $2)::date - date '1970-01-01')::int8");
    let sql = format!(
        r#"select a.id, a."jobId", a.status::text, a."referralName", a."followUpDate", o.state, j.title,
            j."programType"::text, j."sourcePlatform"::text, c.name,
            dense_rank() over (order by c.name collate "en-x-icu"), a."appliedDate", {}
        from ladder_application a join ladder_job j on j.id = a."jobId" join ladder_company c on c.id = j."companyId"
        left join ladder_offer o on o."applicationId" = a.id
        where a."userId" = $1 and {THEIRS} order by a."createdAt" desc, a.id limit 2000"#,
        day(r#"a."createdAt""#),
    );
    let changes = format!(
        r#"select "applicationId", "fromStatus"::text, "toStatus"::text, {} from ladder_application_event
        where "userId" = $1 and type = 'status_changed' and ($3::timestamp is null or "createdAt" >= $3)
        order by "createdAt", id limit 20000"#,
        day(r#""createdAt""#),
    );
    let days = format!("select {}, {}", day("$1::timestamp"), day("$3::timestamp"));
    let (args, change_args): ([&dyn crate::db::Arg; 2], [&dyn crate::db::Arg; 3]) = ([me, &zone], [me, &zone, &since]);
    let day_args: [&dyn crate::db::Arg; 3] = [&now, &zone, &since];
    let (rows, events, found) = tokio::try_join!(
        ctx.db.all("ladderApplication.insights", &sql, &args),
        ctx.db.all("ladderApplicationEvent.insights", &changes, &change_args),
        ctx.db.one("insights.days", &days, &day_args),
    )?;
    let days = found.ok_or_else(|| Fail::broke("no day"))?;
    let today: i64 = days.try_get(0)?;
    let start: Option<i64> = days.try_get(1)?;

    let mut events_of: HashMap<String, Vec<Change>> = HashMap::new();
    for row in &events {
        let change = Change { from: row.try_get(1)?, to: row.try_get(2)?, day: row.try_get(3)? };
        events_of.entry(row.try_get(0)?).or_default().push(change);
    }
    let applications = rows.iter().map(|row| {
        let referral: Option<String> = row.try_get(3)?;
        Ok(Application {
            id: row.try_get(0)?,
            job: row.try_get(1)?,
            status: row.try_get(2)?,
            referred: referral.is_some_and(|name| !js::trim(&name).is_empty()),
            follow_up: row.try_get(4)?,
            offer: row.try_get(5)?,
            title: row.try_get(6)?,
            program: row.try_get(7)?,
            source: row.try_get(8)?,
            company: row.try_get(9)?,
            sorts: row.try_get(10)?,
            typed: row.try_get::<_, Option<At>>(11)?.map(|at| at.0.div_euclid(DAY)),
            created: row.try_get(12)?,
        })
    });
    let applications = applications.collect::<Result<Vec<_>, Fail>>()?;
    let all: Vec<(&Application, History)> =
        applications.iter().map(|app| (app, history(app, events_of.get(&app.id).map_or(&[], Vec::as_slice)))).collect();

    // The cohort: applications sent inside the range.
    let cohort: Vec<&(&Application, History)> = all
        .iter()
        .filter(|(_, h)| h.rank >= 0 && start.is_none_or(|start| h.applied.is_some_and(|day| day >= start)))
        .collect();

    let mut response_days = Vec::new();
    let mut buckets = [0; BUCKETS];
    // Applications and responses of each week that has either.
    let mut weeks: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
    for (_, history) in &cohort {
        if let Some(day) = history.applied {
            weeks.entry(week_of(day)).or_default().0 += 1;
        }
        if let Some(day) = history.responded {
            weeks.entry(week_of(day)).or_default().1 += 1;
        }
        if let Some((applied, responded)) = history.applied.zip(history.responded) {
            let days = responded - applied;
            // A response logged before the applied date is not a response time.
            if days >= 0 {
                response_days.push(days);
                buckets[usize::try_from(days / 7).unwrap_or(0).min(BUCKETS - 1)] += 1;
            }
        }
    }
    response_days.sort_unstable();
    let mut drawn = Vec::new();
    if let Some((&first, &last)) = weeks.keys().next().zip(weeks.keys().next_back()) {
        for week in (first..=last).rev().step_by(7).take(MAX_WEEKS) {
            let (applications, responses) = weeks.get(&week).copied().unwrap_or_default();
            drawn.push(Week { week_start: name_of_day(week), applications, responses });
        }
        drawn.reverse();
    }

    let mut breakdowns = Vec::new();
    for dimension in ["referral", "source", "program"] {
        let keyed: Vec<(&str, i32)> = cohort
            .iter()
            .map(|(app, history)| {
                let key = match dimension {
                    "referral" => {
                        if app.referred {
                            "referral"
                        } else {
                            "no_referral"
                        }
                    }
                    "source" => app.source.as_str(),
                    _ => app.program.as_str(),
                };
                (key, history.rank)
            })
            .collect();
        let groups = groups(&keyed);
        // One value is nothing to compare against.
        if groups.len() >= 2 {
            breakdowns.push(Breakdown { dimension, groups });
        }
    }

    let mut quiet: Vec<(i64, Quiet)> = all
        .iter()
        .filter(|(app, _)| app.status == "applied")
        .filter_map(|(app, history)| {
            // Only a status change is the company answering; editing a note does not end the silence.
            let last = history.applied.into_iter().chain(history.moved).max().unwrap_or(app.created);
            let days_quiet = (today - last).max(0);
            (days_quiet >= asked.quiet).then(|| {
                let quiet = Quiet {
                    application_id: app.id.clone(),
                    job_id: app.job.clone(),
                    company: app.company.clone(),
                    title: app.title.clone(),
                    applied_date: history.applied.map(name_of_day),
                    follow_up_date: app.follow_up.map(day_key),
                    days_quiet,
                };
                (app.sorts, quiet)
            })
        })
        .collect();
    quiet.sort_by(|a, b| b.1.days_quiet.cmp(&a.1.days_quiet).then(a.0.cmp(&b.0)));

    let ids = ["applied", "responded", "interviewing", "final_round", "offer"];
    let counts: Vec<usize> = (0..5).map(|least| cohort.iter().filter(|(_, h)| h.rank >= least).count()).collect();
    let funnel = ids
        .iter()
        .enumerate()
        .map(|(at, id)| {
            let previous = at.checked_sub(1).map(|at| counts[at]).filter(|previous| *previous != 0);
            Step { id, count: counts[at], conversion: previous.map(|previous| counts[at] as f64 / previous as f64) }
        })
        .collect();
    let offered = |state: &str| cohort.iter().filter(|(app, _)| app.offer.as_deref() == Some(state)).count();
    let in_status = |status: &str| cohort.iter().filter(|(app, _)| app.status == status).count();
    let outcomes = Outcomes {
        offers: cohort.iter().filter(|(app, h)| h.rank >= 4 || app.offer.is_some()).count(),
        accepted: offered("accepted"),
        declined: offered("declined"),
        withdrawn: in_status("withdrawn"),
        rejected: in_status("rejected"),
    };
    Ok(reply::Json(Insights {
        range: asked.range,
        quiet_days: asked.quiet,
        time_zone: zone,
        applications: cohort.len(),
        funnel,
        response: Response {
            count: response_days.len(),
            median_days: percentile(&response_days, 0.5),
            p75_days: percentile(&response_days, 0.75),
            buckets,
        },
        weeks: drawn,
        breakdowns,
        quiet: quiet.into_iter().map(|(_, quiet)| quiet).collect(),
        outcomes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_money_and_dates_are_written_as_node_writes_them() {
        assert_eq!(line(["=1+1", "a,b", "say \"x\"", ""]), "'=1+1,\"a,b\",\"say \"\"x\"\"\",");
        assert_eq!(
            (decimal(8_500_050.0, "USD"), decimal(5.0, "KWD"), decimal(5.0, "JPY")),
            ("85000.50".into(), "0.005".into(), "5".into())
        );
        assert_eq!(ics_date(At(0)), "19700101T000000Z");
        assert_eq!(ics_text("a\\b,c;d\r\ne\rf"), "a\\\\b\\,c\\;d\\ne\rf");
        // Thursday the first of January 1970 is in the week of Monday the 29th of December.
        assert_eq!(name_of_day(week_of(0)), "1969-12-29");
    }
}
