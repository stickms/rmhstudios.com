//! What a community's owner and moderators set up: making it, its AutoMod rules, flairs, members' roles, posting
//! settings, related communities and onboarding questions
//! (`lib/communities/api/communities{,.$slug.{automod,flairs,members,settings,sisters,onboarding}}*.server.ts` and the
//! libraries they call). Every change that Node keeps an answer of drops it in both servers.

use std::collections::HashMap;

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::{cuid, random};
use crate::js::{self, At, Json as Value};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json, Reply};
use crate::restrictions;
use crate::valid;
use crate::zod::{self, Issue};

use super::community_guard as guard;

pub fn endpoints() -> Vec<Endpoint> {
    let create_limit =
        Limit::new("community-create", 5.0, 60 * 60 * 1000).saying("Too many communities created. Try later.");
    vec![
        endpoint(Method::POST, "/api/communities/$slug/pins", pin).limit(WRITE),
        endpoint(Method::PUT, "/api/communities/$slug/pins", reorder_pins).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/pins/$postId", unpin).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/extras", extras).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/communities", create).limit(create_limit).empty_body(),
        endpoint(Method::GET, "/api/communities/$slug/automod", automod_rules).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/automod", add_automod).limit(WRITE),
        endpoint(Method::PATCH, "/api/communities/$slug/automod/$ruleId", edit_automod).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/automod/$ruleId", remove_automod).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/flairs", add_flair).limit(WRITE),
        endpoint(Method::PATCH, "/api/communities/$slug/flairs/$flairId", edit_flair).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/flairs/$flairId", remove_flair).limit(WRITE),
        // Node gives these two no limit.
        endpoint(Method::PATCH, "/api/communities/$slug/members/$userId", set_role),
        endpoint(Method::DELETE, "/api/communities/$slug/members/$userId", remove_member),
        endpoint(Method::PATCH, "/api/communities/$slug/settings", set_settings).limit(WRITE),
        endpoint(Method::PUT, "/api/communities/$slug/sisters", set_sisters).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/onboarding", questions).limit(READ),
        endpoint(Method::PUT, "/api/communities/$slug/onboarding", set_questions).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/onboarding", answer_questions).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

const DONE: Done = Done { success: true };

fn refused(status: u16, why: &str) -> Fail {
    Reply::error(status, why).into()
}

fn object(entries: Vec<(&str, Value)>) -> Value {
    Value::Object(entries.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

fn words(list: &[String]) -> Value {
    Value::Array(list.iter().cloned().map(Value::String).collect())
}

/// `.optional()` over one of `zod`'s readers.
fn maybe<'a, T>(
    value: Option<&'a Value>,
    read: impl FnOnce(Option<&'a Value>) -> Result<T, Issue>,
) -> Result<Option<T>, Issue> {
    value.map(|value| read(Some(value))).transpose()
}

fn boolean(value: Option<&Value>) -> Result<bool, Issue> {
    value.and_then(Value::as_bool).ok_or_else(|| expected("boolean", value))
}

/// Zod's words for a value of the wrong kind, which `zod` says for the readers it has.
fn expected(kind: &str, value: Option<&Value>) -> Issue {
    let found = match value {
        None => "undefined",
        Some(value) if value.is_null() => "null",
        Some(value) if value.as_array().is_some() => "array",
        Some(value) if value.as_object().is_some() => "object",
        Some(value) if value.as_str().is_some() => "string",
        Some(value) if value.as_bool().is_some() => "boolean",
        Some(value) => match value.as_f64() {
            Some(number) if number == f64::INFINITY => "Infinity",
            Some(number) if number == f64::NEG_INFINITY => "-Infinity",
            _ => "number",
        },
    };
    Issue(format!("Invalid input: expected {kind}, received {found}"))
}

/// `z.number().int().min(least).max(most)`.
fn integer(value: Option<&Value>, least: i64, most: i64) -> Result<i64, Issue> {
    let number = value.and_then(Value::as_f64).filter(|number| number.is_finite());
    let number = number.ok_or_else(|| expected("number", value))?;
    let safe = js::MAX_SAFE_INTEGER as f64;
    if number.fract() != 0.0 {
        Err(Issue("Invalid input: expected int, received number".to_owned()))
    } else if number > safe {
        Err(Issue(format!("Too big: expected int to be <={}", js::MAX_SAFE_INTEGER)))
    } else if number < -safe {
        Err(Issue(format!("Too small: expected int to be >=-{}", js::MAX_SAFE_INTEGER)))
    } else if (number as i64) < least {
        Err(Issue(format!("Too small: expected number to be >={least}")))
    } else if (number as i64) > most {
        Err(Issue(format!("Too big: expected number to be <={most}")))
    } else {
        Ok(number as i64)
    }
}

/// A body whose schema says why not (`verboseValidationErrors`).
fn body_of(given: &Given<'_>) -> Result<Value, Issue> {
    zod::object(Some(given.body)).cloned()
}

// ---- making one -------------------------------------------------------

struct Founding {
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    private: bool,
}

impl Input for Founding {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        let filled = |text: &str| Some(text.to_owned()).filter(|text| !text.is_empty());
        Ok(Founding {
            name: zod::text(body.get("name"), 2, 60)?.to_owned(),
            description: maybe(body.get("description"), |v| zod::text(v, 0, 500))?
                .and_then(|text| filled(js::trim(text))),
            icon: maybe(body.get("icon"), |v| zod::text(v, 0, 8))?.and_then(filled),
            color: maybe(body.get("color"), |v| zod::text(v, 0, 16))?.and_then(filled),
            private: maybe(body.get("isPrivate"), boolean)? == Some(true),
        })
    }
}

/// `slugify`: lower case, every run of what is no ASCII letter or digit one hyphen, at most forty.
fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut gap = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !slug.is_empty() {
                slug.push('-');
            }
            gap = false;
            slug.push(c);
        } else {
            gap = true;
        }
    }
    slug.truncate(40);
    slug
}

#[derive(Serialize)]
struct Founded {
    success: bool,
    slug: String,
}

async fn create(ctx: Ctx, new: Founding) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::refusal(&ctx, me, "community").await?;
    let mut slug = slugify(&new.name);
    if slug.is_empty() {
        return Ok(Reply::error(400, "Invalid name"));
    }
    let taken = ctx.db.one("community.bySlug", "select id from community where slug = $1", &[&slug]).await?;
    if taken.is_some() {
        const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
        slug.push('-');
        slug.extend(random::<4>().iter().map(|byte| char::from(DIGITS[usize::from(*byte) % 36])));
    }
    let id = cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community (id, slug, name, description, icon, color, "isPrivate", "createdById")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let name = js::trim(&new.name);
    let args: [&dyn Arg; 8] = [&id, &slug, &name, &new.description, &new.icon, &new.color, &new.private, me];
    tx.all("community.create", sql, &args).await?;
    let sql = r#"insert into community_member (id, "communityId", "userId", role)
        values ($1, $2, $3, 'ADMIN')"#;
    tx.all("communityMember.create", sql, &[&cuid(), &id, me]).await?;
    let sql = r#"insert into community_member_event ("communityId", "userId", kind) values ($1, $2, 'join')"#;
    tx.all("communityMemberEvent.create", sql, &[&id, me]).await?;
    tx.commit().await?;
    Ok(Reply::json(&Founded { success: true, slug })?.status(StatusCode::CREATED))
}

