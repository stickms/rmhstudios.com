//! `server/rmhbox/minigames/undercover-agent`: two teams, a spymaster each, a grid of 25 words.
//!
//! The key card goes to the spymasters alone (`UA_KEY_CARD`, their snapshot) and to spectators; an operative's snapshot
//! has the type of a tile only once it is revealed or the board is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rmhbox_rules::constants as c;
use rmhbox_rules::games::undercover_agent::{
    CLUE_MAX_LENGTH, Clue, DRAW_POINTS, LogEntry, Phase, Role, SNAPSHOT_LOG_LIMIT, SPYMASTER_RECONNECT_GRACE_SECONDS,
    Snapshot, Team, TeamInfo, Teams, Tile, TileState, TileType, Winner, js_space,
};
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("undercover-agent/word-pool.json")).ok()?;
    let word_pool: Vec<String> = serde_json::from_str(&text).ok()?;
    (word_pool.len() >= c::UA_GRID_SIZE as usize).then(|| Box::new(UndercoverAgent::new(word_pool)) as _)
}

#[derive(Default)]
struct Stats {
    correct_guesses: u32,
    incorrect_guesses: u32,
    total_agents_from_clues: u32,
    longest_clue_word: usize,
    max_agents_from_single_clue: u32,
    triggered_assassin: bool,
}

struct UndercoverAgent {
    word_pool: Vec<String>,
    started_at: u64,
    turn_timer: Option<TimerId>,
    turn_timers_enabled: bool,
    transition_timer: Option<TimerId>,
    /// Pending spymaster hand-overs.
    disconnect_timers: Vec<(String, TimerId)>,
    last_broadcast_seq: u64,
    action_seq: u64,
    /// Operative tile highlights.
    highlights: BTreeMap<u32, BTreeSet<String>>,
    /// In the order the teams were listed when the game began.
    stats: Vec<(String, Stats)>,

    grid: Vec<Tile>,
    teams: Teams,
    current_team: Team,
    phase: Phase,
    clue: Option<Clue<Value>>,
    guesses_remaining: i64,
    turn_number: u32,
    consecutive_passes: i64,
    winner: Option<Winner>,
    win_reason: Option<&'static str>,
    action_log: Vec<LogEntry<Value>>,
}

// ─── The schemas ─────────────────────────────────────────────────

fn text<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data.as_object()?.get(key)?.as_str()
}

/// `z.number().int().min(min).max(max)`.
fn int(data: &Value, key: &str, min: i64, max: i64) -> Option<i64> {
    let n = data.as_object()?.get(key)?.as_f64()?;
    (n.fract() == 0.0 && n >= min as f64 && n <= max as f64).then_some(n as i64)
}

/// `GiveClueSchema`: the trimmed word and the number.
fn give_clue(data: &Value) -> Option<(&str, Value)> {
    let raw = text(data, "word")?;
    // zod counts characters, not UTF-16 units.
    let length = raw.chars().count();
    if !(1..=CLUE_MAX_LENGTH).contains(&length) {
        return None;
    }
    let word = raw.trim_matches(js_space);
    if word.is_empty() || word.contains(js_space) {
        return None;
    }
    let number = match text(data, "number") {
        Some("unlimited") => json!("unlimited"),
        _ => json!(int(data, "number", 0, 9)?),
    };
    Some((word, number))
}

fn team_named(name: &str) -> Option<Team> {
    match name {
        "red" => Some(Team::Red),
        "blue" => Some(Team::Blue),
        _ => None,
    }
}

fn reject(cx: &mut Cx, user_id: &str, reason: &str) {
    cx.player_action(user_id, json!({ "type": "UA_ACTION_REJECTED", "reason": reason }));
}

fn is_connected(cx: &Cx, user_id: &str) -> bool {
    cx.env.player(user_id).is_some_and(|p| p.is_connected)
}

impl UndercoverAgent {
    fn new(word_pool: Vec<String>) -> Self {
        Self {
            word_pool,
            started_at: 0,
            turn_timer: None,
            turn_timers_enabled: true,
            transition_timer: None,
            disconnect_timers: Vec::new(),
            last_broadcast_seq: 0,
            action_seq: 0,
            highlights: BTreeMap::new(),
            stats: Vec::new(),
            grid: Vec::new(),
            teams: Teams::default(),
            current_team: Team::Red,
            phase: Phase::TeamSetup,
            clue: None,
            guesses_remaining: 0,
            turn_number: 0,
            consecutive_passes: 0,
            winner: None,
            win_reason: None,
            action_log: Vec::new(),
        }
    }

    /// `broadcastGameAction` as this game overrides it: with the log entries added since the last one.
    fn broadcast(&mut self, cx: &mut Cx, mut data: Value) {
        let new: Vec<&LogEntry<Value>> = self.action_log.iter().filter(|e| e.seq > self.last_broadcast_seq).collect();
        data["actionLogEntries"] = json!(new);
        self.last_broadcast_seq = self.action_seq;
        cx.game_action(data);
    }

    fn log(&mut self, cx: &Cx, kind: &str, payload: Value) {
        self.action_seq += 1;
        self.action_log.push(LogEntry {
            seq: self.action_seq,
            kind: kind.to_owned(),
            timestamp: cx.now as f64,
            payload,
        });
    }

    fn public_team(&self, team: Team) -> TeamInfo {
        let mut info = self.teams.get(team).clone();
        info.operative_ids.retain(|id| !id.is_empty());
        info
    }

