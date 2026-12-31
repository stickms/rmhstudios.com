//! What members do with a jam's entries: entering and rating them, their teams, the written feedback, the themes they
//! suggest (`jam-teams.server.ts`, `jam-feedback.server.ts`, `jam-suggestions.server.ts`), and an admin's shortlist and
//! deletion. Making and editing a jam stay Node's, which reads any date JavaScript does.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::{App, restrictions, valid};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::DELETE, "/api/jams/$slug", delete_jam).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/jams/$slug/entry", enter).limit(WRITE),
        endpoint(Method::POST, "/api/jams/$slug/rate", rate).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug/entries/$entryId/team", team).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/jams/$slug/entries/$entryId/team", invite).limit(WRITE),
        endpoint(Method::DELETE, "/api/jams/$slug/entries/$entryId/team", remove).limit(WRITE),
        endpoint(Method::POST, "/api/jams/$slug/entries/$entryId/team/respond", respond).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug/entries/$entryId/feedback", feedback).limit(READ),
        endpoint(Method::POST, "/api/jams/$slug/feedback/$id/helpful", helpful).limit(WRITE),
        endpoint(Method::DELETE, "/api/jams/$slug/feedback/$id/helpful", unhelpful).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug/suggestions", suggestions).limit(READ),
        endpoint(Method::POST, "/api/jams/$slug/suggestions", suggest).limit(WRITE),
        endpoint(Method::DELETE, "/api/jams/$slug/suggestions/$id", withdraw).limit(WRITE),
        endpoint(Method::PUT, "/api/jams/$slug/theme-candidates", shortlist).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// `lockKey`.
async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("lock.jam", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    Ok(())
}

fn member_lock(jam: &str, member: &str) -> String {
    format!("jam-team:{jam}:{member}")
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

// ─── The admin's ────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Coded<'a> {
    error: &'a str,
    code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<u32>,
}

fn coded(status: u16, code: &str, error: &str, max: Option<u32>) -> Result<Reply, Fail> {
    let status = StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(Reply::json(&Coded { error, code, max })?.status(status))
}

fn not_found_code() -> Result<Reply, Fail> {
    coded(404, "NOT_FOUND", "That doesn't exist (or was removed)", None)
}

async fn jam_id(app: &App, slug: &str) -> Result<Option<String>, Fail> {
    let row = app.db.one("gameJam.idBySlug", "select id from game_jam where slug = $1", &[&slug]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

/// `recordAdminActionIn`.
async fn record(tx: &Tx, admin: &str, action: &str, jam: &str, detail: &str) -> Result<(), Fail> {
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'game_jam', $4, $5)"#;
    let args: [&dyn Arg; 5] = [&id::cuid(), &admin, &action, &jam, &js::head(detail, 500)];
    tx.all("adminAuditLog.create", sql, &args).await?;
    Ok(())
}

async fn delete_jam(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(jam) = jam_id(&ctx, ctx.param("slug")).await? else { return not_found_code() };
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("game-jam:{jam}")).await?;
    lock(&tx, &format!("jam-theme-candidates:{jam}")).await?;
    let sql = "select slug, title from game_jam where id = $1";
    let Some(row) = tx.one("gameJam.named", sql, &[&jam]).await? else { return not_found_code() };
    let (slug, title): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let sql = r#"delete from game_jam where id = $1 and "startsAt" > $2
        and not exists (select 1 from game_jam_entry e where e."jamId" = $1) returning 1"#;
    if tx.all("gameJam.delete", sql, &[&jam, &At::now()]).await?.len() != 1 {
        return coded(409, "JAM_DELETE_STARTED", "A jam that has started or has entries cannot be deleted", None);
    }
    record(&tx, me, "game-jam-delete", &jam, &format!("{slug}: {title}")).await?;
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}

/// `setCandidatesSchema`.
struct Shortlist(Vec<String>);

impl Input for Shortlist {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let texts = body.must("candidates", valid::array(0..=24, valid::text(0..=240)))?;
        Ok(Shortlist(texts.into_iter().map(str::to_owned).collect()))
    }
}

