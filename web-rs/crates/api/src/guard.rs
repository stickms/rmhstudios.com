//! Who somebody is to a community (`lib/communities/guard.server.ts`, `access.server.ts`), and the moderators' log
//! (`logModAction`, `lib/communities/modlog.server.ts`).

use crate::App;
use crate::db::Tx;
use crate::fail::Fail;
use crate::js::{self, Json};
use crate::reply::Reply;

/// A community and the caller's role in it.
pub struct Community {
    pub id: String,
    pub private: bool,
    pub role: Option<String>,
}

impl Community {
    /// `canModerate`.
    pub fn moderates(&self) -> bool {
        matches!(self.role.as_deref(), Some("MOD" | "ADMIN"))
    }
}

/// `communityWithRole`. None when there is no such community.
pub async fn with_role(app: &App, slug: &str, user: Option<&str>) -> Result<Option<Community>, Fail> {
    let sql = r#"select c.id, c."isPrivate", m.role::text from community c
        left join community_member m on m."communityId" = c.id and m."userId" = $2 where c.slug = $1"#;
    let Some(row) = app.db.one("community.withRole", sql, &[&slug, &user]).await? else { return Ok(None) };
    Ok(Some(Community { id: row.try_get(0)?, private: row.try_get(1)?, role: row.try_get(2)? }))
}

fn refused(status: u16, message: &str) -> Fail {
    Reply::error(status, message).into()
}

async fn existing(app: &App, slug: &str, user: Option<&str>) -> Result<Community, Fail> {
    with_role(app, slug, user).await?.ok_or_else(|| refused(404, "Not found"))
}

/// `requireMod`.
pub async fn moderator(app: &App, slug: &str, user: &str) -> Result<Community, Fail> {
    let community = existing(app, slug, Some(user)).await?;
    if community.moderates() { Ok(community) } else { Err(refused(403, "Only community mods can do that")) }
}

/// `requireMember`.
pub async fn member(app: &App, slug: &str, user: &str) -> Result<Community, Fail> {
    let community = existing(app, slug, Some(user)).await?;
    if community.role.is_some() { Ok(community) } else { Err(refused(403, "Join the community first")) }
}

/// `requireReadable`: a private community is a 404 to who is not in it. A site's admin is nobody special here.
pub async fn readable(app: &App, slug: &str, user: Option<&str>) -> Result<Community, Fail> {
    let community = existing(app, slug, user).await?;
    if community.private && community.role.is_none() { Err(refused(404, "Not found")) } else { Ok(community) }
}

/// One row of the moderators' log, inside the transaction of what it records.
pub async fn log(
    tx: &Tx,
    community: &str,
    actor: &str,
    action: &str,
    target_type: &str,
    target: &str,
    detail: Option<Json>,
) -> Result<(), Fail> {
    let sql = r#"insert into community_mod_action
        ("communityId", "actorId", action, "targetType", "targetId", detail) values ($1, $2, $3, $4, $5, $6)"#;
    let target = js::head(target, 64);
    tx.all("communityModAction.create", sql, &[&community, &actor, &action, &target_type, &target, &detail]).await?;
    Ok(())
}
