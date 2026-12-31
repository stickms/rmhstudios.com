//! Game jams (`lib/competitive`): one jam, making and deleting one, entering, a team as it is read and left, the
//! feedback a team reads, theme suggestions and the shortlist. Editing a jam, inviting, answering an invitation and
//! rating stay Node's: each tells somebody.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode, header};
use serde::ser::{Serialize, SerializeMap, Serializer};
use tokio_postgres::Row;

use crate::db::Tx;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::restrictions;
use crate::valid::{self, No, array, boolean, object};

pub fn endpoints() -> Vec<Endpoint> {
    let team = "/api/jams/$slug/entries/$entryId/team";
    let helpful = "/api/jams/$slug/feedback/$id/helpful";
    let suggestions = "/api/jams/$slug/suggestions";
    vec![
        endpoint(Method::POST, "/api/jams", create).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug", one).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/jams/$slug", delete).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/jams/$slug/entry", enter).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug/entries/$entryId/feedback", feedback).limit(READ),
        endpoint(Method::GET, team, read_team).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, team, leave_team).limit(WRITE),
        endpoint(Method::POST, helpful, mark).limit(WRITE),
        endpoint(Method::DELETE, helpful, unmark).limit(WRITE),
        endpoint(Method::GET, suggestions, suggested).limit(READ),
        endpoint(Method::POST, suggestions, suggest).limit(WRITE),
        endpoint(Method::DELETE, "/api/jams/$slug/suggestions/$id", withdraw).limit(WRITE),
        endpoint(Method::PUT, "/api/jams/$slug/theme-candidates", shortlist).for_whom(Who::Admin).limit(WRITE),
    ]
}

/// An object in the order it was filled.
struct Keyed<T>(Vec<(String, T)>);

impl<T: Serialize> Serialize for Keyed<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

#[derive(serde::Serialize)]
struct Refusal<'a> {
    error: &'a str,
    code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<u32>,
}

fn refused(status: u16, code: &str, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::json(&Refusal { error, code, max: None })?
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)))
}

fn said(status: u16, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, error))
}

fn not_found_code() -> Result<Reply, Fail> {
    refused(404, "NOT_FOUND", "That doesn't exist (or was removed)")
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(serde::Serialize)]
struct Ok_ {
    ok: bool,
}

#[derive(serde::Serialize)]
struct Success {
    success: bool,
}

async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("lock.key", "select pg_advisory_xact_lock(hashtext($1::text))::text", &[&key]).await?;
    Ok(())
}

fn candidates_lock(jam: &str) -> String {
    format!("jam-theme-candidates:{jam}")
}

fn member_lock(jam: &str, member: &str) -> String {
    format!("jam-team:{jam}:{member}")
}

/// `z.coerce.date()`, of what a form sends.
fn date(value: &Json) -> Result<At, No> {
    if value.is_null() {
        return Ok(At(0));
    }
    if let Some(text) = value.as_str() {
        return At::parse(text).ok_or(No);
    }
    let number = value.as_f64().filter(|n| (0.0..=253_402_300_799_999.0).contains(n)).ok_or(No)?;
    Ok(At(number as i64))
}

fn candidates(value: &Json) -> Result<Vec<String>, No> {
    let list = array(0..=24, valid::text(0..=240))(value)?;
    Ok(list.into_iter().map(str::to_owned).collect())
}

/// `validateCandidates`: the texts, or what the member is told.
fn shortlisted(raw: &[String]) -> Result<Vec<String>, &'static str> {
    let texts: Vec<String> = raw.iter().map(|text| js::trim(text).to_owned()).collect();
    if !(3..=12).contains(&texts.len()) {
        return Err("Offer 3 to 12 themes");
    }
    if texts.iter().any(|text| text.is_empty()) {
        return Err("A theme cannot be empty");
    }
    if texts.iter().any(|text| js::len(text) > 120) {
        return Err("A theme can be at most 120 characters");
    }
    let seen: HashSet<String> = texts.iter().map(|text| text.to_lowercase()).collect();
    if seen.len() != texts.len() {
        return Err("Each theme must be different");
    }
    Ok(texts)
}

async fn audit(tx: &Tx, admin: &str, action: &str, jam: &str, detail: &str) -> Result<(), Fail> {
    let detail = js::stored(detail, 500);
    let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
        values ($1, $2, $3, 'game_jam', $4, $5)"#;
    tx.all("adminAuditLog.create", sql, &[&cuid(), &admin, &action, &jam, &detail]).await?;
    Ok(())
}

// ─── Making and deleting ────────────────────────────────────────────────────────────────────────────────────────

struct NewJam {
    title: String,
    description: String,
    theme: String,
    starts: At,
    submit_ends: At,
    rating_ends: At,
    voting: bool,
    candidates: Vec<String>,
    opens: Option<At>,
}

impl Input for NewJam {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewJam {
            title: fields.must("title", valid::trimmed(3..=100))?.to_owned(),
            description: fields.must("description", valid::trimmed(1..=1000))?.to_owned(),
            theme: fields.must("theme", valid::trimmed(1..=120))?.to_owned(),
            starts: fields.must("startsAt", date)?,
            submit_ends: fields.must("submitEndsAt", date)?,
            rating_ends: fields.must("ratingEndsAt", date)?,
            voting: fields.maybe("themeVoting", boolean)?.unwrap_or(false),
            candidates: fields.maybe("themeCandidates", candidates)?.unwrap_or_default(),
            opens: fields.maybe("themeVoteOpensAt", date)?,
        })
    }
}

