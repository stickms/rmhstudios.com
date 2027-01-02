//! Where a member has been, and what they left unfinished (`lib/history`).

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::library::continue_reading;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Cut};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};
use crate::upsert::{Upsert, Val};
use crate::valid::{No, boolean, integer, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/history", history),
        endpoint(Method::GET, "/api/history/resume", resume).limit(READ),
        endpoint(Method::DELETE, "/api/history", clear),
        endpoint(Method::PUT, "/api/history", set_paused).limit(Limit::new("history-settings", 20.0, 60_000)),
        endpoint(Method::DELETE, "/api/history/$id", remove),
        endpoint(Method::POST, "/api/history/beat", beat).for_whom(Who::Anybody),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    items: Vec<Visit>,
    next_cursor: Option<String>,
    /// They asked for nothing more to be written down.
    paused: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Visit {
    id: String,
    entity_type: String,
    entity_id: String,
    position: Option<i32>,
    duration: Option<i32>,
    updated_at: At,
    title: String,
    subtitle: Option<String>,
    href: Option<String>,
    thumbnail: Option<String>,
}

async fn history(ctx: Ctx, query: Query) -> Result<Json<History>, Fail> {
    const PAGE: usize = 40;
    let me = &ctx.me()?.id;
    // A kind that is none asks for all of them.
    let kind = query.first("type").filter(|kind| ["tube_video", "song", "game", "library_doc", "news"].contains(kind));
    let mut sql = Sql::new(
        r#"select h.id, h."entityType", h."entityId", h.position, h.duration, h."updatedAt", s.title, s.artist,
            s."coverUrl", d.id, d.slug, d.title, d."coverKey"
        from history_entry h
        left join "Song" s on h."entityType" = 'song' and s.id = h."entityId"
        left join library_document d on h."entityType" = 'library_doc' and d.slug = h."entityId" and not d.hidden"#,
    );
    let user = sql.arg(me.clone());
    sql.push(&format!(r#" where h."userId" = {user}"#));
    if let Some(kind) = kind {
        let kind = sql.arg(kind.to_owned());
        sql.push(&format!(r#" and h."entityType" = {kind}"#));
    }
    let cursor = query.first("cursor").filter(|cursor| !cursor.is_empty());
    if let Some(cursor) = cursor {
        // From its own place on, and one less.
        let cursor = sql.arg(cursor.to_owned());
        sql.push(&format!(
            r#" and exists (select 1 from history_entry c where c.id = {cursor}
                and (h."updatedAt" < c."updatedAt" or (h."updatedAt" = c."updatedAt" and h.id >= c.id)))"#
        ));
    }
    let (most, skip) = (sql.arg(PAGE as i64 + 1), sql.arg(i64::from(cursor.is_some())));
    sql.push(&format!(r#" order by h."updatedAt" desc, h.id limit {most} offset {skip}"#));
    let paused = r#"select "historyPaused" from user_profile where "userId" = $1"#;
    let args: [&dyn Arg; 1] = [me];
    let (rows, paused) = tokio::try_join!(
        sql.all(&ctx.db, "historyEntry.page"),
        ctx.db.one("userProfile.historyPaused", paused, &args),
    )?;
    let has_more = rows.len() > PAGE;
    let items = rows.iter().take(PAGE).map(|row| visit(&ctx, row)).collect::<Result<Vec<_>, Fail>>()?;
    Ok(Json(History {
        next_cursor: items.last().filter(|_| has_more).map(|last| last.id.clone()),
        items,
        paused: paused.map_or(Ok(false), |row| row.try_get(0))?,
    }))
}

fn visit(ctx: &Ctx, row: &Row) -> Result<Visit, Fail> {
    let (kind, entity): (String, String) = (row.try_get(1)?, row.try_get(2)?);
    let (title, subtitle, href, thumbnail) = match kind.as_str() {
        "song" => {
            let title: Option<String> = row.try_get(6)?;
            (title.unwrap_or_else(|| "(song)".to_owned()), row.try_get(7)?, None, row.try_get(8)?)
        }
        "library_doc" => {
            let (id, slug): (Option<String>, Option<&str>) = (row.try_get(9)?, row.try_get(10)?);
            let cover = row.try_get::<_, Option<&str>>(12)?.filter(|key| !key.is_empty());
            (
                row.try_get::<_, Option<String>>(11)?.unwrap_or_else(|| entity.clone()),
                None,
                slug.map(|slug| format!("/library/{}", js::encode_component(slug))),
                cover.and(id).map(|id| format!("/api/library/cover/{id}")),
            )
        }
        _ => match ctx.build.games.get(&entity).filter(|_| kind == "game") {
            Some(game) => (game.title.clone(), None, Some(game.href.clone()), game.image.clone()),
            None => (entity.clone(), None, None, None),
        },
    };
    Ok(Visit {
        id: row.try_get(0)?,
        entity_type: kind,
        entity_id: entity,
        position: row.try_get(3)?,
        duration: row.try_get(4)?,
        updated_at: row.try_get(5)?,
        title,
        subtitle,
        href,
        thumbnail,
    })
}

const MOST_CARDS: i64 = 24;

struct Most(i64);

impl Input for Most {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Most(given.query.integer("limit", 1..=MOST_CARDS)?.unwrap_or(8)))
    }
}

#[derive(Serialize)]
struct Cards {
    cards: Vec<Card>,
}

/// Something unfinished (`ResumeCard`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    kind: &'static str,
    title: Cut,
    href: String,
    /// How much of it is done, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    progress: Option<f64>,
    state: Vec<State>,
    /// The state in English, for whoever has no translations.
    subtitle: String,
    updated_at: At,
}

/// One fact about where they stopped.
#[derive(Clone, Serialize)]
struct State {
    at: &'static str,
    value: f64,
}

impl State {
    fn say(&self) -> Result<String, Fail> {
        // As JavaScript writes a number.
        let n = String::from_utf8(js::stringify(&self.value)?).map_err(Fail::broke)?;
        Ok(match self.at {
            "level" => format!("Level {n}"),
            "day" => format!("Day {n}"),
            "wave" => format!("Wave {n}"),
            "score" => format!("{n} points"),
            "percent" => format!("{n}% read"),
            "due" => format!("{n} due"),
            "words" => format!("{n} words"),
            _ => format!("Scheduled {}", At(self.value as i64).to_string().split('T').next().unwrap_or_default()),
        })
    }
}

fn card(
    kind: &'static str,
    title: Cut,
    href: String,
    state: Vec<State>,
    progress: Option<f64>,
    updated_at: At,
) -> Result<Card, Fail> {
    let subtitle = state.iter().map(State::say).collect::<Result<Vec<_>, _>>()?.join(" · ");
    Ok(Card { kind, title, href, progress, state, subtitle, updated_at })
}

/// The newest of what is unfinished: saved games, drafts, decks with cards due and books. A song or a film that was
/// stopped is none, as neither has a page of its own.
async fn resume(ctx: Ctx, Most(most): Most) -> Result<Json<Cards>, Fail> {
    let me = &ctx.me()?.id;
    // One that fails leaves the others.
    let settled = |name: &str, found: Result<Vec<Card>, Fail>| {
        found.unwrap_or_else(|error| {
            eprintln!("[api] resume, {name}: {error:?}");
            Vec::new()
        })
    };
    let (games, drafts, decks, books) =
        tokio::join!(games(&ctx, me, most), drafts(&ctx, me, most), decks(&ctx, me, most), books(&ctx, me, most));
    let mut cards = settled("games", games);
    cards.extend(settled("drafts", drafts));
    cards.extend(settled("decks", decks));
    cards.extend(settled("books", books));
    cards.sort_by_key(|card| std::cmp::Reverse(card.updated_at));
    let mut seen = std::collections::HashSet::new();
    cards.retain(|card| seen.insert((card.kind, card.href.clone())));
    cards.truncate(most as usize);
    Ok(Json(Cards { cards }))
}

async fn games(ctx: &Ctx, me: &str, most: i64) -> Result<Vec<Card>, Fail> {
    let sql = r#"select "gameId", "saveData", "updatedAt" from game_save where "userId" = $1
        order by "updatedAt" desc, id limit $2"#;
    let rows = ctx.db.all("gameSave.latest", sql, &[&me, &most]).await?;
    let known = rows.iter().filter_map(|row| match row.try_get::<_, &str>(0) {
        Ok(id) => ctx.build.games.get(id).map(|game| Ok((game, row))),
        Err(error) => Some(Err(Fail::from(error))),
    });
    known
        .map(|known| {
            let (game, row) = known?;
            // A save that is no good, such as one of hundreds of lists in one another, loses its place and no more.
            let (state, progress) = place(&row.try_get(1).unwrap_or(js::Json::Null));
            let href = format!("{}?resume=1", game.href);
            card("game", Cut::whole(&game.title)?, href, state, progress, row.try_get(2)?)
        })
        .collect()
}

/// What a save says of itself, if it says it in one of the usual words (`describeSave`).
fn place(save: &js::Json) -> (Vec<State>, Option<f64>) {
    if save.as_object().is_none() {
        return (Vec::new(), None);
    }
    let inner = ["state", "data", "payload"].iter().find_map(|name| save.get(name).filter(|v| v.as_object().is_some()));
    let number = |names: &[&str]| {
        names.iter().find_map(|name| {
            let value = save.get(name).or_else(|| inner?.get(name))?.as_f64()?;
            Some((value + 0.5).floor())
        })
    };
    let groups: [(&[&str], &str); 4] = [
        (&["level", "stage", "chapter"], "level"),
        (&["day", "date", "turn"], "day"),
        (&["wave", "round", "floor"], "wave"),
        (&["score", "coins", "money"], "score"),
    ];
    let state = groups
        .iter()
        .find_map(|(names, at)| number(names).filter(|value| *value > 0.0).map(|value| State { at, value }));
    let ratio = number(&["progress", "completion", "percent"]);
    let progress = ratio.map(|ratio| if ratio > 1.0 { ratio / 100.0 } else { ratio }.clamp(0.0, 1.0));
    (state.into_iter().collect(), progress)
}

async fn drafts(ctx: &Ctx, me: &str, most: i64) -> Result<Vec<Card>, Fail> {
    let sql = r#"select id, content, "scheduledAt", "updatedAt" from scheduled_post
        where "userId" = $1 and "publishedId" is null order by "updatedAt" desc, id limit $2"#;
    let mut cards = Vec::new();
    for row in &ctx.db.all("scheduledPost.drafts", sql, &[&me, &most]).await? {
        let text = js::one_line(row.try_get(1)?);
        if text.is_empty() {
            continue;
        }
        let mut state = vec![State { at: "words", value: text.split(' ').count() as f64 }];
        if let Some(at) = row.try_get::<_, Option<At>>(2)? {
            state.push(State { at: "scheduled", value: at.0 as f64 });
        }
        let href = format!("/drafts?draft={}", js::encode_component(row.try_get(0)?));
        cards.push(card("draft", Cut::dotted(&text, 70, 70)?, href, state, None, row.try_get(3)?)?);
    }
    Ok(cards)
}

async fn decks(ctx: &Ctx, me: &str, most: i64) -> Result<Vec<Card>, Fail> {
    let now = At::now();
    let due = r#"select r."updatedAt", c."deckId" from flashcard_review r left join flashcard c on c.id = r."cardId"
        where r."userId" = $1 and r."suspendedAt" is null and r."dueAt" <= $2
        order by r."updatedAt" desc, r.id limit 500"#;
    // How many are due in each deck, and when the last of them was seen.
    let mut tally: Vec<(String, i64, At)> = Vec::new();
    for row in &ctx.db.all("flashcardReview.due", due, &[&me, &now]).await? {
        let (at, deck): (At, String) = (row.try_get(0)?, row.try_get(1)?);
        match tally.iter_mut().find(|(known, ..)| *known == deck) {
            Some((_, count, last)) => (*count, *last) = (*count + 1, at.max(*last)),
            None => tally.push((deck, 1, at)),
        }
    }
    if tally.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<String> = tally.iter().map(|(deck, ..)| deck.clone()).collect();
    // A deck that they may not read any more is not named.
    let sql = r#"select d.id, d.title, (select count(*) from flashcard c where c."deckId" = d.id
                and (c.kind not in ('cloze', 'occlusion') or c."sourceId" is not null))
        from flashcard_deck d where d.id = any($1) and (d."isPublic" or d."userId" = $2
            or exists (select 1 from deck_editor e join "user" u on u.id = e."userId" where e."deckId" = d.id
                and e."userId" = $2 and e.status = 'accepted' and (u."bannedUntil" is null or u."bannedUntil" <= $3)))"#;
    let decks = ctx.db.all("flashcardDeck.due", sql, &[&ids, &me, &now]).await?;
    let cards = decks.iter().take(most as usize).map(|row| {
        let (id, title, all): (String, &str, i64) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let (_, due, at) = tally.iter().find(|(deck, ..)| *deck == id).ok_or_else(|| Fail::broke("no such deck"))?;
        let progress = (all > 0).then(|| ((all - due) as f64 / all as f64).clamp(0.0, 1.0));
        let href = format!("/study/{}", js::encode_component(&id));
        card("deck", Cut::whole(title)?, href, vec![State { at: "due", value: *due as f64 }], progress, *at)
    });
    // A card without a title says nothing.
    let cards = cards.collect::<Result<Vec<_>, Fail>>()?;
    let titled = |row: &Row| row.try_get::<_, &str>(1).is_ok_and(|title| !js::trim(title).is_empty());
    Ok(cards.into_iter().zip(&decks).filter(|(_, row)| titled(row)).map(|(card, _)| card).collect())
}

async fn books(ctx: &Ctx, me: &str, most: i64) -> Result<Vec<Card>, Fail> {
    let books = continue_reading(ctx, me, most as usize).await?;
    let titled = books.into_iter().filter(|book| !js::trim(&book.title).is_empty());
    titled
        .map(|book| {
            let href = format!("/library/{}", js::encode_component(&book.slug));
            let state = vec![State { at: "percent", value: book.percent }];
            card("book", Cut::whole(&book.title)?, href, state, Some(book.percent / 100.0), At(book.updated_at))
        })
        .collect()
}

/* ── Writes (`lib/history/history.server.ts`) ────────────────────────────── */

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn clear(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from history_entry where "userId" = $1"#;
    ctx.db.all("historyEntry.clear", sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let sql = r#"delete from history_entry where id = $1 and "userId" = $2"#;
    ctx.db.all("historyEntry.remove", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?;
    Ok(Json(Done { ok: true }))
}

struct Paused(bool);

impl Input for Paused {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Paused(object(given.body)?.must("paused", boolean)?))
    }
}

#[derive(Serialize)]
struct NowPaused {
    paused: bool,
}

async fn set_paused(ctx: Ctx, Paused(paused): Paused) -> Result<Json<NowPaused>, Fail> {
    Upsert {
        table: "user_profile",
        key: &[("userId", Val::text(&ctx.me()?.id))],
        create_only: &[("id", Val::text(&cuid()))],
        set: &[("historyPaused", Val::Bool(paused))],
        updated_at: true,
        returning: "id",
    }
    .run(&ctx.db, "userProfile.setHistoryPaused")
    .await?;
    Ok(Json(NowPaused { paused }))
}

/// `historyBeatSchema`.
struct Beat {
    kind: &'static str,
    entity: String,
    position: Option<i32>,
    duration: Option<i32>,
}

impl Input for Beat {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        const MOST_SECONDS: i64 = 60 * 60 * 48;
        let fields = object(given.body)?;
        let seconds = |name| fields.maybe(name, integer(0..=MOST_SECONDS)).map(|s| s.map(|s| s as i32));
        let beat = Beat {
            kind: fields.must("entityType", one_of(&["tube_video", "song", "game", "library_doc", "news"]))?,
            entity: fields.must("entityId", text(1..=64))?.to_owned(),
            position: seconds("position")?,
            duration: seconds("duration")?,
        };
        if beat.position.zip(beat.duration).is_some_and(|(position, duration)| position > duration) {
            return Err(No.into());
        }
        Ok(beat)
    }
}

async fn beat(ctx: Ctx, beat: Beat) -> Result<Reply, Fail> {
    let Some(member) = ctx.member() else {
        return Ok(Reply::json(&Done { ok: false })?.status(http::StatusCode::UNAUTHORIZED));
    };
    let often = Limit::new("history-beat", 120.0, 60_000);
    if ctx.limiter.check_here(&often, &ctx.ip()).is_some() {
        return Ok(Reply::error(429, "Too many requests"));
    }
    let sql = r#"select "historyPaused" from user_profile where "userId" = $1"#;
    let paused = ctx.db.one("userProfile.historyPaused", sql, &[&member.id]).await?;
    if !paused.map_or(Ok(false), |row| row.try_get(0))? {
        Upsert {
            table: "history_entry",
            key: &[
                ("userId", Val::text(&member.id)),
                ("entityType", Val::text(beat.kind)),
                ("entityId", Val::text(&beat.entity)),
            ],
            create_only: &[("id", Val::text(&cuid()))],
            set: &[("position", Val::Int(beat.position)), ("duration", Val::Int(beat.duration))],
            updated_at: true,
            returning: "id",
        }
        .run(&ctx.db, "historyEntry.beat")
        .await?;
    }
    Reply::json(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_says_where_it_is_in_its_own_words() {
        let place = |json: &str| {
            let (state, progress) = place(&js::Json::parse(json.as_bytes()).unwrap());
            (state.first().map(|state| (state.at, state.value)), progress)
        };
        assert_eq!(place(r#"{"state":{"level":7.5,"progress":40},"score":9}"#), (Some(("level", 8.0)), Some(0.4)));
        assert_eq!(
            place(r#"{"level":0,"day":"3","wave":2,"data":[1],"payload":{"wave":5}}"#),
            (Some(("wave", 2.0)), None)
        );
        assert_eq!(place(r#"{"percent":0.4}"#), (None, Some(0.0)));
        assert_eq!((place("[1]"), place("null")), ((None, None), (None, None)));
    }
}
