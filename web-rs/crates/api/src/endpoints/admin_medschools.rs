//! The admin desk of RMH Med Schools (`features/medschools/api`): the names the scrapers could not match, the captured
//! profiles, and the Q&A limit requests. Correcting a school's prompts parses them, and stays Node's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::admin_desk_ops::audit;
use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/medschools/alias-misses", alias_misses).for_whom(Who::Admin).limit(READ),
        endpoint(Method::POST, "/api/admin/medschools/alias-misses/ignore", ignore).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/admin/medschools/alias-misses/map", map).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/admin/medschools/person-profiles", profiles).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/medschools/person-profiles/$hash", profile).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/admin/medschools/qa-limit-requests", limit_requests).for_whom(Who::Admin),
        endpoint(Method::POST, "/api/admin/medschools/qa-limit-requests", decide).for_whom(Who::Admin).limit(DECIDING),
    ]
}

#[derive(Serialize)]
struct Misses {
    misses: Vec<Miss>,
    schools: Vec<School>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Miss {
    id: String,
    source: String,
    source_key: String,
    seen_count: i32,
    first_seen_at: At,
    last_seen_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct School {
    id: String,
    name: String,
    short_name: String,
    state: String,
    degree: String,
}

async fn alias_misses(ctx: Ctx, (): ()) -> Result<Json<Misses>, Fail> {
    let sql = r#"select id, source::text, "sourceKey", "seenCount", "firstSeenAt", "lastSeenAt"
        from med_school_alias_miss where "resolvedSchoolId" is null and not ignored order by "seenCount" desc, id"#;
    let mut misses = Vec::new();
    for row in &ctx.db.all("medSchoolAliasMiss.open", sql, &[]).await? {
        misses.push(Miss {
            id: row.try_get(0)?,
            source: row.try_get(1)?,
            source_key: row.try_get(2)?,
            seen_count: row.try_get(3)?,
            first_seen_at: row.try_get(4)?,
            last_seen_at: row.try_get(5)?,
        });
    }
    let sql = r#"select id, name, "shortName", state, degree::text from med_school where active
        order by name collate "en-x-icu", name, id"#;
    let mut schools = Vec::new();
    for row in &ctx.db.all("medSchool.active", sql, &[]).await? {
        schools.push(School {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            short_name: row.try_get(2)?,
            state: row.try_get(3)?,
            degree: row.try_get(4)?,
        });
    }
    Ok(Json(Misses { misses, schools }))
}

fn refused(status: u16, code: &str, message: &str) -> Reply {
    Reply::code(status, code, message)
}

struct Named(String);

impl Input for Named {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Named(object(given.body)?.must("missId", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn ignore(ctx: Ctx, Named(miss): Named) -> Result<Reply, Fail> {
    let sql = "update med_school_alias_miss set ignored = true where id = $1 returning id";
    if ctx.db.all("medSchoolAliasMiss.ignore", sql, &[&miss]).await?.is_empty() {
        return Ok(refused(404, "MISS_NOT_FOUND", "alias miss not found"));
    }
    Reply::json(&Done { ok: true })
}

struct Mapping {
    miss: String,
    school: String,
}

impl Input for Mapping {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Mapping {
            miss: fields.must("missId", text(1..=64))?.to_owned(),
            school: fields.must("schoolId", text(1..=64))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mapped {
    alias_id: String,
}

/// `mapInTransaction`, under the rules of `planAliasMapping`: a key belongs to one school, and a school has one key of
/// CycleTrack and one of Admit.
async fn map_in(tx: &Tx, asked: &Mapping) -> Result<Result<String, Reply>, Fail> {
    let sql = r#"select source::text, "sourceKey" from med_school_alias_miss where id = $1"#;
    let Some(miss) = tx.one("medSchoolAliasMiss.byId", sql, &[&asked.miss]).await? else {
        return Ok(Err(refused(404, "MISS_NOT_FOUND", "alias miss not found")));
    };
    let (source, key): (String, String) = (miss.try_get(0)?, miss.try_get(1)?);
    let sql = "select active from med_school where id = $1";
    let Some(school) = tx.one("medSchool.byId", sql, &[&asked.school]).await? else {
        return Ok(Err(refused(404, "SCHOOL_NOT_FOUND", "school not found")));
    };
    if !school.try_get::<_, bool>(0)? {
        return Ok(Err(refused(409, "SCHOOL_INACTIVE", "school is inactive")));
    }
    let sql = r#"select source::text from med_school_alias where "schoolId" = $1"#;
    let held = tx.all("medSchoolAlias.ofSchool", sql, &[&asked.school]).await?;
    let sql = r#"select id, "schoolId" from med_school_alias where source::text = $1 and "sourceKey" = $2"#;
    let owner: Option<Row> = tx.all("medSchoolAlias.ofKey", sql, &[&source, &key]).await?.into_iter().next();
    let alias = match owner {
        Some(owner) => {
            if owner.try_get::<_, &str>(1)? != asked.school {
                let message = format!("{source} key \"{key}\" already belongs to another school");
                return Ok(Err(refused(409, "KEY_MAPPED_ELSEWHERE", &message)));
            }
            owner.try_get(0)?
        }
        None => {
            let single = matches!(source.as_str(), "CYCLETRACK" | "ADMIT");
            if single && held.iter().any(|row| row.try_get::<_, &str>(0).is_ok_and(|held| held == source)) {
                let message = format!("this school already has a {source} key");
                return Ok(Err(refused(409, "SCHOOL_ALREADY_HAS_KEY", &message)));
            }
            let alias = id::cuid();
            let sql = r#"insert into med_school_alias (id, "schoolId", source, "sourceKey")
                values ($1, $2, $3::text::"MedSource", $4)"#;
            tx.all("medSchoolAlias.create", sql, &[&alias, &asked.school, &source, &key]).await?;
            alias
        }
    };
    let sql = r#"update med_school_alias_miss set "resolvedSchoolId" = $2, ignored = false where id = $1 returning id"#;
    if tx.all("medSchoolAliasMiss.resolve", sql, &[&asked.miss, &asked.school]).await?.is_empty() {
        return Err(Fail::broke("the miss went while it was being mapped"));
    }
    Ok(Ok(alias))
}

async fn map_once(ctx: &Ctx, asked: &Mapping) -> Result<Result<String, Reply>, Fail> {
    let tx = ctx.db.begin().await?;
    tx.all("medSchoolAlias.serializable", "set transaction isolation level serializable", &[]).await?;
    let found = map_in(&tx, asked).await?;
    if found.is_ok() {
        tx.commit().await?;
    }
    Ok(found)
}

async fn map(ctx: Ctx, asked: Mapping) -> Result<Reply, Fail> {
    let mut retried = false;
    loop {
        match map_once(&ctx, &asked).await {
            Ok(Ok(alias_id)) => return Reply::json(&Mapped { alias_id }),
            Ok(Err(reply)) => return Ok(reply),
            Err(Fail::Broke(broke)) if broke.sqlstate.as_deref() == Some("40001") => {
                let message = "another change touched this school at the same time; retry";
                return Ok(refused(409, "CONFLICT_RETRY", message));
            }
            Err(fail) if fail.is_unique_violation() => {
                if retried {
                    return Ok(refused(409, "ALREADY_MAPPED", "this key was mapped by another request"));
                }
                retried = true;
            }
            Err(fail) => return Err(fail),
        }
    }
}

/// The first characters of a pseudonym, which are all that leave the server.
const PREFIX: usize = 16;

fn is_prefix(text: &str) -> bool {
    text.len() == PREFIX && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `profileCursorQuery`, which is strict.
struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        if given.query.names().any(|name| name != "cursor") {
            return Err(Invalid::Query);
        }
        match given.query.last("cursor") {
            Some(cursor) if !is_prefix(cursor) => Err(Invalid::Query),
            cursor => Ok(Cursor(cursor.map(str::to_owned))),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    hash_prefix: String,
    program: Option<String>,
    cycle_year: i32,
    interviews: i64,
    decisions: i64,
}

#[derive(Serialize)]
struct Profiles {
    rows: Vec<Listed>,
    next: Option<String>,
}

fn prefix_of(hash: &str) -> String {
    hash.chars().take(PREFIX).collect()
}

/// Only `REG` and `PHD` are said.
fn program(value: Option<String>) -> Option<String> {
    value.filter(|program| program == "REG" || program == "PHD")
}

async fn profiles(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Json<Profiles>, Fail> {
    // Hex digits sort below `g`, so the prefix with a `g` is after every hash that starts with it.
    let after = cursor.map(|cursor| format!("{cursor}g"));
    let sql = r#"select "personHash", program::text, "cycleYear" from med_admit_person_profile
        where $1::text is null or "personHash" > $1 order by "personHash" limit 51"#;
    let found = ctx.db.all("medAdmitPersonProfile.page", sql, &[&after]).await?;
    let page = &found[..found.len().min(50)];
    let hashes: Vec<String> = page.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let mut counts: HashMap<String, (i64, i64)> = HashMap::new();
    if !hashes.is_empty() {
        let sql = r#"select "personHash", count(*) filter (where "eventType" = 'INTERVIEW'),
            count(*) filter (where "eventType" <> 'INTERVIEW') from med_admit_person_event
            where "personHash" = any($1) group by "personHash""#;
        for row in &ctx.db.all("medAdmitPersonEvent.counts", sql, &[&hashes]).await? {
            counts.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
        }
    }
    let mut rows = Vec::new();
    for (row, hash) in page.iter().zip(&hashes) {
        let (interviews, decisions) = counts.get(hash).copied().unwrap_or_default();
        rows.push(Listed {
            hash_prefix: prefix_of(hash),
            program: program(row.try_get(1)?),
            cycle_year: row.try_get(2)?,
            interviews,
            decisions,
        });
    }
    let next = rows.last().filter(|_| found.len() > 50).map(|row| row.hash_prefix.clone());
    Ok(Json(Profiles { rows, next }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    hash_prefix: String,
    program: Option<String>,
    cycle_year: i32,
    gpa: Option<f64>,
    mcat: Option<i32>,
    fetched_at: At,
    profile: Any,
    events: Vec<Event>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    school_slug: String,
    event_type: String,
    occurred_at: At,
}

/// One profile, and an entry in the audit log for every reading of it.
async fn profile(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let prefix = ctx.param("hash");
    let missing = || Reply::error(404, "Not found");
    if !is_prefix(prefix) {
        return Ok(missing());
    }
    let sql = r#"select "personHash", program::text, "cycleYear", gpa, mcat, "fetchedAt", profile
        from med_admit_person_profile where starts_with("personHash", $1) order by "personHash" limit 2"#;
    let matches = ctx.db.all("medAdmitPersonProfile.ofPrefix", sql, &[&prefix]).await?;
    let found = match matches.as_slice() {
        [] => return Ok(missing()),
        [one] => one,
        _ => return Ok(Reply::error(409, "More than one match")),
    };
    let hash: String = found.try_get(0)?;
    let sql = r#"select coalesce(s.slug, 'unknown'), e."eventType"::text, e."occurredAt" from med_admit_person_event e
        left join med_school s on s.id = e."schoolId" where e."personHash" = $1 order by e."occurredAt", e.id"#;
    let mut events = Vec::new();
    for row in &ctx.db.all("medAdmitPersonEvent.of", sql, &[&hash]).await? {
        events.push(Event { school_slug: row.try_get(0)?, event_type: row.try_get(1)?, occurred_at: row.try_get(2)? });
    }
    let me = ctx.me()?.id.clone();
    audit(&ctx, &me, "medschools.person-profile.view", "med_person_profile", Some(prefix), None).await;
    Reply::json(&Profile {
        hash_prefix: prefix_of(&hash),
        program: program(found.try_get(1)?),
        cycle_year: found.try_get(2)?,
        gpa: found.try_get(3)?,
        mcat: found.try_get(4)?,
        fetched_at: found.try_get(5)?,
        profile: found.try_get::<_, crate::js::Json>(6)?,
        events,
    })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LimitRequest {
    id: String,
    status: String,
    note: String,
    admin_note: String,
    created_at: At,
    decided_at: Option<At>,
    revoked_at: Option<At>,
    revoke_note: String,
    user: Applicant,
}

#[derive(Clone, Serialize)]
struct Applicant {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
struct LimitRequests {
    pending: Vec<LimitRequest>,
    active: Vec<LimitRequest>,
    recent: Vec<LimitRequest>,
}

async fn of_status(ctx: &Ctx, status: &str, order: &str, most: &str) -> Result<Vec<LimitRequest>, Fail> {
    let sql = format!(
        r#"select r.id, r.status::text, r.note, r."adminNote", r."createdAt", r."decidedAt", r."revokedAt",
            r."revokeNote", u.id, u.handle, u.name from med_qa_limit_request r join "user" u on u.id = r."userId"
            where r.status::text = $1 order by {order}{most}"#
    );
    let mut requests = Vec::new();
    for row in &ctx.db.all("medQaLimitRequest.ofStatus", &sql, &[&status]).await? {
        requests.push(LimitRequest {
            id: row.try_get(0)?,
            status: row.try_get(1)?,
            note: row.try_get(2)?,
            admin_note: row.try_get(3)?,
            created_at: row.try_get(4)?,
            decided_at: row.try_get(5)?,
            revoked_at: row.try_get(6)?,
            revoke_note: row.try_get(7)?,
            user: Applicant { id: row.try_get(8)?, handle: row.try_get(9)?, name: row.try_get(10)? },
        });
    }
    Ok(requests)
}

async fn limit_requests(ctx: Ctx, (): ()) -> Result<Json<LimitRequests>, Fail> {
    let (pending, active, mut recent, revoked) = tokio::try_join!(
        of_status(&ctx, "PENDING", r#"r."createdAt""#, ""),
        of_status(&ctx, "APPROVED", r#"r."decidedAt" desc"#, ""),
        of_status(&ctx, "DECLINED", r#"r."decidedAt" desc, r.id"#, " limit 50"),
        of_status(&ctx, "REVOKED", r#"r."revokedAt" desc, r.id"#, " limit 50"),
    )?;
    recent.extend(revoked);
    recent.sort_by_key(|request| {
        std::cmp::Reverse(request.revoked_at.or(request.decided_at).unwrap_or(request.created_at))
    });
    recent.truncate(50);
    Ok(Json(LimitRequests { pending, active, recent }))
}

const DECIDING: Limit = Limit::new("mutation:admin/medschools-qa-limit", 30.0, 60_000).by_member();

/// `limitDecisionBody`.
struct Decision {
    id: String,
    action: &'static str,
    note: String,
}

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        // No control characters but the tab and the ends of a line.
        let note = |value: &Any| {
            value
                .as_str()
                .map(js::trim)
                .filter(|note| {
                    js::points(note) <= 500 && !note.chars().any(|c| c.is_control() && !"\n\r\t".contains(c))
                })
                .map(str::to_owned)
                .ok_or(No)
        };
        Ok(Decision {
            id: fields.must("id", text(1..=64))?.to_owned(),
            action: fields.must("action", one_of(&["approve", "decline", "revoke"]))?,
            note: fields.maybe("adminNote", note)?.unwrap_or_default(),
        })
    }
}

/// `decideLimitRequest`: a claim on the status, so of two admins one decides; then the member is told.
async fn decide(ctx: Ctx, asked: Decision) -> Result<Reply, Fail> {
    let conflict = || Fail::thrown(409, "CONFLICT", "Someone else changed this first");
    let sql = r#"select "userId" from med_qa_limit_request where id = $1"#;
    let Some(row) = ctx.db.one("medQaLimitRequest.byId", sql, &[&asked.id]).await? else {
        return Err(Fail::thrown(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    };
    let applicant: String = row.try_get(0)?;
    let me = ctx.me()?.id.clone();
    let (sql, key, noted) = match asked.action {
        "approve" => (
            r#"update med_qa_limit_request set status = 'APPROVED', "decidedAt" = $2, "decidedBy" = $3,
                "adminNote" = $4 where id = $1 and status = 'PENDING' returning id"#,
            "medschools-qa-limit-approved",
            "medschools-qa-limit-approved-note",
        ),
        "decline" => (
            r#"update med_qa_limit_request set status = 'DECLINED', "decidedAt" = $2, "decidedBy" = $3,
                "adminNote" = $4 where id = $1 and status = 'PENDING' returning id"#,
            "medschools-qa-limit-declined",
            "medschools-qa-limit-declined-note",
        ),
        // A revoke is recorded beside the approval, which stays as it was.
        _ => (
            r#"update med_qa_limit_request set status = 'REVOKED', "revokedAt" = $2, "revokedBy" = $3,
                "revokeNote" = $4 where id = $1 and status = 'APPROVED' returning id"#,
            "medschools-qa-limit-revoked",
            "medschools-qa-limit-revoked-note",
        ),
    };
    let note = js::head(&asked.note, 500);
    match ctx.db.all("medQaLimitRequest.decide", sql, &[&asked.id, &At::now(), &me, &note]).await {
        Ok(rows) if rows.is_empty() => return Err(conflict()),
        // An approval the member somehow holds already.
        Err(fail) if fail.is_unique_violation() => return Err(conflict()),
        other => other?,
    };
    let action = format!("medschools.qa-limit.{}", asked.action);
    audit(&ctx, &me, &action, "User", Some(&applicant), None).await;
    let preview = match note.is_empty() {
        true => Preview::key(key, Vec::new()),
        false => Preview::key(noted, vec![("note", note.into())]),
    };
    let notice = Notice {
        entity: Some(("medschools-qa-limit", &asked.id)),
        preview,
        link: Some("/med/ask"),
        ..Notice::new(&applicant, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Done { ok: true })
}