// ---- AutoMod -----------------------------------------------------------

/// `AUTOMOD_MAX_RULES`.
const MOST_RULES: i64 = 25;
const ACTIONS: &[&str] = &["flag", "hold", "remove"];
const APPLIES_TO: &[&str] = &["posts", "comments", "both"];
const POST_KINDS: &[&str] = &["text", "image", "gif", "poll", "link", "quote"];
const CONDITIONS: [&str; 5] = ["accountAgeLtDays", "keywords", "linkDomains", "postKinds", "noAvatar"];

/// `automodConditionsSchema`, giving what it parsed in the schema's order.
fn conditions(value: Option<&Value>) -> Result<Value, Issue> {
    let value = zod::object(value)?;
    let mut read = Vec::new();
    if let Some(days) = value.get("accountAgeLtDays") {
        read.push(("accountAgeLtDays", Value::Number(integer(Some(days), 1, 3650)? as f64)));
    }
    for (name, most) in [("keywords", 60), ("linkDomains", 100)] {
        if let Some(list) = value.get(name) {
            let item = |value| zod::trimmed(Some(value), 1, most).map(str::to_owned);
            read.push((name, words(&zod::array(Some(list), 1, 30, item)?)));
        }
    }
    if let Some(list) = value.get("postKinds") {
        let item = |value| zod::one_of(Some(value), POST_KINDS).map(str::to_owned);
        read.push(("postKinds", words(&zod::array(Some(list), 1, 6, item)?)));
    }
    if let Some(flag) = value.get("noAvatar") {
        if flag.as_bool() != Some(true) {
            return Err(Issue("Invalid input: expected true".to_owned()));
        }
        read.push(("noAvatar", Value::Bool(true)));
    }
    let mut unknown: Vec<&str> = value
        .as_object()
        .unwrap_or_default()
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !CONDITIONS.contains(name))
        .collect();
    // An object's keys that are numbers go first in JavaScript.
    unknown.sort_by_key(|name| name.parse::<u32>().ok().filter(|n| n.to_string() == *name).map_or((1, 0), |n| (0, n)));
    if !unknown.is_empty() {
        let plural = if unknown.len() > 1 { "s" } else { "" };
        let names: Vec<String> = unknown.iter().map(|name| format!("\"{name}\"")).collect();
        return Err(Issue(format!("Unrecognized key{plural}: {}", names.join(", "))));
    }
    if read.is_empty() {
        return Err(Issue("A rule needs at least one condition".to_owned()));
    }
    Ok(object(read))
}

struct Automod {
    name: Option<String>,
    enabled: bool,
    applies_to: &'static str,
    action: Option<&'static str>,
    conditions: Option<Value>,
}

/// `automodRuleInputSchema`, or its `.partial()`, which still fills the two defaults in.
fn automod(body: &Value, partial: bool) -> Result<Automod, Issue> {
    let body = zod::object(Some(body))?;
    let wanted = |name: &str| !partial || body.get(name).is_some();
    let name = body.get("name");
    let name = wanted("name").then(|| zod::trimmed(name, 1, 60).map(str::to_owned)).transpose()?;
    let enabled = maybe(body.get("enabled"), boolean)?.unwrap_or(true);
    let applies_to = maybe(body.get("appliesTo"), |v| zod::one_of(v, APPLIES_TO))?.unwrap_or("both");
    let action = wanted("action").then(|| zod::one_of(body.get("action"), ACTIONS)).transpose()?;
    let conditions = wanted("conditions").then(|| conditions(body.get("conditions"))).transpose()?;
    Ok(Automod { name, enabled, applies_to, action, conditions })
}

struct NewRule(Automod);

impl Input for NewRule {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewRule(automod(given.body, false)?))
    }
}

struct RuleChange(Automod);

impl Input for RuleChange {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(RuleChange(automod(given.body, true)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AutomodRule {
    id: String,
    name: String,
    enabled: bool,
    applies_to: String,
    action: String,
    conditions: Value,
    position: i32,
}

#[derive(Serialize)]
struct AutomodRules {
    rules: Vec<AutomodRule>,
}

#[derive(Serialize)]
struct Added {
    rule: AutomodRule,
}

fn automod_key(community: &str) -> String {
    format!("community:automod:{community}")
}

async fn automod_rules(ctx: Ctx, (): ()) -> Result<Json<AutomodRules>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    let sql = r#"select id, name, enabled, "appliesTo", action, conditions, position from community_automod_rule
        where "communityId" = $1 order by position, "createdAt", id limit $2"#;
    let rows = ctx.db.all("communityAutomodRule.list", sql, &[&community.id, &MOST_RULES]).await?;
    let mut rules = Vec::new();
    for row in &rows {
        // A row that the schema no longer takes is left out.
        let stored: Value = row.try_get(5)?;
        let Ok(conditions) = conditions(Some(&stored)) else { continue };
        rules.push(AutomodRule {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            enabled: row.try_get(2)?,
            applies_to: row.try_get(3)?,
            action: row.try_get(4)?,
            conditions,
            position: row.try_get(6)?,
        });
    }
    Ok(Json(AutomodRules { rules }))
}

async fn counted(ctx: &Ctx, name: &'static str, sql: &str, community: &str) -> Result<i64, Fail> {
    let row = ctx.db.one(name, sql, &[&community]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}

async fn log_thing(
    tx: &Tx,
    community: &str,
    actor: &str,
    action: &'static str,
    kind: &'static str,
    id: &str,
    detail: Value,
) -> Result<(), Fail> {
    let row = guard::Logged {
        community,
        actor,
        action,
        target_type: Some(kind),
        target_id: Some(id),
        detail: Some(detail),
        ..Default::default()
    };
    guard::log(tx, row).await
}

async fn add_automod(ctx: Ctx, NewRule(new): NewRule) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select count(*) from community_automod_rule where "communityId" = $1"#;
    let count = counted(&ctx, "communityAutomodRule.count", sql, &community.id).await?;
    if count >= MOST_RULES {
        return Err(refused(400, "A community can have at most 25 AutoMod rules"));
    }
    let (Some(name), Some(action), Some(conditions)) = (new.name, new.action, new.conditions) else {
        return Err(Fail::broke("a rule without its parts"));
    };
    let position = count as i32;
    let id = cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_automod_rule
        (id, "communityId", name, enabled, "appliesTo", action, conditions, position, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9)"#;
    let args: [&dyn Arg; 9] =
        [&id, &community.id, &name, &new.enabled, &new.applies_to, &action, &conditions, &position, &At::now()];
    tx.all("communityAutomodRule.create", sql, &args).await?;
    let detail = object(vec![("name", Value::String(name.clone()))]);
    log_thing(&tx, &community.id, me, "automod_created", "automod", &id, detail).await?;
    tx.commit().await?;
    ctx.cache.drop_key(&automod_key(&community.id)).await;
    let rule = AutomodRule {
        id,
        name,
        enabled: new.enabled,
        applies_to: new.applies_to.to_owned(),
        action: action.to_owned(),
        conditions,
        position,
    };
    Ok(Reply::json(&Added { rule })?.status(StatusCode::CREATED))
}

async fn edit_automod(ctx: Ctx, RuleChange(change): RuleChange) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let rule = ctx.param("ruleId");
    // The keys of what the schema gave, in its order: the two with a default are always among them.
    let fields: Vec<String> = [
        ("name", change.name.is_some()),
        ("enabled", true),
        ("appliesTo", true),
        ("action", change.action.is_some()),
        ("conditions", change.conditions.is_some()),
    ]
    .into_iter()
    .filter(|(_, there)| *there)
    .map(|(name, _)| name.to_owned())
    .collect();
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_automod_rule set name = coalesce($3, name), enabled = $4, "appliesTo" = $5,
            action = coalesce($6, action), conditions = coalesce($7, conditions), "updatedAt" = $8
        where id = $1 and "communityId" = $2 returning id"#;
    let args: [&dyn Arg; 8] = [
        &rule,
        &community.id,
        &change.name,
        &change.enabled,
        &change.applies_to,
        &change.action,
        &change.conditions,
        &At::now(),
    ];
    let found = !tx.all("communityAutomodRule.update", sql, &args).await?.is_empty();
    if found {
        let detail = object(vec![("fields", words(&fields))]);
        log_thing(&tx, &community.id, me, "automod_updated", "automod", rule, detail).await?;
    }
    tx.commit().await?;
    ctx.cache.drop_key(&automod_key(&community.id)).await;
    if !found {
        return Err(refused(404, "Rule not found"));
    }
    Ok(Json(DONE))
}

async fn remove_automod(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_automod_rule where id = $1 and "communityId" = $2 returning id, name"#;
    let rows = tx.all("communityAutomodRule.delete", sql, &[&ctx.param("ruleId"), &community.id]).await?;
    if let Some(row) = rows.first() {
        let (id, name): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let detail = object(vec![("name", Value::String(name))]);
        log_thing(&tx, &community.id, me, "automod_deleted", "automod", &id, detail).await?;
    }
    tx.commit().await?;
    ctx.cache.drop_key(&automod_key(&community.id)).await;
    if rows.is_empty() {
        return Err(refused(404, "Rule not found"));
    }
    Ok(Json(DONE))
}

// ---- flairs -------------------------------------------------------------

/// `FLAIR_MAX_PER_COMMUNITY`.
const MOST_FLAIRS: i64 = 20;
const FLAIR_COLORS: &[&str] = &["accent", "success", "warning", "danger", "neutral"];

struct NewFlair {
    name: String,
    color: &'static str,
}

impl Input for NewFlair {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        Ok(NewFlair {
            name: zod::trimmed(body.get("name"), 1, 24)?.to_owned(),
            color: maybe(body.get("color"), |v| zod::one_of(v, FLAIR_COLORS))?.unwrap_or("accent"),
        })
    }
}