async fn shortlist(ctx: Ctx, Shortlist(raw): Shortlist) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let texts: Vec<&str> = raw.iter().map(|text| js::trim(text)).collect();
    if !(3..=12).contains(&texts.len()) {
        return Ok(Reply::error(400, "Offer 3 to 12 themes"));
    }
    if texts.iter().any(|text| text.is_empty()) {
        return Ok(Reply::error(400, "A theme cannot be empty"));
    }
    if texts.iter().any(|text| js::len(text) > 120) {
        return Ok(Reply::error(400, "A theme can be at most 120 characters"));
    }
    if texts.iter().map(|text| text.to_lowercase()).collect::<HashSet<_>>().len() != texts.len() {
        return Ok(Reply::error(400, "Each theme must be different"));
    }
    let not_found = || Reply::error(404, "Jam not found");
    let Some(jam) = jam_id(&ctx, ctx.param("slug")).await? else { return Ok(not_found()) };
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-theme-candidates:{jam}")).await?;
    let sql = r#"select "themeVoting", "themeResolvedAt" is not null, "startsAt" from game_jam where id = $1"#;
    let row = tx.one("gameJam.voting", sql, &[&jam]).await?;
    let no_vote = || Reply::error(404, "This jam has no theme vote");
    let Some(row) = row else { return Ok(no_vote()) };
    if !row.try_get::<_, bool>(0)? {
        return Ok(no_vote());
    }
    if row.try_get(1)? || row.try_get::<_, At>(2)? <= At::now() {
        return coded(409, "JAM_EDIT_LOCKED", "This can no longer change: the jam has started", None);
    }
    let sql = r#"select 1 from game_jam_theme_vote where "jamId" = $1 limit 1"#;
    if tx.one("gameJamThemeVote.any", sql, &[&jam]).await?.is_some() {
        let text = "The shortlist can no longer change: a member has already voted";
        return coded(409, "JAM_SHORTLIST_LOCKED", text, None);
    }
    let sql = r#"delete from game_jam_theme_candidate where "jamId" = $1"#;
    tx.all("gameJamThemeCandidate.clear", sql, &[&jam]).await?;
    let ids: Vec<String> = texts.iter().map(|_| id::cuid()).collect();
    let sql = r#"insert into game_jam_theme_candidate (id, "jamId", text, position)
        select t.id, $1, t.text, t.n - 1 from unnest($2::text[], $3::text[]) with ordinality t(id, text, n)"#;
    tx.all("gameJamThemeCandidate.create", sql, &[&jam, &ids, &texts]).await?;
    tx.all("gameJam.theme", "update game_jam set theme = $2 where id = $1", &[&jam, &texts[0]]).await?;
    record(&tx, me, "jam.theme-candidates", &jam, &format!("{} candidates", texts.len())).await?;
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}

// ─── Entering and rating ────────────────────────────────────────────────────

/// `z.object({ name: z.string().min(1).max(64) })`, of a body.
fn an_id<'a>(given: &Given<'a>, name: &str) -> Result<&'a str, Invalid> {
    Ok(valid::object(given.body)?.must(name, valid::text(1..=64))?)
}

struct Build(String);

impl Input for Build {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Build(an_id(&given, "buildId")?.to_owned()))
    }
}

/// The titles of the entries a member is on in a jam: the one they sent in first, then those they accepted.
async fn placed_elsewhere(tx: &Tx, jam: &str, member: &str, entry: Option<&str>) -> Result<Option<String>, Fail> {
    let sql = r#"select e.id, b.title from (
            select id, "buildId", 0 as o from game_jam_entry where "jamId" = $1 and "userId" = $2
            union all
            select e.id, e."buildId", 1 from game_jam_team_member m join game_jam_entry e on e.id = m."entryId"
                where m."jamId" = $1 and m."userId" = $2 and m.status = 'accepted'
        ) e join user_build b on b.id = e."buildId" order by e.o"#;
    for row in tx.all("gameJamEntry.placements", sql, &[&jam, &member]).await? {
        if entry != Some(row.try_get::<_, &str>(0)?) {
            return Ok(Some(row.try_get(1)?));
        }
    }
    Ok(None)
}

async fn enter(ctx: Ctx, Build(build): Build) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, "startsAt", "submitEndsAt" from game_jam where slug = $1"#;
    let Some(row) = ctx.db.one("gameJam.window", sql, &[&ctx.param("slug")]).await? else {
        return Ok(Reply::error(404, "Jam not found"));
    };
    let (jam, starts, ends): (String, At, At) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let now = At::now();
    if now < starts || now >= ends {
        return Ok(Reply::error(409, "Submissions are not open"));
    }
    let sql = r#"select "userId", visibility::text, "createdAt" from user_build where id = $1"#;
    let found = ctx.db.one("userBuild.forJam", sql, &[&build]).await?;
    let own = match &found {
        Some(row) if row.try_get::<_, String>(0)? == *me => row,
        _ => return Ok(Reply::error(403, "Pick one of your own builds")),
    };
    if own.try_get::<_, String>(1)? != "PUBLIC" {
        return Ok(Reply::error(400, "The build must be public"));
    }
    if own.try_get::<_, At>(2)? < starts {
        return Ok(Reply::error(400, "The build must be made during the jam"));
    }
    let place = async {
        let tx = ctx.db.begin().await?;
        lock(&tx, &format!("game-jam:{jam}")).await?;
        if tx.one("gameJam.there", "select 1 from game_jam where id = $1", &[&jam]).await?.is_none() {
            return Ok(Some(Reply::error(404, "Jam not found")));
        }
        lock(&tx, &member_lock(&jam, me)).await?;
        let sql = r#"select id from game_jam_entry where "jamId" = $1 and "userId" = $2"#;
        let mine = tx.one("gameJamEntry.mine", sql, &[&jam, me]).await?;
        let mine: Option<String> = mine.map(|row| row.try_get(0)).transpose()?;
        if let Some(title) = placed_elsewhere(&tx, &jam, me, mine.as_deref()).await? {
            return Ok(Some(Reply::error(409, &format!("You are already on {title}"))));
        }
        let sql = r#"insert into game_jam_entry (id, "jamId", "userId", "buildId") values ($1, $2, $3, $4)
            on conflict ("jamId", "userId") do update set "buildId" = excluded."buildId""#;
        tx.all("gameJamEntry.put", sql, &[&id::cuid(), &jam, me, &build]).await?;
        if mine.is_none() {
            let sql = r#"delete from game_jam_team_member
                where "jamId" = $1 and "userId" = $2 and status = 'invited'"#;
            tx.all("gameJamTeamMember.dropInvites", sql, &[&jam, me]).await?;
        }
        tx.commit().await?;
        Ok::<Option<Reply>, Fail>(None)
    };
    match place.await {
        Ok(Some(refused)) => Ok(refused),
        Ok(None) => Reply::json(&Done { ok: true }),
        Err(fail) if fail.is_unique_violation() => Ok(Reply::error(409, "That build is already entered")),
        Err(fail) => Err(fail),
    }
}

