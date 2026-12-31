//! `server/rmhtube/stats-recorder.ts`: a member's watch statistics.
//!
//! A delta is cleared only after its write commits, and only by what that write carried. Nothing is recorded for a
//! member who paused, nothing is written for one who asked to be deleted or was, and a delta from before a Clear is
//! dropped.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::json;

use crate::db::{self, Db, Error};
use crate::hub::{App, Hub};
use crate::{js, log};

const FLUSH_INTERVAL_MS: i64 = 60_000;
/// One sample never credits more than this.
const MAX_SAMPLE_MS: i64 = 15_000;
const REMAINDER_TTL_MS: i64 = 10 * 60_000;
const MAX_DELTAS: usize = 5_000;
const CONCURRENCY: usize = 8;
const DAY_MS: i64 = 86_400_000;
/// Days of per-day minutes kept, today included.
const RETENTION_DAYS: i64 = 90;

const VIDEOS: usize = 0;
const CREATED: usize = 1;
const JOINED: usize = 2;
const MESSAGES: usize = 3;
const REACTIONS: usize = 4;

#[derive(Clone, Default)]
pub struct Delta {
    /// UTC day to milliseconds not yet written.
    days: HashMap<String, i64>,
    counts: [i32; 5],
    started_at: i64,
    touched_at: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub days: Vec<(String, i32)>,
    pub minutes: i32,
    /// Videos, rooms created, rooms joined, messages, reactions.
    pub counts: [i32; 5],
}

impl Delta {
    fn snapshot(&self) -> Snapshot {
        let mut days: Vec<(String, i32)> = self
            .days
            .iter()
            .map(|(day, ms)| (day.clone(), (ms / 60_000) as i32))
            .filter(|(_, minutes)| *minutes > 0)
            .collect();
        days.sort();
        let minutes = days.iter().map(|(_, minutes)| minutes).sum();
        Snapshot { days, minutes, counts: self.counts }
    }

    /// Takes back what was written; what came in during the write stays.
    fn subtract(&mut self, written: &Snapshot) {
        for (day, minutes) in &written.days {
            let left = self.days.get(day).copied().unwrap_or(0) - i64::from(*minutes) * 60_000;
            if left > 0 {
                self.days.insert(day.clone(), left);
            } else {
                self.days.remove(day);
            }
        }
        for (mine, written) in self.counts.iter_mut().zip(written.counts) {
            *mine -= written;
        }
    }

    fn drained(&self) -> bool {
        self.days.is_empty() && self.counts == [0; 5]
    }
}

/// What waits for a member's pause flag to be read.
enum Held {
    Created,
    Joined(String),
    Message,
    Reaction,
}

#[derive(Default)]
struct Session {
    /// Item and member to milliseconds present while it played.
    played: HashMap<(String, String), i64>,
    watched: HashSet<(String, String)>,
}

#[derive(Default)]
pub struct Stats {
    deltas: indexmap::IndexMap<String, Delta>,
    /// Paused, and when that was read.
    pause: HashMap<String, (bool, i64)>,
    loading: HashMap<String, Vec<Held>>,
    sessions: HashMap<String, Session>,
    joined_today: HashMap<String, (String, HashSet<String>)>,
    cleaned_on: HashMap<String, String>,
    last_sample: i64,
}

impl Stats {
    pub fn starting(&mut self) {
        self.last_sample = js::now();
    }

    fn delta(&mut self, user: &str, now: i64) -> &mut Delta {
        if !self.deltas.contains_key(user) {
            // A database outage keeps deltas for the next flush: the one least touched goes first.
            if self.deltas.len() >= MAX_DELTAS
                && let Some(oldest) = self.deltas.iter().min_by_key(|(_, d)| d.touched_at).map(|(id, _)| id.clone())
            {
                self.deltas.shift_remove(&oldest);
            }
            self.deltas.insert(user.to_owned(), Delta { started_at: now, touched_at: now, ..Delta::default() });
        }
        let delta = &mut self.deltas[user];
        delta.touched_at = now;
        delta
    }

    fn apply(&mut self, user: &str, held: Held) {
        let now = js::now();
        let at = match held {
            Held::Created => CREATED,
            Held::Message => MESSAGES,
            Held::Reaction => REACTIONS,
            Held::Joined(room) => {
                // A room counts once a day.
                let today = js::utc_day(now);
                let entry = self.joined_today.entry(user.to_owned()).or_default();
                if entry.0 != today {
                    *entry = (today, HashSet::new());
                }
                if !entry.1.insert(room) {
                    return;
                }
                JOINED
            }
        };
        self.delta(user, now).counts[at] += 1;
    }

