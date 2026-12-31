//! Every other statement of the hub.

use crate::db::{self, Db, Error};
use crate::pure::{media, playlist};
use crate::rooms::{ChatMessage, Item, Member, Role, Room, RoomSettings, Subtitle};
use crate::schema::Presence;
use crate::{js, log};
use serde_json::json;

/// A write nothing waits for. They are done one after another, in the order they were made.
pub enum Write {
    RoomCreate {
        id: String,
        name: Option<String>,
        host: String,
        settings: RoomSettings,
    },
    MemberJoin {
        room: String,
        user: String,
    },
    MemberLeave {
        room: String,
        user: String,
    },
    HostTransfer {
        room: String,
        host: String,
    },
    Settings {
        room: String,
        settings: RoomSettings,
    },
    RoomClose {
        room: String,
    },
    QueueAdd {
        room: String,
        items: Vec<Item>,
    },
    QueueMeta {
        id: String,
        duration: Option<f64>,
        title: String,
    },
    QueueRemove {
        id: String,
    },
    Positions {
        ids: Vec<String>,
        positions: Vec<i32>,
    },
    Played {
        id: String,
    },
    /// Answers when all before it are done.
    Barrier(tokio::sync::oneshot::Sender<()>),
}

/// `$n` as a UTC time without a zone, from milliseconds.
macro_rules! at {
    ($n:literal) => {
        concat!("(to_timestamp(", $n, " / 1000) at time zone 'utc')")
    };
}

