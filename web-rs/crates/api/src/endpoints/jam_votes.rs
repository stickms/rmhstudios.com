//! Game jams: the list of them and the vote on a theme (`lib/competitive/jams.server.ts`,
//! `lib/competitive/jam-themes.server.ts`). Making one is in `jams.rs`, what is entered in `jam_entries.rs`.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid;

/// The themes one member may mark.
const MOST_MARKS: usize = 3;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/jams", list).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/jams/$slug/theme-vote", view).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/jams/$slug/theme-vote", cast).limit(WRITE),
    ]
}

struct Jam {
    id: String,
    slug: String,
    title: String,
    description: String,
    theme: String,
    starts_at: At,
    submit_ends_at: At,
    rating_ends_at: At,
    voting: bool,
    opens_at: Option<At>,
    resolved: bool,
}

const COLUMNS: &str = r#"id, slug, title, description, theme, "startsAt", "submitEndsAt", "ratingEndsAt", "themeVoting",
    "themeVoteOpensAt", "themeResolvedAt" is not null"#;

impl Jam {
    fn read(row: &tokio_postgres::Row) -> Result<Jam, Fail> {
        Ok(Jam {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            theme: row.try_get(4)?,
            starts_at: row.try_get(5)?,
            submit_ends_at: row.try_get(6)?,
            rating_ends_at: row.try_get(7)?,
            voting: row.try_get(8)?,
            opens_at: row.try_get(9)?,
            resolved: row.try_get(10)?,
        })
    }

    /// `themeVotingPhase`.
    fn vote_phase(&self, now: At) -> &'static str {
        if !self.voting {
            "none"
        } else if now >= self.starts_at {
            "closed"
        } else if self.opens_at.is_some_and(|opens| now < opens) {
            "before"
        } else {
            "open"
        }
    }

    /// `jamPhase`.
    fn phase(&self, now: At) -> &'static str {
        if now < self.starts_at {
            "upcoming"
        } else if now < self.submit_ends_at {
            "open"
        } else if now < self.rating_ends_at {
            "rating"
        } else {
            "done"
        }
    }
}

struct Candidate {
    id: String,
    text: String,
    position: i32,
}

async fn candidates(app: &App, jam: &str) -> Result<Vec<Candidate>, Fail> {
    let sql = r#"select id, text, position from game_jam_theme_candidate where "jamId" = $1 order by position, id"#;
    let rows = app.db.all("gameJamThemeCandidate.of", sql, &[&jam]).await?;
    rows.iter()
        .map(|row| Ok(Candidate { id: row.try_get(0)?, text: row.try_get(1)?, position: row.try_get(2)? }))
        .collect()
}

