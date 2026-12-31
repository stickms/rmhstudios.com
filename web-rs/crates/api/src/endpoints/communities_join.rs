//! Getting into a community and out of it: joining and leaving, withdrawing a request, invite links
//! (`lib/communities/api/communities.$slug.{join,join-request,invites}*.server.ts`, `invites.server.ts`). Asking to
//! be let in notifies the moderators, so that write is Node's.

use base64::Engine;
use http::{Method, StatusCode};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id::{cuid, random};
use crate::js::{At, DAY, Json as Value};
use crate::limit::{Limit, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{boolean, integer, object, text};

use super::community_guard as guard;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/communities/$slug/join", join)
            .limit(Limit::new("community-join", 30.0, 60_000))
            .empty_body(),
        endpoint(Method::DELETE, "/api/communities/$slug/join-request", withdraw).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/invites", invite).limit(WRITE).empty_body(),
        endpoint(Method::DELETE, "/api/communities/$slug/invites/$id", revoke).limit(WRITE),
    ]
}

struct Joining {
    invite: Option<String>,
    accept_rules: bool,
}

impl Input for Joining {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Joining {
            invite: fields.maybe("invite", text(1..=64))?.map(str::to_owned),
            accept_rules: fields.maybe("acceptRules", boolean)? == Some(true),
        })
    }
}

#[derive(Serialize)]
struct Membership {
    success: bool,
    joined: bool,
}

fn membership(joined: bool) -> Result<Reply, Fail> {
    Reply::json(&Membership { success: true, joined })
}