struct Rating {
    entry: String,
    scores: [i32; 4],
    feedback: Option<String>,
    anonymous: Option<bool>,
}

impl Input for Rating {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let score = |name| body.must(name, valid::integer(1..=5)).map(|score| score as i32);
        Ok(Rating {
            entry: an_id(&given, "entryId")?.to_owned(),
            scores: [score("fun")?, score("creativity")?, score("theme")?, score("polish")?],
            feedback: body.maybe("feedback", valid::text(0..=1200))?.map(str::to_owned),
            anonymous: body.maybe("anonymous", valid::boolean)?,
        })
    }
}

/// `saveFeedback`: what was done with the words.
async fn save_feedback(
    tx: &Tx,
    rating: &Rating,
    owner: &str,
    rating_id: &str,
    rater: &str,
) -> Result<&'static str, Fail> {
    let now = At::now();
    let Some(raw) = &rating.feedback else {
        let Some(anonymous) = rating.anonymous else { return Ok("unchanged") };
        let sql = r#"update game_jam_feedback set anonymous = $2, "updatedAt" = $3
            where "ratingId" = $1 and "removedAt" is null"#;
        tx.all("gameJamFeedback.name", sql, &[&rating_id, &anonymous, &now]).await?;
        return Ok("unchanged");
    };
    let body = js::trim(raw);
    if body.is_empty() {
        let sql = r#"delete from game_jam_feedback where "ratingId" = $1 and "removedAt" is null returning 1"#;
        let gone = tx.all("gameJamFeedback.clear", sql, &[&rating_id]).await?;
        return Ok(if gone.is_empty() { "unchanged" } else { "cleared" });
    }
    let sql = r#"select 1 from "user" where id = $1 and "bannedUntil" > $2"#;
    if tx.one("user.banned", sql, &[&rater, &now]).await?.is_some() {
        return Ok("banned");
    }
    let sql = r#"with team as (select $2::text as id union all
            select "userId" from game_jam_team_member where "entryId" = $1 and status = 'accepted')
        select 1 from user_block b join team t
            on (b."blockerId" = t.id and b."blockedId" = $3) or (b."blockerId" = $3 and b."blockedId" = t.id)
        limit 1"#;
    if tx.one("userBlock.team", sql, &[&rating.entry, &owner, &rater]).await?.is_some() {
        return Ok("blocked");
    }
    let sql = r#"select "removedAt" is not null from game_jam_feedback where "ratingId" = $1"#;
    let existing = tx.one("gameJamFeedback.ofRating", sql, &[&rating_id]).await?;
    let removed: Option<bool> = existing.map(|row| row.try_get(0)).transpose()?;
    if removed == Some(true) {
        return Ok("unchanged");
    }
    let sql = r#"insert into game_jam_feedback (id, "ratingId", "entryId", "authorId", body, anonymous, "updatedAt")
        values ($1, $2, $3, $4, $5, coalesce($6, false), $7)
        on conflict ("ratingId") do update set body = excluded.body,
            anonymous = coalesce($6, game_jam_feedback.anonymous), "updatedAt" = excluded."updatedAt""#;
    let args: [&dyn Arg; 7] = [&id::cuid(), &rating_id, &rating.entry, &rater, &body, &rating.anonymous, &now];
    tx.all("gameJamFeedback.put", sql, &args).await?;
    Ok(if removed.is_some() { "edited" } else { "created" })
}

/// `notifyTeamOfFeedback`: at most once an hour for an entry. It fails nothing.
async fn tell_of_feedback(ctx: &Ctx, entry: &str, author: &str) -> Result<(), Fail> {
    let now = At::now();
    let sql = r#"select e."userId", e."feedbackNotifiedAt", j.slug, j.title
        from game_jam_entry e join game_jam j on j.id = e."jamId" where e.id = $1"#;
    let Some(row) = ctx.db.one("gameJamEntry.notice", sql, &[&entry]).await? else { return Ok(()) };
    let (owner, last): (String, Option<At>) = (row.try_get(0)?, row.try_get(1)?);
    let (slug, title): (String, String) = (row.try_get(2)?, row.try_get(3)?);
    if last.is_some_and(|last| now.0 - last.0 < 3_600_000) {
        return Ok(());
    }
    let sql = r#"update game_jam_entry set "feedbackNotifiedAt" = $2
        where id = $1 and "feedbackNotifiedAt" is not distinct from $3 returning 1"#;
    if ctx.db.all("gameJamEntry.claimNotice", sql, &[&entry, &now, &last]).await?.len() != 1 {
        return Ok(());
    }
    let sql = r#"select count(*) from game_jam_feedback where "entryId" = $1 and "removedAt" is null
        and ($2::timestamp is null or "createdAt" > $2)"#;
    let count = ctx.db.one("gameJamFeedback.new", sql, &[&entry, &last]).await?;
    let count: i64 = count.map(|row| row.try_get(0)).transpose()?.unwrap_or(0).max(1);
    let sql = r#"select "userId" from game_jam_team_member where "entryId" = $1 and status = 'accepted'"#;
    let mut team = vec![owner];
    for row in ctx.db.all("gameJamTeamMember.accepted", sql, &[&entry]).await? {
        let member: String = row.try_get(0)?;
        if !team.contains(&member) {
            team.push(member);
        }
    }
    let link = format!("/jams/{slug}");
    for user in team.iter().filter(|user| *user != author) {
        let preview = if count == 1 {
            Preview::key("jam-feedback-one", vec![("jam", title.clone().into())])
        } else {
            Preview::key("jam-feedback-many", vec![("count", count.into()), ("jam", title.clone().into())])
        };
        let entity = Some(("jam_feedback", entry));
        notify::create(&ctx.app, &Notice { entity, preview, link: Some(&link), ..Notice::new(user, Type::System) })
            .await;
    }
    Ok(())
}

