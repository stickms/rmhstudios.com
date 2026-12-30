//! `server/rmhbox/minigames/wit-war/handler.ts`.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use rmhbox_rules::constants::*;
use rmhbox_rules::games::wit_war::{points, tally};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Request, Results, Tag, TimerId, To};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    PromptReveal,
    Writing,
    Voting,
    MatchupResults,
    RoundResults,
    GameOver,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::PromptReveal => "PROMPT_REVEAL",
            Phase::Writing => "WRITING",
            Phase::Voting => "VOTING",
            Phase::MatchupResults => "MATCHUP_RESULTS",
            Phase::RoundResults => "ROUND_RESULTS",
            Phase::GameOver => "GAME_OVER",
        }
    }
}

#[derive(Clone)]
struct Matchup {
    prompt_index: usize,
    prompt_text: String,
    a: String,
    b: String,
    answer_a: Option<String>,
    answer_b: Option<String>,
    votes: BTreeMap<String, String>,
    percent_a: f64,
    percent_b: f64,
    winner: Option<String>,
    wit_wham: bool,
}

impl Matchup {
    fn wham_by(&self, user_id: &str) -> bool {
        self.wit_wham && self.winner.as_deref() == Some(user_id)
    }
    fn is_author(&self, user_id: &str) -> bool {
        self.a == user_id || self.b == user_id
    }
    /// The whole record, as the TypeScript keeps it in `roundMatchups`.
    fn record(&self) -> Value {
        json!({
            "promptIndex": self.prompt_index,
            "promptText": self.prompt_text,
            "playerA": self.a,
            "playerB": self.b,
            "answerA": self.answer_a,
            "answerB": self.answer_b,
            "votes": self.votes,
            "votePercentA": self.percent_a,
            "votePercentB": self.percent_b,
            "winnerId": self.winner,
            "isWitWham": self.wit_wham,
        })
    }
}

struct Game {
    prompts: Vec<String>,
    /// A community pack's, when one is being played.
    pack: Option<Vec<String>>,
    started_at: u64,
    phase: Phase,
    round: i64,
    total_rounds: i64,
    matchups: Vec<Matchup>,
    /// Per player, in the round's order: the matchups they write for.
    assignments: Vec<(String, Vec<usize>)>,
    submitted: HashSet<String>,
    current: usize,
    scores: BTreeMap<String, f64>,
    used: HashSet<usize>,
    round_matchups: Vec<Vec<Matchup>>,
    action_log: Vec<Value>,
    voting_timeout: Option<TimerId>,
    writing_timeout: Option<TimerId>,
    writing_closed_round: i64,
    audience_votes: BTreeMap<String, String>,
    audience_changes: BTreeMap<String, u32>,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("wit-war/prompts.json")).ok()?;
    let prompts: Vec<String> = serde_json::from_str(&text).ok()?;
    if prompts.is_empty() {
        return None;
    }
    Some(Box::new(Game {
        prompts,
        pack: None,
        started_at: 0,
        phase: Phase::PromptReveal,
        round: 0,
        total_rounds: 0,
        matchups: Vec::new(),
        assignments: Vec::new(),
        submitted: HashSet::new(),
        current: 0,
        scores: BTreeMap::new(),
        used: HashSet::new(),
        round_matchups: Vec::new(),
        action_log: Vec::new(),
        voting_timeout: None,
        writing_timeout: None,
        writing_closed_round: 0,
        audience_votes: BTreeMap::new(),
        audience_changes: BTreeMap::new(),
    }))
}

/// `String.prototype.trim`.
fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}

/// A whole number from 0, as `z.number().int().min(0)` takes it.
fn whole(value: &Value) -> Option<f64> {
    value.as_f64().filter(|n| n.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(n))
}

/// `SubmitAnswerSchema`.
fn parse_answer(data: &Value) -> Option<(f64, &str)> {
    let object = data.as_object()?;
    let index = whole(object.get("promptIndex")?)?;
    let answer = object.get("answer")?.as_str()?;
    let length = answer.encode_utf16().count();
    (1..=WW_MAX_ANSWER_LENGTH as usize).contains(&length).then(|| (index, js_trim(answer)))
}

