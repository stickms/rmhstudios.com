//! RMHLadder's answer bank, saved searches, referral board and interview reports (`lib/rmhladder/api`,
//! `community.server.ts`). Offers and a member's own jobs are in `rmhladder_offers.rs`, what is read of them all in
//! `rmhladder_reads.rs`.
//!
//! What stays with Node: asking for a referral and answering such a request, which both tell somebody; the resumes,
//! whose files are in object storage and are read by a model; the preparation sheet, which asks a model; and the three
//! routes without a wrapper's limits (events, import), which count in Node's own memory.

use http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{self, Reply};
use crate::valid::{Fields, No, array, boolean, integer, object, one_of, text, trimmed};

const HOUR: u64 = 3_600_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmhladder/answers", answers).limit(READ),
        endpoint(Method::PUT, "/api/rmhladder/answers", save_answers).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhladder/answers", delete_answers).limit(WRITE),
        endpoint(Method::GET, "/api/rmhladder/searches", searches),
        endpoint(Method::POST, "/api/rmhladder/searches", save_search).empty_body(),
        endpoint(Method::DELETE, "/api/rmhladder/searches", delete_search),
        endpoint(Method::GET, "/api/rmhladder/interview-reports", reports).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::POST, "/api/rmhladder/interview-reports", report).limit(Limit::new(
            "ladder-interview-report",
            5.0,
            HOUR,
        )),
        endpoint(Method::GET, "/api/rmhladder/referrals", board).limit(READ),
        endpoint(Method::POST, "/api/rmhladder/referrals", offer_referrals).limit(Limit::new(
            "ladder-referral-offer",
            5.0,
            HOUR,
        )),
        endpoint(Method::DELETE, "/api/rmhladder/referrals/$id", close_offer).limit(WRITE),
    ]
}

/// `normalizeCompanyName`.
pub fn company_name(name: &str) -> String {
    const SUFFIXES: &[&str] = &[
        "incorporated",
        "inc",
        "llc",
        "llp",
        "lp",
        "ltd",
        "plc",
        "corp",
        "corporation",
        "company",
        "co",
        "group",
        "holdings",
        "partners",
        "management",
    ];
    let lower: String = name.to_lowercase().chars().filter(|c| *c != '\'').collect();
    let plain = |c: char| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' };
    let cleaned: String = lower.chars().map(plain).collect();
    let words: Vec<&str> = cleaned.split(' ').filter(|word| !word.is_empty()).collect();
    let mut kept = Vec::new();
    let mut at = 0;
    while at < words.len() {
        if words[at] == "capital" && words.get(at + 1) == Some(&"markets") {
            at += 1;
        } else if !SUFFIXES.contains(&words[at]) {
            kept.push(words[at]);
        }
        at += 1;
    }
    // "Partners Group" would strip to nothing: then the form before.
    if kept.is_empty() { words.join(" ") } else { kept.join(" ") }
}

#[derive(Serialize)]
struct Deleted {
    ok: bool,
}

fn not_found(text: &str) -> Fail {
    Reply::error(404, text).into()
}

/* ------------------------------------------------------------- answer bank */

#[derive(Serialize, Deserialize)]
struct Essay {
    question: String,
    answer: String,
}

#[derive(Serialize)]
struct Story {
    title: String,
    situation: String,
    task: String,
    action: String,
    result: String,
}

fn essay(value: &Json) -> Result<Essay, No> {
    let fields = object(value)?;
    Ok(Essay {
        question: fields.must("question", trimmed(1..=200))?.to_owned(),
        answer: fields.must("answer", trimmed(1..=4000))?.to_owned(),
    })
}

