//! `runRivalCheck` (lib/arcade/rivals.server.ts): each pinned rival's state from the game's board, and at most one
//! notice a player for the boards where a rival who had been passed is above again. The boards are the adapters' of
//! lib/game/adapters.server.ts.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use site_api::App;
use site_api::fail::Fail;
use site_api::js::At;
use site_api::notify::{self, Notice, Param, Preview, Type};

use crate::Ctx;

const BOARD_SIZE: i64 = 100;
/// `OVERFETCH_CAP`: the most hidden rows that a bespoke board reads past.
const OVERFETCH_CAP: usize = 200;
const NOTIFY_GAP_MS: i64 = 20 * 3_600_000;

struct Row {
    user: Option<String>,
    name: String,
    score: f64,
}

struct Board {
    rows: Vec<Row>,
    lower: bool,
}

/// The read of a game with a table of its own: the name, the score and the account, best first.
fn own_table(game: &str) -> Option<&'static str> {
    Some(match game {
        "void-breaker" => {
            r#"select username, "highScore", "userId" from "VoidBreakerPlayer" order by "highScore" desc"#
        }
        "neon-driftway" => {
            r#"select username, "highScore", "userId" from "NeonDriftwayPlayer" order by "highScore" desc"#
        }
        "nightrail" => r#"select username, "highScore", "userId" from "NightrailPlayer" order by "highScore" desc"#,
        "signal-forge" => {
            r#"select username, "highScore", "userId" from "SignalForgePlayer" order by "highScore" desc"#
        }
        "synapse-storm" => {
            r#"select coalesce(u.name, u.handle, 'Player'), p."highScore", p."userId" from synapse_storm_player p
               left join "user" u on u.id = p."userId" order by p."highScore" desc"#
        }
        "vega" => r#"select username, "highestLevel", "userId" from "VegaPlayer" order by "highestLevel" desc"#,
        "laundry-sort" => r#"select username, "highScore", "userId" from "LaundryPlayer" order by "highScore" desc"#,
        "slice-it" => r#"select username, "totalScore", "userId" from "Player" order by "totalScore" desc"#,
        _ => return None,
    })
}

/// `getGameAdapter(game)?.leaderboard(100)`, or nothing where the id is no game.
async fn board(app: &Arc<App>, game: &str) -> Result<Option<Board>, Fail> {
    let rules = app.build.progress.score_rules.iter().find(|rules| rules.id == game);
    let own = own_table(game);
    if own.is_none() && rules.is_none() {
        return Ok(None);
    }
    let hidden = site_api::visible::hidden_from_boards(app).await?;
    let (found, lower) = match own {
        Some(sql) => {
            let take = BOARD_SIZE + hidden.len().min(OVERFETCH_CAP) as i64;
            (app.db.all("rivals.ownBoard", &format!("{sql} limit $1"), &[&take]).await?, false)
        }
        None => {
            let lower = rules.is_some_and(|rules| rules.direction == "lower-is-better");
            let sql = format!(
                r#"select coalesce(s.username, u.name, u.handle, 'Player'), s.score, s."userId" from game_stat s
                   left join "user" u on u.id = s."userId" where s."gameId" = $1 and s."userId" <> all($2)
                   order by s.score {}, s."updatedAt" asc limit $3"#,
                if lower { "asc" } else { "desc" }
            );
            let hidden: &[String] = &hidden;
            (app.db.all("rivals.board", &sql, &[&game, &hidden, &BOARD_SIZE]).await?, lower)
        }
    };
    let hidden: HashSet<&str> = hidden.iter().map(String::as_str).collect();
    let mut rows = Vec::new();
    for row in &found {
        let user: Option<String> = row.try_get(2)?;
        if rows.len() as i64 >= BOARD_SIZE || user.as_deref().is_some_and(|user| hidden.contains(user)) {
            continue;
        }
        rows.push(Row { user, name: row.try_get(0)?, score: f64::from(row.try_get::<_, i32>(1)?) });
    }
    Ok(Some(Board { rows, lower }))
}