async fn rate(ctx: Ctx, rating: Rating) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let body = rating.feedback.as_deref().map(js::trim).unwrap_or_default();
    // A rating alone is a score; written feedback is text the entry's team reads.
    if !body.is_empty() {
        restrictions::refusal(&ctx, me, "comment").await?;
    }
    let sql = r#"select e."userId", e."jamId", j.slug, j."startsAt", j."ratingEndsAt"
        from game_jam_entry e join game_jam j on j.id = e."jamId" where e.id = $1"#;
    let found = ctx.db.one("gameJamEntry.forRating", sql, &[&rating.entry]).await?;
    let row = match found {
        Some(row) if row.try_get::<_, &str>(2)? == ctx.param("slug") => row,
        _ => return Ok(Reply::error(404, "Entry not found")),
    };
    let (owner, jam): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let now = At::now();
    if now < row.try_get(3)? || now >= row.try_get(4)? {
        return Ok(Reply::error(409, "Rating is closed"));
    }
    let own = || Reply::error(403, "You cannot rate your own entry");
    if owner == *me {
        return Ok(own());
    }
    if !body.is_empty() && !(20..=1000).contains(&js::len(body)) {
        return Ok(Reply::error(400, "Feedback must be 20 to 1000 characters"));
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &member_lock(&jam, me)).await?;
    let sql = r#"select 1 from game_jam_team_member where "entryId" = $1 and "userId" = $2 and status = 'accepted'"#;
    if tx.one("gameJamTeamMember.mine", sql, &[&rating.entry, me]).await?.is_some() {
        return Ok(own());
    }
    let sql = r#"insert into game_jam_rating (id, "entryId", "raterId", fun, creativity, theme, polish)
        values ($1, $2, $3, $4, $5, $6, $7)
        on conflict ("entryId", "raterId") do update set fun = excluded.fun, creativity = excluded.creativity,
            theme = excluded.theme, polish = excluded.polish
        returning id"#;
    let [fun, creativity, theme, polish] = &rating.scores;
    let args: [&dyn Arg; 7] = [&id::cuid(), &rating.entry, me, fun, creativity, theme, polish];
    let row = tx.one("gameJamRating.put", sql, &args).await?;
    let rating_id: String = row.ok_or_else(|| Fail::broke("no rating was written"))?.try_get(0)?;
    let outcome = if rating.feedback.is_some() || rating.anonymous.is_some() {
        save_feedback(&tx, &rating, &owner, &rating_id, me).await?
    } else {
        "unchanged"
    };
    tx.commit().await?;
    if outcome == "created"
        && let Err(fail) = tell_of_feedback(&ctx, &rating.entry, me).await
    {
        eprintln!("[jam-feedback] notification failed: {fail:?}");
    }

    #[derive(Serialize)]
    struct Rated {
        ok: bool,
        feedback: &'static str,
    }
    Reply::json(&Rated { ok: true, feedback: outcome })
}

// ─── Teams ──────────────────────────────────────────────────────────────────

struct Entry {
    id: String,
    owner: String,
    jam: String,
    slug: String,
    jam_title: String,
    starts_at: At,
    submit_ends_at: At,
}

impl Entry {
    fn open(&self) -> bool {
        let now = At::now();
        now >= self.starts_at && now < self.submit_ends_at
    }
}

/// `readEntry`: the entry, if it is of the jam the address names.
async fn entry_of(ctx: &Ctx) -> Result<Option<Entry>, Fail> {
    let sql = r#"select e.id, e."userId", e."jamId", j.slug, j.title, j."startsAt", j."submitEndsAt"
        from game_jam_entry e join game_jam j on j.id = e."jamId" where e.id = $1"#;
    let Some(row) = ctx.db.one("gameJamEntry.byId", sql, &[&ctx.param("entryId")]).await? else { return Ok(None) };
    let slug: String = row.try_get(3)?;
    if slug != ctx.param("slug") {
        return Ok(None);
    }
    Ok(Some(Entry {
        id: row.try_get(0)?,
        owner: row.try_get(1)?,
        jam: row.try_get(2)?,
        slug,
        jam_title: row.try_get(4)?,
        starts_at: row.try_get(5)?,
        submit_ends_at: row.try_get(6)?,
    }))
}

#[derive(Serialize)]
struct Refused<'a> {
    error: &'a str,
    code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    entry: Option<&'a str>,
}

