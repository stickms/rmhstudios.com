//! What is due (`lib/study/queue.server.ts`, the deck's own queue) and how a card is shown in it: its pictures, sounds and
//! masks (`card-images.ts`, `card-sound.ts`, `occlusion.ts`, `listen.ts`, `pace.ts`). Grading a card awards XP and may
//! level a member up, which tells them: that write stays Node's.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::READ;
use crate::reply::{Json, Reply};
use crate::zone::{self, Zone};

const NEW_PER_SESSION: usize = 20;
const SESSION_MAX: usize = 200;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/study/review", queue).limit(READ),
        endpoint(Method::GET, "/api/study/decks/$id/review", deck_queue),
    ]
}

/// `REVIEWABLE_WHERE` of the card `c`.
pub const REVIEWABLE: &str = r#"not (c.kind in ('cloze', 'occlusion') and c."sourceId" is null)"#;

/// `activeEditorWhere` of the deck `d`: `me` edits it and is not banned at `now`.
pub fn edits(me: &str, now: &str) -> String {
    format!(
        r#"exists (select 1 from deck_editor e where e."deckId" = d.id and e."userId" = {me} and e.status = 'accepted'
            and not exists (select 1 from "user" bu where bu.id = e."userId" and bu."bannedUntil" > {now}))"#
    )
}

pub fn card_kind(kind: &str) -> &'static str {
    match kind {
        "reversible" => "reversible",
        "cloze" => "cloze",
        "occlusion" => "occlusion",
        _ => "basic",
    }
}

const LANGUAGES: [&str; 33] = [
    "ar", "zh-CN", "zh-TW", "cs", "da", "nl", "en-US", "en-GB", "fi", "fr-FR", "fr-CA", "de-DE", "el", "he", "hi", "hu",
    "id", "it-IT", "ja", "ko", "nb", "pl", "pt-BR", "pt-PT", "ro", "ru", "es-ES", "es-MX", "sv", "th", "tr", "uk", "vi",
];

pub fn is_language(tag: &str) -> bool {
    LANGUAGES.contains(&tag)
}

/// `readDeckLanguage`.
pub fn language(tag: Option<String>) -> Option<String> {
    tag.filter(|tag| is_language(tag))
}

// ── Pictures and sounds ──

#[derive(Clone, Serialize)]
pub struct Picture {
    pub url: String,
    pub alt: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    url: String,
    transcript: String,
    duration_ms: i32,
}

/// Front and back.
#[derive(Clone, Default)]
pub struct Sides {
    pub images: [Option<Picture>; 2],
    pub sounds: [Option<Sound>; 2],
}

/// The ten columns of a card `p` that `Sides::read` wants.
pub fn side_columns(p: &str) -> String {
    format!(
        r#"{p}."frontImageUrl", {p}."frontImageAlt", {p}."backImageUrl", {p}."backImageAlt", {p}."frontSoundUrl",
        {p}."frontSoundText", {p}."frontSoundMs", {p}."backSoundUrl", {p}."backSoundText", {p}."backSoundMs""#
    )
}
pub const SIDE_WIDTH: usize = 10;

impl Sides {
    pub fn read(row: &Row, from: usize) -> Result<Sides, Fail> {
        let text = |at: usize| -> Result<Option<String>, Fail> { Ok(row.try_get(from + at)?) };
        let image = |at: usize| -> Result<Option<Picture>, Fail> {
            let Some(url) = text(at)?.filter(|url| !url.is_empty()) else { return Ok(None) };
            Ok(Some(Picture { url, alt: text(at + 1)?.unwrap_or_default() }))
        };
        let sound = |at: usize| -> Result<Option<Sound>, Fail> {
            let Some(url) = text(at)?.filter(|url| !url.is_empty()) else { return Ok(None) };
            let ms: Option<i32> = row.try_get(from + at + 2)?;
            Ok(Some(Sound { url, transcript: text(at + 1)?.unwrap_or_default(), duration_ms: ms.unwrap_or(0) }))
        };
        Ok(Sides { images: [image(0)?, image(2)?], sounds: [sound(4)?, sound(7)?] })
    }

