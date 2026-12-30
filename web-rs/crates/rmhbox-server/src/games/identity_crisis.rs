//! `server/rmhbox/minigames/identity-crisis`: everyone is someone, and sees all but who they are themselves.
//!
//! Secrecy: a player's state and every message to a player are built field by field; their own identity is in none of
//! them before the reveal. A guess's text reaches the guesser and spectators only. Who voted what is never sent.

pub mod rules;

use std::collections::BTreeMap;
use std::path::Path;

use rmhbox_rules::games::identity_crisis as wire;
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Request, Results, Tag, TimerId, To};
use rules::Identity;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Assign,
    Ask,
    Vote,
    Result,
    Final,
    Reveal,
}

impl Phase {
    fn word(self) -> &'static str {
        match self {
            Self::Assign => "ASSIGN",
            Self::Ask => "ASK",
            Self::Vote => "VOTE",
            Self::Result => "RESULT",
            Self::Final => "FINAL",
            Self::Reveal => "REVEAL",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Asking,
    Solved,
    Stopped,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Self::Asking => "asking",
            Self::Solved => "solved",
            Self::Stopped => "stopped",
        }
    }
}

struct Guess {
    kind: &'static str,
    text: String,
    correct: bool,
    points: i64,
}

impl Guess {
    fn view(&self, whose: Option<&str>, text: bool) -> wire::GuessView {
        wire::GuessView {
            user_id: whose.map(str::to_owned),
            kind: self.kind.to_owned(),
            text: text.then(|| self.text.clone()),
            correct: self.correct,
            points: self.points,
        }
    }
}

struct Player {
    id: String,
    identity: Identity,
    status: Status,
    slots_used: i64,
    guesses: Vec<Guess>,
    score: i64,
}

impl Player {
    fn view(&self) -> wire::IdentityView {
        wire::IdentityView { name: self.identity.name.clone(), category: self.identity.category.clone() }
    }
    /// `early`, `final` or `missed`.
    fn outcome(&self) -> &'static str {
        match self.guesses.iter().find(|g| g.correct) {
            Some(g) if g.kind == "early" => "early",
            Some(_) => "final",
            None => "missed",
        }
    }
}

struct Question {
    turn: i64,
    asker: String,
    text: String,
    voters: Vec<String>,
    votes: Vec<(String, &'static str)>,
    counts: Option<wire::Counts>,
}

impl Question {
    fn wire(&self) -> wire::Question {
        wire::Question { turn_number: self.turn, asker_id: self.asker.clone(), text: self.text.clone() }
    }
    fn verdict(&self) -> Option<&'static str> {
        self.counts.map(rules::plurality)
    }
}

struct State {
    phase: Phase,
    per_player: i64,
    ask_seconds: i64,
    hard: bool,
    game_number: u32,
    /// In the order of the lobby, as they were dealt.
    players: Vec<Player>,
    order: Vec<String>,
    cursor: i64,
    total_slots: i64,
    turn: i64,
    asker: Option<String>,
    /// The question being voted on; once its vote has closed it is the last of `questions` (`current_closed`).
    current: Option<Question>,
    /// Questions whose vote has closed.
    questions: Vec<Question>,
    current_closed: bool,
    finalists: Vec<String>,
    final_guessed: Vec<String>,
    solved_order: Vec<String>,
    started_phase: u64,
    ends_phase: u64,
}

impl State {
    fn player(&self, id: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.id == id)
    }
    fn player_mut(&mut self, id: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == id)
    }
    /// The question being voted on, or just voted on.
    fn on_table(&self) -> Option<&Question> {
        match self.current_closed {
            true => self.questions.last(),
            false => self.current.as_ref(),
        }
    }
    fn all_solved(&self) -> bool {
        self.players.iter().all(|p| p.status == Status::Solved)
    }
    fn slots_left(&self, player: &Player) -> i64 {
        (self.per_player - player.slots_used).max(0)
    }
}

pub struct IdentityCrisis {
    pool: Vec<Identity>,
    state: Option<State>,
    started_at: u64,
    log: Vec<Value>,
    phase_timer: Option<TimerId>,
    paused_at: u64,
    /// Points of final guesses, which the others are not told of before the reveal.
    hidden: Vec<(String, i64)>,
    /// Asks waiting to hear whether the asker is timed out: turn, asker, what they sent.
    asks: Vec<(i64, String, Value)>,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("identity-crisis/identities.json")).ok()?;
    Some(Box::new(IdentityCrisis {
        pool: rules::parse_identities(&text),
        state: None,
        started_at: 0,
        log: Vec::new(),
        phase_timer: None,
        paused_at: 0,
        hidden: Vec::new(),
        asks: Vec::new(),
    }))
}

