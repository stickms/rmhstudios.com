//! A membership an admin gives or takes back (`admin.users.$id.grant-membership.server.ts`), and a report that its
//! reporter withdraws (`lib/moderation/my-reports.server.ts`), which may bring a hidden pack or song back.

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY, Json};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Param, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, integer, object, one_of};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/admin/users/$id/grant-membership", grant)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member())
            .empty_body(),
        endpoint(Method::POST, "/api/account/reports/$id/withdraw", withdraw).limit(WRITE).banned_too(),
    ]
}

/// `z.union` of `{ tier, months }` and `{ revoke: true }`, the first that fits.
enum Grant {
    Months(&'static str, i64),
    Revoke,
}

impl Input for Grant {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let months = || -> Result<Self, No> {
            let tier = body.must("tier", one_of(&["starter", "pro"]))?;
            Ok(Grant::Months(tier, body.must("months", integer(1..=24))?))
        };
        months().or_else(|no| match body.get("revoke").and_then(Json::as_bool) {
            Some(true) => Ok(Grant::Revoke),
            _ => Err(Invalid::from(no)),
        })
    }
}

#[derive(Serialize)]
struct Revoked {
    success: bool,
    revoked: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Granted {
    success: bool,
    tier: &'static str,
    expires_at: At,
}

async fn grant(ctx: Ctx, asked: Grant) -> Result<Reply, Fail> {
    let admin = ctx.me()?.id.clone();
    let user = ctx.param("id");
    let sql = r#"select "banReason" from "user" where id = $1"#;
    let Some(target) = ctx.db.one("user.banReason", sql, &[&user]).await? else {
        return Ok(Reply::error(404, "User not found"));
    };
    let reason: Option<String> = target.try_get(0)?;
    if reason.as_deref() == Some("account_deleted") || user == "deleted-user" {
        return Ok(Reply::code(410, "GONE", "That has expired"));
    }
    let now = At::now();
    let tier_key = format!("entitlements:tier:{user}");
    let (tier, months) = match asked {
        Grant::Revoke => {
            let sql = r#"delete from gift_membership where "userId" = $1 and "expiresAt" > $2 returning 1"#;
            let count = ctx.db.all("giftMembership.revoke", sql, &[&user, &now]).await?.len();
            ctx.cache.drop_key(&tier_key).await;
            let detail = format!("removed {count} active grant(s)");
            log_action(&ctx, &admin, "membership.revoke", "user", user, Some(&detail)).await;
            return Reply::json(&Revoked { success: true, revoked: count });
        }
        Grant::Months(tier, months) => (tier, months),
    };
    let sql = r#"select id, "expiresAt" from gift_membership where "userId" = $1 and tier = $2 and "expiresAt" > $3
        order by "expiresAt" desc limit 1"#;
    let existing = ctx.db.one("giftMembership.running", sql, &[&user, &tier, &now]).await?;
    let added = months * 30 * DAY;
    let expires_at = match existing {
        Some(row) => {
            let id: String = row.try_get(0)?;
            let until: At = row.try_get(1)?;
            let until = until.plus(added);
            let sql = r#"update gift_membership set "expiresAt" = $2, "gifterId" = $3 where id = $1"#;
            ctx.db.all("giftMembership.extend", sql, &[&id, &until, &admin]).await?;
            until
        }
        None => {
            let until = now.plus(added);
            let sql = r#"insert into gift_membership (id, "userId", "gifterId", tier, "expiresAt")
                values ($1, $2, $3, $4, $5)"#;
            ctx.db.all("giftMembership.create", sql, &[&id::cuid(), &user, &admin, &tier, &until]).await?;
            until
        }
    };
    ctx.cache.drop_key(&tier_key).await;
    let detail = format!("{tier} for {months}mo");
    log_action(&ctx, &admin, "membership.grant", "user", user, Some(&detail)).await;
    let named = if tier == "pro" { "Max" } else { "Pro" };
    let notice = Notice {
        entity: Some(("membership", tier)),
        preview: Preview::key(
            "membership-granted",
            vec![("months", Param::Number(months as f64)), ("tier", named.into())],
        ),
        link: Some("/store?tab=membership"),
        ..Notice::new(user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Granted { success: true, tier, expires_at })
}

#[derive(Serialize)]
struct Withdrawn {
    success: bool,
}

/// `restoreReportedPack` and `restoreReportedSong`: back, if no report of it is open any more. Under the lock filing
/// takes.
async fn restore(ctx: &Ctx, kind: &str, entity: &str) -> Result<(), Fail> {
    // A song keeps `updatedAt`, a pack's row is not said to have changed.
    let (lock, reported, table, extra) = match kind {
        "rmhbox-pack" => {
            ("pack-report", "rmhbox-pack", "rmhbox_pack", r#" and "moderatedAt" is null and $2::timestamp is not null"#)
        }
        "music-song" => ("music-song-report", "music-song", "music_song", ""),
        _ => return Ok(()),
    };
    let tx = ctx.db.begin().await?;
    let key = format!("{lock}:{entity}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select 1 from content_report where "entityType" = $1 and "entityId" = $2
        and status::text in ('PENDING', 'REVIEWING') limit 1"#;
    if tx.one("contentReport.open", sql, &[&reported, &entity]).await?.is_some() {
        return Ok(());
    }
    let touched = if table == "music_song" { r#", "updatedAt" = $2"# } else { "" };
    let sql = format!(
        r#"update {table} set hidden = false, "autoHiddenAt" = null, "reportCount" = 0{touched}
            where id = $1 and "autoHiddenAt" is not null{extra} returning 1"#
    );
    let now = At::now();
    let restored = !tx.all("reported.restore", &sql, &[&entity, &now]).await?.is_empty();
    let owner = if restored && table == "music_song" {
        let sql = r#"select "ownerId", title from music_song where id = $1"#;
        tx.one("musicSong.owner", sql, &[&entity]).await?
    } else {
        None
    };
    tx.commit().await?;
    if let Some(row) = owner {
        let owner: String = row.try_get(0)?;
        let title: String = row.try_get(1)?;
        let link = format!("/rmhmusic/songs/{entity}");
        let notice = Notice {
            entity: Some(("music-song", entity)),
            link: Some(&link),
            preview: Preview::key("music-song-restored", vec![("title", title.as_str().into())]),
            ..Notice::new(&owner, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    Ok(())
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let report = ctx.param("id");
    let now = At::now();
    let sql = r#"update content_report set status = 'DISMISSED', "withdrawnAt" = $3, "reporterNotifiedAt" = $3
        where id = $1 and "reporterId" = $2 and status = 'PENDING' returning "entityType", "entityId""#;
    let claimed = ctx.db.all("contentReport.withdraw", sql, &[&report, &me, &now]).await?;
    if claimed.len() == 1 {
        let kind: String = claimed[0].try_get(0)?;
        let entity: String = claimed[0].try_get(1)?;
        if restore(&ctx, &kind, &entity).await.is_err() {
            crate::metrics::error("withdraw", "Pack restore failed", None);
        }
        return Reply::json(&Withdrawn { success: true });
    }
    let sql = r#"select "withdrawnAt" is not null from content_report where id = $1 and "reporterId" = $2"#;
    let Some(row) = ctx.db.one("contentReport.mine", sql, &[&report, &me]).await? else {
        return Ok(Reply::error(404, "Report not found"));
    };
    if row.try_get::<_, bool>(0)? {
        return Reply::json(&Withdrawn { success: true });
    }
    Ok(Reply::error(409, "A moderator has already picked this report up"))
}