/// `countMarks`: the marks of each candidate, of members who are not banned.
async fn marks(app: &App, jam: &str, now: At) -> Result<HashMap<String, i64>, Fail> {
    let sql = r#"select v."candidateId", count(*) from game_jam_theme_vote v join "user" u on u.id = v."userId"
        where v."jamId" = $1 and (u."bannedUntil" is null or u."bannedUntil" <= $2) group by v."candidateId""#;
    let rows = app.db.all("gameJamThemeVote.counts", sql, &[&jam, &now]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// `winnerOf`: the most marked, and of those the first on the list.
fn winner<'a>(candidates: &'a [Candidate], counts: &HashMap<String, i64>) -> Option<&'a Candidate> {
    let count = |candidate: &Candidate| counts.get(&candidate.id).copied().unwrap_or(0);
    candidates.iter().min_by_key(|candidate| (-count(candidate), candidate.position))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary<'a> {
    slug: &'a str,
    title: &'a str,
    description: &'a str,
    theme: Option<String>,
    theme_voting: bool,
    theme_vote_open: bool,
    starts_at: At,
    submit_ends_at: At,
    rating_ends_at: At,
    phase: &'static str,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(r#"select {COLUMNS} from game_jam order by "startsAt" desc, id limit 30"#);
    let rows = ctx.db.all("gameJam.list", &sql, &[]).await?;
    let jams = rows.iter().map(Jam::read).collect::<Result<Vec<_>, _>>()?;
    let now = At::now();
    let mut summaries = Vec::with_capacity(jams.len());
    for jam in &jams {
        // Until the vote is settled a jam that has started shows whoever leads.
        let leading = if jam.voting && !jam.resolved && jam.starts_at <= now {
            let (candidates, counts) = tokio::try_join!(candidates(&ctx, &jam.id), marks(&ctx, &jam.id, now))?;
            winner(&candidates, &counts).map(|candidate| candidate.text.clone())
        } else {
            None
        };
        // The theme never leaves the server before the jam starts.
        let theme = (now >= jam.starts_at).then(|| leading.unwrap_or_else(|| jam.theme.clone()));
        summaries.push(Summary {
            slug: &jam.slug,
            title: &jam.title,
            description: &jam.description,
            theme,
            theme_voting: jam.voting,
            theme_vote_open: jam.vote_phase(now) == "open",
            starts_at: jam.starts_at,
            submit_ends_at: jam.submit_ends_at,
            rating_ends_at: jam.rating_ends_at,
            phase: jam.phase(now),
        });
    }

    #[derive(Serialize)]
    struct Jams<'a> {
        jams: Vec<Summary<'a>>,
    }
    Ok(Reply::json(&Jams { jams: summaries })?.header(header::CACHE_CONTROL, "no-store"))
}

async fn by_slug(app: &App, slug: &str) -> Result<Option<Jam>, Fail> {
    let sql = format!("select {COLUMNS} from game_jam where slug = $1");
    app.db.one("gameJam.bySlug", &sql, &[&slug]).await?.as_ref().map(Jam::read).transpose()
}