    /// `picturesOfRow` and `soundsOfRow`: a generated card reads its source's.
    pub fn shown(own: Sides, source: Sides, kind: &str, generated: bool, cloze: Option<i32>) -> Sides {
        if !generated {
            return own;
        }
        let Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] } = source;
        match kind {
            "reversible" if cloze.is_none() => {
                Sides { images: [back_image, front_image], sounds: [back_sound, front_sound] }
            }
            "cloze" => Sides { images: [None, back_image], sounds: [None, back_sound] },
            "occlusion" => Sides { images: [front_image, None], sounds: [None, back_sound] },
            _ => Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] },
        }
    }
}

// ── Masks ──

#[derive(Clone, Serialize)]
pub struct Mask {
    pub id: i64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub label: String,
}

#[derive(Clone, Serialize)]
pub struct Occlusion {
    pub mode: &'static str,
    pub masks: Vec<Mask>,
}

/// `checkOcclusion` of a stored value: a damaged one is none.
pub fn occlusion(value: &Any) -> Option<Occlusion> {
    value.as_object()?;
    let mode = match value.get("mode")?.as_str()? {
        "hide-all" => "hide-all",
        "hide-one" => "hide-one",
        _ => return None,
    };
    let list = value.get("masks")?.as_array()?;
    if list.is_empty() || list.len() > 20 {
        return None;
    }
    let mut given = HashSet::new();
    let mut top: i64 = 0;
    for raw in list {
        raw.as_object()?;
        let Some(id) = raw.get("id").filter(|id| !id.is_null()) else { continue };
        let id = id.as_f64().filter(|id| id.fract() == 0.0 && (1.0..=1_000_000.0).contains(id))? as i64;
        if !given.insert(id) {
            return None;
        }
        top = top.max(id);
    }
    let mut masks = Vec::new();
    for raw in list {
        let number = |name: &str| raw.get(name)?.as_f64().filter(|n| n.is_finite());
        let round = |n: f64| (n * 10_000.0 + 0.5).floor() / 10_000.0;
        let (x, y, w, h) = (round(number("x")?), round(number("y")?), round(number("w")?), round(number("h")?));
        let label = js::trim(raw.get("label")?.as_str()?);
        if label.is_empty() || js::len(label) > 200 {
            return None;
        }
        if x < 0.0 || y < 0.0 || x + w > 1.0 + 1e-6 || y + h > 1.0 + 1e-6 || w < 0.02 - 1e-6 || h < 0.02 - 1e-6 {
            return None;
        }
        let id = match raw.get("id").and_then(Any::as_f64) {
            Some(id) => id as i64,
            None => {
                top += 1;
                top
            }
        };
        masks.push(Mask { id, x, y, w, h, label: label.to_owned() });
    }
    Some(Occlusion { mode, masks })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asking {
    mode: &'static str,
    masks: Vec<Mask>,
    target_id: i32,
    note: String,
}

/// `reviewDataFor`.
pub fn asking(source: &Any, back: Option<&str>, cloze: Option<i32>) -> Option<Asking> {
    let target_id = cloze?;
    let found = occlusion(source)?;
    if !found.masks.iter().any(|mask| mask.id == i64::from(target_id)) {
        return None;
    }
    let note = js::trim(back.unwrap_or("")).to_owned();
    Some(Asking { mode: found.mode, masks: found.masks, target_id, note })
}

// ── The pace ──

/// A deck's pace for the day, when it has one.
#[derive(Clone, Copy)]
pub struct Pace<'a> {
    pub per_day: Option<i32>,
    pub extra_day: Option<&'a str>,
    pub extra: i32,
}

impl Pace<'_> {
    pub fn extra_on(&self, today: &str) -> i64 {
        if self.extra_day == Some(today) { i64::from(self.extra).max(0) } else { 0 }
    }

    /// `newAllowance`: None for no limit.
    pub fn allowance(&self, today: &str, introduced: i64) -> Option<i64> {
        self.per_day.map(|per_day| (i64::from(per_day) + self.extra_on(today) - introduced.max(0)).max(0))
    }
}

