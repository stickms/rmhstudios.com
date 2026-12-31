//! `server/rmhtube/party-handler.ts`: predictions, bingo and the heat of a video. Points are a session's, never coins.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::json;

use crate::hub::{App, Hub};
use crate::pure::party::{self, Bingo, Choice, HEAT_BUCKET_SEC, Pick, Prediction, Status, Winner};
use crate::pure::{bingo, sync};
use crate::rooms::{Room, refuse};
use crate::{js, log, store};

const MOST_BUFFERED: usize = 2_000;
const MOST_TAPS: usize = 20_000;
const CHUNK: usize = 1000;

fn points<'a>(room: &'a mut Room, user: &str) -> &'a mut party::Points {
    let name = room.members.get(user).map_or_else(|| "Viewer".to_owned(), |m| m.user_name.clone());
    room.party.points.entry(user.to_owned()).or_insert(party::Points { name, points: party::START_POINTS })
}

impl Hub {
    /// The member, their room, and whether they host it.
    fn party_of(&self, sid: &str) -> Option<(String, String, bool)> {
        let user = self.user(sid)?;
        let id = self.room_id_of(&user.id)?;
        let host = self.rooms[&id].host == user.id;
        Some((user.id, id, host))
    }

    fn party_host(&mut self, sid: &str) -> Option<String> {
        let (_, id, host) = self.party_of(sid)?;
        if !host {
            refuse(&mut self.io, sid, "NOT_HOST", "Only the host can do that.");
            return None;
        }
        Some(id)
    }

    fn publish(&mut self, id: &str) {
        let Hub { rooms, io, .. } = self;
        if let Some(room) = rooms.get(id) {
            io.emit_room(&room.id, "rmhtube:party:state", &room.party);
        }
    }

    pub fn party_sync(&mut self, sid: &str) {
        let Some((user, id, _)) = self.party_of(sid) else { return };
        if let Some(room) = self.rooms.get_mut(&id) {
            points(room, &user);
        }
        self.publish(&id);
    }

    pub fn predict_open(&mut self, sid: &str, question: String) {
        let Some(id) = self.party_host(sid) else { return };
        let Some(room) = self.rooms.get_mut(&id) else { return };
        if room.party.prediction.as_ref().is_some_and(|p| p.status == Status::Open) {
            refuse(&mut self.io, sid, "PREDICTION_OPEN", "Resolve the open prediction first.");
            return;
        }
        room.party.prediction = Some(Prediction {
            id: js::nanoid(8),
            question,
            status: Status::Open,
            outcome: None,
            picks: Default::default(),
        });
        self.publish(&id);
    }

    pub fn predict_pick(&mut self, sid: &str, choice: Choice, stake: i64) {
        let Some((user, id, _)) = self.party_of(sid) else { return };
        let Some(room) = self.rooms.get_mut(&id) else { return };
        let open = room.party.prediction.as_ref().filter(|p| p.status == Status::Open);
        if open.is_none_or(|p| p.picks.contains_key(&user)) {
            return;
        }
        let mine = points(room, &user);
        if stake > mine.points {
            refuse(&mut self.io, sid, "NOT_ENOUGH_POINTS", "Not enough points.");
            return;
        }
        mine.points -= stake;
        if let Some(prediction) = &mut room.party.prediction {
            prediction.picks.insert(user, Pick { choice, points: stake });
        }
        self.publish(&id);
    }

    pub fn predict_resolve(&mut self, sid: &str, outcome: Option<Choice>) {
        let Some(id) = self.party_host(sid) else { return };
        let Some(room) = self.rooms.get_mut(&id) else { return };
        let Some(prediction) = room.party.prediction.as_mut().filter(|p| p.status == Status::Open) else { return };
        for (user, paid) in party::settle(&prediction.picks, outcome) {
            if let Some(row) = room.party.points.get_mut(&user) {
                row.points += paid;
            }
        }
        prediction.status = if outcome.is_none() { Status::Cancelled } else { Status::Resolved };
        prediction.outcome = outcome;
        self.publish(&id);
    }