    fn public_teams(&self) -> Teams {
        Teams { red: self.public_team(Team::Red), blue: self.public_team(Team::Blue) }
    }

    fn connected_operatives(&self, cx: &Cx, team: Team) -> Vec<String> {
        let ids = self.teams.get(team).operative_ids.iter();
        ids.filter(|id| !id.is_empty() && is_connected(cx, id)).cloned().collect()
    }

    fn composition_valid(&self, cx: &Cx) -> bool {
        [Team::Red, Team::Blue].into_iter().all(|team| {
            let spymaster = &self.teams.get(team).spymaster_id;
            !spymaster.is_empty() && is_connected(cx, spymaster) && !self.connected_operatives(cx, team).is_empty()
        })
    }

    fn fully_disconnected(&self, cx: &Cx, team: Team) -> bool {
        let info = self.teams.get(team);
        !is_connected(cx, &info.spymaster_id) && info.operative_ids.iter().all(|id| !is_connected(cx, id))
    }

    fn initialize(&mut self, cx: &mut Cx) {
        let mut words = self.word_pool.clone();
        cx.rng().shuffle(&mut words);
        words.truncate(c::UA_GRID_SIZE as usize);

        let key_card = self.key_card(cx);
        self.grid = words
            .iter()
            .zip(key_card)
            .enumerate()
            .map(|(i, (word, kind))| Tile {
                position: i as u32,
                word: word.to_uppercase(),
                kind: Some(kind),
                state: TileState::Hidden,
                revealed_by: None,
            })
            .collect();

        let mut ids: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        cx.rng().shuffle(&mut ids);
        self.teams = Teams {
            red: TeamInfo {
                team_id: Team::Red,
                agents_total: c::UA_FIRST_TEAM_AGENTS as u32,
                color: "red".into(),
                ..TeamInfo::default()
            },
            blue: TeamInfo {
                team_id: Team::Blue,
                agents_total: c::UA_SECOND_TEAM_AGENTS as u32,
                color: "blue".into(),
                ..TeamInfo::default()
            },
        };
        self.seat(ids);

        self.current_team = Team::Red;
        self.phase = Phase::TeamSetup;
        self.clue = None;
        self.guesses_remaining = 0;
        self.turn_number = 0;
        self.consecutive_passes = 0;
        self.winner = None;
        self.win_reason = None;
        self.action_log.clear();
    }

    /// Deals the ids out in turn; the first of each team is its spymaster.
    fn seat(&mut self, ids: Vec<String>) {
        let mut red = Vec::new();
        let mut blue = Vec::new();
        for (i, id) in ids.into_iter().enumerate() {
            if i % 2 == 0 { red.push(id) } else { blue.push(id) }
        }
        for (team, mut members) in [(Team::Red, red), (Team::Blue, blue)] {
            let info = self.teams.get_mut(team);
            info.spymaster_id = if members.is_empty() { String::new() } else { members.remove(0) };
            info.operative_ids = members;
        }
    }

    fn key_card(&self, cx: &mut Cx) -> Vec<TileType> {
        let assassins = if cx.setting_bool("enableAssassin", c::UA_ASSASSIN > 0) { c::UA_ASSASSIN } else { 0 };
        let bystanders = c::UA_BYSTANDER + (c::UA_ASSASSIN - assassins);
        let mut types = Vec::new();
        for (kind, count) in [
            (TileType::RedAgent, c::UA_FIRST_TEAM_AGENTS),
            (TileType::BlueAgent, c::UA_SECOND_TEAM_AGENTS),
            (TileType::Assassin, assassins),
            (TileType::Bystander, bystanders),
        ] {
            types.extend((0..count).map(|_| kind));
        }
        cx.rng().shuffle(&mut types);
        types
    }

    fn initialize_stats(&mut self) {
        self.stats.clear();
        for team in [Team::Red, Team::Blue] {
            let info = self.teams.get(team);
            for id in std::iter::once(&info.spymaster_id).chain(&info.operative_ids) {
                if !self.stats.iter().any(|(known, _)| known == id) {
                    self.stats.push((id.clone(), Stats::default()));
                }
            }
        }
    }

    fn stats_of(&mut self, user_id: &str) -> Option<&mut Stats> {
        self.stats.iter_mut().find(|(id, _)| id == user_id).map(|(_, stats)| stats)
    }

    fn send_key_card(&self, cx: &mut Cx, team: Team) {
        let key_card: Vec<Value> =
            self.grid.iter().map(|t| json!({ "position": t.position, "word": t.word, "type": t.kind })).collect();
        cx.player_action(
            &self.teams.get(team).spymaster_id,
            json!({ "type": "UA_KEY_CARD", "keyCard": key_card, "teamId": team }),
        );
    }

    fn start_game(&mut self, cx: &mut Cx) {
        self.phase = Phase::Setup;
        self.initialize_stats();
        let words: Vec<Value> = self.grid.iter().map(|t| json!({ "position": t.position, "word": t.word })).collect();
        let data = json!({
            "type": "UA_SETUP",
            "grid": words,
            "teams": self.public_teams(),
            "currentTeam": self.current_team,
        });
        self.broadcast(cx, data);
        self.send_key_card(cx, Team::Red);
        self.send_key_card(cx, Team::Blue);
        cx.start_phase_timer(c::UA_SETUP_DURATION);
        self.cancel_transition(cx);
        self.transition_timer = Some(cx.after(c::UA_SETUP_DURATION as u64 * 1000, Tag::new("setup")));
    }