fn team_refusal(code: &str, entry: Option<&str>) -> Result<Reply, Fail> {
    let (status, error) = match code {
        "not-found" => (404, "Not found"),
        "not-owner" => (403, "Only the submitter can do that"),
        "self" => (400, "You submitted this entry"),
        "full" => (409, "A team can have at most 3 teammates besides the submitter"),
        "blocked" => (403, "That member can't be invited"),
        "banned" => (403, "That member can't be invited right now"),
        "user-not-found" => (404, "Member not found"),
        "closed" => (409, "Submissions are closed, so the team can no longer change"),
        "no-invite" => (404, "There is no invitation to answer"),
        "already-accepted" => (409, "You are already on this team. Leave it instead."),
        _ => (409, "You are already on another entry in this jam"),
    };
    let status = StatusCode::from_u16(status).map_err(Fail::broke)?;
    Ok(Reply::json(&Refused { error, code, entry })?.status(status))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Teammate {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    status: &'static str,
    invited_at: At,
}

/// Of `game_jam_team_member m` with the member beside it: `status`, `invitedAt`, then `people::COLUMNS`.
fn teammate(app: &App, row: &tokio_postgres::Row) -> Result<Teammate, Fail> {
    let person = Person::read(app, row, 2)?;
    Ok(Teammate {
        id: person.id,
        name: person.name,
        handle: person.handle,
        image: person.image,
        status: if row.try_get::<_, &str>(0)? == "accepted" { "accepted" } else { "invited" },
        invited_at: row.try_get(1)?,
    })
}

fn teammates_sql(rest: &str) -> String {
    format!(
        r#"select m.status, m."invitedAt", {} from game_jam_team_member m join {} on u.id = m."userId" {rest}"#,
        people::COLUMNS,
        people::FROM
    )
}

async fn team(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.clone());
    let Some(entry) = entry_of(&ctx).await? else { return team_refusal("not-found", None) };
    let owns = viewer.as_deref() == Some(&entry.owner);
    let sql = teammates_sql(
        r#"where m."entryId" = $1 and (m.status = 'accepted' or ($2 and m.status = 'invited') or m."userId" = $3)
        order by m."invitedAt", m."userId" limit 3"#,
    );
    let own = if owns { None } else { viewer };
    let rows = ctx.db.all("gameJamTeamMember.of", &sql, &[&entry.id, &owns, &own]).await?;

    #[derive(Serialize)]
    struct Team {
        team: Vec<Teammate>,
        max: u32,
    }
    private(&Team { team: rows.iter().map(|row| teammate(&ctx, row)).collect::<Result<_, _>>()?, max: 3 })
}

struct Whom(String);

impl Input for Whom {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Whom(an_id(&given, "userId")?.to_owned()))
    }
}

/// `ineligibility`.
async fn ineligible(tx: &Tx, entry: &Entry, member: &str) -> Result<Option<&'static str>, Fail> {
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let Some(row) = tx.one("user.bannedUntil", sql, &[&member]).await? else { return Ok(Some("user-not-found")) };
    if row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()) {
        return Ok(Some("banned"));
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let blocked = tx.one("userBlock.between", sql, &[&entry.owner, &member]).await?.is_some();
    Ok(blocked.then_some("blocked"))
}

/// The notice of a team, with the name of who did it. It fails nothing.
async fn tell_team(ctx: &Ctx, entry: &Entry, to: &str, by: &str, key: &str) {
    let named = async {
        let people = people::fresh(ctx, &[by.to_owned()]).await?;
        let person = people.get(by);
        let name = person.and_then(|person| person.name.as_deref()).map(js::trim).filter(|name| !name.is_empty());
        let handle = person.and_then(|person| person.handle.as_deref()).filter(|handle| !handle.is_empty());
        Ok::<String, Fail>(match (name, handle) {
            (Some(name), _) => name.to_owned(),
            (None, Some(handle)) => format!("@{handle}"),
            (None, None) => "A member".to_owned(),
        })
    };
    let name = match named.await {
        Ok(name) => name,
        Err(fail) => return eprintln!("[jam-teams] notification failed: {fail:?}"),
    };
    let link = format!("/jams/{}", entry.slug);
    let notice = Notice {
        actor: Some(by),
        entity: Some(("jam_team", &entry.id)),
        preview: Preview::key(key, vec![("name", name.into()), ("jam", entry.jam_title.clone().into())]),
        link: Some(&link),
        ..Notice::new(to, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
}

async fn invite(ctx: Ctx, Whom(user): Whom) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(entry) = entry_of(&ctx).await? else { return team_refusal("not-found", None) };
    if entry.owner != me {
        return team_refusal("not-owner", None);
    }
    if user == entry.owner {
        return team_refusal("self", None);
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &member_lock(&entry.jam, &user)).await?;
    lock(&tx, &format!("jam-entry-team:{}", entry.id)).await?;
    if !entry.open() {
        return team_refusal("closed", None);
    }
    let one = teammates_sql(r#"where m."entryId" = $1 and m."userId" = $2"#);
    let existing = tx.one("gameJamTeamMember.one", &one, &[&entry.id, &user]).await?;
    let created = existing.is_none();
    let row = match existing {
        Some(row) => row,
        None => {
            if let Some(code) = ineligible(&tx, &entry, &user).await? {
                return team_refusal(code, None);
            }
            if let Some(title) = placed_elsewhere(&tx, &entry.jam, &user, Some(&entry.id)).await? {
                return team_refusal("already-on-entry", Some(&title));
            }
            let sql = r#"select count(*) from game_jam_team_member where "entryId" = $1"#;
            let row = tx.one("gameJamTeamMember.count", sql, &[&entry.id]).await?;
            if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 3 {
                return team_refusal("full", None);
            }
            let sql = r#"insert into game_jam_team_member ("entryId", "userId", "jamId", status)
                values ($1, $2, $3, 'invited')"#;
            tx.all("gameJamTeamMember.create", sql, &[&entry.id, &user, &entry.jam]).await?;
            let row = tx.one("gameJamTeamMember.one", &one, &[&entry.id, &user]).await?;
            row.ok_or_else(|| Fail::broke("no teammate was written"))?
        }
    };
    let member = teammate(&ctx, &row)?;
    tx.commit().await?;
    if created {
        tell_team(&ctx, &entry, &user, &me, "jam-team-added").await;
    }

    #[derive(Serialize)]
    struct Invited {
        member: Teammate,
    }
    Reply::json(&Invited { member })
}

struct Answer(bool);

impl Input for Answer {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Answer(valid::object(given.body)?.must("accept", valid::boolean)?))
    }
}