pub async fn apply(database: &Db, write: Write) {
    let now = js::now() as f64;
    let (event, room, done) = match write {
        Write::RoomCreate { id, name, host, settings } => {
            ("db_room_create_failed", id.clone(), create(database, &id, name, &host, &settings).await)
        }
        Write::MemberJoin { room, user } => {
            let done = database
                .execute(
                    r#"INSERT INTO "rmhtube_room_member" ("id", "roomId", "userId") VALUES ($1, $2, $3)
                       ON CONFLICT ("roomId", "userId") DO UPDATE SET "leftAt" = NULL"#,
                    &[db::text(&js::cuid()), db::text(&room), db::text(&user)],
                )
                .await;
            ("db_member_join_failed", room, done.map(drop))
        }
        Write::MemberLeave { room, user } => {
            let done = database
                .execute(
                    concat!(
                        r#"UPDATE "rmhtube_room_member" SET "leftAt" = "#,
                        at!("$3"),
                        r#" WHERE "roomId" = $1 AND "userId" = $2 AND "leftAt" IS NULL"#
                    ),
                    &[db::text(&room), db::text(&user), db::float(&now)],
                )
                .await;
            ("db_member_leave_failed", room, done.map(drop))
        }
        Write::HostTransfer { room, host } => {
            let done = database
                .execute(
                    concat!(
                        r#"UPDATE "rmhtube_room" SET "hostId" = $2, "updatedAt" = "#,
                        at!("$3"),
                        r#" WHERE "id" = $1"#
                    ),
                    &[db::text(&room), db::text(&host), db::float(&now)],
                )
                .await;
            ("db_host_transfer_failed", room, done.map(drop))
        }
        Write::Settings { room, settings: s } => {
            let custom = s.custom_reactions.clone().unwrap_or_default();
            let done = database
                .execute(
                    concat!(
                        r#"UPDATE "rmhtube_room" SET "isPublic" = $2, "password" = $3, "maxMembers" = $4,
                           "allowMemberQueue" = $5, "allowMemberSkip" = $6, "autoPlay" = $7, "queueVoting" = $8,
                           "autoSortByVotes" = $9, "loopQueue" = $10, "customReactions" = $11,
                           "waitForSlowPeers" = $12, "updatedAt" = "#,
                        at!("$13"),
                        r#" WHERE "id" = $1"#
                    ),
                    &[
                        db::text(&room),
                        db::boolean(&s.is_public),
                        db::text(&s.password),
                        db::int(&s.max_members),
                        db::boolean(&s.allow_member_queue),
                        db::boolean(&s.allow_member_skip),
                        db::boolean(&s.auto_play),
                        db::boolean(&s.queue_voting),
                        db::boolean(&s.auto_sort_by_votes),
                        db::boolean(&s.loop_queue),
                        db::texts(&custom),
                        db::boolean(&s.wait_for_slow_peers),
                        db::float(&now),
                    ],
                )
                .await;
            ("db_settings_update_failed", room, done.map(drop))
        }
        Write::RoomClose { room } => {
            let done = database
                .execute(
                    concat!(
                        r#"UPDATE "rmhtube_room" SET "closedAt" = "#,
                        at!("$2"),
                        r#", "updatedAt" = "#,
                        at!("$2"),
                        r#" WHERE "id" = $1"#
                    ),
                    &[db::text(&room), db::float(&now)],
                )
                .await;
            ("db_room_close_failed", room, done.map(drop))
        }
        Write::QueueAdd { room, items } => {
            ("db_queue_add_failed", room.clone(), add_items(database, &room, &items).await)
        }
        Write::QueueMeta { id, duration, title } => {
            // The column is a whole number: Node's update of a fraction fails as a whole and is let go.
            if duration.is_some_and(|d| d.fract() != 0.0) {
                return;
            }
            let duration = duration.map(|d| d as i32);
            let done = database
                .execute(
                    r#"UPDATE "rmhtube_queue_item" SET "duration" = $2, "title" = $3 WHERE "id" = $1"#,
                    &[db::text(&id), db::int(&duration), db::text(&title)],
                )
                .await;
            ("db_queue_meta_failed", id, done.map(drop))
        }
        Write::QueueRemove { id } => {
            let done = database.execute(r#"DELETE FROM "rmhtube_queue_item" WHERE "id" = $1"#, &[db::text(&id)]).await;
            ("db_queue_remove_failed", id, done.map(drop))
        }
        Write::Positions { ids, positions } => {
            if ids.is_empty() {
                return;
            }
            let done = database
                .execute(
                    r#"UPDATE "rmhtube_queue_item" AS q SET "position" = v.pos
                         FROM unnest($1, $2) AS v(id, pos)
                        WHERE q."id" = v.id AND q."position" IS DISTINCT FROM v.pos"#,
                    &[db::texts(&ids), db::ints(&positions)],
                )
                .await;
            ("db_queue_reorder_failed", String::new(), done.map(drop))
        }
        Write::Played { id } => {
            let done = database
                .execute(
                    concat!(r#"UPDATE "rmhtube_queue_item" SET "playedAt" = "#, at!("$2"), r#" WHERE "id" = $1"#),
                    &[db::text(&id), db::float(&now)],
                )
                .await;
            ("db_queue_played_failed", id, done.map(drop))
        }
        Write::Barrier(done) => {
            let _ = done.send(());
            return;
        }
    };
    if let Err(error) = done {
        log::error(event, json!({ "roomId": room, "error": error.to_string() }));
    }
}

async fn create(database: &Db, id: &str, name: Option<String>, host: &str, s: &RoomSettings) -> Result<(), Error> {
    let custom = s.custom_reactions.clone().unwrap_or_default();
    let now = js::now() as f64;
    let tx = database.begin().await?;
    tx.query(
        concat!(
            r#"INSERT INTO "rmhtube_room" ("id", "name", "hostId", "isPublic", "password", "maxMembers",
               "allowMemberQueue", "allowMemberSkip", "autoPlay", "queueVoting", "autoSortByVotes", "loopQueue",
               "customReactions", "waitForSlowPeers", "updatedAt")
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, "#,
            at!("$15"),
            ")"
        ),
        &[
            db::text(&id),
            db::text(&name),
            db::text(&host),
            db::boolean(&s.is_public),
            db::text(&s.password),
            db::int(&s.max_members),
            db::boolean(&s.allow_member_queue),
            db::boolean(&s.allow_member_skip),
            db::boolean(&s.auto_play),
            db::boolean(&s.queue_voting),
            db::boolean(&s.auto_sort_by_votes),
            db::boolean(&s.loop_queue),
            db::texts(&custom),
            db::boolean(&s.wait_for_slow_peers),
            db::float(&now),
        ],
    )
    .await?;
    tx.query(
        r#"INSERT INTO "rmhtube_room_member" ("id", "roomId", "userId") VALUES ($1, $2, $3)"#,
        &[db::text(&js::cuid()), db::text(&id), db::text(&host)],
    )
    .await?;
    tx.commit().await
}

async fn add_items(database: &Db, room: &str, items: &[Item]) -> Result<(), Error> {
    let tx = database.begin().await?;
    for item in items {
        let duration = item.duration.map(|d| d as i32);
        tx.query(
            r#"INSERT INTO "rmhtube_queue_item" ("id", "roomId", "url", "mediaType", "title", "duration",
               "thumbnailUrl", "addedById", "addedByName", "position") VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)"#,
            &[
                db::text(&item.id),
                db::text(&room),
                db::text(&item.url),
                db::text(&item.media_type),
                db::text(&item.title),
                db::int(&duration),
                db::text(&item.thumbnail_url),
                db::text(&item.added_by),
                db::text(&item.added_by_name),
                db::int(&item.position),
            ],
        )
        .await?;
    }
    tx.commit().await
}

