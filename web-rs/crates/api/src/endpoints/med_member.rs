//! What a member keeps in Med Schools for themselves: preferences, applicant stats, the request for more questions
//! and the tracker as it is read (`features/medschools/api/{prefs,stats,qa-limit,tracker}.server.ts`). Every row is
//! reached through the member's own id. The tracker is written in `med_tracker.rs`.

use http::Method;
use serde::Serialize;

use super::med;
use crate::db::{Args, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid::{Fields, No, array, integer, object, one_of, text};

pub(super) const READS: Limit = Limit::new("medschools-me-read", READ.most, 60_000).by_member();
const LIST_WRITES: Limit = Limit::new("mutation:medschools/lists", WRITE.most, 60_000).by_member();
const STATS_WRITES: Limit = Limit::new("mutation:medschools/stats", WRITE.most, 60_000).by_member();
const QA_WRITES: Limit = Limit::new("mutation:medschools/qa-limit", WRITE.most, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/medschools/me/prefs", prefs).limit(READS),
        endpoint(Method::PUT, "/api/medschools/me/prefs", set_prefs).limit(LIST_WRITES),
        endpoint(Method::GET, "/api/medschools/me/stats", stats).limit(READS),
        endpoint(Method::PUT, "/api/medschools/me/stats", set_stats).limit(STATS_WRITES),
        endpoint(Method::DELETE, "/api/medschools/me/stats", clear_stats).limit(STATS_WRITES),
        endpoint(Method::PUT, "/api/medschools/me/stats/onboarding", skip_onboarding).limit(STATS_WRITES),
        endpoint(Method::GET, "/api/medschools/me/qa-limit-request", limit_request).limit(READS),
        endpoint(Method::POST, "/api/medschools/me/qa-limit-request", ask_limit).limit(QA_WRITES),
        endpoint(Method::GET, "/api/medschools/me/tracker", tracker).limit(READS),
    ]
}

const PROGRAMS: [&str; 4] = ["md", "md-phd", "do", "do-phd"];
/// Degree and program of each of `PROGRAMS`.
const PAIRS: [(&str, &str); 4] = [("MD", "REG"), ("MD", "PHD"), ("DO", "REG"), ("DO", "PHD")];
const CHARTED: [&str; 5] = ["INTERVIEW", "SECONDARY", "WAITLIST", "REJECTION", "ACCEPTANCE"];

