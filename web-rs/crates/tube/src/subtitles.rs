//! `server/rmhtube/subtitle-handler.ts` and `lib/rmhtube/subtitles.server.ts`: who may attach and remove a track, at
//! most three on an item.

use std::sync::Arc;

use serde_json::json;

use crate::db::{self, Db, Error, Tx};
use crate::hub::{App, Hub};
use crate::pure::subtitles::{self, Refusal};
use crate::rooms::{Subtitle, broadcast_from, refuse};
use crate::{js, log};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NoCues,
    TooManyCues,
    TooLarge,
    Unordered,
    InvalidCue,
    BadLabel,
    BadLang,
    NotFound,
    Forbidden,
    Live,
    Limit,
    LabelTaken,
}

impl Failure {
    /// Fixed words: nothing from the database or an error.
    fn told(self) -> (&'static str, &'static str) {
        match self {
            Failure::NoCues => ("SUBTITLE_INVALID", "That subtitle file has no cues."),
            Failure::TooManyCues => ("SUBTITLE_TOO_LARGE", "That subtitle file has too many cues."),
            Failure::TooLarge => ("SUBTITLE_TOO_LARGE", "That subtitle file is too large."),
            Failure::Unordered | Failure::InvalidCue => ("SUBTITLE_INVALID", "That subtitle file is not valid."),
            Failure::BadLabel => ("SUBTITLE_INVALID", "Give the subtitles a label of up to 40 characters."),
            Failure::BadLang => ("SUBTITLE_INVALID", "That language tag is not valid."),
            Failure::NotFound => ("SUBTITLE_NOT_FOUND", "That video or subtitle is no longer in the queue."),
            Failure::Forbidden => {
                ("NOT_HOST", "Only the person who queued this video or the host can change its subtitles.")
            }
            Failure::Live => ("SUBTITLE_LIVE", "A live stream cannot have subtitles."),
            Failure::Limit => ("SUBTITLE_LIMIT", "A video can have up to 3 subtitle files."),
            Failure::LabelTaken => ("SUBTITLE_LABEL_TAKEN", "This video already has subtitles with that label."),
        }
    }
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Failure {
        match refusal {
            Refusal::NoCues => Failure::NoCues,
            Refusal::TooManyCues => Failure::TooManyCues,
            Refusal::TooLarge => Failure::TooLarge,
            Refusal::Unordered => Failure::Unordered,
            Refusal::InvalidCue => Failure::InvalidCue,
        }
    }
}

const ROOM: &str = r#"SELECT "hostId", "closedAt" IS NOT NULL FROM "rmhtube_room" WHERE "id" = $1"#;
const MEMBER: &str = r#"SELECT "leftAt" IS NULL FROM "rmhtube_room_member" WHERE "roomId" = $1 AND "userId" = $2"#;

/// The host of an open room, and whether `user` is in it now.
async fn participant(tx: &Tx, room: &str, user: &str) -> Result<(Option<String>, bool), Error> {
    let found = tx.query(ROOM, &[db::text(&room)]).await?;
    let Some(row) = found.first() else { return Ok((None, false)) };
    let host: String = row.try_get(0)?;
    if row.try_get(1)? {
        return Ok((Some(host), false));
    }
    if host == user {
        return Ok((Some(host), true));
    }
    let member = tx.query(MEMBER, &[db::text(&room), db::text(&user)]).await?;
    let present = member.first().map(|row| row.try_get(0)).transpose()?.unwrap_or(false);
    Ok((Some(host), present))
}

struct Add {
    room: String,
    item: String,
    user: String,
    label: String,
    lang: Option<String>,
    cues: String,
    count: i32,
}