pub struct ChatRow {
    pub id: String,
    pub room_id: String,
    pub user_id: String,
    pub user_name: String,
    pub content: String,
    pub created_at: i64,
}

const CHAT: &str = r#"INSERT INTO "rmhtube_chat_message" ("id", "roomId", "userId", "userName", "content", "createdAt")
       SELECT i, r, u, n, c, to_timestamp(t / 1000) at time zone 'utc'
         FROM unnest($1, $2, $3, $4, $5, $6) AS v(i, r, u, n, c, t) ON CONFLICT DO NOTHING"#;

async fn insert_chat(database: &Db, rows: &[&ChatRow]) -> Result<u64, Error> {
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
    let rooms: Vec<&str> = rows.iter().map(|r| r.room_id.as_str()).collect();
    let users: Vec<&str> = rows.iter().map(|r| r.user_id.as_str()).collect();
    let names: Vec<&str> = rows.iter().map(|r| r.user_name.as_str()).collect();
    let contents: Vec<&str> = rows.iter().map(|r| r.content.as_str()).collect();
    let times: Vec<f64> = rows.iter().map(|r| r.created_at as f64).collect();
    database
        .execute(
            CHAT,
            &[
                db::texts(&ids),
                db::texts(&rooms),
                db::texts(&users),
                db::texts(&names),
                db::texts(&contents),
                db::floats(&times),
            ],
        )
        .await
}

/// One statement for the batch; if it is refused, row by row, so that one bad row costs one message.
pub async fn write_chat(database: &Db, rows: Vec<ChatRow>) {
    let all: Vec<&ChatRow> = rows.iter().collect();
    if insert_chat(database, &all).await.is_ok() {
        return;
    }
    for row in all {
        if let Err(error) = insert_chat(database, &[row]).await {
            log::error("db_chat_persist_failed", json!({ "roomId": row.room_id, "error": error.to_string() }));
        }
    }
}

pub async fn write_heat(database: &Db, rows: &[((i64, String), i64)]) -> Result<(), Error> {
    let urls: Vec<&str> = rows.iter().map(|((_, url), _)| url.as_str()).collect();
    let buckets: Vec<i32> = rows.iter().map(|((bucket, _), _)| (*bucket).min(i64::from(i32::MAX)) as i32).collect();
    let counts: Vec<i32> = rows.iter().map(|(_, n)| *n as i32).collect();
    database
        .execute(
            r#"INSERT INTO "rmhtube_heat_bucket" ("mediaUrl", "bucket", "count")
               SELECT u, b, c FROM unnest($1, $2, $3) AS t(u, b, c)
               ON CONFLICT ("mediaUrl", "bucket") DO UPDATE SET "count" = "rmhtube_heat_bucket"."count" + EXCLUDED."count""#,
            &[db::texts(&urls), db::ints(&buckets), db::ints(&counts)],
        )
        .await?;
    Ok(())
}

/// The names of this host's rooms a moderator removed since `since`.
pub async fn removed_names(database: &Db, host: &str, since: i64) -> Result<Vec<Option<String>>, Error> {
    let since = since as f64;
    let rows = database
        .query(
            concat!(r#"SELECT "name" FROM "rmhtube_room" WHERE "hostId" = $1 AND "moderatedAt" >= "#, at!("$2")),
            &[db::text(&host), db::float(&since)],
        )
        .await?;
    rows.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

/// A watch party's name and time, which the web tier edits.
pub async fn scheduled(database: &Db, ids: &[String]) -> Result<Vec<(String, Option<String>, Option<i64>)>, Error> {
    let rows = database
        .query(
            r#"SELECT "id", "name", (extract(epoch from "scheduledFor") * 1000)::float8 FROM "rmhtube_room"
               WHERE "id" = ANY($1)"#,
            &[db::texts(&ids)],
        )
        .await?;
    rows.iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get::<_, Option<f64>>(2)?.map(|ms| ms as i64))))
        .collect()
}

pub struct Playlist {
    pub name: String,
    pub item_count: i64,
    pub rows: Vec<playlist::Row>,
}

