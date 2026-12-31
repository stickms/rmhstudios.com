//! The developer API's making and changing of a flashcard deck (`lib/api/v1/study.server.ts`, `createDeck` and
//! `updateDeck` of `lib/study/deck-editor.server.ts`). Cards and whatever carries pictures or sounds stay with Node.

use http::Method;
use serde::Serialize;

use super::v1_body::{self as body, Said, said};
use super::v1_write_own::{slow_down, too_many};
use crate::db::Arg;
use crate::developer::{Dev, scope, v1};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::POST, "/api/v1/me/decks", scope("write:study").idempotent(), create),
        v1(Method::PATCH, "/api/v1/me/decks/$id", scope("write:study").idempotent(), change),
    ]
}

struct Given {
    title: Option<String>,
    description: Option<String>,
    public: Option<bool>,
}

fn deck_body(value: &Json, titled: bool) -> Result<Given, Said> {
    let fields = body::object(value)?;
    let trimmed = |value: Option<&Json>, least: usize, most: usize| -> Result<String, Said> {
        let text = js::trim(body::string(value)?);
        Ok(body::at_most(body::at_least(text, least)?, most)?.to_owned())
    };
    let title = match fields.get("title") {
        None if !titled => None,
        value => Some(trimmed(value, 1, 100)?),
    };
    let description = fields.get("description").map(|value| trimmed(Some(value), 0, 500)).transpose()?;
    let public = fields.get("isPublic").map(|value| body::boolean(Some(value))).transpose()?;
    fields.only(&["title", "description", "isPublic"])?;
    if !titled && title.is_none() && description.is_none() && public.is_none() {
        return Err("Provide title, description or isPublic.".to_owned());
    }
    Ok(Given { title, description, public })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Deck {
    id: String,
    title: String,
    description: Option<String>,
    is_public: bool,
    card_count: i32,
    due_count: i32,
    suspended: i32,
    updated_at: At,
}

/// `getMyDeck`, with what is due of it (`dueCounts`).
async fn deck(dev: &Dev, id: &str) -> Result<Option<Deck>, Fail> {
    let sql = r#"select id, title, description, "isPublic", "cardCount", "updatedAt" from flashcard_deck
        where id = $1 and "userId" = $2"#;
    let Some(row) = dev.db.one("v1.deck.own", sql, &[&id, &dev.user_id]).await? else { return Ok(None) };
    let now = At::now();
    let sql = r#"select count(*) filter (where r.id is null or (r."suspendedAt" is null and r."dueAt" <= $1))::int,
            count(*) filter (where r."suspendedAt" is not null)::int
        from flashcard c left join flashcard_review r on r."cardId" = c.id and r."userId" = $2
        where c."deckId" = $3 and not (c.kind = 'cloze' and c."sourceId" is null)
            and not (c.kind = 'occlusion' and c."sourceId" is null)"#;
    let args: [&dyn Arg; 3] = [&now, &dev.user_id, &id];
    let counts = dev.db.one("v1.deck.due", sql, &args).await?;
    let count = |at: usize| -> Result<i32, Fail> { Ok(counts.as_ref().map_or(Ok(0), |row| row.try_get(at))?) };
    Ok(Some(Deck {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        description: row.try_get(2)?,
        is_public: row.try_get(3)?,
        card_count: row.try_get(4)?,
        due_count: count(0)?,
        suspended: count(1)?,
        updated_at: row.try_get(5)?,
    }))
}

fn not_found(dev: &Dev) -> Result<Reply, Fail> {
    Ok(dev.error_as("not_found", "Not found.", 404))
}

async fn create(dev: Dev) -> Result<Reply, Fail> {
    let given = said!(dev, deck_body(&dev.read_json(), true));
    if too_many(&dev, "v1-study-write") {
        return slow_down(&dev);
    }
    let tx = dev.db.begin().await?;
    // The most decks a member may have is counted and then added to, so two at once take turns.
    let sql = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("v1.deck.lock", sql, &[&format!("decks:{}", dev.user_id)]).await?;
    let sql = r#"select count(*) from flashcard_deck where "userId" = $1"#;
    let Some(row) = tx.one("v1.deck.count", sql, &[&dev.user_id]).await? else {
        return Err(Fail::broke("no count"));
    };
    if row.try_get::<_, i64>(0)? >= 200 {
        return body::invalid(&dev, "Too many decks");
    }
    let id = id::cuid();
    let title = given.title.unwrap_or_default();
    let description = given.description.filter(|text| !text.is_empty());
    let public = given.public.unwrap_or(false);
    let now = At::now();
    let sql = r#"insert into flashcard_deck
        (id, "userId", title, description, "isPublic", "cardCount", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, 0, $6, $6)"#;
    let args: [&dyn Arg; 6] = [&id, &dev.user_id, &title, &description, &public, &now];
    tx.all("v1.deck.create", sql, &args).await?;
    tx.commit().await?;
    match deck(&dev, &id).await? {
        Some(made) => dev.json_as(201, &made),
        None => not_found(&dev),
    }
}

async fn change(dev: Dev) -> Result<Reply, Fail> {
    let id = said!(dev, body::path(&dev, "id", 64)).to_owned();
    let given = said!(dev, deck_body(&dev.read_json(), false));
    if too_many(&dev, "v1-study-write") {
        return slow_down(&dev);
    }
    let sets_description = given.description.is_some();
    let description = given.description.filter(|text| !text.is_empty());
    // A deck a moderator took down is not made public again, decided by the same statement that would.
    let sql = r#"update flashcard_deck set title = coalesce($3, title),
            description = case when $4 then $5 else description end,
            "isPublic" = coalesce($6, "isPublic"), "updatedAt" = $7
        where id = $1 and "userId" = $2 and ($6 is distinct from true or "moderatedAt" is null) returning 1"#;
    let now = At::now();
    let args: [&dyn Arg; 7] = [&id, &dev.user_id, &given.title, &sets_description, &description, &given.public, &now];
    if dev.db.all("v1.deck.change", sql, &args).await?.is_empty() {
        if given.public == Some(true) {
            let sql = r#"select 1 from flashcard_deck where id = $1 and "userId" = $2 and "moderatedAt" is not null"#;
            if !dev.db.all("v1.deck.removed", sql, &[&id, &dev.user_id]).await?.is_empty() {
                let why = "A moderator removed this, so it cannot be made public again";
                return Ok(dev.error_as("conflict", why, 409));
            }
        }
        return not_found(&dev);
    }
    match deck(&dev, &id).await? {
        Some(changed) => dev.json(&changed),
        None => not_found(&dev),
    }
}
