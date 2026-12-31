//! What is said of a community to who may read it, and a member's own settings in it
//! (`lib/communities/rules.server.ts`, `census.server.ts`, `contributors.server.ts`, `handover.server.ts`,
//! `post-alerts.server.ts` and the announcements and members modules).

use http::Method;
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use super::community_guard::{self as guard};
use super::community_mod::Chip;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/announcements", announcements).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug/members", members).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug/rules", rules).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/census", census).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/contributors", contributors).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/handover", handover).limit(READ),
        endpoint(Method::GET, "/api/communities/$slug/alerts", alerts).limit(READ),
        endpoint(Method::PUT, "/api/communities/$slug/alerts", set_alerts).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Announcements {
    announcements: Vec<Announcement>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    id: String,
    body: String,
    created_at: At,
    author: Author,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

async fn announcements(ctx: Ctx, (): ()) -> Result<Json<Announcements>, Fail> {
    let community = guard::readable(&ctx).await?;
    let sql = r#"select a.id, a.body, a."createdAt", u.name, u.handle, u.image
        from community_announcement a join "user" u on u.id = a."authorId"
        where a."communityId" = $1 order by a."createdAt" desc, a.id limit 20"#;
    let rows = ctx.db.all("communityAnnouncement.list", sql, &[&community.id]).await?;
    let announcement = |row: &Row| {
        Ok(Announcement {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            created_at: row.try_get(2)?,
            author: Author { name: row.try_get(3)?, handle: row.try_get(4)?, image: row.try_get(5)? },
        })
    };
    Ok(Json(Announcements { announcements: rows.iter().map(announcement).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Roster {
    viewer_role: Option<String>,
    created_by_id: String,
    members: Vec<Member>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    role: String,
    joined_at: At,
}

async fn members(ctx: Ctx, (): ()) -> Result<Json<Roster>, Fail> {
    let community = guard::readable(&ctx).await?;
    let sql = r#"select u.id, u.name, u.handle, u.image, m.role::text, m."joinedAt"
        from community_member m join "user" u on u.id = m."userId"
        where m."communityId" = $1 order by m.role desc, m."joinedAt", m.id limit 500"#;
    let rows = ctx.db.all("communityMember.roster", sql, &[&community.id]).await?;
    let member = |row: &Row| {
        Ok(Member {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            image: row.try_get(3)?,
            role: row.try_get(4)?,
            joined_at: row.try_get(5)?,
        })
    };
    Ok(Json(Roster {
        viewer_role: community.role,
        created_by_id: community.created_by,
        members: rows.iter().map(member).collect::<Result<_, Fail>>()?,
    }))
}

#[derive(Serialize)]
struct Named {
    slug: String,
    name: String,
}

#[derive(Serialize)]
struct Rule {
    id: String,
    position: i32,
    title: String,
    description: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    community: Named,
    rules: Vec<Rule>,
    require_agreement: bool,
}

async fn rules(ctx: Ctx, (): ()) -> Result<Json<Rules>, Fail> {
    let community = guard::readable(&ctx).await?;
    let list = r#"select id, position + 1, title, description from community_rule where "communityId" = $1
        order by position, "createdAt", id limit 15"#;
    let agree = r#"select "rulesRequireAgreement" from community where id = $1"#;
    let args: [&dyn crate::db::Arg; 1] = [&community.id];
    let (rows, agreed) = tokio::try_join!(
        ctx.db.all("communityRule.list", list, &args),
        ctx.db.one("community.requireAgreement", agree, &args),
    )?;
    let rule = |row: &Row| {
        Ok(Rule {
            id: row.try_get(0)?,
            position: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
        })
    };
    Ok(Json(Rules {
        community: Named { slug: community.slug, name: community.name },
        rules: rows.iter().map(rule).collect::<Result<_, Fail>>()?,
        require_agreement: agreed.map(|row| row.try_get(0)).transpose()?.unwrap_or(false),
    }))
}

#[derive(Serialize, Deserialize)]
struct Question {
    id: Any,
    prompt: Any,
    kind: Any,
    options: Vec<Choice>,
}

#[derive(Serialize, Deserialize)]
struct Choice {
    id: Any,
    label: Any,
}

#[derive(Serialize)]
struct Tallied {
    id: Any,
    prompt: Any,
    kind: Any,
    options: Vec<Count>,
}

#[derive(Serialize)]
struct Count {
    id: Any,
    label: Any,
    count: i32,
    pct: f64,
}

#[derive(Serialize)]
struct Latest {
    census: Option<Census>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Census {
    id: String,
    title: String,
    description: Option<String>,
    closes_at: Option<At>,
    closed: bool,
    response_count: i32,
    answered: bool,
    questions: Option<Any>,
    results: Option<Vec<Tallied>>,
    min_responses: i32,
    withheld: bool,
}

const MIN_RESPONSES: i32 = 5;

async fn census(ctx: Ctx, (): ()) -> Result<Json<Latest>, Fail> {
    let community = guard::readable(&ctx).await?;
    let sql = r#"select id, title, description, "closesAt", "closedAt", "responseCount", questions
        from community_census where "communityId" = $1 order by "createdAt" desc limit 1"#;
    let Some(row) = ctx.db.one("communityCensus.latest", sql, &[&community.id]).await? else {
        return Ok(Json(Latest { census: None }));
    };
    let id: String = row.try_get(0)?;
    let closes_at: Option<At> = row.try_get(3)?;
    let closed = row.try_get::<_, Option<At>>(4)?.is_some() || closes_at.is_some_and(|at| at <= At::now());
    let responses: i32 = row.try_get(5)?;
    let questions: Any = row.try_get(6)?;
    let answered = match ctx.member() {
        None => false,
        Some(user) => {
            let sql = r#"select 1 from community_census_participant where "censusId" = $1 and "userId" = $2"#;
            ctx.db.one("communityCensusParticipant.find", sql, &[&id, &user.id]).await?.is_some()
        }
    };
    // What was answered is told only once it is closed, and of enough people.
    let results = if closed && responses >= MIN_RESPONSES {
        let sql = r#"select "questionId", "optionId", count from community_census_tally where "censusId" = $1
            limit 200"#;
        let tallies = ctx.db.all("communityCensusTally.of", sql, &[&id]).await?;
        let mut counts = std::collections::HashMap::new();
        for row in &tallies {
            let key = format!("{}:{}", row.try_get::<_, &str>(0)?, row.try_get::<_, &str>(1)?);
            counts.insert(key, row.try_get::<_, i32>(2)?);
        }
        let text = |value: &Any| value.as_str().unwrap_or_default().to_owned();
        let asked: Vec<Question> = serde_json::from_slice(&crate::js::stringify(&questions)?)?;
        let tallied = asked.into_iter().map(|question| {
            let of = text(&question.id);
            let options = question.options.into_iter().map(|choice| {
                let count = counts.get(&format!("{of}:{}", text(&choice.id))).copied().unwrap_or(0);
                let pct = (f64::from(count) / f64::from(responses) * 100.0 + 0.5).floor();
                Count { id: choice.id, label: choice.label, count, pct }
            });
            Tallied { options: options.collect(), id: question.id, prompt: question.prompt, kind: question.kind }
        });
        Some(tallied.collect())
    } else {
        None
    };
    Ok(Json(Latest {
        census: Some(Census {
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            closes_at,
            closed,
            response_count: responses,
            answered,
            questions: (!closed && !answered).then_some(questions),
            results,
            min_responses: MIN_RESPONSES,
            withheld: closed && responses < MIN_RESPONSES,
            id,
        }),
    }))
}

#[derive(Serialize)]
struct Contributors {
    contributors: Vec<Contributor>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Contributor {
    user: Person,
    star_posts: i32,
    challenge_wins: i32,
    score: i32,
    role_tags: Vec<String>,
}

async fn contributors(ctx: Ctx, (): ()) -> Result<Json<Contributors>, Fail> {
    let community = guard::readable(&ctx).await?;
    // Who has left the public boards, or is banned or leaving, is left off (`leaderboardHiddenUserIds`).
    let sql = r#"select s."userId", s."starPosts", s."challengeWins", s.score, coalesce(m."roleTags", '{}')
        from community_contributor_score s
        join "user" u on u.id = s."userId"
        left join community_member m on m."communityId" = s."communityId" and m."userId" = s."userId"
        where s."communityId" = $1 and s.score > 0 and not coalesce(u."bannedUntil" > $2, false)
            and u."deletionScheduledAt" is null
            and not exists (select 1 from user_profile p where p."userId" = s."userId" and p."hideFromLeaderboards")
        order by s.score desc, s."userId" limit 10"#;
    let rows = ctx.db.all("communityContributorScore.top", sql, &[&community.id, &At::now()]).await?;
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let users = people::fresh(&ctx, &ids).await?;
    let contributor = |row: &Row| {
        let id: String = row.try_get(0)?;
        Ok(Contributor {
            user: users.get(&id).map_or_else(|| Person::nameless(&id), |person| (**person).clone()),
            star_posts: row.try_get(1)?,
            challenge_wins: row.try_get(2)?,
            score: row.try_get(3)?,
            role_tags: row.try_get(4)?,
        })
    };
    Ok(Json(Contributors { contributors: rows.iter().map(contributor).collect::<Result<_, Fail>>()? }))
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

#[derive(Serialize)]
struct Handover {
    viewer: &'static str,
    offer: Option<Offer>,
    candidates: Vec<Chip>,
}

const OFFER: &str = r#"select h.id, f.id, f.handle, f.name, f.image, t.id, t.handle, t.name, t.image, h."createdAt",
    h."expiresAt", h."decidedAt" from community_handover h
    join "user" f on f.id = h."fromId" join "user" t on t.id = h."toId" where h.status = 'pending' and "#;

fn chip(row: &Row, at: usize) -> Result<Chip, Fail> {
    Ok(Chip {
        id: row.try_get(at)?,
        handle: row.try_get(at + 1)?,
        name: row.try_get(at + 2)?,
        image: row.try_get(at + 3)?,
    })
}

fn offer(row: &Row, now: At) -> Result<Offer, Fail> {
    let expires_at: At = row.try_get(10)?;
    Ok(Offer {
        id: row.try_get(0)?,
        from: chip(row, 1)?,
        to: chip(row, 5)?,
        state: if expires_at <= now { "expired" } else { "pending" },
        created_at: row.try_get(9)?,
        expires_at,
        decided_at: row.try_get(11)?,
    })
}

async fn handover(ctx: Ctx, (): ()) -> Result<Json<Handover>, Fail> {
    let community = guard::community(&ctx).await?;
    let me = ctx.me()?.id.clone();
    let now = At::now();
    if me == community.created_by {
        let latest = format!(r#"{OFFER} h."communityId" = $1 and h."fromId" = $2 order by h."createdAt" desc limit 1"#);
        // Somebody blocked, either way, is nobody to hand it to.
        let mods = r#"with blocks as (select "blockerId", "blockedId" from user_block
                where "blockerId" = $2 or "blockedId" = $2 order by id limit 1000)
            select c.id, c.handle, c.name, c.image from (
                select u.id, u.handle, u.name, u.image, m."joinedAt", m.id as member
                from community_member m join "user" u on u.id = m."userId"
                where m."communityId" = $1 and m.role::text = 'MOD' and (u."bannedUntil" is null or u."bannedUntil" <= $3)
                order by m."joinedAt", m.id limit 100) c
            where not exists (select 1 from blocks b where b."blockerId" = c.id or b."blockedId" = c.id)
            order by c."joinedAt", c.member"#;
        let latest_args: [&dyn crate::db::Arg; 2] = [&community.id, &me];
        let mods_args: [&dyn crate::db::Arg; 3] = [&community.id, &me, &now];
        let (latest, mods) = tokio::try_join!(
            ctx.db.one("communityHandover.mine", &latest, &latest_args),
            ctx.db.all("communityHandover.candidates", mods, &mods_args),
        )?;
        return Ok(Json(Handover {
            viewer: "owner",
            offer: latest.map(|row| offer(&row, now)).transpose()?,
            candidates: mods.iter().map(|row| chip(row, 0)).collect::<Result<_, _>>()?,
        }));
    }
    let sql = format!(
        r#"{OFFER} h."communityId" = $1 and h."toId" = $2 and h."expiresAt" > $3 order by h."createdAt" desc limit 1"#
    );
    let offered = ctx.db.one("communityHandover.toMe", &sql, &[&community.id, &me, &now]).await?;
    let viewer = if offered.is_some() { "recipient" } else { "other" };
    Ok(Json(Handover { viewer, offer: offered.map(|row| offer(&row, now)).transpose()?, candidates: Vec::new() }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Alerts {
    level: &'static str,
    too_large: bool,
}

/// More members than this are not told of every post.
const MOST_ALERTED: i32 = 5000;

async fn my_alerts(ctx: &Ctx, community: &str) -> Result<Reply, Fail> {
    let sql = r#"select m."postAlerts", c."memberCount" from community_member m
        join community c on c.id = m."communityId" where m."communityId" = $1 and m."userId" = $2"#;
    let Some(row) = ctx.db.one("communityMember.alerts", sql, &[&community, &ctx.me()?.id]).await? else {
        return Err(Reply::code(403, "COMMUNITY_JOIN_REQUIRED", "Join the community first").into());
    };
    let level = if row.try_get::<_, &str>(0)? == "all" { "all" } else { "off" };
    Reply::json(&Alerts { level, too_large: row.try_get::<_, i32>(1)? > MOST_ALERTED })
}

async fn alerts(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let community = guard::member(&ctx).await?;
    my_alerts(&ctx, &community.id).await
}

struct Level(&'static str);

impl Input for Level {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Level(valid::object(given.body)?.must("level", valid::one_of(&["off", "all"]))?))
    }
}

async fn set_alerts(ctx: Ctx, Level(level): Level) -> Result<Reply, Fail> {
    let community = guard::member(&ctx).await?;
    let sql =
        r#"update community_member set "postAlerts" = $1 where "communityId" = $2 and "userId" = $3 returning id"#;
    if ctx.db.all("communityMember.setAlerts", sql, &[&level, &community.id, &ctx.me()?.id]).await?.is_empty() {
        return Err(Reply::code(403, "COMMUNITY_JOIN_REQUIRED", "Join the community first").into());
    }
    my_alerts(&ctx, &community.id).await
}