fn slugify(title: &str) -> String {
    let mut base = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            base.push(c);
        } else if !base.ends_with('-') {
            base.push('-');
        }
    }
    let base: String = base.trim_matches('-').chars().take(40).collect();
    let random = cuid();
    let tail = &random[random.len().saturating_sub(5)..];
    format!("{}-{tail}", if base.is_empty() { "jam" } else { &base })
}

#[derive(serde::Serialize)]
struct Slug {
    slug: String,
}

async fn create(ctx: Ctx, new: NewJam) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let order = "Dates must run: start, submissions close, rating close";
    if !(new.starts < new.submit_ends && new.submit_ends < new.rating_ends) {
        return refused(400, "JAM_DATES_ORDER", order);
    }
    let (mut theme, mut texts, mut opens) = (new.theme, Vec::new(), None);
    if new.voting {
        texts = match shortlisted(&new.candidates) {
            Ok(texts) => texts,
            Err(error) => return said(400, error),
        };
        let at = new.opens.unwrap_or_else(At::now);
        if at >= new.starts {
            return refused(400, "JAM_VOTE_OPENS_LATE", "Voting must open before the jam starts");
        }
        opens = Some(at);
        theme = texts.first().cloned().unwrap_or(theme);
    }
    let (id, slug) = (cuid(), slugify(&new.title));
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into game_jam (id, slug, title, description, theme, "startsAt", "submitEndsAt",
            "ratingEndsAt", "createdById", "themeVoting", "themeVoteOpensAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)"#;
    let voting = new.voting;
    tx.all(
        "gameJam.create",
        sql,
        &[
            &id,
            &slug,
            &new.title,
            &new.description,
            &theme,
            &new.starts,
            &new.submit_ends,
            &new.rating_ends,
            me,
            &voting,
            &opens,
        ],
    )
    .await?;
    add_candidates(&tx, &id, &texts).await?;
    tx.commit().await?;
    Ok(Reply::json(&Slug { slug })?.status(StatusCode::CREATED))
}

async fn add_candidates(tx: &Tx, jam: &str, texts: &[String]) -> Result<(), Fail> {
    for (position, text) in texts.iter().enumerate() {
        let sql = r#"insert into game_jam_theme_candidate (id, "jamId", text, position) values ($1, $2, $3, $4)"#;
        tx.all("gameJamThemeCandidate.create", sql, &[&cuid(), &jam, text, &(position as i32)]).await?;
    }
    Ok(())
}

async fn jam_id(ctx: &Ctx) -> Result<Option<String>, Fail> {
    let sql = "select id from game_jam where slug = $1";
    let row = ctx.db.one("gameJam.idBySlug", sql, &[&ctx.param("slug")]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(id) = jam_id(&ctx).await? else { return not_found_code() };
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("game-jam:{id}")).await?;
    lock(&tx, &candidates_lock(&id)).await?;
    let sql = "select slug, title from game_jam where id = $1";
    let Some(jam) = tx.one("gameJam.forDelete", sql, &[&id]).await? else { return not_found_code() };
    let sql = r#"delete from game_jam where id = $1 and "startsAt" > $2
        and not exists (select 1 from game_jam_entry e where e."jamId" = game_jam.id) returning id"#;
    if tx.all("gameJam.delete", sql, &[&id, &At::now()]).await?.len() != 1 {
        return refused(409, "JAM_DELETE_STARTED", "A jam that has started or has entries cannot be deleted");
    }
    let detail = format!("{}: {}", jam.try_get::<_, &str>(0)?, jam.try_get::<_, &str>(1)?);
    audit(&tx, me, "game-jam-delete", &id, &detail).await?;
    tx.commit().await?;
    Reply::json(&Ok_ { ok: true })
}

// ─── One jam ────────────────────────────────────────────────────────────────────────────────────────────────────