    fn cancel_transition(&mut self, cx: &mut Cx) {
        if let Some(id) = self.transition_timer.take() {
            cx.cancel(id);
        }
    }

    fn spymaster_timeout(cx: &Cx) -> i64 {
        cx.setting_num("spymasterTimeout", c::UA_SPYMASTER_TIMEOUT)
    }
    fn operative_timeout(cx: &Cx) -> i64 {
        cx.setting_num("operativeTimeout", c::UA_OPERATIVE_TIMEOUT)
    }
    /// 0 (no countdown) while turn timers are off.
    fn announced(&self, seconds: i64) -> i64 {
        if self.turn_timers_enabled { seconds } else { 0 }
    }

    fn enter_clue_phase(&mut self, cx: &mut Cx) {
        self.phase = Phase::Clue;
        self.log(cx, "turn_start", json!({ "turnNumber": self.turn_number, "team": self.current_team }));
        if self.fully_disconnected(cx, self.current_team) {
            self.consecutive_passes += 1;
            self.end_turn(cx, "team_disconnected");
            return;
        }
        let spymaster = self.teams.get(self.current_team).spymaster_id.clone();
        if !is_connected(cx, &spymaster) {
            self.schedule_handover(cx, &spymaster);
        }
        let timeout = Self::spymaster_timeout(cx);
        let data = json!({
            "type": "UA_PHASE_CHANGE",
            "phase": Phase::Clue,
            "currentTeam": self.current_team,
            "turnNumber": self.turn_number,
            "timeout": self.announced(timeout),
        });
        self.broadcast(cx, data);
        self.start_turn_timer(cx, timeout);
        cx.round(i64::from(self.turn_number), 0);
    }

    fn toggle_turn_timer(&mut self, cx: &mut Cx, user_id: &str) {
        if user_id != cx.env.host_id {
            reject(cx, user_id, "not_host");
            return;
        }
        self.turn_timers_enabled = !self.turn_timers_enabled;
        let timeout = match self.phase {
            Phase::Clue => Self::spymaster_timeout(cx),
            Phase::Guess => Self::operative_timeout(cx),
            _ => 0,
        };
        if timeout > 0 {
            self.start_turn_timer(cx, timeout);
        }
        let data = json!({
            "type": "UA_TURN_TIMERS_TOGGLED",
            "enabled": self.turn_timers_enabled,
            "timeRemaining": self.announced(timeout),
        });
        self.broadcast(cx, data);
    }

    // ─── Team setup ──────────────────────────────────────────────

    fn shuffle_teams(&mut self, cx: &mut Cx, user_id: &str) {
        if self.phase != Phase::TeamSetup {
            return;
        }
        if user_id != cx.env.host_id {
            reject(cx, user_id, "not_host");
            return;
        }
        let mut all = Vec::new();
        for team in [Team::Red, Team::Blue] {
            let info = self.teams.get(team);
            all.extend(
                std::iter::once(&info.spymaster_id).chain(&info.operative_ids).filter(|id| !id.is_empty()).cloned(),
            );
        }
        if all.len() >= 4 {
            cx.rng().shuffle(&mut all);
            self.seat(all);
        }
        self.broadcast_teams(cx);
    }

    fn remove_from_team(&mut self, user_id: &str, team: Team) {
        let info = self.teams.get_mut(team);
        if info.spymaster_id == user_id {
            info.spymaster_id.clear();
        } else {
            info.operative_ids.retain(|id| id != user_id);
        }
    }

    fn swap_player(&mut self, cx: &mut Cx, user_id: &str, data: &Value) {
        if self.phase != Phase::TeamSetup {
            return;
        }
        let target = text(data, "targetUserId").filter(|id| !id.is_empty());
        let (Some(target), Some(to)) = (target, text(data, "toTeam").and_then(team_named)) else {
            reject(cx, user_id, "invalid_input");
            return;
        };
        if user_id != cx.env.host_id && user_id != target {
            reject(cx, user_id, "not_authorized");
            return;
        }
        let Some(from) = self.teams.team_of(target).filter(|from| *from != to) else {
            return;
        };
        self.remove_from_team(target, from);
        let info = self.teams.get_mut(to);
        if info.spymaster_id.is_empty() {
            info.spymaster_id = target.to_owned();
        } else {
            info.operative_ids.push(target.to_owned());
        }
        let info = self.teams.get_mut(from);
        if info.spymaster_id.is_empty() && !info.operative_ids.is_empty() {
            info.spymaster_id = info.operative_ids.remove(0);
        }
        self.broadcast_teams(cx);
    }

    fn set_role(&mut self, cx: &mut Cx, user_id: &str, data: &Value) {
        if self.phase != Phase::TeamSetup {
            return;
        }
        let target = text(data, "targetUserId").filter(|id| !id.is_empty());
        let role = text(data, "role").filter(|r| matches!(*r, "spymaster" | "operative"));
        let (Some(target), Some(role)) = (target, role) else {
            reject(cx, user_id, "invalid_input");
            return;
        };
        if user_id != cx.env.host_id && user_id != target {
            reject(cx, user_id, "not_authorized");
            return;
        }
        let Some(team) = self.teams.team_of(target) else {
            return;
        };
        let info = self.teams.get_mut(team);
        if role == "spymaster" {
            if info.spymaster_id == target {
                return;
            }
            info.operative_ids.push(info.spymaster_id.clone());
            info.operative_ids.retain(|id| id != target);
            info.spymaster_id = target.to_owned();
        } else {
            if info.operative_ids.iter().any(|id| id == target) {
                return;
            }
            if info.operative_ids.is_empty() {
                reject(cx, user_id, "team_needs_spymaster");
                return;
            }
            let next = info.operative_ids.remove(0);
            info.operative_ids.push(target.to_owned());
            info.spymaster_id = next;
        }
        self.broadcast_teams(cx);
    }