    /// True when a read of the flag has to be started.
    fn wait(&mut self, user: &str, held: Option<Held>) -> bool {
        let start = !self.loading.contains_key(user);
        self.loading.entry(user.to_owned()).or_default().extend(held);
        start
    }

    fn loaded(&mut self, user: &str, read: Option<bool>) {
        if let Some(paused) = read {
            self.pause.insert(user.to_owned(), (paused, js::now()));
        }
        let held = self.loading.remove(user).unwrap_or_default();
        if self.pause.get(user).is_some_and(|(paused, _)| !paused) {
            for one in held {
                self.apply(user, one);
            }
        }
    }

    /// Credits the time since the last sample to everybody present in a room that is playing.
    pub fn sample(&mut self, hub_rooms: &indexmap::IndexMap<String, crate::rooms::Room>, now: i64) -> Vec<String> {
        let dt = if self.last_sample == 0 { 0 } else { (now - self.last_sample).clamp(0, MAX_SAMPLE_MS) };
        self.last_sample = now;
        let day = js::utc_day(now);
        let mut credited = HashSet::new();
        let mut unknown = Vec::new();
        for room in hub_rooms.values() {
            let Some(item) = &room.current else { continue };
            if !room.video.playing || room.video.stalled {
                continue;
            }
            for member in room.members.values().filter(|m| m.connected && !m.user_id.is_empty()) {
                let user = &member.user_id;
                // Recorded only when the flag is known, and off.
                let paused = match self.pause.get(user) {
                    None => {
                        unknown.push(user.clone());
                        continue;
                    }
                    Some((paused, at)) => {
                        if now - at > FLUSH_INTERVAL_MS {
                            unknown.push(user.clone());
                        }
                        *paused
                    }
                };
                if paused {
                    continue;
                }
                let key = (item.id.clone(), user.clone());
                let session = self.sessions.entry(room.id.clone()).or_default();
                let played = session.played.entry(key.clone()).or_insert(0);
                *played += dt;
                let seconds = *played as f64 / 1000.0;
                // Half of a known length, or two minutes of one that is not.
                let seen = seconds > 0.0
                    && match item.duration {
                        Some(length) if length > 0.0 => seconds >= length * 0.5,
                        _ => seconds >= 120.0,
                    };
                let fresh = seen && session.watched.insert(key);
                let delta = self.delta(user, now);
                // One member in two rooms is one person watching.
                if credited.insert(user.clone()) {
                    *delta.days.entry(day.clone()).or_insert(0) += dt;
                }
                delta.counts[VIDEOS] += i32::from(fresh);
            }
        }
        self.sessions.retain(|id, _| hub_rooms.contains_key(id));
        unknown
    }
}