struct Jam {
    id: String,
    slug: String,
    theme: String,
    starts: At,
    submit_ends: At,
    rating_ends: At,
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Summary {
    slug: String,
    title: String,
    description: String,
    theme: Option<String>,
    theme_voting: bool,
    theme_vote_open: bool,
    starts_at: At,
    submit_ends_at: At,
    rating_ends_at: At,
    phase: &'static str,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    #[serde(flatten)]
    base: Summary,
    entries: Vec<EntryView>,
    my_entry_id: Option<String>,
    my_team: Option<Vec<Teammate>>,
    team_entry_id: Option<String>,
    my_ratings: Keyed<Mine>,
    my_feedback: Keyed<MyFeedback>,
    my_builds: Vec<MyBuild>,
    results: bool,
}

#[derive(serde::Serialize)]
struct Viewed {
    jam: View,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Build {
    slug: String,
    title: String,
    description: Option<String>,
    thumbnail_url: Option<String>,
}

#[derive(serde::Serialize, Clone, Copy)]
struct Scores {
    fun: f64,
    creativity: f64,
    theme: f64,
    polish: f64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct EntryView {
    id: String,
    own: bool,
    build: Build,
    user: Person,
    team: Vec<Person>,
    viewer_team_state: Option<&'static str>,
    rateable: bool,
    averages: Option<Scores>,
    rating_count: i64,
    score: f64,
    feedback_count: Option<i64>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    entry_id: String,
    fun: i32,
    creativity: i32,
    theme: i32,
    polish: i32,
}

#[derive(serde::Serialize)]
struct MyFeedback {
    body: String,
    anonymous: bool,
    helpful: bool,
}

#[derive(serde::Serialize)]
struct MyBuild {
    id: String,
    title: String,
}

/// The theme a started voting jam shows while nobody has settled it (`computeWinner`).
async fn winner(ctx: &Ctx, jam: &str) -> Result<Option<String>, Fail> {
    let sql = r#"select c.text from game_jam_theme_candidate c where c."jamId" = $1
        order by (select count(*) from game_jam_theme_vote v join "user" u on u.id = v."userId"
            where v."candidateId" = c.id and v."jamId" = $1 and (u."bannedUntil" is null or u."bannedUntil" <= $2)) desc,
            c.position limit 1"#;
    let row = ctx.db.one("gameJamThemeCandidate.winner", sql, &[&jam, &At::now()]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?)
}

fn scores(row: &Row, from: usize) -> Result<[i32; 4], Fail> {
    Ok([row.try_get(from)?, row.try_get(from + 1)?, row.try_get(from + 2)?, row.try_get(from + 3)?])
}

struct TeamRow {
    entry: String,
    member: String,
    accepted: bool,
    person: Person,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let sql = r#"select id, slug, title, description, theme, "startsAt", "submitEndsAt", "ratingEndsAt",
            "themeVoting", "themeVoteOpensAt", "themeResolvedAt" from game_jam where slug = $1"#;
    let Some(row) = ctx.db.one("gameJam.bySlug", sql, &[&ctx.param("slug")]).await? else {
        return said(404, "Jam not found");
    };
    let jam = Jam {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        theme: row.try_get(4)?,
        starts: row.try_get(5)?,
        submit_ends: row.try_get(6)?,
        rating_ends: row.try_get(7)?,
    };
    let (voting, opens, resolved): (bool, Option<At>, Option<At>) =
        (row.try_get(8)?, row.try_get(9)?, row.try_get(10)?);
    let now = At::now();
    let phase = if now < jam.starts {
        "upcoming"
    } else if now < jam.submit_ends {
        "open"
    } else if now < jam.rating_ends {
        "rating"
    } else {
        "done"
    };
    let mut theme = None;
    if now >= jam.starts {
        if voting && resolved.is_none() {
            theme = winner(&ctx, &jam.id).await?;
        }
        theme = theme.or_else(|| Some(jam.theme.clone()));
    }
    let base = Summary {
        slug: jam.slug.clone(),
        title: row.try_get(2)?,
        description: row.try_get(3)?,
        theme,
        theme_voting: voting,
        theme_vote_open: voting && now < jam.starts && opens.is_none_or(|opens| now >= opens),
        starts_at: jam.starts,
        submit_ends_at: jam.submit_ends,
        rating_ends_at: jam.rating_ends,
        phase,
    };
    let mut view = View {
        base,
        entries: Vec::new(),
        my_entry_id: None,
        my_team: None,
        team_entry_id: None,
        my_ratings: Keyed(Vec::new()),
        my_feedback: Keyed(Vec::new()),
        my_builds: Vec::new(),
        results: false,
    };
    if phase == "upcoming" {
        return private(&Viewed { jam: view });
    }

