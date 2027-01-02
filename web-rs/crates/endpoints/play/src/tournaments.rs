//! Tournaments as they are read, and what a host or an entrant changes without coins or a notice moving
//! (`lib/tournaments`, `lib/competitive`): check-in, seeding, the match deadline and pick'em. Entering, starting,
//! leaving, cancelling and every result stay Node's: they move coins, tell people, or both.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, boolean, object};
use crate::visible;

/// `WAGER_ELIGIBLE_GAMES` (`lib/wager/eligible-games.ts`): id, title, address.
const GAMES: [(&str, &str, &str); 6] = [
    ("rmhtype", "RMHType", "/rmhtype"),
    ("slice-it", "Slice It!", "/slice-it"),
    ("kowloon-knockout", "Kowloon Knockout", "/kowloon-knockout"),
    ("void-breaker", "Void Breaker", "/void-breaker"),
    ("synapse-storm", "Synapse Storm", "/synapse-storm"),
    ("neon-driftway", "Neon Driftway", "/neon-driftway"),
];
/// The games with a rating to seed by (`RANKED_GAMES`).
const RANKED: [&str; 9] = [
    "altair",
    "rmhbox",
    "signal-forge",
    "vega",
    "void-breaker",
    "neon-driftway",
    "dream-rift",
    "laundry-sort",
    "synapse-storm",
];
const DEFAULT_RATING: i32 = 1000;
const MOST_PLAYERS: usize = 64;
const MINE: usize = 20;
const STANDINGS: usize = 20;
const MOST_PICKS_READ: i64 = 8000;

pub fn endpoints() -> Vec<Endpoint> {
    let limit = |name, most| Limit::new(name, most, 60_000);
    vec![
        endpoint(Method::GET, "/api/tournaments", list).for_whom(Who::Unasked).cached(LIVE_LIST).not_micro(),
        endpoint(Method::GET, "/api/tournaments/mine", mine).limit(READ),
        endpoint(Method::GET, "/api/tournaments/$id", one).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/tournaments/$id/seeding", seeding).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/tournaments/$id/pickem", pickem).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::PUT, "/api/tournaments/$id/pickem", set_picks).limit(WRITE),
        endpoint(Method::PUT, "/api/tournaments/$id/seeding", set_seeding).limit(limit("tournament-seeding", 60.0)),
        endpoint(Method::POST, "/api/tournaments/$id/checkin", check_in).limit(limit("tournament-checkin", 30.0)),
        endpoint(Method::PUT, "/api/tournaments/$id/checkin", host_check_in)
            .limit(limit("tournament-checkin-host", 60.0)),
        endpoint(Method::PATCH, "/api/tournaments/$id/checkin", check_in_window)
            .limit(limit("tournament-checkin-settings", 20.0)),
        endpoint(Method::PUT, "/api/tournaments/$id/schedule-settings", deadline)
            .limit(limit("tournament-schedule-settings", 20.0)),
    ]
}

fn game(id: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    GAMES.iter().find(|game| game.0 == id)
}

// ─── The list and one ───────────────────────────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    name: String,
    game_id: String,
    game_title: Option<&'static str>,
    game_href: Option<&'static str>,
    format: String,
    status: String,
    entry_fee_coins: i32,
    prize_pool_coins: i32,
    seed_pool_coins: i32,
    max_players: i32,
    swiss_rounds: Option<i32>,
    player_count: i64,
    created_by_id: String,
    starts_at: Option<At>,
    check_in_minutes: Option<i32>,
    check_in_opens_at: Option<At>,
    seeding: String,
    match_deadline_hours: Option<i32>,
    created_at: At,
}

const SUMMARY: &str = r#"select t.id, t.name, t."gameId", t.format::text, t.status::text, t."entryFeeCoins",
        t."prizePoolCoins", t."seedPoolCoins", t."maxPlayers", t."swissRounds",
        (select count(*) from tournament_entrant e where e."tournamentId" = t.id), t."createdById", t."startsAt",
        t."checkInMinutes", t.seeding, t."matchDeadlineHours", t."createdAt", t."rakeBps", t.visibility
    from tournament t"#;

fn opens_at(starts_at: Option<At>, minutes: Option<i32>) -> Option<At> {
    Some(starts_at?.plus(-i64::from(minutes?) * 60_000))
}

fn summary(row: &Row) -> Result<Summary, Fail> {
    let game_id: String = row.try_get(2)?;
    let (starts_at, minutes): (Option<At>, Option<i32>) = (row.try_get(12)?, row.try_get(13)?);
    Ok(Summary {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        game_title: game(&game_id).map(|game| game.1),
        game_href: game(&game_id).map(|game| game.2),
        game_id,
        format: row.try_get(3)?,
        status: row.try_get(4)?,
        entry_fee_coins: row.try_get(5)?,
        prize_pool_coins: row.try_get(6)?,
        seed_pool_coins: row.try_get(7)?,
        max_players: row.try_get(8)?,
        swiss_rounds: row.try_get(9)?,
        player_count: row.try_get(10)?,
        created_by_id: row.try_get(11)?,
        starts_at,
        check_in_minutes: minutes,
        check_in_opens_at: opens_at(starts_at, minutes),
        seeding: row.try_get(14)?,
        match_deadline_hours: row.try_get(15)?,
        created_at: row.try_get(16)?,
    })
}