fn connected(cx: &Cx, id: &str) -> bool {
    cx.env.player(id).is_none_or(|p| p.is_connected)
}

/// The action for every player and for the spectators (`None`).
fn per_viewer(cx: &mut Cx, build: impl Fn(Option<&str>, &Cx) -> Option<Value>) {
    let ids: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
    for id in ids {
        if let Some(payload) = build(Some(&id), cx) {
            cx.player_action(&id, payload);
        }
    }
    if let Some(payload) = build(None, cx) {
        cx.emit(To::Spectators, s2c::GAME_ACTION, payload);
    }
}

fn others(st: &State, viewer: Option<&str>, cx: &Cx) -> Vec<wire::Other> {
    let others = st.players.iter().filter(|p| Some(p.id.as_str()) != viewer);
    others
        .map(|p| wire::Other { user_id: p.id.clone(), user_name: cx.env.name(&p.id).to_owned(), identity: p.view() })
        .collect()
}

fn reveal(st: &State, cx: &Cx) -> Vec<wire::Revealed> {
    let players = st.players.iter();
    players
        .map(|p| wire::Revealed {
            user_id: p.id.clone(),
            user_name: cx.env.name(&p.id).to_owned(),
            identity: p.view(),
            outcome: p.outcome().to_owned(),
            points: p.guesses.iter().map(|g| g.points).sum(),
        })
        .collect()
}

fn object<V: Into<Value>>(entries: impl Iterator<Item = (String, V)>) -> Value {
    Value::Object(entries.map(|(k, v)| (k, v.into())).collect::<Map<_, _>>())
}

fn text_field(data: &Value, most: usize) -> Option<&str> {
    let text = data.get("text")?.as_str()?;
    (text.chars().count() <= most).then_some(text)
}

impl IdentityCrisis {
    fn act(&mut self, kind: &str, payload: Value, at: u64) {
        let seq = self.log.len() + 1;
        self.log.push(json!({ "seq": seq, "type": kind, "payload": payload, "timestamp": at }));
    }

    fn cancel_phase(&mut self, cx: &mut Cx) {
        if let Some(id) = self.phase_timer.take() {
            cx.cancel(id);
        }
    }

    fn schedule(&mut self, kind: &'static str, seconds: i64, cx: &mut Cx) {
        self.cancel_phase(cx);
        self.phase_timer = Some(cx.after(seconds.max(0) as u64 * 1000, Tag::new(kind)));
    }

    fn enter(&mut self, phase: Phase, seconds: i64, now: u64) {
        if let Some(st) = &mut self.state {
            st.phase = phase;
            st.started_phase = now;
            st.ends_phase = now + seconds.max(0) as u64 * 1000;
        }
    }

    fn deal(&mut self, pool: &[Identity], from_pack: bool, cx: &mut Cx) {
        let per_player = cx.setting_num("questionsPerPlayer", wire::DEFAULT_QUESTIONS_PER_PLAYER);
        let ask_seconds = cx.setting_num("askSeconds", wire::DEFAULT_ASK_SECONDS);
        let hard = cx.setting_bool("hardIdentities", false);
        let game_number = cx.env.prior_games + 1;
        let ids: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        let drawn = rules::draw(pool, ids.len(), game_number, hard, from_pack, cx.rng());
        if drawn.len() < ids.len() {
            // The TypeScript calls onError; the bundled identities are far more than a lobby.
            cx.finish();
            return;
        }
        let players: Vec<Player> = ids
            .iter()
            .zip(drawn)
            .map(|(id, identity)| Player {
                id: id.clone(),
                identity: identity.clone(),
                status: Status::Asking,
                slots_used: 0,
                guesses: Vec::new(),
                score: 0,
            })
            .collect();
        let mut order = ids;
        cx.rng().shuffle(&mut order);
        let total_slots = order.len() as i64 * per_player;
        self.state = Some(State {
            phase: Phase::Assign,
            per_player,
            ask_seconds,
            hard,
            game_number,
            players,
            order,
            cursor: 0,
            total_slots,
            turn: 0,
            asker: None,
            current: None,
            questions: Vec::new(),
            current_closed: false,
            finalists: Vec::new(),
            final_guessed: Vec::new(),
            solved_order: Vec::new(),
            started_phase: cx.now,
            ends_phase: cx.now + wire::ASSIGN_SECONDS as u64 * 1000,
        });
        cx.round(0, total_slots);
        let Some(st) = &self.state else { return };
        per_viewer(cx, |viewer, cx| {
            Some(json!({
                "type": "IC_ASSIGN",
                "order": st.order,
                "questionsPerPlayer": per_player,
                "totalSlots": total_slots,
                "duration": wire::ASSIGN_SECONDS,
                "others": others(st, viewer, cx),
            }))
        });
        cx.start_phase_timer(wire::ASSIGN_SECONDS);
        self.schedule("next_turn", wire::ASSIGN_SECONDS, cx);
    }