    let entry_sql = format!(
        r#"select e.id, e."userId", b.slug, b.title, b.description, b."thumbnailUrl", {}
        from game_jam_entry e join user_build b on b.id = e."buildId" join {} on u.id = e."userId"
        where e."jamId" = $1 order by e."createdAt", e.id limit 200"#,
        people::COLUMNS,
        people::FROM
    );
    let team_sql = format!(
        r#"select m."entryId", m."userId", m.status, {} from game_jam_team_member m join {} on u.id = m."userId"
        where m."jamId" = $1 and (m.status = 'accepted' or m."userId" = $2::text)
        order by m."invitedAt", m."userId""#,
        people::COLUMNS,
        people::FROM
    );
    let entry_args: [&dyn crate::db::Arg; 1] = [&jam.id];
    let team_args: [&dyn crate::db::Arg; 2] = [&jam.id, &viewer];
    let (entries, team) = tokio::try_join!(
        ctx.db.all("gameJamEntry.ofJam", &entry_sql, &entry_args),
        ctx.db.all("gameJamTeamMember.ofJam", &team_sql, &team_args),
    )?;
    let team = team
        .iter()
        .map(|row| {
            Ok(TeamRow {
                entry: row.try_get(0)?,
                member: row.try_get(1)?,
                accepted: row.try_get::<_, &str>(2)? == "accepted",
                person: Person::read(&ctx.app, row, 3)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let ids = entries.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let owners = entries.iter().map(|row| row.try_get(1)).collect::<Result<Vec<String>, _>>()?;
    let accepted =
        |entry: &str, member: &str| team.iter().any(|row| row.accepted && row.entry == entry && row.member == member);
    let state = |entry: &str, owner: &str| {
        let viewer = viewer.as_deref()?;
        if viewer == owner {
            return Some("owner");
        }
        let mine = team.iter().rfind(|row| row.entry == entry && row.member == viewer)?;
        Some(if mine.accepted { "teammate" } else { "invited" })
    };

    view.results = phase == "done";
    let mut averaged: HashMap<String, (Scores, i64)> = HashMap::new();
    if view.results {
        let sql = r#"select r."entryId", count(*), coalesce(sum(r.fun), 0)::int8, coalesce(sum(r.creativity), 0)::int8,
                coalesce(sum(r.theme), 0)::int8, coalesce(sum(r.polish), 0)::int8
            from game_jam_rating r join game_jam_entry e on e.id = r."entryId" where e."jamId" = $1
            group by r."entryId""#;
        let grouped = ctx.db.all("gameJamRating.grouped", sql, &[&jam.id]).await?;
        let mut pairs: HashSet<(&str, &str)> =
            ids.iter().map(String::as_str).zip(owners.iter().map(String::as_str)).collect();
        pairs.extend(team.iter().filter(|row| row.accepted).map(|row| (row.entry.as_str(), row.member.as_str())));
        let raters: Vec<String> = owners.iter().chain(team.iter().map(|row| &row.member)).cloned().collect();
        let sql = r#"select r."entryId", r."raterId", r.fun, r.creativity, r.theme, r.polish
            from game_jam_rating r join game_jam_entry e on e.id = r."entryId"
            where e."jamId" = $1 and r."raterId" = any($2)"#;
        let own = ctx.db.all("gameJamRating.ofTeams", sql, &[&jam.id, &raters]).await?;
        for row in &grouped {
            let entry: String = row.try_get(0)?;
            let mut count: i64 = row.try_get(1)?;
            let mut sum: [i64; 4] = [row.try_get(2)?, row.try_get(3)?, row.try_get(4)?, row.try_get(5)?];
            for rating in &own {
                let (of, by): (&str, &str) = (rating.try_get(0)?, rating.try_get(1)?);
                if of != entry || !pairs.contains(&(of, by)) {
                    continue;
                }
                for (total, score) in sum.iter_mut().zip(scores(rating, 2)?) {
                    *total -= i64::from(score);
                }
                count -= 1;
            }
            if count <= 0 {
                continue;
            }
            let [fun, creativity, theme, polish] = sum.map(|total| total as f64 / count as f64);
            averaged.insert(entry, (Scores { fun, creativity, theme, polish }, count));
        }
    }

    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut team_entries: HashSet<String> = HashSet::new();
    if let Some(me) = &viewer {
        let sql = r#"select r."entryId", r.fun, r.creativity, r.theme, r.polish
            from game_jam_rating r join game_jam_entry e on e.id = r."entryId"
            where r."raterId" = $1 and e."jamId" = $2"#;
        for row in ctx.db.all("gameJamRating.mine", sql, &[me, &jam.id]).await? {
            let [fun, creativity, theme, polish] = scores(&row, 1)?;
            let entry: String = row.try_get(0)?;
            view.my_ratings.0.push((entry.clone(), Mine { entry_id: entry, fun, creativity, theme, polish }));
        }
        if !ids.is_empty() {
            let sql = r#"select "entryId", body, anonymous, "helpfulAt" from game_jam_feedback
                where "authorId" = $1 and "entryId" = any($2) and "removedAt" is null"#;
            for row in ctx.db.all("gameJamFeedback.mine", sql, &[me, &ids]).await? {
                let entry: String = row.try_get(0)?;
                let piece = MyFeedback {
                    body: row.try_get(1)?,
                    anonymous: row.try_get(2)?,
                    helpful: row.try_get::<_, Option<At>>(3)?.is_some(),
                };
                match view.my_feedback.0.iter_mut().find(|(known, _)| *known == entry) {
                    Some((_, known)) => *known = piece,
                    None => view.my_feedback.0.push((entry, piece)),
                }
            }
        }
        for (entry, owner) in ids.iter().zip(&owners) {
            if matches!(state(entry, owner), Some("owner" | "teammate")) {
                team_entries.insert(entry.clone());
            }
        }
        if !team_entries.is_empty() {
            let wanted: Vec<String> = team_entries.iter().cloned().collect();
            let sql = r#"select "entryId", count(*) from game_jam_feedback
                where "entryId" = any($1) and "removedAt" is null group by "entryId""#;
            for row in ctx.db.all("gameJamFeedback.counts", sql, &[&wanted]).await? {
                counts.insert(row.try_get(0)?, row.try_get(1)?);
            }
        }
        if phase == "open" {
            let sql = r#"select id, title from user_build
                where "userId" = $1 and visibility::text = 'PUBLIC' and "createdAt" >= $2
                order by "createdAt" desc, id limit 50"#;
            for row in ctx.db.all("userBuild.forJam", sql, &[me, &jam.starts]).await? {
                view.my_builds.push(MyBuild { id: row.try_get(0)?, title: row.try_get(1)? });
            }
        }
    }

    for (row, (id, owner)) in entries.iter().zip(ids.iter().zip(&owners)) {
        let found = averaged.get(id);
        let score = found.map_or(0.0, |(a, _)| {
            let sum = a.fun + a.creativity + a.theme + a.polish;
            (sum / 4.0 * 100.0 + 0.5).floor() / 100.0
        });
        view.entries.push(EntryView {
            id: id.clone(),
            own: viewer.as_deref() == Some(owner.as_str()),
            build: Build {
                slug: row.try_get(2)?,
                title: row.try_get(3)?,
                description: row.try_get(4)?,
                thumbnail_url: row.try_get(5)?,
            },
            user: Person::read(&ctx.app, row, 6)?,
            team: team.iter().filter(|t| t.accepted && t.entry == *id).map(|t| t.person.clone()).collect(),
            viewer_team_state: state(id, owner),
            rateable: matches!(phase, "open" | "rating")
                && viewer.as_ref().is_some_and(|me| me != owner && !accepted(id, me)),
            averages: found.map(|(a, _)| *a),
            rating_count: found.map_or(0, |(_, count)| *count),
            score,
            feedback_count: team_entries.contains(id).then(|| counts.get(id).copied().unwrap_or(0)),
        });
    }
    if view.results {
        view.entries.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.rating_count.cmp(&a.rating_count)));
    }
    view.my_entry_id = view.entries.iter().find(|entry| entry.own).map(|entry| entry.id.clone());
    if let (Some(entry), Some(me)) = (&view.my_entry_id, &viewer) {
        view.my_team = Some(teammates(&ctx, entry, me, Some(me)).await?);
    }
    view.team_entry_id =
        view.entries.iter().find(|e| e.viewer_team_state == Some("teammate")).map(|entry| entry.id.clone());
    private(&Viewed { jam: view })
}

// ─── Entering ───────────────────────────────────────────────────────────────────────────────────────────────────

struct Entering(String);

impl Input for Entering {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Entering(object(given.body)?.must("buildId", valid::text(1..=64))?.to_owned()))
    }
}

async fn enter(ctx: Ctx, Entering(build): Entering) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select id, "startsAt", "submitEndsAt" from game_jam where slug = $1"#;
    let Some(jam) = ctx.db.one("gameJam.window", sql, &[&ctx.param("slug")]).await? else {
        return said(404, "Jam not found");
    };
    let (id, starts, ends): (String, At, At) = (jam.try_get(0)?, jam.try_get(1)?, jam.try_get(2)?);
    let now = At::now();
    if now < starts || now >= ends {
        return said(409, "Submissions are not open");
    }
    let sql = r#"select "userId", visibility::text, "createdAt" from user_build where id = $1"#;
    let found = ctx.db.one("userBuild.forEntry", sql, &[&build]).await?;
    let Some(found) = found.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|owner| owner == me)) else {
        return said(403, "Pick one of your own builds");
    };
    if found.try_get::<_, &str>(1)? != "PUBLIC" {
        return said(400, "The build must be public");
    }
    if found.try_get::<_, At>(2)? < starts {
        return said(400, "The build must be made during the jam");
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("game-jam:{id}")).await?;
    if tx.one("gameJam.still", "select id from game_jam where id = $1", &[&id]).await?.is_none() {
        return said(404, "Jam not found");
    }
    lock(&tx, &member_lock(&id, me)).await?;
    let sql = r#"select id from game_jam_entry where "jamId" = $1 and "userId" = $2"#;
    let mine: Option<String> =
        tx.one("gameJamEntry.mine", sql, &[&id, me]).await?.map(|row| row.try_get(0)).transpose()?;
    // Credited on another's entry already.
    let sql = r#"select b.title from game_jam_team_member m join game_jam_entry e on e.id = m."entryId"
            join user_build b on b.id = e."buildId"
        where m."jamId" = $1 and m."userId" = $2 and m.status = 'accepted' and m."entryId" is distinct from $3::text
        limit 1"#;
    if let Some(elsewhere) = tx.one("gameJamTeamMember.elsewhere", sql, &[&id, me, &mine]).await? {
        return said(409, &format!("You are already on {}", elsewhere.try_get::<_, &str>(0)?));
    }
    let sql = r#"insert into game_jam_entry (id, "jamId", "userId", "buildId") values ($1, $2, $3, $4)
        on conflict ("jamId", "userId") do update set "buildId" = excluded."buildId""#;
    if let Err(error) = tx.all("gameJamEntry.upsert", sql, &[&cuid(), &id, me, &build]).await {
        if error.is_unique_violation() {
            return said(409, "That build is already entered");
        }
        return Err(error);
    }
    if mine.is_none() {
        let sql = r#"delete from game_jam_team_member where "jamId" = $1 and "userId" = $2 and status = 'invited'"#;
        tx.all("gameJamTeamMember.forgetInvites", sql, &[&id, me]).await?;
    }
    tx.commit().await?;
    Reply::json(&Ok_ { ok: true })
}