async fn insert(database: &Db, add: Add) -> Result<Result<Subtitle, Failure>, Error> {
    let tx = database.begin().await?;
    // Check and insert under one lock, so two adds cannot both see two.
    let key = format!("rmhtube-subtitles:{}", add.item);
    tx.query("SELECT pg_advisory_xact_lock(hashtext($1))::text", &[db::text(&key)]).await?;
    let item = tx
        .query(r#"SELECT "roomId", "addedById" FROM "rmhtube_queue_item" WHERE "id" = $1"#, &[db::text(&add.item)])
        .await?;
    let Some(item) = item.first().filter(|row| row.try_get::<_, String>(0).is_ok_and(|room| room == add.room)) else {
        return Ok(Err(Failure::NotFound));
    };
    let (host, present) = participant(&tx, &add.room, &add.user).await?;
    let adder: String = item.try_get(1)?;
    if !present || (adder != add.user && host.as_deref() != Some(&add.user)) {
        return Ok(Err(Failure::Forbidden));
    }
    let existing =
        tx.query(r#"SELECT "label" FROM "rmhtube_subtitle" WHERE "queueItemId" = $1"#, &[db::text(&add.item)]).await?;
    let lower = add.label.to_lowercase();
    for row in &existing {
        if row.try_get::<_, String>(0)?.to_lowercase() == lower {
            return Ok(Err(Failure::LabelTaken));
        }
    }
    if existing.len() >= subtitles::MAX_PER_ITEM {
        return Ok(Err(Failure::Limit));
    }
    let id = js::cuid();
    tx.query(
        r#"INSERT INTO "rmhtube_subtitle" ("id", "queueItemId", "roomId", "addedById", "label", "lang", "cues", "cueCount")
           VALUES ($1, $2, $3, $4, $5, $6, $7::jsonb, $8)"#,
        &[
            db::text(&id),
            db::text(&add.item),
            db::text(&add.room),
            db::text(&add.user),
            db::text(&add.label),
            db::text(&add.lang),
            db::text(&add.cues),
            db::int(&add.count),
        ],
    )
    .await?;
    tx.commit().await?;
    Ok(Ok(Subtitle { id, label: add.label, lang: add.lang, cue_count: add.count }))
}

/// The item the track was on.
async fn delete(database: &Db, room: &str, id: &str, user: &str) -> Result<Result<String, Failure>, Error> {
    let tx = database.begin().await?;
    let found = tx
        .query(
            r#"SELECT "roomId", "queueItemId", "addedById" FROM "rmhtube_subtitle" WHERE "id" = $1"#,
            &[db::text(&id)],
        )
        .await?;
    let Some(row) = found.first().filter(|row| row.try_get::<_, String>(0).is_ok_and(|of| of == room)) else {
        return Ok(Err(Failure::NotFound));
    };
    let (host, present) = participant(&tx, room, user).await?;
    let adder: String = row.try_get(2)?;
    if !present || (adder != user && host.as_deref() != Some(user)) {
        return Ok(Err(Failure::Forbidden));
    }
    let item: String = row.try_get(1)?;
    tx.query(r#"DELETE FROM "rmhtube_subtitle" WHERE "id" = $1"#, &[db::text(&id)]).await?;
    tx.commit().await?;
    Ok(Ok(item))
}

impl Hub {
    fn refuse_subtitle(&mut self, sid: &str, failure: Failure) {
        let (code, message) = failure.told();
        refuse(&mut self.io, sid, code, message);
    }

    pub fn subtitle_add(
        &mut self,
        app: &Arc<App>,
        sid: &str,
        item_id: &str,
        label: &str,
        lang: Option<String>,
        cues: Vec<(f64, f64, String)>,
    ) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let room = &self.rooms[&id];
        let Some(item) = room.find_item(item_id) else { return self.refuse_subtitle(sid, Failure::NotFound) };
        if item.added_by != user.id && room.host != user.id {
            return self.refuse_subtitle(sid, Failure::Forbidden);
        }
        if item.live {
            return self.refuse_subtitle(sid, Failure::Live);
        }
        let checked = (|| {
            let label = subtitles::label(label).ok_or(Failure::BadLabel)?;
            let lang = match lang.as_deref().filter(|l| !js::trim(l).is_empty()) {
                Some(asked) => Some(subtitles::lang(asked).ok_or(Failure::BadLang)?),
                None => None,
            };
            let (cues, json) = subtitles::validate(&cues)?;
            Ok::<_, Failure>(Add {
                room: id.clone(),
                item: item.id.clone(),
                user: user.id.clone(),
                label,
                lang,
                cues: json,
                count: cues.len() as i32,
            })
        })();
        let add = match checked {
            Ok(add) => add,
            Err(failure) => return self.refuse_subtitle(sid, failure),
        };
        let (app, sid, item_id) = (app.clone(), sid.to_owned(), add.item.clone());
        tokio::spawn(async move {
            // The item's row may still be on its way.
            app.written().await;
            let added = insert(&app.db, add).await;
            let mut hub = app.lock();
            match added {
                Err(error) => {
                    log::error("subtitle_add_failed", json!({ "roomId": id, "error": error.to_string() }));
                    refuse(&mut hub.io, &sid, "INTERNAL_ERROR", "An internal error occurred.");
                }
                Ok(Err(failure)) => hub.refuse_subtitle(&sid, failure),
                Ok(Ok(subtitle)) => {
                    let Hub { rooms, io, .. } = &mut *hub;
                    let Some(room) = rooms.get_mut(&id) else { return };
                    if room.find_item(&item_id).is_none() {
                        return;
                    }
                    room.change_item(&item_id, |item| item.subtitles.push(subtitle));
                    room.last_activity = js::now();
                    broadcast_from(
                        io,
                        room,
                        "QUEUE_ITEM_SUBTITLES",
                        |room| json!({ "itemId": item_id, "subtitles": room.find_item(&item_id).map(|i| &i.subtitles) }),
                    );
                }
            }
        });
    }

    pub fn subtitle_remove(&mut self, app: &Arc<App>, sid: &str, subtitle_id: String) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let (app, sid) = (app.clone(), sid.to_owned());
        tokio::spawn(async move {
            let removed = delete(&app.db, &id, &subtitle_id, &user.id).await;
            let mut hub = app.lock();
            match removed {
                Err(error) => {
                    log::error("subtitle_remove_failed", json!({ "roomId": id, "error": error.to_string() }));
                    refuse(&mut hub.io, &sid, "INTERNAL_ERROR", "An internal error occurred.");
                }
                Ok(Err(failure)) => hub.refuse_subtitle(&sid, failure),
                Ok(Ok(item_id)) => {
                    let Hub { rooms, io, .. } = &mut *hub;
                    let Some(room) = rooms.get_mut(&id) else { return };
                    if room.find_item(&item_id).is_none() {
                        return;
                    }
                    room.change_item(&item_id, |item| item.subtitles.retain(|t| t.id != subtitle_id));
                    room.last_activity = js::now();
                    broadcast_from(
                        io,
                        room,
                        "QUEUE_ITEM_SUBTITLES",
                        |room| json!({ "itemId": item_id, "subtitles": room.find_item(&item_id).map(|i| &i.subtitles) }),
                    );
                }
            }
        });
    }
}