    fn start_pressed(&mut self, cx: &mut Cx, user_id: &str) {
        if self.phase != Phase::TeamSetup {
            return;
        }
        if user_id != cx.env.host_id {
            reject(cx, user_id, "not_host");
        } else if !self.composition_valid(cx) {
            reject(cx, user_id, "invalid_team_composition");
        } else {
            self.start_game(cx);
        }
    }

    fn broadcast_teams(&mut self, cx: &mut Cx) {
        let data = json!({
            "type": "UA_TEAMS_UPDATED",
            "teams": self.public_teams(),
            "isValid": self.composition_valid(cx),
        });
        self.broadcast(cx, data);
    }

    // ─── Play ────────────────────────────────────────────────────

    fn clue_given(&mut self, cx: &mut Cx, user_id: &str, data: &Value) {
        if self.phase != Phase::Clue {
            reject(cx, user_id, "wrong_phase");
            return;
        }
        if user_id != self.teams.get(self.current_team).spymaster_id {
            reject(cx, user_id, "not_spymaster");
            return;
        }
        let Some((word, number)) = give_clue(data) else {
            reject(cx, user_id, "invalid_input");
            return;
        };
        let word = word.to_uppercase();
        if self.grid.iter().any(|t| t.word == word) {
            reject(cx, user_id, "word_on_grid");
            return;
        }
        self.clear_turn_timer(cx);
        self.guesses_remaining = number.as_i64().map_or(c::UA_MAX_UNLIMITED, |n| n + 1);
        self.clue =
            Some(Clue { word: word.clone(), number: number.clone(), team_id: self.current_team, guesses_used: 0 });
        self.consecutive_passes = 0;
        let length = word.encode_utf16().count();
        if let Some(stats) = self.stats_of(user_id) {
            stats.longest_clue_word = stats.longest_clue_word.max(length);
        }
        self.log(
            cx,
            "clue_given",
            json!({ "team": self.current_team, "spymasterId": user_id, "word": word, "number": number }),
        );
        self.phase = Phase::Guess;
        let timeout = Self::operative_timeout(cx);
        let data = json!({
            "type": "UA_CLUE",
            "word": word,
            "number": number,
            "teamId": self.current_team,
            "spymasterId": user_id,
            "guessesRemaining": self.guesses_remaining,
            "timeout": self.announced(timeout),
        });
        self.broadcast(cx, data);
        self.start_turn_timer(cx, timeout);
        cx.round(i64::from(self.turn_number), 0);
        self.highlights.clear();
        self.broadcast_highlights(cx);
    }

    fn highlight(&mut self, cx: &mut Cx, user_id: &str, data: &Value) {
        if self.phase != Phase::Guess || !self.teams.get(self.current_team).operative_ids.iter().any(|id| id == user_id)
        {
            return;
        }
        let position = int(data, "position", 0, 24);
        let highlighted = data.as_object().and_then(|o| o.get("highlighted")).and_then(Value::as_bool);
        let (Some(position), Some(highlighted)) = (position, highlighted) else {
            return;
        };
        let position = position as u32;
        if self.grid.get(position as usize).is_none_or(|t| t.state == TileState::Revealed) {
            return;
        }
        if highlighted {
            self.highlights.entry(position).or_default().insert(user_id.to_owned());
        } else if let Some(users) = self.highlights.get_mut(&position) {
            users.remove(user_id);
            if users.is_empty() {
                self.highlights.remove(&position);
            }
        }
        self.broadcast_highlights(cx);
    }

    fn highlight_counts(&self) -> BTreeMap<String, u32> {
        let held = self.highlights.iter().filter(|(_, users)| !users.is_empty());
        held.map(|(position, users)| (position.to_string(), users.len() as u32)).collect()
    }

    fn broadcast_highlights(&mut self, cx: &mut Cx) {
        let data = json!({ "type": "UA_HIGHLIGHTS", "counts": self.highlight_counts() });
        self.broadcast(cx, data);
    }

    /// An operative of the team whose turn it is, or its spymaster when it has no operative left.
    fn may_guess(&self, cx: &Cx, user_id: &str) -> bool {
        let team = self.teams.get(self.current_team);
        team.operative_ids.iter().any(|id| id == user_id)
            || (team.spymaster_id == user_id && self.connected_operatives(cx, self.current_team).is_empty())
    }