/// `CastVoteSchema`.
fn parse_vote(data: &Value) -> Option<(f64, &str)> {
    let object = data.as_object()?;
    let index = whole(object.get("matchupIndex")?)?;
    let voted = object.get("votedForUserId")?.as_str().filter(|s| !s.is_empty())?;
    Some((index, voted))
}

fn secs(seconds: i64) -> u64 {
    seconds.max(0) as u64 * 1000
}

impl Game {
    fn log(&mut self, cx: &Cx, kind: &str, payload: Value) {
        let seq = self.action_log.len() + 1;
        self.action_log.push(json!({ "seq": seq, "type": kind, "timestamp": cx.now, "payload": payload }));
    }

    fn begin(&mut self, cx: &mut Cx) {
        self.start_round(cx);
    }

    fn start_round(&mut self, cx: &mut Cx) {
        self.round += 1;
        self.submitted.clear();
        self.current = 0;
        let players: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();

        let pool = self.pack.as_ref().unwrap_or(&self.prompts);
        let mut available: Vec<usize> = (0..pool.len()).filter(|i| !self.used.contains(i)).collect();
        cx.rng().shuffle(&mut available);
        available.truncate(players.len());
        let chosen: Vec<(usize, String)> = available.iter().map(|&i| (i, pool[i].clone())).collect();
        self.used.extend(&available);

        let mut shuffled = players.clone();
        cx.rng().shuffle(&mut shuffled);
        let n = players.len();
        self.matchups = (0..n)
            .filter_map(|i| {
                let (index, text) = chosen.get(i % chosen.len().max(1))?;
                Some(Matchup {
                    prompt_index: *index,
                    prompt_text: text.clone(),
                    a: shuffled[i].clone(),
                    b: shuffled[(i + 1) % n].clone(),
                    answer_a: None,
                    answer_b: None,
                    votes: BTreeMap::new(),
                    percent_a: 0.0,
                    percent_b: 0.0,
                    winner: None,
                    wit_wham: false,
                })
            })
            .collect();
        self.assignments = players
            .into_iter()
            .map(|id| {
                let mine = (0..self.matchups.len()).filter(|&i| self.matchups[i].is_author(&id)).collect();
                (id, mine)
            })
            .collect();
        cx.round(self.round, self.total_rounds);
        self.start_reveal(cx);
    }

    fn prompts_of(&self, mine: &[usize]) -> Vec<Value> {
        mine.iter()
            .filter_map(|&i| {
                let m = self.matchups.get(i)?;
                Some(json!({ "promptIndex": m.prompt_index, "promptText": m.prompt_text, "matchupIndex": i }))
            })
            .collect()
    }

    fn mine(&self, user_id: &str) -> &[usize] {
        self.assignments.iter().find(|a| a.0 == user_id).map_or(&[], |a| &a.1)
    }

    fn start_reveal(&mut self, cx: &mut Cx) {
        self.phase = Phase::PromptReveal;
        for (user_id, mine) in &self.assignments {
            let data = json!({
                "type": "WW_PROMPT_REVEAL",
                "payload": {
                    "round": self.round,
                    "totalRounds": self.total_rounds,
                    "prompts": self.prompts_of(mine),
                },
            });
            cx.player_action(user_id, data);
        }
        let state = self.state_for_spectator(cx);
        cx.emit(To::Spectators, s2c::GAME_STATE_SNAPSHOT, state);
        cx.game_action(json!({
            "type": "WW_PHASE_CHANGE",
            "payload": { "phase": "PROMPT_REVEAL", "round": self.round },
        }));
        self.log(cx, "prompt_reveal", json!({ "round": self.round, "matchupCount": self.matchups.len() }));
        cx.after(secs(WW_PROMPT_REVEAL_DURATION), Tag::new("writing"));
    }

    fn start_writing(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::PromptReveal {
            return;
        }
        self.phase = Phase::Writing;
        let duration = cx.setting_num("writingDuration", WW_WRITING_DURATION);
        cx.broadcast_action("WW_WRITING_START", json!({ "durationSeconds": duration }));
        cx.start_phase_timer(duration);
        if let Some(id) = self.writing_timeout.take() {
            cx.cancel(id);
        }
        self.writing_timeout = Some(cx.after(secs(duration), Tag::new("writing_end")));
    }