    pub fn bingo_start(&mut self, sid: &str, pool: &[String]) {
        let Some(id) = self.party_host(sid) else { return };
        let mut pool = bingo::normalize(pool);
        pool.truncate(party::BINGO_MAX_POOL);
        if pool.len() < party::BINGO_MIN_POOL {
            refuse(&mut self.io, sid, "POOL_TOO_SMALL", "Bingo needs at least 24 different squares.");
            return;
        }
        if let Some(room) = self.rooms.get_mut(&id) {
            room.party.bingo = Some(Bingo { pool, seed: js::nanoid(10), called: Vec::new(), winner: None });
        }
        self.publish(&id);
    }

    pub fn bingo_call(&mut self, sid: &str, square: String) {
        let Some(id) = self.party_host(sid) else { return };
        let Some(board) = self.rooms.get_mut(&id).and_then(|r| r.party.bingo.as_mut()) else { return };
        if board.winner.is_some() || !board.pool.contains(&square) {
            return;
        }
        match board.called.iter().position(|called| *called == square) {
            Some(at) => {
                board.called.remove(at);
            }
            None => board.called.push(square),
        }
        self.publish(&id);
    }

    /// The claimant's card is made again here: the client's idea of a line is never read.
    pub fn bingo_claim(&mut self, sid: &str) {
        let Some((user, id, _)) = self.party_of(sid) else { return };
        let Some(room) = self.rooms.get_mut(&id) else { return };
        let Some(board) = room.party.bingo.as_mut().filter(|b| b.winner.is_none()) else { return };
        let called: HashSet<&str> = board.called.iter().map(String::as_str).collect();
        if !bingo::verify(&board.pool, &board.seed, &user, &called) {
            refuse(&mut self.io, sid, "NO_BINGO", "No complete line yet.");
            return;
        }
        let name = room.members.get(&user).map_or_else(|| "Viewer".to_owned(), |m| m.user_name.clone());
        board.winner = Some(Winner { user_id: user, name });
        self.publish(&id);
    }

    pub fn bingo_end(&mut self, sid: &str) {
        let Some(id) = self.party_host(sid) else { return };
        if let Some(room) = self.rooms.get_mut(&id) {
            room.party.bingo = None;
        }
        self.publish(&id);
    }

    /// One tap: a member counts once in a bucket of the playing item, however much they send there.
    fn tally(&mut self, id: &str, user: &str, at: f64) {
        if self.heat.len() >= MOST_BUFFERED {
            return;
        }
        let Hub { rooms, heat, .. } = self;
        let Some(room) = rooms.get_mut(id) else { return };
        let Some(item) = room.current.as_ref().filter(|item| !item.live) else { return };
        let bucket = (at.max(0.0) / HEAT_BUCKET_SEC).floor() as i64;
        if room.heat_taps.as_ref().is_none_or(|(of, _)| *of != item.id) {
            room.heat_taps = Some((item.id.clone(), HashSet::new()));
        }
        let Some((_, seen)) = &mut room.heat_taps else { return };
        let tap = format!("{user}|{bucket}");
        if seen.len() >= MOST_TAPS || !seen.insert(tap) {
            return;
        }
        *heat.entry((bucket, party::media_key(&item.url))).or_insert(0) += 1;
    }

    pub fn note_reaction(&mut self, app: &Arc<App>, id: &str, user: &str) {
        let Some(room) = self.rooms.get(id) else { return };
        let at = sync::extrapolate(&room.video, js::now());
        self.tally(id, user, at);
        self.stats_reaction_used(app, user);
    }

    /// A rewind is read before the seek is applied.
    pub fn rewind_tap(&mut self, sid: &str, time: f64) {
        let Some((user, id, _)) = self.party_of(sid) else { return };
        let room = &self.rooms[&id];
        if room.leader == user && time < sync::extrapolate(&room.video, js::now()) - 2.0 {
            self.tally(&id, &user, time);
        }
    }
}

/// Writes the buffered heat. What fails to write is lost, as in Node.
pub async fn flush_heat(app: &App) {
    let batch: Vec<((i64, String), i64)> = app.lock().heat.drain(..).collect();
    for chunk in batch.chunks(CHUNK) {
        if let Err(error) = store::write_heat(&app.db, chunk).await {
            log::error("heat_flush_failed", json!({ "error": error.to_string() }));
            return;
        }
    }
}