async fn respond(ctx: Ctx, Answer(accept): Answer) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(entry) = entry_of(&ctx).await? else { return team_refusal("not-found", None) };
    let tx = ctx.db.begin().await?;
    lock(&tx, &member_lock(&entry.jam, &me)).await?;
    let sql = r#"select status from game_jam_team_member where "entryId" = $1 and "userId" = $2"#;
    let Some(row) = tx.one("gameJamTeamMember.status", sql, &[&entry.id, &me]).await? else {
        return team_refusal("no-invite", None);
    };
    if !entry.open() {
        return team_refusal("closed", None);
    }
    let accepted = row.try_get::<_, &str>(0)? == "accepted";
    if accepted && !accept {
        return team_refusal("already-accepted", None);
    }
    let mut tell = false;
    if !accept {
        let sql = r#"delete from game_jam_team_member
            where "entryId" = $1 and "userId" = $2 and status = 'invited'"#;
        tx.all("gameJamTeamMember.decline", sql, &[&entry.id, &me]).await?;
    } else if !accepted {
        if let Some(code) = ineligible(&tx, &entry, &me).await? {
            return team_refusal(code, None);
        }
        if let Some(title) = placed_elsewhere(&tx, &entry.jam, &me, Some(&entry.id)).await? {
            return team_refusal("already-on-entry", Some(&title));
        }
        let sql = r#"update game_jam_team_member set status = 'accepted', "respondedAt" = $3
            where "entryId" = $1 and "userId" = $2 and status = 'invited' returning 1"#;
        tell = tx.all("gameJamTeamMember.accept", sql, &[&entry.id, &me, &At::now()]).await?.len() == 1;
        if tell {
            let sql = r#"delete from game_jam_team_member
                where "jamId" = $1 and "userId" = $2 and status = 'invited' and "entryId" <> $3"#;
            tx.all("gameJamTeamMember.dropOthers", sql, &[&entry.jam, &me, &entry.id]).await?;
            let sql = r#"delete from game_jam_rating where "entryId" = $1 and "raterId" = $2"#;
            tx.all("gameJamRating.drop", sql, &[&entry.id, &me]).await?;
        }
    }
    tx.commit().await?;
    if tell {
        tell_team(&ctx, &entry, &entry.owner, &me, "jam-team-joined").await;
    }

    #[derive(Serialize)]
    struct Answered {
        success: bool,
        accept: bool,
    }
    Reply::json(&Answered { success: true, accept })
}

/// The submitter removes anybody, a member themself.
async fn remove(ctx: Ctx, Named(user): Named) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(entry) = entry_of(&ctx).await? else { return team_refusal("not-found", None) };
    if user != *me && entry.owner != *me {
        return team_refusal("not-owner", None);
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-entry-team:{}", entry.id)).await?;
    if !entry.open() {
        return team_refusal("closed", None);
    }
    let sql = r#"delete from game_jam_team_member where "entryId" = $1 and "userId" = $2"#;
    tx.all("gameJamTeamMember.remove", sql, &[&entry.id, &user]).await?;
    tx.commit().await?;
    Reply::json(&Success { success: true })
}

/// `removeTeammateQuery`.
struct Named(String);