async fn read_paused(database: &Db, user: &str) -> Result<bool, Error> {
    let rows =
        database.query(r#"SELECT "paused" FROM "rmhtube_user_stats" WHERE "userId" = $1"#, &[db::text(&user)]).await?;
    Ok(rows.first().map(|row| row.try_get(0)).transpose()?.unwrap_or(false))
}

pub fn load_pause(app: &Arc<App>, user: String) {
    let app = app.clone();
    tokio::spawn(async move {
        let read = read_paused(&app.db, &user).await;
        if let Err(error) = &read {
            log::error("rmhtube_stats_pause_read_failed", json!({ "userId": user, "error": error.to_string() }));
        }
        app.lock().stats.loaded(&user, read.ok());
    });
}

impl Hub {
    fn stats_fresh(&mut self, app: &Arc<App>, user: &str, held: Held) {
        if self.stats.wait(user, Some(held)) {
            load_pause(app, user.to_owned());
        }
    }

    /// The cached flag, read again in the background once it is a minute old.
    fn stats_cached(&mut self, app: &Arc<App>, user: &str, held: Held) {
        match self.stats.pause.get(user).copied() {
            Some((paused, at)) => {
                if js::now() - at > FLUSH_INTERVAL_MS && self.stats.wait(user, None) {
                    load_pause(app, user.to_owned());
                }
                if !paused {
                    self.stats.apply(user, held);
                }
            }
            None => self.stats_fresh(app, user, held),
        }
    }

    pub fn stats_room_created(&mut self, app: &Arc<App>, user: &str) {
        self.stats_fresh(app, user, Held::Created);
    }
    pub fn stats_member_joined(&mut self, app: &Arc<App>, room: &str, user: &str) {
        self.stats_fresh(app, user, Held::Joined(room.to_owned()));
    }
    pub fn stats_message_sent(&mut self, app: &Arc<App>, user: &str) {
        self.stats_cached(app, user, Held::Message);
    }
    pub fn stats_reaction_used(&mut self, app: &Arc<App>, user: &str) {
        self.stats_cached(app, user, Held::Reaction);
    }
    pub fn stats_room_closed(&mut self, app: &Arc<App>, room: &str) {
        self.stats.sessions.remove(room);
        let app = app.clone();
        tokio::spawn(async move {
            // One flush at a time: with one in flight there is nothing to add.
            if let Ok(_one) = app.stats_flush.try_lock() {
                flush_held(&app).await;
            }
        });
    }

    pub fn sample(&mut self, app: &Arc<App>) {
        let Hub { stats, rooms, .. } = self;
        for user in stats.sample(rooms, js::now()) {
            if stats.wait(&user, None) {
                load_pause(app, user);
            }
        }
    }
}

struct Standing {
    live: HashSet<String>,
    rows: HashMap<String, (bool, Option<i64>)>,
}

async fn standing(database: &Db, ids: &[String]) -> Result<Standing, Error> {
    let users = database
        .query(
            r#"SELECT "id", "banReason", "deletionScheduledAt" IS NOT NULL FROM "user" WHERE "id" = ANY($1)"#,
            &[db::texts(&ids)],
        )
        .await?;
    let mut live = HashSet::new();
    for row in &users {
        let id: String = row.try_get(0)?;
        let reason: Option<String> = row.try_get(1)?;
        let deleting: bool = row.try_get(2)?;
        // `isDeletedAccount`, and an account on its way out.
        if !deleting && reason.as_deref() != Some("account_deleted") && id != "deleted-user" {
            live.insert(id);
        }
    }
    let found = database
        .query(
            r#"SELECT "userId", "paused", (extract(epoch from "clearedAt") * 1000)::float8
                 FROM "rmhtube_user_stats" WHERE "userId" = ANY($1)"#,
            &[db::texts(&ids)],
        )
        .await?;
    let mut rows = HashMap::new();
    for row in &found {
        let cleared: Option<f64> = row.try_get(2)?;
        rows.insert(row.try_get::<_, String>(0)?, (row.try_get(1)?, cleared.map(|ms| ms as i64)));
    }
    Ok(Standing { live, rows })
}

/// One member's write, in one transaction.
async fn write(database: &Db, user: &str, snapshot: &Snapshot, cutoff: Option<&str>) -> Result<(), Error> {
    let tx = database.begin().await?;
    let now = js::now() as f64;
    let [videos, created, joined, messages, reactions] = snapshot.counts;
    tx.query(
        r#"INSERT INTO "rmhtube_user_stats" AS s ("userId", "totalWatchTimeMinutes", "videosWatched", "roomsCreated",
                  "roomsJoined", "messagesSent", "reactionsUsed", "updatedAt")
           VALUES ($1, $2, $3, $4, $5, $6, $7, to_timestamp($8 / 1000) at time zone 'utc')
           ON CONFLICT ("userId") DO UPDATE SET
                  "totalWatchTimeMinutes" = s."totalWatchTimeMinutes" + EXCLUDED."totalWatchTimeMinutes",
                  "videosWatched" = s."videosWatched" + EXCLUDED."videosWatched",
                  "roomsCreated" = s."roomsCreated" + EXCLUDED."roomsCreated",
                  "roomsJoined" = s."roomsJoined" + EXCLUDED."roomsJoined",
                  "messagesSent" = s."messagesSent" + EXCLUDED."messagesSent",
                  "reactionsUsed" = s."reactionsUsed" + EXCLUDED."reactionsUsed",
                  "updatedAt" = EXCLUDED."updatedAt""#,
        &[
            db::text(&user),
            db::int(&snapshot.minutes),
            db::int(&videos),
            db::int(&created),
            db::int(&joined),
            db::int(&messages),
            db::int(&reactions),
            db::float(&now),
        ],
    )
    .await?;
    for (day, minutes) in &snapshot.days {
        tx.query(
            r#"INSERT INTO "rmhtube_watch_day" AS d ("userId", "day", "minutes") VALUES ($1, $2, $3)
               ON CONFLICT ("userId", "day") DO UPDATE SET "minutes" = d."minutes" + EXCLUDED."minutes""#,
            &[db::text(&user), db::text(day), db::int(minutes)],
        )
        .await?;
    }
    if let Some(cutoff) = cutoff {
        tx.query(
            r#"DELETE FROM "rmhtube_watch_day" WHERE "userId" = $1 AND "day" < $2"#,
            &[db::text(&user), db::text(&cutoff)],
        )
        .await?;
    }
    tx.commit().await
}