impl Board {
    fn of(&self, user: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.user.as_deref() == Some(user))
    }
}

/// `nextRivalState`: whether the rival is now above, and whether that is news.
fn next(state: &str, mine: f64, rival: f64, lower: bool) -> (&'static str, bool) {
    let better = |a: f64, b: f64| if lower { a < b } else { a > b };
    if state == "ahead" {
        (if better(mine, rival) { "behind" } else { "ahead" }, false)
    } else if better(rival, mine) {
        ("ahead", true)
    } else {
        ("behind", false)
    }
}

struct Passed {
    row: String,
    game: String,
    rival: String,
}

pub async fn run(ctx: &Ctx) -> Result<(), Fail> {
    let app = ctx.app().await?;
    // Twenty pages of 500, by id.
    let pinned = ctx
        .db
        .all(
            "rivals.pinned",
            r#"select id, "userId", "gameId", "rivalUserId", state from arcade_rival order by id limit 10000"#,
            &[],
        )
        .await?;
    let mut boards: HashMap<String, Option<Board>> = HashMap::new();
    // By player, in the order each was first met.
    let mut passed: Vec<(String, Vec<Passed>)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for row in &pinned {
        let id: String = row.try_get(0)?;
        let user: String = row.try_get(1)?;
        let game: String = row.try_get(2)?;
        let rival: String = row.try_get(3)?;
        let state: String = row.try_get(4)?;
        if !boards.contains_key(&game) {
            let read = board(app, &game).await?;
            boards.insert(game.clone(), read);
        }
        let Some(board) = &boards[&game] else { continue };
        let (Some(mine), Some(theirs)) = (board.of(&user), board.of(&rival)) else { continue };
        let (now_state, notify) = next(&state, mine.score, theirs.score, board.lower);
        if now_state != state {
            ctx.db
                .all(
                    "rivals.state",
                    r#"update arcade_rival set state = $2, "updatedAt" = $3 where id = $1 returning 1"#,
                    &[&id, &now_state, &At::now()],
                )
                .await?;
        }
        if notify {
            let place = *places.entry(user.clone()).or_insert_with(|| {
                passed.push((user.clone(), Vec::new()));
                passed.len() - 1
            });
            passed[place].1.push(Passed { row: id, game, rival });
        }
    }

    let cutoff = At(ctx.now.0 - NOTIFY_GAP_MS);
    for (user, list) in &passed {
        let recent = ctx
            .db
            .one(
                "rivals.recent",
                r#"select count(*) from arcade_rival where "userId" = $1 and "lastNotifiedAt" > $2"#,
                &[user, &cutoff],
            )
            .await?;
        if recent.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? > 0 {
            continue;
        }
        let first = &list[0];
        let name = boards[&first.game]
            .as_ref()
            .and_then(|board| board.of(&first.rival))
            .map_or("Your rival", |row| row.name.as_str());
        let title = app.build.games.get(&first.game).map_or(first.game.as_str(), |game| game.title.as_str());
        let rows: Vec<&str> = list.iter().map(|passed| passed.row.as_str()).collect();
        ctx.db
            .all(
                "rivals.notified",
                r#"update arcade_rival set "lastNotifiedAt" = $2, "updatedAt" = $2 where id = any($1) returning 1"#,
                &[&rows.as_slice(), &At::now()],
            )
            .await?;
        let name = ("name", Param::from(name));
        let preview = match list.len() {
            1 => Preview::key("rival-beat", vec![name, ("game", Param::from(title))]),
            2 => Preview::key("rival-passed-one-more", vec![name]),
            more => Preview::key("rival-passed-many", vec![name, ("count", Param::from(more as i64 - 1))]),
        };
        let link = format!("/games/{}", first.game);
        let mut notice = Notice::new(user, Type::System);
        notice.entity = Some(("arcade-rival", &first.game));
        notice.preview = preview;
        notice.link = Some(&link);
        notify::create(app, &notice).await;
    }
    Ok(())
}
