//! `vote-manager.ts`.

use indexmap::IndexMap;
use rmhbox_rules::types::{LobbyState, VoteCandidate};
use rmhbox_rules::{MINIGAMES, s2c};
use serde_json::{Value, json};

use super::lobby::MIN_PLAYERS;
use super::{Handled, Hub, Timer, TimerKey};
use crate::schema::{object, string};

const VOTE_CANDIDATE_COUNT: usize = 5;
const VOTE_DURATION_SECONDS: u64 = 30;

pub(crate) struct Vote {
    candidates: Vec<VoteCandidate>,
    votes: IndexMap<String, String>,
    timer: TimerKey,
    grace: Option<TimerKey>,
    started_at: u64,
    ends_at: u64,
    /// When it resolves: the end, or sooner once everyone has voted.
    resolves_at: u64,
}

impl Vote {
    fn tallies(&self) -> Value {
        let mut tallies: IndexMap<&str, u32> = self.candidates.iter().map(|c| (c.minigame_id.as_str(), 0)).collect();
        for id in self.votes.values() {
            *tallies.entry(id).or_default() += 1;
        }
        json!(tallies)
    }
}

impl Hub {
    pub(crate) fn cancel_vote(&mut self, id: &str) {
        if let Some(vote) = self.votes.remove(id) {
            self.disarm(Some(vote.timer));
            self.disarm(vote.grace);
        }
    }

    /// Votes cast by players still here, and the players who could vote.
    fn voters(&self, id: &str) -> (usize, usize) {
        let Some(lobby) = self.lobbies.get(id) else { return (0, 0) };
        let cast = self.votes.get(id).map_or(0, |v| v.votes.keys().filter(|u| lobby.players.contains_key(*u)).count());
        (cast, lobby.players.values().filter(|p| p.is_connected).count())
    }

