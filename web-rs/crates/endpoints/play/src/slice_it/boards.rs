//! Boards and what is counted: leaderboards, the daily, shelves, a player's showcase, an uploader's numbers, replays
//! and the moderators' reads (`slice-it.leaderboard|daily|shelves|showcase|uploader-stats|replay*|admin*.server.ts`).

use std::collections::HashMap;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::{DIFFICULTIES, Song, or, songs_where, whole};
use crate::cache::Keep;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LEADERBOARD, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/slice-it/leaderboard", leaderboard).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/daily", daily).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/shelves", shelves).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/showcase", showcase)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LEADERBOARD)
            .not_micro(),
        endpoint(Method::GET, "/api/slice-it/uploader-stats", uploader_stats).limit(READ),
        endpoint(Method::GET, "/api/slice-it/replay", replays).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/slice-it/replay/$id", replay).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/slice-it/admin/review", review_queue).for_whom(Who::Admin).limit(READ),
        endpoint(Method::GET, "/api/slice-it/admin/takedown", archive).for_whom(Who::Admin).limit(READ),
    ]
}

/// `SLICE_IT_VERSION` (`lib/game/replay-meta.ts`).
const VERSION: &str = "si-1";

/* ─── Leaderboards ──────────────────────────────────────────────────────── */

struct Board {
    song: Option<String>,
    difficulty: Option<&'static str>,
    pool: Option<&'static str>,
    scope: &'static str,
    days: Option<i64>,
    cursor: i64,
    limit: i64,
}

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        // `.catch(…)`: a value that is none of these counts as not said.
        let known = |name, names: &'static [&'static str]| {
            query.last(name).and_then(|value| names.iter().find(|known| **known == value).copied())
        };
        Ok(Board {
            song: query.text("songId", 0..=64)?.map(str::to_owned),
            difficulty: known("difficulty", DIFFICULTIES),
            pool: known("modPool", &["none", "standard", "challenge"]),
            scope: known("scope", &["global", "friends", "country"]).unwrap_or("global"),
            days: match known("window", &["all", "month", "week"]) {
                Some("week") => Some(7),
                Some("month") => Some(30),
                _ => None,
            },
            cursor: whole(query, "cursor", 0, 10_000)?.unwrap_or(0),
            limit: whole(query, "limit", 1, 100)?.unwrap_or(25),
        })
    }
}

/// `LeaderboardEntry`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Standing {
    rank: i64,
    user_id: String,
    username: String,
    handle: Option<String>,
    image: Option<String>,
    score: i32,
    max_combo: i32,
    accuracy: Option<f64>,
    speed_mod: f64,
    modifiers: Json,
    difficulty: String,
    mod_pool: &'static str,
    is_full_combo: bool,
    is_perfect: bool,
    achieved_at: At,
    is_self: bool,
}

const BOARD: &str = r#"l."userId", l.score, l."maxCombo", l.accuracy, l."speedMod", l.modifiers, l.difficulty,
    l."modPool", l."isFullCombo", l."isPerfect", l."createdAt""#;

fn standing(ctx: &Ctx, row: &Row, rank: i64, viewer: Option<&str>) -> Result<Standing, Fail> {
    let person = Person::read(ctx, row, 11)?;
    let user_id: String = row.try_get(0)?;
    let pool: String = row.try_get(7)?;
    Ok(Standing {
        rank,
        username: or(person.name.as_deref(), person.username.as_deref()).unwrap_or("Unknown").to_owned(),
        handle: person.handle,
        image: person.image,
        score: row.try_get(1)?,
        max_combo: row.try_get(2)?,
        accuracy: row.try_get(3)?,
        speed_mod: row.try_get(4)?,
        modifiers: row.try_get::<_, Option<Json>>(5)?.unwrap_or_default(),
        difficulty: row.try_get(6)?,
        mod_pool: ["standard", "challenge"].into_iter().find(|known| *known == pool).unwrap_or("none"),
        is_full_combo: row.try_get(8)?,
        is_perfect: row.try_get(9)?,
        achieved_at: row.try_get(10)?,
        is_self: viewer == Some(user_id.as_str()),
        user_id,
    })
}

