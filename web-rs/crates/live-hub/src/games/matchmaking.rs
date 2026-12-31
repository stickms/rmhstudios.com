//! `server/socket-server/handlers/matchmaking.ts` and `../matchmaking.ts`: one queue for each game, whose group gets
//! its room as a party does. How the search widens is `lib/matchmaking/bands.ts`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use socketioxide::socket::Sid;

use crate::hub::{Hub, Who, now, user_room};
use crate::limit::Rule;
use crate::log;

/// The handler's rows of `SOCKET_RATE_LIMITS`: event, most, window in ms.
pub const RULES: &[Rule] = &[("queue:join", 20, 60_000), ("queue:leave", 30, 60_000), ("queue:peek", 60, 60_000)];

/// The first part of the names of its events (`family:…`).
pub const FAMILIES: &[&str] = &["queue"];

const TICK: Duration = Duration::from_secs(2);
const HISTORY: usize = 20;
/// `BASE_RATING`.
const BASE_RATING: i32 = 1000;

/// From when in a search a spread of rating holds. None for anybody.
type Bands = &'static [(u64, Option<i32>)];
const BANDS: Bands = &[(0, Some(100)), (15_000, Some(200)), (45_000, Some(400)), (90_000, None)];
const TABLE_BANDS: Bands = &[(0, Some(200)), (10_000, Some(500)), (30_000, None)];

/// The fewest and most of a match, and how the search widens.
fn config(game: &str) -> (usize, usize, Bands) {
    let most = super::party::most_for(game).unwrap_or(2);
    (2, most, if game == "holdem" { TABLE_BANDS } else { BANDS })
}

#[derive(Clone)]
struct Entry {
    key: String,
    members: Vec<(String, Option<String>)>,
    rating: i32,
    joined: u64,
    sockets: HashSet<Sid>,
}

#[derive(Default)]
struct Queue {
    /// In the order they came.
    entries: Vec<Entry>,
    waits: Vec<u64>,
    /// The number of the loop that ticks it.
    timer: Option<u64>,
    /// A tick is waiting for its room.
    ticking: bool,
}

impl Queue {
    fn searching(&self) -> usize {
        self.entries.iter().map(|e| e.members.len()).sum()
    }

    /// The median of the last waits, or nothing when there are too few to mean anything.
    fn estimate(&self) -> Option<u64> {
        let mut sorted = self.waits.clone();
        sorted.sort_unstable();
        let mid = sorted.len() / 2;
        (sorted.len() >= 5).then(|| match sorted.len() % 2 {
            1 => sorted[mid],
            _ => (sorted[mid - 1] + sorted[mid]).div_ceil(2),
        })
    }
}

/// What it keeps in memory.
#[derive(Default)]
pub struct State {
    queues: HashMap<String, Queue>,
    /// Which queue a key is in.
    game_of: HashMap<String, String>,
    /// Keys taken out for a room still being made: one that leaves meanwhile is not put back.
    in_flight: HashMap<String, String>,
    /// What each socket was added under.
    keys_of: HashMap<Sid, HashSet<String>>,
}

impl State {
    fn told(&self, game: &str, key: &str, at: u64) -> Option<Value> {
        let queue = self.queues.get(game)?;
        let entry = queue.entries.iter().find(|e| e.key == key)?;
        let mut by_wait: Vec<&Entry> = queue.entries.iter().collect();
        by_wait.sort_by_key(|e| e.joined);
        let position = by_wait.iter().position(|e| e.key == key)?;
        Some(json!({
            "game": game, "position": position, "searching": queue.searching(),
            "estimateMs": queue.estimate(), "spread": spread(config(game).2, at.saturating_sub(entry.joined)),
        }))
    }

    fn leave(&mut self, key: &str) {
        self.in_flight.remove(key);
        let Some(game) = self.game_of.remove(key) else { return };
        let Some(queue) = self.queues.get_mut(&game) else { return };
        queue.entries.retain(|e| e.key != key);
        if queue.entries.is_empty() {
            queue.timer = None;
        }
    }

    fn drop_socket(&mut self, sid: Sid) {
        for key in self.keys_of.remove(&sid).unwrap_or_default() {
            let Some(game) = self.game_of.get(&key).cloned() else { continue };
            let Some(queue) = self.queues.get_mut(&game) else { continue };
            let Some(at) = queue.entries.iter().position(|e| e.key == key) else { continue };
            if !queue.entries[at].sockets.remove(&sid) {
                continue;
            }
            if queue.entries[at].sockets.is_empty() {
                queue.entries.remove(at);
                self.game_of.remove(&key);
            }
            if queue.entries.is_empty() {
                queue.timer = None;
            }
        }
    }
}

fn spread(bands: Bands, waited: u64) -> Option<i32> {
    bands.iter().rev().find(|(after, _)| waited >= *after).unwrap_or(&bands[0]).1
}