    fn guess(&mut self, cx: &mut Cx, user_id: &str, data: &Value) {
        if self.phase != Phase::Guess {
            reject(cx, user_id, "wrong_phase");
            return;
        }
        if !self.may_guess(cx, user_id) {
            reject(cx, user_id, "not_operative");
            return;
        }
        let position = int(data, "position", 0, 24);
        let Some(tile) = position.and_then(|p| self.grid.get_mut(p as usize)) else {
            reject(cx, user_id, "invalid_input");
            return;
        };
        if tile.state == TileState::Revealed {
            reject(cx, user_id, "tile_already_revealed");
            return;
        }
        tile.state = TileState::Revealed;
        tile.revealed_by = Some(user_id.to_owned());
        let (position, word, kind) = (tile.position, tile.word.clone(), tile.kind.unwrap_or(TileType::Bystander));
        self.guesses_remaining -= 1;
        if let Some(clue) = &mut self.clue {
            clue.guesses_used += 1;
        }
        self.highlights.remove(&position);
        self.broadcast_highlights(cx);

        let team = self.current_team;
        let other = team.other();
        self.log(
            cx,
            "guess",
            json!({
                "team": team, "operativeId": user_id, "word": word, "tileType": kind,
                "correct": kind == team.agent(), "position": position,
            }),
        );
        self.log(
            cx,
            "tile_reveal",
            json!({ "position": position, "word": word, "type": kind, "revealedBy": user_id, "teamId": team }),
        );
        if kind == team.agent() {
            self.teams.get_mut(team).agents_revealed += 1;
        } else if kind == other.agent() {
            self.teams.get_mut(other).agents_revealed += 1;
        }
        let data = json!({
            "type": "UA_TILE_REVEALED",
            "position": position,
            "word": word,
            "tileType": kind,
            "revealedBy": user_id,
            "teamId": team,
            "agentsRevealed": { "red": self.teams.red.agents_revealed, "blue": self.teams.blue.agents_revealed },
        });
        self.broadcast(cx, data);

        if kind == TileType::Assassin {
            if let Some(stats) = self.stats_of(user_id) {
                stats.triggered_assassin = true;
                stats.incorrect_guesses += 1;
            }
            self.end_with(cx, other.into(), "assassin_hit");
            return;
        }
        if kind == team.agent() {
            if let Some(stats) = self.stats_of(user_id) {
                stats.correct_guesses += 1;
            }
            self.track_clue_agents(team);
            let info = self.teams.get(team);
            let (revealed, total) = (info.agents_revealed, info.agents_total);
            if revealed >= total {
                self.end_with(cx, team.into(), "all_agents_found");
            } else if self.guesses_remaining > 0 {
                let data = json!({
                    "type": "UA_GUESS_RESULT",
                    "result": "correct",
                    "guessesRemaining": self.guesses_remaining,
                    "teamAgentsRevealed": revealed,
                    "teamAgentsTotal": total,
                });
                self.broadcast(cx, data);
            } else {
                self.end_turn(cx, "guesses_exhausted");
            }
            return;
        }
        if let Some(stats) = self.stats_of(user_id) {
            stats.incorrect_guesses += 1;
        }
        let opponents = self.teams.get(other);
        if kind == other.agent() && opponents.agents_revealed >= opponents.agents_total {
            self.end_with(cx, other.into(), "all_agents_found");
            return;
        }
        let reason = if kind == TileType::Bystander { "bystander_hit" } else { "opponent_agent_hit" };
        self.end_turn(cx, reason);
    }

    fn track_clue_agents(&mut self, team: Team) {
        let Some(used) = self.clue.as_ref().map(|clue| clue.guesses_used) else {
            return;
        };
        let spymaster = self.teams.get(team).spymaster_id.clone();
        if let Some(stats) = self.stats_of(&spymaster) {
            stats.total_agents_from_clues += 1;
            stats.max_agents_from_single_clue = stats.max_agents_from_single_clue.max(used);
        }
    }

    fn pass(&mut self, cx: &mut Cx, user_id: &str) {
        if self.phase != Phase::Guess {
            reject(cx, user_id, "wrong_phase");
            return;
        }
        if !self.may_guess(cx, user_id) {
            reject(cx, user_id, "not_operative");
            return;
        }
        self.log(cx, "pass", json!({ "userId": user_id, "teamId": self.current_team, "turnNumber": self.turn_number }));
        self.consecutive_passes += 1;
        self.end_turn(cx, "voluntary_pass");
    }

    // ─── Turns ───────────────────────────────────────────────────

    fn end_turn(&mut self, cx: &mut Cx, reason: &str) {
        if !matches!(self.phase, Phase::Clue | Phase::Guess) {
            return;
        }
        self.clear_turn_timer(cx);
        if !self.highlights.is_empty() {
            self.highlights.clear();
            self.broadcast_highlights(cx);
        }
        if self.consecutive_passes >= cx.setting_num("maxPasses", c::UA_MAX_PASSES) {
            self.end_with(cx, Winner::Draw, "max_passes");
            return;
        }
        self.log(
            cx,
            "turn_end",
            json!({ "teamId": self.current_team, "turnNumber": self.turn_number, "reason": reason }),
        );
        self.phase = Phase::TurnTransition;
        self.clue = None;
        self.guesses_remaining = 0;
        let data = json!({
            "type": "UA_TURN_END",
            "teamId": self.current_team,
            "reason": reason,
            "transitionDuration": c::UA_TURN_TRANSITION,
        });
        self.broadcast(cx, data);
        self.cancel_transition(cx);
        self.transition_timer = Some(cx.after(c::UA_TURN_TRANSITION as u64 * 1000, Tag::new("transition")));
    }

    fn start_turn_timer(&mut self, cx: &mut Cx, seconds: i64) {
        self.clear_turn_timer(cx);
        if !self.turn_timers_enabled {
            cx.start_infinite_phase_timer(false);
            return;
        }
        cx.start_phase_timer(seconds);
        self.turn_timer = Some(cx.after(seconds.max(0) as u64 * 1000, Tag::new("turn")));
    }

    fn clear_turn_timer(&mut self, cx: &mut Cx) {
        if let Some(id) = self.turn_timer.take() {
            cx.cancel(id);
        }
        cx.clear_phase_timer();
    }