#[derive(Serialize)]
pub(super) struct Flair {
    pub id: String,
    pub name: String,
    pub color: String,
}

/// `toDTO`: a colour that is none of the presets reads as the accent.
pub(super) fn flair(row: &Row) -> Result<Flair, Fail> {
    let color: String = row.try_get(2)?;
    let color = if FLAIR_COLORS.contains(&color.as_str()) { color } else { "accent".to_owned() };
    Ok(Flair { id: row.try_get(0)?, name: row.try_get(1)?, color })
}

#[derive(Serialize)]
struct OneFlair {
    flair: Flair,
}

fn flair_key(community: &str) -> String {
    format!("community:flairs:{community}")
}

fn flair_taken(fail: Fail) -> Fail {
    if fail.is_unique_violation() { refused(409, "A flair with that name already exists") } else { fail }
}

async fn add_flair(ctx: Ctx, new: NewFlair) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select count(*) from community_flair where "communityId" = $1"#;
    let count = counted(&ctx, "communityFlair.count", sql, &community.id).await?;
    if count >= MOST_FLAIRS {
        return Err(refused(400, "A community can have at most 20 flairs"));
    }
    let id = cuid();
    let made = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into community_flair (id, "communityId", name, color, position)
            values ($1, $2, $3, $4, $5)"#;
        let args: [&dyn Arg; 5] = [&id, &community.id, &new.name, &new.color, &(count as i32)];
        tx.all("communityFlair.create", sql, &args).await?;
        let detail = object(vec![("name", Value::String(new.name.clone()))]);
        log_thing(&tx, &community.id, me, "flair_created", "flair", &id, detail).await?;
        tx.commit().await
    }
    .await;
    ctx.cache.drop_key(&flair_key(&community.id)).await;
    made.map_err(flair_taken)?;
    let flair = Flair { id, name: new.name, color: new.color.to_owned() };
    Ok(Reply::json(&OneFlair { flair })?.status(StatusCode::CREATED))
}

async fn edit_flair(ctx: Ctx, new: NewFlair) -> Result<Json<OneFlair>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let id = ctx.param("flairId");
    let sql = r#"select id from community_flair where id = $1 and "communityId" = $2"#;
    if ctx.db.one("communityFlair.there", sql, &[&id, &community.id]).await?.is_none() {
        return Err(refused(404, "Flair not found"));
    }
    let changed = async {
        let tx = ctx.db.begin().await?;
        let sql = "update community_flair set name = $2, color = $3 where id = $1 returning id";
        if tx.all("communityFlair.update", sql, &[&id, &new.name, &new.color]).await?.is_empty() {
            return Err(Fail::broke("the flair is gone"));
        }
        let detail = object(vec![("name", Value::String(new.name.clone()))]);
        log_thing(&tx, &community.id, me, "flair_updated", "flair", id, detail).await?;
        tx.commit().await
    }
    .await;
    ctx.cache.drop_key(&flair_key(&community.id)).await;
    changed.map_err(flair_taken)?;
    Ok(Json(OneFlair { flair: Flair { id: id.to_owned(), name: new.name, color: new.color.to_owned() } }))
}

async fn remove_flair(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_flair where id = $1 and "communityId" = $2 returning id, name"#;
    let rows = tx.all("communityFlair.delete", sql, &[&ctx.param("flairId"), &community.id]).await?;
    if let Some(row) = rows.first() {
        let (id, name): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let detail = object(vec![("name", Value::String(name))]);
        log_thing(&tx, &community.id, me, "flair_deleted", "flair", &id, detail).await?;
    }
    tx.commit().await?;
    ctx.cache.drop_key(&flair_key(&community.id)).await;
    if rows.is_empty() {
        return Err(refused(404, "Flair not found"));
    }
    Ok(Json(DONE))
}

// ---- members ------------------------------------------------------------

/// Who is acted on, after the checks both writes share: the community, the caller's right, and that it is not the
/// owner. Gives the target's row and role.
struct Target {
    community: guard::Community,
    row: String,
    role: String,
}