    fn end_writing(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Writing || self.writing_closed_round == self.round {
            return;
        }
        self.writing_closed_round = self.round;
        if let Some(id) = self.writing_timeout.take() {
            cx.cancel(id);
        }
        cx.clear_phase_timer();
        cx.broadcast_action("WW_WRITING_END", Value::Null);
        cx.after(1000, Tag::n("writing_grace", self.round));
    }

    fn fill_and_vote(&mut self, round: i64, cx: &mut Cx) {
        if self.phase != Phase::Writing || self.round != round {
            return;
        }
        let safety = || Some(WW_SAFETY_QUIP.to_owned());
        for m in &mut self.matchups {
            if m.answer_a.as_deref().unwrap_or("").is_empty() {
                m.answer_a = safety();
            }
            if m.answer_b.as_deref().unwrap_or("").is_empty() {
                m.answer_b = safety();
            }
        }
        let payload = json!({
            "round": self.round,
            "submittedCount": self.submitted.len(),
            "totalPlayers": cx.env.players.len(),
        });
        self.log(cx, "writing_end", payload);
        self.start_voting(cx);
    }

    fn start_voting(&mut self, cx: &mut Cx) {
        if self.current >= self.matchups.len() {
            self.show_round_results(cx);
            return;
        }
        if let Some(id) = self.voting_timeout.take() {
            cx.cancel(id);
        }
        self.phase = Phase::Voting;
        self.audience_votes.clear();
        self.audience_changes.clear();
        let duration = cx.setting_num("votingDuration", WW_VOTING_DURATION);
        let m = &self.matchups[self.current];
        cx.broadcast_action(
            "WW_MATCHUP_START",
            json!({
                "matchupIndex": self.current,
                "totalMatchups": self.matchups.len(),
                "promptText": m.prompt_text,
                "answerA": m.answer_a,
                "answerB": m.answer_b,
                "playerA": m.a,
                "playerB": m.b,
                "durationSeconds": duration,
            }),
        );
        let state = self.state_for_spectator(cx);
        cx.emit(To::Spectators, s2c::GAME_STATE_SNAPSHOT, state);
        cx.start_phase_timer(duration);
        self.voting_timeout = Some(cx.after(secs(duration), Tag::n("voting_end", self.current as i64)));
    }

    fn end_voting(&mut self, expected: usize, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Voting || expected != self.current {
            return;
        }
        if let Some(id) = self.voting_timeout.take() {
            cx.cancel(id);
        }
        cx.clear_phase_timer();
        if self.current >= self.matchups.len() {
            return;
        }
        self.resolve(cx);
        self.show_matchup_results(cx);
    }

    fn resolve(&mut self, cx: &Cx) {
        let index = self.current;
        let audience: i64 =
            self.audience_votes.values().map(|v| if *v == self.matchups[index].a { 1 } else { -1 }).sum();
        let m = &mut self.matchups[index];
        let mut votes_a = m.votes.values().filter(|v| **v == m.a).count() as u32;
        let mut votes_b = m.votes.values().filter(|v| **v == m.b).count() as u32;
        match audience.cmp(&0) {
            std::cmp::Ordering::Greater => votes_a += 1,
            std::cmp::Ordering::Less => votes_b += 1,
            std::cmp::Ordering::Equal => {}
        }
        let (percent_a, percent_b, winner, wit_wham) = tally(votes_a, votes_b);
        m.percent_a = percent_a;
        m.percent_b = percent_b;
        m.winner = winner.map(|w| if w == 0 { m.a.clone() } else { m.b.clone() });
        m.wit_wham = wit_wham;
        let score_a = points(m.answer_a.as_deref(), m.percent_a, m.wham_by(&m.a));
        let score_b = points(m.answer_b.as_deref(), m.percent_b, m.wham_by(&m.b));
        let payload = json!({
            "round": self.round,
            "matchupIndex": index,
            "prompt": m.prompt_text,
            "playerA": m.a,
            "playerB": m.b,
            "answerA": m.answer_a,
            "answerB": m.answer_b,
            "votePercentA": m.percent_a,
            "votePercentB": m.percent_b,
            "winnerId": m.winner,
            "isWitWham": m.wit_wham,
            "scoreA": score_a,
            "scoreB": score_b,
        });
        *self.scores.entry(m.a.clone()).or_insert(0.0) += score_a;
        *self.scores.entry(m.b.clone()).or_insert(0.0) += score_b;
        self.log(cx, "matchup_resolved", payload);
    }

