//! `server/rmhtube/sync-engine.ts`: the room's timeline.

use serde_json::{Value, json};

use crate::config::{PEER_WAIT_COOLDOWN_MS, PEER_WAIT_MAX_MS};
use crate::hub::{App, Hub};
use crate::pure::media;
use crate::pure::sync::{self, Mode, VideoState};
use crate::rooms::Room;
use crate::sio::Io;
use crate::{js, log};

const SYNC_STATE: &str = "rmhtube:sync:state";
/// How far the leader's own stamp may sit from ours before it is not believed.
const SKEW_TOLERANCE_MS: f64 = 5_000.0;

fn broadcast_state(io: &mut Io, room: &Room, now: i64) {
    io.emit_room(&room.id, SYNC_STATE, &sync::reanchor(&room.video, now));
}

/// Every change of the timeline: one new revision, sent to the room.
fn set_state(io: &mut Io, room: &mut Room, now: i64, patch: impl FnOnce(&mut VideoState)) {
    patch(&mut room.video);
    room.video.updated_at = now;
    room.video.rev += 1;
    broadcast_state(io, room, now);
}

#[derive(serde::Serialize)]
struct Waiting {
    peers: Vec<Value>,
    since: i64,
}

/// The peers the room holds for, sent only when the set has changed.
fn broadcast_waiting(io: &mut Io, room: &mut Room) {
    let members: Vec<_> = room.peer_wait.stalled.keys().filter_map(|id| room.members.get(id)).collect();
    let mut ids: Vec<&str> = members.iter().map(|m| m.user_id.as_str()).collect();
    ids.sort_by_key(|id| id.encode_utf16().collect::<Vec<_>>());
    let signature = ids.join(",");
    if signature == room.peer_wait.signature {
        return;
    }
    let peers: Vec<Value> = members.iter().map(|m| json!({ "userId": m.user_id, "userName": m.user_name })).collect();
    room.peer_wait.signature = signature;
    let waiting =
        (!peers.is_empty()).then(|| Waiting { peers, since: room.peer_wait.started_at.unwrap_or_else(js::now) });
    io.emit_room(&room.id, "rmhtube:peers:waiting", &waiting);
}

fn end_wait(io: &mut Io, room: &mut Room, reason: &str, now: i64) {
    // A leader who paused during a wait means it.
    let resume = room.peer_wait.resume_after && reason != "leader_paused" && !room.video.playing;
    room.peer_wait.started_at = None;
    room.peer_wait.resume_after = false;
    room.peer_wait.stalled.clear();
    if resume {
        let time = sync::extrapolate(&room.video, now);
        set_state(io, room, now, |v| {
            v.current_time = time;
            v.playing = true;
        });
    }
    broadcast_waiting(io, room);
    log::info("peer_wait_ended", json!({ "roomId": room.id, "reason": reason, "resumed": resume }));
}

fn evaluate_wait(io: &mut Io, room: &mut Room, now: i64) {
    if !room.settings.wait_for_slow_peers || room.current.is_none() {
        if room.peer_wait.started_at.is_some() {
            end_wait(io, room, "disabled", now);
        }
        return;
    }
    let members = &room.members;
    room.peer_wait.stalled.retain(|id, _| members.get(id).is_some_and(|m| m.connected));
    let stalled = !room.peer_wait.stalled.is_empty();

    let Some(started) = room.peer_wait.started_at else {
        if stalled && room.video.playing && now >= room.peer_wait.cooldown_until {
            room.peer_wait.started_at = Some(now);
            room.peer_wait.resume_after = true;
            let time = sync::extrapolate(&room.video, now);
            set_state(io, room, now, |v| {
                v.current_time = time;
                v.playing = false;
            });
            log::info("peer_wait_started", json!({ "roomId": room.id, "peers": room.peer_wait.stalled.len() }));
        }
        broadcast_waiting(io, room);
        return;
    };
    if !stalled {
        end_wait(io, room, "recovered", now);
    } else if now - started >= PEER_WAIT_MAX_MS {
        // One connection that never recovers must not hold the party all evening.
        room.peer_wait.cooldown_until = now + PEER_WAIT_COOLDOWN_MS;
        end_wait(io, room, "timeout", now);
    } else {
        broadcast_waiting(io, room);
    }
}

