//! The deck list, a deck's page, the marketplace, a deck's settings, the order of its cards and copying one
//! (`lib/study.server.ts`, `deck-editor.server.ts`). Adding, editing and removing cards claims and removes pictures and
//! sounds from storage, and creating a deck may ask a model for cards: those stay Node's.

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio_postgres::Row;

use super::review::{self, Picture, SIDE_WIDTH, Sides};
use super::study::Folder;
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, boolean, object, text};
use crate::visible;

const DECK_INVITE_MS: i64 = 14 * DAY;
const MOST_DECKS: i64 = 200;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/study/decks", list).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::GET, "/api/study/decks/$id", detail).for_whom(Who::Anybody),
        endpoint(Method::PATCH, "/api/study/decks/$id", change).limit(WRITE),
        endpoint(Method::PUT, "/api/study/decks/$id/order", order).limit(WRITE),
        endpoint(Method::GET, "/api/study/marketplace", marketplace).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/study/decks/$id/clone", clone).limit(Limit::new("deck-clone", 20.0, 60_000)),
    ]
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

const DONE: Json<Success> = Json(Success { success: true });

/// How a member is named in a deck: the name they chose, else their account's, else their handle.
pub const NAME: &str = r#"coalesce(up."displayName", u.name, u.handle, '')"#;
pub const NAMED: &str = r#""user" u left join user_profile up on up."userId" = u.id"#;

#[derive(Clone, Serialize)]
pub struct Named {
    pub name: String,
    pub handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    deck_id: String,
    title: String,
    owner: Named,
    expires_at: At,
}

