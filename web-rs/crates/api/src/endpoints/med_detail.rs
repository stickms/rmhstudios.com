//! One school's page as anybody reads it: the school itself (`getSchool` of `read.server.ts`), its facts
//! (`school-facts.server.ts`) and the times its results arrive (`getReleaseTimes`). Nobody is asked who they are. A
//! figure about some of the members is shown only with three of them or more.

use std::collections::{BTreeMap, HashMap, HashSet};

use http::Method;
use serde::Serialize;

use super::med_public::{self, MINUTE, SLOW};
use super::med_release::{self, Estimate, Group};
use crate::db::Args;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::READ;
use crate::reply::Reply;

/// `K_FLOOR`.
const K: i32 = 3;
const DEEP: Cached = Cached::public(600).shared(3600).stale(86400);

pub fn endpoints() -> Vec<Endpoint> {
    let public = |endpoint: Endpoint, cached| endpoint.for_whom(Who::Unasked).limit(READ).cached(cached);
    vec![
        public(endpoint(Method::GET, "/api/medschools/schools/$slug", school), MINUTE),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/facts", facts), DEEP),
        public(endpoint(Method::GET, "/api/medschools/schools/$slug/release-times", release_times), SLOW),
    ]
}

// The school.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct School {
    slug: String,
    name: String,
    short_name: String,
    degree: String,
    city: String,
    state: String,
    website: Option<String>,
    admissions_url: Option<String>,
    mdphd_url: Option<String>,
    interview_format: Option<String>,
    interview_type: Option<String>,
}