    fn next_turn(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &mut self.state else { return };
        if st.phase == Phase::Reveal {
            return;
        }
        st.asker = None;
        if st.all_solved() {
            return self.start_reveal(cx);
        }
        while st.cursor < st.total_slots && !st.order.is_empty() {
            let id = st.order[st.cursor as usize % st.order.len()].clone();
            st.cursor += 1;
            if st.player(&id).is_some_and(|p| p.status == Status::Asking) && connected(cx, &id) {
                return self.start_ask(id, cx);
            }
        }
        self.start_final(cx);
    }

    fn start_ask(&mut self, id: String, cx: &mut Cx) {
        let Some(st) = &mut self.state else { return };
        let seconds = st.ask_seconds;
        st.turn += 1;
        st.asker = Some(id.clone());
        st.current = None;
        st.current_closed = false;
        self.enter(Phase::Ask, seconds, cx.now);
        let Some(st) = &self.state else { return };
        cx.round(st.cursor, st.total_slots);
        let Some(player) = st.player(&id) else { return };
        let left = st.per_player - player.slots_used;
        let identity = player.view();
        per_viewer(cx, |viewer, cx| {
            let own = viewer == Some(id.as_str());
            let mut said = json!({
                "type": if own { "IC_TURN_START_SELF" } else { "IC_TURN_START" },
                "turnNumber": st.turn,
                "totalSlots": st.total_slots,
                "askerId": id,
                "askerName": cx.env.name(&id),
                "slotsLeft": left,
                "duration": seconds,
            });
            if !own {
                said["askerIdentity"] = json!(identity);
            }
            Some(said)
        });
        cx.start_phase_timer(seconds);
        self.schedule("ask_timeout", seconds, cx);
    }

    /// The turn ran out with no question: it is skipped, and the slot is spent.
    fn ask_timed_out(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &mut self.state else { return };
        let (Phase::Ask, Some(asker)) = (st.phase, st.asker.clone()) else { return };
        if let Some(player) = st.player_mut(&asker) {
            player.slots_used += 1;
        }
        let turn = st.turn;
        self.act("ask_timeout", json!({ "turnNumber": turn, "askerId": asker }), cx.now);
        cx.game_action(json!({ "type": "IC_ASK_TIMEOUT", "turnNumber": turn, "askerId": asker }));
        cx.clear_phase_timer();
        self.next_turn(cx);
    }

    fn close_vote(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &mut self.state else { return };
        if st.phase != Phase::Vote {
            return;
        }
        let Some(mut question) = st.current.take() else { return };
        self.cancel_phase(cx);
        cx.clear_phase_timer();
        let count = |v: &str| question.votes.iter().filter(|x| x.1 == v).count() as u32;
        let counts = wire::Counts { yes: count("yes"), no: count("no"), maybe: count("maybe") };
        question.counts = Some(counts);
        let entry = json!({
            "turnNumber": question.turn,
            "askerId": question.asker,
            "counts": counts,
            "plurality": rules::plurality(counts),
        });
        let mut said = entry.clone();
        said["type"] = json!("IC_VOTE_RESULT");
        said["duration"] = json!(wire::RESULT_SECONDS);
        let Some(st) = &mut self.state else { return };
        st.questions.push(question);
        st.current_closed = true;
        self.enter(Phase::Result, wire::RESULT_SECONDS, cx.now);
        self.act("vote_result", entry, cx.now);
        cx.game_action(said);
        cx.start_phase_timer(wire::RESULT_SECONDS);
        self.schedule("next_turn", wire::RESULT_SECONDS, cx);
    }