    pub(crate) fn resend_vote(&mut self, id: &str, user: &str, sid: &str) {
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Voting) {
            return;
        }
        let (cast, all) = self.voters(id);
        let Some(vote) = self.votes.get(id) else { return };
        let started = json!({
            "candidates": vote.candidates,
            "durationSeconds": (vote.ends_at - vote.started_at + 500) / 1000,
            "endsAt": vote.resolves_at,
        });
        let update = json!({ "userId": user, "tallies": vote.tallies(), "totalVoters": cast, "totalPlayers": all });
        self.emit_sid(sid, s2c::GAME_VOTE_STARTED, started);
        self.emit_sid(sid, s2c::GAME_VOTE_UPDATE, update);
    }

    pub(crate) fn on_start_vote(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let named = string(object(data, "payload")?, "lobbyId")?;
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else {
            self.fail(sid, "NOT_IN_LOBBY", "You are not in this lobby.");
            return Ok(());
        };
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if lobby.host_user_id != user {
            self.fail(sid, "NOT_HOST", "Only the host can start a vote.");
            return Ok(());
        }
        if lobby.state != LobbyState::Waiting {
            self.fail(sid, "INVALID_STATE", "Lobby must be in WAITING state to start a vote.");
            return Ok(());
        }
        let count = lobby.players.len();
        if count < MIN_PLAYERS {
            self.fail(sid, "NOT_ENOUGH_PLAYERS", &format!("At least {MIN_PLAYERS} players are required."));
            return Ok(());
        }
        let mut eligible: Vec<_> =
            MINIGAMES.iter().filter(|g| (g.min_players..=g.max_players).contains(&count)).collect();
        if eligible.is_empty() {
            self.fail(sid, "NO_ELIGIBLE_GAMES", "No minigames available for this player count.");
            return Ok(());
        }
        self.rng.shuffle(&mut eligible);
        let candidates: Vec<VoteCandidate> = eligible
            .iter()
            .take(VOTE_CANDIDATE_COUNT)
            .map(|g| VoteCandidate {
                minigame_id: g.id.into(),
                display_name: g.display_name.into(),
                description: g.description.into(),
                category: g.category.into(),
                icon: g.icon.into(),
                player_range: format!("{}–{}", g.min_players, g.max_players),
            })
            .collect();
        let now = self.now;
        let ends_at = now + VOTE_DURATION_SECONDS * 1000;
        let timer = self.arm(VOTE_DURATION_SECONDS * 1000, Timer::VoteEnd(id.clone()));
        let started = json!({ "candidates": candidates, "durationSeconds": VOTE_DURATION_SECONDS, "endsAt": ends_at });
        let vote = Vote {
            candidates,
            votes: IndexMap::new(),
            timer,
            grace: None,
            started_at: now,
            ends_at,
            resolves_at: ends_at,
        };
        self.cancel_vote(&id);
        self.votes.insert(id.clone(), vote);
        if let Some(lobby) = self.lobbies.get_mut(&id) {
            lobby.state = LobbyState::Voting;
            lobby.last_activity = now;
        }
        self.emit_lobby(&id, s2c::GAME_VOTE_STARTED, started);
        self.state_changed(&id, "VOTING");
        Ok(())
    }

    pub(crate) fn on_cast_vote(&mut self, sid: &str, user: &str, data: &Value) -> Handled {
        let of = object(data, "payload")?;
        let (named, picked) = (string(of, "lobbyId")?, string(of, "minigameId")?);
        let Some(id) = self.user_lobby.get(user).filter(|id| *id == named).cloned() else {
            self.fail(sid, "NOT_IN_LOBBY", "You are not in this lobby.");
            return Ok(());
        };
        let Some(lobby) = self.lobbies.get(&id) else { return Ok(()) };
        if lobby.state != LobbyState::Voting {
            self.fail(sid, "INVALID_STATE", "Lobby is not in VOTING state.");
            return Ok(());
        }
        if !lobby.players.contains_key(user) {
            self.fail(sid, "NOT_A_PLAYER", "Only players can vote.");
            return Ok(());
        }
        let Some(vote) = self.votes.get_mut(&id) else {
            self.fail(sid, "NO_ACTIVE_VOTE", "No active vote in this lobby.");
            return Ok(());
        };
        if !vote.candidates.iter().any(|c| c.minigame_id == picked) {
            self.fail(sid, "INVALID_CANDIDATE", "That minigame is not a vote candidate.");
            return Ok(());
        }
        vote.votes.insert(user.to_owned(), picked.to_owned());
        vote.votes.retain(|voter, _| lobby.players.contains_key(voter));
        let tallies = vote.tallies();
        let (cast, all) = self.voters(&id);
        let mut update = json!({ "userId": user, "tallies": tallies, "totalVoters": cast, "totalPlayers": all });
        // Everyone has voted: a little time still to change one's mind.
        let mut now_resolve = false;
        if cast >= all {
            let now = self.now;
            let old = self.votes.get_mut(&id).and_then(|v| v.grace.take());
            self.disarm(old);
            let ends = self.votes.get(&id).map_or(now, |v| v.ends_at);
            let grace = ends.saturating_sub(now).min(5000);
            update["endsAt"] = json!(now + grace);
            let key = (grace > 0).then(|| self.arm(grace, Timer::VoteEnd(id.clone())));
            if let Some(vote) = self.votes.get_mut(&id) {
                vote.resolves_at = now + grace;
                vote.grace = key;
            }
            now_resolve = grace == 0;
        }
        self.emit_lobby(&id, s2c::GAME_VOTE_UPDATE, update);
        if now_resolve {
            self.resolve_vote(&id);
        }
        Ok(())
    }

    pub(crate) fn resolve_vote(&mut self, id: &str) {
        // Anything but VOTING drops it, so that no game starts over another state.
        if self.lobbies.get(id).is_none_or(|l| l.state != LobbyState::Voting) {
            self.cancel_vote(id);
            return;
        }
        let Some(vote) = self.votes.remove(id) else { return };
        self.disarm(Some(vote.timer));
        self.disarm(vote.grace);
        let count = |c: &VoteCandidate| vote.votes.values().filter(|v| **v == c.minigame_id).count();
        let most = vote.candidates.iter().map(count).max().unwrap_or(0);
        let tied: Vec<&VoteCandidate> =
            vote.candidates.iter().filter(|c| vote.votes.is_empty() || count(c) == most).collect();
        if tied.is_empty() {
            return;
        }
        let winner = tied[if tied.len() == 1 { 0 } else { self.rng.index(tied.len()) }];
        let unanimous =
            vote.votes.len() >= MIN_PLAYERS && vote.votes.values().all(|v| Some(v) == vote.votes.values().next());
        let result = json!({ "winnerId": winner.minigame_id, "winnerName": winner.display_name,
            "tallies": vote.tallies(), "wasUnanimous": unanimous });
        self.emit_lobby(id, s2c::GAME_VOTE_RESULT, result);
        self.enter_settings(id, &winner.minigame_id.clone(), "post-vote");
    }
}
