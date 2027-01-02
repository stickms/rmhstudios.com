//! The cards of a practice test (`getTestDeck` of `lib/study.server.ts`): who may read the deck may take it, and a
//! recording goes to the deck's owner alone.

use http::Method;
use serde::Serialize;

use super::decks;
use super::review::{self, Asking, Picture, SIDE_WIDTH, Sides, Sound};
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::fail::Fail;
use crate::js::Json as Any;
use crate::limit::READ;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/study/decks/$id/test", test).for_whom(Who::Anybody).limit(READ)]
}

#[derive(Serialize)]
struct Named {
    id: String,
    title: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: String,
    front: String,
    back: String,
    cloze_index: Option<i32>,
    note_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_image: Option<Picture>,
    #[serde(skip_serializing_if = "Option::is_none")]
    front_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    back_sound: Option<Sound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    occlusion: Option<Asking>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Test {
    deck: Named,
    cards: Vec<Card>,
    signed_in: bool,
}

async fn test(ctx: Ctx, (): ()) -> Result<Json<Test>, Fail> {
    let id = ctx.param("id").to_owned();
    let me = ctx.member().map(|user| user.id.clone());
    let not_found = || Fail::from(Reply::error(404, "Not found"));
    let role = match &me {
        Some(me) => decks::role(&ctx, me, &id).await?,
        None => None,
    };
    let sql = r#"select title, "isPublic", "moderatedAt" is not null, "userId" from flashcard_deck where id = $1"#;
    let deck = ctx.db.one("flashcardDeck.test", sql, &[&id]).await?.ok_or_else(not_found)?;
    let (public, moderated): (bool, bool) = (deck.try_get(1)?, deck.try_get(2)?);
    // A pending invitation reads the deck's name alone, and no test.
    if role.is_none() && (!public || moderated) {
        return Err(not_found());
    }
    let owner: String = deck.try_get(3)?;
    let owns = me.as_deref() == Some(owner.as_str());
    let columns = review::side_columns("c");
    let source_columns = review::side_columns("s");
    let sql = format!(
        r#"select c.id, c.front, c.back, c.kind, c."sourceId", c."clozeIndex", s.occlusion, s.back, {columns},
                {source_columns}
            from flashcard c left join flashcard s on s.id = c."sourceId"
            where c."deckId" = $1 and not (c.kind in ('cloze', 'occlusion') and c."sourceId" is null)
            order by c.position asc, c."sourceId" asc nulls first, c."clozeIndex" asc"#
    );
    const SIDES: usize = 8;
    let mut cards = Vec::new();
    for row in &ctx.db.all("flashcard.test", &sql, &[&id]).await? {
        let card: String = row.try_get(0)?;
        let kind: &str = row.try_get(3)?;
        let source: Option<String> = row.try_get(4)?;
        let cloze: Option<i32> = row.try_get(5)?;
        let sides = Sides::shown(
            Sides::read(row, SIDES)?,
            Sides::read(row, SIDES + SIDE_WIDTH)?,
            kind,
            source.is_some(),
            cloze,
        );
        let Sides { images: [front_image, back_image], sounds: [front_sound, back_sound] } = sides;
        let occlusion = match (kind, row.try_get::<_, Option<Any>>(6)?) {
            ("occlusion", Some(masks)) => review::asking(&masks, row.try_get(7)?, cloze),
            _ => None,
        };
        cards.push(Card {
            front: row.try_get(1)?,
            back: row.try_get(2)?,
            cloze_index: cloze,
            note_id: source.unwrap_or_else(|| card.clone()),
            front_image,
            back_image,
            front_sound: front_sound.filter(|_| owns),
            back_sound: back_sound.filter(|_| owns),
            occlusion,
            id: card,
        });
    }
    let title = deck.try_get(0)?;
    Ok(Json(Test { deck: Named { id, title }, cards, signed_in: me.is_some() }))
}