    fn start_final(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &mut self.state else { return };
        for player in st.players.iter().filter(|p| p.status != Status::Solved) {
            if !st.finalists.contains(&player.id) {
                st.finalists.push(player.id.clone());
            }
        }
        if st.finalists.is_empty() {
            return self.start_reveal(cx);
        }
        st.asker = None;
        st.current = None;
        st.current_closed = false;
        let finalists = st.finalists.clone();
        self.enter(Phase::Final, wire::FINAL_SECONDS, cx.now);
        cx.game_action(json!({ "type": "IC_FINAL_START", "duration": wire::FINAL_SECONDS, "finalists": finalists }));
        cx.start_phase_timer(wire::FINAL_SECONDS);
        self.schedule("reveal", wire::FINAL_SECONDS, cx);
        self.reveal_if_final_done(cx);
    }

    fn start_reveal(&mut self, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| st.phase == Phase::Reveal) {
            return;
        }
        self.cancel_phase(cx);
        cx.clear_phase_timer();
        if let Some(st) = &mut self.state {
            st.asker = None;
        }
        self.enter(Phase::Reveal, wire::REVEAL_SECONDS, cx.now);
        let Some(st) = &self.state else { return };
        cx.game_action(json!({
            "type": "IC_REVEAL",
            "duration": wire::REVEAL_SECONDS,
            "players": reveal(st, cx),
            "scores": object(st.players.iter().map(|p| (p.id.clone(), p.score))),
        }));
        cx.start_phase_timer(wire::REVEAL_SECONDS);
        self.schedule("end", wire::REVEAL_SECONDS, cx);
    }

    // ─── Input ───────────────────────────────────────────────────

    /// The only place a question's text comes in. Whether the asker is timed out of messages is asked first.
    fn ask(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        if st.phase != Phase::Ask || st.asker.as_deref() != Some(user) {
            return;
        }
        if text_field(data, wire::MAX_QUESTION_LENGTH * 4).and_then(rules::clean_question).is_none() {
            return;
        }
        let turn = st.turn;
        self.asks.push((turn, user.to_owned(), data.clone()));
        let tag = Tag { kind: "restricted", n: turn, who: user.to_owned() };
        cx.request(tag, Request::Restricted { user_id: user.to_owned() });
    }

    fn asked(&mut self, user: &str, data: &Value, restricted: bool, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        if st.phase != Phase::Ask || st.asker.as_deref() != Some(user) {
            return;
        }
        let Some(text) = text_field(data, wire::MAX_QUESTION_LENGTH * 4).and_then(rules::clean_question) else {
            return;
        };
        if restricted {
            // `restrictedChatError()`.
            cx.emit(
                To::Player(user.to_owned()),
                s2c::ERROR,
                json!({
                    "code": "FEATURE_RESTRICTED",
                    "message": "This is restricted on your account. See Settings, Account status",
                }),
            );
            self.cancel_phase(cx);
            return self.ask_timed_out(cx);
        }
        let Some(st) = &mut self.state else { return };
        let turn = st.turn;
        let voters: Vec<String> = st.players.iter().map(|p| p.id.clone()).filter(|id| id != user).collect();
        if let Some(player) = st.player_mut(user) {
            player.slots_used += 1;
        }
        let total = voters.len();
        st.current = Some(Question {
            turn,
            asker: user.to_owned(),
            text: text.clone(),
            voters,
            votes: Vec::new(),
            counts: None,
        });
        st.current_closed = false;
        self.cancel_phase(cx);
        cx.clear_phase_timer();
        self.enter(Phase::Vote, wire::VOTE_SECONDS, cx.now);
        self.act("question_asked", json!({ "turnNumber": turn, "askerId": user, "text": text }), cx.now);
        cx.game_action(json!({
            "type": "IC_QUESTION",
            "turnNumber": turn,
            "askerId": user,
            "text": text,
            "totalVoters": total,
            "duration": wire::VOTE_SECONDS,
        }));
        cx.start_phase_timer(wire::VOTE_SECONDS);
        self.schedule("close_vote", wire::VOTE_SECONDS, cx);
        self.close_vote_if_complete(cx);
    }

    fn vote(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let Some(st) = &mut self.state else { return };
        if st.phase != Phase::Vote {
            return;
        }
        let Some(question) = &mut st.current else { return };
        if !question.voters.iter().any(|v| v == user) || question.votes.iter().any(|v| v.0 == user) {
            return;
        }
        let vote = match data.get("vote").and_then(Value::as_str) {
            Some("yes") => "yes",
            Some("no") => "no",
            Some("maybe") => "maybe",
            _ => return,
        };
        question.votes.push((user.to_owned(), vote));
        cx.player_action(user, json!({ "type": "IC_VOTE_ACK", "turnNumber": question.turn, "vote": vote }));
        cx.game_action(json!({
            "type": "IC_VOTE_PROGRESS",
            "turnNumber": question.turn,
            "received": question.votes.len(),
            "total": question.voters.len(),
        }));
        self.close_vote_if_complete(cx);
    }

    fn close_vote_if_complete(&mut self, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        let (Phase::Vote, Some(question)) = (st.phase, &st.current) else { return };
        let waiting = question.voters.iter().any(|id| connected(cx, id) && !question.votes.iter().any(|v| v.0 == *id));
        if !waiting {
            self.close_vote(cx);
        }
    }

    fn guess(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        let Some(player) = st.player(user) else { return };
        let phase = st.phase;
        let asker_is_me = st.asker.as_deref() == Some(user);
        let kind = match phase {
            Phase::Ask | Phase::Vote => {
                if player.status != Status::Asking || (phase == Phase::Vote && asker_is_me) {
                    return;
                }
                "early"
            }
            Phase::Final => {
                if !st.finalists.iter().any(|id| id == user) || st.final_guessed.iter().any(|id| id == user) {
                    return;
                }
                "final"
            }
            _ => return,
        };
        let Some(text) = text_field(data, wire::MAX_GUESS_LENGTH * 4) else { return };
        let Some((text, correct)) = rules::judge(text, &player.identity) else { return };
        let left = st.slots_left(player);
        let early = kind == "early";
        // 20 a question slot not used; early, up to 300 more by how many were left.
        let points = match (early, correct) {
            (true, true) => {
                let ratio = if st.per_player > 0 { (left as f64 / st.per_player as f64).clamp(0.0, 1.0) } else { 0.0 };
                200 + (300.0 * ratio).round() as i64 + 20 * left
            }
            (true, false) => -100,
            (false, true) => 200 + 20 * left,
            (false, false) => 0,
        };
        let turn = if early { st.turn } else { 0 };
        let Some(st) = &mut self.state else { return };
        if !early {
            st.final_guessed.push(user.to_owned());
            if points > 0 {
                match self.hidden.iter_mut().find(|h| h.0 == user) {
                    Some(h) => h.1 += points,
                    None => self.hidden.push((user.to_owned(), points)),
                }
            }
        }
        if correct {
            st.solved_order.push(user.to_owned());
        }
        let Some(player) = st.player_mut(user) else { return };
        if early {
            player.status = if correct { Status::Solved } else { Status::Stopped };
        } else if correct {
            player.status = Status::Solved;
        }
        player.guesses.push(Guess { kind, text: text.clone(), correct, points });
        player.score += points;
        let (total, status) = (player.score, player.status.word());
        self.act(
            "guess",
            json!({
                "userId": user,
                "kind": kind,
                "text": text,
                "correct": correct,
                "points": points,
                "turnNumber": turn,
                "slotsLeft": left,
            }),
            cx.now,
        );
        cx.player_action(
            user,
            json!({ "type": "IC_GUESS_RESULT", "kind": kind, "correct": correct, "points": points, "newTotalScore": total }),
        );
        // The others learn that a guess was made, and of an early one whether it was right. Never the text.
        per_viewer(cx, |viewer, _| {
            if viewer == Some(user) {
                return None;
            }
            let mut said = json!({ "type": "IC_PLAYER_GUESSED", "userId": user, "kind": kind });
            if early || viewer.is_none() {
                said["correct"] = json!(correct);
                said["status"] = json!(status);
            }
            if viewer.is_none() {
                said["text"] = json!(text);
            }
            Some(said)
        });
        let Some(st) = &self.state else { return };
        per_viewer(cx, |viewer, _| Some(json!({ "type": "IC_SCORE_UPDATE", "scores": self.scores(st, viewer) })));

        if st.all_solved() {
            return self.start_reveal(cx);
        }
        if !early {
            return self.reveal_if_final_done(cx);
        }
        // An asker who guesses before asking gives the turn up.
        if phase == Phase::Ask && asker_is_me {
            self.cancel_phase(cx);
            cx.clear_phase_timer();
            self.next_turn(cx);
        }
    }

    fn reveal_if_final_done(&mut self, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        if st.phase != Phase::Final {
            return;
        }
        let waiting = st.finalists.iter().any(|id| connected(cx, id) && !st.final_guessed.contains(id));
        if !waiting {
            self.start_reveal(cx);
        }
    }

    // ─── Views ───────────────────────────────────────────────────

    /// The scores `viewer` may read: before the reveal a final guess's points are in the guesser's own total only.
    fn scores(&self, st: &State, viewer: Option<&str>) -> Value {
        let open = st.phase == Phase::Reveal || viewer.is_none();
        object(st.players.iter().map(|p| {
            let hidden = self.hidden.iter().find(|h| h.0 == p.id && !open && viewer != Some(p.id.as_str()));
            (p.id.clone(), p.score - hidden.map_or(0, |h| h.1))
        }))
    }

    /// The fields every viewer gets.
    fn base(&self, st: &State, viewer: Option<&str>, cx: &Cx) -> Value {
        let timer = cx.timer_snapshot();
        let fallback = st.ends_phase.saturating_sub(cx.now).div_ceil(1000) as i64;
        let question = st.on_table();
        let masked = st.phase == Phase::Final && viewer.is_some();
        let history: Vec<wire::PastQuestion> = st
            .questions
            .iter()
            .map(|q| wire::PastQuestion {
                turn_number: q.turn,
                asker_id: q.asker.clone(),
                asker_name: cx.env.name(&q.asker).to_owned(),
                text: q.text.clone(),
                counts: q.counts,
                plurality: q.verdict().map(str::to_owned),
            })
            .collect();
        let result = question
            .filter(|_| st.phase == Phase::Result)
            .and_then(|q| q.counts.map(|counts| json!({ "counts": counts, "plurality": rules::plurality(counts) })));
        json!({
            "phase": st.phase.word(),
            "questionsPerPlayer": st.per_player,
            "order": st.order,
            "cursor": st.cursor,
            "totalSlots": st.total_slots,
            "turnNumber": st.turn,
            "askerId": st.asker,
            "askerName": st.asker.as_deref().map(|id| cx.env.name(id)),
            "question": question.map(Question::wire),
            "votesReceived": question.map_or(0, |q| q.votes.len()),
            "totalVoters": question.map_or(0, |q| q.voters.len()),
            "result": result,
            "questionHistory": history,
            "statuses": object(st.players.iter().map(|p| {
                let hide = masked && viewer != Some(p.id.as_str()) && st.finalists.contains(&p.id);
                (p.id.clone(), if hide { "final" } else { p.status.word() })
            })),
            "slotsLeft": object(st.players.iter().map(|p| (p.id.clone(), st.slots_left(p)))),
            "finalists": st.finalists,
            "finalGuessedIds": st.final_guessed,
            "scores": self.scores(st, viewer),
            "phaseStartedAt": st.started_phase,
            "phaseEndsAt": st.ends_phase,
            "timeRemaining": timer.filter(|t| !t.infinite).map_or(fallback, |t| t.remaining),
            "paused": cx.paused(),
        })
    }

    fn rankings(&self, st: &State, cx: &Cx) -> Vec<Ranking> {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|member| {
                let player = st.player(&member.user_id);
                let guesses = player.into_iter().flat_map(|p| p.guesses.iter().enumerate());
                Ranking {
                    user_id: member.user_id.clone(),
                    user_name: member.user_name.clone(),
                    score: player.map_or(0, |p| p.score) as f64,
                    rank: 0,
                    deltas: guesses
                        .map(|(i, g)| (format!("guess_{}_{}", i + 1, g.kind), g.points as f64))
                        .collect::<BTreeMap<_, _>>(),
                }
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        let scores: Vec<f64> = rankings.iter().map(|r| r.score).collect();
        for r in &mut rankings {
            r.rank = 1 + scores.iter().filter(|s| **s > r.score).count() as u32;
        }
        rankings
    }

    fn awards(&self, st: &State) -> Vec<Award> {
        let award = |id: &str, title: &str, description: String, icon: &str| Award {
            user_id: id.to_owned(),
            title: title.to_owned(),
            description,
            icon: icon.to_owned(),
        };
        let mut awards = Vec::new();
        let first = st.solved_order.first();
        if let Some(first) = first {
            awards.push(award(first, "Self-Aware", "Worked out who they were first".into(), "eye"));
        }
        // The asker with the most questions the table answered clearly.
        let mut clear: Vec<(&str, u32)> = Vec::new();
        for q in st.questions.iter().filter(|q| matches!(q.verdict(), Some("yes" | "no"))) {
            match clear.iter_mut().find(|c| c.0 == q.asker) {
                Some(c) => c.1 += 1,
                None => clear.push((&q.asker, 1)),
            }
        }
        let mut best: Option<(&str, u32)> = None;
        for entry in clear {
            if best.is_none_or(|b| entry.1 > b.1) {
                best = Some(entry);
            }
        }
        if let Some((id, n)) = best {
            awards.push(award(id, "Philosopher", format!("{n} questions with a clear answer"), "brain"));
        }
        let bold = st
            .players
            .iter()
            .find(|p| p.guesses.iter().any(|g| g.kind == "early" && g.correct) && Some(&p.id) != first);
        if let Some(p) = bold {
            awards.push(award(&p.id, "Bold Move", "Guessed right before the final round".into(), "zap"));
        }
        awards
    }

    fn game_log(&self, st: &State, cx: &Cx) -> Value {
        let mut actions = self.log.clone();
        for p in &st.players {
            let payload = json!({
                "userId": p.id,
                "identity": p.identity.name,
                "category": p.identity.category,
                "outcome": p.outcome(),
                "slotsUsed": p.slots_used,
            });
            let seq = actions.len() + 1;
            actions.push(json!({ "seq": seq, "type": "identity_reveal", "payload": payload, "timestamp": cx.now }));
        }
        let finals: Vec<Value> = self
            .rankings(st, cx)
            .iter()
            .map(|r| json!({ "userId": r.user_id, "userName": r.user_name, "score": r.score, "rank": r.rank }))
            .collect();
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let assignments: Vec<Value> = st
            .players
            .iter()
            .map(|p| json!({ "userId": p.id, "identity": p.identity.name, "category": p.identity.category }))
            .collect();
        json!({
            "minigameId": "identity-crisis",
            "version": 1,
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "players": players,
            "initialState": {
                "questionsPerPlayer": st.per_player,
                "askSeconds": st.ask_seconds,
                "hardIdentities": st.hard,
                "gameNumber": st.game_number,
                "questionOrder": st.order,
                "identityAssignments": assignments,
            },
            "actions": actions,
            "finalResults": finals,
        })
    }
}