#[derive(Serialize)]
struct Accounted {
    counted: i64,
    of: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SourceLink {
    source: &'static str,
    name: &'static str,
    href: String,
    scope: &'static str,
    cycle_year: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stat {
    source: String,
    program: Option<String>,
    cycle_year: i32,
    residence: String,
    gpa_median: Option<f64>,
    gpa_low: Option<f64>,
    gpa_high: Option<f64>,
    mcat_median: Option<i32>,
    mcat_low: Option<i32>,
    mcat_high: Option<i32>,
    interview_to_acceptance_pct: Option<f64>,
    application_to_interview_pct: Option<f64>,
    application_count: Option<i32>,
    interview_count: Option<i32>,
    admitted_count: Option<i32>,
    research_hours: Option<f64>,
    clinical_hours: Option<f64>,
    non_clinical_hours: Option<f64>,
    all_cycles: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Split {
    in_state: i32,
    out_of_state: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    source: String,
    format: Option<String>,
    file_type: Option<String>,
    avg_difficulty: Option<f64>,
    avg_stress: Option<f64>,
    avg_impression: Option<f64>,
    interview_count: Option<i32>,
    interview_style: Option<String>,
    interview_length: Option<String>,
    split: Option<Split>,
    feedback_positive: Vec<Option<String>>,
    feedback_negative: Vec<Option<String>>,
    feedback_before: Vec<Option<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Question {
    text: String,
    source: String,
    votes: Option<i32>,
    cycle_year: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    school: School,
    cycle_year: i64,
    programs_with_data: Vec<String>,
    accounted: Option<Accounted>,
    links: Vec<SourceLink>,
    stats: Vec<Stat>,
    profiles: Vec<Profile>,
    questions: Vec<Question>,
}

/// `parseSummaryKey`: `summary:<code>/<slug>`.
pub(super) fn summary_key(key: &str) -> Option<(&str, &str)> {
    let (code, slug) = key.strip_prefix("summary:")?.split_once('/')?;
    (!code.is_empty() && !slug.is_empty() && !slug.contains('/')).then_some((code, slug))
}

/// `buildSourceLinks`: CycleTrack's page and SDN's summary of each name the school has, then its threads. Admit's
/// school pages are not linked.
async fn source_links(ctx: &Ctx, school: &str) -> Result<Vec<SourceLink>, Fail> {
    let alias_sql = r#"select source::text, "sourceKey" from med_school_alias where "schoolId" = $1"#;
    let thread_sql = r#"select "threadId", slug, "cycleYear", archive from med_sdn_thread where "schoolId" = $1"#;
    let own: Args<'_> = &[&school];
    let (aliases, threads) = tokio::try_join!(
        ctx.db.all("medSchoolAlias.ofSchool", alias_sql, own),
        ctx.db.all("medSdnThread.ofSchool", thread_sql, own),
    )?;
    let mut links = Vec::new();
    for row in &aliases {
        let source: &str = row.try_get(0)?;
        let key: &str = row.try_get(1)?;
        if source == "CYCLETRACK" {
            links.push(SourceLink {
                source: "CYCLETRACK",
                name: "CycleTrack",
                href: format!("https://cycletrack.org/explorer/school/{}", js::encode_component(key)),
                scope: "school",
                cycle_year: None,
            });
        } else if source == "SDN"
            && let Some((code, slug)) = summary_key(key)
        {
            links.push(SourceLink {
                source: "SDN",
                name: "Student Doctor Network",
                href: format!(
                    "https://www.studentdoctor.net/schools-database/medical-school/interview-feedback/summary/{code}/{slug}"
                ),
                scope: "summary",
                cycle_year: None,
            });
        }
    }
    let mut listed = Vec::new();
    for row in &threads {
        let id: i32 = row.try_get(0)?;
        let slug: String = row.try_get(1)?;
        let cycle: i32 = row.try_get(2)?;
        let archive: bool = row.try_get(3)?;
        listed.push((cycle, archive, id, slug));
    }
    listed.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    links.extend(listed.into_iter().map(|(cycle, _, id, slug)| SourceLink {
        source: "SDN",
        name: "Student Doctor Network",
        href: format!("https://forums.studentdoctor.net/threads/{slug}.{id}/"),
        scope: "thread",
        cycle_year: Some(cycle),
    }));
    Ok(links)
}

/// The school's figures: ADMIT's newest of each program and residence, others of this cycle. An in-state or
/// out-of-state row, and any of RMH's, stands only on three contributors.
async fn stats(ctx: &Ctx, school: &str, cycle: i32) -> Result<Vec<Stat>, Fail> {
    let sql = r#"select source::text, program::text, "cycleYear", residence::text, "gpaMedian", "gpaLow", "gpaHigh",
            "mcatMedian", "mcatLow", "mcatHigh", "interviewToAcceptancePct", "applicationToInterviewPct",
            "applicationCount", "interviewCount", "admittedCount", "researchHours", "clinicalHours",
            "nonClinicalHours", contributors
        from med_school_stats where "schoolId" = $1 and ("cycleYear" = $2 or source = 'ADMIT')
        order by "cycleYear" desc"#;
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for row in ctx.db.all("medSchoolStats.ofSchool", sql, &[&school, &cycle]).await? {
        let source: String = row.try_get(0)?;
        let program: Option<String> = row.try_get(1)?;
        let cycle_year: i32 = row.try_get(2)?;
        let residence: String = row.try_get(3)?;
        if source == "ADMIT" {
            if !seen.insert((program.clone(), residence.clone())) {
                continue;
            }
        } else if cycle_year != cycle {
            continue;
        }
        let guarded = residence != "GLOBAL" || source == "RMH";
        let contributors: Option<i32> = row.try_get(18)?;
        if guarded && contributors.is_none_or(|n| n < K) {
            continue;
        }
        out.push(Stat {
            all_cycles: source == "ADMIT",
            source,
            program,
            cycle_year,
            residence,
            gpa_median: row.try_get(4)?,
            gpa_low: row.try_get(5)?,
            gpa_high: row.try_get(6)?,
            mcat_median: row.try_get(7)?,
            mcat_low: row.try_get(8)?,
            mcat_high: row.try_get(9)?,
            interview_to_acceptance_pct: row.try_get(10)?,
            application_to_interview_pct: row.try_get(11)?,
            application_count: row.try_get(12)?,
            interview_count: row.try_get(13)?,
            admitted_count: row.try_get(14)?,
            research_hours: row.try_get(15)?,
            clinical_hours: row.try_get(16)?,
            non_clinical_hours: row.try_get(17)?,
        });
    }
    Ok(out)
}

async fn profiles(ctx: &Ctx, school: &str) -> Result<Vec<Profile>, Fail> {
    let sql = r#"select source::text, format, "fileType", "avgDifficulty", "avgStress", "avgImpression",
            "interviewCount", "interviewStyle", "interviewLength", "inStateCount", "outOfStateCount",
            coalesce("feedbackPositive", '{}'), coalesce("feedbackNegative", '{}'), coalesce("feedbackBefore", '{}')
        from med_interview_profile where "schoolId" = $1"#;
    let first_ten = |mut list: Vec<Option<String>>| {
        list.truncate(10);
        list
    };
    let mut out = Vec::new();
    for row in ctx.db.all("medInterviewProfile.ofSchool", sql, &[&school]).await? {
        let in_state: Option<i32> = row.try_get(9)?;
        let out_of_state: Option<i32> = row.try_get(10)?;
        // Both halves have to reach the floor, whatever the total.
        let split = match (in_state, out_of_state) {
            (Some(in_state), Some(out_of_state)) if in_state >= K && out_of_state >= K => {
                Some(Split { in_state, out_of_state })
            }
            _ => None,
        };
        out.push(Profile {
            source: row.try_get(0)?,
            format: row.try_get(1)?,
            file_type: row.try_get(2)?,
            avg_difficulty: row.try_get(3)?,
            avg_stress: row.try_get(4)?,
            avg_impression: row.try_get(5)?,
            interview_count: row.try_get(6)?,
            interview_style: row.try_get(7)?,
            interview_length: row.try_get(8)?,
            split,
            feedback_positive: first_ten(row.try_get(11)?),
            feedback_negative: first_ten(row.try_get(12)?),
            feedback_before: first_ten(row.try_get(13)?),
        });
    }
    Ok(out)
}

async fn questions(ctx: &Ctx, school: &str) -> Result<Vec<Question>, Fail> {
    let sql = r#"select text, source::text, votes, "cycleYear" from med_interview_question where "schoolId" = $1
        order by votes desc nulls last, "updatedAt" desc, id limit 100"#;
    let rows = ctx.db.all("medInterviewQuestion.ofSchool", sql, &[&school]).await?;
    rows.iter()
        .map(|row| {
            Ok(Question {
                text: row.try_get(0)?,
                source: row.try_get(1)?,
                votes: row.try_get(2)?,
                cycle_year: row.try_get(3)?,
            })
        })
        .collect()
}

/// The programs that have a count this cycle, by the rows that may be shown: the first row of each, in the order the
/// table gives them, which is what `distinct` asks of the database in Node.
async fn programs_with_data(ctx: &Ctx, school: &str, cycle: i32, now: At) -> Result<Vec<String>, Fail> {
    let shown = format!(r#"c."schoolId" = $1 and c."cycleYear" = $2 and {}"#, med_public::floor("$3"));
    let sql = format!(
        r#"select c.program::text from med_cycle_count c
        where {shown} and c.id in (select k.id from
            (select c.id, row_number() over (partition by c.program order by c.id) as n
                from med_cycle_count c where {shown}) as k
            where k.n = 1)"#
    );
    let rows = ctx.db.all("medCycleCount.programs", &sql, &[&school, &cycle, &med_public::day(now)]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/// Admit's own interview total beside the dated events held.
async fn accounted(ctx: &Ctx, school: &str, cycle: i32) -> Result<Option<Accounted>, Fail> {
    let total_sql = r#"select interviews from med_admit_cycle_total
        where "schoolId" = $1 and "cycleYear" = $2 and interviews > 0 limit 1"#;
    let count_sql = r#"select count(*) from med_cycle_event
        where "schoolId" = $1 and "cycleYear" = $2 and source = 'ADMIT' and "eventType" = 'INTERVIEW'"#;
    let of: Args<'_> = &[&school, &cycle];
    let (total, counted) = tokio::try_join!(
        ctx.db.one("medAdmitCycleTotal.one", total_sql, of),
        ctx.db.one("medCycleEvent.countAdmit", count_sql, of),
    )?;
    let counted: i64 = counted.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    let total: Option<i32> = total.map(|row| row.try_get(0)).transpose()?;
    Ok(total.map(|total| Accounted { counted, of: i64::from(total).max(counted) }))
}

async fn school(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(found) = med_public::find_school(&ctx).await? else { return med_public::not_found() };
    let id = found.id.as_str();
    let now = At::now();
    let cycle_year = med_public::site_cycle(&ctx, now, None).await?;
    let cycle = med_public::cycle_arg(cycle_year)?;
    let sql = r#"select slug, name, "shortName", degree::text, city, state, website, "interviewFormat",
            "interviewType"
        from med_school where id = $1"#;
    let by_id: Args<'_> = &[&id];
    let (row, links, stats, profiles, questions, programs_with_data, accounted) = tokio::try_join!(
        ctx.db.one("medSchool.detail", sql, by_id),
        source_links(&ctx, id),
        stats(&ctx, id, cycle),
        profiles(&ctx, id),
        questions(&ctx, id),
        programs_with_data(&ctx, id, cycle, now),
        accounted(&ctx, id, cycle),
    )?;
    let Some(row) = row else { return med_public::not_found() };
    let slug: String = row.try_get(0)?;
    let own = ctx.build.med.links.get(&slug).cloned().unwrap_or_default();
    let website: Option<String> = row.try_get(6)?;
    let school = School {
        name: row.try_get(1)?,
        short_name: row.try_get(2)?,
        degree: row.try_get(3)?,
        city: row.try_get(4)?,
        state: row.try_get(5)?,
        website: website.or(own.website_url),
        admissions_url: own.admissions_url,
        mdphd_url: own.mdphd_url,
        interview_format: row.try_get(7)?,
        interview_type: row.try_get(8)?,
        slug,
    };
    Reply::json(&Detail { school, cycle_year, programs_with_data, accounted, links, stats, profiles, questions })
}

// The facts.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fact {
    kind: String,
    report_id: Option<i32>,
    report: String,
    cycle_year: i32,
    value: Option<String>,
    printed: Option<String>,
    num: Option<f64>,
    note: Option<String>,
    source_url: String,
    source_label: String,
    checked_on: String,
    page: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhdProgram {
    exists: bool,
    name: Option<String>,
    source: &'static str,
    source_url: String,
    checked_on: String,
}

#[derive(Serialize)]
struct Phase {
    phase: String,
    years: Option<f64>,
    label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    pattern: Option<String>,
    total_years: Option<f64>,
    phases: Vec<Phase>,
    evidence: String,
    source_url: String,
    checked_on: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mstp {
    listed: bool,
    grant: Option<String>,
    fiscal_year: Option<f64>,
    source_url: String,
    checked_on: String,
}

#[derive(Serialize)]
struct Mdphd {
    program: PhdProgram,
    timeline: Option<Timeline>,
    mstp: Option<Mstp>,
}

#[derive(Serialize)]
struct Figure {
    kind: String,
    program: String,
    value: String,
    num: Option<f64>,
    qualifier: Option<String>,
    evidence: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Class {
    label: String,
    entering_year: Option<i32>,
    url: String,
    checked_on: String,
    stats: Vec<Figure>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    page_url: String,
    facts: Vec<Fact>,
    mdphd: Option<Mdphd>,
    classes: Vec<Class>,
}

fn text_of(value: Option<&Json>, key: &str) -> Option<String> {
    value.and_then(|json| json.get(key)).and_then(Json::as_str).map(str::to_owned)
}

async fn report_facts(ctx: &Ctx, school: &str) -> Result<Vec<Fact>, Fail> {
    let sql = r#"select kind, source::text, "reportId", "cycleYear", "valueText", "valueNum", "valueJson", note,
            "sourceUrl", "sourceLabel", to_char("checkedOn", 'YYYY-MM-DD'), page
        from med_school_fact where "schoolId" = $1 and program = 'REG' and source <> 'SCHOOL_PROFILE'"#;
    let med = &ctx.build.med;
    let mut facts = Vec::new();
    for row in ctx.db.all("medSchoolFact.reports", sql, &[&school]).await? {
        let kind: String = row.try_get(0)?;
        let source: &str = row.try_get(1)?;
        let report_id: Option<i32> = row.try_get(2)?;
        let shown = match source {
            "ADMIT" => med.curriculum_kinds.contains(&kind),
            "AAMC_MSAR_REPORT" => med.fact_kinds.contains(&kind) && report_id.is_some(),
            _ => false,
        };
        if !shown {
            continue;
        }
        let json: Option<Json> = row.try_get(6)?;
        let report = report_id.and_then(|id| med.msar_reports.get(&id.to_string()).cloned()).unwrap_or_default();
        facts.push(Fact {
            kind,
            report_id,
            report,
            cycle_year: row.try_get(3)?,
            value: row.try_get(4)?,
            printed: text_of(json.as_ref(), "text"),
            num: row.try_get(5)?,
            note: row.try_get(7)?,
            source_url: row.try_get(8)?,
            source_label: row.try_get(9)?,
            checked_on: row.try_get(10)?,
            page: row.try_get(11)?,
        });
    }
    let order: Vec<&String> = med.fact_kinds.iter().chain(&med.curriculum_kinds).collect();
    facts.sort_by_key(|fact| order.iter().position(|kind| **kind == fact.kind));
    Ok(facts)
}

struct PhdRow {
    kind: String,
    source: String,
    value_text: Option<String>,
    value_num: Option<f64>,
    value_json: Option<Json>,
    note: Option<String>,
    source_url: String,
    checked_on: String,
}

/// Only the phases the import wrote.
fn phases(json: Option<&Json>) -> Vec<Phase> {
    let list = json.and_then(|json| json.get("phases")).and_then(Json::as_array).unwrap_or_default();
    list.iter()
        .filter_map(|p| {
            let phase = p.get("phase").and_then(Json::as_str)?;
            let label = p.get("label").and_then(Json::as_str)?;
            if !["preclinical", "research", "clinical", "other"].contains(&phase) {
                return None;
            }
            let years = p.get("years").and_then(Json::as_f64).filter(|years| years.is_finite());
            Some(Phase { phase: phase.to_owned(), years, label: label.to_owned() })
        })
        .collect()
}

/// `mdphdOf`: nothing without a program row; a school without a program has no timeline and no grant.
async fn mdphd(ctx: &Ctx, school: &str) -> Result<Option<Mdphd>, Fail> {
    let sql = r#"select kind, source::text, "valueText", "valueNum", "valueJson", note, "sourceUrl",
            to_char("checkedOn", 'YYYY-MM-DD')
        from med_school_fact where "schoolId" = $1 and program = 'PHD' and "cycleYear" = 0
            and kind in ('MDPHD_PROGRAM', 'MDPHD_TIMELINE', 'MSTP_T32') and source in ('SCHOOL_PAGE', 'NIH_REPORTER')"#;
    let mut rows = Vec::new();
    for row in ctx.db.all("medSchoolFact.mdphd", sql, &[&school]).await? {
        rows.push(PhdRow {
            kind: row.try_get(0)?,
            source: row.try_get(1)?,
            value_text: row.try_get(2)?,
            value_num: row.try_get(3)?,
            value_json: row.try_get(4)?,
            note: row.try_get(5)?,
            source_url: row.try_get(6)?,
            checked_on: row.try_get(7)?,
        });
    }
    let is = |row: &PhdRow, texts: [&str; 2]| row.value_text.as_deref().is_some_and(|value| texts.contains(&value));
    let Some(program) = rows.iter().find(|r| r.kind == "MDPHD_PROGRAM" && is(r, ["YES", "NO"])) else {
        return Ok(None);
    };
    let exists = program.value_text.as_deref() == Some("YES");
    let mut out = Mdphd {
        program: PhdProgram {
            exists,
            name: text_of(program.value_json.as_ref(), "name").filter(|_| exists),
            source: if program.source == "NIH_REPORTER" { "NIH_REPORTER" } else { "SCHOOL_PAGE" },
            source_url: program.source_url.clone(),
            checked_on: program.checked_on.clone(),
        },
        timeline: None,
        mstp: None,
    };
    if !exists {
        return Ok(Some(out));
    }
    let timeline = rows.iter().find(|r| r.kind == "MDPHD_TIMELINE" && r.source == "SCHOOL_PAGE");
    out.timeline = timeline.and_then(|t| {
        let evidence = t.note.clone().filter(|note| !note.is_empty())?;
        Some(Timeline {
            pattern: t.value_text.clone(),
            total_years: t.value_num,
            phases: phases(t.value_json.as_ref()),
            evidence,
            source_url: t.source_url.clone(),
            checked_on: t.checked_on.clone(),
        })
    });
    let grant = rows.iter().find(|r| r.kind == "MSTP_T32" && r.source == "NIH_REPORTER");
    out.mstp = grant.filter(|m| is(m, ["LISTED", "NOT_LISTED"])).map(|m| {
        let listed = m.value_text.as_deref() == Some("LISTED");
        Mstp {
            listed,
            grant: text_of(m.value_json.as_ref(), "grant").filter(|_| listed),
            fiscal_year: m.value_num.filter(|_| listed),
            source_url: m.source_url.clone(),
            checked_on: m.checked_on.clone(),
        }
    });
    Ok(Some(out))
}

/// `profileKindOf`: `PROFILE_<KIND>`, or `PROFILE_<KIND>#<n>` with `n` from 2 to 99.
fn profile_kind<'a>(stored: &'a str, known: &[String]) -> Option<&'a str> {
    let rest = stored.strip_prefix("PROFILE_")?;
    let kind = match rest.split_once('#') {
        Some((kind, n)) => {
            let digits = n.bytes().all(|b| b.is_ascii_digit()) && !n.starts_with('0');
            if !(digits && (1..=2).contains(&n.len()) && n != "1") {
                return None;
            }
            kind
        }
        None => rest,
    };
    known.iter().any(|k| k == kind).then_some(kind)
}

/// `classProfilesOf`: one entry for each entering class, the newest first and an undated one before them all.
async fn classes(ctx: &Ctx, school: &str) -> Result<Vec<Class>, Fail> {
    let sql = r#"select kind, program::text, "cycleYear", "valueText", "valueNum", "valueJson", "sourceUrl",
            to_char("checkedOn", 'YYYY-MM-DD')
        from med_school_fact where "schoolId" = $1 and source = 'SCHOOL_PROFILE' and kind like 'PROFILE\_%'"#;
    // By the class, the undated one (0) as the newest.
    let mut by_cycle: BTreeMap<i64, (Class, Vec<f64>)> = BTreeMap::new();
    for row in ctx.db.all("medSchoolFact.profiles", sql, &[&school]).await? {
        let stored: String = row.try_get(0)?;
        let program: String = row.try_get(1)?;
        let cycle: i32 = row.try_get(2)?;
        let json: Option<Json> = row.try_get(5)?;
        let text = |key: &str| text_of(json.as_ref(), key).filter(|v| !v.is_empty());
        let value_text: Option<String> = row.try_get(3)?;
        let value = text("text").or_else(|| value_text.filter(|v| !v.is_empty()));
        let (Some(kind), Some(value), Some(label), Some(evidence)) =
            (profile_kind(&stored, &ctx.build.med.profile_kinds), value, text("label"), text("evidence"))
        else {
            continue;
        };
        if program != "REG" && program != "PHD" {
            continue;
        }
        let checked_on: String = row.try_get(7)?;
        let rank = if cycle == 0 { i64::MAX } else { i64::from(cycle) };
        let url: String = row.try_get(6)?;
        let (class, orders) = by_cycle.entry(rank).or_insert_with(|| {
            let entering_year = (cycle != 0).then_some(cycle);
            let class = Class { label, entering_year, url, checked_on: checked_on.clone(), stats: Vec::new() };
            (class, Vec::new())
        });
        let order = json.as_ref().and_then(|j| j.get("order")).and_then(Json::as_f64);
        // `Number.MAX_SAFE_INTEGER`.
        let order = order.unwrap_or(9_007_199_254_740_991.0);
        let at = orders.iter().position(|o| *o > order).unwrap_or(orders.len());
        let num: Option<f64> = row.try_get(4)?;
        let figure = Figure { kind: kind.to_owned(), program, value, num, qualifier: text("qualifier"), evidence };
        class.stats.insert(at, figure);
        orders.insert(at, order);
        if checked_on > class.checked_on {
            class.checked_on = checked_on;
        }
    }
    Ok(by_cycle.into_values().rev().map(|(class, _)| class).collect())
}

async fn facts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(found) = med_public::find_school(&ctx).await? else { return med_public::not_found() };
    let id = found.id.as_str();
    let (facts, mdphd, classes) = tokio::try_join!(report_facts(&ctx, id), mdphd(&ctx, id), classes(&ctx, id))?;
    Reply::json(&Facts { page_url: ctx.build.med.msar_page_url.clone(), facts, mdphd, classes })
}

// Favourite times.

const RELEASE_TYPES: [&str; 6] = ["INTERVIEW", "SECONDARY", "ACCEPTANCE", "WAITLIST", "REJECTION", "HOLD"];
/// The cycles pooled: the current one and the two before it.
const RELEASE_CYCLES: i64 = 3;

struct ReleaseQuery(&'static str);

impl Input for ReleaseQuery {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(ReleaseQuery(given.query.one_of("program", &["ALL", "REG", "PHD"])?.unwrap_or("ALL")))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OfType {
    event_type: &'static str,
    #[serde(flatten)]
    estimate: Estimate,
}

#[derive(Serialize)]
struct ReleaseTimes {
    program: &'static str,
    zone: String,
    cycles: Vec<i64>,
    types: Vec<OfType>,
}

/// `releaseZoneOf`.
fn zone_of(ctx: &Ctx, state: &str, city: &str) -> String {
    // Texas Tech El Paso keeps Mountain time; the rest of Texas is Central.
    if state == "TX" && js::trim(city).to_lowercase() == "el paso" {
        return "America/Denver".to_owned();
    }
    let zone = ctx.build.med.state_zones.get(&state.to_uppercase());
    zone.cloned().unwrap_or_else(|| "America/New_York".to_owned())
}

async fn release_times(ctx: Ctx, ReleaseQuery(program): ReleaseQuery) -> Result<Reply, Fail> {
    let Some(found) = med_public::find_school(&ctx).await? else { return med_public::not_found() };
    let zone = zone_of(&ctx, &found.state, &found.city);
    let newest = med_public::site_cycle(&ctx, At::now(), None).await?;
    let oldest = med_public::cycle_arg(newest - (RELEASE_CYCLES - 1))?;
    let newest_arg = med_public::cycle_arg(newest)?;
    let programs = med_public::programs_of(Some(program));
    let every = program == "ALL";
    let types: Vec<String> = RELEASE_TYPES.iter().map(|t| (*t).to_owned()).collect();
    let sql = r#"select "eventType"::text,
            to_char(("occurredAt" at time zone 'UTC') at time zone $2::text, 'YYYY-MM-DD'),
            (extract(hour from ("occurredAt" at time zone 'UTC') at time zone $2::text) * 60
                + extract(minute from ("occurredAt" at time zone 'UTC') at time zone $2::text))::int,
            count(*)::int
        from med_cycle_event
        where "schoolId" = $1 and "eventType"::text = any($3)
            and source in ('ADMIT', 'SDN') and "cycleYear" between $4 and $5
            and ("program" is null and $6 or "program"::text = any($7)) and "occurredAt"::time <> time '00:00:00'
        group by 1, 2, 3"#;
    let mut by_type: HashMap<String, Vec<Group>> = HashMap::new();
    let rows = ctx
        .db
        .all("medCycleEvent.releaseTimes", sql, &[&found.id, &zone, &types, &oldest, &newest_arg, &every, &programs])
        .await?;
    for row in &rows {
        let group = Group {
            day: row.try_get(1)?,
            minute: i64::from(row.try_get::<_, i32>(2)?),
            n: i64::from(row.try_get::<_, i32>(3)?),
        };
        by_type.entry(row.try_get(0)?).or_default().push(group);
    }
    let types = RELEASE_TYPES
        .iter()
        .map(|event_type| {
            let groups = by_type.get(*event_type).map(Vec::as_slice).unwrap_or_default();
            OfType { event_type, estimate: med_release::estimate(groups) }
        })
        .collect();
    let cycles = (0..RELEASE_CYCLES).map(|i| newest - i).collect();
    Reply::json(&ReleaseTimes { program, zone, cycles, types })
}