#[derive(Serialize)]
struct Listed {
    tournaments: Vec<Summary>,
}

async fn list(ctx: Ctx, query: Query) -> Result<Json<Listed>, Fail> {
    let mut sql = Sql::new(SUMMARY);
    match query.first("status").filter(|status| ["REGISTRATION", "LIVE", "COMPLETE"].contains(status)) {
        Some(status) => {
            let status = sql.arg(status.to_owned());
            sql.push(&format!(r#" where t.status = {status}::text::"TournamentStatus""#));
        }
        None => {
            sql.push(r#" where t.status <> 'CANCELLED'"#);
        }
    }
    sql.push(r#" order by t.status, t."createdAt" desc, t.id limit 30"#);
    let rows = sql.all(&ctx.db, "tournament.list").await?;
    Ok(Json(Listed { tournaments: rows.iter().map(summary).collect::<Result<_, _>>()? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entrant {
    id: String,
    checked_in: bool,
    seed: Option<i32>,
    placement: Option<i32>,
    wins: i32,
    losses: i32,
    user: Option<Arc<Person>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    round: i32,
    slot: i32,
    #[serde(rename = "entrantAId")]
    entrant_a: Option<String>,
    #[serde(rename = "entrantBId")]
    entrant_b: Option<String>,
    winner_entrant_id: Option<String>,
    state: String,
    bracket: String,
    loser_next_match_id: Option<String>,
    result_source: Option<String>,
    disputed: bool,
    claimed_winner_id: Option<String>,
    claimed_by_user_id: Option<String>,
    claimed_at: Option<At>,
    disputed_by_user_id: Option<String>,
    dispute_note: Option<String>,
    deadline_at: Option<At>,
    scheduled_at: Option<At>,
    proposed_at: Option<At>,
    proposed_by_user_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payout {
    user_id: String,
    placement: i32,
    amount_coins: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Full {
    #[serde(flatten)]
    base: Summary,
    entrants: Vec<Entrant>,
    matches: Vec<Match>,
    payouts: Vec<Payout>,
    rake_bps: i32,
    visibility: String,
    rating_seeding: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    swiss: Option<Vec<SwissLine>>,
    viewer_entered: bool,
    viewer_checked_in: bool,
}

/// A line of a Swiss tournament's table (`lib/tournaments/swiss.ts`).
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SwissLine {
    id: String,
    points: f64,
    buchholz: f64,
    opponents: Vec<String>,
    had_bye: bool,
}

/// `swissTable`. `seeded`: the entrants by their seeds, which settles a full tie. A finished match without an opponent
/// is a bye, and a win.
fn standings(seeded: &[String], matches: &[Match]) -> Vec<SwissLine> {
    let at: HashMap<&str, usize> = seeded.iter().enumerate().map(|(at, id)| (id.as_str(), at)).collect();
    let new =
        |id: &String| SwissLine { id: id.clone(), points: 0.0, buchholz: 0.0, opponents: Vec::new(), had_bye: false };
    let mut table: Vec<SwissLine> = seeded.iter().map(new).collect();
    for played in matches.iter().filter(|played| played.state == "COMPLETE") {
        let some = |id: &Option<String>| id.clone().filter(|id| !id.is_empty());
        let Some(winner) = some(&played.winner_entrant_id) else { continue };
        let (a, b) = (some(&played.entrant_a), some(&played.entrant_b));
        let Some(first) = a.clone().or(played.entrant_b.clone()).filter(|id| !id.is_empty()) else { continue };
        let Some(&one) = at.get(first.as_str()) else { continue };
        let Some(b) = b.filter(|_| a.is_some()) else {
            table[one].had_bye = true;
            table[one].points += 1.0;
            continue;
        };
        let Some(&other) = at.get(b.as_str()) else { continue };
        table[one].opponents.push(b);
        table[other].opponents.push(first);
        for of in [one, other] {
            if table[of].id == winner {
                table[of].points += 1.0;
                break;
            }
        }
    }
    let points: HashMap<String, f64> = table.iter().map(|line| (line.id.clone(), line.points)).collect();
    for line in &mut table {
        line.buchholz = line.opponents.iter().filter_map(|id| points.get(id)).sum();
    }
    // The sort is stable, so a full tie stays in the order of the seeds.
    table.sort_by(|x, y| y.points.total_cmp(&x.points).then(y.buchholz.total_cmp(&x.buchholz)));
    table
}

#[derive(Serialize)]
struct One {
    tournament: Full,
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = format!("{SUMMARY} where t.id = $1");
    let Some(row) = ctx.db.one("tournament.byId", &sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let base = summary(&row)?;
    let rake_bps = row.try_get(17)?;
    let entrants_sql = r#"select id, "checkedInAt" is not null, seed, placement, wins, losses, "userId"
        from tournament_entrant where "tournamentId" = $1 order by seed, "joinedAt""#;
    let matches_sql = r#"select id, round, slot, "entrantAId", "entrantBId", "winnerEntrantId", state::text, bracket,
            "loserNextMatchId", "resultSource", "disputedAt" is not null, "claimedWinnerId", "claimedById",
            "claimedAt", "disputedById", "disputeNote", "deadlineAt", "scheduledAt", "proposedAt", "proposedById"
        from tournament_match where "tournamentId" = $1 order by round, slot"#;
    let payouts_sql = r#"select "userId", placement, "amountCoins" from tournament_payout where "tournamentId" = $1"#;
    let args: [&dyn crate::db::Arg; 1] = [&id];
    let (entrant_rows, match_rows, payout_rows) = tokio::try_join!(
        ctx.db.all("tournamentEntrant.of", entrants_sql, &args),
        ctx.db.all("tournamentMatch.of", matches_sql, &args),
        ctx.db.all("tournamentPayout.of", payouts_sql, &args),
    )?;
    let members: Vec<String> = entrant_rows.iter().map(|row| row.try_get(6)).collect::<Result<_, _>>()?;
    let shown = people::fresh(&ctx, &members).await?;
    let viewer = ctx.member().map(|user| user.id.as_str());

    let mut entrants = Vec::with_capacity(entrant_rows.len());
    // Which member each entrant is, and whether they checked in.
    let mut whose: HashMap<String, (&str, bool)> = HashMap::new();
    for (row, member) in entrant_rows.iter().zip(&members) {
        let (entrant, checked_in): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
        whose.insert(entrant.clone(), (member.as_str(), checked_in));
        entrants.push(Entrant {
            id: entrant,
            checked_in,
            seed: row.try_get(2)?,
            placement: row.try_get(3)?,
            wins: row.try_get(4)?,
            losses: row.try_get(5)?,
            user: shown.get(member).cloned(),
        });
    }

    let mut matches = Vec::with_capacity(match_rows.len());
    for row in &match_rows {
        let (a, b): (Option<String>, Option<String>) = (row.try_get(3)?, row.try_get(4)?);
        let privileged = ctx.is_admin()
            || viewer.is_some_and(|viewer| {
                base.created_by_id == viewer
                    || [&a, &b].iter().any(|entrant| {
                        entrant.as_ref().and_then(|entrant| whose.get(entrant)).is_some_and(|(of, _)| *of == viewer)
                    })
            });
        let state: String = row.try_get(6)?;
        let told = privileged && state != "COMPLETE";
        let text = |column: usize| -> Result<Option<String>, Fail> {
            Ok(row.try_get::<_, Option<String>>(column)?.filter(|_| told))
        };
        let at =
            |column: usize| -> Result<Option<At>, Fail> { Ok(row.try_get::<_, Option<At>>(column)?.filter(|_| told)) };
        matches.push(Match {
            id: row.try_get(0)?,
            round: row.try_get(1)?,
            slot: row.try_get(2)?,
            entrant_a: a,
            entrant_b: b,
            winner_entrant_id: row.try_get(5)?,
            bracket: row.try_get(7)?,
            loser_next_match_id: row.try_get(8)?,
            result_source: row.try_get(9)?,
            disputed: row.try_get::<_, bool>(10)? && state != "COMPLETE",
            claimed_winner_id: text(11)?,
            claimed_by_user_id: text(12)?,
            claimed_at: at(13)?,
            disputed_by_user_id: text(14)?,
            dispute_note: text(15)?,
            deadline_at: row.try_get(16)?,
            scheduled_at: row.try_get(17)?,
            proposed_at: at(18)?,
            proposed_by_user_id: text(19)?,
            state,
        });
    }

    let payouts = payout_rows
        .iter()
        .map(|row| Ok(Payout { user_id: row.try_get(0)?, placement: row.try_get(1)?, amount_coins: row.try_get(2)? }));
    let entered = viewer.and_then(|viewer| whose.values().find(|(member, _)| *member == viewer));
    let swiss = (base.format == "SWISS").then(|| {
        let mut seeded: Vec<&Entrant> = entrants.iter().collect();
        seeded.sort_by_key(|entrant| entrant.seed.unwrap_or(0));
        standings(&seeded.into_iter().map(|entrant| entrant.id.clone()).collect::<Vec<_>>(), &matches)
    });
    let full = Full {
        visibility: row.try_get(18)?,
        rating_seeding: RANKED.contains(&base.game_id.as_str()),
        swiss,
        base,
        entrants,
        matches,
        payouts: payouts.collect::<Result<_, Fail>>()?,
        rake_bps,
        viewer_entered: entered.is_some(),
        viewer_checked_in: entered.is_some_and(|(_, checked_in)| *checked_in),
    };
    Reply::json(&One { tournament: full })
}

// ─── A member's own ─────────────────────────────────────────────────────────────────────────────────────────────

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 1..=300)?.map(str::to_owned)))
    }
}

/// `decodeTimeCursor`, `ms|id`. A token that neither server wrote is Node's to read.
fn older_than(token: &str) -> Result<(At, String), Fail> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(token).map_err(|_| Fail::Node)?;
    let text = String::from_utf8(bytes).ok().filter(|text| text.is_ascii()).ok_or(Fail::Node)?;
    let refused = || Fail::from(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    let (time, id) = text.split_once('|').ok_or_else(refused)?;
    let ms = js::number(time);
    if id.is_empty() || id.len() > 64 || !ms.is_finite() {
        return Err(refused());
    }
    if !(0.0..=250_000_000_000_000.0).contains(&ms) {
        return Err(Fail::Node);
    }
    Ok((At(ms as i64), id.to_owned()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MineRow {
    id: String,
    name: String,
    game_id: String,
    game_title: Option<&'static str>,
    format: String,
    status: String,
    player_count: i64,
    hosted: bool,
    entered: bool,
    placement: Option<i32>,
    prize_coins: Option<i32>,
    created_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MinePage {
    tournaments: Vec<MineRow>,
    next_cursor: Option<String>,
}

async fn mine(ctx: Ctx, Cursor(token): Cursor) -> Result<Reply, Fail> {
    use base64::Engine;
    let me = &ctx.me()?.id;
    let before = token.as_deref().map(older_than).transpose()?;
    let (at, id) = before.map_or((None, None), |(at, id)| (Some(at), Some(id)));
    const COLUMNS: &str = r#"t.id, t.name, t."gameId", t.format::text, t.status::text,
        (select count(*) from tournament_entrant c where c."tournamentId" = t.id), t."createdAt""#;
    const OLDER: &str = r#"($2::timestamp is null or t."createdAt" < $2 or (t."createdAt" = $2 and t.id < $3))"#;
    let entries_sql = format!(
        r#"select {COLUMNS}, e.placement from tournament_entrant e join tournament t on t.id = e."tournamentId"
        where e."userId" = $1 and t.status <> 'CANCELLED' and {OLDER}
        order by t."createdAt" desc, e."tournamentId" desc, e.id limit 21"#
    );
    let hosted_sql = format!(
        r#"select {COLUMNS} from tournament t where t."createdById" = $1 and {OLDER}
        order by t."createdAt" desc, t.id desc limit 21"#
    );
    let args: [&dyn crate::db::Arg; 3] = [me, &at, &id];
    let (entries, hosted) = tokio::try_join!(
        ctx.db.all("tournament.entered", &entries_sql, &args),
        ctx.db.all("tournament.hosted", &hosted_sql, &args),
    )?;
    let read = |row: &Row| -> Result<MineRow, Fail> {
        let game_id: String = row.try_get(2)?;
        Ok(MineRow {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            game_title: game(&game_id).map(|game| game.1),
            game_id,
            format: row.try_get(3)?,
            status: row.try_get(4)?,
            player_count: row.try_get(5)?,
            created_at: row.try_get(6)?,
            hosted: false,
            entered: false,
            placement: None,
            prize_coins: None,
        })
    };
    let mut all: Vec<MineRow> = Vec::new();
    for row in &entries {
        all.push(MineRow { entered: true, placement: row.try_get(7)?, ..read(row)? });
    }
    for row in &hosted {
        let found = read(row)?;
        match all.iter_mut().find(|known| known.id == found.id) {
            Some(known) => known.hosted = true,
            None => all.push(MineRow { hosted: true, ..found }),
        }
    }
    all.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| js::compare_ids(&b.id, &a.id)));
    let more = all.len() > MINE;
    all.truncate(MINE);
    if !all.is_empty() {
        let ids: Vec<&str> = all.iter().map(|row| row.id.as_str()).collect();
        let sql = r#"select "tournamentId", "amountCoins" from tournament_payout
            where "tournamentId" = any($1) and "userId" = $2"#;
        let paid = ctx.db.all("tournamentPayout.mine", sql, &[&ids, me]).await?;
        let mut prizes: HashMap<String, i32> = HashMap::new();
        for row in &paid {
            prizes.insert(row.try_get(0)?, row.try_get(1)?);
        }
        for row in &mut all {
            row.prize_coins = prizes.get(&row.id).copied();
        }
    }
    let next_cursor = all.last().filter(|_| more).map(|last| {
        let text = format!("{}|{}", last.created_at.0, last.id);
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text)
    });
    let page = MinePage { tournaments: all, next_cursor };
    Ok(Reply::json(&page)?.header(header::CACHE_CONTROL, "private, no-store"))
}

// ─── Seeding ────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seed {
    id: String,
    rating: Option<i32>,
    projected_seed: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Seeding {
    method: &'static str,
    can_manage: bool,
    entrants: Vec<Seed>,
}

struct Placed {
    id: String,
    member: String,
    seed: Option<i32>,
    manual: Option<i32>,
}

async fn seeding(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = r#"select "gameId", status::text, seeding, "createdById" from tournament where id = $1"#;
    let Some(t) = ctx.db.one("tournament.seeding", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Tournament not found"));
    };
    let (game_id, status, stored, host): (String, String, String, String) =
        (t.try_get(0)?, t.try_get(1)?, t.try_get(2)?, t.try_get(3)?);
    let method = ["join", "rating", "random", "manual"].into_iter().find(|known| *known == stored).unwrap_or("join");
    let can_manage = ctx.member().is_some_and(|user| user.id == host) || ctx.is_admin();
    let sql = r#"select id, "userId", seed, "manualSeed" from tournament_entrant where "tournamentId" = $1
        order by "joinedAt""#;
    let rows = ctx.db.all("tournamentEntrant.field", sql, &[&id]).await?;
    let read = |row: &Row| -> Result<Placed, Fail> {
        Ok(Placed { id: row.try_get(0)?, member: row.try_get(1)?, seed: row.try_get(2)?, manual: row.try_get(3)? })
    };
    let mut field = rows.iter().map(read).collect::<Result<Vec<_>, _>>()?;

    if status != "REGISTRATION" {
        field.sort_by_key(|entrant| entrant.seed.unwrap_or(0));
        let entrants = field.into_iter().map(|e| Seed { id: e.id, rating: None, projected_seed: e.seed }).collect();
        return Reply::json(&Seeding { method, can_manage, entrants });
    }

    let mut ratings: HashMap<String, i32> = HashMap::new();
    if method == "rating" && !field.is_empty() {
        let members: Vec<&str> = field.iter().map(|entrant| entrant.member.as_str()).collect();
        let sql = r#"select "userId", rating from elo_rating where game = $1 and "userId" = any($2)"#;
        for row in ctx.db.all("eloRating.field", sql, &[&game_id, &members]).await? {
            ratings.insert(row.try_get(0)?, row.try_get(1)?);
        }
    }
    let shown = method != "random" && (method != "manual" || can_manage);
    if shown && method == "rating" {
        field.sort_by_key(|entrant| -i64::from(*ratings.get(&entrant.member).unwrap_or(&DEFAULT_RATING)));
    }
    if shown && method == "manual" {
        // Those the host placed, lowest first, then the rest as they signed up.
        field.sort_by(|a, b| match (a.manual, b.manual) {
            (Some(a), Some(b)) => a.cmp(&b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        });
    }
    let entrants = field
        .into_iter()
        .zip(1..)
        .map(|(entrant, place)| Seed {
            rating: ratings.get(&entrant.member).copied(),
            projected_seed: shown.then_some(place),
            id: entrant.id,
        })
        .collect();
    Reply::json(&Seeding { method, can_manage, entrants })
}

// ─── What a host or an entrant changes ──────────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Refusal {
    error: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    refusal: Option<&'static str>,
    code: &'static str,
}

/// `tournamentErrorResponse`.
fn refused(
    status: StatusCode,
    error: &'static str,
    code: &'static str,
    refusal: Option<&'static str>,
) -> Result<Reply, Fail> {
    Ok(Reply::json(&Refusal { error, refusal, code })?.status(status))
}

fn not_found() -> Result<Reply, Fail> {
    refused(StatusCode::NOT_FOUND, "Tournament not found", "NOT_FOUND", Some("TOURNAMENT_NOT_FOUND"))
}

fn not_host() -> Result<Reply, Fail> {
    refused(StatusCode::FORBIDDEN, "Only the host can do this", "FORBIDDEN", Some("TOURNAMENT_HOST_ONLY"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

fn done() -> Result<Reply, Fail> {
    Reply::json(&Done { ok: true })
}

/// A transaction that holds the lock a start takes (`lockKey`).
async fn locked(ctx: &Ctx, id: &str) -> Result<Tx, Fail> {
    let tx = ctx.db.begin().await?;
    let key = format!("tournament:{id}");
    tx.all("tournament.lock", "select pg_advisory_xact_lock(hashtext($1::text))", &[&key]).await?;
    Ok(tx)
}

struct Registering {
    host: String,
    minutes: Option<i32>,
    starts_at: Option<At>,
}

/// `claimRegistration`: locked, still taking entries, and claimed while it does.
async fn claim(tx: &Tx, id: &str) -> Result<Result<Registering, Result<Reply, Fail>>, Fail> {
    let closed = || refused(StatusCode::CONFLICT, "Check-in is closed", "CLOSED", Some("TOURNAMENT_CHECKIN_CLOSED"));
    let sql = r#"select status::text, "createdById", "checkInMinutes", "startsAt" from tournament where id = $1"#;
    let Some(row) = tx.one("tournament.forCheckIn", sql, &[&id]).await? else { return Ok(Err(not_found())) };
    if row.try_get::<_, &str>(0)? != "REGISTRATION" {
        return Ok(Err(closed()));
    }
    let sql = r#"update tournament set "updatedAt" = $2 where id = $1 and status = 'REGISTRATION' returning id"#;
    if tx.all("tournament.claim", sql, &[&id, &At::now()]).await?.is_empty() {
        return Ok(Err(closed()));
    }
    Ok(Ok(Registering { host: row.try_get(1)?, minutes: row.try_get(2)?, starts_at: row.try_get(3)? }))
}

fn no_check_in() -> Result<Reply, Fail> {
    let refusal = Some("TOURNAMENT_NO_CHECKIN");
    refused(StatusCode::CONFLICT, "This tournament has no check-in", "NO_CHECKIN", refusal)
}

async fn check_in(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let now = At::now();
    let tx = locked(&ctx, id).await?;
    let t = match claim(&tx, id).await? {
        Ok(t) => t,
        Err(reply) => return reply,
    };
    if t.minutes.is_none() {
        return no_check_in();
    }
    if opens_at(t.starts_at, t.minutes).is_none_or(|opens| now < opens) {
        let refusal = Some("TOURNAMENT_CHECKIN_NOT_OPEN");
        return refused(StatusCode::CONFLICT, "Check-in has not opened yet", "NOT_OPEN", refusal);
    }
    let sql = r#"update tournament_entrant set "checkedInAt" = $3
        where "tournamentId" = $1 and "userId" = $2 and "checkedInAt" is null returning id"#;
    if tx.all("tournamentEntrant.checkIn", sql, &[&id, me, &now]).await?.is_empty() {
        let sql = r#"select id from tournament_entrant where "tournamentId" = $1 and "userId" = $2"#;
        if tx.one("tournamentEntrant.mine", sql, &[&id, me]).await?.is_none() {
            let refusal = Some("TOURNAMENT_NOT_REGISTERED");
            return refused(StatusCode::NOT_FOUND, "You are not registered", "NOT_ENTERED", refusal);
        }
    }
    tx.commit().await?;
    done()
}

struct ByHand {
    member: String,
    checked_in: bool,
}

impl Input for ByHand {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(ByHand {
            member: fields.must("userId", valid::text(1..=64))?.to_owned(),
            checked_in: fields.must("checkedIn", boolean)?,
        })
    }
}

async fn host_check_in(ctx: Ctx, by_hand: ByHand) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = locked(&ctx, id).await?;
    let t = match claim(&tx, id).await? {
        Ok(t) => t,
        Err(reply) => return reply,
    };
    if t.host != *me && !ctx.is_admin() {
        return not_host();
    }
    if t.minutes.is_none() {
        return no_check_in();
    }
    let at = by_hand.checked_in.then(At::now);
    let sql = r#"update tournament_entrant set "checkedInAt" = $3 where "tournamentId" = $1 and "userId" = $2
        returning id"#;
    if tx.all("tournamentEntrant.byHand", sql, &[&id, &by_hand.member, &at]).await?.is_empty() {
        return refused(StatusCode::NOT_FOUND, "Not an entrant", "NOT_ENTERED", None);
    }
    tx.commit().await?;
    done()
}

/// A field that must be there: `null`, or one of these numbers.
fn one_of_or_null(given: Given<'_>, name: &str, allowed: &[i32]) -> Result<Option<i32>, Invalid> {
    let value = object(given.body)?.get(name).ok_or(Invalid::Body)?;
    if value.is_null() {
        return Ok(None);
    }
    let found = allowed.iter().find(|known| value.as_f64() == Some(f64::from(**known)));
    found.copied().map(Some).ok_or(Invalid::Body)
}

struct Window(Option<i32>);

impl Input for Window {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        one_of_or_null(given, "checkInMinutes", &[10, 15, 30, 60]).map(Window)
    }
}

async fn check_in_window(ctx: Ctx, Window(minutes): Window) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let now = At::now();
    let tx = locked(&ctx, id).await?;
    let t = match claim(&tx, id).await? {
        Ok(t) => t,
        Err(reply) => return reply,
    };
    if t.host != *me && !ctx.is_admin() {
        return not_host();
    }
    if minutes.is_some() && t.starts_at.is_none() {
        return refused(StatusCode::BAD_REQUEST, "Check-in needs a start time", "NO_START_TIME", None);
    }
    // A window that is still ahead is told of again.
    let again = minutes.is_none() || opens_at(t.starts_at, minutes).is_some_and(|opens| opens > now);
    let sql = r#"update tournament set "checkInMinutes" = $2,
            "checkInNoticeAt" = case when $3 then null else "checkInNoticeAt" end, "updatedAt" = $4
        where id = $1"#;
    tx.all("tournament.checkInWindow", sql, &[&id, &minutes, &again, &now]).await?;
    if minutes.is_none() {
        let sql = r#"update tournament_entrant set "checkedInAt" = null where "tournamentId" = $1"#;
        tx.all("tournamentEntrant.forgetCheckIn", sql, &[&id]).await?;
    }
    tx.commit().await?;
    done()
}

struct Deadline(Option<i32>);

impl Input for Deadline {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        one_of_or_null(given, "matchDeadlineHours", &[24, 48, 72, 168]).map(Deadline)
    }
}

async fn deadline(ctx: Ctx, Deadline(hours): Deadline) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let tx = locked(&ctx, id).await?;
    let sql = r#"select "createdById", status::text from tournament where id = $1"#;
    let Some(t) = tx.one("tournament.forDeadline", sql, &[&id]).await? else { return not_found() };
    if t.try_get::<_, &str>(0)? != me && !ctx.is_admin() {
        return not_host();
    }
    if !matches!(t.try_get::<_, &str>(1)?, "REGISTRATION" | "LIVE") {
        return refused(StatusCode::CONFLICT, "This tournament is over", "CLOSED", Some("TOURNAMENT_OVER"));
    }
    let sql = r#"update tournament set "matchDeadlineHours" = $2, "updatedAt" = $3 where id = $1"#;
    tx.all("tournament.deadline", sql, &[&id, &hours, &At::now()]).await?;
    tx.commit().await?;
    done()
}

struct NewSeeding {
    method: Option<&'static str>,
    order: Option<Vec<String>>,
}

impl Input for NewSeeding {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let method = fields.maybe("method", valid::one_of(&["join", "rating", "random", "manual"]))?;
        let order = match fields.get("order") {
            None => None,
            Some(list) => {
                let list = list.as_array().filter(|list| list.len() <= MOST_PLAYERS).ok_or(Invalid::Body)?;
                let ids = list.iter().map(|id| valid::text(1..=64)(id).map(str::to_owned));
                Some(ids.collect::<Result<Vec<_>, _>>()?)
            }
        };
        let twice = order.as_ref().is_some_and(|order| order.iter().enumerate().any(|(i, id)| order[..i].contains(id)));
        if (method.is_none() && order.is_none()) || twice {
            return Err(Invalid::Body);
        }
        Ok(NewSeeding { method, order })
    }
}

async fn set_seeding(ctx: Ctx, new: NewSeeding) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    let started = || {
        let refusal = Some("TOURNAMENT_SEEDING_LOCKED");
        refused(StatusCode::CONFLICT, "Seeding is locked once the tournament starts", "STARTED", refusal)
    };
    let tx = locked(&ctx, id).await?;
    let sql = r#"select "createdById", status::text, "gameId" from tournament where id = $1"#;
    let Some(t) = tx.one("tournament.forSeeding", sql, &[&id]).await? else { return not_found() };
    if t.try_get::<_, &str>(0)? != me && !ctx.is_admin() {
        return not_host();
    }
    if t.try_get::<_, &str>(1)? != "REGISTRATION" {
        return started();
    }
    if new.method == Some("rating") && !RANKED.contains(&t.try_get(2)?) {
        let text = "Rating seeding is only for ranked games";
        return refused(StatusCode::BAD_REQUEST, text, "RATING_UNAVAILABLE", None);
    }
    let sql = r#"update tournament set "updatedAt" = $2, seeding = coalesce($3, seeding)
        where id = $1 and status = 'REGISTRATION' returning id"#;
    if tx.all("tournament.setSeeding", sql, &[&id, &At::now(), &new.method]).await?.is_empty() {
        return started();
    }
    if let Some(order) = new.order {
        let sql = r#"select id from tournament_entrant where "tournamentId" = $1"#;
        let field: Vec<String> = tx
            .all("tournamentEntrant.ids", sql, &[&id])
            .await?
            .iter()
            .map(|row| row.try_get(0))
            .collect::<Result<_, _>>()?;
        if order.iter().any(|entrant| !field.contains(entrant)) {
            let text = "The order lists someone who is not an entrant";
            return refused(StatusCode::BAD_REQUEST, text, "UNKNOWN_ENTRANT", None);
        }
        let sql = r#"update tournament_entrant set "manualSeed" = null where "tournamentId" = $1"#;
        tx.all("tournamentEntrant.unseed", sql, &[&id]).await?;
        let sql = r#"update tournament_entrant e set "manualSeed" = o.place::int
            from lateral unnest($2::text[]) with ordinality as o(id, place) where e.id = o.id and e."tournamentId" = $1"#;
        tx.all("tournamentEntrant.seed", sql, &[&id, &order]).await?;
    }
    tx.commit().await?;
    done()
}

// ─── Pick'em ────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pick {
    role: String,
    entrant_id: String,
}

#[derive(Serialize)]
struct Standing {
    user: Option<Arc<Person>>,
    points: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pickem {
    open: bool,
    complete: bool,
    picker_count: usize,
    mine: Vec<Pick>,
    leaderboard: Vec<Standing>,
}

/// `PICK_ROLES`: how many of a role a card has, what one is worth, and the last place that earns it.
fn role(name: &str) -> Option<(usize, i64, i32)> {
    match name {
        "CHAMPION" => Some((1, 8, 1)),
        "FINALIST" => Some((1, 4, 2)),
        "SEMI" => Some((2, 2, 4)),
        _ => None,
    }
}

async fn pickem(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id");
    let sql = "select format::text, status::text from tournament where id = $1";
    let single = |row: &Row| row.try_get::<_, &str>(0).is_ok_and(|format| format == "SINGLE_ELIM");
    let Some(t) = ctx.db.one("tournament.pickem", sql, &[&id]).await?.filter(single) else {
        return Ok(Reply::error(404, "No pick’em for this tournament"));
    };
    let status: String = t.try_get(1)?;
    let complete = status == "COMPLETE";
    let sql = r#"select p."userId", p.role, p."entrantId", e.placement
        from bracket_pick p join tournament_entrant e on e.id = p."entrantId"
        where p."tournamentId" = $1 order by p.id limit $2"#;
    let rows = ctx.db.all("bracketPick.of", sql, &[&id, &MOST_PICKS_READ]).await?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let mut points: Vec<(String, i64)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut mine = Vec::new();
    for row in &rows {
        let (member, picked): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let placement: Option<i32> = row.try_get(3)?;
        let earned = role(&picked)
            .filter(|(_, _, last)| complete && placement.is_some_and(|placement| placement <= *last))
            .map_or(0, |(_, worth, _)| worth);
        if viewer == Some(member.as_str()) {
            mine.push(Pick { role: picked, entrant_id: row.try_get(2)? });
        }
        let at = *places.entry(member.clone()).or_insert_with(|| {
            points.push((member, 0));
            points.len() - 1
        });
        points[at].1 += earned;
    }
    // Standings are a public list: the hidden are dropped before the cut.
    let hidden = visible::hidden_from_boards(&ctx).await?;
    let picker_count = points.len();
    points.retain(|(member, _)| !hidden.contains(member));
    points.sort_by_key(|(_, points)| -points);
    points.truncate(STANDINGS);
    let mut leaderboard = Vec::new();
    if complete {
        let members: Vec<String> = points.iter().map(|(member, _)| member.clone()).collect();
        let shown = people::fresh(&ctx, &members).await?;
        leaderboard = points
            .iter()
            .map(|(member, points)| Standing { user: shown.get(member).cloned(), points: *points })
            .collect();
    }
    let pickem = Pickem { open: status == "REGISTRATION", complete, picker_count, mine, leaderboard };
    Ok(Reply::json(&pickem)?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct Card(Vec<(&'static str, String)>);

impl Input for Card {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let list = object(given.body)?.get("picks").and_then(|picks| picks.as_array());
        let list = list.filter(|list| list.len() <= 4).ok_or(Invalid::Body)?;
        let pick = |value| -> Result<(&'static str, String), valid::No> {
            let fields = object(value)?;
            let role = fields.must("role", valid::one_of(&["CHAMPION", "FINALIST", "SEMI"]))?;
            Ok((role, fields.must("entrantId", valid::text(1..=64))?.to_owned()))
        };
        Ok(Card(list.iter().map(pick).collect::<Result<_, _>>()?))
    }
}

/// `validatePicks`.
fn wrong_with(picks: &[(&'static str, String)]) -> Option<&'static str> {
    for (i, (name, entrant)) in picks.iter().enumerate() {
        if picks[..i].iter().any(|(_, known)| known == entrant) {
            return Some("Each player can only be picked once");
        }
        let used = picks[..=i].iter().filter(|(known, _)| known == name).count();
        if role(name).is_none_or(|(slots, _, _)| used > slots) {
            return Some("Too many picks for a slot");
        }
    }
    None
}

async fn set_picks(ctx: Ctx, Card(picks): Card) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    if let Some(wrong) = wrong_with(&picks) {
        return Ok(Reply::error(400, wrong));
    }
    let tx = ctx.db.begin().await?;
    let sql = "select format::text, status::text from tournament where id = $1";
    let t = tx.one("tournament.pickemCard", sql, &[&id]).await?;
    let Some(t) = t.filter(|t| t.try_get::<_, &str>(0).is_ok_and(|format| format == "SINGLE_ELIM")) else {
        return Ok(Reply::error(404, "No pick’em here"));
    };
    if t.try_get::<_, &str>(1)? != "REGISTRATION" {
        return Ok(Reply::error(409, "Picks are locked"));
    }
    let entrants: Vec<&str> = picks.iter().map(|(_, entrant)| entrant.as_str()).collect();
    let sql = r#"select count(*) from tournament_entrant where "tournamentId" = $1 and id = any($2)"#;
    let row = tx.one("tournamentEntrant.picked", sql, &[&id, &entrants]).await?;
    let found: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if found != picks.len() as i64 {
        return Ok(Reply::error(400, "Unknown entrant"));
    }
    let sql = r#"delete from bracket_pick where "tournamentId" = $1 and "userId" = $2"#;
    tx.all("bracketPick.clear", sql, &[&id, me]).await?;
    if !picks.is_empty() {
        let ids: Vec<String> = picks.iter().map(|_| cuid()).collect();
        let roles: Vec<&str> = picks.iter().map(|(role, _)| *role).collect();
        let sql = r#"insert into bracket_pick (id, "tournamentId", "userId", "entrantId", role)
            select n.id, $1, $2, n.entrant, n.role
            from lateral unnest($3::text[], $4::text[], $5::text[]) as n(id, entrant, role)"#;
        tx.all("bracketPick.put", sql, &[&id, me, &ids, &entrants, &roles]).await?;
    }
    tx.commit().await?;
    done()
}