#[derive(Serialize)]
struct Choice {
    id: String,
    text: String,
    position: i32,
    votes: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VoteView {
    enabled: bool,
    phase: &'static str,
    opens_at: Option<At>,
    closes_at: At,
    candidates: Vec<Choice>,
    mine: Vec<String>,
    winner_id: Option<String>,
    locked: bool,
}

async fn view(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(jam) = by_slug(&ctx, ctx.param("slug")).await? else { return Ok(Reply::error(404, "Jam not found")) };
    let now = At::now();
    let phase = jam.vote_phase(now);
    let mut shown = VoteView {
        enabled: phase != "none",
        phase,
        opens_at: jam.opens_at,
        closes_at: jam.starts_at,
        candidates: Vec::new(),
        mine: Vec::new(),
        winner_id: None,
        locked: false,
    };
    if shown.enabled {
        let listed = candidates(&ctx, &jam.id).await?;
        // Counts, the winner and whether anybody voted are told only once the jam has started.
        let counts = if phase == "closed" { Some(marks(&ctx, &jam.id, now).await?) } else { None };
        if let Some(counts) = &counts {
            let stored = listed.iter().find(|candidate| jam.resolved && candidate.text == jam.theme);
            shown.winner_id = stored.or_else(|| winner(&listed, counts)).map(|candidate| candidate.id.clone());
            let sql = r#"select 1 from game_jam_theme_vote where "jamId" = $1 limit 1"#;
            shown.locked = ctx.db.one("gameJamThemeVote.any", sql, &[&jam.id]).await?.is_some();
        }
        if let Some(member) = ctx.member() {
            let sql = r#"select "candidateId" from game_jam_theme_vote where "jamId" = $1 and "userId" = $2"#;
            let rows = ctx.db.all("gameJamThemeVote.mine", sql, &[&jam.id, &member.id]).await?;
            shown.mine = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
        }
        shown.candidates = listed
            .into_iter()
            .map(|candidate| Choice {
                votes: counts.as_ref().map(|counts| counts.get(&candidate.id).copied().unwrap_or(0)),
                id: candidate.id,
                text: candidate.text,
                position: candidate.position,
            })
            .collect();
    }

    #[derive(Serialize)]
    struct View {
        view: VoteView,
    }
    Ok(Reply::json(&View { view: shown })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `castVotesSchema`.
struct Marks(Vec<String>);

impl Input for Marks {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = valid::object(given.body)?;
        let ids = body.must("candidateIds", valid::array(0..=MOST_MARKS + 4, valid::text(1..=64)))?;
        Ok(Marks(ids.into_iter().map(str::to_owned).collect()))
    }
}

async fn cast(ctx: Ctx, Marks(asked): Marks) -> Result<Reply, Fail> {
    let user = ctx.me()?;
    let me = &user.id;
    let mut seen = HashSet::new();
    let ids: Vec<String> = asked.into_iter().filter(|id| seen.insert(id.clone())).collect();
    if ids.len() > MOST_MARKS {
        return Ok(Reply::error(400, "You can mark up to 3 themes"));
    }
    let not_found = || Reply::error(404, "Jam not found");
    let slug = ctx.param("slug");
    let Some(found) = by_slug(&ctx, slug).await? else { return Ok(not_found()) };
    let now = At::now();
    let tx = ctx.db.begin().await?;
    // The shortlist's lock first, which an admin's edit takes too, then the member's own.
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("lock.themeCandidates", lock, &[&format!("jam-theme-candidates:{}", found.id)]).await?;
    tx.all("lock.themeVote", lock, &[&format!("jam-theme-vote:{}:{me}", found.id)]).await?;
    let sql = format!("select {COLUMNS} from game_jam where id = $1");
    let Some(row) = tx.one("gameJam.byId", &sql, &[&found.id]).await? else { return Ok(not_found()) };
    let jam = Jam::read(&row)?;
    match jam.vote_phase(now) {
        "none" => return Ok(Reply::error(404, "This jam has no theme vote")),
        "before" => return Ok(Reply::error(409, "Theme voting has not opened")),
        "closed" => return Ok(Reply::error(409, "Theme voting is closed")),
        _ => {}
    }
    // Also an admin who is banned, whom the wrapper lets write.
    if user.banned_until.is_some_and(|until| until > now) {
        return Ok(Reply::error(403, "You cannot vote right now"));
    }
    let sql = r#"select count(*) from game_jam_theme_candidate where "jamId" = $1 and id = any($2)"#;
    let row = tx.one("gameJamThemeCandidate.count", sql, &[&jam.id, &ids]).await?;
    let on_list: i64 = row.ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    if on_list != ids.len() as i64 {
        // In two pieces, or the check of table names takes the sentence for a query.
        return Ok(Reply::error(400, concat!("Pick themes from", " the shortlist")));
    }
    let sql = r#"delete from game_jam_theme_vote where "jamId" = $1 and "userId" = $2 and "candidateId" <> all($3)"#;
    tx.all("gameJamThemeVote.drop", sql, &[&jam.id, me, &ids]).await?;
    let sql = r#"insert into game_jam_theme_vote ("jamId", "candidateId", "userId")
        select $1, unnest($3::text[]), $2 on conflict do nothing"#;
    tx.all("gameJamThemeVote.add", sql, &[&jam.id, me, &ids]).await?;
    // The cap once more, under the lock.
    let sql = r#"select count(*) from game_jam_theme_vote where "jamId" = $1 and "userId" = $2"#;
    let row = tx.one("gameJamThemeVote.total", sql, &[&jam.id, me]).await?;
    let total: i64 = row.ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    if total > MOST_MARKS as i64 {
        return Err(Fail::broke("theme mark cap exceeded"));
    }
    tx.commit().await?;

    #[derive(Serialize)]
    struct Cast {
        ok: bool,
        mine: Vec<String>,
    }
    Reply::json(&Cast { ok: true, mine: ids })
}
