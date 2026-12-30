//! `lib/studio/jam/`: the live jam. `mirror` holds, per track, the last state the hub and this member agreed on; a
//! track that differs from it is sent while this member holds its lock, and rolled back when another does.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use super::app::{App, Cmd, Event};
use super::store::Store;
use super::types::*;
use super::words::Notice;

pub const JAM_MAX_MEMBERS: u32 = 4;
pub const JAM_CODE_LENGTH: usize = 6;
pub const FLUSH_MS: f64 = 150.0;
/// A track frees up this long after its editor's last change.
pub const LOCK_IDLE_MS: f64 = 8_000.0;

pub const C2S_CREATE: &str = "studio:jam:create";
pub const C2S_JOIN: &str = "studio:jam:join";
pub const C2S_LEAVE: &str = "studio:jam:leave";
pub const C2S_LOCK: &str = "studio:jam:lock";
pub const C2S_UNLOCK: &str = "studio:jam:unlock";
pub const C2S_TRACK_SET: &str = "studio:jam:track_set";
pub const C2S_TRACK_REMOVE: &str = "studio:jam:track_remove";
pub const C2S_PATTERN_SET: &str = "studio:jam:pattern_set";
pub const C2S_META: &str = "studio:jam:meta";
pub const S2C_OP: &str = "studio:jam:op";
pub const S2C_PEERS: &str = "studio:jam:peers";
pub const S2C_LOCKS: &str = "studio:jam:locks";
pub const S2C_CLOSED: &str = "studio:jam:closed";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JamStatus {
    #[default]
    Off,
    Connecting,
    Live,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JamPeer {
    pub user_id: String,
    pub name: String,
    pub is_host: bool,
}

/// `JamState`: what the screen shows.
#[derive(Clone, Debug, Default)]
pub struct Jam {
    pub status: JamStatus,
    pub code: Option<String>,
    pub host_user_id: Option<String>,
    pub my_id: Option<String>,
    pub peers: Vec<JamPeer>,
    /// Track id to user id.
    pub locks: BTreeMap<String, String>,
    pub notice: Option<String>,
    /// Why starting or joining failed, in the hub's words.
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct JamTrack {
    pub track: Track,
    pub clips: Vec<Clip>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct JamProject {
    name: String,
    bpm: f64,
    time_signature: [u32; 2],
    master_volume: f64,
    tracks: Vec<JamTrack>,
    patterns: Vec<Pattern>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_signature: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    master_volume: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Op {
    #[serde(rename = "type")]
    kind: String,
    track: Option<Track>,
    clips: Vec<Clip>,
    track_id: String,
    pattern: Option<Pattern>,
    meta: Meta,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Ack {
    ok: bool,
    error: Option<String>,
    holder: Option<String>,
    code: String,
    host_user_id: String,
    project: JamProject,
    peers: Vec<JamPeer>,
    locks: BTreeMap<String, String>,
}

/// What an acknowledgement answers.
#[derive(Debug)]
pub enum Waiting {
    Create,
    Join,
    Lock(String, Option<JamTrack>),
    Set(String, Option<JamTrack>),
    Nothing,
}

/// The shared parts as last looked at.
type Seen = (Rc<Vec<Track>>, Rc<Clips>, Rc<Vec<Pattern>>, String);

/// The sync's own state (the module's variables).
#[derive(Default)]
pub struct Sync {
    mirror: BTreeMap<String, (String, JamTrack)>,
    patterns: BTreeMap<String, String>,
    meta: String,
    inflight: BTreeSet<String>,
    releases: BTreeMap<String, u32>,
    flushing: bool,
    seen: Option<Seen>,
    waiting: BTreeMap<u32, Waiting>,
    next: u32,
    /// The code to join, or None to host.
    joining: Option<String>,
}

fn text(value: &impl Serialize) -> String {
    kit::json::write(value).unwrap_or_default()
}

/// Audio clips point at samples that only one browser has, so audio is not shared.
fn shared_track(track: &Track, clips: &Clips) -> JamTrack {
    JamTrack {
        track: track.clone(),
        clips: track
            .clip_ids
            .iter()
            .filter_map(|id| clips.get(id))
            .filter(|c| c.kind != ClipType::Audio)
            .cloned()
            .collect(),
    }
}

fn local_tracks(s: &Store) -> Vec<JamTrack> {
    s.tracks.iter().filter(|t| t.kind != TrackType::Audio).map(|t| shared_track(t, &s.clips)).collect()
}

fn read_meta(s: &Store) -> String {
    text(&Meta {
        name: Some(s.project_name.clone()),
        bpm: Some(s.bpm),
        time_signature: Some(*s.time_signature),
        master_volume: Some(s.master_volume),
    })
}

fn put_track(s: &mut Store, jt: &JamTrack) {
    let id = &jt.track.id;
    let old: Vec<String> = s.track(id).map(|t| t.clip_ids.clone()).unwrap_or_default();
    let clips = Rc::make_mut(&mut s.clips);
    for cid in old {
        clips.remove(&cid);
    }
    for c in &jt.clips {
        clips.insert(c.clone());
    }
    let tracks = Rc::make_mut(&mut s.tracks);
    match tracks.iter_mut().find(|t| t.id == *id) {
        Some(t) => *t = jt.track.clone(),
        None => tracks.push(jt.track.clone()),
    }
}

fn remove_track(s: &mut Store, track_id: &str) {
    let Some(old) = s.track(track_id).map(|t| t.clip_ids.clone()) else { return };
    let clips = Rc::make_mut(&mut s.clips);
    for cid in old {
        clips.remove(&cid);
    }
    Rc::make_mut(&mut s.tracks).retain(|t| t.id != track_id);
    if s.selected_track_id.as_deref() == Some(track_id) {
        s.selected_track_id = None;
    }
}

impl App {
    fn jam_emit(&mut self, event: &'static str, data: String, waiting: Waiting) {
        self.jam.next += 1;
        let tag = self.jam.next;
        self.jam.waiting.insert(tag, waiting);
        self.queue.push(Cmd::JamEmit { event, data, tag });
    }

    /// Hosts a jam with the open project. Signed-in members only.
    pub fn start_jam(&mut self) {
        self.jam_connect(None);
    }

    /// Joins the room with this code.
    pub fn join_jam(&mut self, code: &str) {
        self.jam_connect(Some(code.trim().to_uppercase()));
    }

    fn jam_connect(&mut self, joining: Option<String>) {
        if self.store.jam.status != JamStatus::Off {
            return;
        }
        let Some(user) = self.user_id.clone() else {
            self.store.jam.error = Some("Sign in to jam".into());
            return;
        };
        self.store.set_jam_status(JamStatus::Connecting);
        self.store.jam.my_id = Some(user);
        self.store.jam.error = None;
        self.jam.joining = joining;
        self.queue.push(Cmd::JamOpen);
    }

    pub fn leave_jam(&mut self) {
        if self.store.jam.status != JamStatus::Off {
            self.queue.push(Cmd::JamEmit { event: C2S_LEAVE, data: "null".into(), tag: 0 });
            self.stop_jam();
        }
    }

    fn stop_jam(&mut self) {
        let next = self.jam.next;
        self.jam = Sync { next, ..Sync::default() };
        self.queue.push(Cmd::JamClose);
        self.store.set_jam_status(JamStatus::Off);
        self.store.jam = Jam { error: self.store.jam.error.take(), ..Jam::default() };
    }

    pub(crate) fn jam_opened(&mut self) {
        match self.jam.joining.clone() {
            None => {
                let s = &self.store;
                #[derive(Serialize)]
                struct Body {
                    project: JamProject,
                }
                let project = JamProject {
                    name: s.project_name.clone(),
                    bpm: s.bpm,
                    time_signature: *s.time_signature,
                    master_volume: s.master_volume,
                    tracks: local_tracks(s),
                    patterns: s.patterns.to_vec(),
                };
                let data = text(&Body { project });
                self.jam_emit(C2S_CREATE, data, Waiting::Create);
            }
            Some(code) => {
                #[derive(Serialize)]
                struct Body {
                    code: String,
                }
                self.jam_emit(C2S_JOIN, text(&Body { code }), Waiting::Join);
            }
        }
    }

    pub(crate) fn jam_lost(&mut self) {
        match self.store.jam.status {
            JamStatus::Live => {
                self.notices.push(Notice::JamLost);
                self.stop_jam();
            }
            JamStatus::Connecting => {
                self.store.jam.error = Some("Not connected".into());
                self.stop_jam();
            }
            JamStatus::Off => {}
        }
    }

    fn reset_mirror(&mut self) {
        let s = &self.store;
        self.jam.patterns = s.patterns.iter().map(|p| (p.id.clone(), text(p))).collect();
        self.jam.mirror = local_tracks(s).into_iter().map(|t| (t.track.id.clone(), (text(&t), t))).collect();
        self.jam.meta = read_meta(s);
        self.jam.seen = Some((s.tracks.clone(), s.clips.clone(), s.patterns.clone(), self.jam.meta.clone()));
    }

    fn enter_jam(&mut self, ack: Ack) {
        self.store.set_jam_status(JamStatus::Live);
        let jam = &mut self.store.jam;
        jam.code = Some(ack.code);
        jam.host_user_id = Some(ack.host_user_id);
        jam.peers = ack.peers;
        jam.locks = ack.locks;
        jam.notice = None;
        self.reset_mirror();
    }

    /// An acknowledgement, or None after 8 s without one.
    pub(crate) fn jam_ack(&mut self, tag: u32, data: Option<&str>) {
        let Some(waiting) = self.jam.waiting.remove(&tag) else { return };
        let ack: Ack = match data.and_then(kit::json::read) {
            Some(ack) => ack,
            None => Ack { error: Some("No response".into()), ..Ack::default() },
        };
        match waiting {
            Waiting::Create => {
                if ack.ok {
                    self.enter_jam(ack);
                } else {
                    self.store.jam.error = ack.error;
                    self.stop_jam();
                }
            }
            Waiting::Join => {
                if !ack.ok {
                    self.store.jam.error = ack.error;
                    self.stop_jam();
                    return;
                }
                // Joining replaces the open project, so a copy of the member's own work is kept first.
                if !self.store.tracks.is_empty() {
                    self.backup_local();
                }
                let project = &ack.project;
                let mut tracks = Vec::new();
                let mut clips = Vec::new();
                for jt in &project.tracks {
                    tracks.push(jt.track.clone());
                    clips.extend(jt.clips.iter().cloned());
                }
                let loaded = Project {
                    id: format!("jam-{}", ack.code),
                    name: project.name.clone(),
                    bpm: project.bpm,
                    time_signature: project.time_signature,
                    tracks,
                    clips: clips.into_iter().collect(),
                    patterns: project.patterns.clone(),
                    master_volume: project.master_volume,
                    ..Project::default()
                };
                self.store.set_project(&loaded, &loaded.name);
                self.enter_jam(ack);
            }
            Waiting::Lock(track_id, next) => {
                if ack.ok {
                    self.send_track(track_id, next);
                } else {
                    let reason = match ack.holder {
                        Some(holder) => format!("{holder} is editing that track"),
                        None => "That track is locked".into(),
                    };
                    self.rollback(&track_id, reason);
                    self.track_done(&track_id);
                }
            }
            Waiting::Set(track_id, next) => {
                if ack.ok {
                    match next {
                        Some(next) => drop(self.jam.mirror.insert(track_id.clone(), (text(&next), next))),
                        None => drop(self.jam.mirror.remove(&track_id)),
                    }
                    let turn = self.jam.releases.entry(track_id.clone()).or_default();
                    *turn += 1;
                    let turn = *turn;
                    self.queue.push(Cmd::Later(LOCK_IDLE_MS, Event::JamRelease(track_id.clone(), turn)));
                } else {
                    self.rollback(&track_id, ack.error.unwrap_or_else(|| "Change rejected".into()));
                }
                self.track_done(&track_id);
            }
            Waiting::Nothing => {}
        }
    }

    fn track_done(&mut self, track_id: &str) {
        self.jam.inflight.remove(track_id);
        // The track may have changed again while the request was in flight.
        self.schedule_jam_flush();
    }

    fn rollback(&mut self, track_id: &str, reason: String) {
        match self.jam.mirror.get(track_id) {
            Some((_, jt)) => put_track(&mut self.store, &jt.clone()),
            None => remove_track(&mut self.store, track_id),
        }
        self.store.jam.notice = Some(reason.clone());
        self.notices.push(Notice::JamRefused(reason));
    }

    fn send_track(&mut self, track_id: String, next: Option<JamTrack>) {
        match next {
            Some(next) => {
                let data = text(&next);
                self.jam_emit(C2S_TRACK_SET, data, Waiting::Set(track_id, Some(next)));
            }
            None => {
                #[derive(Serialize)]
                #[serde(rename_all = "camelCase")]
                struct Body<'a> {
                    track_id: &'a str,
                }
                let data = text(&Body { track_id: &track_id });
                self.jam_emit(C2S_TRACK_REMOVE, data, Waiting::Set(track_id, None));
            }
        }
    }

    fn push_track(&mut self, track_id: String, next: Option<JamTrack>) {
        if !self.jam.inflight.insert(track_id.clone()) {
            return;
        }
        let mine = self.store.jam.locks.get(&track_id) == self.store.jam.my_id.as_ref();
        if self.jam.mirror.contains_key(&track_id) && !mine {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                track_id: &'a str,
            }
            let data = text(&Body { track_id: &track_id });
            self.jam_emit(C2S_LOCK, data, Waiting::Lock(track_id, next));
        } else {
            self.send_track(track_id, next);
        }
    }

    pub(crate) fn jam_release(&mut self, track_id: &str, turn: u32) {
        if self.jam.releases.get(track_id) == Some(&turn)
            && self.store.jam.locks.get(track_id) == self.store.jam.my_id.as_ref()
        {
            #[derive(Serialize)]
            #[serde(rename_all = "camelCase")]
            struct Body<'a> {
                track_id: &'a str,
            }
            self.jam_emit(C2S_UNLOCK, text(&Body { track_id }), Waiting::Nothing);
        }
    }

    fn schedule_jam_flush(&mut self) {
        if !self.jam.flushing && self.store.jam.status == JamStatus::Live {
            self.jam.flushing = true;
            self.queue.push(Cmd::Later(FLUSH_MS, Event::JamFlush));
        }
    }

    /// After every update: a shared part that changed is sent soon.
    pub(crate) fn watch_jam(&mut self) {
        if self.store.jam.status != JamStatus::Live {
            return;
        }
        let meta = read_meta(&self.store);
        let s = &self.store;
        let same = self.jam.seen.as_ref().is_some_and(|(t, c, p, m)| {
            Rc::ptr_eq(t, &s.tracks) && Rc::ptr_eq(c, &s.clips) && Rc::ptr_eq(p, &s.patterns) && *m == meta
        });
        if !same {
            self.jam.seen = Some((s.tracks.clone(), s.clips.clone(), s.patterns.clone(), meta));
            self.schedule_jam_flush();
        }
    }

    pub(crate) fn jam_flush(&mut self) {
        self.jam.flushing = false;
        if self.store.jam.status != JamStatus::Live {
            return;
        }
        let local = local_tracks(&self.store);
        let gone: Vec<String> =
            self.jam.mirror.keys().filter(|id| !local.iter().any(|t| t.track.id == **id)).cloned().collect();
        for jt in local {
            let id = jt.track.id.clone();
            if self.jam.mirror.get(&id).is_none_or(|(key, _)| *key != text(&jt)) {
                self.push_track(id, Some(jt));
            }
        }
        for id in gone {
            self.push_track(id, None);
        }
        let patterns = self.store.patterns.clone();
        for p in patterns.iter() {
            let key = text(p);
            if self.jam.patterns.get(&p.id) == Some(&key) {
                continue;
            }
            self.jam.patterns.insert(p.id.clone(), key);
            #[derive(Serialize)]
            struct Body<'a> {
                pattern: &'a Pattern,
            }
            self.jam_emit(C2S_PATTERN_SET, text(&Body { pattern: p }), Waiting::Nothing);
        }
        let meta = read_meta(&self.store);
        if meta != self.jam.meta && self.store.jam.my_id == self.store.jam.host_user_id {
            self.jam.meta = meta.clone();
            self.jam_emit(C2S_META, meta, Waiting::Nothing);
        }
    }

    /// An event from the hub.
    pub(crate) fn jam_heard(&mut self, name: &str, data: &str) {
        match name {
            S2C_PEERS => self.store.jam.peers = kit::json::read(data).unwrap_or_default(),
            S2C_LOCKS => self.store.jam.locks = kit::json::read(data).unwrap_or_default(),
            S2C_CLOSED => {
                self.notices.push(Notice::JamEnded);
                self.stop_jam();
            }
            S2C_OP => {
                if let Some(op) = kit::json::read::<Op>(data) {
                    self.apply_op(op);
                }
            }
            _ => {}
        }
    }

    fn apply_op(&mut self, op: Op) {
        match op.kind.as_str() {
            "track_set" => {
                let Some(track) = op.track else { return };
                let id = track.id.clone();
                put_track(&mut self.store, &JamTrack { track, clips: op.clips });
                if let Some(local) = local_tracks(&self.store).into_iter().find(|t| t.track.id == id) {
                    self.jam.mirror.insert(id, (text(&local), local));
                }
            }
            "track_remove" => {
                remove_track(&mut self.store, &op.track_id);
                self.jam.mirror.remove(&op.track_id);
            }
            "pattern_set" => {
                let Some(pattern) = op.pattern else { return };
                self.jam.patterns.insert(pattern.id.clone(), text(&pattern));
                let patterns = Rc::make_mut(&mut self.store.patterns);
                match patterns.iter_mut().find(|p| p.id == pattern.id) {
                    Some(p) => *p = pattern,
                    None => patterns.push(pattern),
                }
            }
            _ => {
                let m = op.meta;
                let s = &mut self.store;
                if let Some(name) = m.name {
                    s.project_name = name;
                }
                if let Some(bpm) = m.bpm {
                    s.bpm = bpm;
                }
                if let Some(signature) = m.time_signature {
                    s.time_signature = Rc::new(signature);
                }
                if let Some(volume) = m.master_volume {
                    s.master_volume = volume;
                }
                self.jam.meta = read_meta(&self.store);
            }
        }
    }
}