/// The ones of `known` that are in `wanted`, once each, in `known`'s order.
fn normalized(known: &[&'static str], wanted: &[impl AsRef<str>]) -> Vec<String> {
    known.iter().filter(|key| wanted.iter().any(|w| w.as_ref() == **key)).map(|key| (*key).to_owned()).collect()
}

/// `programsFromLegacy`.
fn from_legacy(degree: Option<&str>, program: &str) -> Vec<String> {
    PROGRAMS
        .iter()
        .zip(PAIRS)
        .filter(|(_, (d, p))| degree.is_none_or(|degree| degree == *d) && (program == "ALL" || program == *p))
        .map(|(key, _)| (*key).to_owned())
        .collect()
}

/// `legacyOf`: the two older columns for a set.
fn legacy_of(set: &[String]) -> (&'static str, Option<&'static str>) {
    if set.is_empty() || set.len() == 4 {
        return ("ALL", None);
    }
    let pairs: Vec<(&str, &str)> =
        PROGRAMS.iter().zip(PAIRS).filter(|(key, _)| set.iter().any(|s| s == **key)).map(|(_, pair)| pair).collect();
    let degree = pairs.first().map(|(d, _)| *d).filter(|first| pairs.iter().all(|(d, _)| d == first));
    let program = pairs.first().map(|(_, p)| *p).filter(|first| pairs.iter().all(|(_, p)| p == first));
    (program.unwrap_or("ALL"), degree)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Prefs {
    programs: Vec<String>,
    program_filter: String,
    degree: Option<String>,
    home_state: Option<String>,
    chart_categories: Vec<String>,
}

async fn read_prefs(ctx: &Ctx) -> Result<Prefs, Fail> {
    let sql = r#"select "programFilter"::text, degree::text, "homeState", "chartCategories"::text[], programs
        from med_user_prefs where "userId" = $1"#;
    let Some(row) = ctx.db.one("medUserPrefs.own", sql, &[&ctx.me()?.id]).await? else {
        return Ok(Prefs {
            programs: from_legacy(None, "ALL"),
            program_filter: "ALL".to_owned(),
            degree: None,
            home_state: None,
            chart_categories: Vec::new(),
        });
    };
    let program_filter: Option<String> = row.try_get(0)?;
    let program_filter =
        program_filter.filter(|p| ["ALL", "REG", "PHD"].contains(&p.as_str())).unwrap_or_else(|| "ALL".to_owned());
    let degree: Option<String> = row.try_get(1)?;
    let degree = degree.filter(|d| matches!(d.as_str(), "MD" | "DO"));
    let home: Option<String> = row.try_get(2)?;
    let categories: Option<Vec<String>> = row.try_get(3)?;
    let stored: Option<Vec<String>> = row.try_get(4)?;
    let stored = normalized(&PROGRAMS, &stored.unwrap_or_default());
    Ok(Prefs {
        programs: if stored.is_empty() { from_legacy(degree.as_deref(), &program_filter) } else { stored },
        program_filter,
        degree,
        home_state: med::home_state(home.as_deref()).unwrap_or(None),
        chart_categories: normalized(&CHARTED, &categories.unwrap_or_default()),
    })
}

async fn prefs(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    Reply::json(&read_prefs(&ctx).await?)
}

/// `z.string().max(8).nullable()` that names a state or nothing. The inner value is the code to store.
fn home_field(value: &Json) -> Result<Option<String>, No> {
    if value.is_null() {
        return Ok(None);
    }
    med::home_state(Some(text(0..=8)(value)?))
}

struct NewPrefs {
    programs: Option<Vec<&'static str>>,
    program_filter: Option<&'static str>,
    degree: Option<&'static str>,
    home_state: Option<String>,
    chart_categories: Vec<&'static str>,
}

impl Input for NewPrefs {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields =
            object(given.body)?.only(&["programs", "programFilter", "degree", "homeState", "chartCategories"])?;
        let program = |value: &Json| one_of(&PROGRAMS)(value);
        let category = |value: &Json| one_of(&CHARTED)(value);
        Ok(NewPrefs {
            programs: fields.maybe("programs", array(1..=4, program))?,
            program_filter: fields.maybe("programFilter", one_of(&["ALL", "REG", "PHD"]))?,
            degree: fields.nullable("degree", one_of(&["MD", "DO"]))?.flatten(),
            home_state: fields.must("homeState", home_field)?,
            chart_categories: fields.must("chartCategories", array(0..=5, category))?,
        })
    }
}

async fn set_prefs(ctx: Ctx, new: NewPrefs) -> Result<Reply, Fail> {
    let chosen = new.programs.as_ref().map(|set| normalized(&PROGRAMS, set)).unwrap_or_default();
    // Every program on is no preference, stored as an empty set.
    let set = if chosen.len() == 4 { Vec::new() } else { chosen };
    let (program_filter, degree) = match new.programs {
        Some(_) => legacy_of(&set),
        None => (new.program_filter.unwrap_or("ALL"), new.degree),
    };
    let categories = normalized(&CHARTED, &new.chart_categories);
    let sql = r#"insert into med_user_prefs
            ("userId", programs, "programFilter", degree, "homeState", "chartCategories", "updatedAt")
        values ($1, $2, $3::text::"MedProgramFilter", $4::text::"MedDegree", $5, $6::text[]::"MedEventType"[], $7)
        on conflict ("userId") do update set programs = $2, "programFilter" = $3::text::"MedProgramFilter",
            degree = $4::text::"MedDegree", "homeState" = $5, "chartCategories" = $6::text[]::"MedEventType"[],
            "updatedAt" = $7"#;
    let member = &ctx.me()?.id;
    let now = At::now();
    ctx.db
        .all("medUserPrefs.save", sql, &[member, &set, &program_filter, &degree, &new.home_state, &categories, &now])
        .await?;
    Reply::json(&read_prefs(&ctx).await?)
}

// Applicant stats.

const CATEGORIES: [&str; 7] =
    ["CLINICAL", "RESEARCH", "VOLUNTEER_CLINICAL", "VOLUNTEER_NONCLINICAL", "SHADOWING", "LEADERSHIP", "TEACHING"];
const MISSIONS: [&str; 8] = [
    "research",
    "primary-care",
    "rural",
    "underserved",
    "urban",
    "global-health",
    "public-health",
    "academic-medicine",
];

#[derive(Serialize)]
struct Attempt {
    year: i32,
    month: i32,
    day: Option<i32>,
    total: Option<i32>,
    cpbs: Option<i32>,
    cars: Option<i32>,
    bbls: Option<i32>,
    psbb: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gpa {
    cumulative: Option<f64>,
    science: Option<f64>,
    postbacc: Option<f64>,
    postbacc_type: Option<String>,
    graduate: Option<f64>,
    graduate_type: Option<String>,
}

#[derive(Serialize)]
struct Activity {
    title: String,
    hours: Option<i32>,
    note: Option<String>,
}

#[derive(Serialize)]
struct Hours {
    category: &'static str,
    hours: Option<i32>,
    note: Option<String>,
    activities: Vec<Activity>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    mcat: Vec<Attempt>,
    gpa: Gpa,
    hours: Vec<Hours>,
    home_state: Option<String>,
    missions: Vec<String>,
    publications: Option<i32>,
    presentations: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatsReply {
    stats: Option<Stats>,
    onboarding: &'static str,
    home_state: Option<String>,
}

async fn read_stats(ctx: &Ctx) -> Result<Reply, Fail> {
    let member = &ctx.me()?.id;
    let own: Args<'_> = &[member];
    let sql = r#"select "gpaCumulative", "gpaScience", "gpaPostbacc", "postbaccType", "gpaGraduate", "graduateType",
            missions, publications, presentations, "onboardedAt"
        from med_applicant_profile where "userId" = $1"#;
    let home_sql = r#"select "homeState" from med_user_prefs where "userId" = $1"#;
    let (row, prefs) = tokio::try_join!(
        ctx.db.one("medApplicantProfile.own", sql, own),
        ctx.db.one("medUserPrefs.homeState", home_sql, own),
    )?;
    let home: Option<String> = prefs.map(|row| row.try_get(0)).transpose()?.flatten();
    let home_state = med::home_state(home.as_deref()).unwrap_or(None);
    let Some(row) = row else {
        return Reply::json(&StatsReply { stats: None, onboarding: "pending", home_state });
    };
    let attempts_sql = r#"select year, month, day, total, cpbs, cars, bbls, psbb
        from med_mcat_attempt where "profileId" = $1 order by position"#;
    let hours_sql = r#"select category, hours, note from med_applicant_hours where "profileId" = $1"#;
    let activities_sql = r#"select category, title, hours, note from med_applicant_activity
        where "profileId" = $1 order by position"#;
    let (attempts, hours, activities) = tokio::try_join!(
        ctx.db.all("medMcatAttempt.own", attempts_sql, own),
        ctx.db.all("medApplicantHours.own", hours_sql, own),
        ctx.db.all("medApplicantActivity.own", activities_sql, own),
    )?;
    let mcat = attempts
        .iter()
        .map(|a| {
            Ok(Attempt {
                year: a.try_get(0)?,
                month: a.try_get(1)?,
                day: a.try_get(2)?,
                total: a.try_get(3)?,
                cpbs: a.try_get(4)?,
                cars: a.try_get(5)?,
                bbls: a.try_get(6)?,
                psbb: a.try_get(7)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let mut rows = Vec::new();
    for category in CATEGORIES {
        let mut row_of = None;
        for h in &hours {
            if h.try_get::<_, &str>(0)? == category {
                row_of = Some((h.try_get::<_, Option<i32>>(1)?, h.try_get::<_, Option<String>>(2)?));
                break;
            }
        }
        let mut acts = Vec::new();
        for a in &activities {
            if a.try_get::<_, &str>(0)? == category {
                acts.push(Activity { title: a.try_get(1)?, hours: a.try_get(2)?, note: a.try_get(3)? });
            }
        }
        if row_of.is_none() && acts.is_empty() {
            continue;
        }
        let (hours, note) = row_of.unwrap_or_default();
        rows.push(Hours { category, hours, note, activities: acts });
    }
    let kind = |value: Option<String>, known: &[&str]| value.filter(|v| known.contains(&v.as_str()));
    let missions: Option<Vec<String>> = row.try_get(6)?;
    let onboarded: Option<At> = row.try_get(9)?;
    let stats = Stats {
        mcat,
        gpa: Gpa {
            cumulative: row.try_get(0)?,
            science: row.try_get(1)?,
            postbacc: row.try_get(2)?,
            postbacc_type: kind(row.try_get(3)?, &["FORMAL", "INFORMAL"]),
            graduate: row.try_get(4)?,
            graduate_type: kind(row.try_get(5)?, &["SMP", "MASTERS", "OTHER"]),
        },
        hours: rows,
        home_state: home_state.clone(),
        missions: missions.unwrap_or_default().into_iter().filter(|m| MISSIONS.contains(&m.as_str())).collect(),
        publications: row.try_get(7)?,
        presentations: row.try_get(8)?,
    };
    let onboarding = if onboarded.is_some() { "done" } else { "pending" };
    Reply::json(&StatsReply { stats: Some(stats), onboarding, home_state })
}

async fn stats(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    read_stats(&ctx).await
}

// `putStatsBody`.

struct NewAttempt {
    year: i32,
    month: i32,
    day: Option<i32>,
    total: Option<i32>,
    sections: [Option<i32>; 4],
}

struct NewActivity {
    title: String,
    hours: Option<i32>,
    note: Option<String>,
}

struct NewHours {
    category: &'static str,
    hours: Option<i32>,
    note: Option<String>,
    activities: Vec<NewActivity>,
}

#[derive(Default)]
struct NewGpa {
    cumulative: Option<f64>,
    science: Option<f64>,
    postbacc: Option<f64>,
    postbacc_type: Option<&'static str>,
    graduate: Option<f64>,
    graduate_type: Option<&'static str>,
}

struct NewStats {
    mcat: Vec<NewAttempt>,
    gpa: NewGpa,
    hours: Vec<NewHours>,
    /// Not there leaves the preference alone.
    home_state: Option<Option<String>>,
    missions: Vec<String>,
    publications: Option<i32>,
    presentations: Option<i32>,
}

/// `z.number().int().min(…).max(…)` as the column holds it.
fn int(range: std::ops::RangeInclusive<i64>) -> impl Fn(&Json) -> Result<i32, No> {
    move |value| integer(range.clone())(value).and_then(|n| i32::try_from(n).map_err(|_| No))
}

/// `.nullable().optional()` of a number that may also be missing.
fn whole_or_none(fields: Fields<'_>, name: &str, range: std::ops::RangeInclusive<i64>) -> Result<Option<i32>, No> {
    Ok(fields.nullable(name, int(range))?.flatten())
}

/// A control character other than the newline, the return and the tab.
fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}

fn note_of(fields: Fields<'_>) -> Result<Option<String>, No> {
    let note = |value| {
        let note = js::trim(text(0..=600)(value)?);
        if note.chars().count() > 300 || has_control(note) { Err(No) } else { Ok(note.to_owned()) }
    };
    Ok(fields.nullable("note", note)?.flatten().filter(|note| !note.is_empty()))
}

fn attempt(value: &Json) -> Result<NewAttempt, No> {
    let fields = object(value)?.only(&["year", "month", "day", "total", "cpbs", "cars", "bbls", "psbb"])?;
    let section = |name| whole_or_none(fields, name, 118..=132);
    let mut new = NewAttempt {
        year: fields.must("year", int(2010..=2100))?,
        month: fields.must("month", int(1..=12))?,
        day: whole_or_none(fields, "day", 1..=31)?,
        total: whole_or_none(fields, "total", 472..=528)?,
        sections: [section("cpbs")?, section("cars")?, section("bbls")?, section("psbb")?],
    };
    let (year, month) = (i64::from(new.year), i64::from(new.month));
    let next = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first = |(y, m): (i64, i64)| At::parse(&format!("{y:04}-{m:02}-01")).ok_or(No);
    let days = (first(next)?.0 - first((year, month))?.0) / js::DAY;
    if new.day.is_some_and(|day| i64::from(day) > days) {
        return Err(No);
    }
    let all = new.sections.iter().all(Option::is_some);
    let sum: i32 = new.sections.iter().flatten().sum();
    match new.total {
        None if !all => return Err(No),
        Some(total) if all && total != sum => return Err(No),
        None => new.total = Some(sum),
        Some(_) => {}
    }
    Ok(new)
}

fn activity(value: &Json) -> Result<NewActivity, No> {
    let fields = object(value)?.only(&["title", "hours", "note"])?;
    let title = fields.must("title", |value| value.as_str().map(js::trim).ok_or(No))?;
    if title.is_empty() || title.chars().count() > 80 || has_control(title) {
        return Err(No);
    }
    Ok(NewActivity {
        title: title.to_owned(),
        hours: whole_or_none(fields, "hours", 0..=20_000)?,
        note: note_of(fields)?,
    })
}

fn hours_row(value: &Json) -> Result<NewHours, No> {
    let fields = object(value)?.only(&["category", "hours", "note", "activities"])?;
    Ok(NewHours {
        category: fields.must("category", one_of(&CATEGORIES))?,
        hours: whole_or_none(fields, "hours", 0..=20_000)?,
        note: note_of(fields)?,
        activities: fields.maybe("activities", array(0..=10, activity))?.unwrap_or_default(),
    })
}

/// `gpaOk`: 0 to 4 with two decimals.
fn gpa_value(value: &Json) -> Result<f64, No> {
    let v = value.as_f64().ok_or(No)?;
    let hundredths = v * 100.0;
    let ok = v.is_finite() && (0.0..=4.0).contains(&v) && ((hundredths + 0.5).floor() - hundredths).abs() < 1e-6;
    if ok { Ok(v) } else { Err(No) }
}

fn gpa(value: &Json) -> Result<NewGpa, No> {
    let fields =
        object(value)?.only(&["cumulative", "science", "postbacc", "postbaccType", "graduate", "graduateType"])?;
    let number = |name| fields.nullable(name, gpa_value).map(Option::flatten);
    Ok(NewGpa {
        cumulative: number("cumulative")?,
        science: number("science")?,
        postbacc: number("postbacc")?,
        postbacc_type: fields.nullable("postbaccType", one_of(&["FORMAL", "INFORMAL"]))?.flatten(),
        graduate: number("graduate")?,
        graduate_type: fields.nullable("graduateType", one_of(&["SMP", "MASTERS", "OTHER"]))?.flatten(),
    })
}

impl Input for NewStats {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&[
            "mcat",
            "gpa",
            "hours",
            "homeState",
            "missions",
            "publications",
            "presentations",
        ])?;
        let hours = fields.maybe("hours", array(0..=CATEGORIES.len(), hours_row))?.unwrap_or_default();
        let twice = hours.iter().enumerate().any(|(i, h)| hours[..i].iter().any(|o| o.category == h.category));
        if twice || hours.iter().map(|h| h.activities.len()).sum::<usize>() > 40 {
            return Err(Invalid::Body);
        }
        let mission = |value: &Json| one_of(&MISSIONS)(value);
        let mut missions: Vec<String> = Vec::new();
        for m in fields.maybe("missions", array(0..=MISSIONS.len(), mission))?.unwrap_or_default() {
            if !missions.iter().any(|known| known == m) {
                missions.push(m.to_owned());
            }
        }
        Ok(NewStats {
            mcat: fields.maybe("mcat", array(0..=8, attempt))?.unwrap_or_default(),
            gpa: fields.maybe("gpa", gpa)?.unwrap_or_default(),
            hours,
            home_state: fields.maybe("homeState", home_field)?,
            missions,
            publications: whole_or_none(fields, "publications", 0..=500)?,
            presentations: whole_or_none(fields, "presentations", 0..=500)?,
        })
    }
}

/// The member's lock over their stats.
async fn locked(ctx: &Ctx) -> Result<(Tx, String), Fail> {
    let member = ctx.me()?.id.clone();
    let tx = ctx.db.begin().await?;
    med::lock(&tx, &format!("med-stats:{member}")).await?;
    Ok((tx, member))
}

async fn set_stats(ctx: Ctx, new: NewStats) -> Result<Reply, Fail> {
    let (tx, member) = locked(&ctx).await?;
    let now = At::now();
    let g = &new.gpa;
    // `onboardedAt` is when they first saved or skipped, and stays.
    let sql = r#"insert into med_applicant_profile ("userId", "gpaCumulative", "gpaScience", "gpaPostbacc",
            "postbaccType", "gpaGraduate", "graduateType", missions, publications, presentations, "onboardedAt",
            "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $11)
        on conflict ("userId") do update set "gpaCumulative" = $2, "gpaScience" = $3, "gpaPostbacc" = $4,
            "postbaccType" = $5, "gpaGraduate" = $6, "graduateType" = $7, missions = $8, publications = $9,
            presentations = $10, "onboardedAt" = coalesce(med_applicant_profile."onboardedAt", $11),
            "updatedAt" = $11"#;
    tx.all(
        "medApplicantProfile.save",
        sql,
        &[
            &member,
            &g.cumulative,
            &g.science,
            &g.postbacc,
            &g.postbacc_type,
            &g.graduate,
            &g.graduate_type,
            &new.missions,
            &new.publications,
            &new.presentations,
            &now,
        ],
    )
    .await?;
    for (name, sql) in [
        ("medMcatAttempt.clear", r#"delete from med_mcat_attempt where "profileId" = $1"#),
        ("medApplicantHours.clear", r#"delete from med_applicant_hours where "profileId" = $1"#),
        ("medApplicantActivity.clear", r#"delete from med_applicant_activity where "profileId" = $1"#),
    ] {
        tx.all(name, sql, &[&member]).await?;
    }
    for (position, a) in new.mcat.iter().enumerate() {
        let sql = r#"insert into med_mcat_attempt
                (id, "profileId", year, month, day, total, cpbs, cars, bbls, psbb, position)
            values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)"#;
        let [cpbs, cars, bbls, psbb] = a.sections;
        let position = position as i32;
        tx.all(
            "medMcatAttempt.create",
            sql,
            &[&cuid(), &member, &a.year, &a.month, &a.day, &a.total, &cpbs, &cars, &bbls, &psbb, &position],
        )
        .await?;
    }
    for h in new.hours.iter().filter(|h| h.hours.is_some() || h.note.is_some()) {
        let sql = r#"insert into med_applicant_hours (id, "profileId", category, hours, note)
            values ($1, $2, $3, $4, $5)"#;
        tx.all("medApplicantHours.create", sql, &[&cuid(), &member, &h.category, &h.hours, &h.note]).await?;
    }
    let mut position = 0;
    for h in &new.hours {
        for a in &h.activities {
            let sql = r#"insert into med_applicant_activity (id, "profileId", category, title, hours, note, position)
                values ($1, $2, $3, $4, $5, $6, $7)"#;
            tx.all(
                "medApplicantActivity.create",
                sql,
                &[&cuid(), &member, &h.category, &a.title, &a.hours, &a.note, &position],
            )
            .await?;
            position += 1;
        }
    }
    if let Some(home) = &new.home_state {
        let sql = r#"insert into med_user_prefs ("userId", "homeState", "updatedAt") values ($1, $2, $3)
            on conflict ("userId") do update set "homeState" = $2, "updatedAt" = $3"#;
        tx.all("medUserPrefs.homeState.save", sql, &[&member, home, &At::now()]).await?;
    }
    tx.commit().await?;
    read_stats(&ctx).await
}

/// Every figure goes; that the step was seen stays.
async fn clear_stats(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (tx, member) = locked(&ctx).await?;
    let sql = r#"delete from med_applicant_profile where "userId" = $1"#;
    tx.all("medApplicantProfile.delete", sql, &[&member]).await?;
    let sql = r#"insert into med_applicant_profile ("userId", "onboardedAt", "updatedAt") values ($1, $2, $2)"#;
    tx.all("medApplicantProfile.create", sql, &[&member, &At::now()]).await?;
    tx.commit().await?;
    read_stats(&ctx).await
}

struct Skipped;

impl Input for Skipped {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        object(given.body)?.only(&["state"])?.must("state", one_of(&["skipped"]))?;
        Ok(Skipped)
    }
}

async fn skip_onboarding(ctx: Ctx, _: Skipped) -> Result<Reply, Fail> {
    let (tx, member) = locked(&ctx).await?;
    let sql = r#"insert into med_applicant_profile ("userId", "onboardedAt", "updatedAt") values ($1, $2, $2)
        on conflict ("userId") do update set
            "onboardedAt" = coalesce(med_applicant_profile."onboardedAt", $2), "updatedAt" = $2"#;
    tx.all("medApplicantProfile.skip", sql, &[&member, &At::now()]).await?;
    tx.commit().await?;
    read_stats(&ctx).await
}

// The request for more questions a day.

const COOLDOWN_DAYS: i64 = 30;

/// `resolveQaTier`: whoever cannot be found out about is the lower tier.
pub(super) async fn question_tier(ctx: &Ctx) -> Result<&'static str, Fail> {
    let user = ctx.me()?;
    if user.is_admin {
        return Ok("admin");
    }
    if entitle::tier(ctx, &user.id).await.is_ok_and(|tier| tier != Tier::Free) {
        return Ok("member");
    }
    let sql = r#"select id from med_qa_limit_request where "userId" = $1 and status = 'APPROVED' limit 1"#;
    let grant = ctx.db.one("medQaLimitRequest.approved", sql, &[&user.id]).await;
    Ok(if matches!(grant, Ok(Some(_))) { "approved" } else { "free" })
}

/// Nothing asked, or nothing to ask. Its fields are in the order of `noRequest`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Nothing {
    state: &'static str,
    tier: &'static str,
    requested_at: Option<At>,
    decided_at: Option<At>,
    admin_note: &'static str,
    reapply_on: Option<At>,
}

/// A request and what became of it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    tier: &'static str,
    requested_at: At,
    decided_at: Option<At>,
    admin_note: String,
    state: &'static str,
    reapply_on: Option<At>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum LimitState {
    Nothing(Nothing),
    Request(Request),
}

impl LimitState {
    fn state(&self) -> &'static str {
        match self {
            LimitState::Nothing(n) => n.state,
            LimitState::Request(r) => r.state,
        }
    }
}

async fn limit_state(ctx: &Ctx, now: At) -> Result<LimitState, Fail> {
    let tier = question_tier(ctx).await?;
    let nothing = |state| {
        LimitState::Nothing(Nothing {
            state,
            tier,
            requested_at: None,
            decided_at: None,
            admin_note: "",
            reapply_on: None,
        })
    };
    if matches!(tier, "admin" | "member") {
        return Ok(nothing("not-needed"));
    }
    let sql = r#"select status::text, "createdAt", "decidedAt", "adminNote", "revokedAt", "revokeNote"
        from med_qa_limit_request where "userId" = $1 order by "createdAt" desc limit 1"#;
    let Some(row) = ctx.db.one("medQaLimitRequest.latest", sql, &[&ctx.me()?.id]).await? else {
        return Ok(nothing("none"));
    };
    let status: String = row.try_get(0)?;
    let requested_at: At = row.try_get(1)?;
    let mut decided_at: Option<At> = row.try_get(2)?;
    let mut admin_note: String = row.try_get(3)?;
    // A revoke is its own event, and it is what the member is shown.
    if status == "REVOKED" {
        decided_at = row.try_get::<_, Option<At>>(4)?.or(decided_at);
        admin_note = row.try_get(5)?;
    }
    let request = |state, reapply_on| {
        Ok(LimitState::Request(Request { tier, requested_at, decided_at, admin_note, state, reapply_on }))
    };
    match status.as_str() {
        "PENDING" => request("pending", None),
        "APPROVED" => request("approved", None),
        _ => {
            let reapply = decided_at.unwrap_or(requested_at).plus(COOLDOWN_DAYS * js::DAY);
            if reapply <= now { Ok(nothing("none")) } else { request("declined", Some(reapply)) }
        }
    }
}

async fn limit_request(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    Reply::json(&limit_state(&ctx, At::now()).await?)
}

struct LimitNote(String);

impl Input for LimitNote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let note = |value| {
            let note = value_text(value)?;
            // `clip` shortens it once more, as `length` counts.
            if js::points(note) > 500 || has_control(note) { Err(No) } else { Ok(js::stored(js::trim(note), 500)) }
        };
        Ok(LimitNote(object(given.body)?.maybe("note", note)?.unwrap_or_default()))
    }
}

