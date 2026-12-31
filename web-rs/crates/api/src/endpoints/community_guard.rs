//! Which community, and what the reader is in it (`lib/communities/guard.server.ts`, `access.server.ts`).

use crate::endpoint::Ctx;
use crate::fail::Fail;
use crate::reply::Reply;

/// A community, and the reader's role in it.
pub struct Community {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub is_private: bool,
    pub created_by: String,
    pub role: Option<String>,
}

impl Community {
    /// `canModerate`.
    pub fn moderates(&self) -> bool {
        matches!(self.role.as_deref(), Some("MOD" | "ADMIN"))
    }
}

pub fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// `communityWithRole`: None for a community that is not there.
pub async fn find(ctx: &Ctx) -> Result<Option<Community>, Fail> {
    let sql = r#"select c.id, c.slug, c.name, c."isPrivate", c."createdById", m.role::text from community c
        left join community_member m on m."communityId" = c.id and m."userId" = $2
        where c.slug = $1"#;
    let viewer = ctx.member().map(|user| user.id.clone());
    let row = ctx.db.one("community.withRole", sql, &[&ctx.param("slug"), &viewer]).await?;
    let Some(row) = row else { return Ok(None) };
    Ok(Some(Community {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        name: row.try_get(2)?,
        is_private: row.try_get(3)?,
        created_by: row.try_get(4)?,
        role: row.try_get(5)?,
    }))
}

/// The community, else 404.
pub async fn community(ctx: &Ctx) -> Result<Community, Fail> {
    find(ctx).await?.ok_or_else(not_found)
}

/// `requireMod`.
pub async fn moderator(ctx: &Ctx) -> Result<Community, Fail> {
    let community = community(ctx).await?;
    if !community.moderates() {
        return Err(Reply::error(403, "Only community mods can do that").into());
    }
    Ok(community)
}

/// `requireMember`.
pub async fn member(ctx: &Ctx) -> Result<Community, Fail> {
    let community = community(ctx).await?;
    if community.role.is_none() {
        return Err(Reply::error(403, "Join the community first").into());
    }
    Ok(community)
}

/// `requireReadable`: a private community is not there for who is not in it.
pub async fn readable(ctx: &Ctx) -> Result<Community, Fail> {
    let community = community(ctx).await?;
    if community.is_private && community.role.is_none() {
        return Err(not_found());
    }
    Ok(community)
}
