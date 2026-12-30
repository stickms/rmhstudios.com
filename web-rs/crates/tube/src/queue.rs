//! `server/rmhtube/media-queue.ts`: the video queue.

use std::sync::Arc;

use indexmap::IndexSet;
use serde_json::json;

use crate::config::MAX_QUEUE_SIZE;
use crate::hub::{App, Hub};
use crate::playback;
use crate::pure::media::{self, Live, Parsed, Thrown};
use crate::pure::playlist;
use crate::pure::sync::Mode;
use crate::rooms::{Item, Room, broadcast, broadcast_from, refuse};
use crate::sio::{Io, User};
use crate::store::{self, Write};
use crate::{js, log, probe};

const HISTORY_LIMIT: usize = 50;

fn fallback_title(media: &Parsed) -> String {
    let id = media.id.as_deref();
    match media.media_type {
        "youtube" => id.map_or_else(|| "YouTube playlist".to_owned(), |id| format!("YouTube · {id}")),
        "twitch" => id.map_or_else(|| "Twitch".to_owned(), |id| format!("Twitch · {id}")),
        "vimeo" => id.map_or_else(|| "Vimeo".to_owned(), |id| format!("Vimeo · {id}")),
        _ => "Video".to_owned(),
    }
}

/// `title || label || fallback`, cut to 256.
fn title_of(title: Option<&str>, media: &Parsed) -> String {
    let title = title
        .filter(|t| !t.is_empty())
        .or(media.label.as_deref().filter(|l| !l.is_empty()))
        .map_or_else(|| fallback_title(media), str::to_owned);
    js::head(&title, 256)
}

fn item(media: Parsed, title: String, duration: Option<f64>, thumbnail: Option<String>, user: &User, now: i64) -> Item {
    Item {
        id: js::nanoid(12),
        url: media.url,
        media_type: media.media_type.to_owned(),
        title,
        duration,
        thumbnail_url: thumbnail,
        added_by: user.id.clone(),
        added_by_name: user.name.clone(),
        added_at: now,
        position: 0,
        live: media.live_hint == Live::Live,
        subtitles: Vec::new(),
    }
}

/// `currentIndex` points at whatever is playing, after any change of the queue.
fn reindex(room: &mut Room) {
    for (i, item) in room.queue.iter_mut().enumerate() {
        item.position = i as i32;
    }
    match &room.current {
        None => room.current_index = -1,
        Some(current) => {
            if let Some(at) = room.queue.iter().position(|q| q.id == current.id) {
                room.current_index = at as i64;
            }
        }
    }
    room.sync_current();
}

fn broadcast_queue(io: &mut Io, room: &mut Room) {
    broadcast_from(
        io,
        room,
        "QUEUE_REORDERED",
        |room| json!({ "queue": room.items(), "currentIndex": room.current_index }),
    );
}

fn positions(room: &Room) -> Write {
    Write::Positions {
        ids: room.queue.iter().map(|q| q.id.clone()).collect(),
        positions: room.queue.iter().map(|q| q.position).collect(),
    }
}

fn play_at(io: &mut Io, room: &mut Room, index: i64) {
    let Some(item) = usize::try_from(index).ok().and_then(|i| room.queue.get(i)) else { return };
    room.current = Some(item.clone());
    room.current_index = index;
    room.last_activity = js::now();
    // The fresh anchor travels with the item, in one message.
    let video = playback::media_changed(io, room);
    broadcast_from(io, room, "NOW_PLAYING", |room| {
        json!({
            "item": room.current.as_ref().map(|item| room.item(item)),
            "index": room.current_index,
            "videoState": video,
        })
    });
    log::info("now_playing", json!({ "roomId": room.id, "index": index }));
}

impl Hub {
    /// The member, their room, and whether the queue is theirs to add to.
    fn may_add(&mut self, sid: &str) -> Option<(User, String)> {
        let user = self.user(sid)?;
        let id = self.room_id_of(&user.id)?;
        let room = &self.rooms[&id];
        if room.host != user.id && !room.settings.allow_member_queue {
            refuse(&mut self.io, sid, "NOT_HOST", "Only the host can add to the queue.");
            return None;
        }
        Some((user, id))
    }