impl Input for Named {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Named(given.query.text("userId", 1..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

// ─── Feedback ───────────────────────────────────────────────────────────────

/// The submitter of an entry of the jam `slug`, and whether `viewer` is on its team as a teammate.
async fn team_of(ctx: &Ctx, entry: &str, viewer: &str) -> Result<Option<(String, bool)>, Fail> {
    let sql = r#"select e."userId", j.slug, exists (select 1 from game_jam_team_member m
            where m."entryId" = e.id and m."userId" = $2 and m.status = 'accepted')
        from game_jam_entry e join game_jam j on j.id = e."jamId" where e.id = $1"#;
    let Some(row) = ctx.db.one("gameJamEntry.team", sql, &[&entry, &viewer]).await? else { return Ok(None) };
    if row.try_get::<_, &str>(1)? != ctx.param("slug") {
        return Ok(None);
    }
    Ok(Some((row.try_get(0)?, row.try_get(2)?)))
}

fn feedback_refusal(error: &str, not_found: bool) -> Result<Reply, Fail> {
    let (status, code) =
        if not_found { (StatusCode::NOT_FOUND, "not-found") } else { (StatusCode::FORBIDDEN, "forbidden") };
    Ok(Reply::json(&Refused { error, code, entry: None })?.status(status))
}

async fn feedback(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let entry = ctx.param("entryId");
    let unread = "You cannot read this feedback";
    let Some((owner, teammate)) = team_of(&ctx, entry, me).await? else { return feedback_refusal(unread, true) };
    if owner != *me && !teammate && !ctx.is_admin() {
        return feedback_refusal(unread, false);
    }
    // Only an admin who is not on the team sees who wrote an anonymous piece.
    let reveals = owner != *me && !teammate && ctx.is_admin();
    let sql = r#"select id, body, anonymous, "createdAt", "helpfulAt" is not null, "authorId" from game_jam_feedback
        where "entryId" = $1 and "removedAt" is null order by "createdAt" desc, id desc limit 200"#;
    let rows = ctx.db.all("gameJamFeedback.of", sql, &[&entry]).await?;
    let authors = rows.iter().map(|row| row.try_get(5)).collect::<Result<Vec<String>, _>>()?;
    let people: HashMap<_, _> = people::fresh(&ctx, &authors).await?;

    #[derive(Serialize)]
    struct Author {
        id: String,
        name: Option<String>,
        handle: Option<String>,
        image: Option<String>,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Piece {
        id: String,
        body: String,
        anonymous: bool,
        created_at: At,
        helpful: bool,
        author: Option<Author>,
    }
    #[derive(Serialize)]
    struct Pieces {
        feedback: Vec<Piece>,
    }
    let piece = |(row, by): (&tokio_postgres::Row, &String)| {
        let anonymous: bool = row.try_get(2)?;
        let author = people.get(by).filter(|_| !anonymous || reveals);
        Ok(Piece {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            anonymous,
            created_at: row.try_get(3)?,
            helpful: row.try_get(4)?,
            author: author.map(|person| Author {
                id: person.id.clone(),
                name: person.name.clone(),
                handle: person.handle.clone(),
                image: person.image.clone(),
            }),
        })
    };
    private(&Pieces { feedback: rows.iter().zip(&authors).map(piece).collect::<Result<_, Fail>>()? })
}

async fn mark(ctx: Ctx, helpful: bool) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let piece = ctx.param("id");
    let unflagged = "You cannot flag this feedback";
    let sql = r#"select "entryId" from game_jam_feedback where id = $1 and "removedAt" is null"#;
    let Some(row) = ctx.db.one("gameJamFeedback.byId", sql, &[&piece]).await? else {
        return feedback_refusal(unflagged, true);
    };
    let Some((owner, teammate)) = team_of(&ctx, row.try_get(0)?, me).await? else {
        return feedback_refusal(unflagged, true);
    };
    if owner != *me && !teammate {
        return feedback_refusal(unflagged, false);
    }
    let sql = r#"update game_jam_feedback set "helpfulAt" = case when $2 then $3::timestamp end, "updatedAt" = $3
        where id = $1 and "removedAt" is null and ("helpfulAt" is null) = $2"#;
    ctx.db.all("gameJamFeedback.helpful", sql, &[&piece, &helpful, &At::now()]).await?;
    Reply::json(&Success { success: true })
}

async fn helpful(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    mark(ctx, true).await
}

async fn unhelpful(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    mark(ctx, false).await
}

// ─── Suggested themes ───────────────────────────────────────────────────────

struct Window {
    id: String,
    creator: String,
    starts_at: At,
    voting: bool,
    opens_at: Option<At>,
}

impl Window {
    fn read(row: &tokio_postgres::Row) -> Result<Window, Fail> {
        Ok(Window {
            id: row.try_get(0)?,
            creator: row.try_get(1)?,
            starts_at: row.try_get(2)?,
            voting: row.try_get(3)?,
            opens_at: row.try_get(4)?,
        })
    }

    /// `themeVotingPhase` is `before`.
    fn taking(&self, now: At) -> bool {
        self.voting && now < self.starts_at && self.opens_at.is_some_and(|opens| now < opens)
    }
}

const WINDOW: &str = r#"select id, "createdById", "startsAt", "themeVoting", "themeVoteOpensAt" from game_jam where "#;

/// `suggestionKey`.
fn key(text: &str) -> String {
    js::trim(text).to_lowercase()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    id: String,
    text: String,
    created_at: At,
    shortlisted: bool,
}

#[derive(Serialize)]
struct Suggester {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    text: String,
    count: usize,
    suggesters: Vec<Suggester>,
    on_shortlist: bool,
}

async fn suggestions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = format!("{WINDOW}slug = $1");
    let row = ctx.db.one("gameJam.suggestions", &sql, &[&ctx.param("slug")]).await?;
    let Some(row) = row else { return Ok(Reply::error(404, "Jam not found")) };
    let jam = Window::read(&row)?;
    let now = At::now();
    let sql = r#"select text from game_jam_theme_candidate where "jamId" = $1"#;
    let listed = ctx.db.all("gameJamThemeCandidate.texts", sql, &[&jam.id]).await?;
    let listed = listed.iter().map(|row| Ok(key(row.try_get(0)?))).collect::<Result<HashSet<_>, Fail>>()?;
    // Only once the vote has opened is a suggester told what reached the shortlist.
    let show = jam.voting && (now >= jam.starts_at || jam.opens_at.is_none_or(|opens| now >= opens));
    let sql = r#"select id, text, "createdAt" from game_jam_theme_suggestion where "jamId" = $1 and "userId" = $2
        order by "createdAt", id"#;
    let mut mine = Vec::new();
    for row in ctx.db.all("gameJamThemeSuggestion.mine", sql, &[&jam.id, me]).await? {
        let text: String = row.try_get(1)?;
        let shortlisted = show && listed.contains(&key(&text));
        mine.push(Mine { id: row.try_get(0)?, text, created_at: row.try_get(2)?, shortlisted });
    }
    let all = if ctx.is_admin() {
        let sql = r#"select s.text, u.id, coalesce(u.name, u.handle, '') from game_jam_theme_suggestion s
            join "user" u on u.id = s."userId" where s."jamId" = $1 order by s."createdAt", s.id"#;
        let mut groups: Vec<Group> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        for row in ctx.db.all("gameJamThemeSuggestion.all", sql, &[&jam.id]).await? {
            let text: String = row.try_get(0)?;
            let key = key(&text);
            let at = *places.entry(key.clone()).or_insert_with(|| {
                let on_shortlist = listed.contains(&key);
                groups.push(Group { text, count: 0, suggesters: Vec::new(), on_shortlist });
                groups.len() - 1
            });
            groups[at].count += 1;
            groups[at].suggesters.push(Suggester { id: row.try_get(1)?, name: row.try_get(2)? });
        }
        groups.sort_by_key(|group| std::cmp::Reverse(group.count));
        Some(groups)
    } else {
        None
    };

    #[derive(Serialize)]
    struct View {
        open: bool,
        limit: u32,
        mine: Vec<Mine>,
        all: Option<Vec<Group>>,
    }
    #[derive(Serialize)]
    struct Shown {
        view: View,
    }
    private(&Shown { view: View { open: jam.taking(now), limit: 3, mine, all } })
}

struct Suggestion(String);

impl Input for Suggestion {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Suggestion(valid::object(given.body)?.must("text", valid::text(0..=360))?.to_owned()))
    }
}

