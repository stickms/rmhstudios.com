//! The Studio: a member's cloud projects and their earlier versions, the links they share, the sample challenges and
//! the tiers they sell (`lib/studio`, `lib/creator/tiers.server.ts`). All but the shared links and the challenges are
//! the member's own.
//!
//! Node's still: a challenge entry and its audio, which are files, and the read that closes a challenge, which tells the
//! winner.

use base64::Engine;
use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use super::creator::{self, Overview, TIER_COLUMNS, Tier};
use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::people;
use crate::reply::{Json, Reply};
use crate::valid::{self, Fields, No, object};
use crate::visible;

const SHARE_READS: Limit = Limit::new("studio-share-read", 30.0, 60_000);
const VOTES: Limit = Limit::new("studio-challenge-vote", 20.0, 60_000);
const TIER_SAVES: Limit = Limit::new("studio-tiers", 20.0, 60_000);

/// `MAX_PROJECT_BYTES`, and the room a request has around it.
const MOST_PROJECT: usize = 1_048_576;
const MOST_REQUEST: usize = MOST_PROJECT + 4096;
const MOST_PROJECTS: i64 = 25;
const MOST_SHARES: i64 = 20;
const KEPT_REVOKED: i64 = 50;
const MOST_VERSIONS: usize = 20;
const MOST_VERSION_BYTES: i64 = 20 * 1024 * 1024;
const VERSION_WINDOW: i64 = 10 * 60 * 1000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/studio/overview", overview),
        endpoint(Method::GET, "/api/studio/tiers", tiers),
        endpoint(Method::PUT, "/api/studio/tiers", save_tiers).limit(TIER_SAVES).empty_body(),
        endpoint(Method::GET, "/api/studio/projects", projects).limit(READ),
        endpoint(Method::GET, "/api/studio/projects/$id", project).limit(READ),
        endpoint(Method::GET, "/api/studio/projects/$id/versions", versions).limit(READ),
        endpoint(Method::GET, "/api/studio/projects/$id/versions/$versionId", version).limit(READ),
        endpoint(Method::POST, "/api/studio/projects", create).limit(WRITE).most_body(MOST_REQUEST),
        endpoint(Method::PUT, "/api/studio/projects/$id", replace).limit(WRITE).most_body(MOST_REQUEST),
        endpoint(Method::DELETE, "/api/studio/projects/$id", delete).limit(WRITE),
        endpoint(Method::POST, "/api/studio/projects/$id/versions/$versionId/restore", restore).limit(WRITE),
        endpoint(Method::GET, "/api/studio/shares", shares).limit(READ),
        endpoint(Method::POST, "/api/studio/shares", share).limit(WRITE),
        endpoint(Method::GET, "/api/studio/shares/$token", shared).for_whom(Who::Anybody).limit(SHARE_READS),
        endpoint(Method::DELETE, "/api/studio/shares/$token", revoke).limit(WRITE),
        endpoint(Method::GET, "/api/studio/challenges", challenges).limit(READ),
        endpoint(Method::GET, "/api/studio/challenges/$id", challenge).limit(READ),
        endpoint(Method::POST, "/api/studio/challenges/$id/vote", vote).limit(VOTES),
    ]
}

async fn overview(ctx: Ctx, (): ()) -> Result<Json<Overview>, Fail> {
    Ok(Json(creator::overview(&ctx).await?))
}

// ── Tiers ──

#[derive(Serialize)]
struct Tiers {
    tiers: Vec<Tier>,
}

async fn tiers(ctx: Ctx, (): ()) -> Result<Json<Tiers>, Fail> {
    let sql = format!(
        r#"select {TIER_COLUMNS} from creator_tier where "creatorId" = $1 and active order by "sortOrder" asc"#
    );
    let rows = ctx.db.all("creatorTier.active", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Tiers { tiers: rows.iter().map(Tier::read).collect::<Result<_, _>>()? }))
}

struct TierGiven {
    id: Option<String>,
    name: String,
    price: i32,
    perks: Any,
    order: i32,
}

struct TiersGiven(Vec<TierGiven>);

impl Input for TiersGiven {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let one = |value: &Any| {
            let fields = object(value)?;
            let none: Vec<&str> = Vec::new();
            let perks = fields.maybe("perks", valid::array(0..=8, valid::text(0..=32)))?.unwrap_or(none);
            let perks = creator::perks(perks.into_iter()).into_iter().map(|perk| Any::String(perk.to_owned()));
            Ok(TierGiven {
                id: fields.maybe("id", valid::text(1..=64))?.map(str::to_owned),
                name: fields.must("name", valid::trimmed(1..=40))?.to_owned(),
                price: fields.must("priceCoins", valid::integer(100..=10_000))? as i32,
                perks: Any::Array(perks.collect()),
                order: fields.must("sortOrder", valid::integer(0..=99))? as i32,
            })
        };
        let tiers = object(given.body)?.get("tiers").ok_or(No)?;
        let tiers = tiers.as_array().filter(|tiers| (1..=3).contains(&tiers.len())).ok_or(No)?;
        Ok(TiersGiven(tiers.iter().map(one).collect::<Result<_, No>>()?))
    }
}