/// Today in the member's zone, as its key, and the instant it began.
pub async fn today(ctx: &Ctx, zone: &Zone, now: At) -> Result<(String, At), Fail> {
    let day = zone.day_of(&ctx.app, now).await?;
    Ok((zone::key(day), zone.wall_to_utc(&ctx.app, day * DAY).await?))
}

/// The zone of `?tz=` for a read. What is no zone here goes to Node, which knows whether it is one.
pub async fn read_zone(ctx: &Ctx, tz: Option<&str>) -> Result<Zone, Fail> {
    match tz {
        None => Ok(Zone::UTC),
        Some(name) => Zone::find(&ctx.app, name).await?.ok_or(Fail::Node),
    }
}

/// `newIntroducedToday`.
pub async fn introduced(ctx: &Ctx, me: &str, decks: &[String], since: At) -> Result<HashMap<String, i64>, Fail> {
    if decks.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select l."deckId", count(distinct l."cardId") from flashcard_review_log l
        where l."userId" = $1 and l."deckId" = any($2) and l."reviewedAt" >= $3
          and not exists (select 1 from flashcard_review_log p
              where p."userId" = l."userId" and p."cardId" = l."cardId" and p."reviewedAt" < $3)
        group by l."deckId""#;
    let args: [&dyn Arg; 3] = [&me.to_owned(), &decks.to_vec(), &since];
    let rows = ctx.db.all("flashcardReviewLog.introduced", sql, &args).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// How many never-reviewed cards each of these decks has.
async fn fresh_counts(ctx: &Ctx, me: &str, decks: &[String]) -> Result<HashMap<String, i64>, Fail> {
    let sql = format!(
        r#"select c."deckId", count(*) from flashcard c where {REVIEWABLE} and c."deckId" = any($2)
            and not exists (select 1 from flashcard_review r where r."cardId" = c.id and r."userId" = $1)
            group by c."deckId""#
    );
    let args: [&dyn Arg; 2] = [&me.to_owned(), &decks.to_vec()];
    let rows = ctx.db.all("flashcard.freshByDeck", &sql, &args).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

/// `dueByDeck`: due cards per deck the member owns or edits.
pub async fn due_by_deck(ctx: &Ctx, me: &str, now: At, tz: Option<&str>) -> Result<HashMap<String, i64>, Fail> {
    let sql = r#"select c."deckId",
            count(*) filter (where r.id is null or (r."suspendedAt" is null and r."dueAt" <= $2)),
            count(*) filter (where r.id is null),
            max(case when d."userId" = $1 then d."newPerDay" end),
            max(case when d."userId" = $1 then d."extraNewDay" end),
            max(case when d."userId" = $1 then d."extraNew" end)
        from flashcard c join flashcard_deck d on d.id = c."deckId"
        left join flashcard_review r on r."cardId" = c.id and r."userId" = $1
        where (d."userId" = $1 or exists (select 1 from deck_editor e where e."deckId" = d.id and e."userId" = $1
                and e.status = 'accepted'
                and not exists (select 1 from "user" u where u.id = e."userId" and u."bannedUntil" > now())))
          and not (c.kind = 'cloze' and c."sourceId" is null)
          and not (c.kind = 'occlusion' and c."sourceId" is null)
        group by c."deckId""#;
    let rows = ctx.db.all("flashcard.dueByDeck", sql, &[&me.to_owned(), &now]).await?;
    let mut due = HashMap::new();
    let mut paced = Vec::new();
    for row in &rows {
        let deck: String = row.try_get(0)?;
        due.insert(deck.clone(), row.try_get::<_, i64>(1)?);
        if row.try_get::<_, Option<i32>>(3)?.is_some() {
            paced.push((deck, row));
        }
    }
    if paced.is_empty() {
        return Ok(due);
    }
    let zone = read_zone(ctx, tz).await?;
    let (today, start) = today(ctx, &zone, now).await?;
    let decks: Vec<String> = paced.iter().map(|(deck, _)| deck.clone()).collect();
    let seen = introduced(ctx, me, &decks, start).await?;
    for (deck, row) in paced {
        let (held, fresh): (i64, i64) = (row.try_get(1)?, row.try_get(2)?);
        let extra_day: Option<String> = row.try_get(4)?;
        let pace = Pace {
            per_day: row.try_get(3)?,
            extra_day: extra_day.as_deref(),
            extra: row.try_get::<_, Option<i32>>(5)?.unwrap_or(0),
        };
        let allowed = pace.allowance(&today, seen.get(&deck).copied().unwrap_or(0));
        due.insert(deck, held - fresh + fresh.min(allowed.unwrap_or(fresh)));
    }
    Ok(due)
}

/// `reviewAllCount`: what "Review all" would hold now.
pub async fn review_all_count(ctx: &Ctx, me: &str, now: At, tz: Option<&str>) -> Result<i64, Fail> {
    let scheduled_sql = format!(
        r#"select count(*) from flashcard_review r join flashcard c on c.id = r."cardId"
            join flashcard_deck d on d.id = c."deckId"
            where r."userId" = $1 and r."suspendedAt" is null and r."dueAt" <= $2 and {REVIEWABLE}
              and (d."isPublic" or d."userId" = $1 or {})"#,
        edits("$1", "$2")
    );
    let fresh_where = format!(
        r#"from flashcard c join flashcard_deck d on d.id = c."deckId" where {REVIEWABLE}
            and not exists (select 1 from flashcard_review r where r."cardId" = c.id and r."userId" = $1)"#
    );
    let fresh_sql = format!(r#"select count(*) {fresh_where} and (d."userId" = $1 or {})"#, edits("$1", "$2"));
    let paced_sql = format!(
        r#"select distinct on (c."deckId") c."deckId", d."newPerDay", d."extraNewDay", d."extraNew" {fresh_where}
            and d."userId" = $1 and d."newPerDay" is not null order by c."deckId""#
    );
    let me_owned = me.to_owned();
    let args: [&dyn Arg; 2] = [&me_owned, &now];
    let (scheduled, fresh, paced) = tokio::try_join!(
        ctx.db.all("flashcardReview.dueCount", &scheduled_sql, &args),
        ctx.db.all("flashcard.freshCount", &fresh_sql, &args),
        ctx.db.all("flashcard.pacedDecks", &paced_sql, &args[..1]),
    )?;
    let count = |rows: &[Row]| rows.first().map_or(Ok(0), |row| row.try_get::<_, i64>(0));
    let (scheduled, mut fresh) = (count(&scheduled)?, count(&fresh)?);
    if !paced.is_empty() {
        let zone = read_zone(ctx, tz).await?;
        let (today, start) = today(ctx, &zone, now).await?;
        let decks = paced.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
        let (seen, have) =
            tokio::try_join!(introduced(ctx, me, &decks, start), fresh_counts(ctx, me, &decks))?;
        for (row, deck) in paced.iter().zip(&decks) {
            let new = have.get(deck).copied().unwrap_or(0);
            let extra_day: Option<String> = row.try_get(2)?;
            let pace = Pace { per_day: row.try_get(1)?, extra_day: extra_day.as_deref(), extra: row.try_get(3)? };
            let allowed = pace.allowance(&today, seen.get(deck).copied().unwrap_or(0)).unwrap_or(new);
            fresh -= new - new.min(allowed);
        }
    }
    let (most, new) = (SESSION_MAX as i64, NEW_PER_SESSION as i64);
    Ok(most.min(scheduled.min(most) + if scheduled > most { 0 } else { fresh.min(new) }))
}

// ── One batch of a session ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Queued {
    id: String,
    front: String,
    back: String,
    kind: &'static str,
    cloze_index: Option<i32>,
    source_id: Option<String>,
    deck_id: String,
    deck_title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occlusion: Option<Asking>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_sound: Option<Sound>,
}

/// A card of the queue with what the pace and the cursor read of it.
struct Waiting {
    card: Queued,
    due: At,
    /// A deck's pace is its owner's: an editor studying the deck sees it as having none.
    per_day: Option<i32>,
    extra_day: Option<String>,
    extra: i32,
}

/// The card `c`, its source `s` and its deck `d`, with `due` before them.
fn queue_select(due: &str) -> String {
    format!(
        r#"select {due}, c.id, c.front, c.back, c.kind, c."clozeIndex", c."sourceId", c."deckId", d.title, d."userId",
            d."frontLang", d."backLang", d."newPerDay", d."extraNewDay", d."extraNew", s.occlusion, s.back, {}, {}"#,
        side_columns("c"),
        side_columns("s")
    )
}
const CARD_FROM: usize = 17;

fn waiting(row: &Row, me: &str) -> Result<Waiting, Fail> {
    let kind: String = row.try_get(4)?;
    let cloze: Option<i32> = row.try_get(5)?;
    let source_id: Option<String> = row.try_get(6)?;
    let owner: String = row.try_get(9)?;
    let asked = match kind.as_str() {
        "occlusion" if source_id.is_some() => {
            let masks: Option<Any> = row.try_get(15)?;
            let back: Option<String> = row.try_get(16)?;
            masks.and_then(|masks| asking(&masks, back.as_deref(), cloze))
        }
        _ => None,
    };
    let sides = Sides::shown(
        Sides::read(row, CARD_FROM)?,
        Sides::read(row, CARD_FROM + SIDE_WIDTH)?,
        &kind,
        source_id.is_some(),
        cloze,
    );
    let Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] } = sides;
    let own = owner == me;
    Ok(Waiting {
        due: row.try_get(0)?,
        per_day: if own { row.try_get(12)? } else { None },
        extra_day: if own { row.try_get(13)? } else { None },
        extra: if own { row.try_get(14)? } else { 0 },
        card: Queued {
            id: row.try_get(1)?,
            front: row.try_get(2)?,
            back: row.try_get(3)?,
            kind: card_kind(&kind),
            cloze_index: cloze,
            source_id,
            deck_id: row.try_get(7)?,
            deck_title: row.try_get(8)?,
            front_lang: language(row.try_get(10)?),
            back_lang: language(row.try_get(11)?),
            occlusion: asked,
            front_image,
            back_image,
            front_sound: front_sound.filter(|_| own),
            back_sound: back_sound.filter(|_| own),
        },
    })
}