// ─── Teams ──────────────────────────────────────────────────────────────────────────────────────────────────────

struct Entry {
    id: String,
    owner: String,
    starts: At,
    submit_ends: At,
}

/// `readEntry`: the entry of the address, if it is of the jam of the address.
async fn entry_of(ctx: &Ctx) -> Result<Option<Entry>, Fail> {
    let sql = r#"select e.id, e."userId", j."startsAt", j."submitEndsAt" from game_jam_entry e
        join game_jam j on j.id = e."jamId" where e.id = $1 and j.slug = $2"#;
    let row = ctx.db.one("gameJamEntry.facts", sql, &[&ctx.param("entryId"), &ctx.param("slug")]).await?;
    row.map(|row| {
        Ok(Entry { id: row.try_get(0)?, owner: row.try_get(1)?, starts: row.try_get(2)?, submit_ends: row.try_get(3)? })
    })
    .transpose()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Teammate {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
    status: &'static str,
    invited_at: At,
}

async fn teammates(ctx: &Ctx, entry: &str, owner: &str, viewer: Option<&str>) -> Result<Vec<Teammate>, Fail> {
    let sql = format!(
        r#"select m.status, m."invitedAt", {} from game_jam_team_member m join {} on u.id = m."userId"
        where m."entryId" = $1 and (m.status = 'accepted' or ($2 and m.status = 'invited') or m."userId" = $3::text)
        order by m."invitedAt", m."userId" limit 3"#,
        people::COLUMNS,
        people::FROM
    );
    let is_owner = viewer == Some(owner);
    let own = viewer.filter(|_| !is_owner);
    let rows = ctx.db.all("gameJamTeamMember.ofEntry", &sql, &[&entry, &is_owner, &own]).await?;
    rows.iter()
        .map(|row| {
            let person = Person::read(&ctx.app, row, 2)?;
            Ok(Teammate {
                id: person.id,
                name: person.name,
                handle: person.handle,
                image: person.image,
                status: if row.try_get::<_, &str>(0)? == "accepted" { "accepted" } else { "invited" },
                invited_at: row.try_get(1)?,
            })
        })
        .collect()
}

#[derive(serde::Serialize)]
struct Team {
    team: Vec<Teammate>,
    max: u32,
}

async fn read_team(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(entry) = entry_of(&ctx).await? else { return refused(404, "not-found", "Not found") };
    let viewer = ctx.member().map(|user| user.id.as_str());
    private(&Team { team: teammates(&ctx, &entry.id, &entry.owner, viewer).await?, max: 3 })
}

struct Leaving(String);

impl Input for Leaving {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("userId", 1..=64)?.map(|id| Leaving(id.to_owned())).ok_or(Invalid::Query)
    }
}