async fn save_tiers(ctx: Ctx, TiersGiven(given): TiersGiven) -> Result<Json<Tiers>, Fail> {
    let me = &ctx.me()?.id;
    // The schema counts characters, and `saveTiers` counts once more as `length` does.
    if given.iter().any(|tier| js::len(&tier.name) > 40) {
        return Err(Reply::error(400, "Each tier needs a name of 1–40 characters").into());
    }
    let tx = ctx.db.begin().await?;
    // Two presses at once would each make the tiers.
    let one_at_a_time = "select pg_advisory_xact_lock(hashtext($1))";
    tx.all("advisory.lock", one_at_a_time, &[&format!("creator-tiers:{me}")]).await?;
    let sql = r#"select id, active from creator_tier where "creatorId" = $1"#;
    let existing = tx.all("creatorTier.ofCreator", sql, &[me]).await?;
    let existing = existing
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<Vec<(String, bool)>, Fail>>()?;
    let known = |id: &str| existing.iter().any(|(known, _)| known == id);
    let dropped =
        existing.iter().filter(|(id, active)| *active && !given.iter().any(|tier| tier.id.as_deref() == Some(id)));
    for (id, _) in dropped {
        let sql = r#"select 1 from creator_membership where "tierId" = $1 limit 1"#;
        if tx.one("creatorMembership.ofTier", sql, &[id]).await?.is_some() {
            tx.all("creatorTier.retire", "update creator_tier set active = false where id = $1", &[id]).await?;
        } else {
            tx.all("creatorTier.delete", "delete from creator_tier where id = $1", &[id]).await?;
        }
    }
    let mut saved = Vec::new();
    for tier in &given {
        let row = match tier.id.as_deref().filter(|id| known(id)) {
            Some(id) => {
                let sql = format!(
                    r#"update creator_tier set name = $2, "priceCoins" = $3, perks = $4, "sortOrder" = $5,
                    active = true where id = $1 returning {TIER_COLUMNS}"#
                );
                let args: &[&dyn Arg] = &[&id, &tier.name, &tier.price, &tier.perks, &tier.order];
                tx.one("creatorTier.update", &sql, args).await?
            }
            None => {
                let sql = format!(
                    r#"insert into creator_tier (id, "creatorId", name, "priceCoins", perks, "sortOrder", "createdAt")
                    values ($1, $2, $3, $4, $5, $6, $7) returning {TIER_COLUMNS}"#
                );
                let args: &[&dyn Arg] =
                    &[&id::cuid(), me, &tier.name, &tier.price, &tier.perks, &tier.order, &At::now()];
                tx.one("creatorTier.create", &sql, args).await?
            }
        };
        // A tier deleted a moment ago, named twice: Node's update then throws.
        saved.push(Tier::read(&row.ok_or_else(|| Fail::broke("the tier went away"))?)?);
    }
    tx.commit().await?;
    saved.sort_by_key(|tier| tier.sort_order);
    Ok(Json(Tiers { tiers: saved }))
}

// ── The schema of a project (`lib/studio/project-schema.ts`) ──

type Rule<'a> = &'a dyn Fn(&Any) -> Result<Any, No>;

