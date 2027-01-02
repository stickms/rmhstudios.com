//! Who somebody is to a community, and whether they may (`lib/communities/guard.server.ts`, `access.server.ts`,
//! `sanction-read.server.ts`). Every endpoint under `/api/communities/$slug` asks here first.

use crate::App;
use crate::db::Tx;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;

/// The community, and what the caller is in it (`communityWithRole`).
pub struct Community {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub is_private: bool,
    pub created_by_id: String,
    /// `MEMBER`, `MOD` or `ADMIN`.
    pub role: Option<String>,
}

impl Community {
    /// `canModerate`.
    pub fn may_moderate(&self) -> bool {
        matches!(self.role.as_deref(), Some("MOD" | "ADMIN"))
    }
}

pub fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

pub async fn find(app: &App, slug: &str, viewer: Option<&str>) -> Result<Option<Community>, Fail> {
    let sql = r#"select c.id, c.slug, c.name, c."isPrivate", c."createdById", m.role::text
        from community c
        left join community_member m on m."communityId" = c.id and m."userId" = $2
        where c.slug = $1"#;
    let row = app.db.one("community.withRole", sql, &[&slug, &viewer]).await?;
    row.map(|row| {
        Ok(Community {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            is_private: row.try_get(3)?,
            created_by_id: row.try_get(4)?,
            role: row.try_get(5)?,
        })
    })
    .transpose()
}

/// `requireMod`: it is there and the caller moderates it.
pub async fn moderator(app: &App, slug: &str, viewer: &str) -> Result<Community, Fail> {
    let community = find(app, slug, Some(viewer)).await?.ok_or_else(not_found)?;
    if !community.may_moderate() {
        return Err(Reply::error(403, "Only community mods can do that").into());
    }
    Ok(community)
}

/// `requireMember`.
pub async fn member(app: &App, slug: &str, viewer: &str) -> Result<Community, Fail> {
    let community = find(app, slug, Some(viewer)).await?.ok_or_else(not_found)?;
    if community.role.is_none() {
        return Err(Reply::error(403, "Join the community first").into());
    }
    Ok(community)
}

/// `requireReadable`: a private community is not there for who is not in it.
pub async fn readable(app: &App, slug: &str, viewer: Option<&str>) -> Result<Community, Fail> {
    let community = find(app, slug, viewer).await?;
    community.filter(|community| !community.is_private || community.role.is_some()).ok_or_else(not_found)
}

/// A ban or a timeout that holds (`activeSanction`).
pub struct Sanction {
    /// `ban`, or else `timeout`.
    pub kind: &'static str,
    pub ends_at: Option<At>,
}

pub async fn sanction(app: &App, community: &str, user: &str) -> Result<Option<Sanction>, Fail> {
    let sql = r#"select kind, "endsAt" from community_ban
        where "communityId" = $1 and "userId" = $2 and "liftedAt" is null and ("endsAt" is null or "endsAt" > $3)
        order by "createdAt" desc limit 1"#;
    let row = app.db.one("communityBan.active", sql, &[&community, &user, &At::now()]).await?;
    row.map(|row| {
        let kind: String = row.try_get(0)?;
        Ok(Sanction { kind: if kind == "ban" { "ban" } else { "timeout" }, ends_at: row.try_get(1)? })
    })
    .transpose()
}

/// `formatEnd`: `1 Dec 2026, 14:30 UTC`, as ICU writes it for `en-GB`.
fn format_end(at: At) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"];
    let (year, month, day) = at.date();
    let minutes = at.0.rem_euclid(crate::js::DAY) / 60_000;
    let month = MONTHS.get(usize::try_from(month - 1).unwrap_or(0)).copied().unwrap_or_default();
    format!("{day} {month} {year}, {:02}:{:02} UTC", minutes / 60, minutes % 60)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Denied {
    error: String,
    code: &'static str,
    ends_at: Option<At>,
}

impl Sanction {
    /// The 403 for a refused join (`denyText`, `denyCode`). It never says the private reason.
    pub fn refusal(&self) -> Result<Reply, Fail> {
        let ban = self.kind == "ban";
        let error = match (ban, self.ends_at.map(format_end)) {
            (false, Some(end)) => {
                format!("You are timed out of this community until {end}. You can read but not post.")
            }
            (false, None) => "You are timed out of this community. You can read but not post.".to_owned(),
            (true, Some(end)) => format!("You are banned from this community until {end}."),
            (true, None) => "You are banned from this community until a moderator lifts it.".to_owned(),
        };
        let code = if ban { "community_banned" } else { "community_timed_out" };
        let denied = Denied { error, code, ends_at: self.ends_at };
        Ok(Reply::json(&denied)?.status(http::StatusCode::FORBIDDEN))
    }
}

/// One row of the moderators' log (`logModAction`), written in the transaction of what it records.
#[derive(Default)]
pub struct Logged<'a> {
    pub community: &'a str,
    pub actor: &'a str,
    pub action: &'static str,
    pub target_user: Option<&'a str>,
    pub target_type: Option<&'static str>,
    pub target_id: Option<&'a str>,
    pub detail: Option<Json>,
    /// The rule a sanction cites, its title as it was then, and the moderator's reason.
    pub rule_id: Option<&'a str>,
    pub rule_title: Option<&'a str>,
    pub reason: Option<&'a str>,
}

pub async fn log(tx: &Tx, row: Logged<'_>) -> Result<(), Fail> {
    let sql = r#"insert into community_mod_action
        ("communityId", "actorId", action, "targetUserId", "targetType", "targetId", detail, "ruleId", "ruleTitle",
            reason)
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#;
    let target = row.target_id.filter(|id| !id.is_empty()).map(|id| js::head(id, 64));
    let title = row.rule_title.filter(|title| !title.is_empty()).map(|title| js::head(title, 60));
    let reason = row.reason.filter(|reason| !reason.is_empty()).map(|reason| js::head(reason, 300));
    let args: [&dyn crate::db::Arg; 10] = [
        &row.community,
        &row.actor,
        &row.action,
        &row.target_user,
        &row.target_type,
        &target,
        &row.detail,
        &row.rule_id,
        &title,
        &reason,
    ];
    tx.all("communityModAction.create", sql, &args).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_is_said_as_node_says_it() {
        for (at, said) in [
            ("2027-09-03T00:05:59.000Z", "3 Sept 2027, 00:05 UTC"),
            ("2026-12-01T14:30:00.000Z", "1 Dec 2026, 14:30 UTC"),
        ] {
            assert_eq!(format_end(At::parse(at).unwrap()), said);
        }
    }
}