/// Position sync or live mirroring, once the leader's player knows which the item is.
pub fn set_mode(io: &mut Io, room: &mut Room, mode: Mode) {
    if room.video.mode == mode {
        return;
    }
    let now = js::now();
    set_state(io, room, now, |v| {
        v.mode = mode;
        if mode == Mode::Live {
            v.current_time = 0.0;
        }
    });
    if mode == Mode::Live && room.peer_wait.started_at.is_some() {
        end_wait(io, room, "live", now);
    }
    log::info("sync_mode_changed", json!({ "roomId": room.id, "mode": mode }));
}

/// The playing item changed: the fresh anchor, to travel with it.
pub fn media_changed(io: &mut Io, room: &mut Room) -> VideoState {
    let now = js::now();
    let mode = if room.current.as_ref().is_some_and(|item| item.live) { Mode::Live } else { Mode::Vod };
    let start = match &room.current {
        Some(item) if mode == Mode::Vod => media::start_offset(&item.url),
        _ => 0.0,
    };
    room.video = VideoState { current_time: start, rev: room.video.rev + 1, ..sync::initial(now, mode) };
    room.peer_wait.stalled.clear();
    room.peer_wait.started_at = None;
    room.peer_wait.resume_after = false;
    room.peer_wait.cooldown_until = 0;
    broadcast_waiting(io, room);
    room.video
}

impl Hub {
    /// The room of this socket, when its member leads it.
    fn leading(&self, sid: &str) -> Option<String> {
        let user = self.user(sid)?;
        let id = self.room_id_of(&user.id)?;
        (self.rooms[&id].leader == user.id).then_some(id)
    }

    fn lead(&mut self, sid: &str, act: impl FnOnce(&mut Io, &mut Room, i64)) {
        let Some(id) = self.leading(sid) else { return };
        let Hub { rooms, io, .. } = self;
        if let Some(room) = rooms.get_mut(&id) {
            act(io, room, js::now());
        }
    }

    pub fn ping(&mut self, sid: &str, client_time: f64) {
        self.io.emit(sid, "rmhtube:sync:pong", &json!({ "clientTime": client_time, "serverTime": js::now() }));
    }

    pub fn sync_request(&mut self, sid: &str) {
        let Some(user) = self.user(sid) else { return };
        let Some(room) = self.room_id_of(&user.id).map(|id| &self.rooms[&id]) else { return };
        if room.current.is_some() {
            self.io.emit(sid, SYNC_STATE, &sync::reanchor(&room.video, js::now()));
        }
    }

    #[allow(clippy::fn_params_excessive_bools)]
    pub fn host_state(
        &mut self,
        sid: &str,
        playing: bool,
        time: f64,
        rate: f64,
        stamp: f64,
        stalled: bool,
        live: bool,
    ) {
        self.lead(sid, |io, room, now| {
            let anchored = if (now as f64 - stamp).abs() <= SKEW_TOLERANCE_MS { stamp as i64 } else { now };
            let before = room.video;
            let mode = if live { Mode::Live } else { Mode::Vod };
            // While holding for slow peers only an explicit play edge ends the wait.
            let playing = room.peer_wait.started_at.is_none() && playing;
            let changed = before.playing != playing
                || before.mode != mode
                || before.stalled != stalled
                || (before.playback_rate - rate).abs() > 0.01;
            room.video = VideoState {
                mode,
                playing,
                current_time: time,
                playback_rate: rate,
                updated_at: anchored,
                stalled,
                rev: before.rev + u64::from(changed),
            };
            if changed {
                broadcast_state(io, room, now);
            }
        });
    }