async fn leave_team(ctx: Ctx, Leaving(member): Leaving) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(entry) = entry_of(&ctx).await? else { return refused(404, "not-found", "Not found") };
    if member != *me && entry.owner != *me {
        return refused(403, "not-owner", "Only the submitter can do that");
    }
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-entry-team:{}", entry.id)).await?;
    let now = At::now();
    if now < entry.starts || now >= entry.submit_ends {
        return refused(409, "closed", "Submissions are closed, so the team can no longer change");
    }
    let sql = r#"delete from game_jam_team_member where "entryId" = $1 and "userId" = $2"#;
    tx.all("gameJamTeamMember.remove", sql, &[&entry.id, &member]).await?;
    tx.commit().await?;
    Reply::json(&Success { success: true })
}

// ─── Feedback ───────────────────────────────────────────────────────────────────────────────────────────────────

/// The entry's submitter and its accepted teammates, if the entry is of this jam.
async fn team_of(ctx: &Ctx, entry: &str) -> Result<Option<(String, Vec<String>)>, Fail> {
    let sql = r#"select e."userId", array(select m."userId"::text from game_jam_team_member m
            where m."entryId" = e.id and m.status = 'accepted')
        from game_jam_entry e join game_jam j on j.id = e."jamId" where e.id = $1 and j.slug = $2"#;
    let row = ctx.db.one("gameJamEntry.team", sql, &[&entry, &ctx.param("slug")]).await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

#[derive(serde::Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Piece {
    id: String,
    body: String,
    anonymous: bool,
    created_at: At,
    helpful: bool,
    author: Option<Author>,
}

#[derive(serde::Serialize)]
struct Pieces {
    feedback: Vec<Piece>,
}