/// A video playlist the member owns or works on. To a collaborator, the playlist of an owner who blocked them (or whom
/// they blocked) does not exist.
pub async fn playlist(database: &Db, id: &str, user: &str, most: i64) -> Result<Option<Playlist>, Error> {
    let found = database
        .query(
            r#"SELECT p."name", p."userId", p."itemCount" FROM "playlist" p
               WHERE p."id" = $1 AND p."kind" = 'video'
                 AND (p."userId" = $2 OR EXISTS (SELECT 1 FROM "playlist_collaborator" c
                                                  WHERE c."playlistId" = p."id" AND c."userId" = $2))
               LIMIT 1"#,
            &[db::text(&id), db::text(&user)],
        )
        .await?;
    let Some(row) = found.first() else { return Ok(None) };
    let owner: String = row.try_get(1)?;
    if owner != user {
        let blocked = database
            .query(
                r#"SELECT 1 FROM "user_block" WHERE ("blockerId" = $1 AND "blockedId" = $2)
                                              OR ("blockerId" = $2 AND "blockedId" = $1) LIMIT 1"#,
                &[db::text(&owner), db::text(&user)],
            )
            .await?;
        if !blocked.is_empty() {
            return Ok(None);
        }
    }
    let most = most.to_string();
    let items = database
        .query(
            r#"SELECT "url", "title", "durationMs", "thumbnail" FROM "playlist_item" WHERE "playlistId" = $1
               ORDER BY "position", "createdAt", "id" LIMIT $2::text::int"#,
            &[db::text(&id), db::text(&most)],
        )
        .await?;
    let rows = items
        .iter()
        .map(|row| {
            Ok(playlist::Row {
                url: row.try_get(0)?,
                title: row.try_get(1)?,
                duration_ms: row.try_get(2)?,
                thumbnail: row.try_get(3)?,
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(Some(Playlist { name: row.try_get(0)?, item_count: i64::from(row.try_get::<_, i32>(2)?), rows }))
}

pub struct Restriction {
    pub feature: String,
    pub expires_at: Option<i64>,
}

/// The member's timeouts that are running.
pub async fn restrictions(database: &Db, user: &str, now: i64) -> Result<Vec<Restriction>, Error> {
    let now = now as f64;
    let rows = database
        .query(
            concat!(
                r#"SELECT "feature", (extract(epoch from "expiresAt") * 1000)::float8 FROM "feature_restriction"
                   WHERE "userId" = $1 AND "liftedAt" IS NULL AND ("expiresAt" IS NULL OR "expiresAt" > "#,
                at!("$2"),
                ")"
            ),
            &[db::text(&user), db::float(&now)],
        )
        .await?;
    rows.iter()
        .map(|row| {
            Ok(Restriction {
                feature: row.try_get(0)?,
                expires_at: row.try_get::<_, Option<f64>>(1)?.map(|ms| ms as i64),
            })
        })
        .collect()
}

pub async fn created_at(database: &Db, user: &str) -> Result<Option<i64>, Error> {
    let rows = database
        .query(
            r#"SELECT (extract(epoch from "createdAt") * 1000)::float8 FROM "user" WHERE "id" = $1"#,
            &[db::text(&user)],
        )
        .await?;
    Ok(rows.first().map(|row| row.try_get::<_, f64>(0)).transpose()?.map(|ms| ms as i64))
}

/// The rooms that are open and not removed by a moderator, or the one of them asked for. Each with its members who have
/// not left, its queue still to play, and the last 200 lines of its chat.
pub async fn load_rooms(database: &Db, only: Option<&str>) -> Result<Vec<Room>, Error> {
    let only = only.map(str::to_owned);
    let rooms = database
        .query(
            r#"SELECT "id", "name", "hostId", "isPublic", "password", "maxMembers", "allowMemberQueue",
                      "allowMemberSkip", "autoPlay", "queueVoting", "autoSortByVotes", "loopQueue",
                      coalesce("customReactions", '{}'), "waitForSlowPeers",
                      (extract(epoch from "scheduledFor") * 1000)::float8,
                      (extract(epoch from "updatedAt") * 1000)::float8
                 FROM "rmhtube_room"
                WHERE "closedAt" IS NULL AND "moderatedAt" IS NULL AND ($1::text IS NULL OR "id" = $1)"#,
            &[db::text(&only)],
        )
        .await?;
    let now = js::now();
    let mut loaded = Vec::with_capacity(rooms.len());
    for row in &rooms {
        let id: String = row.try_get(0)?;
        let custom: Vec<String> = row.try_get(12)?;
        let settings = RoomSettings {
            is_public: row.try_get(3)?,
            max_members: row.try_get(5)?,
            allow_member_queue: row.try_get(6)?,
            allow_member_skip: row.try_get(7)?,
            auto_play: row.try_get(8)?,
            password: row.try_get(4)?,
            queue_voting: row.try_get(9)?,
            auto_sort_by_votes: row.try_get(10)?,
            loop_queue: row.try_get(11)?,
            custom_reactions: (!custom.is_empty()).then_some(custom),
            wait_for_slow_peers: row.try_get(13)?,
        };
        let host: String = row.try_get(2)?;
        let mut room = Room::new(id.clone(), 0, row.try_get(1)?, host, settings, now);
        room.scheduled_for = row.try_get::<_, Option<f64>>(14)?.map(|ms| ms as i64);
        room.last_activity = row.try_get::<_, f64>(15)? as i64;

        let members = database
            .query(
                r#"SELECT m."userId", (extract(epoch from m."joinedAt") * 1000)::float8, u."name", u."image"
                     FROM "rmhtube_room_member" m JOIN "user" u ON u."id" = m."userId"
                    WHERE m."roomId" = $1 AND m."leftAt" IS NULL"#,
                &[db::text(&id)],
            )
            .await?;
        for row in &members {
            let user_id: String = row.try_get(0)?;
            let role = if user_id == room.host { Role::Host } else { Role::Member };
            let member = Member {
                user_name: row.try_get::<_, Option<String>>(2)?.unwrap_or_else(|| "Unknown".to_owned()),
                avatar_url: row.try_get(3)?,
                socket_id: None,
                connected: false,
                joined_at: row.try_get::<_, f64>(1)? as i64,
                role,
                status: Presence::Watching,
                user_id: user_id.clone(),
            };
            room.members.insert(user_id, member);
        }

        let queue = database
            .query(
                r#"SELECT "id", "url", "mediaType", "title", "duration", "thumbnailUrl", "addedById", "addedByName",
                          (extract(epoch from "createdAt") * 1000)::float8, "position"
                     FROM "rmhtube_queue_item" WHERE "roomId" = $1 AND "playedAt" IS NULL ORDER BY "position", "id""#,
                &[db::text(&id)],
            )
            .await?;
        for row in &queue {
            let url: String = row.try_get(1)?;
            // A link whose escapes are broken stops the load, as Node's parser throws there.
            let live = media::parse(&url)
                .map_err(|_| "a stored link cannot be read")?
                .is_some_and(|m| m.live_hint == media::Live::Live);
            room.queue.push(Item {
                id: row.try_get(0)?,
                url,
                media_type: row.try_get(2)?,
                title: row.try_get(3)?,
                duration: row.try_get::<_, Option<i32>>(4)?.map(f64::from),
                thumbnail_url: row.try_get(5)?,
                added_by: row.try_get(6)?,
                added_by_name: row.try_get(7)?,
                added_at: row.try_get::<_, f64>(8)? as i64,
                position: row.try_get(9)?,
                live,
                subtitles: Vec::new(),
            });
        }
        let ids: Vec<String> = room.queue.iter().map(|item| item.id.clone()).collect();
        let tracks = database
            .query(
                r#"SELECT "queueItemId", "id", "label", "lang", "cueCount" FROM "rmhtube_subtitle"
                    WHERE "queueItemId" = ANY($1) ORDER BY "createdAt", "id""#,
                &[db::texts(&ids)],
            )
            .await?;
        for row in &tracks {
            let item: String = row.try_get(0)?;
            let track = Subtitle {
                id: row.try_get(1)?,
                label: row.try_get(2)?,
                lang: row.try_get(3)?,
                cue_count: row.try_get(4)?,
            };
            if let Some(item) = room.queue.iter_mut().find(|i| i.id == item) {
                item.subtitles.push(track);
            }
        }

        let chat = database
            .query(
                r#"SELECT "id", "userId", "userName", "content", "replyToId",
                          (extract(epoch from "createdAt") * 1000)::float8
                     FROM "rmhtube_chat_message" WHERE "roomId" = $1 ORDER BY "createdAt" DESC, "id" DESC LIMIT 200"#,
                &[db::text(&id)],
            )
            .await?;
        for row in chat.iter().rev() {
            room.chat.push(ChatMessage {
                id: row.try_get(0)?,
                user_id: row.try_get(1)?,
                user_name: row.try_get(2)?,
                content: row.try_get(3)?,
                created_at: row.try_get::<_, f64>(5)? as i64,
                reply_to_id: row.try_get(4)?,
                reply_to_content: None,
                reply_to_user_name: None,
                reply_to_removed: false,
                mentions: Vec::new(),
                timestamp: None,
            });
        }
        loaded.push(room);
    }
    Ok(loaded)
}