fn closed() -> Result<Reply, Fail> {
    coded(409, "JAM_SUGGESTIONS_CLOSED", "Theme suggestions for this jam are closed", None)
}

async fn suggest(ctx: Ctx, Suggestion(raw): Suggestion) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::refusal(&ctx, me, "comment").await?;
    // `normaliseSuggestion`.
    let spaced: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text = spaced.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if !(3..=120).contains(&js::len(&text)) {
        return coded(400, "INVALID_INPUT", "Check the form and try again", None);
    }
    let Some(found) = jam_id(&ctx, ctx.param("slug")).await? else { return not_found_code() };
    let now = At::now();
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-suggestions:{found}:{me}")).await?;
    let sql = format!("{WINDOW}id = $1");
    let Some(row) = tx.one("gameJam.window", &sql, &[&found]).await? else { return not_found_code() };
    let jam = Window::read(&row)?;
    if !jam.taking(now) {
        return closed();
    }
    let forbidden = || coded(403, "FORBIDDEN", "You don't have access to this", None);
    let sql = r#"select 1 from "user" where id = $1 and "bannedUntil" > $2"#;
    if tx.one("user.banned", sql, &[me, &now]).await?.is_some() {
        return forbidden();
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if tx.one("userBlock.between", sql, &[&jam.creator, me]).await?.is_some() {
        return forbidden();
    }
    let sql = r#"select text from game_jam_theme_suggestion where "jamId" = $1 and "userId" = $2"#;
    let existing = tx.all("gameJamThemeSuggestion.texts", sql, &[&jam.id, me]).await?;
    for row in &existing {
        if key(row.try_get(0)?) == key(&text) {
            return coded(409, "CONFLICT", "Someone else changed this first", None);
        }
    }
    if existing.len() >= 3 {
        let said = "You can suggest up to 3 themes for a jam";
        return coded(409, "JAM_SUGGESTION_LIMIT", said, Some(3));
    }
    let made = id::cuid();
    let sql = r#"insert into game_jam_theme_suggestion (id, "jamId", "userId", text) values ($1, $2, $3, $4)
        returning "createdAt""#;
    let row = tx.one("gameJamThemeSuggestion.create", sql, &[&made, &jam.id, me, &text]).await?;
    let created_at = row.ok_or_else(|| Fail::broke("no suggestion was written"))?.try_get(0)?;
    tx.commit().await?;

    #[derive(Serialize)]
    struct Made {
        suggestion: Mine,
    }
    let suggestion = Mine { id: made, text, created_at, shortlisted: false };
    Ok(Reply::json(&Made { suggestion })?.status(StatusCode::CREATED))
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(found) = jam_id(&ctx, ctx.param("slug")).await? else { return not_found_code() };
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-suggestions:{found}:{me}")).await?;
    let sql = format!("{WINDOW}id = $1");
    let Some(row) = tx.one("gameJam.window", &sql, &[&found]).await? else { return not_found_code() };
    if !Window::read(&row)?.taking(At::now()) {
        return closed();
    }
    let sql = r#"delete from game_jam_theme_suggestion where id = $1 and "jamId" = $2 and "userId" = $3 returning 1"#;
    if tx.all("gameJamThemeSuggestion.delete", sql, &[&ctx.param("id"), &found, me]).await?.len() != 1 {
        return not_found_code();
    }
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}