    /// A matchup with its players' names; `unknown` stands for one who has left, and leaves the name out if None.
    fn shown(&self, m: &Matchup, cx: &Cx, unknown: Option<&str>) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("promptText".into(), m.prompt_text.clone().into());
        for (side, id, answer) in [("A", &m.a, &m.answer_a), ("B", &m.b, &m.answer_b)] {
            out.insert(format!("player{side}"), id.clone().into());
            if let Some(name) = cx.env.player(id).map(|p| p.user_name.as_str()).or(unknown) {
                out.insert(format!("player{side}Name"), name.into());
            }
            out.insert(format!("answer{side}"), json!(answer));
        }
        out.insert("votePercentA".into(), json!(m.percent_a));
        out.insert("votePercentB".into(), json!(m.percent_b));
        out.insert("winnerId".into(), json!(m.winner));
        out.insert("isWitWham".into(), m.wit_wham.into());
        out
    }

    fn show_matchup_results(&mut self, cx: &mut Cx) {
        self.phase = Phase::MatchupResults;
        let mut payload = self.shown(&self.matchups[self.current], cx, Some("Unknown"));
        payload.insert("matchupIndex".into(), self.current.into());
        payload.insert("scores".into(), json!(self.scores));
        cx.broadcast_action("WW_MATCHUP_RESULT", payload);
        cx.after(secs(WW_MATCHUP_RESULTS_DURATION), Tag::n("next_matchup", self.current as i64));
    }

    fn public_matchups(&self, cx: &Cx) -> Vec<Value> {
        self.matchups.iter().map(|m| Value::Object(self.shown(m, cx, Some("Unknown")))).collect()
    }

    fn show_round_results(&mut self, cx: &mut Cx) {
        self.phase = Phase::RoundResults;
        self.round_matchups.push(self.matchups.clone());
        let payload = json!({
            "round": self.round,
            "totalRounds": self.total_rounds,
            "scores": self.scores,
            "matchups": self.public_matchups(cx),
        });
        cx.broadcast_action("WW_ROUND_RESULTS", payload);
        cx.start_phase_timer(WW_ROUND_RESULTS_DURATION);
        cx.after(secs(WW_ROUND_RESULTS_DURATION), Tag::n("next_round", self.round));
    }

    fn connected(cx: &Cx, user_id: &str) -> bool {
        cx.env.player(user_id).is_some_and(|p| p.is_connected)
    }

    fn connected_writers(&self, cx: &Cx) -> Vec<&str> {
        self.assignments
            .iter()
            .filter(|(id, mine)| !mine.is_empty() && Self::connected(cx, id))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    fn submitted_writers(&self, cx: &Cx) -> (usize, usize) {
        let writers = self.connected_writers(cx);
        (writers.iter().filter(|id| self.submitted.contains(**id)).count(), writers.len())
    }

    fn eligible<'a>(m: &'a Matchup, cx: &'a Cx) -> impl Iterator<Item = &'a str> {
        cx.env.players.iter().filter(|p| p.is_connected && !m.is_author(&p.user_id)).map(|p| p.user_id.as_str())
    }

    fn end_writing_if_all_submitted(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Writing {
            return;
        }
        let (submitted, writers) = self.submitted_writers(cx);
        if writers > 0 && submitted == writers {
            self.end_writing(cx);
        }
    }

    fn end_voting_if_all_voted(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Voting {
            return;
        }
        let Some(m) = self.matchups.get(self.current) else { return };
        let all = {
            let mut voters = Self::eligible(m, cx).peekable();
            voters.peek().is_some() && voters.all(|id| m.votes.contains_key(id))
        };
        if all {
            self.end_voting(self.current, cx);
        }
    }

    fn broadcast_submit_count(&self, cx: &mut Cx) {
        let (submitted, total) = self.submitted_writers(cx);
        cx.broadcast_action("WW_SUBMIT_COUNT", json!({ "submittedCount": submitted, "totalPlayers": total }));
    }

    fn broadcast_vote_count(&self, index: usize, cx: &mut Cx) {
        let Some(m) = self.matchups.get(index) else { return };
        let total = Self::eligible(m, cx).count().max(1);
        cx.broadcast_action(
            "WW_VOTE_COUNT",
            json!({ "matchupIndex": index, "voteCount": m.votes.len(), "totalVoters": total }),
        );
    }

    fn submit_answer(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Writing {
            return;
        }
        let Some((index, answer)) = parse_answer(data) else { return };
        let Some(m) = self.matchups.iter_mut().find(|m| m.prompt_index as f64 == index && m.is_author(user_id)) else {
            return;
        };
        if m.a == user_id {
            m.answer_a = Some(answer.to_owned());
        } else {
            m.answer_b = Some(answer.to_owned());
        }
        let all = self.mine(user_id).iter().all(|&i| {
            let m = &self.matchups[i];
            if m.a == user_id { m.answer_a.is_some() } else { m.answer_b.is_some() }
        });
        if all {
            self.submitted.insert(user_id.to_owned());
        }
        self.broadcast_submit_count(cx);
        let index = index as u64;
        cx.player_action(user_id, json!({ "type": "WW_ANSWER_ACCEPTED", "payload": { "promptIndex": index } }));
        self.log(cx, "answer_submitted", json!({ "userId": user_id, "promptIndex": index }));
        self.end_writing_if_all_submitted(cx);
    }

    /// A vote for one of the two who are up now; returns the matchup's place.
    fn current_vote<'a>(&self, data: &'a Value) -> Option<(usize, &'a str)> {
        let (index, voted) = parse_vote(data)?;
        if index != self.current as f64 {
            return None;
        }
        let m = self.matchups.get(self.current)?;
        (voted == m.a || voted == m.b).then_some((self.current, voted))
    }

    fn cast_vote(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Voting {
            return;
        }
        let Some((index, voted)) = self.current_vote(data) else { return };
        let m = &mut self.matchups[index];
        if m.is_author(user_id) {
            return;
        }
        m.votes.insert(user_id.to_owned(), voted.to_owned());
        self.broadcast_vote_count(index, cx);
        self.end_voting_if_all_voted(cx);
    }

    fn time_remaining(cx: &Cx) -> i64 {
        cx.timer_snapshot().filter(|t| !t.infinite).map_or(0, |t| t.remaining)
    }

    /// Per player: what a round's matchups earned them.
    fn earned(matchups: &[Matchup], user_id: &str) -> f64 {
        matchups
            .iter()
            .map(|m| {
                if m.a == user_id {
                    points(m.answer_a.as_deref(), m.percent_a, m.wham_by(user_id))
                } else if m.b == user_id {
                    points(m.answer_b.as_deref(), m.percent_b, m.wham_by(user_id))
                } else {
                    0.0
                }
            })
            .sum()
    }

    fn awards(&self, cx: &Cx) -> Vec<Award> {
        #[derive(Default)]
        struct Stats {
            total: f64,
            played: u32,
            whams: u32,
            best: f64,
        }
        let mut stats: Vec<(&str, Stats)> =
            cx.env.players.iter().map(|p| (p.user_id.as_str(), Stats::default())).collect();
        for m in self.round_matchups.iter().flatten() {
            for (id, percent) in [(&m.a, m.percent_a), (&m.b, m.percent_b)] {
                let Some((_, s)) = stats.iter_mut().find(|s| s.0 == id) else { continue };
                s.played += 1;
                s.total += percent;
                if m.wham_by(id) {
                    s.whams += 1;
                }
                if percent > 50.0 && percent > s.best {
                    s.best = percent;
                }
            }
        }
        let mut awards = Vec::new();
        let award = |user_id: &str, title: &str, description: String, icon: &str| Award {
            user_id: user_id.to_owned(),
            title: title.to_owned(),
            description,
            icon: icon.to_owned(),
        };
        let mut pleaser: Option<(&str, f64)> = None;
        for (id, s) in stats.iter().filter(|s| s.1.played > 0) {
            let average = s.total / f64::from(s.played);
            if pleaser.is_none_or(|p| average > p.1) {
                pleaser = Some((id, average));
            }
        }
        if let Some((id, average)) = pleaser.filter(|p| p.1 > 0.0) {
            let text = format!("Averaged {}% of votes per matchup", (average + 0.5).floor());
            awards.push(award(id, "Crowd Pleaser", text, "heart"));
        }
        let mut champion: Option<(&str, u32)> = None;
        for (id, s) in &stats {
            if s.whams > 0 && champion.is_none_or(|c| s.whams > c.1) {
                champion = Some((id, s.whams));
            }
        }
        if let Some((id, count)) = champion {
            let text = format!("Won {count} matchup{} unanimously", if count > 1 { "s" } else { "" });
            awards.push(award(id, "Wit-Wham!", text, "zap"));
        }
        let mut horse: Option<(&str, f64)> = None;
        for (id, s) in &stats {
            if s.best > 0.0 && horse.is_none_or(|h| s.best > h.1) {
                horse = Some((id, s.best));
            }
        }
        if let Some((id, percent)) = horse.filter(|h| h.1 > 75.0) {
            let text = format!("Won a matchup with {percent}% of the vote");
            awards.push(award(id, "Dark Horse", text, "trending-up"));
        }
        awards
    }
}