fn value_text(value: &Json) -> Result<&str, No> {
    value.as_str().map(js::trim).ok_or(No)
}

async fn ask_limit(ctx: Ctx, note: LimitNote) -> Result<Reply, Fail> {
    let now = At::now();
    let pending = || Fail::thrown(409, "MEDSCHOOLS_QA_LIMIT_PENDING", "You already have a request waiting for review");
    match limit_state(&ctx, now).await?.state() {
        "not-needed" | "approved" => {
            let text = "Your account already has a higher limit than a request can give";
            return Err(Fail::thrown(409, "MEDSCHOOLS_QA_LIMIT_NOT_NEEDED", text));
        }
        "pending" => return Err(pending()),
        "declined" => {
            let text = "A recent request was declined. You can ask again after the date shown on the page";
            return Err(Fail::thrown(409, "MEDSCHOOLS_QA_LIMIT_WAIT", text));
        }
        _ => {}
    }
    // One waiting request is also a unique index, so two sent at once end as one row.
    let sql = r#"insert into med_qa_limit_request (id, "userId", note) values ($1, $2, $3)"#;
    let made = ctx.db.all("medQaLimitRequest.create", sql, &[&cuid(), &ctx.me()?.id, &note.0]).await;
    match made {
        Err(failed) if failed.is_unique_violation() => Err(pending()),
        Err(failed) => Err(failed),
        Ok(_) => Reply::json(&limit_state(&ctx, now).await?),
    }
}