/// `z.object`: the named fields, all of which must be there, in the schema's order. Others are dropped.
fn shape(value: &Any, fields: &[(&str, Rule<'_>)]) -> Result<Any, No> {
    let given = object(value)?;
    let field = |(name, rule): &(&str, Rule<'_>)| Ok(((*name).to_owned(), rule(given.get(name).ok_or(No)?)?));
    Ok(Any::Object(fields.iter().map(field).collect::<Result<_, No>>()?))
}

fn kept<T>(value: &Any, read: Result<T, No>) -> Result<Any, No> {
    read.map(|_| value.clone())
}

fn text(most: usize) -> impl Fn(&Any) -> Result<Any, No> {
    move |value| kept(value, valid::text(0..=most)(value))
}

fn name_id(value: &Any) -> Result<Any, No> {
    kept(value, valid::text(1..=128)(value))
}

fn number(least: f64, most: f64) -> impl Fn(&Any) -> Result<Any, No> {
    move |value| kept(value, value.as_f64().filter(|value| (least..=most).contains(value)).ok_or(No))
}

fn whole(least: i64, most: i64) -> impl Fn(&Any) -> Result<Any, No> {
    move |value| kept(value, valid::integer(least..=most)(value))
}

fn flag(value: &Any) -> Result<Any, No> {
    kept(value, valid::boolean(value))
}

fn among(names: &'static [&'static str]) -> impl Fn(&Any) -> Result<Any, No> {
    move |value| kept(value, valid::one_of(names)(value))
}

fn list(value: &Any, most: usize, rule: Rule<'_>) -> Result<Any, No> {
    let items = value.as_array().filter(|items| items.len() <= most).ok_or(No)?;
    Ok(Any::Array(items.iter().map(rule).collect::<Result<_, No>>()?))
}

/// `z.record(z.string().max(128), …)`. Zod leaves `__proto__` out.
fn record(value: &Any, rule: Rule<'_>) -> Result<Vec<(String, Any)>, No> {
    let fields = value.as_object().ok_or(No)?;
    let field = |(key, value): &(String, Any)| {
        if js::points(key) > 128 {
            return Err(No);
        }
        Ok((key.clone(), rule(value)?))
    };
    fields.iter().filter(|(key, _)| key != "__proto__").map(field).collect()
}

fn is_project_id(text: &str) -> bool {
    (1..=64).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn project_id(value: &Any) -> Result<Any, No> {
    kept(value, value.as_str().filter(|text| is_project_id(text)).ok_or(No))
}

fn project_name(value: &Any) -> Result<Any, No> {
    Ok(Any::String(valid::trimmed(1..=80)(value)?.to_owned()))
}

const BEATS: f64 = 1_000_000.0;

fn beats(value: &Any) -> Result<Any, No> {
    number(0.0, BEATS)(value)
}

fn unit(value: &Any) -> Result<Any, No> {
    number(0.0, 1.0)(value)
}

fn plugin(value: &Any) -> Result<Any, No> {
    shape(
        value,
        &[
            ("id", &name_id),
            ("pluginId", &name_id),
            ("type", &among(&["instrument", "effect"])),
            ("params", &|v| record(v, &number(-1e9, 1e9)).map(Any::Object)),
            ("preset", &|v| if v.is_null() { Ok(Any::Null) } else { text(128)(v) }),
            ("bypassed", &flag),
        ],
    )
}

fn send(value: &Any) -> Result<Any, No> {
    shape(value, &[("busId", &name_id), ("level", &unit)])
}

fn track(value: &Any) -> Result<Any, No> {
    shape(
        value,
        &[
            ("id", &name_id),
            ("name", &text(200)),
            ("type", &among(&["audio", "midi", "automation"])),
            ("color", &text(40)),
            ("volume", &number(0.0, 4.0)),
            ("pan", &number(-1.0, 1.0)),
            ("muted", &flag),
            ("soloed", &flag),
            ("armed", &flag),
            ("clipIds", &|v| list(v, 20_000, &name_id)),
            ("pluginChain", &|v| list(v, 32, &plugin)),
            ("sends", &|v| list(v, 32, &send)),
            ("height", &number(20.0, 400.0)),
        ],
    )
}

fn note(value: &Any) -> Result<Any, No> {
    shape(
        value,
        &[
            ("id", &name_id),
            ("pitch", &whole(0, 127)),
            ("startBeat", &number(-BEATS, BEATS)),
            ("durationBeats", &beats),
            ("velocity", &number(0.0, 127.0)),
        ],
    )
}

fn breakpoint(value: &Any) -> Result<Any, No> {
    let curve = among(&["linear", "exponential", "step"]);
    shape(value, &[("beat", &beats), ("value", &unit), ("curve", &curve)])
}

fn clip(value: &Any) -> Result<Any, No> {
    let kind = object(value)?.must("type", valid::one_of(&["audio", "midi", "automation", "pattern"]))?;
    let (short, colour, kinds) = (text(200), text(40), |v: &Any| Ok(v.clone()));
    let mut fields: Vec<(&str, Rule<'_>)> = vec![
        ("id", &name_id),
        ("trackId", &name_id),
        ("name", &short),
        ("startBeat", &beats),
        ("durationBeats", &beats),
        ("color", &colour),
        ("type", &kinds),
    ];
    let buffer = text(128);
    let notes = |v: &Any| list(v, 50_000, &note);
    let points = |v: &Any| list(v, 20_000, &breakpoint);
    match kind {
        "audio" => {
            fields.push(("bufferId", &buffer));
            fields.push(("sampleOffset", &beats));
            fields.push(("fadeInBeats", &beats));
            fields.push(("fadeOutBeats", &beats));
        }
        "midi" => fields.push(("notes", &notes)),
        "automation" => {
            fields.push(("automationParam", &buffer));
            fields.push(("breakpoints", &points));
        }
        _ => fields.push(("patternId", &name_id)),
    }
    shape(value, &fields)
}

fn step(value: &Any) -> Result<Any, No> {
    let given = object(value)?;
    let rules: &[(&str, Rule<'_>)] = &[("active", &flag), ("velocity", &number(0.0, 127.0))];
    let Any::Object(mut fields) = shape(value, rules)? else { return Err(No) };
    if let Some(pitch) = given.get("pitch") {
        fields.push(("pitch".to_owned(), whole(0, 127)(pitch)?));
    }
    Ok(Any::Object(fields))
}

fn pattern_track(value: &Any) -> Result<Any, No> {
    shape(value, &[("instrumentId", &name_id), ("steps", &|v| list(v, 4096, &step))])
}

fn pattern(value: &Any) -> Result<Any, No> {
    shape(
        value,
        &[
            ("id", &name_id),
            ("name", &text(200)),
            ("lengthBeats", &number(0.0, 4096.0)),
            ("stepsPerBeat", &whole(1, 64)),
            ("tracks", &|v| list(v, 64, &pattern_track)),
        ],
    )
}

/// `studioProjectSchema`: the project as it is kept.
fn project_of(value: &Any) -> Result<Any, No> {
    let signature = |value: &Any| {
        if value.as_array().is_some_and(|two| two.len() == 2) { list(value, 2, &whole(1, 64)) } else { Err(No) }
    };
    let clips = |value: &Any| {
        let clips = record(value, &clip)?;
        if clips.len() <= 20_000 { Ok(Any::Object(clips)) } else { Err(No) }
    };
    let since_1970 = |value: &Any| number(0.0, f64::MAX)(value);
    shape(
        value,
        &[
            ("id", &project_id),
            ("name", &project_name),
            ("bpm", &number(20.0, 999.0)),
            ("timeSignature", &signature),
            ("tracks", &|v| list(v, 256, &track)),
            ("clips", &clips),
            ("patterns", &|v| list(v, 256, &pattern)),
            ("masterVolume", &number(0.0, 4.0)),
            ("createdAt", &since_1970),
            ("updatedAt", &since_1970),
        ],
    )
}

fn string(value: &Any, name: &str) -> String {
    value.get(name).and_then(Any::as_str).unwrap_or_default().to_owned()
}

/// An object with these fields set, each in its place, or at the end where it was not there.
fn with(value: &Any, set: Vec<(&str, Any)>) -> Any {
    let mut fields = value.as_object().unwrap_or_default().to_vec();
    for (name, value) in set {
        match fields.iter_mut().find(|(known, _)| known == name) {
            Some(field) => field.1 = value,
            None => fields.push((name.to_owned(), value)),
        }
    }
    Any::Object(fields)
}

// ── Cloud projects ──

const SUMMARY: &str = r#"id, name, "sizeBytes", revision, "updatedAt""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    name: String,
    size_bytes: i32,
    revision: i32,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Any>,
}

impl Summary {
    fn read(row: &Row) -> Result<Summary, Fail> {
        Ok(Summary {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            size_bytes: row.try_get(2)?,
            revision: row.try_get(3)?,
            updated_at: row.try_get(4)?,
            data: None,
        })
    }
}

#[derive(Serialize)]
struct Projects {
    projects: Vec<Summary>,
    limit: i64,
}

#[derive(Serialize)]
struct One {
    project: Summary,
}

fn missing(what: &str) -> Fail {
    Reply::code(404, "not-found", what).into()
}

/// The id in the address, if it can be a project's.
fn id_in<'a>(ctx: &'a Ctx, what: &str) -> Result<&'a str, Fail> {
    Some(ctx.param("id")).filter(|id| is_project_id(id)).ok_or_else(|| missing(what))
}

fn version_in(ctx: &Ctx) -> Result<&str, Fail> {
    let version = ctx.param("versionId");
    Some(version).filter(|id| (1..=64).contains(&js::len(id))).ok_or_else(|| missing("Version not found"))
}

async fn projects(ctx: Ctx, (): ()) -> Result<Json<Projects>, Fail> {
    let sql = format!(r#"select {SUMMARY} from studio_project where "userId" = $1 order by "updatedAt" desc"#);
    let rows = ctx.db.all("studioProject.ofMember", &sql, &[&ctx.me()?.id]).await?;
    let projects = rows.iter().map(Summary::read).collect::<Result<_, _>>()?;
    Ok(Json(Projects { projects, limit: MOST_PROJECTS }))
}

async fn project(ctx: Ctx, (): ()) -> Result<Json<One>, Fail> {
    let id = id_in(&ctx, "Project not found")?;
    let sql = format!(r#"select {SUMMARY}, data from studio_project where id = $1 and "userId" = $2"#);
    let row = ctx.db.one("studioProject.one", &sql, &[&id, &ctx.me()?.id]).await?;
    let row = row.ok_or_else(|| missing("Project not found"))?;
    let data = Some(row.try_get(5)?);
    Ok(Json(One { project: Summary { data, ..Summary::read(&row)? } }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    id: String,
    revision: i32,
    name: String,
    saved_at: At,
    size_bytes: i32,
    track_count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Any>,
}

const VERSION: &str = r#"id, revision, name, "savedAt", "sizeBytes", "trackCount""#;

impl Version {
    fn read(row: &Row) -> Result<Version, Fail> {
        Ok(Version {
            id: row.try_get(0)?,
            revision: row.try_get(1)?,
            name: row.try_get(2)?,
            saved_at: row.try_get(3)?,
            size_bytes: row.try_get(4)?,
            track_count: row.try_get(5)?,
            data: None,
        })
    }
}

#[derive(Serialize)]
struct Versions {
    versions: Vec<Version>,
}

async fn versions(ctx: Ctx, (): ()) -> Result<Json<Versions>, Fail> {
    let (id, me) = (id_in(&ctx, "Project not found")?, &ctx.me()?.id);
    let sql = r#"select 1 from studio_project where id = $1 and "userId" = $2"#;
    ctx.db.one("studioProject.has", sql, &[&id, me]).await?.ok_or_else(|| missing("Project not found"))?;
    let sql = format!(
        r#"select {VERSION} from studio_project_revision where "projectId" = $1 and "userId" = $2
        order by revision desc"#
    );
    let rows = ctx.db.all("studioProjectRevision.list", &sql, &[&id, me]).await?;
    Ok(Json(Versions { versions: rows.iter().map(Version::read).collect::<Result<_, _>>()? }))
}

async fn kept_version(ctx: &Ctx, project: &str, version: &str) -> Result<Option<Version>, Fail> {
    let sql = format!(
        r#"select {VERSION}, data from studio_project_revision where id = $1 and "projectId" = $2 and "userId" = $3"#
    );
    let row = ctx.db.one("studioProjectRevision.one", &sql, &[&version, &project, &ctx.me()?.id]).await?;
    row.map(|row| Ok(Version { data: Some(row.try_get(6)?), ..Version::read(&row)? })).transpose()
}

#[derive(Serialize)]
struct OneVersion {
    version: Version,
}

async fn version(ctx: Ctx, (): ()) -> Result<Json<OneVersion>, Fail> {
    let (id, version) = (id_in(&ctx, "Version not found")?, version_in(&ctx)?);
    let version = kept_version(&ctx, id, version).await?.ok_or_else(|| missing("Version not found"))?;
    Ok(Json(OneVersion { version }))
}

#[derive(Serialize)]
struct Refused {
    error: &'static str,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    revision: Option<i32>,
}

/// `refusalResponse`: why a save was not done.
fn refusal(code: &'static str, revision: Option<i32>) -> Fail {
    let (status, error) = match code {
        "stale" => (409, "This project changed on another device"),
        "exists" => (409, "This project is already on your account"),
        "id-taken" => (409, "This project id is already in use"),
        "limit" => (409, "You can keep 25 projects on your account"),
        "too-large" => (413, "This project is too large to save to your account"),
        _ => (404, "Project not found"),
    };
    match Reply::json(&Refused { error, code, revision }) {
        Ok(reply) => reply.status(http::StatusCode::from_u16(status).unwrap_or_default()).into(),
        Err(fail) => fail,
    }
}

/// How many bytes `JSON.stringify` makes of it.
fn bytes(data: &Any) -> Result<usize, Fail> {
    Ok(js::stringify(data)?.len())
}

struct New {
    id: String,
    name: String,
    data: Any,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let id = fields.get("id").and_then(Any::as_str).filter(|id| is_project_id(id)).ok_or(No)?.to_owned();
        let name = fields.must("name", valid::trimmed(1..=80))?.to_owned();
        let data = fields.must("data", project_of)?;
        if string(&data, "id") != id {
            return Err(No.into());
        }
        Ok(New { id, name, data })
    }
}

async fn create(ctx: Ctx, new: New) -> Result<Json<One>, Fail> {
    let me = &ctx.me()?.id;
    let size = bytes(&new.data)?;
    if size > MOST_PROJECT {
        return Err(refusal("too-large", None));
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("studio-projects:{me}")).await?;
    let sql = r#"select "userId", revision from studio_project where id = $1"#;
    if let Some(row) = tx.one("studioProject.byId", sql, &[&new.id]).await? {
        return Err(if row.try_get::<_, &str>(0)? == me {
            refusal("exists", Some(row.try_get(1)?))
        } else {
            refusal("id-taken", None)
        });
    }
    let sql = r#"select count(*) from studio_project where "userId" = $1"#;
    let count = tx.one("studioProject.count", sql, &[me]).await?;
    if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_PROJECTS {
        return Err(refusal("limit", None));
    }
    let sql = format!(
        r#"insert into studio_project (id, "userId", name, data, "sizeBytes", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $6) returning {SUMMARY}"#
    );
    let args: &[&dyn Arg] = &[&new.id, me, &new.name, &new.data, &(size as i32), &At::now()];
    let row = match tx.one("studioProject.create", &sql, args).await {
        // Two members making one id at once.
        Err(fail) if fail.is_unique_violation() => return Err(refusal("id-taken", None)),
        row => row?.ok_or_else(|| Fail::broke("no project was made"))?,
    };
    let project = Summary::read(&row)?;
    tx.commit().await?;
    Ok(Json(One { project }))
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("advisoryLock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

struct Save<'a> {
    id: &'a str,
    name: &'a str,
    data: &'a Any,
    base: i32,
    /// The version that is being restored.
    restored: Option<&'a str>,
}

/// `saveCloudProject` with a base revision: the save, the version it replaces and the trimming, or none of them.
async fn overwrite(ctx: &Ctx, save: Save<'_>) -> Result<Summary, Fail> {
    let me = &ctx.me()?.id;
    let size = bytes(save.data)?;
    if size > MOST_PROJECT {
        return Err(refusal("too-large", None));
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("studio-projects:{me}")).await?;
    let sql = r#"select "userId", revision, name, data, "sizeBytes", "updatedAt" from studio_project where id = $1"#;
    let current = tx.one("studioProject.current", sql, &[&save.id]).await?;
    let current = current.ok_or_else(|| refusal("not-found", None))?;
    if current.try_get::<_, &str>(0)? != me {
        return Err(refusal("id-taken", None));
    }
    let revision: i32 = current.try_get(1)?;
    if revision != save.base {
        return Err(refusal("stale", Some(revision)));
    }
    let sql = r#"update studio_project set name = $3, data = $4, "sizeBytes" = $5, revision = revision + 1,
        "updatedAt" = $7 where id = $1 and "userId" = $2 and revision = $6 returning id"#;
    let args: &[&dyn Arg] = &[&save.id, me, &save.name, save.data, &(size as i32), &save.base, &At::now()];
    if tx.one("studioProject.save", sql, args).await?.is_none() {
        return Err(refusal("stale", Some(revision)));
    }

    // The version it replaced, unless the last one kept is less than ten minutes older.
    let restore = save.restored.is_some();
    let saved: At = current.try_get(5)?;
    let sql = r#"select "savedAt" from studio_project_revision where "projectId" = $1 order by "savedAt" desc limit 1"#;
    let newest = tx.one("studioProjectRevision.newest", sql, &[&save.id]).await?;
    let newest: Option<At> = newest.map(|row| row.try_get(0)).transpose()?;
    let mut captured = None;
    if restore || newest.is_none_or(|newest| saved.0 - newest.0 >= VERSION_WINDOW) {
        let (name, data, size): (&str, Any, i32) = (current.try_get(2)?, current.try_get(3)?, current.try_get(4)?);
        let tracks = data.get("tracks").and_then(Any::as_array).map_or(0, <[Any]>::len) as i32;
        let made = id::cuid();
        let sql = r#"insert into studio_project_revision
            (id, "projectId", "userId", revision, name, data, "sizeBytes", "trackCount", "savedAt")
            values ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#;
        let args: &[&dyn Arg] = &[&made, &save.id, me, &revision, &name, &data, &size, &tracks, &saved];
        tx.all("studioProjectRevision.create", sql, args).await?;
        captured = Some(made);
    }
    let protected: Vec<&str> =
        if restore { captured.as_deref().into_iter().chain(save.restored).collect() } else { Vec::new() };
    trim(&tx, me, save.id, &protected).await?;
    let sql = format!(r#"select {SUMMARY} from studio_project where id = $1 and "userId" = $2"#);
    let row = tx.one("studioProject.saved", &sql, &[&save.id, me]).await?;
    let project = Summary::read(&row.ok_or_else(|| refusal("not-found", None))?)?;
    tx.commit().await?;
    Ok(project)
}

/// `trimVersions`: twenty a project, then twenty megabytes a member, the oldest going first.
async fn trim(tx: &Tx, member: &str, project: &str, protected: &[&str]) -> Result<(), Fail> {
    let delete = r#"delete from studio_project_revision where "userId" = $1 and id = any($2)"#;
    let sql = r#"select id from studio_project_revision where "projectId" = $1 order by revision desc"#;
    let rows = tx.all("studioProjectRevision.ofProject", sql, &[&project]).await?;
    let all = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let excess = all.len().saturating_sub(MOST_VERSIONS);
    let free: Vec<&str> = all.iter().map(String::as_str).filter(|id| !protected.contains(id)).collect();
    let over: Vec<&str> = free[free.len().saturating_sub(excess)..].to_vec();
    if !over.is_empty() {
        tx.all("studioProjectRevision.trim", delete, &[&member, &over]).await?;
    }
    let sql = r#"select id, "sizeBytes", "savedAt" from studio_project_revision where "userId" = $1"#;
    let rows = tx.all("studioProjectRevision.ofMember", sql, &[&member]).await?;
    let mut kept = rows
        .iter()
        .map(|row| Ok((row.try_get(2)?, row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<Vec<(At, String, i32)>, Fail>>()?;
    kept.sort();
    let mut total: i64 = kept.iter().map(|(_, _, size)| i64::from(*size)).sum();
    let mut over = Vec::new();
    for (_, id, size) in &kept {
        if total <= MOST_VERSION_BYTES {
            break;
        }
        if !protected.contains(&id.as_str()) {
            over.push(id.as_str());
            total -= i64::from(*size);
        }
    }
    if !over.is_empty() {
        tx.all("studioProjectRevision.trim", delete, &[&member, &over]).await?;
    }
    Ok(())
}

struct Replacement {
    name: String,
    data: Any,
    base: i32,
}

/// `z.number().int().min(1).max(2_000_000_000)`.
fn base_revision(fields: Fields<'_>) -> Result<i32, No> {
    Ok(fields.must("baseRevision", valid::integer(1..=2_000_000_000))? as i32)
}

impl Input for Replacement {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.must("name", valid::trimmed(1..=80))?.to_owned();
        Ok(Replacement { name, data: fields.must("data", project_of)?, base: base_revision(fields)? })
    }
}

async fn replace(ctx: Ctx, new: Replacement) -> Result<Json<One>, Fail> {
    let id = id_in(&ctx, "Project not found")?;
    if string(&new.data, "id") != id {
        return Err(Reply::error(400, "Project id mismatch").into());
    }
    let save = Save { id, name: &new.name, data: &new.data, base: new.base, restored: None };
    Ok(Json(One { project: overwrite(&ctx, save).await? }))
}

struct Base(i32);

impl Input for Base {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Base(base_revision(object(given.body)?)?))
    }
}

async fn restore(ctx: Ctx, Base(base): Base) -> Result<Json<One>, Fail> {
    let (id, version) = (id_in(&ctx, "Version not found")?, version_in(&ctx)?);
    let kept = kept_version(&ctx, id, version).await?.ok_or_else(|| refusal("not-found", None))?;
    let stored = kept.data.ok_or_else(|| Fail::broke("a version without its project"))?;
    let set = vec![("id", Any::String(id.to_owned())), ("name", Any::String(kept.name.clone()))];
    let data = with(&stored, set);
    let save = Save { id, name: &kept.name, data: &data, base, restored: Some(version) };
    Ok(Json(One { project: overwrite(&ctx, save).await? }))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let (id, me) = (id_in(&ctx, "Project not found")?, &ctx.me()?.id);
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from studio_project_revision where "projectId" = $1 and "userId" = $2"#;
    tx.all("studioProjectRevision.ofDeleted", sql, &[&id, me]).await?;
    let sql = r#"delete from studio_project where id = $1 and "userId" = $2 returning id"#;
    let gone = tx.one("studioProject.delete", sql, &[&id, me]).await?.is_some();
    tx.commit().await?;
    if gone { Ok(Json(Success { success: true })) } else { Err(missing("Project not found")) }
}

// ── Shared links ──

const SHARE: &str = r#"token, name, "trackCount", "missingSamples", "openCount", "createdAt", "revokedAt""#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Share {
    token: String,
    name: String,
    track_count: i32,
    missing_samples: i32,
    open_count: i32,
    created_at: At,
    revoked: bool,
}

impl Share {
    fn read(row: &Row) -> Result<Share, Fail> {
        Ok(Share {
            token: row.try_get(0)?,
            name: row.try_get(1)?,
            track_count: row.try_get(2)?,
            missing_samples: row.try_get(3)?,
            open_count: row.try_get(4)?,
            created_at: row.try_get(5)?,
            revoked: row.try_get::<_, Option<At>>(6)?.is_some(),
        })
    }
}

#[derive(Serialize)]
struct Shares {
    shares: Vec<Share>,
    limit: i64,
}

async fn shares(ctx: Ctx, (): ()) -> Result<Json<Shares>, Fail> {
    let sql = format!(
        r#"select {SHARE} from studio_project_share where "userId" = $1 order by "createdAt" desc, id asc limit $2"#
    );
    let most = MOST_SHARES + KEPT_REVOKED;
    let rows = ctx.db.all("studioProjectShare.ofMember", &sql, &[&ctx.me()?.id, &most]).await?;
    Ok(Json(Shares { shares: rows.iter().map(Share::read).collect::<Result<_, _>>()?, limit: MOST_SHARES }))
}

/// `sanitizeForShare`: without the names and ids of the sharer's samples, and how many clips need one.
fn sanitized(project: &Any) -> Result<(Any, i32), Fail> {
    let empty = || Any::String(String::new());
    let is_audio = |value: &Any| value.get("type").and_then(Any::as_str) == Some("audio");
    let clips = project.get("clips").and_then(Any::as_object);
    let clips = clips.ok_or_else(|| Fail::broke("a project without clips"))?;
    let mut missing = 0;
    let clips: Vec<(String, Any)> = clips
        .iter()
        .map(|(key, clip)| {
            let clip = if is_audio(clip) {
                missing += 1;
                with(clip, vec![("bufferId", empty()), ("name", empty())])
            } else {
                clip.clone()
            };
            (key.clone(), clip)
        })
        .collect();
    let mut set = Vec::new();
    if project.get("id").is_some() {
        set.push(("id", Any::String("shared".to_owned())));
    }
    if let Some(tracks) = project.get("tracks").and_then(Any::as_array) {
        let quiet = |track: &Any| if is_audio(track) { with(track, vec![("name", empty())]) } else { track.clone() };
        set.push(("tracks", Any::Array(tracks.iter().map(quiet).collect())));
    }
    set.push(("clips", Any::Object(clips)));
    Ok((with(project, set), missing))
}

struct ShareOf(String);

impl Input for ShareOf {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let id = object(given.body)?.get("projectId").and_then(Any::as_str).filter(|id| is_project_id(id));
        Ok(ShareOf(id.ok_or(No)?.to_owned()))
    }
}

#[derive(Serialize)]
struct Made {
    share: Share,
}

#[derive(Serialize)]
struct Full {
    error: &'static str,
    code: &'static str,
    max: i64,
}

fn refused(status: u16, code: &str, text: &str) -> Fail {
    Reply::code(status, code, text).into()
}

const NOT_THERE: &str = "That doesn't exist (or was removed)";

async fn share(ctx: Ctx, ShareOf(project): ShareOf) -> Result<Json<Made>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select name, data from studio_project where id = $1 and "userId" = $2"#;
    let row = ctx.db.one("studioProject.toShare", sql, &[&project, me]).await?;
    let row = row.ok_or_else(|| refused(404, "NOT_FOUND", NOT_THERE))?;
    let (name, data): (String, Any) = (row.try_get(0)?, row.try_get(1)?);
    let (copy, missing) = sanitized(&data)?;
    let size = bytes(&copy)?;
    if size > MOST_PROJECT {
        return Err(refused(413, "INVALID_INPUT", "Check the form and try again"));
    }
    let tracks = copy.get("tracks").and_then(Any::as_array);
    let tracks = tracks.ok_or_else(|| Fail::broke("a project without tracks"))?.len() as i32;

    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("studio-shares:{me}")).await?;
    let sql = r#"select count(*) from studio_project_share where "userId" = $1 and "revokedAt" is null"#;
    let live = tx.one("studioProjectShare.live", sql, &[me]).await?;
    if live.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_SHARES {
        let error = "You can have 20 shared links at a time. Stop sharing one to make another.";
        let full = Full { error, code: "STUDIO_SHARE_LIMIT", max: MOST_SHARES };
        return Err(Reply::json(&full)?.status(http::StatusCode::CONFLICT).into());
    }
    let mut random = [0; 16];
    getrandom::fill(&mut random).map_err(Fail::broke)?;
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
    let sql = format!(
        r#"insert into studio_project_share
        (id, token, "userId", "projectId", name, data, "sizeBytes", "trackCount", "missingSamples", "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning {SHARE}"#
    );
    let args: &[&dyn Arg] =
        &[&id::cuid(), &token, me, &project, &name, &copy, &(size as i32), &tracks, &missing, &At::now()];
    let row = tx.one("studioProjectShare.create", &sql, args).await?;
    let share = Share::read(&row.ok_or_else(|| Fail::broke("no link was made"))?)?;
    // The oldest stopped links go once more than fifty are held.
    let sql = r#"delete from studio_project_share where "userId" = $1 and id in (
        select id from studio_project_share where "userId" = $1 and "revokedAt" is not null
        order by "createdAt" desc, id asc offset $2)"#;
    tx.all("studioProjectShare.prune", sql, &[me, &KEPT_REVOKED]).await?;
    tx.commit().await?;
    Ok(Json(Made { share }))
}

fn private(reply: Reply) -> Reply {
    reply.header(header::CACHE_CONTROL, "private, no-store")
}

/// One answer for a link that is stopped, hidden, unknown or misspelt, so a token cannot be probed.
fn no_share() -> Fail {
    private(Reply::code(404, "NOT_FOUND", NOT_THERE)).into()
}

fn token_in(ctx: &Ctx) -> Result<&str, Fail> {
    let token = ctx.param("token");
    let is_token = token.len() == 22 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    is_token.then_some(token).ok_or_else(no_share)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    name: String,
    sharer_name: Option<String>,
    track_count: usize,
    missing_samples: i32,
    data: Any,
}

#[derive(Serialize)]
struct Seen {
    share: Opened,
}

async fn shared(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let token = token_in(&ctx)?;
    let sql = r#"select s.id, s."userId", s.name, s.data, s."revokedAt", u."bannedUntil"
        from studio_project_share s join "user" u on u.id = s."userId" where s.token = $1"#;
    let row = ctx.db.one("studioProjectShare.byToken", sql, &[&token]).await?.ok_or_else(no_share)?;
    let (share, sharer): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let data: Option<Any> = row.try_get(3)?;
    let (revoked, banned): (Option<At>, Option<At>) = (row.try_get(4)?, row.try_get(5)?);
    let data = data.filter(|_| revoked.is_none()).ok_or_else(no_share)?;
    if banned.is_some_and(|until| until > At::now()) {
        return Err(no_share());
    }
    let viewer = ctx.member().map(|user| user.id.as_str());
    if viewer.is_some_and(|viewer| viewer != sharer) && visible::blocked(&ctx, viewer).await?.contains(&sharer) {
        return Err(no_share());
    }
    let (data, missing) = sanitized(&project_of(&data).map_err(|_| no_share())?)?;

    // Counted once for each member who opens it, and every time for a reader who is signed out.
    let first = match viewer {
        Some(viewer) => {
            let sql = r#"insert into studio_project_share_open ("shareId", "userId", "createdAt")
                values ($1, $2, $3) on conflict do nothing returning "shareId""#;
            ctx.db.one("studioProjectShareOpen.create", sql, &[&share, &viewer, &At::now()]).await?.is_some()
        }
        None => true,
    };
    if first {
        let sql = r#"update studio_project_share set "openCount" = "openCount" + 1 where id = $1"#;
        ctx.db.all("studioProjectShare.opened", sql, &[&share]).await?;
    }

    let person = people::fresh(&ctx, std::slice::from_ref(&sharer)).await?;
    let opened = Opened {
        name: row.try_get(2)?,
        sharer_name: person.get(&sharer).and_then(|person| person.name.clone()),
        track_count: data.get("tracks").and_then(Any::as_array).map_or(0, <[Any]>::len),
        missing_samples: missing,
        data,
    };
    Ok(private(Reply::json(&Seen { share: opened })?))
}

async fn revoke(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let token = token_in(&ctx)?;
    let sql = r#"update studio_project_share set "revokedAt" = $3, data = null
        where token = $1 and "userId" = $2 and "revokedAt" is null returning id"#;
    let gone = ctx.db.one("studioProjectShare.revoke", sql, &[&token, &ctx.me()?.id, &At::now()]).await?;
    gone.map(|_| Json(Success { success: true })).ok_or_else(no_share)
}

// ── Sample challenges ──

const CHALLENGE: &str = r#"c.id, c.title, c.brief, c."sampleKey", c."sampleName", c."startsAt", c."endsAt",
    c."votingEndsAt", c."winnerId", c."finalizedAt",
    (select count(*) from studio_challenge_entry e where e."challengeId" = c.id)"#;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    title: String,
    brief: String,
    sample_name: String,
    sample_url: String,
    starts_at: At,
    ends_at: At,
    voting_ends_at: At,
    phase: &'static str,
    entry_count: i64,
    winner_entry_id: Option<String>,
}

fn audio_url(key: &str) -> String {
    format!("/api/studio/challenges/audio/{}", js::encode_component(key))
}

fn phase(starts: At, ends: At, voting_ends: At) -> &'static str {
    let now = At::now();
    if now < starts {
        "upcoming"
    } else if now < ends {
        "open"
    } else if now < voting_ends {
        "voting"
    } else {
        "finished"
    }
}

impl Challenge {
    /// A challenge whose voting is over and that nobody has closed is Node's: closing it tells the winner.
    fn read(row: &Row) -> Result<Challenge, Fail> {
        let (starts, ends, voting_ends): (At, At, At) = (row.try_get(5)?, row.try_get(6)?, row.try_get(7)?);
        if row.try_get::<_, Option<At>>(9)?.is_none() && At::now() >= voting_ends {
            return Err(Fail::Node);
        }
        let key: &str = row.try_get(3)?;
        Ok(Challenge {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            brief: row.try_get(2)?,
            sample_name: row.try_get(4)?,
            sample_url: audio_url(key),
            starts_at: starts,
            ends_at: ends,
            voting_ends_at: voting_ends,
            phase: phase(starts, ends, voting_ends),
            entry_count: row.try_get(10)?,
            winner_entry_id: row.try_get(8)?,
        })
    }
}

#[derive(Serialize)]
struct Challenges {
    challenges: Vec<Challenge>,
}

async fn challenges(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"select {CHALLENGE} from studio_challenge c order by c."startsAt" desc, c.id asc limit 8"#);
    let rows = ctx.db.all("studioChallenge.recent", &sql, &[]).await?;
    let challenges = rows.iter().map(Challenge::read).collect::<Result<_, _>>()?;
    Ok(private(Reply::json(&Challenges { challenges })?))
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    title: String,
    link_url: Option<String>,
    audio_url: Option<String>,
    vote_count: i32,
    is_winner: bool,
    mine: bool,
    author: Author,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    #[serde(flatten)]
    challenge: Challenge,
    entries: Vec<Entry>,
    my_entry_id: Option<String>,
    my_vote_entry_id: Option<String>,
}

async fn challenge(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (id, me) = (ctx.param("id"), &ctx.me()?.id);
    let sql = format!("select {CHALLENGE} from studio_challenge c where c.id = $1");
    let row = ctx.db.one("studioChallenge.byId", &sql, &[&id]).await?;
    let challenge = Challenge::read(&row.ok_or_else(|| Fail::from(Reply::error(404, "Not found")))?)?;
    let finished = challenge.phase == "finished";
    // Ordered by votes only once the result is in: before that the order would be the ranking.
    let order =
        if finished { r#"e."voteCount" desc, e."createdAt" asc, e.id asc"# } else { r#"e."createdAt" asc, e.id asc"# };
    let sql = format!(
        r#"select e.id, e."userId", e.title, e."linkUrl", e."audioKey", e."voteCount", u.name, u.image, u.handle
        from studio_challenge_entry e join "user" u on u.id = e."userId"
        where e."challengeId" = $1 order by {order} limit 100"#
    );
    let mine = r#"select "entryId" from studio_challenge_vote where "challengeId" = $1 and "voterId" = $2"#;
    let (of_list, of_vote): ([&dyn Arg; 1], [&dyn Arg; 2]) = ([&id], [&id, me]);
    let (rows, vote) = tokio::try_join!(
        ctx.db.all("studioChallengeEntry.ofChallenge", &sql, &of_list),
        ctx.db.one("studioChallengeVote.mine", mine, &of_vote),
    )?;
    let mut my_entry_id = None;
    let mut entries = Vec::new();
    for row in &rows {
        let (entry, user): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let mine = user == *me;
        if mine && my_entry_id.is_none() {
            my_entry_id = Some(entry.clone());
        }
        let audio: Option<&str> = row.try_get(4)?;
        entries.push(Entry {
            title: row.try_get(2)?,
            link_url: row.try_get(3)?,
            audio_url: audio.filter(|key| !key.is_empty()).map(audio_url),
            vote_count: if finished { row.try_get(5)? } else { 0 },
            is_winner: challenge.winner_entry_id.as_ref() == Some(&entry),
            mine,
            author: Author { id: user, name: row.try_get(6)?, image: row.try_get(7)?, handle: row.try_get(8)? },
            id: entry,
        });
    }
    let my_vote_entry_id = vote.map(|row| row.try_get(0)).transpose()?;
    Ok(private(Reply::json(&Detail { challenge, entries, my_entry_id, my_vote_entry_id })?))
}

struct Vote(String);

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Vote(object(given.body)?.must("entryId", valid::text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn vote(ctx: Ctx, Vote(entry): Vote) -> Result<Json<Done>, Fail> {
    let (id, me) = (ctx.param("id"), &ctx.me()?.id);
    let no = |status, why| Fail::from(Reply::error(status, why));
    let sql = r#"select "startsAt", "endsAt", "votingEndsAt" from studio_challenge where id = $1"#;
    let row = ctx.db.one("studioChallenge.times", sql, &[&id]).await?;
    let row = row.ok_or_else(|| no(404, "Challenge not found"))?;
    if phase(row.try_get(0)?, row.try_get(1)?, row.try_get(2)?) != "voting" {
        return Err(no(409, "Voting is not open"));
    }
    let sql = r#"select "challengeId", "userId" from studio_challenge_entry where id = $1"#;
    let row = ctx.db.one("studioChallengeEntry.byId", sql, &[&entry]).await?;
    let row = row.ok_or_else(|| no(404, "Entry not found"))?;
    if row.try_get::<_, &str>(0)? != id {
        return Err(no(404, "Entry not found"));
    }
    if row.try_get::<_, &str>(1)? == me {
        return Err(no(403, "You cannot vote for your own entry"));
    }
    let tx = ctx.db.begin().await?;
    // The key of a vote is one for each member and challenge.
    let sql = r#"insert into studio_challenge_vote ("challengeId", "voterId", "entryId", "createdAt")
        values ($1, $2, $3, $4)"#;
    match tx.all("studioChallengeVote.create", sql, &[&id, me, &entry, &At::now()]).await {
        Err(fail) if fail.is_unique_violation() => return Err(no(409, "You already voted")),
        done => done?,
    };
    let sql = r#"update studio_challenge_entry set "voteCount" = "voteCount" + 1 where id = $1 returning id"#;
    let counted = tx.one("studioChallengeEntry.vote", sql, &[&entry]).await?;
    counted.ok_or_else(|| Fail::broke("the entry went away"))?;
    tx.commit().await?;
    Ok(Json(Done { ok: true }))
}