    pub fn queue_add(&mut self, app: &Arc<App>, sid: &str, url: String, title: Option<String>) {
        let Some((user, id)) = self.may_add(sid) else { return };
        if self.rooms[&id].queue.len() >= MAX_QUEUE_SIZE {
            refuse(&mut self.io, sid, "QUEUE_FULL", "Queue is full.");
            return;
        }
        match media::parse(&url) {
            Err(Thrown) => {}
            Ok(Some(media)) => self.finish_add(app, sid, &id, &user, Some(media), title),
            Ok(None) => {
                // Neither the provider nor the extension says what it is: the host is asked.
                let serial = self.rooms[&id].serial;
                let (app, sid) = (app.clone(), sid.to_owned());
                tokio::spawn(async move {
                    let Ok(media) = probe::probe(&url).await else { return };
                    let mut hub = app.lock();
                    if hub.room_id_of(&user.id).as_ref() != Some(&id) || hub.rooms[&id].serial != serial {
                        return;
                    }
                    let room = &hub.rooms[&id];
                    // The host may have closed the queue while the probe was out.
                    if room.host != user.id && !room.settings.allow_member_queue {
                        refuse(&mut hub.io, &sid, "NOT_HOST", "Only the host can add to the queue.");
                        return;
                    }
                    if room.queue.len() >= MAX_QUEUE_SIZE {
                        refuse(&mut hub.io, &sid, "QUEUE_FULL", "Queue is full.");
                        return;
                    }
                    hub.finish_add(&app, &sid, &id, &user, media, title);
                });
            }
        }
    }

    fn finish_add(
        &mut self,
        app: &Arc<App>,
        sid: &str,
        id: &str,
        user: &User,
        media: Option<Parsed>,
        title: Option<String>,
    ) {
        let Some(media) = media else {
            let message = "That link isn't a video we can play. Use YouTube, Twitch, Vimeo, or any direct video/audio \
                           file or HLS/DASH stream link.";
            refuse(&mut self.io, sid, "INVALID_URL", message);
            return;
        };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        let now = js::now();
        let title = title_of(title.as_deref(), &media);
        let thumbnail = media.thumbnail_url.clone();
        let mut added = item(media, title, None, thumbnail, user, now);
        added.position = room.queue.len() as i32;
        room.queue.push(added.clone());
        room.last_activity = now;
        broadcast_from(io, room, "QUEUE_ITEM_ADDED", |room| json!({ "item": room.item(&added) }));
        log::info("queue_item_added", json!({ "roomId": id, "userId": user.id, "mediaType": added.media_type }));
        app.write(Write::QueueAdd { room: id.to_owned(), items: vec![added] });
        if room.current.is_none() && room.settings.auto_play {
            let last = room.queue.len() as i64 - 1;
            play_at(io, room, last);
        }
    }