async fn feedback(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let refusal = "You cannot read this feedback";
    let entry = ctx.param("entryId");
    let Some((owner, accepted)) = team_of(&ctx, entry).await? else { return refused(404, "not-found", refusal) };
    let in_team = owner == *me || accepted.contains(me);
    let admin = ctx.is_admin();
    if !in_team && !admin {
        return refused(403, "forbidden", refusal);
    }
    let sql = format!(
        r#"select f.id, f.body, f.anonymous, f."createdAt", f."helpfulAt", {} from game_jam_feedback f
        join {} on u.id = f."authorId" where f."entryId" = $1 and f."removedAt" is null
        order by f."createdAt" desc, f.id desc limit 200"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("gameJamFeedback.ofEntry", &sql, &[&entry]).await?;
    let pieces = rows
        .iter()
        .map(|row| {
            let anonymous: bool = row.try_get(2)?;
            let person = Person::read(&ctx.app, row, 5)?;
            // Only an admin who is not on the team sees who wrote an anonymous piece.
            let reveal = !anonymous || (admin && !in_team);
            Ok(Piece {
                id: row.try_get(0)?,
                body: row.try_get(1)?,
                anonymous,
                created_at: row.try_get(3)?,
                helpful: row.try_get::<_, Option<At>>(4)?.is_some(),
                author: reveal.then_some(Author {
                    id: person.id,
                    name: person.name,
                    handle: person.handle,
                    image: person.image,
                }),
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    private(&Pieces { feedback: pieces })
}

async fn mark(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    flag(ctx, true).await
}

async fn unmark(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    flag(ctx, false).await
}

async fn flag(ctx: Ctx, helpful: bool) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let refusal = "You cannot flag this feedback";
    let sql = r#"select "entryId" from game_jam_feedback where id = $1 and "removedAt" is null"#;
    let Some(row) = ctx.db.one("gameJamFeedback.byId", sql, &[&ctx.param("id")]).await? else {
        return refused(404, "not-found", refusal);
    };
    let entry: String = row.try_get(0)?;
    let Some((owner, accepted)) = team_of(&ctx, &entry).await? else { return refused(404, "not-found", refusal) };
    if owner != *me && !accepted.contains(me) {
        return refused(403, "forbidden", refusal);
    }
    let now = At::now();
    let at = helpful.then_some(now);
    let sql = r#"update game_jam_feedback set "helpfulAt" = $2, "updatedAt" = $3
        where id = $1 and "removedAt" is null and ("helpfulAt" is null) = $4"#;
    ctx.db.all("gameJamFeedback.flag", sql, &[&ctx.param("id"), &at, &now, &helpful]).await?;
    Reply::json(&Success { success: true })
}

// ─── Suggestions and the shortlist ──────────────────────────────────────────────────────────────────────────────

struct Window {
    created_by: String,
    starts: At,
    voting: bool,
    opens: Option<At>,
}

impl Window {
    fn read(row: &Row) -> Result<Window, Fail> {
        Ok(Window {
            created_by: row.try_get(0)?,
            starts: row.try_get(1)?,
            voting: row.try_get(2)?,
            opens: row.try_get(3)?,
        })
    }

    /// `themeVotingPhase(…) === 'before'`.
    fn before(&self, now: At) -> bool {
        self.voting && now < self.starts && self.opens.is_some_and(|opens| now < opens)
    }
}

const WINDOW: &str =
    r#"select "createdById", "startsAt", "themeVoting", "themeVoteOpensAt" from game_jam where id = $1"#;

fn key(text: &str) -> String {
    js::trim(text).to_lowercase()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Suggestion {
    id: String,
    text: String,
    created_at: At,
    shortlisted: bool,
}

#[derive(serde::Serialize)]
struct Suggester {
    id: String,
    name: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    text: String,
    count: usize,
    suggesters: Vec<Suggester>,
    on_shortlist: bool,
}

#[derive(serde::Serialize)]
struct Suggestions {
    open: bool,
    limit: u32,
    mine: Vec<Suggestion>,
    all: Option<Vec<Group>>,
}

#[derive(serde::Serialize)]
struct SuggestionView {
    view: Suggestions,
}

async fn suggested(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(id) = jam_id(&ctx).await? else { return said(404, "Jam not found") };
    let Some(row) = ctx.db.one("gameJam.voteWindow", WINDOW, &[&id]).await? else { return said(404, "Jam not found") };
    let jam = Window::read(&row)?;
    let now = At::now();
    let sql = r#"select text from game_jam_theme_candidate where "jamId" = $1"#;
    let rows = ctx.db.all("gameJamThemeCandidate.texts", sql, &[&id]).await?;
    let list = rows.iter().map(|row| Ok(key(row.try_get(0)?))).collect::<Result<HashSet<String>, Fail>>()?;
    // Told only once the vote has opened.
    let show = jam.voting && !jam.before(now);
    let sql = r#"select id, text, "createdAt" from game_jam_theme_suggestion where "jamId" = $1 and "userId" = $2
        order by "createdAt""#;
    let mine = ctx
        .db
        .all("gameJamThemeSuggestion.mine", sql, &[&id, me])
        .await?
        .iter()
        .map(|row| {
            let text: String = row.try_get(1)?;
            let shortlisted = show && list.contains(&key(&text));
            Ok(Suggestion { id: row.try_get(0)?, text, created_at: row.try_get(2)?, shortlisted })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let mut all = None;
    if ctx.is_admin() {
        let sql = r#"select s.text, u.id, coalesce(u.name, u.handle, '') from game_jam_theme_suggestion s
            join "user" u on u.id = s."userId" where s."jamId" = $1 order by s."createdAt""#;
        let mut groups: Vec<(String, Group)> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for row in ctx.db.all("gameJamThemeSuggestion.all", sql, &[&id]).await? {
            let text: String = row.try_get(0)?;
            let same = key(&text);
            let index = *at.entry(same.clone()).or_insert_with(|| {
                let on_shortlist = list.contains(&same);
                groups.push((same.clone(), Group { text, count: 0, suggesters: Vec::new(), on_shortlist }));
                groups.len() - 1
            });
            if let Some((_, group)) = groups.get_mut(index) {
                group.count += 1;
                group.suggesters.push(Suggester { id: row.try_get(1)?, name: row.try_get(2)? });
            }
        }
        let mut groups: Vec<Group> = groups.into_iter().map(|(_, group)| group).collect();
        groups.sort_by_key(|row| std::cmp::Reverse(row.count));
        all = Some(groups);
    }
    private(&SuggestionView { view: Suggestions { open: jam.before(now), limit: 3, mine, all } })
}

struct Suggesting(String);

impl Input for Suggesting {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Suggesting(object(given.body)?.must("text", valid::text(0..=360))?.to_owned()))
    }
}

fn closed_suggestions() -> Result<Reply, Fail> {
    refused(409, "JAM_SUGGESTIONS_CLOSED", "Theme suggestions for this jam are closed")
}

#[derive(serde::Serialize)]
struct Suggested {
    suggestion: Suggestion,
}

async fn suggest(ctx: Ctx, Suggesting(raw): Suggesting) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    restrictions::check(&ctx, me, "comment").await?;
    let spaced: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text = spaced.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    if !(3..=120).contains(&js::len(&text)) {
        return refused(400, "INVALID_INPUT", "Check the form and try again");
    }
    let Some(id) = jam_id(&ctx).await? else { return not_found_code() };
    let now = At::now();
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-suggestions:{id}:{me}")).await?;
    let Some(row) = tx.one("gameJam.voteWindow", WINDOW, &[&id]).await? else { return not_found_code() };
    let jam = Window::read(&row)?;
    if !jam.before(now) {
        return closed_suggestions();
    }
    let forbidden = || refused(403, "FORBIDDEN", "You don't have access to this");
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    if let Some(user) = tx.one("user.ban", sql, &[me]).await?
        && user.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > now)
    {
        return forbidden();
    }
    let sql = r#"select id from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if tx.one("userBlock.either", sql, &[&jam.created_by, me]).await?.is_some() {
        return forbidden();
    }
    let sql = r#"select text from game_jam_theme_suggestion where "jamId" = $1 and "userId" = $2"#;
    let rows = tx.all("gameJamThemeSuggestion.texts", sql, &[&id, me]).await?;
    for row in &rows {
        if key(row.try_get(0)?) == key(&text) {
            return refused(409, "CONFLICT", "Someone else changed this first");
        }
    }
    if rows.len() >= 3 {
        let error = "You can suggest up to 3 themes for a jam";
        let body = Refusal { error, code: "JAM_SUGGESTION_LIMIT", max: Some(3) };
        return Ok(Reply::json(&body)?.status(StatusCode::CONFLICT));
    }
    let suggestion = cuid();
    let sql = r#"insert into game_jam_theme_suggestion (id, "jamId", "userId", text) values ($1, $2, $3, $4)
        returning "createdAt""#;
    let created_at = tx.must("gameJamThemeSuggestion.create", sql, &[&suggestion, &id, me, &text]).await?.try_get(0)?;
    tx.commit().await?;
    let suggestion = Suggestion { id: suggestion, text, created_at, shortlisted: false };
    Ok(Reply::json(&Suggested { suggestion })?.status(StatusCode::CREATED))
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(id) = jam_id(&ctx).await? else { return not_found_code() };
    let tx = ctx.db.begin().await?;
    lock(&tx, &format!("jam-suggestions:{id}:{me}")).await?;
    let Some(row) = tx.one("gameJam.voteWindow", WINDOW, &[&id]).await? else { return not_found_code() };
    if !Window::read(&row)?.before(At::now()) {
        return closed_suggestions();
    }
    let sql = r#"delete from game_jam_theme_suggestion where id = $1 and "jamId" = $2 and "userId" = $3 returning id"#;
    if tx.all("gameJamThemeSuggestion.delete", sql, &[&ctx.param("id"), &id, me]).await?.len() != 1 {
        return not_found_code();
    }
    tx.commit().await?;
    Reply::json(&Ok_ { ok: true })
}

struct Shortlist(Vec<String>);

impl Input for Shortlist {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Shortlist(object(given.body)?.must("candidates", candidates)?))
    }
}

