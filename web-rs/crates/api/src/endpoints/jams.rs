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
use crate::valid::{self, No, array, boolean, object};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::POST, "/api/jams", create).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::GET, "/api/jams/$slug", one).for_whom(Who::Anybody).limit(READ),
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

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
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