async fn moderated(ctx: &Ctx, me: &str) -> Result<guard::Community, Fail> {
    let community = guard::find(ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    if !community.may_moderate() {
        return Err(Reply::code(403, "COMMUNITY_NOT_ALLOWED", "Not allowed").into());
    }
    Ok(community)
}

async fn target_of(ctx: &Ctx, community: guard::Community, user: &str) -> Result<Target, Fail> {
    let sql = r#"select id, role::text from community_member where "communityId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("communityMember.role", sql, &[&community.id, &user]).await?;
    let Some(row) = row else { return Err(Reply::code(404, "COMMUNITY_NOT_A_MEMBER", "Not a member").into()) };
    Ok(Target { community, row: row.try_get(0)?, role: row.try_get(1)? })
}

fn owner_removes_only() -> Fail {
    Reply::code(403, "COMMUNITY_MOD_REMOVE_OWNER_ONLY", "Only the owner can remove a mod").into()
}

#[derive(Serialize)]
struct RoleSet {
    success: bool,
    role: &'static str,
}

async fn set_role(ctx: Ctx, body: Value) -> Result<Json<RoleSet>, Fail> {
    let me = &ctx.me()?.id;
    let community = moderated(&ctx, me).await?;
    let user = ctx.param("userId");
    if user == community.created_by_id {
        return Err(Reply::code(400, "COMMUNITY_OWNER_ROLE_LOCKED", "The owner's role can't be changed").into());
    }
    let asked = valid::object(&body).ok().and_then(|body| body.get("role"));
    let asked = asked.and_then(|role| valid::one_of(&["MEMBER", "MOD"])(role).ok());
    let Some(role) = asked else { return Err(refused(400, "Invalid role")) };
    let actor_is_owner = community.role.as_deref() == Some("ADMIN");
    let target = target_of(&ctx, community, user).await?;
    if target.role == "ADMIN" {
        return Err(Reply::code(400, "COMMUNITY_ADMIN_ROLE_LOCKED", "Can't change an admin").into());
    }
    if target.role == "MOD" && !actor_is_owner {
        return Err(owner_removes_only());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_member set role = $2::text::"CommunityRole" where id = $1 returning id"#;
    if tx.all("communityMember.update", sql, &[&target.row, &role]).await?.is_empty() {
        return Err(Fail::broke("they have left"));
    }
    let logged = guard::Logged {
        community: &target.community.id,
        actor: me,
        action: "member_role_changed",
        target_user: Some(user),
        target_type: Some("member"),
        detail: Some(object(vec![("role", Value::String(role.to_owned()))])),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    Ok(Json(RoleSet { success: true, role }))
}

/// `markRemoved`, in the transaction that removes them: a live invite or an instant re-request cannot undo it.
pub(super) async fn mark_removed(tx: &Tx, community: &str, user: &str, by: &str) -> Result<(), Fail> {
    let sql = r#"insert into community_join_request ("communityId", "userId", status, "decidedById", "decidedAt")
        values ($1, $2, 'REMOVED', $3, $4)
        on conflict ("communityId", "userId") do update
        set status = 'REMOVED', "decidedById" = $3, "decidedAt" = $4, message = null"#;
    tx.all("communityJoinRequest.markRemoved", sql, &[&community, &user, &by, &At::now()]).await?;
    Ok(())
}

/// The membership goes, with its count and its line of history.
pub(super) async fn delete_membership(tx: &Tx, community: &str, row: &str, user: &str, by: &str) -> Result<(), Fail> {
    let sql = "delete from community_member where id = $1 returning id";
    if tx.all("communityMember.delete", sql, &[&row]).await?.is_empty() {
        return Err(Fail::broke("they have left already"));
    }
    let sql = r#"update community set "memberCount" = "memberCount" - 1 where id = $1 returning id"#;
    if tx.all("community.count", sql, &[&community]).await?.is_empty() {
        return Err(Fail::broke("the community is gone"));
    }
    mark_removed(tx, community, user, by).await?;
    let sql = r#"insert into community_member_event ("communityId", "userId", kind) values ($1, $2, 'removed')"#;
    tx.all("communityMemberEvent.create", sql, &[&community, &user]).await?;
    Ok(())
}

pub(super) async fn drop_cohosting(tx: &Tx, community: &str, user: &str) -> Result<(), Fail> {
    let sql = r#"delete from event_cohost h using event e
        where h."eventId" = e.id and h."userId" = $1 and e."communityId" = $2"#;
    tx.all("eventCohost.leave", sql, &[&user, &community]).await?;
    Ok(())
}

pub(super) async fn drop_watch(tx: &Tx, community: &str, user: &str) -> Result<(), Fail> {
    let sql = r#"delete from watch where "userId" = $1 and kind = 'community' and "targetId" = $2"#;
    tx.all("watch.leave", sql, &[&user, &community]).await?;
    Ok(())
}

async fn remove_member(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = moderated(&ctx, me).await?;
    let user = ctx.param("userId");
    if user == community.created_by_id {
        return Err(Reply::code(400, "COMMUNITY_OWNER_NOT_REMOVABLE", "The owner can't be removed").into());
    }
    let actor_is_owner = community.role.as_deref() == Some("ADMIN");
    let target = target_of(&ctx, community, user).await?;
    if target.role != "MEMBER" && !actor_is_owner {
        return Err(owner_removes_only());
    }
    let community = &target.community;
    let tx = ctx.db.begin().await?;
    delete_membership(&tx, &community.id, &target.row, user, me).await?;
    drop_cohosting(&tx, &community.id, user).await?;
    if community.is_private {
        drop_watch(&tx, &community.id, user).await?;
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "member_removed",
        target_user: Some(user),
        target_type: Some("member"),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    Ok(Json(DONE))
}

// ---- settings -------------------------------------------------------------

const LEVELS: &[&str] = &["none", "email", "account_age", "member_age"];

struct Settings {
    level: Option<&'static str>,
    value: Option<i32>,
    flair_required: Option<bool>,
    public_log: Option<bool>,
    image_alt: Option<bool>,
    stars: Option<i32>,
}

impl Input for Settings {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        let number = |name, least, most| {
            maybe(body.get(name), |v| integer(v, least, most))
                .map(|value| value.and_then(|value| i32::try_from(value).ok()))
        };
        Ok(Settings {
            level: maybe(body.get("verificationLevel"), |v| zod::one_of(v, LEVELS))?,
            value: number("verificationValue", 0, 60 * 24 * 30)?,
            flair_required: maybe(body.get("flairRequired"), boolean)?,
            public_log: maybe(body.get("publicModLog"), boolean)?,
            image_alt: maybe(body.get("requireImageAlt"), boolean)?,
            stars: number("starThreshold", 1, 100)?,
        })
    }
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub(super) struct Verification {
    pub level: &'static str,
    pub value: i32,
}

/// `normalizeVerificationRule`, of a stored or posted level and value.
pub(super) fn verification(level: &str, value: i32) -> Verification {
    let level = LEVELS.iter().find(|known| **known == level).copied().unwrap_or("none");
    let most = match level {
        "account_age" => 365,
        "member_age" => 60 * 24 * 30,
        _ => return Verification { level, value: 0 },
    };
    // `|| 1`: nought is one.
    Verification { level, value: if value == 0 { 1 } else { value }.clamp(1, most) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CommunitySettings {
    pub verification: Verification,
    pub flair_required: bool,
    pub star_threshold: i32,
    pub require_image_alt: bool,
}

/// `getCommunitySettings`.
pub(super) async fn settings_of(ctx: &Ctx, community: &str) -> Result<Option<CommunitySettings>, Fail> {
    let sql = r#"select "verificationLevel", "verificationValue", "flairRequired", "starThreshold", "requireImageAlt"
        from community where id = $1"#;
    let row = ctx.db.one("community.settings", sql, &[&community]).await?;
    row.map(|row| {
        let level: String = row.try_get(0)?;
        Ok(CommunitySettings {
            verification: verification(&level, row.try_get(1)?),
            flair_required: row.try_get(2)?,
            star_threshold: row.try_get(3)?,
            require_image_alt: row.try_get(4)?,
        })
    })
    .transpose()
}

#[derive(Serialize)]
struct SettingsSet {
    settings: CommunitySettings,
}

async fn set_settings(ctx: Ctx, asked: Settings) -> Result<Json<SettingsSet>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let tx = ctx.db.begin().await?;
    let sql = r#"select "verificationLevel", "verificationValue", "flairRequired", "starThreshold", "publicModLog",
        "requireImageAlt" from community where id = $1"#;
    let row = tx.one("community.settings", sql, &[&community.id]).await?.ok_or_else(guard::not_found)?;
    let (level, value): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
    let (flair_required, stars): (bool, i32) = (row.try_get(2)?, row.try_get(3)?);
    let (public_log, image_alt): (bool, bool) = (row.try_get(4)?, row.try_get(5)?);
    let mut changed = Vec::new();
    let mut new_level = None;
    let mut new_value = None;
    if asked.level.is_some() || asked.value.is_some() {
        let current = verification(&level, value);
        let rule = verification(asked.level.unwrap_or(current.level), asked.value.unwrap_or(current.value));
        if rule.level != level || rule.value != value {
            (new_level, new_value) = (Some(rule.level), Some(rule.value));
            changed.push("verification".to_owned());
        }
    }
    let new_flair = asked.flair_required.filter(|new| *new != flair_required);
    let new_stars = asked.stars.filter(|new| *new != stars);
    let new_public = asked.public_log.filter(|new| *new != public_log);
    let new_alt = asked.image_alt.filter(|new| *new != image_alt);
    for (name, is) in [
        ("flairRequired", new_flair.is_some()),
        ("starThreshold", new_stars.is_some()),
        ("publicModLog", new_public.is_some()),
        ("requireImageAlt", new_alt.is_some()),
    ] {
        if is {
            changed.push(name.to_owned());
        }
    }
    if !changed.is_empty() {
        let sql = r#"update community set "verificationLevel" = coalesce($2, "verificationLevel"),
                "verificationValue" = coalesce($3, "verificationValue"),
                "flairRequired" = coalesce($4, "flairRequired"), "starThreshold" = coalesce($5, "starThreshold"),
                "publicModLog" = coalesce($6, "publicModLog"), "requireImageAlt" = coalesce($7, "requireImageAlt")
            where id = $1"#;
        let args: [&dyn Arg; 7] =
            [&community.id, &new_level, &new_value, &new_flair, &new_stars, &new_public, &new_alt];
        tx.all("community.setSettings", sql, &args).await?;
        let logged = guard::Logged {
            community: &community.id,
            actor: me,
            action: "settings_changed",
            detail: Some(object(vec![("fields", words(&changed))])),
            ..Default::default()
        };
        guard::log(&tx, logged).await?;
    }
    tx.commit().await?;
    ctx.cache.drop_key(&format!("community:settings:{}", community.id)).await;
    let settings = settings_of(&ctx, &community.id).await?.ok_or_else(guard::not_found)?;
    Ok(Json(SettingsSet { settings }))
}

// ---- sisters ---------------------------------------------------------------

/// `SISTERS_MAX`.
const MOST_SISTERS: usize = 5;

struct Slugs(Vec<String>);

impl Input for Slugs {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        let slug = |value: &Value| {
            let text = value.as_str().ok_or_else(|| expected("string", Some(value)))?;
            let text = js::trim(text).to_lowercase();
            zod::text(Some(&Value::String(text.clone())), 1, 64)?;
            Ok::<_, Issue>(text)
        };
        Ok(Slugs(zod::array(body.get("slugs"), 0, MOST_SISTERS, slug)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sister {
    slug: String,
    name: String,
    icon: Option<String>,
    color: Option<String>,
    member_count: i32,
    mutual: bool,
}

/// `getSisters`: the links to communities anybody may find, and whether each links back.
pub(super) async fn sisters_of(ctx: &Ctx, community: &str) -> Result<Vec<Sister>, Fail> {
    let sql = r#"select c.slug, c.name, c.icon, c.color, c."memberCount",
            exists (select 1 from community_sister b where b."communityId" = c.id and b."relatedCommunityId" = $1)
        from community_sister s join community c on c.id = s."relatedCommunityId"
        where s."communityId" = $1 and not c."isPrivate" and c."delistedAt" is null
        order by s.position, s."relatedCommunityId" limit 5"#;
    let rows = ctx.db.all("communitySister.list", sql, &[&community]).await?;
    rows.iter()
        .map(|row| {
            Ok(Sister {
                slug: row.try_get(0)?,
                name: row.try_get(1)?,
                icon: row.try_get(2)?,
                color: row.try_get(3)?,
                member_count: row.try_get(4)?,
                mutual: row.try_get(5)?,
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Sisters {
    sisters: Vec<Sister>,
}

async fn set_sisters(ctx: Ctx, Slugs(slugs): Slugs) -> Result<Json<Sisters>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let mut unique: Vec<String> = Vec::new();
    for slug in slugs {
        if !unique.contains(&slug) {
            unique.push(slug);
        }
    }
    let sql = r#"select id, slug, "isPrivate" from community where slug = any($1)"#;
    let rows = ctx.db.all("community.bySlugs", sql, &[&unique]).await?;
    if rows.len() != unique.len() {
        return Err(refused(404, "Community not found"));
    }
    let mut targets: HashMap<String, String> = HashMap::new();
    let mut private = false;
    for row in &rows {
        targets.insert(row.try_get(1)?, row.try_get(0)?);
        private |= row.try_get::<_, bool>(2)?;
    }
    if targets.values().any(|id| *id == community.id) {
        return Err(refused(400, "A community can't be its own sister"));
    }
    if private {
        return Err(refused(400, "Private communities can't be linked"));
    }
    let related: Vec<String> = unique.iter().filter_map(|slug| targets.get(slug).cloned()).collect();
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_sister where "communityId" = $1"#;
    tx.all("communitySister.deleteMany", sql, &[&community.id]).await?;
    for (position, id) in related.iter().enumerate() {
        let sql = r#"insert into community_sister ("communityId", "relatedCommunityId", position)
            values ($1, $2, $3)"#;
        tx.all("communitySister.create", sql, &[&community.id, id, &(position as i32)]).await?;
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "sisters_changed",
        detail: Some(object(vec![("slugs", words(&unique))])),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    for id in std::iter::once(&community.id).chain(&related) {
        ctx.cache.drop_key(&format!("community:sisters:{id}")).await;
    }
    Ok(Json(Sisters { sisters: sisters_of(&ctx, &community.id).await? }))
}

// ---- onboarding -------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Choice {
    id: String,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    role_tag: Option<String>,
    flair_ids: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct Question {
    pub id: String,
    prompt: String,
    options: Vec<Choice>,
}

/// `parseOptions`: what of a stored list is a choice.
fn choices(raw: &Value) -> Vec<Choice> {
    let text = |value: &Value, name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
    raw.as_array()
        .unwrap_or_default()
        .iter()
        .filter_map(|choice| {
            let flairs = choice.get("flairIds").and_then(Value::as_array).unwrap_or_default();
            Some(Choice {
                id: text(choice, "id")?,
                label: text(choice, "label")?,
                role_tag: text(choice, "roleTag"),
                flair_ids: flairs.iter().filter_map(|id| id.as_str().map(str::to_owned)).collect(),
            })
        })
        .collect()
}

/// `getOnboardingQuestions`.
pub(super) async fn questions_of(ctx: &Ctx, community: &str) -> Result<Vec<Question>, Fail> {
    let sql = r#"select id, prompt, options from community_onboarding_question where "communityId" = $1
        order by position, id limit 5"#;
    let rows = ctx.db.all("communityOnboardingQuestion.list", sql, &[&community]).await?;
    rows.iter()
        .map(|row| Ok(Question { id: row.try_get(0)?, prompt: row.try_get(1)?, options: choices(&row.try_get(2)?) }))
        .collect()
}

#[derive(Serialize)]
struct Questions {
    questions: Vec<Question>,
}

async fn questions(ctx: Ctx, (): ()) -> Result<Json<Questions>, Fail> {
    let community = guard::moderator(&ctx, ctx.param("slug"), &ctx.me()?.id).await?;
    Ok(Json(Questions { questions: questions_of(&ctx, &community.id).await? }))
}

struct NewChoice {
    label: String,
    role_tag: Option<String>,
    flair_ids: Vec<String>,
}

struct NewQuestion {
    prompt: String,
    options: Vec<NewChoice>,
}

fn new_choice(value: &Value) -> Result<NewChoice, Issue> {
    let value = zod::object(Some(value))?;
    let flair = |value| zod::text(Some(value), 0, 64).map(str::to_owned);
    Ok(NewChoice {
        label: zod::trimmed(value.get("label"), 1, 40)?.to_owned(),
        role_tag: maybe(value.get("roleTag"), |v| zod::trimmed(v, 1, 24))?.map(str::to_owned),
        flair_ids: maybe(value.get("flairIds"), |v| zod::array(v, 0, 5, flair))?.unwrap_or_default(),
    })
}

fn new_question(value: &Value) -> Result<NewQuestion, Issue> {
    let value = zod::object(Some(value))?;
    Ok(NewQuestion {
        prompt: zod::trimmed(value.get("prompt"), 1, 140)?.to_owned(),
        options: zod::array(value.get("options"), 2, 6, new_choice)?,
    })
}

struct NewQuestions(Vec<NewQuestion>);

impl Input for NewQuestions {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        Ok(NewQuestions(zod::array(body.get("questions"), 0, 5, new_question)?))
    }
}

/// The ids of a community's flairs, as `listFlairs` gives them.
async fn flair_ids(ctx: &Ctx, community: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select id from community_flair where "communityId" = $1 order by position, "createdAt", id limit 21"#;
    let rows = ctx.db.all("communityFlair.ids", sql, &[&community]).await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

async fn set_questions(ctx: Ctx, NewQuestions(new): NewQuestions) -> Result<Json<Questions>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let valid = flair_ids(&ctx, &community.id).await?;
    let count = new.len();
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_onboarding_question where "communityId" = $1"#;
    tx.all("communityOnboardingQuestion.deleteMany", sql, &[&community.id]).await?;
    for (at, question) in new.into_iter().enumerate() {
        let options = question.options.into_iter().enumerate().map(|(n, choice)| {
            let mut fields = vec![("id", Value::String(format!("o{}", n + 1))), ("label", Value::String(choice.label))];
            if let Some(tag) = choice.role_tag {
                fields.push(("roleTag", Value::String(tag)));
            }
            let mut flairs: Vec<String> = Vec::new();
            for id in choice.flair_ids {
                if valid.contains(&id) && !flairs.contains(&id) {
                    flairs.push(id);
                }
            }
            fields.push(("flairIds", words(&flairs)));
            object(fields)
        });
        let options = Value::Array(options.collect());
        let sql = r#"insert into community_onboarding_question (id, "communityId", prompt, position, options)
            values ($1, $2, $3, $4, $5)"#;
        let args: [&dyn Arg; 5] = [&cuid(), &community.id, &question.prompt, &(at as i32), &options];
        tx.all("communityOnboardingQuestion.create", sql, &args).await?;
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "onboarding_changed",
        detail: Some(object(vec![("questions", Value::Number(count as f64))])),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    ctx.cache.drop_key(&format!("community:onboarding:{}", community.id)).await;
    Ok(Json(Questions { questions: questions_of(&ctx, &community.id).await? }))
}

struct Answers(Vec<(String, String)>);

impl Input for Answers {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        let answer = |value| {
            let value = zod::object(Some(value))?;
            Ok::<_, Issue>((
                zod::text(value.get("questionId"), 0, 64)?.to_owned(),
                zod::text(value.get("optionId"), 0, 40)?.to_owned(),
            ))
        };
        Ok(Answers(zod::array(body.get("answers"), 1, 5, answer)?))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Granted {
    role_tags: Vec<String>,
    followed_flair_ids: Vec<String>,
}

fn union(into: &mut Vec<String>, more: impl IntoIterator<Item = String>) {
    for one in more {
        if !into.contains(&one) {
            into.push(one);
        }
    }
}

async fn answer_questions(ctx: Ctx, Answers(answers): Answers) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::member(&ctx, ctx.param("slug"), me).await?;
    let sql = r#"select id, coalesce("roleTags", '{}'), coalesce("followedFlairIds", '{}') from community_member
        where "communityId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("communityMember.tags", sql, &[&community.id, me]).await?;
    let row = row.ok_or_else(|| refused(404, "Join the community first"))?;
    let member: String = row.try_get(0)?;
    let (old_tags, old_follows): (Vec<String>, Vec<String>) = (row.try_get(1)?, row.try_get(2)?);
    let questions = questions_of(&ctx, &community.id).await?;
    let mut seen: Vec<&str> = Vec::new();
    let mut picks: Vec<(&str, &Choice)> = Vec::new();
    for (question, option) in &answers {
        let found = questions.iter().find(|known| known.id == *question);
        let found = found.and_then(|known| Some((known, known.options.iter().find(|o| o.id == *option)?)));
        let Some((known, choice)) = found else { return Err(refused(400, "Unknown question or option")) };
        if seen.contains(&known.id.as_str()) {
            return Err(refused(400, "Duplicate answer"));
        }
        seen.push(&known.id);
        picks.push((&known.id, choice));
    }
    let valid = flair_ids(&ctx, &community.id).await?;
    let (mut tags, mut follows) = (Vec::new(), Vec::new());
    union(&mut tags, old_tags);
    union(&mut follows, old_follows);
    for (_, choice) in &picks {
        union(&mut tags, choice.role_tag.clone().filter(|tag| !tag.is_empty()));
        union(&mut follows, choice.flair_ids.iter().filter(|id| valid.contains(id)).cloned());
    }
    let stored = async {
        let tx = ctx.db.begin().await?;
        for (question, choice) in &picks {
            let sql = r#"insert into community_onboarding_answer
                (id, "communityId", "questionId", "userId", "optionId") values ($1, $2, $3, $4, $5)"#;
            let args: [&dyn Arg; 5] = [&cuid(), &community.id, question, me, &choice.id];
            tx.all("communityOnboardingAnswer.create", sql, &args).await?;
        }
        let sql = r#"update community_member set "roleTags" = $2, "followedFlairIds" = $3 where id = $1 returning id"#;
        let args: [&dyn Arg; 3] = [
            &member,
            &tags.iter().take(20).cloned().collect::<Vec<_>>(),
            &follows.iter().take(20).cloned().collect::<Vec<_>>(),
        ];
        if tx.all("communityMember.setTags", sql, &args).await?.is_empty() {
            return Err(Fail::broke("they have left"));
        }
        tx.commit().await
    }
    .await;
    stored.map_err(|fail| {
        if fail.is_unique_violation() { refused(409, "You have already answered these questions") } else { fail }
    })?;
    Ok(Reply::json(&Granted { role_tags: tags, followed_flair_ids: follows })?.status(StatusCode::CREATED))
}

// ---- what the community's page asks after it has painted ------------------

#[derive(Serialize)]
struct RuleShown {
    id: String,
    position: i32,
    title: String,
    description: Option<String>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Posting {
    Allowed {
        ok: bool,
    },
    #[serde(rename_all = "camelCase")]
    Held {
        ok: bool,
        reason: &'static str,
        remaining_ms: Option<i64>,
        value: i32,
        message: String,
    },
}

/// `checkVerification`: whether the community's requirement lets this member post now.
fn posting(rule: &Verification, verified: bool, account: At, joined: Option<At>, now: At) -> Posting {
    let held = |reason, remaining_ms, value, message| Posting::Held { ok: false, reason, remaining_ms, value, message };
    let plural = if rule.value == 1 { "" } else { "s" };
    match rule.level {
        "email" if !verified => {
            held("email", None, 0, "This community requires a verified email address to post.".to_owned())
        }
        "account_age" => {
            let remaining = account.0 + i64::from(rule.value) * js::DAY - now.0;
            if remaining <= 0 {
                return Posting::Allowed { ok: true };
            }
            let days = rule.value;
            let message = format!("This community requires an account at least {days} day{plural} old to post.");
            held("account_age", Some(remaining), days, message)
        }
        "member_age" => {
            let need = i64::from(rule.value) * 60_000;
            let Some(joined) = joined else {
                let message = "Join the community to post in it.".to_owned();
                return held("member_age", Some(need), rule.value, message);
            };
            let remaining = joined.0 + need - now.0;
            if remaining <= 0 {
                return Posting::Allowed { ok: true };
            }
            let minutes = rule.value;
            let message = format!("New members can post after {minutes} minute{plural} in the community.");
            held("member_age", Some(remaining), minutes, message)
        }
        _ => Posting::Allowed { ok: true },
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Membership {
    joined_at: At,
    followed_flair_ids: Vec<String>,
    role_tags: Vec<String>,
    onboarding: Vec<Question>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    flairs: Vec<Flair>,
    flair_required: bool,
    star_threshold: i32,
    verification: Verification,
    posting: Posting,
    sisters: Vec<Sister>,
    rules: Vec<RuleShown>,
    rules_require_agreement: bool,
    public_mod_log: bool,
    require_image_alt: bool,
    delisted_reason: Option<String>,
    member: Option<Membership>,
}

async fn extras(ctx: Ctx, (): ()) -> Result<Json<Extras>, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = r#"select id, "isPrivate", "rulesRequireAgreement", "publicModLog", "delistedAt" is not null,
        "delistedReason" from community where slug = $1"#;
    let row = ctx.db.one("community.extras", sql, &[&ctx.param("slug")]).await?.ok_or_else(guard::not_found)?;
    let id: String = row.try_get(0)?;
    let private: bool = row.try_get(1)?;
    let settings = settings_of(&ctx, &id).await?.ok_or_else(guard::not_found)?;
    let sql = r#"select id, name, color from community_flair where "communityId" = $1
        order by position, "createdAt", id limit 21"#;
    let flairs = ctx.db.all("communityFlair.list", sql, &[&id]).await?;
    let sisters = sisters_of(&ctx, &id).await?;
    let sql = r#"select id, position + 1, title, description from community_rule where "communityId" = $1
        order by position, "createdAt", id limit 15"#;
    let rules = ctx.db.all("communityRule.list", sql, &[&id]).await?;
    let mut member = None;
    if let Some(viewer) = &viewer {
        let sql = r#"select role::text, "joinedAt", coalesce("followedFlairIds", '{}'), coalesce("roleTags", '{}')
            from community_member where "communityId" = $1 and "userId" = $2"#;
        member = ctx.db.one("communityMember.extras", sql, &[&id, viewer]).await?;
    }
    if private && member.is_none() {
        return Err(guard::not_found());
    }
    let role: Option<String> = member.as_ref().map(|row| row.try_get(0)).transpose()?;
    let moderates = matches!(role.as_deref(), Some("MOD" | "ADMIN"));
    let joined: Option<At> = member.as_ref().map(|row| row.try_get(1)).transpose()?;
    let mut status = Posting::Allowed { ok: true };
    if let Some(user) = ctx.member()
        && !moderates
    {
        let sql = r#"select "emailVerified", "createdAt" from "user" where id = $1"#;
        if let Some(row) = ctx.db.one("user.verification", sql, &[&user.id]).await? {
            let verified: Option<bool> = row.try_get(0)?;
            let rule = &settings.verification;
            status = posting(rule, verified == Some(true), row.try_get(1)?, joined, At::now());
        }
    }
    let member = match (member, viewer) {
        (Some(row), Some(viewer)) => {
            let mut onboarding = questions_of(&ctx, &id).await?;
            if !onboarding.is_empty() {
                let sql = r#"select "questionId" from community_onboarding_answer
                    where "communityId" = $1 and "userId" = $2 order by id limit 5"#;
                let answered = ctx.db.all("communityOnboardingAnswer.mine", sql, &[&id, &viewer]).await?;
                let answered = answered.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
                onboarding.retain(|question| !answered.contains(&question.id));
            }
            Some(Membership {
                joined_at: row.try_get(1)?,
                followed_flair_ids: row.try_get(2)?,
                role_tags: row.try_get(3)?,
                onboarding,
            })
        }
        _ => None,
    };
    let delisted: bool = row.try_get(4)?;
    let reason: Option<String> = row.try_get(5)?;
    let rule = |row: &Row| {
        Ok(RuleShown {
            id: row.try_get(0)?,
            position: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
        })
    };
    Ok(Json(Extras {
        flairs: flairs.iter().map(flair).collect::<Result<_, Fail>>()?,
        flair_required: settings.flair_required,
        star_threshold: settings.star_threshold,
        verification: settings.verification,
        posting: status,
        sisters,
        rules: rules.iter().map(rule).collect::<Result<_, Fail>>()?,
        rules_require_agreement: row.try_get(2)?,
        public_mod_log: row.try_get(3)?,
        require_image_alt: settings.require_image_alt,
        delisted_reason: (moderates && delisted).then(|| reason.unwrap_or_default()),
        member,
    }))
}

// ---- pinned posts -------------------------------------------------------

/// `PIN_LIMIT`.
const MOST_PINS: usize = 3;

struct Pinned(String);

impl Input for Pinned {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        Ok(Pinned(zod::text(body.get("postId"), 1, 64)?.to_owned()))
    }
}

struct Order(Vec<String>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = body_of(&given)?;
        let id = |value| zod::text(Some(value), 1, 64).map(str::to_owned);
        Ok(Order(zod::array(body.get("postIds"), 1, MOST_PINS, id)?))
    }
}

#[derive(Serialize)]
struct Pins {
    order: Vec<String>,
}

async fn pins_locked(ctx: &Ctx, community: &str) -> Result<Tx, Fail> {
    let tx = ctx.db.begin().await?;
    let key = format!("community-pins:{community}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(tx)
}

/// Why a pin is not taken (`PinError`). Its codes are the pins' own, not the site's.
#[derive(Serialize)]
struct NoPin {
    error: &'static str,
    code: &'static str,
}

fn no_pin(status: StatusCode, code: &'static str, error: &'static str) -> Result<Reply, Fail> {
    Ok(Reply::json(&NoPin { error, code })?.status(status))
}

/// The pins whose posts are live, in the moderators' order, with each its place.
async fn live_pins(tx: &Tx, community: &str) -> Result<Vec<(String, i32)>, Fail> {
    let sql = r#"select c."postId", c.position from community_pinned_post c join rmheet p on p.id = c."postId"
        where c."communityId" = $1 and p."deletedAt" is null order by c.position, c."postId""#;
    let rows = tx.all("communityPinnedPost.live", sql, &[&community]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

async fn place(tx: &Tx, community: &str, post: &str, position: usize) -> Result<(), Fail> {
    let sql = r#"update community_pinned_post set position = $3 where "communityId" = $1 and "postId" = $2
        returning 1"#;
    if tx.all("communityPinnedPost.place", sql, &[&community, &post, &(position as i32)]).await?.is_empty() {
        return Err(Fail::broke("the pin is gone"));
    }
    Ok(())
}

async fn pin(ctx: Ctx, Pinned(post): Pinned) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let tx = pins_locked(&ctx, &community.id).await?;
    let sql = r#"select "userId" from rmheet where id = $1 and "communityId" = $2 and "threadRootId" is null
        and "deletedAt" is null and audience = 'PUBLIC'"#;
    let Some(row) = tx.one("rmhark.pinnable", sql, &[&post, &community.id]).await? else {
        return no_pin(StatusCode::NOT_FOUND, "not_found", "Not found");
    };
    let author: String = row.try_get(0)?;
    let mut order: Vec<String> = live_pins(&tx, &community.id).await?.into_iter().map(|(id, _)| id).collect();
    if order.contains(&post) {
        return Reply::json(&Pins { order });
    }
    if order.len() >= MOST_PINS {
        return no_pin(StatusCode::CONFLICT, "pin_limit", "A community can pin three posts. Unpin one first.");
    }
    let sql = r#"insert into community_pinned_post ("communityId", "postId", position, "pinnedById")
        values ($1, $2, $3, $4)"#;
    let args: [&dyn Arg; 4] = [&community.id, &post, &(order.len() as i32), me];
    tx.all("communityPinnedPost.create", sql, &args).await?;
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "post_pinned",
        target_user: Some(&author),
        target_type: Some("post"),
        target_id: Some(&post),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    order.push(post.clone());
    if author != *me {
        // Once for each post: an unpin and a re-pin do not tell the author again.
        let sql = r#"select 1 from notification where "userId" = $1 and type = 'SYSTEM'
            and "entityType" = 'community-pin' and "entityId" = $2 limit 1"#;
        match ctx.db.one("notification.pinTold", sql, &[&author, &post]).await {
            Ok(Some(_)) => {}
            Ok(None) => {
                let link = format!("/c/{}", community.slug);
                let notice = Notice {
                    entity: Some(("community-pin", &post)),
                    preview: Preview::key("community-pin", vec![("community", community.name.as_str().into())]),
                    link: Some(&link),
                    ..Notice::new(&author, Type::System)
                };
                notify::create(&ctx.app, &notice).await;
            }
            Err(error) => eprintln!("[api] community pins: author notice: {error:?}"),
        }
    }
    Reply::json(&Pins { order })
}

async fn unpin(ctx: Ctx, (): ()) -> Result<Json<Pins>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let post = ctx.param("postId");
    let tx = pins_locked(&ctx, &community.id).await?;
    let sql = r#"select 1 from community_pinned_post where "communityId" = $1 and "postId" = $2"#;
    if tx.one("communityPinnedPost.one", sql, &[&community.id, &post]).await?.is_none() {
        let sql = r#"select "postId" from community_pinned_post where "communityId" = $1 order by position, "postId""#;
        let rows = tx.all("communityPinnedPost.all", sql, &[&community.id]).await?;
        let order = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?;
        tx.commit().await?;
        return Ok(Json(Pins { order }));
    }
    let sql = r#"select "userId" from rmheet where id = $1"#;
    let row = tx.one("rmhark.author", sql, &[&post]).await?;
    let author: Option<String> = row.map(|row| row.try_get(0)).transpose()?;
    let sql = r#"delete from community_pinned_post where "communityId" = $1 and "postId" = $2"#;
    tx.all("communityPinnedPost.delete", sql, &[&community.id, &post]).await?;
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "post_unpinned",
        target_user: author.as_deref(),
        target_type: Some("post"),
        target_id: Some(post),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    // The later ones move up a place.
    let mut order = Vec::new();
    for (at, (id, position)) in live_pins(&tx, &community.id).await?.into_iter().enumerate() {
        if usize::try_from(position).ok() != Some(at) {
            place(&tx, &community.id, &id, at).await?;
        }
        order.push(id);
    }
    tx.commit().await?;
    Ok(Json(Pins { order }))
}

async fn reorder_pins(ctx: Ctx, Order(wanted): Order) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let tx = pins_locked(&ctx, &community.id).await?;
    let current: Vec<String> = live_pins(&tx, &community.id).await?.into_iter().map(|(id, _)| id).collect();
    let each_once = wanted.iter().enumerate().all(|(at, id)| !wanted[..at].contains(id));
    if wanted.len() != current.len() || !each_once || !wanted.iter().all(|id| current.contains(id)) {
        let why = "The pinned posts changed. Reload and try again.";
        return no_pin(StatusCode::CONFLICT, "order_mismatch", why);
    }
    if wanted == current {
        return Reply::json(&Pins { order: current });
    }
    for (at, post) in wanted.iter().enumerate() {
        place(&tx, &community.id, post, at).await?;
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "pins_reordered",
        target_type: Some("post"),
        detail: Some(object(vec![("count", Value::Number(wanted.len() as f64))])),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    Reply::json(&Pins { order: wanted })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_as_node_makes_it() {
        assert_eq!(slugify("  The Night-Owls!! "), "the-night-owls");
        assert_eq!(slugify("日本"), "");
    }

    #[test]
    fn a_partial_rule_still_has_its_defaults() {
        let read = automod(&Value::parse(b"{}").unwrap(), true).unwrap();
        assert!(read.enabled && read.applies_to == "both" && read.name.is_none());
    }

    #[test]
    fn a_rule_of_nothing_is_refused_as_zod_says_it() {
        let said = |json: &str| conditions(Some(&Value::parse(json.as_bytes()).unwrap())).unwrap_err().0;
        assert_eq!(said(r#"{"zz":1,"3":2}"#), r#"Unrecognized keys: "3", "zz""#);
        assert_eq!(said("{}"), "A rule needs at least one condition");
    }

    #[test]
    fn a_requirement_is_kept_in_range() {
        assert_eq!(verification("account_age", 0).value, 1);
        assert_eq!(verification("member_age", 90_000).value, 43_200);
        assert_eq!(verification("odd", 5), Verification { level: "none", value: 0 });
    }
}