/// `pickGroup`: seeded by who has waited longest, parties never split. Each is (rating, waited, size).
fn pick(queue: &[(i32, u64, usize)], least: usize, most: usize, bands: Bands) -> Option<Vec<usize>> {
    let mut by_wait: Vec<usize> = (0..queue.len()).collect();
    by_wait.sort_by_key(|&i| std::cmp::Reverse(queue[i].1));
    for &seed in &by_wait {
        let (rating, waited, mut seats) = queue[seed];
        if seats > most {
            continue;
        }
        let mut group = vec![seed];
        for &other in &by_wait {
            let (theirs, their_wait, size) = queue[other];
            if other == seed || seats >= most || seats + size > most {
                continue;
            }
            // The wider of the two bands.
            let eligible = match (spread(bands, waited), spread(bands, their_wait)) {
                (Some(a), Some(b)) => (i64::from(rating) - i64::from(theirs)).abs() <= i64::from(a.max(b)),
                _ => true,
            };
            if eligible {
                group.push(other);
                seats += size;
            }
        }
        if seats >= least {
            return Some(group);
        }
    }
    None
}

fn ensure_ticking(hub: &Arc<Hub>, game: &str) {
    let serial = {
        let mut world = hub.world();
        let serial = world.serial();
        let queue = world.games.matchmaking.queues.entry(game.to_owned()).or_default();
        if queue.timer.is_some() {
            return;
        }
        queue.timer = Some(serial);
        serial
    };
    let (hub, game) = (hub.clone(), game.to_owned());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(TICK).await;
            if hub.world().games.matchmaking.queues.get(&game).and_then(|q| q.timer) != Some(serial) {
                return;
            }
            tick(&hub, &game).await;
        }
    });
}

/// Forms at most one match, then tells everybody still searching where they stand.
async fn tick(hub: &Arc<Hub>, game: &str) {
    let at = now();
    let group: Option<Vec<Entry>> = {
        let state = &mut hub.world().games.matchmaking;
        let Some(queue) = state.queues.get_mut(game) else { return };
        if queue.ticking {
            return;
        }
        if queue.entries.is_empty() {
            queue.timer = None;
            return;
        }
        let (least, most, bands) = config(game);
        let candidates: Vec<_> =
            queue.entries.iter().map(|e| (e.rating, at.saturating_sub(e.joined), e.members.len())).collect();
        pick(&candidates, least, most, bands).map(|picked| {
            // Out before the wait, so no other tick seats them.
            let group: Vec<Entry> = picked.iter().map(|&i| queue.entries[i].clone()).collect();
            queue.entries.retain(|e| group.iter().all(|g| g.key != e.key));
            queue.ticking = true;
            for entry in &group {
                state.game_of.remove(&entry.key);
                state.in_flight.insert(entry.key.clone(), game.to_owned());
            }
            group
        })
    };

    if let Some(group) = group {
        let members: Vec<_> = group.iter().flat_map(|e| e.members.clone()).collect();
        let made = super::party::make_room(hub, game, &members).await;
        let mut again = false;
        {
            let state = &mut hub.world().games.matchmaking;
            let queue = state.queues.entry(game.to_owned()).or_default();
            queue.ticking = false;
            if made.is_some() {
                queue.waits.extend(group.iter().map(|e| at.saturating_sub(e.joined)));
                let over = queue.waits.len().saturating_sub(HISTORY);
                queue.waits.drain(..over);
            } else {
                // Back in, but only who is still searching, with the sockets still there.
                for entry in &group {
                    let key = &entry.key;
                    if state.in_flight.get(key).is_none_or(|g| g != game) || state.game_of.contains_key(key) {
                        continue;
                    }
                    let mut entry = entry.clone();
                    entry.sockets.retain(|sid| state.keys_of.get(sid).is_some_and(|k| k.contains(key)));
                    if !entry.sockets.is_empty() {
                        state.game_of.insert(key.clone(), game.to_owned());
                        queue.entries.push(entry);
                    }
                }
                again = !queue.entries.is_empty();
            }
            for entry in &group {
                if state.in_flight.get(&entry.key).is_some_and(|g| g == game) {
                    state.in_flight.remove(&entry.key);
                }
            }
        }
        match &made {
            Some(code) => {
                for entry in &group {
                    for (user, _) in &entry.members {
                        // Each gets their own ticket.
                        let Some(token) = super::party::ticket(&entry.key, user, game, code) else { continue };
                        let told = json!({ "game": game, "roomId": code, "token": token });
                        hub.to_room(&user_room(user), "queue:matched", &told);
                    }
                }
                log::info("mm_matched", json!({ "game": game, "roomId": code, "groups": group.len() }));
            }
            None => log::warn("mm_room_failed", json!({ "game": game })),
        }
        if again {
            ensure_ticking(hub, game);
        }
    }

    let told: Vec<(Vec<Sid>, Value)> = {
        let state = &mut hub.world().games.matchmaking;
        let Some(queue) = state.queues.get_mut(game) else { return };
        if queue.entries.is_empty() {
            queue.timer = None;
        }
        let queue = &state.queues[game];
        queue
            .entries
            .iter()
            .filter_map(|e| Some((e.sockets.iter().copied().collect(), state.told(game, &e.key, now())?)))
            .collect()
    };
    for (sockets, state) in told {
        for socket in sockets.into_iter().filter_map(|sid| hub.socket(sid)) {
            let _ = socket.emit("queue:state", &state);
        }
    }
}