    fn turn_timed_out(&mut self, cx: &mut Cx) {
        let (phase, reason) = match self.phase {
            Phase::Clue => ("CLUE", "spymaster_timeout"),
            Phase::Guess => ("GUESS", "operative_timeout"),
            _ => return,
        };
        if self.phase == Phase::Clue {
            self.consecutive_passes += 1;
        }
        let data = json!({ "type": "UA_TIMEOUT", "phase": phase, "teamId": self.current_team });
        self.broadcast(cx, data);
        self.end_turn(cx, reason);
    }

    fn end_with(&mut self, cx: &mut Cx, winner: Winner, reason: &'static str) {
        if matches!(self.phase, Phase::BoardReveal | Phase::GameOver) {
            return;
        }
        self.clear_turn_timer(cx);
        self.cancel_transition(cx);
        self.phase = Phase::BoardReveal;
        self.winner = Some(winner);
        self.win_reason = Some(reason);
        self.log(
            cx,
            "game_end",
            json!({
                "winningTeam": winner,
                "winCondition": reason,
                "turnNumber": self.turn_number,
                "redAgentsRevealed": self.teams.red.agents_revealed,
                "blueAgentsRevealed": self.teams.blue.agents_revealed,
            }),
        );
        let data = json!({
            "type": "UA_BOARD_REVEAL",
            "winner": winner,
            "reason": reason,
            "grid": self.grid,
            "teams": self.public_teams(),
            "turnNumber": self.turn_number,
        });
        self.broadcast(cx, data);
        cx.start_infinite_phase_timer(false);
    }

    fn continue_reveal(&mut self, cx: &mut Cx, user_id: &str) {
        if self.phase != Phase::BoardReveal {
            return;
        }
        if user_id != cx.env.host_id {
            reject(cx, user_id, "not_host");
            return;
        }
        self.phase = Phase::GameOver;
        let data = json!({ "type": "UA_GAME_OVER", "winner": self.winner, "reason": self.win_reason });
        self.broadcast(cx, data);
        self.end(cx);
    }

    /// `this.cleanup(); this.context.onComplete(...)`.
    fn end(&mut self, cx: &mut Cx) {
        self.disconnect_timers.clear();
        self.turn_timer = None;
        self.transition_timer = None;
        cx.finish();
    }

    // ─── Spymaster hand-over ─────────────────────────────────────

    fn schedule_handover(&mut self, cx: &mut Cx, spymaster: &str) {
        if spymaster.is_empty() || self.disconnect_timers.iter().any(|(id, _)| id == spymaster) {
            return;
        }
        let ms = SPYMASTER_RECONNECT_GRACE_SECONDS as u64 * 1000;
        let timer = cx.after(ms, Tag::who("handover", spymaster));
        self.disconnect_timers.push((spymaster.to_owned(), timer));
    }

    fn hand_over(&mut self, cx: &mut Cx, spymaster: &str) {
        if !cx.running() || matches!(self.phase, Phase::TeamSetup | Phase::BoardReveal | Phase::GameOver) {
            return;
        }
        let Some(team) = self.teams.team_of(spymaster) else {
            return;
        };
        if self.teams.get(team).spymaster_id != spymaster || is_connected(cx, spymaster) {
            return;
        }
        let Some(successor) = self.connected_operatives(cx, team).into_iter().next() else {
            if team == self.current_team && self.phase == Phase::Clue {
                self.consecutive_passes += 1;
                self.end_turn(cx, "team_disconnected");
            }
            return;
        };
        let info = self.teams.get_mut(team);
        info.operative_ids.retain(|id| *id != successor);
        info.operative_ids.push(spymaster.to_owned());
        info.spymaster_id = successor.clone();
        for users in self.highlights.values_mut() {
            users.remove(&successor);
        }
        self.log(
            cx,
            "spymaster_changed",
            json!({ "teamId": team, "previousSpymasterId": spymaster, "spymasterId": successor }),
        );
        self.send_key_card(cx, team);
        let data = json!({
            "type": "UA_ROLES_CHANGED",
            "teamId": team,
            "spymasterId": successor,
            "previousSpymasterId": spymaster,
            "teams": self.public_teams(),
        });
        self.broadcast(cx, data);
    }

    // ─── What each may see ───────────────────────────────────────

    /// `all`: every tile's type; else a hidden tile has `type: null`.
    fn snapshot(&self, cx: &Cx, all: bool, role: Role, team: Option<Team>) -> Value {
        let grid = self
            .grid
            .iter()
            .map(|tile| {
                if all
                    || tile.state == TileState::Revealed
                    || matches!(self.phase, Phase::BoardReveal | Phase::GameOver)
                {
                    tile.clone()
                } else {
                    Tile { kind: None, revealed_by: None, ..tile.clone() }
                }
            })
            .collect();
        let time_remaining = match self.turn_timer {
            Some(_) => cx.timer_snapshot().filter(|s| !s.infinite).map_or(0, |s| s.remaining),
            None => 0,
        };
        let from = self.action_log.len().saturating_sub(SNAPSHOT_LOG_LIMIT);
        let snapshot: Snapshot<Value, Value> = Snapshot {
            phase: self.phase,
            grid,
            teams: self.public_teams(),
            current_team: self.current_team,
            current_clue: self.clue.clone(),
            guesses_remaining: self.guesses_remaining,
            turn_number: self.turn_number,
            winner: self.winner,
            win_reason: self.win_reason.map(str::to_owned),
            my_role: role,
            my_team: team,
            host_id: cx.env.host_id.clone(),
            is_team_valid: self.composition_valid(cx),
            highlight_counts: self.highlight_counts(),
            time_remaining,
            turn_timers_enabled: self.turn_timers_enabled,
            action_log: self.action_log[from..].to_vec(),
        };
        json!(snapshot)
    }