/// Who a board is of.
enum Audience {
    All,
    Members(Vec<String>),
    Place(String),
    Unavailable(&'static str),
}

async fn audience(ctx: &Ctx, scope: &str, viewer: Option<&str>) -> Result<Audience, Fail> {
    if scope == "global" {
        return Ok(Audience::All);
    }
    let Some(viewer) = viewer else { return Ok(Audience::Unavailable("signed-out")) };
    if scope == "friends" {
        let sql = r#"select "followingId" from follow where "followerId" = $1 order by id limit 5000"#;
        let mut ids = visible::ids(ctx, "follow.forBoard", sql, viewer).await?;
        ids.push(viewer.to_owned());
        return Ok(Audience::Members(ids));
    }
    let sql = r#"select location from user_profile where "userId" = $1"#;
    let row = ctx.db.one("userProfile.location", sql, &[&viewer]).await?;
    let location: Option<String> = match &row {
        Some(row) => row.try_get(0)?,
        None => None,
    };
    let location = location.map(|location| js::trim(&location).to_owned()).filter(|location| !location.is_empty());
    Ok(location.map_or(Audience::Unavailable("no-location"), Audience::Place))
}

/// The `where` of a song's board, of `"SongLeaderboard" l`.
fn board_of(sql: &mut Sql, board: &Board, song: &str, audience: &Audience) {
    let song = sql.arg(song.to_owned());
    sql.push(&format!(r#" where l."songId" = {song}"#));
    for (column, value) in [("l.difficulty", board.difficulty), (r#"l."modPool""#, board.pool)] {
        if let Some(value) = value {
            let value = sql.arg(value);
            sql.push(&format!(" and {column} = {value}"));
        }
    }
    if let Some(days) = board.days {
        let since = sql.arg(At::now().plus(-days * DAY));
        sql.push(&format!(r#" and l."createdAt" >= {since}"#));
    }
    match audience {
        Audience::Members(ids) => {
            let ids = sql.arg(ids.clone());
            sql.push(&format!(r#" and l."userId" = any({ids})"#));
        }
        Audience::Place(place) => {
            let place = sql.arg(place.clone());
            sql.push(&format!(
                r#" and exists (select 1 from user_profile ap where ap."userId" = l."userId" and ap.location ilike {place})"#
            ));
        }
        Audience::All | Audience::Unavailable(_) => {}
    }
}

/// `userNotHiddenWhere`.
fn listed(sql: &mut Sql, column: &str, hidden: &[String]) {
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(" and not {column} = any({hidden})"));
    }
}

fn first_count(row: Option<Row>) -> Result<i64, Fail> {
    Ok(row.ok_or_else(|| Fail::broke("a count of nothing"))?.try_get(0)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Table<T> {
    entries: Vec<T>,
    total: i64,
    next_cursor: Option<i64>,
    #[serde(rename = "self")]
    own: Option<T>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NoBoard {
    entries: [u8; 0],
    total: i64,
    next_cursor: Option<i64>,
    #[serde(rename = "self")]
    own: Option<u8>,
    scope_unavailable: &'static str,
}

async fn leaderboard(ctx: Ctx, board: Board) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let Some(song) = board.song.clone().filter(|song| !song.is_empty()) else {
        return career(&ctx, &board, viewer).await;
    };
    let audience = audience(&ctx, board.scope, viewer).await?;
    if let Audience::Unavailable(why) = audience {
        let empty = NoBoard { entries: [], total: 0, next_cursor: None, own: None, scope_unavailable: why };
        return Reply::json(&empty);
    }
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let merged = board.difficulty.is_none() || board.pool.is_none();
    let person = format!(
        r#"{BOARD}, {} from "SongLeaderboard" l join "user" u on u.id = l."userId"
        left join user_profile up on up."userId" = u.id"#,
        people::COLUMNS
    );
    let page = async {
        let mut sql = Sql::new(&format!("select {person}"));
        board_of(&mut sql, &board, &song, &audience);
        listed(&mut sql, r#"l."userId""#, &hidden);
        if merged {
            // Each player's best row stands for them.
            sql.push(
                r#" and l.id in (select k.id from (select l.id, row_number() over (partition by l."userId"
                order by l.score desc, l."createdAt", l.id) as n from "SongLeaderboard" l"#,
            );
            board_of(&mut sql, &board, &song, &audience);
            listed(&mut sql, r#"l."userId""#, &hidden);
            sql.push(") k where k.n = 1)");
        }
        let (most, at) = (sql.arg(board.limit), sql.arg(board.cursor));
        sql.push(&format!(r#" order by l.score desc, l."createdAt", l.id limit {most} offset {at}"#));
        sql.all(&ctx.db, "songLeaderboard.page").await
    };
    let total = async {
        let what = if merged { r#"count(distinct l."userId")"# } else { "count(*)" };
        let mut sql = Sql::new(&format!(r#"select {what} from "SongLeaderboard" l"#));
        board_of(&mut sql, &board, &song, &audience);
        listed(&mut sql, r#"l."userId""#, &hidden);
        first_count(sql.one(&ctx.db, "songLeaderboard.total").await?)
    };
    let (rows, total) = tokio::try_join!(page, total)?;
    let entries = rows.iter().zip(1..).map(|(row, place)| standing(&ctx, row, board.cursor + place, viewer));
    let entries = entries.collect::<Result<Vec<_>, _>>()?;
    let next_cursor = Some(board.cursor + rows.len() as i64).filter(|next| *next < total);

    // Their own best on the board as it is viewed, whether or not they are listed.
    let mut own = None;
    if let Some(viewer) = viewer {
        let mut sql = Sql::new(&format!("select {person}"));
        board_of(&mut sql, &board, &song, &audience);
        let me = sql.arg(viewer.to_owned());
        sql.push(&format!(r#" and l."userId" = {me} order by l.score desc, l."createdAt" limit 1"#));
        if let Some(row) = sql.one(&ctx.db, "songLeaderboard.own").await? {
            let score: i32 = row.try_get(1)?;
            let mut sql = Sql::new(r#"select count(*) from "SongLeaderboard" l"#);
            board_of(&mut sql, &board, &song, &audience);
            let score = sql.arg(score);
            sql.push(&format!(" and l.score > {score}"));
            listed(&mut sql, r#"l."userId""#, &hidden);
            let better = first_count(sql.one(&ctx.db, "songLeaderboard.better").await?)?;
            own = Some(standing(&ctx, &row, better + 1, Some(viewer))?);
        }
    }
    Reply::json(&Table { entries, total, next_cursor, own })
}

/// A row of the board over all songs.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Career {
    rank: i64,
    user_id: String,
    username: String,
    handle: Option<String>,
    image: Option<String>,
    score: f64,
    skill_rating: f64,
    total_score: i32,
    ranked_plays: i32,
    games_played: i32,
    max_combo: i32,
    accuracy: Option<f64>,
    speed_mod: i32,
    modifiers: Option<u8>,
    achieved_at: Option<At>,
    is_self: bool,
}

/// `Player` with its member. A player may belong to nobody.
fn career_query(tail: &str) -> String {
    format!(
        r#"select p."userId", p.username, p."skillRating", p."totalScore", p."rankedPlays", p."gamesPlayed", {}
        from "Player" p left join "user" u on u.id = p."userId" left join user_profile up on up."userId" = u.id{tail}"#,
        people::COLUMNS
    )
}

fn career_row(ctx: &Ctx, row: &Row, rank: i64, viewer: Option<&str>) -> Result<Career, Fail> {
    let user_id: Option<String> = row.try_get(0)?;
    // The columns of a member that is not there are null.
    let person = match row.try_get::<_, Option<String>>(6)? {
        Some(_) => Some(Person::read(ctx, row, 6)?),
        None => None,
    };
    let own: String = row.try_get(1)?;
    let skill: f64 = row.try_get(2)?;
    let person = person.as_ref();
    Ok(Career {
        rank,
        is_self: viewer.is_some() && user_id.as_deref() == viewer,
        user_id: user_id.unwrap_or_default(),
        username: or(person.and_then(|p| p.name.as_deref()), None).map_or(own, str::to_owned),
        handle: person.and_then(|p| p.handle.clone()),
        image: person.and_then(|p| p.image.clone()),
        score: (skill + 0.5).floor(),
        skill_rating: skill,
        total_score: row.try_get(3)?,
        ranked_plays: row.try_get(4)?,
        games_played: row.try_get(5)?,
        max_combo: 0,
        accuracy: None,
        speed_mod: 1,
        modifiers: None,
        achieved_at: None,
    })
}

/// `notHiddenWhere`, after `"totalScore" > 0`.
fn ranked_players(sql: &mut Sql, hidden: &[String]) {
    sql.push(r#" where p."totalScore" > 0"#);
    if !hidden.is_empty() {
        let hidden = sql.arg(hidden.to_vec());
        sql.push(&format!(r#" and (p."userId" is null or not p."userId" = any({hidden}))"#));
    }
}

async fn career(ctx: &Ctx, board: &Board, viewer: Option<&str>) -> Result<Reply, Fail> {
    let hidden = visible::hidden_from_boards(ctx).await?;
    let page = async {
        let mut sql = Sql::new(&career_query(""));
        ranked_players(&mut sql, &hidden);
        let (most, at) = (sql.arg(board.limit), sql.arg(board.cursor));
        sql.push(&format!(r#" order by p."skillRating" desc, p."totalScore" desc, p.id limit {most} offset {at}"#));
        sql.all(&ctx.db, "player.board").await
    };
    let total = async {
        let mut sql = Sql::new(r#"select count(*) from "Player" p"#);
        ranked_players(&mut sql, &hidden);
        first_count(sql.one(&ctx.db, "player.boardTotal").await?)
    };
    let (rows, total) = tokio::try_join!(page, total)?;
    let entries = rows.iter().zip(1..).map(|(row, place)| career_row(ctx, row, board.cursor + place, viewer));
    let entries = entries.collect::<Result<Vec<_>, _>>()?;
    let next_cursor = Some(board.cursor + rows.len() as i64).filter(|next| *next < total);
    let mut own = None;
    if let Some(viewer) = viewer {
        let sql = career_query(r#" where p."userId" = $1"#);
        if let Some(row) = ctx.db.one("player.own", &sql, &[&viewer]).await? {
            let (skill, score): (f64, i32) = (row.try_get(2)?, row.try_get(3)?);
            let mut sql = Sql::new(r#"select count(*) from "Player" p"#);
            ranked_players(&mut sql, &hidden);
            let (skill, score) = (sql.arg(skill), sql.arg(score));
            sql.push(&format!(
                r#" and (p."skillRating" > {skill} or (p."skillRating" = {skill} and p."totalScore" > {score}))"#
            ));
            let better = first_count(sql.one(&ctx.db, "player.better").await?)?;
            own = Some(Career { is_self: true, ..career_row(ctx, &row, better + 1, Some(viewer))? });
        }
    }
    Reply::json(&Table { entries, total, next_cursor, own })
}

/* ─── The daily ─────────────────────────────────────────────────────────── */

/// `DAILY_MODIFIERS` with the day's difficulty, in the order of `DEFAULT_MODIFIERS`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Modifiers {
    invisible: bool,
    speed: i32,
    sudden_death: bool,
    bombs: bool,
    switching: bool,
    spin: bool,
    strict_timing: bool,
    one_track: bool,
    health_gauge: bool,
    difficulty: String,
    lenient_timing: bool,
    perfectionist: bool,
    no_fail: bool,
    assist: bool,
    s_random: bool,
    tap_holds: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Selection {
    day_key: String,
    song_id: String,
    chart_id: String,
    title: String,
    artist: String,
    cover_url: Option<String>,
    duration: f64,
    difficulty: String,
    modifiers: Modifiers,
    mod_pool: &'static str,
}

/// `dailyHash`: FNV-1a over the UTF-16 units.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

/// `dailySelection`: a pure function of the day over the charts that may be picked.
async fn selection(ctx: &Ctx, day: &str) -> Result<Option<Selection>, Fail> {
    let sql = r#"select c.id::text, c."songId", c.difficulty, s.title, s.artist, s."coverUrl", s.duration
        from "Chart" c join "Song" s on s.id = c."songId"
        where c.status in ('public', 'ranked') and c.difficulty in ('normal', 'hard', 'expert')
            and s."isPublic" = true and s.plays >= 25
        order by c.id"#;
    let pool = ctx.db.all("chart.dailyPool", sql, &[]).await?;
    if pool.is_empty() {
        return Ok(None);
    }
    let pick = &pool[hash(&format!("slice-daily:{day}")) as usize % pool.len()];
    let difficulty: String = pick.try_get(2)?;
    Ok(Some(Selection {
        day_key: day.to_owned(),
        chart_id: pick.try_get(0)?,
        song_id: pick.try_get(1)?,
        title: pick.try_get(3)?,
        artist: pick.try_get(4)?,
        cover_url: pick.try_get(5)?,
        duration: pick.try_get(6)?,
        modifiers: Modifiers {
            invisible: false,
            speed: 1,
            sudden_death: false,
            bombs: false,
            switching: false,
            spin: false,
            strict_timing: false,
            one_track: false,
            health_gauge: true,
            difficulty: difficulty.clone(),
            lenient_timing: false,
            perfectionist: false,
            no_fail: false,
            assist: false,
            s_random: false,
            tap_holds: false,
        },
        difficulty,
        mod_pool: "standard",
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyRow {
    rank: i64,
    user_id: String,
    name: String,
    image: Option<String>,
    score: i32,
    accuracy: f64,
    max_combo: i32,
    cleared: bool,
    created_at: At,
}

fn daily_query() -> String {
    format!(
        r#"select e."userId", e.score, e.accuracy, e."maxCombo", e.cleared, e."createdAt", {}
        from slice_daily_entry e join "user" u on u.id = e."userId" left join user_profile up on up."userId" = u.id"#,
        people::COLUMNS
    )
}

fn daily_row(ctx: &Ctx, row: &Row, rank: i64, nameless: &str) -> Result<DailyRow, Fail> {
    let person = Person::read(ctx, row, 6)?;
    Ok(DailyRow {
        rank,
        user_id: row.try_get(0)?,
        name: or(person.username.as_deref(), person.name.as_deref()).unwrap_or(nameless).to_owned(),
        image: person.image,
        score: row.try_get(1)?,
        accuracy: row.try_get(2)?,
        max_combo: row.try_get(3)?,
        cleared: row.try_get(4)?,
        created_at: row.try_get(5)?,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Daily {
    selection: Option<Selection>,
    board: Vec<DailyRow>,
    entry: Option<DailyRow>,
    my_rank: Option<i64>,
    resets_in_ms: i64,
}

async fn daily(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let now = At::now();
    let day: String = now.to_string().chars().take(10).collect();
    let board = async {
        let hidden = visible::hidden_from_boards(&ctx).await?;
        let mut sql = Sql::new(&daily_query());
        let key = sql.arg(day.clone());
        sql.push(&format!(r#" where e."dayKey" = {key}"#));
        listed(&mut sql, r#"e."userId""#, &hidden);
        sql.push(" order by e.score desc, e.id limit 50");
        let rows = sql.all(&ctx.db, "sliceDailyEntry.board").await?;
        rows.iter().zip(1..).map(|(row, rank)| daily_row(&ctx, row, rank, "Player")).collect::<Result<Vec<_>, _>>()
    };
    let (selection, board) = tokio::try_join!(selection(&ctx, &day), board)?;
    let mut entry = None;
    if let Some(viewer) = ctx.member() {
        let sql = format!(r#"{} where e."dayKey" = $1 and e."userId" = $2"#, daily_query());
        if let Some(row) = ctx.db.one("sliceDailyEntry.own", &sql, &[&day, &viewer.id]).await? {
            let score: i32 = row.try_get(1)?;
            let hidden = visible::hidden_from_boards(&ctx).await?;
            let mut sql = Sql::new(r#"select count(*) from slice_daily_entry e"#);
            let (key, score) = (sql.arg(day.clone()), sql.arg(score));
            sql.push(&format!(r#" where e."dayKey" = {key} and e.score > {score}"#));
            listed(&mut sql, r#"e."userId""#, &hidden);
            let ahead = first_count(sql.one(&ctx.db, "sliceDailyEntry.ahead").await?)?;
            entry = Some(DailyRow { user_id: viewer.id.clone(), ..daily_row(&ctx, &row, ahead + 1, "You")? });
        }
    }
    let resets_in_ms = (now.0.div_euclid(DAY) + 1) * DAY - At::now().0;
    let my_rank = entry.as_ref().map(|entry| entry.rank);
    Reply::json(&Daily { selection, board, entry, my_rank, resets_in_ms })
}

/* ─── Shelves ───────────────────────────────────────────────────────────── */

struct Which(&'static str);

impl Input for Which {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let shelves = &["featured", "hidden-gems", "recently-ranked", "fresh"];
        Ok(Which(given.query.one_of("shelf", shelves)?.unwrap_or("featured")))
    }
}

#[derive(Serialize)]
struct Shelf {
    id: &'static str,
    songs: Vec<Song>,
}

/// `shelfRows`. No shelf says what the viewer did, only which songs are theirs.
async fn shelf(ctx: &Ctx, id: &'static str, viewer: Option<&str>) -> Result<Shelf, Fail> {
    let ranked = if id == "recently-ranked" {
        let sql = r#"select "songId" from "Chart" where "rankStatus" = 'ranked'
            order by "rankStatusAt" desc, id limit 24"#;
        let rows = ctx.db.all("chart.recentlyRanked", sql, &[]).await?;
        let mut ids: Vec<String> = Vec::new();
        for row in &rows {
            let song: String = row.try_get(0)?;
            if ids.len() < 12 && !ids.contains(&song) {
                ids.push(song);
            }
        }
        if ids.is_empty() {
            return Ok(Shelf { id, songs: Vec::new() });
        }
        Some(ids)
    } else {
        None
    };
    // Without the viewer's joins, which leaves likes, plays and lamps empty.
    let rows = songs_where(ctx, "song.shelf", Sql::new("select "), None, |sql| {
        sql.push(r#" where s."isPublic" = true and s."takenDownAt" is null"#);
        match id {
            "fresh" => {
                sql.push(r#" order by s."createdAt" desc, s.id limit 12"#);
            }
            "hidden-gems" => {
                sql.push(
                    r#" and s.plays >= 10 and s.plays <= 300
                    order by (select count(*) from "SongLike" o where o."songId" = s.id) desc, s.plays, s.id limit 12"#,
                );
            }
            "recently-ranked" => {
                let ids = sql.arg(ranked.unwrap_or_default());
                sql.push(&format!(" and s.id = any({ids})"));
            }
            _ => {
                let since = sql.arg(At::now().plus(-30 * DAY));
                sql.push(&format!(r#" and s."createdAt" >= {since} order by s.plays desc, s.id limit 12"#));
            }
        }
    })
    .await?;
    let mut songs = Vec::new();
    for (mut song, _) in rows {
        song.is_owner = viewer.is_some_and(|viewer| song.uploader.id == viewer);
        songs.push(song);
    }
    Ok(Shelf { id, songs })
}

async fn shelves(ctx: Ctx, Which(id): Which) -> Result<Reply, Fail> {
    if let Some(viewer) = ctx.member() {
        return Reply::json(&shelf(&ctx, id, Some(&viewer.id)).await?);
    }
    let load = async || {
        let bytes = js::stringify(&shelf(&ctx, id, None).await?)?;
        Json::parse(&bytes).ok_or_else(|| Fail::broke("a shelf that does not read back"))
    };
    let key = format!("slice-it:shelf:{id}");
    let kept = ctx.cache.get(&key, Keep::ms(600_000).here(), load).await?;
    Reply::json(&*kept)
}

/* ─── A player's showcase ───────────────────────────────────────────────── */

struct Player(String);

impl Input for Player {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Player(given.query.text("userId", 1..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lamps {
    difficulty: &'static str,
    cleared: i64,
    full_combo: i64,
    perfect: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    skill_rating: f64,
    charts_cleared: i64,
    best_accuracy: Option<f64>,
    lamps_by_difficulty: Vec<Lamps>,
}

#[derive(Serialize)]
struct Showcase {
    stats: Option<Stats>,
}

async fn stats(ctx: &Ctx, user: &str) -> Result<Showcase, Fail> {
    let player = r#"select "skillRating" from "Player" where "userId" = $1"#;
    let groups = r#"select difficulty, cleared, "isFullCombo", "isPerfect", count(*), max(accuracy)
        from "SongLeaderboard" where "userId" = $1 group by difficulty, cleared, "isFullCombo", "isPerfect""#;
    let args: [&dyn crate::db::Arg; 1] = [&user];
    let (player, groups) = tokio::try_join!(
        ctx.db.one("player.skill", player, &args),
        ctx.db.all("songLeaderboard.lamps", groups, &args),
    )?;
    if player.is_none() && groups.is_empty() {
        return Ok(Showcase { stats: None });
    }
    let mut tiers: Vec<Lamps> =
        DIFFICULTIES.iter().map(|difficulty| Lamps { difficulty, cleared: 0, full_combo: 0, perfect: 0 }).collect();
    let (mut charts_cleared, mut best_accuracy) = (0, None::<f64>);
    for row in &groups {
        let difficulty: String = row.try_get(0)?;
        let [cleared, full, perfect]: [bool; 3] = [row.try_get(1)?, row.try_get(2)?, row.try_get(3)?];
        let count: i64 = row.try_get(4)?;
        if let Some(tier) = tiers.iter_mut().find(|tier| tier.difficulty == difficulty) {
            tier.cleared += if cleared { count } else { 0 };
            tier.full_combo += if full { count } else { 0 };
            tier.perfect += if perfect { count } else { 0 };
        }
        charts_cleared += if cleared { count } else { 0 };
        if let Some(accuracy) = row.try_get::<_, Option<f64>>(5)? {
            best_accuracy = Some(best_accuracy.unwrap_or(0.0).max(accuracy));
        }
    }
    let skill_rating = match &player {
        Some(row) => row.try_get(0)?,
        None => 0.0,
    };
    let stats = Stats { skill_rating, charts_cleared, best_accuracy, lamps_by_difficulty: tiers };
    Ok(Showcase { stats: Some(stats) })
}

async fn showcase(ctx: Ctx, Player(user): Player) -> Result<Reply, Fail> {
    // Kept in this process for five minutes. A new score drops it in both servers.
    let load = async || {
        let bytes = js::stringify(&stats(&ctx, &user).await?.stats)?;
        Json::parse(&bytes).ok_or_else(|| Fail::broke("stats that do not read back"))
    };
    let kept = ctx.cache.get(&format!("slice:showcase:{user}"), Keep::ms(300_000).here(), load).await?;
    Reply::json(&Json::Object(vec![("stats".to_owned(), (*kept).clone())]))
}

/* ─── An uploader's numbers ─────────────────────────────────────────────── */

struct Days(i64);

impl Input for Days {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Days(whole(given.query, "days", 7, 365)?.unwrap_or(90)))
    }
}

#[derive(Serialize)]
struct Totals {
    songs: usize,
    plays: i64,
    likes: i64,
    scores: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    day: String,
    plays: i64,
    avg_accuracy: f64,
    clear_rate: f64,
}

#[derive(Serialize)]
struct Mix {
    difficulty: String,
    runs: i64,
}

#[derive(Serialize)]
struct Top {
    id: String,
    title: String,
    plays: i32,
    likes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Uploads {
    totals: Totals,
    timeline: Vec<Day>,
    difficulty_mix: Vec<Mix>,
    top_songs: Vec<Top>,
}

/// Their own songs' alone.
async fn uploader_stats(ctx: Ctx, Days(days): Days) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let since = At::now().plus(-days * DAY);
    let sql = r#"select s.id, s.title, s.plays, (select count(*) from "SongLike" l where l."songId" = s.id),
        (select count(*) from "SongLeaderboard" b where b."songId" = s.id) from "Song" s where s."uploadedBy" = $1"#;
    let rows = ctx.db.all("song.uploaded", sql, &[me]).await?;
    let mut songs = Vec::new();
    let mut totals = Totals { songs: rows.len(), plays: 0, likes: 0, scores: 0 };
    for row in &rows {
        let song = Top { id: row.try_get(0)?, title: row.try_get(1)?, plays: row.try_get(2)?, likes: row.try_get(3)? };
        totals.plays += i64::from(song.plays);
        totals.likes += song.likes;
        totals.scores += row.try_get::<_, i64>(4)?;
        songs.push(song);
    }
    let mut timeline = Vec::new();
    let mut difficulty_mix = Vec::new();
    if !songs.is_empty() {
        let ids: Vec<String> = songs.iter().map(|song| song.id.clone()).collect();
        let runs = r#"select "createdAt", accuracy, cleared from slice_run
            where "songId" = any($1) and "createdAt" >= $2"#;
        let tiers = r#"select difficulty, count(*) from slice_run
            where "songId" = any($1) and "createdAt" >= $2 group by difficulty"#;
        let args: [&dyn crate::db::Arg; 2] = [&ids, &since];
        let (runs, tiers) =
            tokio::try_join!(ctx.db.all("sliceRun.ofSongs", runs, &args), ctx.db.all("sliceRun.tiers", tiers, &args),)?;
        let mut per_day: HashMap<String, (i64, f64, i64)> = HashMap::new();
        for row in &runs {
            let (at, accuracy, cleared): (At, f64, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let day = at.to_string().chars().take(10).collect();
            let entry = per_day.entry(day).or_insert((0, 0.0, 0));
            entry.0 += 1;
            entry.1 += accuracy;
            entry.2 += i64::from(cleared);
        }
        timeline = per_day
            .into_iter()
            .map(|(day, (plays, accuracy, cleared))| Day {
                day,
                plays,
                avg_accuracy: accuracy / plays as f64,
                clear_rate: cleared as f64 / plays as f64,
            })
            .collect();
        timeline.sort_by(|a, b| a.day.cmp(&b.day));
        for row in &tiers {
            difficulty_mix.push(Mix { difficulty: row.try_get(0)?, runs: row.try_get(1)? });
        }
        difficulty_mix.sort_by_key(|mix| std::cmp::Reverse(mix.runs));
    }
    songs.sort_by_key(|song| std::cmp::Reverse(song.plays));
    songs.truncate(10);
    Reply::json(&Uploads { totals, timeline, difficulty_mix, top_songs: songs })
}

/* ─── Replays ───────────────────────────────────────────────────────────── */

struct Lookup {
    song: String,
    users: Vec<String>,
}

impl Input for Lookup {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let song = given.query.text("songId", 1..=64)?.ok_or(Invalid::Query)?.to_owned();
        let users = given.query.text("userIds", 0..=2048)?.ok_or(Invalid::Query)?;
        let users = users.split(',').map(js::trim).filter(|id| !id.is_empty()).take(50);
        Ok(Lookup { song, users: users.map(str::to_owned).collect() })
    }
}

#[derive(Serialize)]
struct Found {
    replays: Json,
}

/// Which of these players have a public replay of the song: the newest of each.
async fn replays(ctx: Ctx, lookup: Lookup) -> Result<Reply, Fail> {
    let mut found: Vec<(String, Json)> = Vec::new();
    if !lookup.users.is_empty() {
        let sql = r#"select id, "userId" from game_replay where game = 'slice-it' and visibility = 'public'
            and "userId" = any($1) and data -> 'track' = to_jsonb($2::text)
            order by "createdAt" desc, id limit 100"#;
        for row in ctx.db.all("gameReplay.lookup", sql, &[&lookup.users, &lookup.song]).await? {
            let user: String = row.try_get(1)?;
            if !found.iter().any(|(known, _)| *known == user) {
                found.push((user, Json::String(row.try_get(0)?)));
            }
        }
    }
    Reply::json(&Found { replays: Json::Object(found) })
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Replay {
    id: String,
    version: String,
    version_match: bool,
    duration_ms: i32,
    created_at: At,
    author: Author,
    data: Json,
}

/// One replay, as `canViewReplay` allows: unlisted ones are the owner's, and a block hides the rest.
async fn replay(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let missing = || Reply::error(404, "Not found");
    let sql = r#"select r.id, r.game, r.version, r."durationMs", r.data, r.visibility, r."createdAt", u.id,
        coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.handle
        from game_replay r join "user" u on u.id = r."userId" left join user_profile up on up."userId" = u.id
        where r.id = $1"#;
    let Some(row) = ctx.db.one("gameReplay.byId", sql, &[&ctx.param("id")]).await? else { return Ok(missing()) };
    let game: String = row.try_get(1)?;
    if game != "slice-it" {
        return Ok(missing());
    }
    let author =
        Author { id: row.try_get(7)?, name: row.try_get(8)?, image: row.try_get(9)?, handle: row.try_get(10)? };
    let visibility: String = row.try_get(5)?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let seen = viewer == Some(author.id.as_str())
        || (visibility == "public" && !visible::blocked(&ctx, viewer).await?.contains(&author.id));
    if !seen {
        return Ok(missing());
    }
    let version: String = row.try_get(2)?;
    let data: Json = row.try_get::<_, Option<Json>>(4)?.unwrap_or_default();
    Reply::json(&Replay {
        id: row.try_get(0)?,
        version_match: version == VERSION,
        version,
        duration_ms: row.try_get(3)?,
        created_at: row.try_get(6)?,
        author,
        data: if data.is_null() { Json::Object(Vec::new()) } else { data },
    })
}

/* ─── The moderators' reads ─────────────────────────────────────────────── */

struct Queue {
    limit: i64,
    song: Option<String>,
    difficulty: Option<String>,
}

impl Input for Queue {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Queue {
            limit: whole(query, "limit", 1, 100)?.unwrap_or(50),
            song: query.text("songId", 0..=64)?.map(str::to_owned),
            difficulty: query.text("difficulty", 0..=16)?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Population {
    runs: i64,
    mean_sd_ms: Option<f64>,
    mean_offset_ms: Option<f64>,
    tightest_sd_ms: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    count: Option<i32>,
    mean_ms: Option<f64>,
    sd_ms: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    run_id: String,
    song_id: String,
    title: String,
    artist: String,
    difficulty: String,
    score: i32,
    accuracy: f64,
    max_combo: i32,
    suspicion: f64,
    suspicions: Vec<String>,
    timing: Timing,
    at: At,
    user: Person,
    recent_flags: i64,
    escalated: bool,
}

#[derive(Serialize)]
struct Runs {
    runs: Vec<Run>,
}

/// `reviewQueue` and `chartTimingPopulation`: what was flagged, to be looked at and no more.
async fn review_queue(ctx: Ctx, queue: Queue) -> Result<Reply, Fail> {
    if let Some(song) = queue.song.filter(|song| !song.is_empty()) {
        let sql = r#"select count(*), avg("timingSdMs"), avg("timingMeanMs"), min("timingSdMs") from slice_run
            where "songId" = $1 and difficulty = $2 and "timingSdMs" is not null"#;
        let difficulty = queue.difficulty.unwrap_or_else(|| "normal".to_owned());
        let row = ctx.db.one("sliceRun.population", sql, &[&song, &difficulty]).await?;
        let row = row.ok_or_else(|| Fail::broke("sums of nothing"))?;
        return Reply::json(&Population {
            runs: row.try_get(0)?,
            mean_sd_ms: row.try_get(1)?,
            mean_offset_ms: row.try_get(2)?,
            tightest_sd_ms: row.try_get(3)?,
        });
    }
    let since = At::now().plus(-7 * DAY);
    let sql = format!(
        r#"select r.id::text, r."songId", s.title, s.artist, r.difficulty, r.score, r.accuracy, r."maxCombo",
        r.suspicion, coalesce(r.suspicions, '{{}}'), r."timingCount", r."timingMeanMs", r."timingSdMs", r."createdAt",
        (select count(*) from slice_run f where f."userId" = r."userId" and f.suspicion > 0.8 and f."createdAt" >= $1),
        {} from slice_run r join "Song" s on s.id = r."songId" join "user" u on u.id = r."userId"
        left join user_profile up on up."userId" = u.id
        where r.suspicion > 0.8 order by r.suspicion desc, r."createdAt" desc, r.id limit $2"#,
        people::COLUMNS
    );
    let rows = ctx.db.all("sliceRun.flagged", &sql, &[&since, &queue.limit]).await?;
    let mut runs = Vec::new();
    for row in &rows {
        let recent_flags: i64 = row.try_get(14)?;
        runs.push(Run {
            run_id: row.try_get(0)?,
            song_id: row.try_get(1)?,
            title: row.try_get(2)?,
            artist: row.try_get(3)?,
            difficulty: row.try_get(4)?,
            score: row.try_get(5)?,
            accuracy: row.try_get(6)?,
            max_combo: row.try_get(7)?,
            suspicion: row.try_get(8)?,
            suspicions: row.try_get(9)?,
            timing: Timing { count: row.try_get(10)?, mean_ms: row.try_get(11)?, sd_ms: row.try_get(12)? },
            at: row.try_get(13)?,
            user: Person::read(&ctx, row, 15)?,
            recent_flags,
            escalated: recent_flags >= 5,
        });
    }
    Reply::json(&Runs { runs })
}

struct Months(i64);

impl Input for Months {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Months(whole(given.query, "months", 1, 60)?.unwrap_or(6)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    id: String,
    title: String,
    audio_url: String,
    file_size_bytes: Option<i32>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Archive {
    candidates: Vec<Candidate>,
    reclaimable_bytes: i64,
}

/// `archiveCandidates` and `archivableBytes`: a list to read, never acted on.
async fn archive(ctx: Ctx, Months(months): Months) -> Result<Reply, Fail> {
    let cutoff = At::now().plus(-months * 30 * DAY);
    let sql = r#"select s.id, s.title, s."audioUrl", s."fileSizeBytes", s."createdAt" from "Song" s
        where s."archivedAt" is null and s."takenDownAt" is null and s."createdAt" < $1
            and not exists (select 1 from "SongPlay" p where p."songId" = s.id and p."lastPlayedAt" >= $1)
        order by s."createdAt", s.id limit 1000"#;
    let rows = ctx.db.all("song.archivable", sql, &[&cutoff]).await?;
    let mut candidates = Vec::new();
    let mut reclaimable_bytes = 0;
    for row in &rows {
        let size: Option<i32> = row.try_get(3)?;
        reclaimable_bytes += i64::from(size.unwrap_or(0));
        if candidates.len() < 100 {
            candidates.push(Candidate {
                id: row.try_get(0)?,
                title: row.try_get(1)?,
                audio_url: row.try_get(2)?,
                file_size_bytes: size,
                created_at: row.try_get(4)?,
            });
        }
    }
    Reply::json(&Archive { candidates, reclaimable_bytes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_day_is_hashed_as_node_hashes_it() {
        assert_eq!((hash(""), hash("a"), hash("foobar")), (0x811c_9dc5, 0xe40c_292c, 0xbf9c_f968));
    }
}