impl Minigame for IdentityCrisis {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        let code = cx.setting_str("packCode", "");
        if code.is_empty() {
            let pool = std::mem::take(&mut self.pool);
            self.deal(&pool, false, cx);
            self.pool = pool;
            return;
        }
        cx.request(Tag::new("pack"), Request::Pack { code, game: "identity-crisis", checked: true });
    }

    fn answered(&mut self, tag: Tag, answer: Value, cx: &mut Cx) {
        match tag.kind {
            "pack" => {
                if !cx.running() || self.state.is_some() {
                    return;
                }
                let lines = answer.as_array().into_iter().flatten().filter_map(Value::as_str);
                let mut pool: Vec<Identity> = lines
                    .enumerate()
                    .filter_map(|(i, line)| {
                        let (name, aliases) = rules::pack_identity(line)?;
                        Some(Identity {
                            id: format!("pack-{}", i + 1),
                            name,
                            aliases,
                            category: String::new(),
                            difficulty: "easy".into(),
                        })
                    })
                    .collect();
                // A pack large enough for the table is the whole pool; a small one has the bundled ones mixed in.
                let use_pack = pool.len() >= cx.env.players.len();
                if !use_pack {
                    pool.extend(self.pool.iter().cloned());
                }
                self.deal(&pool, use_pack, cx);
                if cx.running() && self.state.is_some() {
                    self.broadcast_initial_state(cx);
                }
            }
            "restricted" => {
                let Some(at) = self.asks.iter().position(|a| a.0 == tag.n && a.1 == tag.who) else { return };
                let (turn, user, data) = self.asks.remove(at);
                if cx.running() && self.state.as_ref().is_some_and(|st| st.turn == turn) {
                    self.asked(&user, &data, answer == Value::Bool(true), cx);
                }
            }
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        self.phase_timer = None;
        match tag.kind {
            "next_turn" => self.next_turn(cx),
            "ask_timeout" => self.ask_timed_out(cx),
            "close_vote" => self.close_vote(cx),
            "reveal" => self.start_reveal(cx),
            "end" if cx.running() => cx.finish(),
            _ => {}
        }
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        let seated = self.state.as_ref().is_some_and(|st| st.player(user_id).is_some());
        if !cx.running() || !seated {
            return;
        }
        match action {
            "ask" => self.ask(user_id, data, cx),
            "vote" => self.vote(user_id, data, cx),
            "guess" => self.guess(user_id, data, cx),
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let Some(st) = &self.state else { return json!({ "viewer": "player" }) };
        let mine = st.player(user_id);
        let question = st.on_table();
        let shows = matches!(st.phase, Phase::Ask | Phase::Vote | Phase::Result);
        let asker = st.asker.as_deref().filter(|id| *id != user_id && shows).and_then(|id| st.player(id));
        let guesses: Vec<wire::GuessView> =
            mine.into_iter().flat_map(|p| &p.guesses).map(|g| g.view(None, false)).collect();
        let mut out = self.base(st, Some(user_id), cx);
        out["viewer"] = json!("player");
        out["others"] = json!(others(st, Some(user_id), cx));
        out["askerIdentity"] = json!(asker.map(Player::view));
        out["myStatus"] = json!(mine.map(|p| p.status.word()));
        out["myVote"] = json!(question.and_then(|q| q.votes.iter().find(|v| v.0 == user_id)).map(|v| v.1));
        out["myFinalGuessed"] = json!(st.final_guessed.iter().any(|id| id == user_id));
        out["myGuesses"] = json!(guesses);
        out["reveal"] = json!((st.phase == Phase::Reveal).then(|| reveal(st, cx)));
        out
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let Some(st) = &self.state else { return json!({ "viewer": "spectator" }) };
        let question = st.on_table();
        let asker = st.asker.as_deref().and_then(|id| st.player(id));
        let guesses: Vec<wire::GuessView> =
            st.players.iter().flat_map(|p| p.guesses.iter().map(|g| g.view(Some(&p.id), true))).collect();
        let mut out = self.base(st, None, cx);
        out["viewer"] = json!("spectator");
        out["others"] = json!(others(st, None, cx));
        out["askerIdentity"] = json!(asker.map(Player::view));
        out["myStatus"] = Value::Null;
        out["myVote"] = Value::Null;
        out["myFinalGuessed"] = json!(false);
        out["myGuesses"] = json!([]);
        out["guesses"] = json!(guesses);
        out["voteTotals"] = json!(question.map(|q| json!({ "received": q.votes.len(), "total": q.voters.len() })));
        out["reveal"] = json!((st.phase == Phase::Reveal).then(|| reveal(st, cx)));
        out
    }

    fn pause_changed(&mut self, paused: bool, cx: &mut Cx) {
        if paused {
            self.paused_at = cx.now;
            return;
        }
        if self.paused_at > 0
            && let Some(st) = &mut self.state
        {
            st.ends_phase += cx.now - self.paused_at;
        }
        self.paused_at = 0;
    }

    fn player_disconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &self.state else { return };
        // A disconnected asker gives their turn up now.
        if st.phase == Phase::Ask && st.asker.as_deref() == Some(user_id) {
            self.cancel_phase(cx);
            return self.ask_timed_out(cx);
        }
        self.close_vote_if_complete(cx);
        self.reveal_if_final_done(cx);
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if self.state.is_none() {
            return;
        }
        let state = self.state_for_player(user_id, cx);
        cx.emit(To::Player(user_id.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let duration = (cx.now - self.started_at) as f64;
        let Some(st) = &self.state else {
            return Results { game_specific_data: json!({}), duration, ..Results::default() };
        };
        Results {
            rankings: self.rankings(st, cx),
            awards: self.awards(st),
            game_specific_data: json!({ "questionsAsked": st.questions.len(), "gameLog": self.game_log(st, cx) }),
            duration,
        }
    }
}