fn story(value: &Json) -> Result<Story, No> {
    let fields = object(value)?;
    let part = |name| Ok::<_, No>(fields.maybe(name, trimmed(0..=1200))?.unwrap_or_default().to_owned());
    Ok(Story {
        title: fields.must("title", trimmed(1..=120))?.to_owned(),
        situation: part("situation")?,
        task: part("task")?,
        action: part("action")?,
        result: part("result")?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bank {
    work_authorization: Option<String>,
    needs_sponsorship: Option<bool>,
    notice_period: Option<String>,
    salary_expectation: Option<String>,
    location_preference: Option<String>,
    linkedin_url: Option<String>,
    portfolio_url: Option<String>,
    essays: Vec<Essay>,
    stories: Vec<Story>,
}

#[derive(Serialize)]
struct Answers {
    answers: Bank,
}

const BANK: &str = r#""workAuthorization", "needsSponsorship", "noticePeriod", "salaryExpectation", "locationPreference",
    "linkedinUrl", "portfolioUrl", essays, stories"#;

fn bank(row: &Row) -> Result<Bank, Fail> {
    let essays: Json = row.try_get(7)?;
    let stories: Json = row.try_get(8)?;
    Ok(Bank {
        work_authorization: row.try_get(0)?,
        needs_sponsorship: row.try_get(1)?,
        notice_period: row.try_get(2)?,
        salary_expectation: row.try_get(3)?,
        location_preference: row.try_get(4)?,
        linkedin_url: row.try_get(5)?,
        portfolio_url: row.try_get(6)?,
        // One bad row costs that row, not the whole bank.
        essays: essays.as_array().unwrap_or_default().iter().filter_map(|row| essay(row).ok()).take(20).collect(),
        stories: stories.as_array().unwrap_or_default().iter().filter_map(|row| story(row).ok()).take(20).collect(),
    })
}

async fn answers(ctx: Ctx, (): ()) -> Result<reply::Json<Answers>, Fail> {
    let sql = format!(r#"select {BANK} from ladder_answer_bank where "userId" = $1"#);
    let row = ctx.db.one("ladderAnswerBank.find", &sql, &[&ctx.me()?.id]).await?;
    let answers = match row {
        Some(row) => bank(&row)?,
        None => Bank {
            work_authorization: None,
            needs_sponsorship: None,
            notice_period: None,
            salary_expectation: None,
            location_preference: None,
            linkedin_url: None,
            portfolio_url: None,
            essays: Vec::new(),
            stories: Vec::new(),
        },
    };
    Ok(reply::Json(Answers { answers }))
}

struct NewBank(Bank);

/// A string or `null`, trimmed, and `null` when nothing is left.
fn blank_to_null(value: &Json) -> Result<Option<&str>, No> {
    let text = match value {
        Json::Null => "",
        other => js::trim(other.as_str().ok_or(No)?),
    };
    Ok(Some(text).filter(|text| !text.is_empty()))
}

fn short(fields: Fields<'_>, name: &str, most: usize) -> Result<Option<String>, No> {
    let value = blank_to_null(fields.get(name).ok_or(No)?)?;
    if value.is_some_and(|value| js::len(value) > most) {
        return Err(No);
    }
    Ok(value.map(str::to_owned))
}

/// `httpUrl(300)` of Zod: an address the URL parser takes, without the tabs and newlines it drops, that begins with
/// `http://` or `https://`.
fn address(fields: Fields<'_>, name: &str) -> Result<Option<String>, No> {
    let Some(value) = blank_to_null(fields.get(name).ok_or(No)?)? else { return Ok(None) };
    if js::len(value) > 300 {
        return Err(No);
    }
    url::Url::parse(value).map_err(|_| No)?;
    let value = value.replace(['\t', '\n', '\r'], "");
    let start = value.to_ascii_lowercase();
    if start.starts_with("http://") || start.starts_with("https://") { Ok(Some(value)) } else { Err(No) }
}

impl Input for NewBank {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let sponsorship = match fields.get("needsSponsorship") {
            Some(Json::Null) => None,
            Some(value) => Some(boolean(value)?),
            None => return Err(Invalid::Body),
        };
        Ok(NewBank(Bank {
            work_authorization: short(fields, "workAuthorization", 120)?,
            needs_sponsorship: sponsorship,
            notice_period: short(fields, "noticePeriod", 60)?,
            salary_expectation: short(fields, "salaryExpectation", 60)?,
            location_preference: short(fields, "locationPreference", 120)?,
            linkedin_url: address(fields, "linkedinUrl")?,
            portfolio_url: address(fields, "portfolioUrl")?,
            essays: fields.must("essays", array(0..=20, essay))?,
            stories: fields.must("stories", array(0..=20, story))?,
        }))
    }
}

fn jsonb<T: Serialize>(value: &T) -> Result<Json, Fail> {
    Json::parse(&js::stringify(value)?).ok_or_else(|| Fail::broke("not JSON"))
}

async fn save_answers(ctx: Ctx, NewBank(new): NewBank) -> Result<reply::Json<Answers>, Fail> {
    let (essays, stories) = (jsonb(&new.essays)?, jsonb(&new.stories)?);
    let sql = format!(
        r#"insert into ladder_answer_bank ("userId", {BANK}, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        on conflict ("userId") do update set "workAuthorization" = excluded."workAuthorization",
            "needsSponsorship" = excluded."needsSponsorship", "noticePeriod" = excluded."noticePeriod",
            "salaryExpectation" = excluded."salaryExpectation", "locationPreference" = excluded."locationPreference",
            "linkedinUrl" = excluded."linkedinUrl", "portfolioUrl" = excluded."portfolioUrl",
            essays = excluded.essays, stories = excluded.stories, "updatedAt" = excluded."updatedAt"
        returning {BANK}"#
    );
    let args: [&dyn crate::db::Arg; 11] = [
        &ctx.me()?.id,
        &new.work_authorization,
        &new.needs_sponsorship,
        &new.notice_period,
        &new.salary_expectation,
        &new.location_preference,
        &new.linkedin_url,
        &new.portfolio_url,
        &essays,
        &stories,
        &At::now(),
    ];
    let row = ctx.db.one("ladderAnswerBank.save", &sql, &args).await?;
    let row = row.ok_or_else(|| Fail::broke("the answers were not written"))?;
    Ok(reply::Json(Answers { answers: bank(&row)? }))
}

async fn delete_answers(ctx: Ctx, (): ()) -> Result<reply::Json<Deleted>, Fail> {
    let sql = r#"delete from ladder_answer_bank where "userId" = $1"#;
    ctx.db.all("ladderAnswerBank.delete", sql, &[&ctx.me()?.id]).await?;
    Ok(reply::Json(Deleted { ok: true }))
}

/* ---------------------------------------------------------- saved searches */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    user_id: String,
    name: String,
    filters: Json,
    alerts_on: bool,
    created_at: At,
    updated_at: At,
}

const SEARCH: &str = r#"id, "userId", name, filters, "alertsOn", "createdAt", "updatedAt""#;

fn search(row: &Row) -> Result<Search, Fail> {
    Ok(Search {
        id: row.try_get(0)?,
        user_id: row.try_get(1)?,
        name: row.try_get(2)?,
        filters: row.try_get(3)?,
        alerts_on: row.try_get(4)?,
        created_at: row.try_get(5)?,
        updated_at: row.try_get(6)?,
    })
}

async fn searches(ctx: Ctx, (): ()) -> Result<reply::Json<Vec<Search>>, Fail> {
    let sql = format!(r#"select {SEARCH} from ladder_saved_search where "userId" = $1 order by "updatedAt" desc"#);
    let rows = ctx.db.all("ladderSavedSearch.own", &sql, &[&ctx.me()?.id]).await?;
    Ok(reply::Json(rows.iter().map(search).collect::<Result<_, _>>()?))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Filters<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    q: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cities: Option<Vec<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    program_types: Option<Vec<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sort: Option<&'a str>,
}

const PRESETS: &[&str] = &["new", "finance", "consulting", "tech", "expiring", "remote"];
const PROGRAMS: &[&str] = &[
    "internship",
    "summer_analyst",
    "summer_associate",
    "analyst_program",
    "rotational_program",
    "new_grad",
    "leadership_development",
    "entry_level",
    "mba",
    "other",
];

fn filters(value: &Json) -> Result<Vec<u8>, No> {
    let fields = object(value)?;
    let filters = Filters {
        preset: fields.maybe("preset", one_of(PRESETS))?,
        q: fields.maybe("q", text(0..=200))?,
        cities: fields.maybe("cities", array(0..=50, |city| text(0..=100)(city)))?,
        program_types: fields.maybe("programTypes", array(0..=10, |kind| one_of(PROGRAMS)(kind)))?,
        sort: fields.maybe("sort", one_of(&["relevance", "posted", "deadline"]))?,
    };
    js::stringify(&filters).map_err(|_| No)
}

struct NewSearch {
    id: Option<String>,
    name: String,
    filters: Json,
    alerts_on: bool,
}

/// `invalid`: its own words.
fn said(text: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, text)))
}