    // ─── Results ─────────────────────────────────────────────────

    fn rankings(&self, cx: &Cx) -> Vec<Ranking> {
        let winner = self.winner;
        let mut entries: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|player| {
                let id = &player.user_id;
                let team = self.teams.team_of(id);
                let won = team.is_some() && team == winner.and_then(Winner::team);
                let draw = winner == Some(Winner::Draw);
                let spymaster = team.is_some_and(|t| self.teams.get(t).spymaster_id == *id);
                let stats = self.stats.iter().find(|(known, _)| known == id).map(|(_, s)| s);
                let win_points = if spymaster { c::UA_WIN } else { c::UA_WIN_OPERATIVE } as f64;
                let mut score = if draw {
                    DRAW_POINTS
                } else if won {
                    win_points
                } else if team.is_some() {
                    c::UA_LOSE as f64
                } else {
                    0.0
                };
                if let (Some(stats), Some(team)) = (stats, team) {
                    if spymaster {
                        score += (c::UA_CLUE_EFFICIENCY * i64::from(stats.total_agents_from_clues)) as f64;
                    }
                    if self.teams.get(team).operative_ids.contains(id) {
                        score += (c::UA_CORRECT_GUESS * i64::from(stats.correct_guesses)) as f64;
                    }
                    if stats.triggered_assassin {
                        score += c::UA_ASSASSIN_PENALTY as f64;
                    }
                }
                let mut deltas = BTreeMap::new();
                if won {
                    deltas.insert("win".to_owned(), win_points);
                }
                if team.is_some() && !won && !draw {
                    deltas.insert("lose".to_owned(), c::UA_LOSE as f64);
                }
                if draw {
                    deltas.insert("draw".to_owned(), DRAW_POINTS);
                }
                if let Some(stats) = stats {
                    if stats.correct_guesses > 0 {
                        let points = c::UA_CORRECT_GUESS * i64::from(stats.correct_guesses);
                        deltas.insert("correct_guesses".to_owned(), points as f64);
                    }
                    if stats.triggered_assassin {
                        deltas.insert("assassin_penalty".to_owned(), c::UA_ASSASSIN_PENALTY as f64);
                    }
                }
                Ranking {
                    user_id: id.clone(),
                    user_name: player.user_name.clone(),
                    score: score.max(0.0),
                    rank: 0,
                    deltas,
                }
            })
            .collect();
        entries.sort_by(|a, b| b.score.total_cmp(&a.score));
        for (i, entry) in entries.iter_mut().enumerate() {
            entry.rank = i as u32 + 1;
        }
        entries
    }

    fn awards(&self) -> Vec<Award> {
        fn award(user_id: &str, title: &str, description: String, icon: &str) -> Award {
            Award { user_id: user_id.to_owned(), title: title.to_owned(), description, icon: icon.to_owned() }
        }
        let mut awards = Vec::new();
        for (id, stats) in &self.stats {
            if stats.max_agents_from_single_clue >= 3 {
                let text = format!("{} agents found from a single clue", stats.max_agents_from_single_clue);
                awards.push(award(id, "Mastermind", text, "brain"));
            }
        }
        let mut top: Option<(&str, u32)> = None;
        for (id, stats) in &self.stats {
            let Some(team) = self.teams.team_of(id) else {
                continue;
            };
            if self.teams.get(team).operative_ids.contains(id) && stats.correct_guesses > top.map_or(0, |t| t.1) {
                top = Some((id, stats.correct_guesses));
            }
        }
        if let Some((id, guesses)) = top {
            awards.push(award(id, "Sharpshooter", format!("{guesses} correct guesses"), "target"));
        }
        for (id, stats) in &self.stats {
            if stats.triggered_assassin {
                awards.push(award(id, "Oops", "Triggered the assassin".to_owned(), "skull"));
            }
        }
        if let Some(team) = self.winner.and_then(Winner::team)
            && self.turn_number <= 5
        {
            let text = format!("Won in {} turns", self.turn_number);
            awards.push(award(&self.teams.get(team).spymaster_id, "Speedrunner", text, "zap"));
        }
        let mut longest: Option<(&str, usize)> = None;
        for (id, stats) in &self.stats {
            if stats.longest_clue_word > longest.map_or(0, |t| t.1) {
                longest = Some((id, stats.longest_clue_word));
            }
        }
        if let Some((id, length)) = longest {
            awards.push(award(id, "Linguist", format!("Gave a {length}-letter clue word"), "book-open"));
        }
        awards
    }

    fn game_log(&self, cx: &Cx) -> Value {
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let words = |kind: TileType| {
            self.grid.iter().filter(|t| t.kind == Some(kind)).map(|t| t.word.clone()).collect::<Vec<_>>()
        };
        let finals: Vec<Value> = cx
            .env
            .players
            .iter()
            .map(|p| json!({ "userId": p.user_id, "userName": p.user_name, "score": 0 }))
            .collect();
        json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "turnNumber": self.turn_number,
            "playerCount": cx.env.players.len(),
            "winner": self.winner,
            "winReason": self.win_reason,
            "players": players,
            "initialState": {
                "gridSize": 25,
                "words": self.grid.iter().map(|t| t.word.clone()).collect::<Vec<_>>(),
                "keyCard": {
                    "teamA": words(TileType::RedAgent),
                    "teamB": words(TileType::BlueAgent),
                    "neutral": words(TileType::Bystander),
                    "assassin": words(TileType::Assassin).into_iter().next().unwrap_or_default(),
                },
                "teamASpymaster": self.teams.red.spymaster_id,
                "teamBSpymaster": self.teams.blue.spymaster_id,
                "startingTeam": "red",
            },
            "actions": self.action_log,
            "finalResults": finals,
        })
    }
}