/// Their rating, or the base one. A read that fails is no reason to refuse a match.
async fn rating(hub: &Hub, user: &str, game: &str) -> i32 {
    match hub.store.rating(user, game).await {
        Ok(rating) => rating.unwrap_or(BASE_RATING),
        Err(error) => {
            log::warn("mm_rating_lookup_failed", json!({ "game": game, "error": format!("{error:?}") }));
            BASE_RATING
        }
    }
}

pub async fn event(hub: &Arc<Hub>, who: Who, event: &str, data: Value) {
    if !RULES.iter().any(|rule| rule.0 == event) || !hub.allowed(&who, event) {
        return;
    }
    let user = match who.user_id() {
        "" => format!("guest:{}", who.sid()),
        id => id.to_owned(),
    };
    let game = data["game"].as_str().unwrap_or_default().to_owned();
    match event {
        "queue:join" => join(hub, &who, user, &game).await,
        "queue:leave" => {
            let key = super::party::led_by(hub, &user).map_or(user, |party| party.0);
            hub.world().games.matchmaking.leave(&key);
        }
        "queue:peek" => {
            if super::party::most_for(&game).is_none() {
                return;
            }
            let told = {
                let world = hub.world();
                let queue = world.games.matchmaking.queues.get(&game);
                json!({
                    "game": game,
                    "searching": queue.map_or(0, Queue::searching),
                    "estimateMs": queue.and_then(Queue::estimate),
                })
            };
            who.emit("queue:stats", &told);
        }
        _ => {}
    }
}

fn refuse(who: &Who, message: &str) {
    who.emit("queue:error", &json!({ "message": message }));
}

/// A party queues as one entry. Joining again keeps the wait already served.
async fn join(hub: &Arc<Hub>, who: &Who, user: String, game: &str) {
    let Some(most) = super::party::most_for(game) else { return refuse(who, "That game cannot be queued for yet") };
    let name = who.member.as_ref().map(|m| m.name.clone());
    let (key, members) = super::party::led_by(hub, &user).unwrap_or_else(|| (user.clone(), vec![(user.clone(), name)]));
    if members.len() > most {
        return refuse(who, &format!("Your party is too big for this game (max {most})"));
    }
    // The best of the group's, not their average.
    let mut best = i32::MIN;
    for (member, _) in &members {
        best = best.max(rating(hub, member, game).await);
    }
    let mut sockets = HashSet::new();
    for (member, _) in &members {
        if *member == user {
            sockets.extend(hub.socket(who.sid()).map(|s| s.id));
        } else {
            sockets.extend(hub.sockets_in(&user_room(member)).iter().map(|s| s.id));
        }
    }
    if sockets.is_empty() {
        return;
    }
    let size = members.len();
    let told = {
        let state = &mut hub.world().games.matchmaking;
        if state.game_of.get(&key).is_some_and(|g| g != game) {
            state.leave(&key);
        }
        let queue = state.queues.entry(game.to_owned()).or_default();
        for sid in &sockets {
            state.keys_of.entry(*sid).or_default().insert(key.clone());
        }
        match queue.entries.iter_mut().find(|e| e.key == key) {
            Some(entry) => entry.sockets.extend(sockets),
            None => queue.entries.push(Entry { key: key.clone(), members, rating: best, joined: now(), sockets }),
        }
        state.game_of.insert(key.clone(), game.to_owned());
        state.told(game, &key, now())
    };
    ensure_ticking(hub, game);
    if let Some(told) = told {
        who.emit("queue:state", &told);
    }
    log::info("mm_joined", json!({ "game": game, "size": size }));
}

pub fn disconnect(hub: &Arc<Hub>, who: &Who) {
    hub.world().games.matchmaking.drop_socket(who.sid());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_is_seeded_by_the_longest_wait_and_widens() {
        assert_eq!(pick(&[(1000, 0, 1), (1300, 0, 1)], 2, 2, BANDS), None);
        assert_eq!(pick(&[(1000, 0, 1), (1300, 45_000, 1)], 2, 2, BANDS), Some(vec![1, 0]));
        assert_eq!(pick(&[(1000, 1, 3), (1000, 0, 2), (1000, 0, 1)], 2, 4, BANDS), Some(vec![0, 2]));
    }
}