/// Writes every held delta. The caller holds `app.stats_flush`.
pub async fn flush_held(app: &App) {
    let now = js::now();
    let ids: Vec<String> = {
        let mut hub = app.lock();
        let stats = &mut hub.stats;
        let today = js::utc_day(now);
        let deltas = &stats.deltas;
        stats.pause.retain(|id, (_, at)| now - *at <= 10 * FLUSH_INTERVAL_MS || deltas.contains_key(id));
        stats.joined_today.retain(|_, (day, _)| *day == today);
        stats.cleaned_on.retain(|_, day| *day == today);
        stats.deltas.keys().cloned().collect()
    };
    if ids.is_empty() {
        return;
    }
    let found = match standing(&app.db, &ids).await {
        Ok(found) => found,
        Err(error) => {
            log::error("rmhtube_stats_flush_failed", json!({ "error": error.to_string() }));
            return;
        }
    };
    let today = js::utc_day(now);
    let cutoff = js::utc_day(now - (RETENTION_DAYS - 1) * DAY_MS);

    let writable: Vec<(String, i64, Snapshot, bool)> = {
        let mut hub = app.lock();
        let stats = &mut hub.stats;
        for (user, (paused, _)) in &found.rows {
            stats.pause.insert(user.clone(), (*paused, now));
        }
        let mut writable = Vec::new();
        for user in &ids {
            let Some(delta) = stats.deltas.get(user) else { continue };
            let row = found.rows.get(user);
            // Deleted or deleting, paused since, or from before the member's Clear: never written.
            let never = !found.live.contains(user)
                || row.is_some_and(|(paused, cleared)| *paused || cleared.is_some_and(|at| at > delta.started_at));
            if never {
                stats.deltas.shift_remove(user);
                continue;
            }
            let snapshot = delta.snapshot();
            if snapshot.minutes == 0 && snapshot.counts == [0; 5] {
                if now - delta.touched_at > REMAINDER_TTL_MS {
                    stats.deltas.shift_remove(user);
                }
                continue;
            }
            let clean = stats.cleaned_on.get(user) != Some(&today);
            writable.push((user.clone(), delta.started_at, snapshot, clean));
        }
        writable
    };

    for chunk in writable.chunks(CONCURRENCY) {
        let writes = chunk.iter().map(|(user, started, snapshot, clean)| {
            let cutoff = clean.then_some(cutoff.as_str());
            let today = &today;
            async move {
                if let Err(error) = write(&app.db, user, snapshot, cutoff).await {
                    // Nothing is taken back: the next flush carries it.
                    log::error("rmhtube_stats_write_failed", json!({ "userId": user, "error": error.to_string() }));
                    return;
                }
                let mut hub = app.lock();
                let stats = &mut hub.stats;
                if *clean {
                    stats.cleaned_on.insert(user.clone(), today.clone());
                }
                if let Some(delta) = stats.deltas.get_mut(user).filter(|delta| delta.started_at == *started) {
                    delta.subtract(snapshot);
                    if delta.drained() {
                        stats.deltas.shift_remove(user);
                    }
                }
            }
        });
        futures_util::future::join_all(writes).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_written_is_taken_back() {
        let mut delta = Delta::default();
        delta.days.insert("2026-12-30".into(), 150_000);
        delta.counts[MESSAGES] = 2;
        let written = delta.snapshot();
        assert_eq!((written.minutes, written.counts[MESSAGES]), (2, 2));
        *delta.days.get_mut("2026-12-30").unwrap() += 5_000;
        delta.counts[MESSAGES] += 1;
        delta.subtract(&written);
        assert_eq!((delta.days["2026-12-30"], delta.counts[MESSAGES]), (35_000, 1));
    }
}