impl Input for NewSearch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let read = || {
            let fields = object(given.body)?;
            Ok::<_, No>(NewSearch {
                id: fields.maybe("id", text(1..=100))?.map(str::to_owned),
                name: fields.must("name", trimmed(1..=100))?.to_owned(),
                filters: Json::parse(&fields.must("filters", filters)?).ok_or(No)?,
                alerts_on: fields.maybe("alertsOn", boolean)?.unwrap_or(true),
            })
        };
        read().map_err(|_| said("Invalid saved search"))
    }
}

/// `ladderUserPrefs.upsert` with nothing to change: a row when there is none.
pub async fn ensure_prefs(ctx: &Ctx, user: &str) -> Result<(), Fail> {
    let sql = r#"insert into ladder_user_prefs (id, "userId") values ($1, $2) on conflict ("userId") do nothing"#;
    ctx.db.all("ladderUserPrefs.ensure", sql, &[&crate::id::cuid(), &user]).await?;
    Ok(())
}

async fn save_search(ctx: Ctx, new: NewSearch) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    ensure_prefs(&ctx, me).await?;
    let now = At::now();
    let (sql, status) = match &new.id {
        Some(_) => (
            format!(
                r#"update ladder_saved_search set name = $3, filters = $4, "alertsOn" = $5, "updatedAt" = $6
                where id = $1 and "userId" = $2 returning {SEARCH}"#
            ),
            StatusCode::OK,
        ),
        None => (
            format!(
                r#"insert into ladder_saved_search (id, "userId", name, filters, "alertsOn", "updatedAt", "createdAt")
                values ($1, $2, $3, $4, $5, $6, $6) returning {SEARCH}"#
            ),
            StatusCode::CREATED,
        ),
    };
    let id = new.id.unwrap_or_else(crate::id::cuid);
    let args: [&dyn crate::db::Arg; 6] = [&id, me, &new.name, &new.filters, &new.alerts_on, &now];
    let row = ctx.db.one("ladderSavedSearch.save", &sql, &args).await?.ok_or_else(|| not_found("Not found"))?;
    Ok(Reply::json(&search(&row)?)?.status(status))
}