async fn shortlist(ctx: Ctx, Shortlist(raw): Shortlist) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let texts = match shortlisted(&raw) {
        Ok(texts) => texts,
        Err(error) => return said(400, error),
    };
    let Some(id) = jam_id(&ctx).await? else { return said(404, "Jam not found") };
    let tx = ctx.db.begin().await?;
    lock(&tx, &candidates_lock(&id)).await?;
    let sql = r#"select "themeVoting", "themeResolvedAt", "startsAt" from game_jam where id = $1"#;
    let jam = tx.one("gameJam.forShortlist", sql, &[&id]).await?;
    let Some(jam) = jam.filter(|row| row.try_get::<_, bool>(0).is_ok_and(|voting| voting)) else {
        return said(404, "This jam has no theme vote");
    };
    if jam.try_get::<_, Option<At>>(1)?.is_some() || jam.try_get::<_, At>(2)? <= At::now() {
        return refused(409, "JAM_EDIT_LOCKED", "This can no longer change: the jam has started");
    }
    let sql = r#"select 1 from game_jam_theme_vote where "jamId" = $1 limit 1"#;
    if tx.one("gameJamThemeVote.any", sql, &[&id]).await?.is_some() {
        let error = "The shortlist can no longer change: a member has already voted";
        return refused(409, "JAM_SHORTLIST_LOCKED", error);
    }
    let sql = r#"delete from game_jam_theme_candidate where "jamId" = $1"#;
    tx.all("gameJamThemeCandidate.clear", sql, &[&id]).await?;
    add_candidates(&tx, &id, &texts).await?;
    let first = texts.first().map_or("", String::as_str);
    tx.all("gameJam.theme", "update game_jam set theme = $2 where id = $1", &[&id, &first]).await?;
    audit(&tx, me, "jam.theme-candidates", &id, &format!("{} candidates", texts.len())).await?;
    tx.commit().await?;
    Reply::json(&Ok_ { ok: true })
}