    /// Where a play or pause happened: the leader's frame if it sent one, on a timeline that has frames.
    fn edge(room: &Room, time: Option<f64>, now: i64) -> f64 {
        match time {
            Some(time) if room.video.mode == Mode::Vod => time,
            _ => sync::extrapolate(&room.video, now),
        }
    }

    pub fn play(&mut self, sid: &str, time: Option<f64>) {
        self.lead(sid, |io, room, now| {
            let at = Self::edge(room, time, now);
            set_state(io, room, now, |v| {
                v.current_time = at;
                v.playing = true;
                v.stalled = false;
            });
            room.last_activity = now;
            if room.peer_wait.started_at.is_some() {
                end_wait(io, room, "leader_played", now);
            } else if !room.peer_wait.stalled.is_empty() {
                room.peer_wait.stalled.clear();
                broadcast_waiting(io, room);
            }
        });
    }

    pub fn pause(&mut self, sid: &str, time: Option<f64>) {
        self.lead(sid, |io, room, now| {
            let at = Self::edge(room, time, now);
            set_state(io, room, now, |v| {
                v.current_time = at;
                v.playing = false;
            });
            room.last_activity = now;
            if room.peer_wait.started_at.is_some() {
                end_wait(io, room, "leader_paused", now);
            }
        });
    }

    pub fn seek(&mut self, sid: &str, time: f64) {
        self.lead(sid, |io, room, now| {
            if room.video.mode == Mode::Live {
                return;
            }
            set_state(io, room, now, |v| {
                v.current_time = time;
                v.stalled = false;
            });
            room.last_activity = now;
        });
    }

    pub fn set_speed(&mut self, sid: &str, speed: f64) {
        self.lead(sid, |io, room, now| {
            let at = sync::extrapolate(&room.video, now);
            set_state(io, room, now, |v| {
                v.current_time = at;
                v.playback_rate = speed;
            });
            room.last_activity = now;
        });
    }

    pub fn stall(&mut self, sid: &str, stalled: bool) {
        let Some(user) = self.user(sid) else { return };
        let Some(id) = self.room_id_of(&user.id) else { return };
        let Hub { rooms, io, .. } = self;
        let Some(room) = rooms.get_mut(&id) else { return };
        if !room.members.contains_key(&user.id) {
            return;
        }
        if stalled {
            room.peer_wait.stalled.entry(user.id.clone()).or_insert_with(js::now);
        } else {
            room.peer_wait.stalled.shift_remove(&user.id);
        }
        evaluate_wait(io, room, js::now());
    }

    /// The heartbeat: end waits, move on from what has run out, and say where each room is.
    pub fn heartbeat(&mut self, app: &std::sync::Arc<App>) {
        if self.shutting_down {
            return;
        }
        let now = js::now();
        let ids: Vec<String> = self.rooms.values().filter(|r| r.current.is_some()).map(|r| r.id.clone()).collect();
        for id in ids {
            let Hub { rooms, io, .. } = self;
            let Some(room) = rooms.get_mut(&id) else { continue };
            if room.peer_wait.started_at.is_some() {
                evaluate_wait(io, room, now);
            }
            let Some(item) = &room.current else { continue };
            let video = &room.video;
            let overrun = video.mode == Mode::Vod
                && video.playing
                && !video.stalled
                && item.duration.is_some_and(|duration| {
                    duration > 0.0 && sync::extrapolate(video, now) >= duration + app.cfg.end_grace_s
                });
            if overrun {
                log::info("auto_advance_overrun", json!({ "roomId": id, "itemId": item.id }));
                self.advance(app, &id);
                continue;
            }
            if room.members.len() > 1 {
                io.volatile_room(&id, SYNC_STATE, &sync::reanchor(&room.video, now));
            }
        }
    }
}