async fn member_row(ctx: &Ctx, community: &str, user: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select id from community_member where "communityId" = $1 and "userId" = $2"#;
    let row = ctx.db.one("communityMember.id", sql, &[&community, &user]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `memberCount` and the row of the history that says why it moved, in the transaction that changes the membership.
async fn counted(tx: &crate::db::Tx, community: &str, user: &str, joined: bool) -> Result<(), Fail> {
    let by: i32 = if joined { 1 } else { -1 };
    let sql = r#"update community set "memberCount" = "memberCount" + $2 where id = $1 returning id"#;
    if tx.all("community.count", sql, &[&community, &by]).await?.is_empty() {
        return Err(Fail::broke("the community is gone"));
    }
    let kind = if joined { "join" } else { "leave" };
    let sql = r#"insert into community_member_event ("communityId", "userId", kind) values ($1, $2, $3)"#;
    tx.all("communityMemberEvent.create", sql, &[&community, &user, &kind]).await?;
    Ok(())
}

/// `acceptInvite`: whether the code let them in. Every way a code can be no good is the same no.
async fn accept(ctx: &Ctx, community: &str, user: &str, code: &str) -> Result<bool, Fail> {
    if member_row(ctx, community, user).await?.is_some() {
        return Ok(true);
    }
    if guard::sanction(ctx, community, user).await?.is_some() {
        return Ok(false);
    }
    // Who a moderator removed does not walk back in on a live link.
    let sql = r#"select id::text from community_join_request
        where "communityId" = $1 and "userId" = $2 and status = 'REMOVED'"#;
    if !ctx.db.all("communityJoinRequest.removed", sql, &[&community, &user]).await?.is_empty() {
        return Ok(false);
    }
    let tx = ctx.db.begin().await?;
    // Judged and used up in one statement, whose row lock puts two at once in line.
    let sql = r#"update community_invite set uses = uses + 1
        where code = $1 and "communityId" = $2 and "revokedAt" is null
            and ("expiresAt" is null or "expiresAt" > now()) and ("maxUses" is null or uses < "maxUses")
        returning id::text"#;
    if tx.all("communityInvite.consume", sql, &[&code, &community]).await?.is_empty() {
        return Ok(false);
    }
    let sql = r#"insert into community_member (id, "communityId", "userId") values ($1, $2, $3)
        on conflict do nothing returning id"#;
    if tx.all("communityMember.createMany", sql, &[&cuid(), &community, &user]).await?.is_empty() {
        // Somebody else let them in meanwhile: the use is given back.
        return Ok(true);
    }
    counted(&tx, community, user, true).await?;
    let sql = r#"update community_join_request set status = 'APPROVED', "decidedAt" = $3
        where "communityId" = $1 and "userId" = $2 and status = 'PENDING'"#;
    tx.all("communityJoinRequest.approve", sql, &[&community, &user, &At::now()]).await?;
    tx.commit().await?;
    Ok(true)
}

/// Joins, or leaves who is in. With an invite it only ever joins.
async fn join(ctx: Ctx, asked: Joining) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::find(&ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    let id = &community.id;
    let existing = member_row(&ctx, id, me).await?;
    if existing.is_none()
        && let Some(held) = guard::sanction(&ctx, id, me).await?
    {
        return held.refusal();
    }
    if asked.invite.is_some() && existing.is_some() {
        return membership(true);
    }
    if community.is_private && existing.is_none() {
        let accepted = match &asked.invite {
            Some(code) => accept(&ctx, id, me, code).await?,
            None => false,
        };
        if !accepted {
            return Ok(Reply::code(404, "COMMUNITY_INVITE_INVALID", "This invite isn't valid"));
        }
        return membership(true);
    }
    if let Some(row) = existing {
        if &community.created_by_id == me {
            let why = "The creator cannot leave the community";
            return Ok(Reply::code(400, "COMMUNITY_CREATOR_CANNOT_LEAVE", why));
        }
        let tx = ctx.db.begin().await?;
        let sql = "delete from community_member where id = $1 returning id";
        if tx.all("communityMember.delete", sql, &[&row]).await?.is_empty() {
            return Err(Fail::broke("they have left already"));
        }
        counted(&tx, id, me, false).await?;
        // Co-hosting its events goes with them, and a private community's watch.
        let sql = r#"delete from event_cohost h using event e
            where h."eventId" = e.id and h."userId" = $1 and e."communityId" = $2"#;
        tx.all("eventCohost.leave", sql, &[me, id]).await?;
        if community.is_private {
            let sql = r#"delete from watch where "userId" = $1 and kind = 'community' and "targetId" = $2"#;
            tx.all("watch.leave", sql, &[me, id]).await?;
        }
        tx.commit().await?;
        return membership(false);
    }
    if !asked.accept_rules {
        let sql = r#"select "rulesRequireAgreement" and exists (select 1 from community_rule where "communityId" = $1)
            from community where id = $1"#;
        let row = ctx.db.one("community.agreementRequired", sql, &[id]).await?;
        if row.map_or(Ok(false), |row| row.try_get(0))? {
            let why = "Read and accept the community rules to join";
            return Ok(Reply::code(400, "rules-agreement-required", why));
        }
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_member (id, "communityId", "userId", "rulesAcceptedAt")
        values ($1, $2, $3, $4)"#;
    let agreed = asked.accept_rules.then(At::now);
    let args: [&dyn crate::db::Arg; 4] = [&cuid(), id, me, &agreed];
    tx.all("communityMember.create", sql, &args).await?;
    counted(&tx, id, me, true).await?;
    tx.commit().await?;
    membership(true)
}

#[derive(Serialize)]
struct Withdrawn {
    success: bool,
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Json<Withdrawn>, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::find(&ctx, ctx.param("slug"), Some(me)).await?.ok_or_else(guard::not_found)?;
    // Kept as cancelled, so that asking again waits an hour.
    let sql = r#"update community_join_request set status = 'CANCELLED', "decidedAt" = $3, "decidedById" = null
        where "communityId" = $1 and "userId" = $2 and status = 'PENDING'"#;
    ctx.db.all("communityJoinRequest.cancel", sql, &[&community.id, me, &At::now()]).await?;
    Ok(Json(Withdrawn { success: true }))
}

/// `INVITE_LIMITS`.
const MOST_USES: i64 = 1000;
const MOST_DAYS: i64 = 90;
const MOST_LIVE: i64 = 50;

struct NewInvite {
    max_uses: Option<i32>,
    days: Option<i32>,
}

impl Input for NewInvite {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let number = |name, most| -> Result<Option<i32>, Invalid> {
            let value = fields.nullable(name, integer(1..=most))?.flatten();
            Ok(value.and_then(|value| i32::try_from(value).ok()))
        };
        Ok(NewInvite { max_uses: number("maxUses", MOST_USES)?, days: number("expiresInDays", MOST_DAYS)? })
    }
}

#[derive(Serialize)]
struct Full {
    error: &'static str,
    code: &'static str,
    max: i64,
}

#[derive(Serialize)]
struct Made {
    invite: Invite,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Invite {
    id: String,
    code: String,
    max_uses: Option<i32>,
    uses: i32,
    expires_at: Option<At>,
    created_at: At,
    created_by: Chip,
    state: &'static str,
}

#[derive(Serialize)]
struct Chip {
    id: String,
    name: Option<String>,
    handle: Option<String>,
}

async fn invite(ctx: Ctx, new: NewInvite) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    if !community.is_private {
        let why = "Only private communities have invite links";
        return Ok(Reply::code(400, "COMMUNITY_INVITES_PRIVATE_ONLY", why));
    }
    let now = At::now();
    let sql = r#"select count(*) from community_invite
        where "communityId" = $1 and "revokedAt" is null and ("expiresAt" is null or "expiresAt" > $2)"#;
    let row = ctx.db.one("communityInvite.count", sql, &[&community.id, &now]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_LIVE {
        let full = Full {
            error: "A community can have at most 50 live invite links",
            code: "COMMUNITY_INVITE_LIMIT",
            max: MOST_LIVE,
        };
        return Ok(Reply::json(&full)?.status(StatusCode::CONFLICT));
    }
    // 192 random bits, which are the whole credential.
    let code = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random::<24>());
    let expires_at = new.days.map(|days| now.plus(i64::from(days) * DAY));
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_invite ("communityId", "createdById", code, "maxUses", "expiresAt")
        values ($1, $2, $3, $4, $5) returning id::text, uses, "createdAt""#;
    let args: [&dyn crate::db::Arg; 5] = [&community.id, me, &code, &new.max_uses, &expires_at];
    let row = tx.one("communityInvite.create", sql, &args).await?.ok_or_else(|| Fail::broke("no invite"))?;
    let (id, uses, created_at): (String, i32, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let number = |value: Option<i32>| value.map_or(Value::Null, |value| Value::Number(value.into()));
    let detail = Value::Object(vec![
        ("maxUses".to_owned(), number(new.max_uses)),
        ("expiresInDays".to_owned(), number(new.days)),
    ]);
    let logged = guard::Logged {
        community: &community.id,
        actor: me,
        action: "invite_created",
        target_type: Some("invite"),
        target_id: Some(&id),
        detail: Some(detail),
        ..Default::default()
    };
    guard::log(&tx, logged).await?;
    let sql = r#"select name, handle from "user" where id = $1"#;
    let by = tx.one("user.chip", sql, &[me]).await?.ok_or_else(|| Fail::broke("the member is gone"))?;
    let created_by = Chip { id: me.clone(), name: by.try_get(0)?, handle: by.try_get(1)? };
    tx.commit().await?;
    let state = if new.max_uses.is_some_and(|most| uses >= most) { "exhausted" } else { "active" };
    let invite = Invite { id, code, max_uses: new.max_uses, uses, expires_at, created_at, created_by, state };
    Ok(Reply::json(&Made { invite })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Revoked {
    success: bool,
    revoked: bool,
}

async fn revoke(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let community = guard::moderator(&ctx, ctx.param("slug"), me).await?;
    let id = ctx.param("id");
    let number = id.parse::<i64>().ok().filter(|_| id.len() <= 18 && id.bytes().all(|b| b.is_ascii_digit()));
    let Some(id) = number else { return Err(guard::not_found()) };
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_invite set "revokedAt" = $3
        where id = $1 and "communityId" = $2 and "revokedAt" is null returning id::text"#;
    let revoked = !tx.all("communityInvite.revoke", sql, &[&id, &community.id, &At::now()]).await?.is_empty();
    if revoked {
        let logged = guard::Logged {
            community: &community.id,
            actor: me,
            action: "invite_revoked",
            target_type: Some("invite"),
            target_id: Some(&id.to_string()),
            ..Default::default()
        };
        guard::log(&tx, logged).await?;
    }
    tx.commit().await?;
    Reply::json(&Revoked { success: true, revoked })
}