/// `listInvitations`, and `invitationTo` with a deck.
async fn invitations(ctx: &Ctx, me: &str, deck: Option<&str>) -> Result<Vec<Invitation>, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select i."deckId", d.title, {NAME}, u.handle, i."createdAt" from deck_editor i
            join flashcard_deck d on d.id = i."deckId" join {NAMED} on u.id = d."userId""#
    ));
    let (who, cutoff) = (sql.arg(me.to_owned()), sql.arg(At::now().plus(-DECK_INVITE_MS)));
    sql.push(&format!(r#" where i."userId" = {who} and i.status = 'pending' and i."createdAt" >= {cutoff}"#));
    if let Some(deck) = deck {
        let deck = sql.arg(deck.to_owned());
        sql.push(&format!(r#" and i."deckId" = {deck}"#));
    }
    sql.push(r#" order by i."createdAt" desc, i."deckId" asc limit 50"#);
    let rows = sql.all(&ctx.db, "deckEditor.invitations").await?;
    let invitation = |row: &Row| {
        Ok(Invitation {
            deck_id: row.try_get(0)?,
            title: row.try_get(1)?,
            owner: Named { name: row.try_get(2)?, handle: row.try_get(3)? },
            expires_at: row.try_get::<_, At>(4)?.plus(DECK_INVITE_MS),
        })
    };
    rows.iter().map(invitation).collect()
}

/// `editorCounts`.
async fn editor_counts(ctx: &Ctx, decks: &[String]) -> Result<HashMap<String, i64>, Fail> {
    if decks.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = r#"select "deckId", count(*) from deck_editor where "deckId" = any($1) and status = 'accepted'
        group by "deckId""#;
    let rows = ctx.db.all("deckEditor.counts", sql, &[&decks.to_vec()]).await?;
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

// ── The list ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    id: String,
    title: String,
    description: Option<String>,
    is_public: bool,
    card_count: i32,
    folder_id: Option<String>,
    due_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shared {
    id: String,
    title: String,
    description: Option<String>,
    card_count: i32,
    due_count: i64,
    owner: Named,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Popular {
    id: String,
    title: String,
    description: Option<String>,
    card_count: i32,
    user: Author,
    editor_count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decks {
    mine: Vec<Mine>,
    shared: Vec<Shared>,
    invitations: Vec<Invitation>,
    popular: Vec<Popular>,
    folders: Vec<Folder>,
    signed_in: bool,
    review_all_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    paced: Option<bool>,
}

struct Tz(Option<String>);

impl Input for Tz {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Tz(given.query.text("tz", 1..=64)?.map(str::to_owned)))
    }
}

async fn list(ctx: Ctx, Tz(tz): Tz) -> Result<Json<Decks>, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let now = At::now();

    let mut sql = Sql::new(
        r#"select d.id, d.title, d.description, d."cardCount", u.name, u.handle from flashcard_deck d
            join "user" u on u.id = d."userId" where d."isPublic""#,
    );
    if let Some(me) = &me {
        let (who, at) = (sql.arg(me.clone()), sql.arg(now));
        sql.push(&format!(r#" and d."userId" <> {who} and not {}"#, review::edits(&who, &at)));
    }
    sql.push(r#" order by d."updatedAt" desc, d.id asc limit 30"#);
    let popular = sql.all(&ctx.db, "flashcardDeck.popular").await?;
    let ids = popular.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let counts = editor_counts(&ctx, &ids).await?;
    let popular = popular
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            Ok(Popular {
                editor_count: counts.get(&id).copied().unwrap_or(0),
                title: row.try_get(1)?,
                description: row.try_get(2)?,
                card_count: row.try_get(3)?,
                user: Author { name: row.try_get(4)?, handle: row.try_get(5)? },
                id,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;

    let Some(me) = me else {
        return Ok(Json(Decks {
            mine: Vec::new(),
            shared: Vec::new(),
            invitations: Vec::new(),
            popular,
            folders: Vec::new(),
            signed_in: false,
            review_all_count: 0,
            paced: None,
        }));
    };
    let mine_sql = r#"select id, title, description, "isPublic", "cardCount", "folderId", "newPerDay"
        from flashcard_deck where "userId" = $1 order by "updatedAt" desc"#;
    let shared_sql = format!(
        r#"select d.id, d.title, d.description, d."cardCount", {NAME}, u.handle from flashcard_deck d
            join {NAMED} on u.id = d."userId" where d."userId" <> $1 and {}
            order by d."updatedAt" desc, d.id asc limit 200"#,
        review::edits("$1", "$2")
    );
    let args: [&dyn Arg; 2] = [&me, &now];
    let (own, shared, folders, invitations, due, review_all_count) = tokio::try_join!(
        ctx.db.all("flashcardDeck.mine", mine_sql, &args[..1]),
        ctx.db.all("flashcardDeck.shared", &shared_sql, &args),
        super::study::folders_of(&ctx, &me),
        invitations(&ctx, &me, None),
        review::due_by_deck(&ctx, &me, now, tz.as_deref()),
        review::review_all_count(&ctx, &me, now, tz.as_deref()),
    )?;
    let mut paced = false;
    let mine = own
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            paced |= row.try_get::<_, Option<i32>>(6)?.is_some();
            Ok(Mine {
                due_count: due.get(&id).copied().unwrap_or(0),
                title: row.try_get(1)?,
                description: row.try_get(2)?,
                is_public: row.try_get(3)?,
                card_count: row.try_get(4)?,
                folder_id: row.try_get(5)?,
                id,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let shared = shared
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            Ok(Shared {
                due_count: due.get(&id).copied().unwrap_or(0),
                title: row.try_get(1)?,
                description: row.try_get(2)?,
                card_count: row.try_get(3)?,
                owner: Named { name: row.try_get(4)?, handle: row.try_get(5)? },
                id,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(Json(Decks {
        mine,
        shared,
        invitations,
        popular,
        folders,
        signed_in: true,
        review_all_count,
        paced: paced.then_some(true),
    }))
}

// ── One deck's page ──

#[derive(Serialize)]
pub struct Rating {
    pub count: i64,
    pub average: Option<f64>,
}

/// `ratingDisplay`.
pub fn rating(sum: i32, count: i32) -> Rating {
    let n = i64::from(count.max(0));
    let average = (n >= 3).then(|| (f64::from(sum) / n as f64 * 10.0 + 0.5).floor() / 10.0);
    Rating { count: n, average }
}

#[derive(Serialize)]
struct Byline {
    owner: Named,
    editors: i64,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Head {
    id: String,
    title: String,
    description: Option<String>,
    is_public: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    removed_by_moderator: Option<bool>,
    is_owner: bool,
    role: Option<&'static str>,
    card_count: i32,
    is_copy: bool,
    notify_updates: bool,
    accepts_suggestions: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_lang: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_lang: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    folder_id: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rating: Option<Rating>,
    #[serde(skip_serializing_if = "Option::is_none")]
    copy_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    byline: Option<Byline>,
}

#[derive(Serialize)]
struct Updates {
    state: &'static str,
    changed: i32,
    added: i32,
    removed: i32,
    conflicts: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SuggestAt {
    deck_id: String,
    card_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeckCard {
    id: String,
    front: String,
    back: String,
    kind: &'static str,
    cloze_index: Option<i32>,
    source_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suspended: Option<Option<&'static str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_sound: Option<review::Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_sound: Option<review::Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occlusion: Option<Option<review::Occlusion>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    suggest_target: Option<SuggestAt>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    deck: Head,
    #[serde(skip_serializing_if = "Option::is_none")]
    invitation: Option<Invitation>,
    updates: Option<Updates>,
    cards: Vec<DeckCard>,
    review_count: usize,
    row_count: usize,
    due_count: usize,
    suspended_count: usize,
    signed_in: bool,
}

/// `deckRole`: the owner, an accepted editor with no block either way and no ban, or nobody.
pub async fn role(ctx: &Ctx, me: &str, deck: &str) -> Result<Option<&'static str>, Fail> {
    let sql = r#"select "userId" from flashcard_deck where id = $1"#;
    let Some(row) = ctx.db.one("flashcardDeck.owner", sql, &[&deck.to_owned()]).await? else { return Ok(None) };
    let owner: String = row.try_get(0)?;
    if owner == me {
        return Ok(Some("owner"));
    }
    Ok(super::study::can_read(ctx, me, deck, &owner, false).await?.then_some("editor"))
}

/// What the line about the original says (`deckUpdatesSummary`). A real comparison of the two decks is left to Node.
async fn updates(ctx: &Ctx, me: &str, source: &str, synced: Option<At>) -> Result<Option<Updates>, Fail> {
    let gone = || Updates { state: "unavailable", changed: 0, added: 0, removed: 0, conflicts: 0 };
    let sql = r#"select d."isPublic", d."userId", d."cardsChangedAt", u."bannedUntil" from flashcard_deck d
        join "user" u on u.id = d."userId" where d.id = $1"#;
    let Some(row) = ctx.db.one("flashcardDeck.source", sql, &[&source.to_owned()]).await? else {
        return Ok(Some(gone()));
    };
    let (public, owner, changed): (bool, String, Option<At>) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let banned: Option<At> = row.try_get(3)?;
    if !public
        || banned.is_some_and(|until| until > At::now())
        || visible::blocked(&ctx.app, Some(me)).await?.contains(&owner)
    {
        return Ok(Some(gone()));
    }
    match (changed, synced) {
        (Some(changed), Some(synced)) if changed <= synced => Ok(None),
        _ => Err(Fail::Node),
    }
}

async fn detail(ctx: Ctx, (): ()) -> Result<Json<Detail>, Fail> {
    let id = ctx.param("id").to_owned();
    let me = ctx.member().map(|user| user.id.clone());
    let role = match &me {
        Some(me) => role(&ctx, me, &id).await?,
        None => None,
    };
    let invitation = match (&me, role) {
        (Some(me), None) => invitations(&ctx, me, Some(&id)).await?.pop(),
        _ => None,
    };
    let sql = r#"select d.title, d.description, d."isPublic", d."moderatedAt" is not null, d."userId", d."cardCount",
            d."clonedFromId", d."notifyUpdates", d."folderId", d."acceptsSuggestions", d."frontLang", d."backLang",
            d."ratingSum", d."ratingCount", d."copyCount", d."sourceSyncedAt",
            coalesce(up."displayName", u.name, u.handle, ''), u.handle
        from flashcard_deck d join "user" u on u.id = d."userId" left join user_profile up on up."userId" = u.id
        where d.id = $1"#;
    let deck = ctx.db.one("flashcardDeck.detail", sql, &[&id]).await?.ok_or_else(not_found)?;
    let (title, public, moderated): (String, bool, bool) = (deck.try_get(0)?, deck.try_get(2)?, deck.try_get(3)?);
    if moderated && role.is_none() {
        return Err(not_found());
    }
    if !public && role.is_none() {
        let invitation = invitation.ok_or_else(not_found)?;
        return Ok(Json(Detail {
            deck: Head {
                id: invitation.deck_id.clone(),
                title: invitation.title.clone(),
                notify_updates: true,
                ..Head::default()
            },
            invitation: Some(invitation),
            updates: None,
            cards: Vec::new(),
            review_count: 0,
            row_count: 0,
            due_count: 0,
            suspended_count: 0,
            signed_in: true,
        }));
    }
    let owner: String = deck.try_get(4)?;
    let source: Option<String> = deck.try_get(6)?;
    let (notify, suggests): (bool, bool) = (deck.try_get(7)?, deck.try_get(9)?);
    let is_owner = role == Some("owner");

    let sql = format!(
        r#"select c.id, c.front, c.back, c.kind, c."sourceId", c."clozeIndex", c.occlusion, c."originCardId",
            r."dueAt", r."suspendedAt" is not null, r."suspendReason", h."userId", {}
            from flashcard c left join flashcard_review r on r."cardId" = c.id and r."userId" = $2
            left join highlight_card_link l on l."cardId" = c.id left join reading_highlight h on h.id = l."highlightId"
            where c."deckId" = $1 order by c.position asc, c."sourceId" asc nulls first, c."clozeIndex" asc"#,
        review::side_columns("c")
    );
    let viewer = me.clone().unwrap_or_default();
    let rows = ctx.db.all("flashcard.ofDeck", &sql, &[&id, &viewer]).await?;
    const SIDES: usize = 12;
    debug_assert!(rows.first().is_none_or(|row| row.len() == SIDES + SIDE_WIDTH));

    let now = At::now();
    let (mut review_count, mut due_count) = (0, 0);
    // The viewer's suspensions, and what an authored note shows of a generated card's.
    let mut suspended: HashMap<String, &'static str> = HashMap::new();
    let mut by_source: HashMap<String, &'static str> = HashMap::new();
    for row in &rows {
        // A highlight's title and address come from the reading library.
        if is_owner && row.try_get::<_, Option<&str>>(11)? == Some(owner.as_str()) {
            return Err(Fail::Node);
        }
        let kind: &str = row.try_get(3)?;
        let source_id: Option<&str> = row.try_get(4)?;
        if matches!(kind, "cloze" | "occlusion") && source_id.is_none() {
            continue;
        }
        review_count += 1;
        if me.is_none() {
            continue;
        }
        if row.try_get::<_, Option<bool>>(9)? == Some(true) {
            let reason = if row.try_get::<_, Option<&str>>(10)? == Some("leech") { "leech" } else { "manual" };
            suspended.insert(row.try_get(0)?, reason);
            if let Some(source_id) = source_id {
                by_source.entry(source_id.to_owned()).or_insert(reason);
            }
        } else if row.try_get::<_, Option<At>>(8)?.is_none_or(|due| due <= now) {
            due_count += 1;
        }
    }

    // "Suggest a fix": a reader of a public deck that takes suggestions, or the holder of a copy of one that does.
    let mut suggest: Option<String> = None;
    if me.is_some() && role.is_none() && public && suggests {
        suggest = Some(id.clone());
    }
    if let (Some(me), true, Some(source)) = (&me, is_owner, &source) {
        let sql = r#"select "userId", "acceptsSuggestions" from flashcard_deck where id = $1"#;
        if let Some(origin) = ctx.db.one("flashcardDeck.origin", sql, &[source]).await?
            && origin.try_get::<_, String>(0)? != *me
            && origin.try_get(1)?
        {
            suggest = Some(source.clone());
        }
    }

    let mut cards = Vec::new();
    for row in &rows {
        if row.try_get::<_, Option<&str>>(4)?.is_some() {
            continue;
        }
        let card: String = row.try_get(0)?;
        let stored: &str = row.try_get(3)?;
        let sides = Sides::read(row, SIDES)?;
        let Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] } = sides;
        let target = suggest.as_ref().filter(|_| matches!(stored, "basic" | "reversible" | "cloze"));
        let suggest_target = match target {
            Some(deck) if *deck == id => Some(SuggestAt { deck_id: deck.clone(), card_id: card.clone() }),
            Some(deck) => row
                .try_get::<_, Option<String>>(7)?
                .filter(|origin| !origin.is_empty())
                .map(|card_id| SuggestAt { deck_id: deck.clone(), card_id }),
            None => None,
        };
        cards.push(DeckCard {
            front: row.try_get(1)?,
            back: row.try_get(2)?,
            kind: review::card_kind(stored),
            cloze_index: None,
            source_id: None,
            suspended: me.is_some().then(|| suspended.get(&card).or_else(|| by_source.get(&card)).copied()),
            front_image,
            back_image,
            front_sound: front_sound.filter(|_| is_owner),
            back_sound: back_sound.filter(|_| is_owner),
            occlusion: match stored {
                "occlusion" => Some(row.try_get::<_, Option<Any>>(6)?.as_ref().and_then(review::occlusion)),
                _ => None,
            },
            suggest_target,
            id: card,
        });
    }

    let byline = match public && !is_owner {
        true => Some(Byline {
            owner: Named { name: deck.try_get(16)?, handle: deck.try_get(17)? },
            editors: editor_counts(&ctx, std::slice::from_ref(&id)).await?.get(&id).copied().unwrap_or(0),
        }),
        false => None,
    };
    let updates = match (&me, is_owner && notify, &source) {
        (Some(me), true, Some(source)) => updates(&ctx, me, source, deck.try_get(15)?).await?,
        _ => None,
    };
    let shown = public && !moderated;
    let card_count = rows.len();
    Ok(Json(Detail {
        deck: Head {
            id,
            title,
            description: deck.try_get(1)?,
            is_public: public,
            removed_by_moderator: (moderated && role.is_some()).then_some(true),
            is_owner,
            role,
            card_count: deck.try_get(5)?,
            is_copy: source.is_some(),
            notify_updates: if is_owner { notify } else { true },
            accepts_suggestions: suggests,
            front_lang: Some(review::language(deck.try_get(10)?)),
            back_lang: Some(review::language(deck.try_get(11)?)),
            folder_id: match is_owner {
                true => Some(deck.try_get(8)?),
                false => None,
            },
            rating: match shown {
                true => Some(rating(deck.try_get(12)?, deck.try_get(13)?)),
                false => None,
            },
            copy_count: match shown {
                true => Some(deck.try_get(14)?),
                false => None,
            },
            byline,
        },
        invitation,
        updates,
        cards,
        review_count,
        row_count: card_count,
        due_count,
        suspended_count: suspended.len(),
        signed_in: me.is_some(),
    }))
}

// ── The marketplace ──

#[derive(Serialize)]
struct Seller {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Preview {
    front: String,
    image: Picture,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    title: String,
    description: Option<String>,
    card_count: i32,
    user: Seller,
    is_own: bool,
    already_cloned: bool,
    editor_count: i64,
    rating: Rating,
    copy_count: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<Preview>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    signed_in: bool,
    decks: Vec<Listed>,
}

struct Browse {
    q: Option<String>,
    sort: Option<&'static str>,
}

impl Input for Browse {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let q = given.query.text("q", 0..=100)?;
        let q = q.map(js::trim).filter(|q| !q.is_empty()).map(str::to_owned);
        Ok(Browse { q, sort: given.query.one_of("sort", &["cards", "rated", "copied"])? })
    }
}

async fn marketplace(ctx: Ctx, asked: Browse) -> Result<Json<Market>, Fail> {
    let me = ctx.member().map(|user| user.id.clone());
    let mut sql = Sql::new(
        r#"select d.id, d.title, d.description, d."cardCount", d."ratingSum", d."ratingCount", d."copyCount",
            d."userId", u.name, u.handle, u.image from flashcard_deck d join "user" u on u.id = d."userId"
            where d."isPublic" and d."moderatedAt" is null and d."cardCount" > 0"#,
    );
    if let Some(q) = &asked.q {
        // "Best rated" escapes the wildcards of the search; the other orders let them stand, as Node's two queries do.
        let pattern = match asked.sort {
            Some("rated") => {
                let mut escaped = String::new();
                for c in q.chars() {
                    if matches!(c, '\\' | '%' | '_') {
                        escaped.push('\\');
                    }
                    escaped.push(c);
                }
                format!("%{escaped}%")
            }
            _ => format!("%{q}%"),
        };
        let pattern = sql.arg(pattern);
        sql.push(&format!(" and (d.title ilike {pattern} or d.description ilike {pattern})"));
    }
    sql.push(match asked.sort {
        Some("rated") => {
            r#" order by (17.5::float8 + d."ratingSum") / (5::float8 + d."ratingCount") desc, d."cardCount" desc,
                d."updatedAt" desc, d.id asc limit 60"#
        }
        Some("copied") => r#" order by d."copyCount" desc, d."cardCount" desc, d."updatedAt" desc, d.id asc limit 60"#,
        _ => r#" order by d."cardCount" desc, d."updatedAt" desc, d.id asc limit 60"#,
    });
    let found = sql.all(&ctx.db, "flashcardDeck.marketplace").await?;
    let ids = found.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;

    let mut cloned: HashSet<String> = HashSet::new();
    if let Some(me) = &me {
        let sql = r#"select "clonedFromId" from flashcard_deck where "userId" = $1 and "clonedFromId" = any($2)"#;
        for row in ctx.db.all("flashcardDeck.cloned", sql, &[me, &ids]).await? {
            cloned.extend(row.try_get::<_, Option<String>>(0)?);
        }
    }
    let counts = editor_counts(&ctx, &ids).await?;
    let mut previews: HashMap<String, Preview> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select distinct on ("deckId") "deckId", front, "frontImageUrl", "frontImageAlt", "backImageUrl",
            "backImageAlt" from flashcard where "deckId" = any($1) and "sourceId" is null
              and ("frontImageUrl" is not null or "backImageUrl" is not null)
            order by "deckId" asc, position asc"#;
        for row in ctx.db.all("flashcard.previews", sql, &[&ids]).await? {
            let image = |at: usize| -> Result<Option<Picture>, Fail> {
                let url: Option<String> = row.try_get(at)?;
                let alt: Option<String> = row.try_get(at + 1)?;
                Ok(url.filter(|url| !url.is_empty()).map(|url| Picture { url, alt: alt.unwrap_or_default() }))
            };
            let Some(image) = image(2)?.or(image(4)?) else { continue };
            previews.insert(row.try_get(0)?, Preview { front: row.try_get(1)?, image });
        }
    }
    let decks = found
        .iter()
        .map(|row| {
            let id: String = row.try_get(0)?;
            let owner: String = row.try_get(7)?;
            Ok(Listed {
                title: row.try_get(1)?,
                description: row.try_get(2)?,
                card_count: row.try_get(3)?,
                user: Seller { name: row.try_get(8)?, handle: row.try_get(9)?, image: row.try_get(10)? },
                is_own: me.as_deref() == Some(owner.as_str()),
                already_cloned: cloned.contains(&id),
                editor_count: counts.get(&id).copied().unwrap_or(0),
                rating: rating(row.try_get(4)?, row.try_get(5)?),
                copy_count: row.try_get(6)?,
                preview: previews.remove(&id),
                id,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Json(Market { signed_in: me.is_some(), decks }))
}

// ── A deck's settings ──

struct Settings {
    title: Option<String>,
    description: Option<String>,
    is_public: Option<bool>,
    notify: Option<bool>,
    suggests: Option<bool>,
    front_lang: Option<Option<String>>,
    back_lang: Option<Option<String>>,
}

fn deck_language(value: &Any) -> Result<String, No> {
    value.as_str().filter(|tag| review::is_language(tag)).map(str::to_owned).ok_or(No)
}

impl Input for Settings {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let trimmed = |least: usize, most: usize| {
            move |value: &Any| {
                value
                    .as_str()
                    .map(js::trim)
                    .filter(|text| (least..=most).contains(&js::points(text)))
                    .map(str::to_owned)
                    .ok_or(No)
            }
        };
        let settings = Settings {
            title: fields.maybe("title", trimmed(1, 100))?,
            description: fields.maybe("description", trimmed(0, 500))?,
            is_public: fields.maybe("isPublic", boolean)?,
            notify: fields.maybe("notifyUpdates", boolean)?,
            suggests: fields.maybe("acceptsSuggestions", boolean)?,
            front_lang: fields.nullable("frontLang", deck_language)?,
            back_lang: fields.nullable("backLang", deck_language)?,
        };
        let empty = settings.title.is_none()
            && settings.description.is_none()
            && settings.is_public.is_none()
            && settings.notify.is_none()
            && settings.suggests.is_none()
            && settings.front_lang.is_none()
            && settings.back_lang.is_none();
        if empty { Err(Invalid::Body) } else { Ok(settings) }
    }
}

async fn change(ctx: Ctx, settings: Settings) -> Result<Json<Success>, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let wants_public = settings.is_public == Some(true);
    let mut sql = Sql::new(r#"update flashcard_deck set "updatedAt" = "#);
    let now = sql.arg(At::now());
    sql.push(&now);
    let set = |sql: &mut Sql, column: &str, place: String| {
        sql.push(&format!(r#", "{column}" = {place}"#));
    };
    if let Some(title) = settings.title {
        let place = sql.arg(title);
        set(&mut sql, "title", place);
    }
    if let Some(description) = settings.description {
        let place = sql.arg(Some(description).filter(|text| !text.is_empty()));
        set(&mut sql, "description", place);
    }
    for (column, value) in [
        ("isPublic", settings.is_public),
        ("notifyUpdates", settings.notify),
        ("acceptsSuggestions", settings.suggests),
    ] {
        if let Some(value) = value {
            let place = sql.arg(value);
            set(&mut sql, column, place);
        }
    }
    for (column, value) in [("frontLang", settings.front_lang), ("backLang", settings.back_lang)] {
        if let Some(value) = value {
            let place = sql.arg(value);
            set(&mut sql, column, place);
        }
    }
    let (deck, who) = (sql.arg(id.clone()), sql.arg(me.clone()));
    sql.push(&format!(r#" where id = {deck} and "userId" = {who}"#));
    if wants_public {
        sql.push(r#" and "moderatedAt" is null"#);
    }
    sql.push(" returning id");
    if !sql.all(&ctx.db, "flashcardDeck.update").await?.is_empty() {
        return Ok(DONE);
    }
    if wants_public {
        let sql = r#"select 1 from flashcard_deck where id = $1 and "userId" = $2 and "moderatedAt" is not null"#;
        if ctx.db.one("flashcardDeck.removed", sql, &[&id, &me]).await?.is_some() {
            let text = "A moderator removed this, so it cannot be made public again";
            return Err(Reply::code(409, "CONTENT_REMOVED_BY_MODERATOR", text).into());
        }
    }
    Err(not_found())
}

struct Order(Vec<String>);

impl Input for Order {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let card = |value| text(1..=64)(value).map(str::to_owned);
        Ok(Order(object(given.body)?.must("cardIds", array(0..=2000, card))?))
    }
}

/// `deckRole` inside a transaction.
async fn role_in(tx: &Tx, me: &str, deck: &str) -> Result<bool, Fail> {
    let sql = r#"select 1 from flashcard_deck d where d.id = $1 and (d."userId" = $2 or
        exists (select 1 from deck_editor e where e."deckId" = d.id and e."userId" = $2 and e.status = 'accepted'
          and not exists (select 1 from user_block b where (b."blockerId" = $2 and b."blockedId" = d."userId")
              or (b."blockerId" = d."userId" and b."blockedId" = $2))
          and not exists (select 1 from "user" u where u.id = $2 and u."bannedUntil" > $3)))"#;
    let args: [&dyn Arg; 3] = [&deck.to_owned(), &me.to_owned(), &At::now()];
    Ok(tx.one("deckEditor.roleIn", sql, &args).await?.is_some())
}

async fn order(ctx: Ctx, Order(cards): Order) -> Result<Json<Success>, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let tx = ctx.db.begin().await?;
    if !role_in(&tx, &me, &id).await? {
        return Err(not_found());
    }
    let sql = r#"select id, position from flashcard where "deckId" = $1 and "sourceId" is null"#;
    let mut current: HashMap<String, i32> = HashMap::new();
    for row in tx.all("flashcard.positions", sql, &[&id]).await? {
        current.insert(row.try_get(0)?, row.try_get(1)?);
    }
    let unique: HashSet<&String> = cards.iter().collect();
    if unique.len() != cards.len() || cards.len() != current.len() || !cards.iter().all(|id| current.contains_key(id)) {
        return Err(Reply::error(400, "Cards do not match the deck").into());
    }
    // Only the cards whose slot changed are written.
    for (position, card) in cards.iter().enumerate() {
        let position = position as i32;
        if current.get(card) != Some(&position) {
            let sql = r#"update flashcard set position = $1 where id = $2 or "sourceId" = $2"#;
            tx.all("flashcard.move", sql, &[&position, card]).await?;
        }
    }
    tx.commit().await?;
    Ok(DONE)
}

// ── Copying a deck ──

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Cloned {
    success: bool,
    id: String,
    already_owned: bool,
}

/// The distinct deletion indices of a cloze text with the answers of each, ascending (`parseCloze`). None when it does
/// not parse.
fn deletions(text: &str) -> Option<Vec<(i32, Vec<String>)>> {
    /// Where the body of a `{{cN::` at the start of `text` begins, and N.
    fn open(text: &str) -> Option<(usize, &str)> {
        let rest = text.strip_prefix("{{c")?;
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || !rest[digits..].starts_with("::") {
            return None;
        }
        Some((3 + digits + 2, &rest[..digits]))
    }
    let mut found: Vec<(i32, Vec<String>)> = Vec::new();
    let mut at = 0;
    while at < text.len() {
        if let Some((start, digits)) = open(&text[at..]) {
            let from = at + start;
            let close = from + text[from..].find("}}")?;
            let body = &text[from..close];
            if body.match_indices("{{c").any(|(at, _)| open(&body[at..]).is_some()) {
                return None;
            }
            let index: i32 = digits.parse().ok().filter(|n| (1..=999).contains(n))?;
            let answer = js::trim(body.split("::").next().unwrap_or(""));
            if answer.is_empty() {
                return None;
            }
            match found.iter_mut().find(|(known, _)| *known == index) {
                Some((_, answers)) => answers.push(answer.to_owned()),
                None => found.push((index, vec![answer.to_owned()])),
            }
            at = close + 2;
            continue;
        }
        at += text[at..].chars().next().map_or(1, char::len_utf8);
    }
    if found.is_empty() || found.len() > 20 {
        return None;
    }
    found.sort_by_key(|(index, _)| *index);
    Some(found)
}

/// An authored card: what a copy takes and what its hash is of.
pub struct Source {
    pub id: String,
    pub kind: String,
    pub front: String,
    pub back: String,
}

/// A generated card: its kind, sides and index (`siblingsFor`).
fn siblings(card: &Source, masks: Option<&review::Occlusion>) -> Vec<(&'static str, String, String, Option<i32>)> {
    match card.kind.as_str() {
        "occlusion" => masks.map_or_else(Vec::new, |found| {
            let sibling =
                |mask: &review::Mask| ("occlusion", card.front.clone(), mask.label.clone(), Some(mask.id as i32));
            found.masks.iter().map(sibling).collect()
        }),
        "reversible" => vec![("reversible", card.back.clone(), card.front.clone(), None)],
        "cloze" => deletions(&card.front)
            .unwrap_or_default()
            .into_iter()
            .map(|(index, answers)| ("cloze", card.front.clone(), answers.join(", "), Some(index)))
            .collect(),
        _ => Vec::new(),
    }
}

/// `cardHash`: of the JSON of the kind, the sides, the pictures when there are any, and the masks of an occlusion card.
pub fn hash(card: &Source, pictures: &[Option<String>; 4], masks: Option<&review::Occlusion>) -> Result<String, Fail> {
    let text = |value: &str| js::stringify(value);
    let mut parts = vec![text(&card.kind)?, text(&card.front)?, text(&card.back)?];
    if pictures[0].as_deref().is_some_and(|url| !url.is_empty())
        || pictures[2].as_deref().is_some_and(|url| !url.is_empty())
    {
        for picture in pictures {
            parts.push(js::stringify(picture)?);
        }
    }
    if card.kind == "occlusion" {
        parts.push(js::stringify(&masks)?);
    }
    let mut whole = vec![b'['];
    whole.extend(parts.join(&b','));
    whole.push(b']');
    Ok(Sha256::digest(&whole).iter().map(|byte| format!("{byte:02x}")).collect())
}

async fn clone(ctx: Ctx, (): ()) -> Result<Json<Cloned>, Fail> {
    let (me, source_id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let gone = || -> Fail { Reply::code(404, "STUDY_DECK_NOT_FOUND", "Deck not found").into() };
    let sql = r#"select "userId", "isPublic" and "moderatedAt" is null, title, description, "frontLang", "backLang"
        from flashcard_deck where id = $1"#;
    let source = ctx.db.one("flashcardDeck.toClone", sql, &[&source_id]).await?.ok_or_else(gone)?;
    if !source.try_get::<_, bool>(1)? {
        return Err(gone());
    }
    if source.try_get::<_, String>(0)? == me {
        return Err(Reply::code(400, "STUDY_DECK_OWN", "You already own this deck").into());
    }
    let owned = r#"select id from flashcard_deck where "userId" = $1 and "clonedFromId" = $2"#;
    if let Some(row) = ctx.db.one("flashcardDeck.existing", &format!("{owned} limit 1"), &[&me, &source_id]).await? {
        return Ok(Json(Cloned { success: true, id: row.try_get(0)?, already_owned: true }));
    }
    let count = r#"select count(*) from flashcard_deck where "userId" = $1"#;
    let count: i64 = match ctx.db.one("flashcardDeck.count", count, &[&me]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if count >= MOST_DECKS {
        return Err(Reply::code(400, "STUDY_DECK_LIMIT", "Too many decks").into());
    }

    let sql = r#"select id, kind, front, back from flashcard where "deckId" = $1 and "sourceId" is null
        order by position asc, "sourceId" asc nulls first, "clozeIndex" asc"#;
    let cards = ctx.db.all("flashcard.toClone", sql, &[&source_id]).await?;
    let cards = cards
        .iter()
        .map(|row| {
            Ok(Source { id: row.try_get(0)?, kind: row.try_get(1)?, front: row.try_get(2)?, back: row.try_get(3)? })
        })
        .collect::<Result<Vec<_>, Fail>>()?;

    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("deckRating.lock", lock, &[&format!("deck-ratings:{source_id}")]).await?;
    if let Some(row) = tx.one("flashcardDeck.existing", &format!("{owned} limit 1"), &[&me, &source_id]).await? {
        let id = row.try_get(0)?;
        tx.commit().await?;
        return Ok(Json(Cloned { success: true, id, already_owned: true }));
    }
    let deck = id::cuid();
    let title: String = source.try_get(2)?;
    let description: Option<String> = source.try_get(3)?;
    let (front_lang, back_lang): (Option<String>, Option<String>) = (source.try_get(4)?, source.try_get(5)?);
    let now = At::now();
    let sql = r#"insert into flashcard_deck (id, "userId", title, description, "frontLang", "backLang", "isPublic",
        "clonedFromId", "sourceSyncedAt", "cardCount", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, false, $7, $8, $9, $8)"#;
    let args: [&dyn Arg; 9] = [
        &deck,
        &me,
        &js::head(&title, 100).to_owned(),
        &description.as_deref().map(|text| js::head(text, 500).to_owned()),
        &front_lang,
        &back_lang,
        &source_id,
        &now,
        &(cards.len() as i32),
    ];
    tx.all("flashcardDeck.create", sql, &args).await?;
    if !cards.is_empty() {
        // The copy shares the author's picture objects: the addresses are locked first, then read again.
        let ids: Vec<String> = cards.iter().map(|card| card.id.clone()).collect();
        let sql = r#"select distinct url from (
            select "frontImageUrl" as url from flashcard where id = any($1)
            union all select "backImageUrl" from flashcard where id = any($1)) x
            where url is not null and url <> ''"#;
        let urls = tx.all("flashcard.pictureUrls", sql, &[&ids]).await?;
        let mut urls = urls.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
        urls.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        for url in urls {
            tx.all("cardImage.lock", lock, &[&format!("card-image:{url}")]).await?;
        }
        let sql = r#"select id, occlusion, "frontImageUrl", "frontImageAlt", "backImageUrl", "backImageAlt"
            from flashcard where id = any($1)"#;
        let mut live: HashMap<String, Row> = HashMap::new();
        for row in tx.all("flashcard.live", sql, &[&ids]).await? {
            live.insert(row.try_get(0)?, row);
        }
        for (position, card) in cards.iter().enumerate() {
            let position = position as i32;
            let mut masks = None;
            let mut pictures: [Option<String>; 4] = Default::default();
            if let Some(row) = live.get(&card.id) {
                if card.kind == "occlusion" {
                    masks = row.try_get::<_, Option<Any>>(1)?.as_ref().and_then(review::occlusion);
                }
                for (at, picture) in pictures.iter_mut().enumerate() {
                    *picture = row.try_get(2 + at)?;
                }
            }
            // A card deleted meanwhile has no masks, and its pictures are none.
            let origin_hash = hash(card, &pictures, masks.as_ref())?;
            let kind = review::card_kind(&card.kind);
            // As `toColumns` writes a side: no address, no description; an address, its description trimmed.
            for side in [0, 2] {
                if pictures[side].as_deref().is_some_and(|url| !url.is_empty()) {
                    pictures[side + 1] = Some(js::trim(pictures[side + 1].as_deref().unwrap_or("")).to_owned());
                } else {
                    pictures[side] = None;
                    pictures[side + 1] = None;
                }
            }
            let stored_masks: Option<Any> = match &masks {
                Some(masks) => Any::parse(&js::stringify(masks)?),
                None => None,
            };
            let made = id::cuid();
            let sql = r#"insert into flashcard (id, "deckId", kind, front, back, position, "originCardId", "originHash",
                occlusion, "frontImageUrl", "frontImageAlt", "backImageUrl", "backImageAlt")
                values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)"#;
            let [front_url, front_alt, back_url, back_alt] = pictures;
            let args: [&dyn Arg; 13] = [
                &made,
                &deck,
                &kind,
                &card.front,
                &card.back,
                &position,
                &card.id,
                &origin_hash,
                &stored_masks,
                &front_url,
                &front_alt,
                &back_url,
                &back_alt,
            ];
            tx.all("flashcard.create", sql, &args).await?;
            let generated =
                Source { kind: kind.to_owned(), id: String::new(), front: card.front.clone(), back: card.back.clone() };
            for (kind, front, back, cloze) in siblings(&generated, masks.as_ref()) {
                let sql = r#"insert into flashcard (id, "deckId", "sourceId", kind, "clozeIndex", front, back, position)
                    values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
                let args: [&dyn Arg; 8] = [&id::cuid(), &deck, &made, &kind, &cloze, &front, &back, &position];
                tx.all("flashcard.createSibling", sql, &args).await?;
            }
        }
    }
    // Nothing to count when the source went in the meantime.
    let sql = r#"update flashcard_deck set "copyCount" = "copyCount" + 1, "updatedAt" = $2 where id = $1"#;
    tx.all("flashcardDeck.copied", sql, &[&source_id, &At::now()]).await?;
    tx.commit().await?;
    Ok(Json(Cloned { success: true, id: deck, already_owned: false }))
}

#[cfg(test)]
mod tests {
    use super::deletions;

    #[test]
    fn deletions_are_read_as_the_typescript_reads_them() {
        let found = deletions("{{c2::b::hint}} and {{c1:: a }} and {{c2::c}}").unwrap();
        assert_eq!(found, vec![(1, vec!["a".to_owned()]), (2, vec!["b".to_owned(), "c".to_owned()])]);
        for none in ["plain", "{{c1::open", "{{c0::x}}", "{{c1::{{c2::x}}}}", "{{c1::  }}"] {
            assert!(deletions(none).is_none(), "{none}");
        }
    }
}