impl Minigame for UndercoverAgent {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.turn_timers_enabled = cx.setting_bool("turnTimers", true);
        self.initialize(cx);
        self.phase = Phase::TeamSetup;
        let data = json!({ "type": "UA_TEAM_SETUP", "teams": self.public_teams(), "hostId": cx.env.host_id });
        self.broadcast(cx, data);
        cx.start_infinite_phase_timer(false);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        if !cx.running() || self.phase == Phase::GameOver {
            return;
        }
        if self.phase == Phase::BoardReveal && action != "CONTINUE_BOARD_REVEAL" {
            return;
        }
        match action {
            "SHUFFLE_TEAMS" => self.shuffle_teams(cx, user_id),
            "SWAP_PLAYER" => self.swap_player(cx, user_id, data),
            "SET_ROLE" => self.set_role(cx, user_id, data),
            "START_GAME" => self.start_pressed(cx, user_id),
            "GIVE_CLUE" => self.clue_given(cx, user_id, data),
            "GUESS_TILE" => self.guess(cx, user_id, data),
            "END_TURN" => self.pass(cx, user_id),
            "HIGHLIGHT_TILE" => self.highlight(cx, user_id, data),
            "CONTINUE_BOARD_REVEAL" => self.continue_reveal(cx, user_id),
            "TOGGLE_TURN_TIMER" => self.toggle_turn_timer(cx, user_id),
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "setup" => {
                self.transition_timer = None;
                if cx.running() && self.phase == Phase::Setup {
                    self.turn_number = 1;
                    self.enter_clue_phase(cx);
                }
            }
            "transition" => {
                self.transition_timer = None;
                if cx.running() && self.phase == Phase::TurnTransition {
                    self.current_team = self.current_team.other();
                    self.turn_number += 1;
                    self.enter_clue_phase(cx);
                }
            }
            "turn" => {
                self.turn_timer = None;
                if cx.running() {
                    self.turn_timed_out(cx);
                }
            }
            "handover" => {
                self.disconnect_timers.retain(|(id, _)| *id != tag.who);
                self.hand_over(cx, &tag.who);
            }
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let spymaster = user_id == self.teams.red.spymaster_id || user_id == self.teams.blue.spymaster_id;
        let (role, team) = self.teams.role_of(user_id);
        self.snapshot(cx, spymaster, role, team)
    }

    /// Spectators see the key card.
    fn state_for_spectator(&self, cx: &Cx) -> Value {
        self.snapshot(cx, true, Role::Spectator, None)
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        Results {
            rankings: self.rankings(cx),
            awards: self.awards(),
            game_specific_data: json!({
                "winner": self.winner,
                "winReason": self.win_reason,
                "turnNumber": self.turn_number,
                "teams": self.public_teams(),
                "gameLog": self.game_log(cx),
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, user_id: &str, cx: &mut Cx) {
        let Some(team) = self.teams.team_of(user_id) else {
            return;
        };
        let spymaster = self.teams.get(team).spymaster_id == user_id;
        if !cx.running() || matches!(self.phase, Phase::BoardReveal | Phase::GameOver) {
            return;
        }
        if self.phase == Phase::TeamSetup {
            self.remove_from_team(user_id, team);
            if self.teams.get(team).spymaster_id.is_empty() {
                let next = self.connected_operatives(cx, team).into_iter().next();
                let info = self.teams.get_mut(team);
                if let Some(next) = next.or_else(|| info.operative_ids.first().cloned()).filter(|id| !id.is_empty()) {
                    info.operative_ids.retain(|id| *id != next);
                    info.spymaster_id = next;
                }
            }
            self.broadcast_teams(cx);
            return;
        }
        if team == self.current_team
            && self.fully_disconnected(cx, team)
            && matches!(self.phase, Phase::Clue | Phase::Guess)
        {
            self.consecutive_passes += 1;
            self.end_turn(cx, "team_disconnected");
            return;
        }
        if spymaster {
            self.schedule_handover(cx, user_id);
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if let Some(at) = self.disconnect_timers.iter().position(|(id, _)| id == user_id) {
            let (_, timer) = self.disconnect_timers.remove(at);
            cx.cancel(timer);
        }
        if self.phase != Phase::TeamSetup {
            return;
        }
        if self.teams.team_of(user_id).is_none() {
            let size = |team: &TeamInfo| usize::from(!team.spymaster_id.is_empty()) + team.operative_ids.len();
            let team = if size(&self.teams.red) <= size(&self.teams.blue) { Team::Red } else { Team::Blue };
            let info = self.teams.get_mut(team);
            if info.spymaster_id.is_empty() {
                info.spymaster_id = user_id.to_owned();
            } else {
                info.operative_ids.push(user_id.to_owned());
            }
        }
        self.broadcast_teams(cx);
    }

    fn force_end(&mut self, _reason: &str, cx: &mut Cx) {
        self.end(cx);
    }
}
