//! Who somebody is to a community (`lib/communities/guard.server.ts`, `access.server.ts`), and the moderators' log
//! (`logModAction`, `lib/communities/modlog.server.ts`).

use crate::App;
use crate::db::Tx;
use crate::fail::Fail;
use crate::js::{self, At, Json};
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

/// `formatEnd`: "3 Sept 2026, 00:05 UTC", as `en-GB` writes it.
fn format_end(at: At) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"];
    let (year, month, day) = at.date();
    let minutes = at.0.rem_euclid(js::DAY) / 60_000;
    let month = usize::try_from(month - 1).ok().and_then(|month| MONTHS.get(month)).copied().unwrap_or_default();
    format!("{day} {month} {year}, {:02}:{:02} UTC", minutes / 60, minutes % 60)
}

/// What a member who is banned or timed out of a community is told, and its code (`denyText`, `denyCode`).
pub fn sanctioned(banned: bool, ends: Option<At>) -> (String, &'static str) {
    let until = ends.map(format_end);
    let text = match (banned, &until) {
        (false, Some(end)) => format!("You are timed out of this community until {end}. You can read but not post."),
        (false, None) => "You are timed out of this community. You can read but not post.".to_owned(),
        (true, Some(end)) => format!("You are banned from this community until {end}."),
        (true, None) => "You are banned from this community until a moderator lifts it.".to_owned(),
    };
    (text, if banned { "community_banned" } else { "community_timed_out" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_is_written_as_node_writes_it() {
        assert_eq!(At::parse("2026-09-03T00:05:59Z").map(format_end).as_deref(), Some("3 Sept 2026, 00:05 UTC"));
    }
}
