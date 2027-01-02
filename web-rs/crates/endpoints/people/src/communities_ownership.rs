//! Who gets in, who is kept out and who owns a community: asking to join and the answer, reports to the moderators,
//! bans and timeouts, and the handover of ownership
//! (`lib/communities/api/communities.$slug.{join-request,join-requests,report,bans,handover}*.server.ts` and
//! `join-requests.server.ts`, `rules.server.ts`, `bans.server.ts`, `handover.server.ts`).

use hmac::{Hmac, KeyInit, Mac};
use http::{Method, StatusCode};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio_postgres::Row;

use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY, Json as Value};
use crate::limit::{Limit, READ, WRITE};
use crate::notify::{self, Notice, Param, Preview, Type};
use crate::reply::{Json, Reply};
use crate::valid::{object, one_of, text, trimmed};
use crate::{visible, zod};

use super::communities_admin::{delete_membership, drop_cohosting, drop_watch};
use super::communities_join::counted;
use super::community_guard as guard;

pub fn endpoints() -> Vec<Endpoint> {
    let asking = Limit::new("community-join-request", 10.0, 60 * 60 * 1000).by_member();
    let reporting =
        Limit::new("community-rule-report", 10.0, 60 * 60 * 1000).saying("Too many reports. Please try again later.");
    vec![
        endpoint(Method::POST, "/api/communities/$slug/join-request", ask).limit(asking).empty_body(),
        endpoint(Method::POST, "/api/communities/$slug/join-requests/$id", decide).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/report", report).limit(reporting),
        endpoint(Method::POST, "/api/communities/$slug/bans", ban).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/bans/$banId", lift).limit(WRITE),
        endpoint(Method::GET, "/api/communities/$slug/handover", handover).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/handover", offer).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/handover", withdraw_offer).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/handover/respond", respond).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

/// A notice of the site's own about the community, with its page to go to.
async fn tell(
    ctx: &Ctx,
    user: &str,
    actor: Option<&str>,
    entity: (&str, &str),
    preview: (&str, Vec<(&str, Param)>),
    link: Option<&str>,
    dedupe: bool,
) {
    let notice = Notice {
        actor,
        entity: Some(entity),
        preview: Preview::key(preview.0, preview.1),
        link,
        dedupe_unread: dedupe,
        ..Notice::new(user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
}

// ---- asking to join ---------------------------------------------------

struct Asking(Option<String>);

impl Input for Asking {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let message = fields.maybe("message", trimmed(0..=280))?;
        Ok(Asking(message.filter(|message| !message.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Asked {
    success: bool,
    status: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Later {
    error: &'static str,
    retry_at: At,
}

/// Whether the removal decided at `decided` was a ban's, and that ban has since ended.
async fn removal_was_ended_ban(ctx: &Ctx, community: &str, user: &str, decided: At) -> Result<bool, Fail> {
    let sql = r#"select "endsAt", "liftedAt" from community_ban
        where "communityId" = $1 and "userId" = $2 and kind = 'ban' and "createdAt" >= $3 and "createdAt" <= $4
        order by "createdAt" desc limit 1"#;
    let args: [&dyn Arg; 4] = [&community, &user, &decided.plus(-60_000), &decided.plus(60_000)];
    let Some(row) = ctx.db.one("communityBan.ofRemoval", sql, &args).await? else { return Ok(false) };
    let (ends, lifted): (Option<At>, Option<At>) = (row.try_get(0)?, row.try_get(1)?);
    Ok(lifted.is_some() || ends.is_some_and(|ends| ends.0 <= At::now().0))
}

async fn ask(ctx: Ctx, Asking(message): Asking) -> Result<Reply, Fail> {
    let me = ctx.me()?;
    let community = guard::find(&ctx, ctx.param("slug"), Some(&me.id)).await?.ok_or_else(guard::not_found)?;
    if !community.is_private {
        return Ok(Reply::code(400, "COMMUNITY_IS_OPEN", "This community is open: just join it"));
    }
    if let Some(held) = guard::sanction(&ctx, &community.id, &me.id).await? {
        return held.refusal();
    }
    if community.role.is_some() {
        return Ok(Reply::code(409, "COMMUNITY_ALREADY_MEMBER", "You are already a member"));
    }
    let sql = r#"select status::text, "decidedAt" from community_join_request
        where "communityId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("communityJoinRequest.own", sql, &[&community.id, &me.id]).await?;
    if let Some(row) = existing {
        let status: String = row.try_get(0)?;
        let decided: Option<At> = row.try_get(1)?;
        if status == "PENDING" {
            return Reply::json(&Asked { success: true, status: "PENDING" });
        }
        let ended = match decided {
            Some(decided) if status == "REMOVED" => removal_was_ended_ban(&ctx, &community.id, &me.id, decided).await?,
            _ => false,
        };
        let cooldown = match status.as_str() {
            _ if ended => 0,
            "DENIED" | "REMOVED" => 7 * DAY,
            "CANCELLED" => 60 * 60 * 1000,
            _ => 0,
        };
        if let Some(decided) = decided.filter(|_| cooldown > 0) {
            let retry_at = decided.plus(cooldown);
            if retry_at.0 > At::now().0 {
                let later = Later { error: "You can ask again later", retry_at };
                return Ok(Reply::json(&later)?.status(StatusCode::TOO_MANY_REQUESTS));
            }
        }
    }
    let sql = r#"insert into community_join_request ("communityId", "userId", message) values ($1, $2, $3)
        on conflict ("communityId", "userId") do update
        set status = 'PENDING', message = $3, "decidedById" = null, "decidedAt" = null, "createdAt" = $4"#;
    let args: [&dyn Arg; 4] = [&community.id, &me.id, &message, &At::now()];
    ctx.db.all("communityJoinRequest.ask", sql, &args).await?;
    let sql = r#"select "userId" from community_member where "communityId" = $1 and role in ('ADMIN', 'MOD')
        order by id limit 50"#;
    let moderators = ctx.db.all("communityMember.moderatorIds", sql, &[&community.id]).await?;
    let name = me.name.as_deref().unwrap_or("Someone");
    let link = format!("/c/{}", community.slug);
    for row in &moderators {
        let moderator: String = row.try_get(0)?;
        let preview =
            ("community-join-asked", vec![("name", name.into()), ("community", community.name.as_str().into())]);
        let entity = ("community-join-request", community.id.as_str());
        tell(&ctx, &moderator, Some(&me.id), entity, preview, Some(&link), true).await;
    }
    Reply::json(&Asked { success: true, status: "PENDING" })
}

struct Decision(&'static str);

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Decision(object(given.body)?.must("decision", one_of(&["approve", "deny"]))?))
    }
}

#[derive(Serialize)]
struct Decided {
    success: bool,
    decision: &'static str,
}

async fn decide(ctx: Ctx, Decision(decision): Decision) -> Result<Json<Decided>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let id = ctx.param("id");
    let number = id.parse::<i64>().ok().filter(|_| id.len() <= 18 && id.bytes().all(|b| b.is_ascii_digit()));
    let Some(number) = number else { return Err(guard::not_found()) };
    let sql = r#"select "userId" from community_join_request
        where id = $1 and "communityId" = $2 and status = 'PENDING'"#;
    let row = ctx.db.one("communityJoinRequest.pending", sql, &[&number, &community.id]).await?;
    let requester: String = row.ok_or_else(guard::not_found)?.try_get(0)?;
    let approve = decision == "approve";
    // A request made before a ban is not approvable into membership.
    if approve && guard::sanction(&ctx, &community.id, &requester).await?.is_some() {
        return Err(guard::not_found());
    }
    let tx = ctx.db.begin().await?;
    let status = if approve { "APPROVED" } else { "DENIED" };
    let sql = r#"update community_join_request
        set status = $3::text::"CommunityJoinRequestStatus", "decidedById" = $4, "decidedAt" = $5
        where id = $1 and "communityId" = $2 and status = 'PENDING' returning 1"#;
    let args: [&dyn Arg; 5] = [&number, &community.id, &status, me, &At::now()];
    if tx.all("communityJoinRequest.decide", sql, &args).await?.is_empty() {
        return Err(guard::not_found());
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: if approve { "join_request_approved" } else { "join_request_denied" },
        target_user: Some(&requester),
        target_type: Some("request"),
        target_id: Some(&number.to_string()),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    if approve {
        let sql = r#"insert into community_member (id, "communityId", "userId") values ($1, $2, $3)
            on conflict do nothing returning id"#;
        if !tx.all("communityMember.createMany", sql, &[&cuid(), &community.id, &requester]).await?.is_empty() {
            counted(&tx, &community.id, &requester, true).await?;
        }
    }
    tx.commit().await?;
    let key = if approve { "community-join-approved" } else { "community-join-declined" };
    let link = format!("/c/{}", community.slug);
    let preview = (key, vec![("community", community.name.as_str().into())]);
    let entity = ("community-join-decision", community.id.as_str());
    tell(&ctx, &requester, Some(me), entity, preview, Some(&link), false).await;
    Ok(Json(Decided { success: true, decision }))
}

// ---- reports to the moderators ----------------------------------------

struct Reported {
    post: String,
    rule: String,
}

impl Input for Reported {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = zod::object(Some(given.body))?;
        Ok(Reported {
            post: zod::text(body.get("postId"), 1, 64)?.to_owned(),
            rule: zod::text(body.get("ruleId"), 1, 64)?.to_owned(),
        })
    }
}

struct Rule {
    id: String,
    position: i32,
    title: String,
}

async fn rule_of(ctx: &Ctx, community: &str, rule: &str) -> Result<Option<Rule>, Fail> {
    let sql = r#"select id, position + 1, title from community_rule where id = $1 and "communityId" = $2"#;
    let row = ctx.db.one("communityRule.byId", sql, &[&rule, &community]).await?;
    row.map(|row| Ok(Rule { id: row.try_get(0)?, position: row.try_get(1)?, title: row.try_get(2)? })).transpose()
}

fn mac(key: &[u8], value: &[u8]) -> Result<Vec<u8>, Fail> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(Fail::broke)?;
    mac.update(value);
    Ok(mac.finalize().into_bytes().to_vec())
}

/// `hashScoped` of `secret`, or of no secret.
fn hash_scoped(secret: Option<&str>, context: &str, value: &str) -> Result<String, Fail> {
    let bytes = match secret {
        Some(secret) => {
            let key = mac(secret.as_bytes(), format!("rmh-scoped-hash-v1:{context}").as_bytes())?;
            mac(&key, value.as_bytes())?
        }
        None => Sha256::digest(format!("{context}\0{value}").as_bytes()).to_vec(),
    };
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    success: bool,
    already_reported: bool,
}

async fn report(ctx: Ctx, given: Reported) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::readable(&ctx, ctx.param("slug"), Some(me)).await?;
    let Some(rule) = rule_of(&ctx, &community.id, &given.rule).await? else {
        return Ok(Reply::error(404, "Rule not found"));
    };
    let mut sql = Sql::new(r#"select p."userId", p.content from rmheet p where p.id = "#);
    let (post, home) = (sql.arg(given.post.clone()), sql.arg(community.id.clone()));
    sql.push(&format!(r#"{post} and p."communityId" = {home} and p."deletedAt" is null"#));
    visible::audience(&mut sql, "p", Some(me));
    visible::community(&mut sql, "p", Some(me));
    let Some(row) = sql.one(&ctx.db, "rmhark.reportable").await? else {
        return Ok(Reply::error(404, "Post not found"));
    };
    let (author, content): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let secret = ["IP_HASH_SECRET", "BETTER_AUTH_SECRET"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()));
    let context = format!("community-report:{}", community.id);
    let value = format!("{me}\0{}\0{}", given.post, given.rule);
    let mut key = hash_scoped(secret.as_deref(), &context, &value)?;
    key.truncate(32);

    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("community-report:{}:{}", given.post, given.rule)).await?;
    let sql = r#"select id, payload from community_mod_item
        where "communityId" = $1 and "entityType" = 'rmhark' and "entityId" = $2 and action = 'report'
            and status = 'PENDING' and payload->>'ruleId' = $3 limit 1"#;
    let open = tx.one("communityModItem.openReport", sql, &[&community.id, &given.post, &given.rule]).await?;
    let text = |value: &str| Value::String(value.to_owned());
    let payload = |position: f64, keys: Vec<Value>| {
        Value::Object(vec![
            ("ruleId".to_owned(), text(&given.rule)),
            ("position".to_owned(), Value::Number(position)),
            ("reporters".to_owned(), Value::Number(keys.len() as f64)),
            ("keys".to_owned(), Value::Array(keys)),
        ])
    };
    let already = match open {
        None => {
            let sql = r#"insert into community_mod_item
                (id, "communityId", "entityType", "entityId", "postId", "authorId", action, "ruleName", snapshot, payload)
                values ($1, $2, 'rmhark', $3, $3, $4, 'report', $5, $6, $7)"#;
            let made = payload(f64::from(rule.position), vec![text(&key)]);
            let args: [&dyn Arg; 7] = [
                &cuid(),
                &community.id,
                &given.post,
                &author,
                &js::head(&rule.title, 60),
                &js::head(&content, 300),
                &made,
            ];
            tx.all("communityModItem.create", sql, &args).await?;
            false
        }
        Some(row) => {
            let id: String = row.try_get(0)?;
            let stored: Option<Value> = row.try_get(1)?;
            let stored = stored.unwrap_or_default();
            let keys = stored.get("keys").and_then(Value::as_array);
            let position = match keys {
                Some(_) => stored.get("position").and_then(Value::as_f64).unwrap_or(0.0),
                None => f64::from(rule.position),
            };
            let mut keys: Vec<Value> =
                keys.unwrap_or_default().iter().filter(|key| key.as_str().is_some()).cloned().collect();
            let already = keys.iter().any(|known| known.as_str() == Some(&key));
            if !already {
                keys.push(text(&key));
                let sql = "update community_mod_item set payload = $2 where id = $1 returning id";
                tx.all("communityModItem.addReporter", sql, &[&id, &payload(position, keys)]).await?;
            }
            already
        }
    };
    tx.commit().await?;
    Reply::json(&Received { success: true, already_reported: already })
}

// ---- bans and timeouts -------------------------------------------------

struct Sanctioning {
    user: String,
    kind: &'static str,
    duration: &'static str,
    rule: Option<String>,
    reason: Option<String>,
}

impl Input for Sanctioning {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let kind = fields.must("kind", one_of(&["ban", "timeout"]))?;
        let duration = fields.must("duration", one_of(&["1h", "1d", "3d", "7d", "30d", "forever"]))?;
        let allowed: &[&str] = if kind == "ban" { &["1d", "7d", "30d", "forever"] } else { &["1h", "1d", "3d", "7d"] };
        if !allowed.contains(&duration) {
            return Err(Invalid::Body);
        }
        Ok(Sanctioning {
            user: fields.must("userId", text(1..=64))?.to_owned(),
            kind,
            duration,
            rule: fields.maybe("ruleId", text(1..=64))?.map(str::to_owned),
            reason: fields.maybe("reason", trimmed(0..=300))?.filter(|r| !r.is_empty()).map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Sanctioned {
    success: bool,
    id: String,
}

/// `sanctionNotice`: the kind, the end and the rule's title, never the private reason.
fn sanction_notice<'a>(
    community: &'a str,
    kind: &str,
    ends: Option<At>,
    rule: Option<&'a str>,
) -> (&'static str, Vec<(&'a str, Param)>) {
    let ban = kind == "ban";
    let key = match (ban, ends.is_some(), rule.is_some()) {
        (true, true, true) => "community-ban-until-rule",
        (true, true, false) => "community-ban-until",
        (true, false, true) => "community-ban-open-rule",
        (true, false, false) => "community-ban-open",
        (false, true, true) => "community-timeout-until-rule",
        (false, true, false) => "community-timeout-until",
        (false, false, true) => "community-timeout-open-rule",
        (false, false, false) => "community-timeout-open",
    };
    let mut params: Vec<(&str, Param)> = vec![("community", community.into())];
    if let Some(ends) = ends {
        params.push(("endsAt", ends.into()));
    }
    if let Some(rule) = rule {
        params.push(("rule", rule.into()));
    }
    (key, params)
}

async fn ban(ctx: Ctx, asked: Sanctioning) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let owner = community.role.as_deref() == Some("ADMIN");
    let target = asked.user.as_str();
    if target == me {
        return Ok(Reply::code(400, "COMMUNITY_SANCTION_SELF", "You can't sanction yourself"));
    }
    let protected = || Reply::code(400, "COMMUNITY_OWNER_PROTECTED", "The owner can't be banned or timed out");
    if target == community.created_by_id {
        return Ok(protected());
    }
    let sql = r#"select id, role::text from community_member where "communityId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("communityMember.role", sql, &[&community.id, &target]).await?;
    let member: Option<(String, String)> =
        row.map(|row| Ok::<_, Fail>((row.try_get(0)?, row.try_get(1)?))).transpose()?;
    match member.as_ref().map(|(_, role)| role.as_str()) {
        Some("ADMIN") => return Ok(protected()),
        Some("MOD") if !owner => {
            let why = "Only the owner can sanction a mod";
            return Ok(Reply::code(403, "COMMUNITY_MOD_SANCTION_OWNER_ONLY", why));
        }
        None if asked.kind == "timeout" => {
            return Ok(Reply::code(404, "COMMUNITY_NOT_A_MEMBER", "Not a member"));
        }
        None => {
            let sql = r#"select id from "user" where id = $1"#;
            if ctx.db.one("user.exists", sql, &[&target]).await?.is_none() {
                return Ok(Reply::code(404, "COMMUNITY_MEMBER_NOT_FOUND", "Member not found"));
            }
        }
        _ => {}
    }
    let rule = match &asked.rule {
        Some(rule) => match rule_of(&ctx, &community.id, rule).await? {
            Some(rule) => Some(rule),
            None => return Ok(Reply::code(400, "COMMUNITY_RULE_NOT_FOUND", "Rule not found")),
        },
        None => None,
    };
    let now = At::now();
    let hour = 60 * 60 * 1000;
    let ends = match asked.duration {
        "1h" => Some(hour),
        "1d" => Some(DAY),
        "3d" => Some(3 * DAY),
        "7d" => Some(7 * DAY),
        "30d" => Some(30 * DAY),
        _ => None,
    }
    .map(|lasting| now.plus(lasting));

    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("community-ban:{}:{target}", community.id)).await?;
    let sql = r#"update community_ban set "liftedAt" = $3, "liftedById" = $4
        where "communityId" = $1 and "userId" = $2 and "liftedAt" is null"#;
    tx.all("communityBan.replace", sql, &[&community.id, &target, &now, me]).await?;
    let id = cuid();
    let sql = r#"insert into community_ban
        (id, "communityId", "userId", kind, "endsAt", "ruleId", reason, "createdById")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let rule_id = rule.as_ref().map(|rule| rule.id.as_str());
    let args: [&dyn Arg; 8] = [&id, &community.id, &target, &asked.kind, &ends, &rule_id, &asked.reason, me];
    tx.all("communityBan.create", sql, &args).await?;
    let banned = asked.kind == "ban";
    if banned {
        if let Some((row, _)) = &member {
            delete_membership(&tx, &community.id, row, target, me).await?;
        }
        drop_watch(&tx, &community.id, target).await?;
        drop_cohosting(&tx, &community.id, target).await?;
    }
    let title = rule.as_ref().map(|rule| rule.title.as_str());
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: if banned { "member_banned" } else { "member_timed_out" },
        target_user: Some(target),
        target_type: Some("member"),
        target_id: Some(&id),
        rule_id,
        rule_title: title,
        reason: asked.reason.as_deref(),
        detail: Some(Value::Object(vec![("duration".to_owned(), Value::String(asked.duration.to_owned()))])),
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    let preview = sanction_notice(&community.name, asked.kind, ends, title);
    tell(&ctx, target, None, ("community_ban", &community.id), preview, None, false).await;
    Ok(Reply::json(&Sanctioned { success: true, id })?.status(StatusCode::CREATED))
}

async fn lift(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let now = At::now();
    let sql = r#"select id, "userId", kind from community_ban
        where id = $1 and "communityId" = $2 and "liftedAt" is null and ("endsAt" is null or "endsAt" > $3)"#;
    let row = ctx.db.one("communityBan.live", sql, &[&ctx.param("banId"), &community.id, &now]).await?;
    let row = row.ok_or_else(guard::not_found)?;
    let (id, user, kind): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("community-ban:{}:{user}", community.id)).await?;
    let sql = r#"update community_ban set "liftedAt" = $2, "liftedById" = $3
        where id = $1 and "liftedAt" is null returning id"#;
    if tx.all("communityBan.lift", sql, &[&id, &now, me]).await?.is_empty() {
        return Err(guard::not_found());
    }
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "ban_lifted",
        target_user: Some(&user),
        target_type: Some("member"),
        target_id: Some(&id),
        detail: Some(Value::Object(vec![("kind".to_owned(), Value::String(kind.clone()))])),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    tx.commit().await?;
    let key = if kind == "ban" { "community-ban-lifted" } else { "community-timeout-lifted" };
    let preview = (key, vec![("community", community.name.as_str().into())]);
    tell(&ctx, &user, None, ("community_ban", &community.id), preview, None, false).await;
    Ok(Json(Done { success: true }))
}

// ---- the handover of ownership ------------------------------------------

/// `userChipSelect`.
#[derive(Clone, Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

fn chip(row: &Row, at: usize) -> Result<Chip, Fail> {
    Ok(Chip {
        id: row.try_get(at)?,
        handle: row.try_get(at + 1)?,
        name: row.try_get(at + 2)?,
        image: row.try_get(at + 3)?,
    })
}

/// `displayName`.
fn called(chip: &Chip) -> String {
    let handle = chip.handle.as_deref().filter(|handle| !handle.is_empty());
    chip.name.clone().or_else(|| handle.map(|handle| format!("@{handle}"))).unwrap_or_else(|| "A member".to_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    id: String,
    from: Chip,
    to: Chip,
    state: &'static str,
    created_at: At,
    expires_at: At,
    decided_at: Option<At>,
}

/// An offer with both of its people; the caller says which and in what order.
const OFFER: &str = r#"select h.id, h.status, h."createdAt", h."expiresAt", h."decidedAt",
        f.id, f.handle, f.name, f.image, t.id, t.handle, t.name, t.image
    from community_handover h join "user" f on f.id = h."fromId" join "user" t on t.id = h."toId""#;

/// A pending offer past its end reads as expired.
fn offer_of(row: &Row, now: At) -> Result<Offer, Fail> {
    let status: String = row.try_get(1)?;
    let expires_at: At = row.try_get(3)?;
    let state = match status.as_str() {
        "pending" if expires_at.0 <= now.0 => "expired",
        "pending" => "pending",
        "accepted" => "accepted",
        "declined" => "declined",
        _ => "cancelled",
    };
    Ok(Offer {
        id: row.try_get(0)?,
        from: chip(row, 5)?,
        to: chip(row, 9)?,
        state,
        created_at: row.try_get(2)?,
        expires_at,
        decided_at: row.try_get(4)?,
    })
}

#[derive(Serialize)]
struct Status {
    viewer: &'static str,
    offer: Option<Offer>,
    candidates: Vec<Chip>,
}

struct Home {
    id: String,
    slug: String,
    name: String,
    owner: String,
}

async fn home(ctx: &Ctx) -> Result<Home, Fail> {
    let sql = r#"select id, slug, name, "createdById" from community where slug = $1"#;
    let row = ctx.db.one("community.ref", sql, &[&ctx.param("slug")]).await?.ok_or_else(guard::not_found)?;
    Ok(Home { id: row.try_get(0)?, slug: row.try_get(1)?, name: row.try_get(2)?, owner: row.try_get(3)? })
}

async fn handover(ctx: Ctx, (): ()) -> Result<Json<Status>, Fail> {
    let me = &ctx.me()?.id;
    let community = home(&ctx).await?;
    let now = At::now();
    if *me == community.owner {
        let sql = format!(
            r#"{OFFER} where h."communityId" = $1 and h."fromId" = $2 and h.status = 'pending'
            order by h."createdAt" desc limit 1"#
        );
        let latest = ctx.db.one("communityHandover.latest", &sql, &[&community.id, me]).await?;
        let sql = r#"select u.id, u.handle, u.name, u.image from community_member m join "user" u on u.id = m."userId"
            where m."communityId" = $1 and m.role = 'MOD' and (u."bannedUntil" is null or u."bannedUntil" <= $2)
            order by m."joinedAt", m.id limit 100"#;
        let mods = ctx.db.all("communityHandover.candidates", sql, &[&community.id, &now]).await?;
        let sql = r#"select "blockerId", "blockedId" from user_block where "blockerId" = $1 or "blockedId" = $1
            order by id limit 1000"#;
        let blocks = ctx.db.all("userBlock.either", sql, &[me]).await?;
        let mut blocked: Vec<String> = Vec::new();
        for row in &blocks {
            blocked.push(row.try_get(0)?);
            blocked.push(row.try_get(1)?);
        }
        let candidates = mods.iter().map(|row| chip(row, 0)).collect::<Result<Vec<_>, Fail>>()?;
        return Ok(Json(Status {
            viewer: "owner",
            offer: latest.map(|row| offer_of(&row, now)).transpose()?,
            candidates: candidates.into_iter().filter(|chip| !blocked.contains(&chip.id)).collect(),
        }));
    }
    let sql = format!(
        r#"{OFFER} where h."communityId" = $1 and h."toId" = $2 and h.status = 'pending' and h."expiresAt" > $3
        order by h."createdAt" desc limit 1"#
    );
    let offered = ctx.db.one("communityHandover.offered", &sql, &[&community.id, me, &now]).await?;
    let offer = offered.map(|row| offer_of(&row, now)).transpose()?;
    let viewer = if offer.is_some() { "recipient" } else { "other" };
    Ok(Json(Status { viewer, offer, candidates: Vec::new() }))
}

#[derive(Serialize)]
struct RefusedOffer {
    error: &'static str,
    code: &'static str,
}

/// `refusalMessage` and `refusalStatus`.
fn refusal(code: &'static str) -> Result<Reply, Fail> {
    let (status, error) = match code {
        "not-owner" => (403, "Only the owner can do that"),
        "self" => (400, "You already own this community"),
        "not-moderator" => (400, "Ownership can only go to a moderator"),
        "pending-exists" => (409, "There is already a pending offer"),
        "no-offer" => (404, "There is no pending offer"),
        "not-recipient" => (403, "That offer is not addressed to you"),
        "expired" => (409, "That offer has expired"),
        "owner-changed" => (409, "The community changed owner"),
        _ => (400, "That member can't receive ownership"),
    };
    let status = StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(Reply::json(&RefusedOffer { error, code })?.status(status))
}

/// Why this member cannot be handed the community: they are not another of its moderators in good standing, or one of
/// the two blocks the other.
async fn unfit(tx: &Tx, community: &str, owner: &str, to: &str, now: At) -> Result<Option<&'static str>, Fail> {
    if to == owner {
        return Ok(Some("self"));
    }
    let sql = r#"select
        (select role::text from community_member where "communityId" = $1 and "userId" = $2),
        (select "bannedUntil" from "user" where id = $2),
        exists (select 1 from "user" where id = $2),
        exists (select 1 from user_block where ("blockerId" = $2 and "blockedId" = $3)
            or ("blockerId" = $3 and "blockedId" = $2))"#;
    let row = tx.one("communityHandover.recipient", sql, &[&community, &to, &owner]).await?;
    let row = row.ok_or_else(|| Fail::broke("no answer"))?;
    let role: Option<String> = row.try_get(0)?;
    let until: Option<At> = row.try_get(1)?;
    Ok(if role.as_deref() != Some("MOD") {
        Some("not-moderator")
    } else if !row.try_get::<_, bool>(2)? || until.is_some_and(|until| until.0 > now.0) {
        Some("recipient-banned")
    } else if row.try_get(3)? {
        Some("blocked")
    } else {
        None
    })
}

/// Every write that decides who owns a community takes this lock first, and reads the owner again under it.
async fn owner_locked(tx: &Tx, community: &str) -> Result<Option<String>, Fail> {
    lock(tx, &format!("community-handover:{community}")).await?;
    let sql = r#"select "createdById" from community where id = $1"#;
    let row = tx.one("community.owner", sql, &[&community]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn tell_handover(ctx: &Ctx, user: &str, community: &Home, preview: (&str, Vec<(&str, Param)>)) {
    let link = format!("/c/{}", community.slug);
    tell(ctx, user, None, ("community_handover", &community.id), preview, Some(&link), false).await;
}

struct Offering(String);

impl Input for Offering {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Offering(object(given.body)?.must("toId", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Offered {
    offer: Offer,
}

async fn offer(ctx: Ctx, Offering(to): Offering) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = home(&ctx).await?;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    if owner_locked(&tx, &community.id).await?.as_deref() != Some(me) {
        return refusal("not-owner");
    }
    if let Some(why) = unfit(&tx, &community.id, me, &to, now).await? {
        return refusal(why);
    }
    let sql = r#"select 1 from community_handover
        where "communityId" = $1 and status = 'pending' and "expiresAt" > $2 limit 1"#;
    if tx.one("communityHandover.open", sql, &[&community.id, &now]).await?.is_some() {
        return refusal("pending-exists");
    }
    // An expired offer is closed, so that one pending row is the rule.
    let sql = r#"update community_handover set status = 'cancelled', "decidedAt" = $2
        where "communityId" = $1 and status = 'pending'"#;
    tx.all("communityHandover.close", sql, &[&community.id, &now]).await?;
    let id = cuid();
    let sql = r#"insert into community_handover (id, "communityId", "fromId", "toId", "expiresAt")
        values ($1, $2, $3, $4, $5)"#;
    let args: [&dyn Arg; 5] = [&id, &community.id, me, &to, &now.plus(7 * DAY)];
    tx.all("communityHandover.create", sql, &args).await?;
    let sql = format!("{OFFER} where h.id = $1");
    let row = tx.one("communityHandover.byId", &sql, &[&id]).await?;
    let made = offer_of(&row.ok_or_else(|| Fail::broke("no offer"))?, now)?;
    tx.commit().await?;
    let preview =
        ("handover-offered", vec![("name", called(&made.from).into()), ("community", community.name.as_str().into())]);
    tell_handover(&ctx, &to, &community, preview).await;
    Reply::json(&Offered { offer: made })
}

async fn withdraw_offer(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = home(&ctx).await?;
    let now = At::now();
    let tx = ctx.db.begin().await?;
    if owner_locked(&tx, &community.id).await?.as_deref() != Some(me) {
        return refusal("not-owner");
    }
    let sql = format!(
        r#"{OFFER} where h."communityId" = $1 and h."fromId" = $2 and h.status = 'pending'
        order by h."createdAt" desc limit 1"#
    );
    let Some(row) = tx.one("communityHandover.own", &sql, &[&community.id, me]).await? else {
        return refusal("no-offer");
    };
    let made = offer_of(&row, now)?;
    let sql = r#"update community_handover set status = 'cancelled', "decidedAt" = $2
        where id = $1 and status = 'pending' returning id"#;
    if tx.all("communityHandover.cancel", sql, &[&made.id, &now]).await?.is_empty() {
        return refusal("no-offer");
    }
    tx.commit().await?;
    let preview = (
        "handover-withdrawn",
        vec![("name", called(&made.from).into()), ("community", community.name.as_str().into())],
    );
    tell_handover(&ctx, &made.to.id, &community, preview).await;
    Reply::json(&Done { success: true })
}

struct Response(&'static str);

impl Input for Response {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Response(object(given.body)?.must("action", one_of(&["accept", "decline"]))?))
    }
}

#[derive(Serialize)]
struct Responded {
    success: bool,
    action: &'static str,
}

async fn respond(ctx: Ctx, Response(action): Response) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = home(&ctx).await?;
    let now = At::now();
    let accept = action == "accept";
    let tx = ctx.db.begin().await?;
    let Some(owner) = owner_locked(&tx, &community.id).await? else { return refusal("no-offer") };
    let sql = format!(
        r#"{OFFER} where h."communityId" = $1 and h."toId" = $2 and h.status = 'pending'
        order by h."createdAt" desc limit 1"#
    );
    let Some(row) = tx.one("communityHandover.toMe", &sql, &[&community.id, me]).await? else {
        return refusal("no-offer");
    };
    let made = offer_of(&row, now)?;
    if made.state == "expired" {
        return refusal("expired");
    }
    let from = made.from.id.as_str();
    if from != owner {
        return refusal("owner-changed");
    }
    // They may have been demoted, removed or banned, or have blocked the owner, since the offer.
    if accept && let Some(why) = unfit(&tx, &community.id, from, me, now).await? {
        return refusal(why);
    }
    let sql = r#"update community_handover set status = $2, "decidedAt" = $3
        where id = $1 and status = 'pending' and "expiresAt" > $3 returning id"#;
    let status = if accept { "accepted" } else { "declined" };
    if tx.all("communityHandover.answer", sql, &[&made.id, &status, &now]).await?.is_empty() {
        return refusal("no-offer");
    }
    if accept {
        let sql = r#"update community set "createdById" = $3 where id = $1 and "createdById" = $2 returning id"#;
        if tx.all("community.transfer", sql, &[&community.id, &from, me]).await?.is_empty() {
            return refusal("owner-changed");
        }
        let sql = r#"update community_member set role = 'ADMIN'
            where "communityId" = $1 and "userId" = $2 and role = 'MOD'"#;
        tx.all("communityMember.promote", sql, &[&community.id, me]).await?;
        let sql = r#"update community_member set role = 'MOD'
            where "communityId" = $1 and "userId" = $2 and role = 'ADMIN'"#;
        tx.all("communityMember.demote", sql, &[&community.id, &from]).await?;
        let logged = guard::Logged {
            community: &community.id,
            actor: from,
            action: "ownership_transferred",
            target_user: Some(me),
            target_type: Some("member"),
            detail: Some(Value::Object(vec![("via".to_owned(), Value::String("offer".to_owned()))])),
            ..Default::default()
        };
        guard::log(&tx, logged).await?;
    }
    tx.commit().await?;
    let key = if accept { "handover-accepted" } else { "handover-declined" };
    let preview = (key, vec![("name", called(&made.to).into()), ("community", community.name.as_str().into())]);
    tell_handover(&ctx, from, &community, preview).await;
    Reply::json(&Responded { success: true, action })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reporter_is_keyed_as_node_keys_them() {
        // `createHmac` of `hashScoped`, and the plain digest where there is no secret.
        let keyed = hash_scoped(Some("s"), "community-report:c", "a").unwrap();
        assert_eq!(keyed, "ab0b6a229a6546c961ced09db6b7a745671ef321151de682380d608e335433d2");
        assert_ne!(keyed, hash_scoped(None, "community-report:c", "a").unwrap());
    }
}