/// The decks a session draws from. `public` for scheduled cards, which any readable deck holds.
fn session_decks(sql: &mut Sql, me: &str, folder: Option<&str>, public: bool) {
    let me = sql.arg(me.to_owned());
    match folder {
        Some(folder) => {
            let folder = sql.arg(folder.to_owned());
            sql.push(&format!(r#" and d."userId" = {me} and d."folderId" = {folder}"#));
        }
        None => {
            let now = sql.arg(At::now());
            let open = if public { r#"d."isPublic" or "# } else { "" };
            sql.push(&format!(r#" and ({open}d."userId" = {me} or {})"#, edits(&me, &now)));
        }
    }
}

const ORDER: &str = r#"c."deckId" asc, c.position asc, c."sourceId" asc nulls first, c."clozeIndex" asc"#;

async fn scheduled(
    ctx: &Ctx,
    me: &str,
    folder: Option<&str>,
    when: (At, Option<At>, Option<At>),
) -> Result<Vec<Waiting>, Fail> {
    let (now, after, exactly) = when;
    let mut sql = Sql::new(&queue_select(r#"r."dueAt""#));
    let who = sql.arg(me.to_owned());
    sql.push(&format!(
        r#" from flashcard_review r join flashcard c on c.id = r."cardId" join flashcard_deck d on d.id = c."deckId"
            left join flashcard s on s.id = c."sourceId"
            where r."userId" = {who} and r."suspendedAt" is null and {REVIEWABLE}"#
    ));
    match exactly {
        Some(exactly) => {
            let exactly = sql.arg(exactly);
            sql.push(&format!(r#" and r."dueAt" = {exactly}"#));
        }
        None => {
            let now = sql.arg(now);
            sql.push(&format!(r#" and r."dueAt" <= {now}"#));
            if let Some(after) = after {
                let after = sql.arg(after);
                sql.push(&format!(r#" and r."dueAt" > {after}"#));
            }
        }
    }
    session_decks(&mut sql, me, folder, true);
    let (first, most) = if exactly.is_some() { ("", 2000) } else { (r#"r."dueAt" asc, "#, SESSION_MAX + 1) };
    sql.push(&format!(" order by {first}{ORDER}, r.id asc limit {most}"));
    let rows = sql.all(&ctx.db, "flashcardReview.queue").await?;
    rows.iter().map(|row| waiting(row, me)).collect()
}

async fn fresh(
    ctx: &Ctx,
    me: &str,
    folder: Option<&str>,
    excluded: &[String],
    take: usize,
) -> Result<Vec<Waiting>, Fail> {
    let mut sql = Sql::new(&queue_select(r#"c."createdAt""#));
    let who = sql.arg(me.to_owned());
    sql.push(&format!(
        r#" from flashcard c join flashcard_deck d on d.id = c."deckId" left join flashcard s on s.id = c."sourceId"
            where {REVIEWABLE}
              and not exists (select 1 from flashcard_review r where r."cardId" = c.id and r."userId" = {who})"#
    ));
    session_decks(&mut sql, me, folder, false);
    if !excluded.is_empty() {
        let excluded = sql.arg(excluded.to_vec());
        sql.push(&format!(r#" and not c."deckId" = any({excluded})"#));
    }
    sql.push(&format!(r#" order by d."createdAt" asc, {ORDER} limit {take}"#));
    let rows = sql.all(&ctx.db, "flashcard.fresh").await?;
    rows.iter().map(|row| waiting(row, me)).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct More {
    deck_id: String,
    deck_title: String,
}

/// `applyPace`.
async fn apply_pace(
    ctx: &Ctx,
    me: &str,
    folder: Option<&str>,
    first: Vec<Waiting>,
    room: usize,
    zone: &Zone,
    now: At,
) -> Result<(Vec<Waiting>, Vec<More>), Fail> {
    let (today, start) = today(ctx, zone, now).await?;
    let mut allowance: HashMap<String, Option<i64>> = HashMap::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    let mut excluded: Vec<String> = Vec::new();
    let mut base: Vec<Waiting> = Vec::new();
    let mut pool = first;
    loop {
        let room_left = room - base.len();
        let mut unseen: Vec<(String, Option<i32>, Option<String>, i32)> = Vec::new();
        for waiting in &pool {
            let deck = &waiting.card.deck_id;
            titles.insert(deck.clone(), waiting.card.deck_title.clone());
            if !allowance.contains_key(deck) && !unseen.iter().any(|known| &known.0 == deck) {
                if waiting.per_day.is_some() {
                    unseen.push((deck.clone(), waiting.per_day, waiting.extra_day.clone(), waiting.extra));
                } else {
                    allowance.insert(deck.clone(), None);
                }
            }
        }
        if !unseen.is_empty() {
            let decks: Vec<String> = unseen.iter().map(|deck| deck.0.clone()).collect();
            let seen = introduced(ctx, me, &decks, start).await?;
            for (deck, per_day, extra_day, extra) in unseen {
                let pace = Pace { per_day, extra_day: extra_day.as_deref(), extra };
                let allowed = pace.allowance(&today, seen.get(&deck).copied().unwrap_or(0));
                allowance.insert(deck, allowed);
            }
        }
        // `applyAllowances`.
        let pool_size = pool.len();
        let mut left: HashMap<String, i64> = HashMap::new();
        let mut kept: Vec<Waiting> = Vec::new();
        let mut saturated: Vec<String> = Vec::new();
        let mut held: Vec<String> = Vec::new();
        let once = |list: &mut Vec<String>, deck: &str| {
            if !list.iter().any(|known| known == deck) {
                list.push(deck.to_owned());
            }
        };
        for waiting in pool {
            let deck = waiting.card.deck_id.clone();
            let Some(Some(allowed)) = allowance.get(&deck).copied() else {
                kept.push(waiting);
                continue;
            };
            let remaining = left.get(&deck).copied().unwrap_or(allowed);
            if remaining <= 0 {
                once(&mut saturated, &deck);
                once(&mut held, &deck);
                continue;
            }
            kept.push(waiting);
            left.insert(deck.clone(), remaining - 1);
            if remaining - 1 <= 0 {
                once(&mut saturated, &deck);
            }
        }
        if kept.len() >= room_left || held.is_empty() || pool_size < room_left {
            let mut more = held.clone();
            let just_filled: Vec<String> = saturated.into_iter().filter(|deck| !held.contains(deck)).collect();
            if !just_filled.is_empty() {
                let have = fresh_counts(ctx, me, &just_filled).await?;
                for deck in &just_filled {
                    let served = base.iter().chain(&kept).filter(|w| &w.card.deck_id == deck).count() as i64;
                    if have.get(deck).is_some_and(|count| *count > served) {
                        once(&mut more, deck);
                    }
                }
            }
            for deck in &excluded {
                once(&mut more, deck);
            }
            base.extend(kept);
            let more = more
                .into_iter()
                .map(|deck_id| More { deck_title: titles.get(&deck_id).cloned().unwrap_or_default(), deck_id })
                .collect();
            return Ok((base, more));
        }
        base.extend(kept.into_iter().filter(|w| held.contains(&w.card.deck_id)));
        excluded.extend(held);
        pool = fresh(ctx, me, folder, &excluded, room - base.len()).await?;
    }
}

struct Session {
    after: Option<String>,
    folder: Option<String>,
    tz: Option<String>,
}

/// `[A-Za-z0-9_-]`.
fn is_word(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

impl Input for Session {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let after = given.query.text("after", 0..=64)?.map(str::to_owned);
        let folder = given.query.text("folder", 1..=64)?.map(str::to_owned);
        if after.as_deref().is_some_and(|after| after.is_empty() || !is_word(after))
            || folder.as_deref().is_some_and(|folder| !is_word(folder))
        {
            return Err(Invalid::Query);
        }
        Ok(Session { after, folder, tz: given.query.text("tz", 1..=64)?.map(str::to_owned) })
    }
}

/// `decodeCursor`: a time in base 36. One past the year 9999 is left to Node.
fn decode(after: Option<&str>) -> Result<Option<At>, Fail> {
    let Some(after) = after.filter(|after| after.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())) else {
        return Ok(None);
    };
    match i64::from_str_radix(after, 36) {
        Ok(ms) if ms > 253_402_300_799_999 => Err(Fail::Node),
        Ok(ms) => Ok((ms > 0).then_some(At(ms))),
        Err(_) => Err(Fail::Node),
    }
}

fn base36(mut n: i64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n <= 0 {
            break;
        }
    }
    digits.iter().rev().collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Batch {
    cards: Vec<Queued>,
    next: Option<String>,
    includes_new: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    learn_more: Vec<More>,
}

async fn queue(ctx: Ctx, asked: Session) -> Result<Json<Batch>, Fail> {
    let me = ctx.me()?.id.clone();
    let folder = asked.folder.as_deref();
    if let Some(folder) = folder {
        let sql = r#"select 1 from deck_folder where id = $1 and "userId" = $2"#;
        if ctx.db.one("deckFolder.owns", sql, &[&folder.to_owned(), &me]).await?.is_none() {
            return Err(Reply::error(404, "Not found").into());
        }
    }
    let now = At::now();
    let after = decode(asked.after.as_deref())?;
    let mut batch = scheduled(&ctx, &me, folder, (now, after, None)).await?;
    let overflow = batch.len() > SESSION_MAX;
    if overflow {
        let beyond = batch[SESSION_MAX].due;
        batch.truncate(SESSION_MAX);
        // A batch never ends inside a run of cards that share one time: the next starts strictly after it.
        let last = batch[SESSION_MAX - 1].due;
        if beyond == last {
            match batch.iter().position(|w| w.due == last) {
                Some(cut) if cut > 0 => batch.truncate(cut),
                _ => batch = scheduled(&ctx, &me, folder, (now, None, Some(batch[0].due))).await?,
            }
        }
    }
    let last = batch.last().map(|w| w.due);
    let mut cards: Vec<Queued> = batch.into_iter().map(|w| w.card).collect();
    if let (true, Some(last)) = (overflow, last) {
        return Ok(Json(Batch { cards, next: Some(base36(last.0)), includes_new: false, learn_more: Vec::new() }));
    }
    let room = NEW_PER_SESSION.min(SESSION_MAX.saturating_sub(cards.len()));
    let mut includes_new = false;
    let mut learn_more = Vec::new();
    if room > 0 {
        let mut new = fresh(&ctx, &me, folder, &[], room).await?;
        if new.iter().any(|w| w.per_day.is_some()) {
            let zone = read_zone(&ctx, asked.tz.as_deref()).await?;
            (new, learn_more) = apply_pace(&ctx, &me, folder, new, room, &zone, now).await?;
        }
        includes_new = !new.is_empty();
        cards.extend(new.into_iter().map(|w| w.card));
    }
    Ok(Json(Batch { cards, next: None, includes_new, learn_more }))
}

// ── One deck's due cards ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Due {
    id: String,
    front: String,
    back: String,
    kind: &'static str,
    cloze_index: Option<i32>,
    source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occlusion_review: Option<Asking>,
}

#[derive(Serialize)]
struct DueCards {
    due: Vec<Due>,
}

async fn deck_queue(ctx: Ctx, (): ()) -> Result<Json<DueCards>, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let not_found = || -> Fail { Reply::error(404, "Not found").into() };
    let sql = r#"select "userId", "isPublic" from flashcard_deck where id = $1"#;
    let deck = ctx.db.one("flashcardDeck.byId", sql, &[&id]).await?.ok_or_else(not_found)?;
    let (owner, public): (String, bool) = (deck.try_get(0)?, deck.try_get(1)?);
    if !super::study::can_read(&ctx, &me, &id, &owner, public).await? {
        return Err(not_found());
    }
    let sql = format!(
        r#"select c.id, c.front, c.back, c.kind, c."clozeIndex", c."sourceId", s.occlusion, s.back, {}, {}
            from flashcard c left join flashcard s on s.id = c."sourceId"
            left join flashcard_review r on r."cardId" = c.id and r."userId" = $2
            where c."deckId" = $1 and {REVIEWABLE} and (r.id is null or (r."suspendedAt" is null and r."dueAt" <= $3))
            order by c.position asc, c."sourceId" asc nulls first, c."clozeIndex" asc limit 50"#,
        side_columns("c"),
        side_columns("s")
    );
    let args: [&dyn Arg; 3] = [&id, &me, &At::now()];
    let rows = ctx.db.all("flashcard.dueInDeck", &sql, &args).await?;
    let own = owner == me;
    let due = rows.iter().map(|row| {
        let kind: String = row.try_get(3)?;
        let cloze: Option<i32> = row.try_get(4)?;
        let source_id: Option<String> = row.try_get(5)?;
        let asked = match kind.as_str() {
            "occlusion" if source_id.is_some() => {
                let masks: Option<Any> = row.try_get(6)?;
                let back: Option<String> = row.try_get(7)?;
                masks.and_then(|masks| asking(&masks, back.as_deref(), cloze))
            }
            _ => None,
        };
        let sides = Sides::shown(
            Sides::read(row, 8)?,
            Sides::read(row, 8 + SIDE_WIDTH)?,
            &kind,
            source_id.is_some(),
            cloze,
        );
        let Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] } = sides;
        Ok(Due {
            id: row.try_get(0)?,
            front: row.try_get(1)?,
            back: row.try_get(2)?,
            kind: card_kind(&kind),
            cloze_index: cloze,
            source_id,
            front_image,
            back_image,
            front_sound: front_sound.filter(|_| own),
            back_sound: back_sound.filter(|_| own),
            occlusion_review: asked,
        })
    });
    Ok(Json(DueCards { due: due.collect::<Result<_, Fail>>()? }))
}