impl Minigame for Game {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        for player in &cx.env.players {
            self.scores.insert(player.user_id.clone(), 0.0);
        }
        self.total_rounds = cx.setting_num("totalRounds", WW_TOTAL_ROUNDS);
        let code = cx.setting_str("packCode", "");
        if code.is_empty() {
            self.begin(cx);
        } else {
            cx.request(Tag::new("pack"), Request::Pack { code, game: "wit-war", checked: false });
        }
    }

    fn answered(&mut self, _tag: Tag, answer: Value, cx: &mut Cx) {
        if !cx.running() || self.round != 0 {
            return;
        }
        if let Some(lines) = answer.as_array() {
            let mut lines: Vec<String> = lines.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect();
            if lines.len() < cx.env.players.len() * self.total_rounds.max(0) as usize {
                lines.extend(self.prompts.iter().cloned());
            }
            self.pack = Some(lines);
        }
        self.begin(cx);
        // The first snapshot went out before there were prompts.
        if cx.running() {
            self.broadcast_initial_state(cx);
        }
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "WW_SUBMIT_ANSWER" => self.submit_answer(user_id, data, cx),
            "WW_CAST_VOTE" => self.cast_vote(user_id, data, cx),
            _ => {}
        }
    }

    fn audience_vote(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Voting {
            return;
        }
        let Some((index, voted)) = self.current_vote(data) else { return };
        let changes = self.audience_changes.entry(user_id.to_owned()).or_insert(0);
        if *changes >= 5 {
            return;
        }
        *changes += 1;
        self.audience_votes.insert(user_id.to_owned(), voted.to_owned());
        let count = self.audience_votes.len();
        cx.broadcast_action("WW_AUDIENCE_COUNT", json!({ "matchupIndex": index, "count": count }));
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "writing" => self.start_writing(cx),
            "writing_end" => self.end_writing(cx),
            "writing_grace" => self.fill_and_vote(tag.n, cx),
            "voting_end" => self.end_voting(tag.n as usize, cx),
            "next_matchup" => {
                if self.phase == Phase::MatchupResults && self.current as i64 == tag.n {
                    self.current += 1;
                    self.start_voting(cx);
                }
            }
            "next_round" => {
                if self.phase != Phase::RoundResults || self.round != tag.n {
                    return;
                }
                cx.clear_phase_timer();
                if self.round < self.total_rounds {
                    self.start_round(cx);
                } else {
                    self.phase = Phase::GameOver;
                    cx.finish();
                }
            }
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let mut out = json!({
            "phase": self.phase.name(),
            "currentRound": self.round,
            "totalRounds": self.total_rounds,
            "scores": self.scores,
            "timeRemaining": Self::time_remaining(cx),
        });
        let Some(map) = out.as_object_mut() else { return out };
        match self.phase {
            Phase::PromptReveal | Phase::Writing => {
                let (submitted, total) = self.submitted_writers(cx);
                map.insert("prompts".into(), self.prompts_of(self.mine(user_id)).into());
                map.insert("submittedCount".into(), submitted.into());
                map.insert("totalPlayers".into(), total.into());
                map.insert("hasSubmitted".into(), self.submitted.contains(user_id).into());
            }
            Phase::Voting => {
                let m = self.matchups.get(self.current);
                map.insert("matchupIndex".into(), self.current.into());
                map.insert("totalMatchups".into(), self.matchups.len().into());
                if let Some(m) = m {
                    map.insert("promptText".into(), m.prompt_text.clone().into());
                    map.insert("answerA".into(), json!(m.answer_a));
                    map.insert("answerB".into(), json!(m.answer_b));
                    map.insert("playerA".into(), m.a.clone().into());
                    map.insert("playerB".into(), m.b.clone().into());
                    map.insert("isAuthor".into(), m.is_author(user_id).into());
                }
                map.insert("myVote".into(), json!(m.and_then(|m| m.votes.get(user_id))));
                map.insert("voteCount".into(), m.map_or(0, |m| m.votes.len()).into());
                map.insert("totalVoters".into(), m.map_or(1, |m| Self::eligible(m, cx).count().max(1)).into());
            }
            Phase::MatchupResults => {
                let m = self.matchups.get(self.current);
                map.insert("matchupIndex".into(), self.current.into());
                let shown = m.map_or(Value::Null, |m| Value::Object(self.shown(m, cx, None)));
                map.insert("matchup".into(), shown);
            }
            Phase::RoundResults | Phase::GameOver => {
                map.insert("matchups".into(), self.public_matchups(cx).into());
            }
        }
        out
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let m = self.matchups.get(self.current);
        let voting = self.phase == Phase::Voting;
        let (submitted, total) = self.submitted_writers(cx);
        let current = m.map_or(Value::Null, |m| {
            let mut shown = self.shown(m, cx, Some("Unknown"));
            // Who voted for whom stays private until the vote closes.
            shown.insert("votes".into(), if voting { json!({}) } else { json!(m.votes) });
            Value::Object(shown)
        });
        let mut out = json!({
            "phase": self.phase.name(),
            "currentRound": self.round,
            "totalRounds": self.total_rounds,
            "scores": self.scores,
            "matchupIndex": self.current,
            "totalMatchups": self.matchups.len(),
            "timeRemaining": Self::time_remaining(cx),
            "submittedCount": submitted,
            "totalPlayers": total,
            "voteCount": m.map_or(0, |m| m.votes.len()),
            "totalVoters": m.map_or(1, |m| Self::eligible(m, cx).count().max(1)),
            "audienceCount": if voting { self.audience_votes.len() } else { 0 },
            "allPrompts": self.public_matchups(cx),
            "currentMatchup": current,
        });
        if matches!(self.phase, Phase::RoundResults | Phase::GameOver)
            && let Some(map) = out.as_object_mut()
        {
            map.insert("matchups".into(), self.public_matchups(cx).into());
        }
        out
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: self.scores.get(&p.user_id).copied().unwrap_or(0.0),
                rank: 0,
                deltas: self
                    .round_matchups
                    .iter()
                    .enumerate()
                    .map(|(i, round)| (format!("round_{}", i + 1), Self::earned(round, &p.user_id)))
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        for (i, ranking) in rankings.iter_mut().enumerate() {
            ranking.rank = i as u32 + 1;
        }
        let rounds: Vec<Vec<Value>> =
            self.round_matchups.iter().map(|r| r.iter().map(Matchup::record).collect()).collect();
        Results {
            rankings,
            awards: self.awards(cx),
            game_specific_data: json!({
                "roundMatchups": rounds,
                "totalRounds": self.total_rounds,
                "gameLog": {
                    "type": "wit-war",
                    "initialState": { "totalRounds": self.total_rounds, "playerCount": cx.env.players.len() },
                    "actions": self.action_log,
                },
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn player_disconnect(&mut self, _user_id: &str, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        if self.phase == Phase::Writing {
            self.broadcast_submit_count(cx);
            self.end_writing_if_all_submitted(cx);
        } else if self.phase == Phase::Voting {
            self.broadcast_vote_count(self.current, cx);
            self.end_voting_if_all_voted(cx);
        }
    }
}