    /// A saved playlist in one step: the hub reads it and checks the socket's own member against it.
    pub fn add_playlist(&mut self, app: &Arc<App>, sid: &str, playlist_id: String) {
        let Some((user, id)) = self.may_add(sid) else { return };
        let remaining = playlist::remaining(self.rooms[&id].queue.len());
        if remaining == 0 {
            refuse(&mut self.io, sid, "QUEUE_FULL", "Queue is full.");
            return;
        }
        let serial = self.rooms[&id].serial;
        let (app, sid) = (app.clone(), sid.to_owned());
        tokio::spawn(async move {
            let found = store::playlist(&app.db, &playlist_id, &user.id, playlist::fetch_limit(remaining)).await;
            let mut hub = app.lock();
            let found = match found {
                Ok(Some(found)) => found,
                Ok(None) => {
                    refuse(&mut hub.io, &sid, "PLAYLIST_NOT_FOUND", "Playlist not found.");
                    return;
                }
                Err(error) => {
                    log::error("playlist_queue_read_failed", json!({ "roomId": id, "error": error.to_string() }));
                    refuse(&mut hub.io, &sid, "INTERNAL_ERROR", "An internal error occurred.");
                    return;
                }
            };
            // Plan against what is true now.
            if hub.room_id_of(&user.id).as_ref() != Some(&id) || hub.rooms[&id].serial != serial {
                return;
            }
            let room = &hub.rooms[&id];
            if room.host != user.id && !room.settings.allow_member_queue {
                refuse(&mut hub.io, &sid, "NOT_HOST", "Only the host can add to the queue.");
                return;
            }
            let remaining = playlist::remaining(room.queue.len());
            let Ok((accepted, outcome)) = playlist::plan(found.rows, remaining, found.item_count) else { return };
            if !accepted.is_empty() {
                let Hub { rooms, io, .. } = &mut *hub;
                let Some(room) = rooms.get_mut(&id) else { return };
                let now = js::now();
                let first = room.queue.len() as i64;
                let added: Vec<Item> = accepted
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let title = title_of(Some(&p.title), &p.media);
                        let mut added =
                            item(p.media, title, p.duration_sec.map(|s| s as f64), p.thumbnail_url, &user, now);
                        added.position = (first + i as i64) as i32;
                        added
                    })
                    .collect();
                room.queue.extend(added.iter().cloned());
                room.last_activity = now;
                broadcast_from(io, room, "QUEUE_PLAYLIST_ADDED", |room| {
                    json!({
                        "items": added.iter().map(|item| room.item(item)).collect::<Vec<_>>(),
                        "userName": user.name,
                        "playlistName": found.name,
                        "count": added.len(),
                    })
                });
                log::info("queue_playlist_added", json!({ "roomId": id, "userId": user.id, "added": added.len() }));
                app.write(Write::QueueAdd { room: id.clone(), items: added });
                if room.current.is_none() && room.settings.auto_play {
                    play_at(io, room, first);
                }
            }
            hub.io.emit(&sid, "rmhtube:queue:playlist_result", &outcome);
        });
    }

    /// What the leader's player learned that the link could not say.
    pub fn queue_meta(
        &mut self,
        app: &Arc<App>,
        sid: &str,
        id_of_item: &str,
        duration: Option<Option<f64>>,
        live: Option<bool>,
        title: Option<String>,
    ) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if room.leader != user.id {
            return;
        }
        let Some(found) = room.find_item(id_of_item) else { return };
        let mut patch = serde_json::Map::new();
        patch.insert("itemId".to_owned(), json!(found.id));
        let duration = duration.filter(|duration| *duration != found.duration);
        let live = live.filter(|live| *live != found.live);
        let title = title.filter(|title| !title.is_empty() && *title != found.title).map(|t| js::head(&t, 256));
        if let Some(duration) = duration {
            patch.insert("duration".to_owned(), json!(duration));
        }
        if let Some(live) = live {
            patch.insert("live".to_owned(), json!(live));
        }
        if let Some(title) = &title {
            patch.insert("title".to_owned(), json!(title));
        }
        if patch.len() == 1 {
            return;
        }
        let changes_row = duration.is_some() || title.is_some();
        room.change_item(id_of_item, |item| {
            if let Some(duration) = duration {
                item.duration = duration;
            }
            if let Some(live) = live {
                item.live = live;
            }
            if let Some(title) = title {
                item.title = title;
            }
        });
        // Liveness decides how the whole room synchronises.
        if let Some(live) = live
            && room.current.as_ref().is_some_and(|c| c.id == id_of_item)
        {
            playback::set_mode(io, room, if live { Mode::Live } else { Mode::Vod });
        }
        broadcast(io, room, "QUEUE_ITEM_META", &patch);
        if changes_row && let Some(item) = room.find_item(id_of_item) {
            app.write(Write::QueueMeta { id: item.id.clone(), duration: item.duration, title: item.title.clone() });
        }
    }

    pub fn queue_remove(&mut self, app: &Arc<App>, sid: &str, item_id: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(at) = room.queue.iter().position(|q| q.id == item_id) else { return };
        if room.host != user.id && room.queue[at].added_by != user.id {
            refuse(io, sid, "NOT_HOST", "You can only remove your own items.");
            return;
        }
        let was_current = room.current.as_ref().is_some_and(|c| c.id == item_id);
        room.queue.remove(at);
        if was_current {
            // The pointer waits just before the slot, so the next advance plays what moved into it.
            room.current_index = at as i64 - 1;
        } else if at as i64 <= room.current_index {
            room.current_index -= 1;
        }
        for (i, item) in room.queue.iter_mut().enumerate() {
            item.position = i as i32;
        }
        room.sync_current();
        room.last_activity = js::now();
        broadcast(io, room, "QUEUE_ITEM_REMOVED", &json!({ "itemId": item_id, "currentIndex": room.current_index }));
        app.write(Write::QueueRemove { id: item_id.to_owned() });
        app.write(positions(room));
    }

    /// The member's room when they lead it, with the refusal the queue gives when they do not (or are in none).
    fn queue_leader(&mut self, sid: &str, refusal: &str) -> Option<String> {
        let user = self.user(sid)?;
        match self.room_id_of(&user.id) {
            Some(id) if self.rooms[&id].leader == user.id => Some(id),
            _ => {
                refuse(&mut self.io, sid, "NOT_LEADER", refusal);
                None
            }
        }
    }

    pub fn reorder(&mut self, app: &Arc<App>, sid: &str, item_id: &str, position: i64) {
        let Some(id) = self.queue_leader(sid, "Only the leader can reorder the queue.") else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        let Some(at) = room.queue.iter().position(|q| q.id == item_id) else { return };
        let to = position.clamp(0, room.queue.len() as i64 - 1) as usize;
        let item = room.queue.remove(at);
        room.queue.insert(to, item);
        reindex(room);
        room.last_activity = js::now();
        broadcast_queue(io, room);
        app.write(positions(room));
    }

    pub fn play_item(&mut self, sid: &str, item_id: &str) {
        let Some(id) = self.queue_leader(sid, "Only the leader can select a video.") else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if let Some(at) = room.queue.iter().position(|q| q.id == item_id) {
            play_at(io, room, at as i64);
        }
    }

    pub fn skip(&mut self, app: &Arc<App>, sid: &str, item_id: Option<&str>) {
        let Some(id) = self.queue_leader(sid, "Only the leader can skip.") else { return };
        // A skip that names an item skips that one alone, however often it arrives.
        if let Some(named) = item_id.filter(|named| !named.is_empty())
            && self.rooms[&id].current.as_ref().is_none_or(|c| c.id != named)
        {
            return;
        }
        self.advance(app, &id);
    }

    pub fn vote_skip(&mut self, app: &Arc<App>, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if !room.settings.allow_member_skip {
            refuse(io, sid, "NOT_HOST", "Vote-to-skip is disabled.");
            return;
        }
        if room.current.is_none() {
            return;
        }
        room.skip_votes.insert(user.id.clone());
        let active = room.connected();
        let needed = active.div_ceil(2);
        let update = json!({ "voters": room.skip_votes, "votesNeeded": needed, "totalMembers": active });
        broadcast(io, room, "VOTE_SKIP_UPDATED", &update);
        if room.skip_votes.len() >= needed {
            broadcast(io, room, "VOTE_SKIP_PASSED", &json!({}));
            self.advance(app, &id);
        }
    }

    pub fn vote(&mut self, app: &Arc<App>, sid: &str, item_id: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if !room.settings.queue_voting {
            refuse(io, sid, "VOTING_DISABLED", "Queue voting is disabled.");
            return;
        }
        if !room.queue.iter().any(|q| q.id == item_id) {
            refuse(io, sid, "ITEM_NOT_FOUND", "Queue item not found.");
            return;
        }
        let voters: &mut IndexSet<String> = room.queue_votes.entry(item_id.to_owned()).or_default();
        if !voters.shift_remove(&user.id) {
            voters.insert(user.id.clone());
        }
        let update = json!({ "itemId": item_id, "votes": voters.len(), "voters": voters });
        room.last_activity = js::now();
        broadcast(io, room, "QUEUE_VOTE_UPDATED", &update);

        // The part not yet played, most votes first; ties keep their order.
        let start = usize::try_from(room.current_index + 1).unwrap_or(0);
        if room.settings.auto_sort_by_votes && start < room.queue.len() {
            let votes = &room.queue_votes;
            room.queue[start..].sort_by_key(|item| std::cmp::Reverse(votes.get(&item.id).map_or(0, IndexSet::len)));
            reindex(room);
            broadcast_queue(io, room);
            app.write(positions(room));
        }
    }

    pub fn shuffle(&mut self, app: &Arc<App>, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if room.leader != user.id {
            refuse(io, sid, "NOT_LEADER", "Only the leader can shuffle the queue.");
            return;
        }
        let start = usize::try_from(room.current_index + 1).unwrap_or(0);
        if start >= room.queue.len() {
            return;
        }
        for i in (start + 1..room.queue.len()).rev() {
            room.queue.swap(i, start + js::below(i - start + 1));
        }
        reindex(room);
        room.last_activity = js::now();
        broadcast_queue(io, room);
        app.write(positions(room));
    }

    pub fn reaction(&mut self, app: &Arc<App>, sid: &str, emoji: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        self.note_reaction(app, &id, &user.id);
        let args = crate::sio::args(
            "rmhtube:reaction:broadcast",
            &json!({ "userId": user.id, "userName": user.name, "emoji": emoji }),
        );
        self.io.to_room(&id, args, Some(sid), js::now());
    }

    pub fn advance(&mut self, app: &Arc<App>, id: &str) {
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        room.skip_votes.clear();
        if let Some(current) = room.current.clone() {
            let item_id = current.id.clone();
            room.played.push(current);
            if room.played.len() > HISTORY_LIMIT {
                room.played.drain(..room.played.len() - HISTORY_LIMIT);
            }
            broadcast_from(
                io,
                room,
                "QUEUE_HISTORY_UPDATED",
                |room| json!({ "playedItems": room.played.iter().map(|item| room.item(item)).collect::<Vec<_>>() }),
            );
            app.write(Write::Played { id: item_id });
        }
        let next = room.current_index + 1;
        if next < room.queue.len() as i64 {
            play_at(io, room, next);
        } else if room.settings.loop_queue && !room.queue.is_empty() {
            play_at(io, room, 0);
        } else {
            room.current = None;
            room.current_index = -1;
            let video = playback::media_changed(io, room);
            broadcast(io, room, "PLAYBACK_ENDED", &json!({ "videoState": video }));
            log::info("queue_exhausted", json!({ "roomId": id }));
        }
    }
}