// The tracker, read.

struct Cycle(Option<i64>);

impl Input for Cycle {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.only(&["cycle"])?;
        Ok(Cycle(given.query.integer("cycle", 2000..=2100)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct School {
    pub(super) slug: String,
    pub(super) name: String,
    pub(super) short_name: String,
    pub(super) degree: String,
    pub(super) state: String,
    pub(super) active: bool,
}

#[derive(Serialize)]
pub(super) struct Milestone {
    pub(super) r#type: String,
    pub(super) date: String,
}

#[derive(Serialize)]
pub(super) struct Application {
    pub(super) id: String,
    pub(super) school: School,
    pub(super) program: String,
    pub(super) notes: Option<String>,
    pub(super) milestones: Vec<Milestone>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrackerCycle {
    pub(super) cycle_year: i32,
    pub(super) home_state: Option<String>,
    pub(super) share_anonymously: bool,
    pub(super) applications: Vec<Application>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tracker {
    pub(super) sharing_available: bool,
    pub(super) cycles: Vec<i32>,
    pub(super) cycle: Option<TrackerCycle>,
}

/// `shareSecret() !== null`.
pub(super) fn sharing_available() -> bool {
    std::env::var("MEDSCHOOLS_DEDUPE_SECRET").is_ok_and(|secret| js::len(&secret) >= 16)
}

async fn applications(ctx: &Ctx, cycle: &str) -> Result<Vec<Application>, Fail> {
    // By the school's name as `localeCompare` sorts it, then the program.
    let sql = r#"select a.id, a.program::text, a.notes, s.slug, s.name, s."shortName", s.degree::text, s.state,
            s.active
        from med_tracker_application a join med_school s on s.id = a."schoolId"
        where a."cycleId" = $1 order by s.name collate "en-x-icu", a.program::text collate "en-x-icu", a.id"#;
    let rows = ctx.db.all("medTrackerApplication.ofCycle", sql, &[&cycle]).await?;
    let mut apps = rows
        .iter()
        .map(|row| {
            Ok(Application {
                id: row.try_get(0)?,
                program: row.try_get(1)?,
                notes: row.try_get(2)?,
                school: School {
                    slug: row.try_get(3)?,
                    name: row.try_get(4)?,
                    short_name: row.try_get(5)?,
                    degree: row.try_get(6)?,
                    state: row.try_get(7)?,
                    active: row.try_get(8)?,
                },
                milestones: Vec::new(),
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids: Vec<String> = apps.iter().map(|app| app.id.clone()).collect();
    // By day, and on one day in the order the tracker shows the types (`MILESTONE_TYPES`), which is not the enum's.
    let sql = r#"select "applicationId", type::text, to_char(date, 'YYYY-MM-DD') from med_tracker_milestone
        where "applicationId" = any($1) order by date, array_position(array['SUBMITTED','COMPLETE','SECONDARY',
        'SECONDARY_SUBMITTED','INTERVIEW','WAITLIST','REJECTION','ACCEPTANCE','MATRICULATED','WITHDRAWN','HOLD'],
        type::text)"#;
    for row in ctx.db.all("medTrackerMilestone.ofApplications", sql, &[&ids]).await? {
        let app: String = row.try_get(0)?;
        let milestone = Milestone { r#type: row.try_get(1)?, date: row.try_get(2)? };
        if let Some(app) = apps.iter_mut().find(|known| known.id == app) {
            app.milestones.push(milestone);
        }
    }
    Ok(apps)
}

/// `getTracker`: the years the member has, newest first, and the one asked for, or the newest.
pub(super) async fn read_tracker(ctx: &Ctx, asked: Option<i64>) -> Result<(Vec<i32>, Option<TrackerCycle>), Fail> {
    let member = &ctx.me()?.id;
    let sql = r#"select "cycleYear", id, "homeState", "shareAnonymously" from med_tracker_cycle
        where "userId" = $1 order by "cycleYear" desc"#;
    let rows = ctx.db.all("medTrackerCycle.ofMember", sql, &[member]).await?;
    let cycles = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<i32>, _>>()?;
    let year = asked.or_else(|| cycles.first().map(|year| i64::from(*year)));
    let cycle = match cycles.iter().position(|known| Some(i64::from(*known)) == year) {
        Some(at) => {
            let row = &rows[at];
            let id: String = row.try_get(1)?;
            Some(TrackerCycle {
                cycle_year: row.try_get(0)?,
                home_state: row.try_get(2)?,
                share_anonymously: row.try_get(3)?,
                applications: applications(ctx, &id).await?,
            })
        }
        None => None,
    };
    Ok((cycles, cycle))
}

async fn tracker(ctx: Ctx, Cycle(asked): Cycle) -> Result<Reply, Fail> {
    let (cycles, cycle) = read_tracker(&ctx, asked).await?;
    Reply::json(&Tracker { sharing_available: sharing_available(), cycles, cycle })
}