struct Which(String);

impl Input for Which {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = given.query.last("id").filter(|id| !id.is_empty());
        id.map(|id| Which(id.to_owned())).ok_or_else(|| said("Missing id"))
    }
}

async fn delete_search(ctx: Ctx, Which(id): Which) -> Result<reply::Json<Deleted>, Fail> {
    let sql = r#"delete from ladder_saved_search where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("ladderSavedSearch.delete", sql, &[&id, &ctx.me()?.id]).await?.is_empty() {
        return Err(not_found("Not found"));
    }
    Ok(reply::Json(Deleted { ok: true }))
}

/* ------------------------------------------------------- interview reports */

struct Company(String);

impl Input for Company {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("companyId", 1..=64)?.map(|id| Company(id.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    role_title: String,
    rounds: i32,
    question_types: Vec<String>,
    outcome: String,
    difficulty: i32,
    body: Option<String>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reports {
    reports: Vec<Report>,
    count: i64,
    avg_difficulty: Option<f64>,
}

/// Reports hang from catalogue companies only: a member's own company has none, and none is ever listed for it.
const VISIBLE: &str = r#"from ladder_interview_report r join ladder_company c on c.id = r."companyId"
    where r."companyId" = $1 and r.status = 'visible' and c."ownerId" is null"#;

async fn reports(ctx: Ctx, Company(company): Company) -> Result<reply::Json<Reports>, Fail> {
    let list = format!(
        r#"select r.id, r."roleTitle", r.rounds, coalesce(r."questionTypes", '{{}}'), r.outcome, r.difficulty, r.body,
        r."createdAt" {VISIBLE} order by r."createdAt" desc, r.id limit 20"#
    );
    let sums = format!("select count(*), avg(r.difficulty)::float8 {VISIBLE}");
    let args: [&dyn crate::db::Arg; 1] = [&company];
    let (rows, sum) = tokio::try_join!(
        ctx.db.all("ladderInterviewReport.visible", &list, &args),
        ctx.db.one("ladderInterviewReport.aggregate", &sums, &args),
    )?;
    let sum = sum.ok_or_else(|| Fail::broke("no sum"))?;
    let average: Option<f64> = sum.try_get(1)?;
    let reports = rows.iter().map(|row| {
        Ok(Report {
            id: row.try_get(0)?,
            role_title: row.try_get(1)?,
            rounds: row.try_get(2)?,
            question_types: row.try_get(3)?,
            outcome: row.try_get(4)?,
            difficulty: row.try_get(5)?,
            body: row.try_get(6)?,
            created_at: row.try_get(7)?,
        })
    });
    Ok(reply::Json(Reports {
        reports: reports.collect::<Result<_, Fail>>()?,
        count: sum.try_get(0)?,
        avg_difficulty: average.map(|average| (average * 10.0 + 0.5).floor() / 10.0),
    }))
}

struct NewReport {
    company: String,
    role: String,
    rounds: i32,
    kinds: Vec<String>,
    outcome: &'static str,
    difficulty: i32,
    body: Option<String>,
}

const QUESTIONS: &[&str] =
    &["behavioral", "technical", "coding", "case", "brainteaser", "fit", "presentation", "other"];

impl Input for NewReport {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewReport {
            company: fields.must("companyId", text(1..=64))?.to_owned(),
            role: fields.must("roleTitle", trimmed(2..=120))?.to_owned(),
            rounds: fields.must("rounds", integer(1..=10))? as i32,
            kinds: fields.must("questionTypes", array(1..=8, |kind| one_of(QUESTIONS)(kind).map(str::to_owned)))?,
            outcome: fields.must("outcome", one_of(&["offer", "rejected", "withdrew", "pending"]))?,
            difficulty: fields.must("difficulty", integer(1..=5))? as i32,
            body: fields.maybe("body", trimmed(0..=2000))?.filter(|body| !body.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

fn created(id: String) -> Result<Reply, Fail> {
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

async fn report(ctx: Ctx, new: NewReport) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // An own company ("a job found elsewhere") is not one anybody can report on: it is not found.
    let sql = r#"select id from ladder_company where id = $1 and "ownerId" is null limit 1"#;
    if ctx.db.one("ladderCompany.catalogue", sql, &[&new.company]).await?.is_none() {
        return Err(not_found("Company not found."));
    }
    let sql = r#"select count(*) from ladder_interview_report where "userId" = $1 and "companyId" = $2"#;
    let mine = ctx.db.one("ladderInterviewReport.count", sql, &[me, &new.company]).await?;
    let mine: i64 = mine.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if mine >= 3 {
        let text = "You can share up to 3 interview reports per company.";
        return Err(Reply::error(409, text).into());
    }
    let id = crate::id::cuid();
    let sql = r#"insert into ladder_interview_report
        (id, "userId", "companyId", "roleTitle", rounds, "questionTypes", outcome, difficulty, body, "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#;
    let args: [&dyn crate::db::Arg; 10] = [
        &id,
        me,
        &new.company,
        &new.role,
        &new.rounds,
        &new.kinds,
        &new.outcome,
        &new.difficulty,
        &new.body,
        &At::now(),
    ];
    ctx.db.all("ladderInterviewReport.create", sql, &args).await?;
    created(id)
}

/* ---------------------------------------------------------- referral board */

/// `q`, trimmed.
struct Asked(Option<String>);

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Asked(given.query.trimmed("q", 0..=120)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Member {
    id: String,
    name: Option<String>,
    image: Option<String>,
    username: Option<String>,
}

/// `resolveUser`, of the columns `WHO` selects.
const WHO: &str = r#"u.id, coalesce(p."displayName", u.name), coalesce(p."customImage", u.image), u.username"#;

fn who(row: &Row, from: usize) -> Result<Member, Fail> {
    Ok(Member {
        id: row.try_get(from)?,
        name: row.try_get(from + 1)?,
        image: row.try_get(from + 2)?,
        username: row.try_get(from + 3)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    id: String,
    company_name: String,
    roles: String,
    note: Option<String>,
    spots_left: i64,
    created_at: At,
    referrer: Member,
    my_request: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Own {
    id: String,
    company_name: String,
    roles: String,
    capacity: i32,
    status: String,
    requests: Vec<Asking>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Asking {
    id: String,
    pitch: String,
    status: String,
    created_at: At,
    applicant: Member,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sent {
    id: String,
    status: String,
    company_name: String,
    roles: String,
    referrer: Member,
}

#[derive(Serialize)]
struct Board {
    offers: Vec<Open>,
    mine: Vec<Own>,
    sent: Vec<Sent>,
}

async fn board(ctx: Ctx, Asked(q): Asked) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let company = q.as_deref().map(company_name).unwrap_or_default();
    let mut offers = Sql::new(&format!(
        r#"select o.id, o."companyName", o.roles, o.note, o.capacity, o."createdAt",
            (select count(*) from ladder_referral_request r where r."offerId" = o.id and r.status = 'accepted'), {WHO}
        from ladder_referral_offer o join "user" u on u.id = o."userId" left join user_profile p on p."userId" = u.id
        where o.status = 'open' and o."userId" <> "#
    ));
    let not_mine = offers.arg(me.clone());
    offers.push(&not_mine);
    if !company.is_empty() {
        let like = offers.arg(format!("%{company}%"));
        offers.push(&format!(r#" and o."normalizedCompany" like {like}"#));
    }
    offers.push(r#" order by o."createdAt" desc, o.id limit 30"#);
    let requested = r#"select "offerId", status from ladder_referral_request where "applicantId" = $1"#;
    let mine = r#"select id, "companyName", roles, capacity, status from ladder_referral_offer where "userId" = $1
        order by "createdAt" desc, id limit 20"#;
    let asked = format!(
        r#"select r."offerId", r.id, r.pitch, r.status, r."createdAt", {WHO}
        from (select *, row_number() over (partition by "offerId" order by "createdAt") as nth
              from ladder_referral_request where status in ('pending', 'accepted')) r
        join ladder_referral_offer o on o.id = r."offerId" join "user" u on u.id = r."applicantId"
        left join user_profile p on p."userId" = u.id
        where o."userId" = $1 and r.nth <= 50 order by r."createdAt""#
    );
    let sent = format!(
        r#"select r.id, r.status, o."companyName", o.roles, {WHO} from ladder_referral_request r
        join ladder_referral_offer o on o.id = r."offerId" join "user" u on u.id = o."userId"
        left join user_profile p on p."userId" = u.id
        where r."applicantId" = $1 order by r."createdAt" desc, r.id limit 30"#
    );
    let args: [&dyn crate::db::Arg; 1] = [me];
    let (offers, requested, mine, asked, sent) = tokio::try_join!(
        offers.all(&ctx.db, "ladderReferralOffer.open"),
        ctx.db.all("ladderReferralRequest.mine", requested, &args),
        ctx.db.all("ladderReferralOffer.own", mine, &args),
        ctx.db.all("ladderReferralRequest.onMine", &asked, &args),
        ctx.db.all("ladderReferralRequest.sent", &sent, &args),
    )?;

    let offers = offers.iter().map(|row| {
        let id: String = row.try_get(0)?;
        let mut my_request = None;
        for asked in &requested {
            if asked.try_get::<_, &str>(0)? == id {
                my_request = Some(asked.try_get(1)?);
                break;
            }
        }
        let (capacity, taken): (i32, i64) = (row.try_get(4)?, row.try_get(6)?);
        Ok(Open {
            id,
            company_name: row.try_get(1)?,
            roles: row.try_get(2)?,
            note: row.try_get(3)?,
            spots_left: (i64::from(capacity) - taken).max(0),
            created_at: row.try_get(5)?,
            referrer: who(row, 7)?,
            my_request,
        })
    });
    let mine = mine.iter().map(|row| {
        let id: String = row.try_get(0)?;
        let mut requests = Vec::new();
        for asking in &asked {
            if asking.try_get::<_, &str>(0)? == id {
                requests.push(Asking {
                    id: asking.try_get(1)?,
                    pitch: asking.try_get(2)?,
                    status: asking.try_get(3)?,
                    created_at: asking.try_get(4)?,
                    applicant: who(asking, 5)?,
                });
            }
        }
        Ok(Own {
            id,
            company_name: row.try_get(1)?,
            roles: row.try_get(2)?,
            capacity: row.try_get(3)?,
            status: row.try_get(4)?,
            requests,
        })
    });
    let sent = sent.iter().map(|row| {
        Ok(Sent {
            id: row.try_get(0)?,
            status: row.try_get(1)?,
            company_name: row.try_get(2)?,
            roles: row.try_get(3)?,
            referrer: who(row, 4)?,
        })
    });
    let board = Board {
        offers: offers.collect::<Result<_, Fail>>()?,
        mine: mine.collect::<Result<_, Fail>>()?,
        sent: sent.collect::<Result<_, Fail>>()?,
    };
    Ok(Reply::json(&board)?.header(http::header::CACHE_CONTROL, "private, no-store"))
}

struct NewOffer {
    company: String,
    roles: String,
    note: Option<String>,
    capacity: i32,
}

impl Input for NewOffer {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewOffer {
            company: fields.must("companyName", trimmed(2..=120))?.to_owned(),
            roles: fields.must("roles", trimmed(2..=200))?.to_owned(),
            note: fields.maybe("note", trimmed(0..=500))?.filter(|note| !note.is_empty()).map(str::to_owned),
            capacity: fields.must("capacity", integer(1..=10))? as i32,
        })
    }
}

async fn offer_referrals(ctx: Ctx, new: NewOffer) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select count(*) from ladder_referral_offer where "userId" = $1 and status = 'open'"#;
    let open = ctx.db.one("ladderReferralOffer.count", sql, &[me]).await?;
    let open: i64 = open.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if open >= 3 {
        return Err(Reply::error(409, "You can have 3 open offers at a time. Close one first.").into());
    }
    let id = crate::id::cuid();
    let normalized = company_name(&new.company);
    let sql = r#"insert into ladder_referral_offer
        (id, "userId", "companyName", "normalizedCompany", roles, note, capacity, "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let args: [&dyn crate::db::Arg; 8] =
        [&id, me, &new.company, &js::head(&normalized, 120), &new.roles, &new.note, &new.capacity, &At::now()];
    ctx.db.all("ladderReferralOffer.create", sql, &args).await?;
    created(id)
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn close_offer(ctx: Ctx, (): ()) -> Result<reply::Json<Success>, Fail> {
    let sql = r#"update ladder_referral_offer set status = 'closed' where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("ladderReferralOffer.close", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Err(not_found("Offer not found."));
    }
    Ok(reply::Json(Success { success: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // What `normalizeCompanyName` gives for the same.
    #[test]
    fn a_company_is_named_as_node_names_it() {
        for (name, known) in [
            ("Goldman Sachs & Co. LLC", "goldman sachs"),
            ("Partners Group", "partners group"),
            ("RBC Capital Markets, Inc.", "rbc"),
            ("McKinsey's  Co-op", "mckinseys op"),
            ("Éé 株", ""),
        ] {
            assert_eq!(company_name(name), known, "{name}");
        }
    }
}
