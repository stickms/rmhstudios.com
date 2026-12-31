//! `server/rmhbox/minigames/category-crash/handler.ts`.

use std::collections::BTreeMap;
use std::path::Path;

use rmhbox_rules::constants as c;
use rmhbox_rules::games::category_crash::{self as rules, Category, PlayerResult, RoundResults, Tally, Unicode};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

pub const UNICODE: Unicode =
    Unicode { decompose: |text| text.nfkd().collect(), is_mark: unicode_normalization::char::is_combining_mark };

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("category-crash/categories.json")).ok()?;
    let categories: Vec<Category> = serde_json::from_str(&text).ok()?;
    Some(Box::new(CategoryCrash { all: categories, ..Default::default() }))
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Reveal,
    Input,
    PeerReview,
    RoundResults,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Reveal => "REVEAL",
            Phase::Input => "INPUT",
            Phase::PeerReview => "PEER_REVIEW",
            Phase::RoundResults => "ROUND_RESULTS",
        }
    }
}

/// What the pending phase timer does.
#[derive(Clone, Copy)]
enum Then {
    Input,
    Grace,
    EndInput,
    Advance,
    NextRound,
}

#[derive(Default)]
struct Sheet {
    user: String,
    answers: Vec<Option<String>>,
    locked: bool,
}

#[derive(Clone)]
struct Vote {
    voter: String,
    target: String,
    category: usize,
    crash: bool,
}

#[derive(Clone, PartialEq)]
struct Crash {
    crasher: String,
    target: String,
    category: usize,
}

#[derive(Default)]
pub struct CategoryCrash {
    all: Vec<Category>,
    started_at: u64,
    pending: Option<(TimerId, Then, i64, Phase, usize)>,
    per_round: usize,
    review_secs: i64,
    phase: Phase,
    round: i64,
    total_rounds: i64,
    letter: String,
    categories: Vec<Category>,
    sheets: Vec<Sheet>,
    crashes: Vec<Crash>,
    votes: Vec<Vote>,
    voting_index: usize,
    /// userId and their label, in the order the labels were dealt.
    labels: Vec<(String, String)>,
    scores: Vec<(String, i64)>,
    used_categories: Vec<String>,
    used_letters: Vec<String>,
    results: Vec<RoundResults>,
    log: Vec<Value>,
    pending_players: Vec<String>,
    crash_counts: BTreeMap<String, i64>,
    time_remaining: i64,
}

fn rejected(cx: &mut Cx, user: &str, kind: &str, reason: &str) {
    cx.player_action(user, json!({ "type": kind, "reason": reason }));
}

/// Both to the player and to the spectators who follow them.
fn mirrored(cx: &mut Cx, user: &str, data: Value) {
    cx.player_action(user, data.clone());
    cx.emit(To::Followers(user.to_owned()), s2c::GAME_ACTION, data);
}

/// `z.array(z.union([z.string().max(50), z.null()])).min(1).max(7)` under `answers`.
fn parse_answers(data: &Value, lower: bool) -> Option<Vec<Option<String>>> {
    let list = data.get("answers")?.as_array()?;
    if list.is_empty() || list.len() > rules::MAX_CATEGORIES {
        return None;
    }
    list.iter()
        .map(|item| match item {
            Value::Null => Some(None),
            Value::String(s) if s.encode_utf16().count() <= c::CC_MAX_ANSWER_LENGTH as usize => {
                let trimmed = rules::js_trim(s);
                Some(Some(if lower { trimmed.to_lowercase() } else { trimmed.to_owned() }))
            }
            _ => None,
        })
        .collect()
}

/// `{ targetUserId, categoryIndex }`.
fn parse_target(data: &Value) -> Option<(&str, usize)> {
    let target = data.get("targetUserId")?.as_str().filter(|t| !t.is_empty())?;
    let index = data.get("categoryIndex")?.as_f64()?;
    (index.fract() == 0.0 && (0.0..=(rules::MAX_CATEGORIES - 1) as f64).contains(&index))
        .then_some((target, index as usize))
}

impl CategoryCrash {
    fn log(&mut self, kind: &str, payload: Value, cx: &Cx) {
        let seq = self.log.len() + 1;
        self.log.push(json!({ "seq": seq, "type": kind, "timestamp": cx.now, "payload": payload }));
    }

    fn category_name(&self, i: usize) -> String {
        self.categories.get(i).map_or_else(String::new, |c| c.name.clone())
    }

    fn sheet(&self, user: &str) -> Option<&Sheet> {
        self.sheets.iter().find(|s| s.user == user)
    }

    fn label<'a>(&'a self, user: &'a str) -> &'a str {
        self.labels.iter().find(|(u, _)| u == user).map_or(user, |(_, l)| l)
    }

    fn real<'a>(&'a self, target: &'a str) -> &'a str {
        self.labels.iter().find(|(_, l)| l == target).map_or(target, |(u, _)| u)
    }

    fn scores_record(&self) -> Value {
        Value::Object(self.scores.iter().map(|(u, s)| (u.clone(), json!(s))).collect())
    }

    fn label_record(&self) -> Value {
        Value::Object(self.labels.iter().map(|(u, l)| (u.clone(), json!(l))).collect())
    }

    fn anonymized(&self) -> Value {
        self.sheets.iter().map(|s| json!({ "anonymousLabel": self.label(&s.user), "answers": s.answers })).collect()
    }

    fn locked_count(&self) -> usize {
        self.sheets.iter().filter(|s| s.locked).count()
    }

    fn cancel_advance(&mut self, cx: &mut Cx) {
        if let Some((id, ..)) = self.pending.take() {
            cx.cancel(id);
        }
    }

    fn schedule(&mut self, then: Then, ms: u64, cx: &mut Cx) {
        self.cancel_advance(cx);
        let id = cx.after(ms, Tag::new("advance"));
        self.pending = Some((id, then, self.round, self.phase, self.voting_index));
    }

    fn start_round(&mut self, cx: &mut Cx) {
        if !cx.running() || (self.round > 0 && self.phase != Phase::RoundResults) {
            return;
        }
        self.cancel_advance(cx);

        for user in std::mem::take(&mut self.pending_players) {
            if cx.env.player(&user).is_some() && !self.scores.iter().any(|(u, _)| *u == user) {
                self.scores.push((user, 0));
            }
        }

        self.round += 1;
        let Some(letter) = rules::select_letter(&self.used_letters, cx.rng()) else {
            cx.finish();
            return;
        };
        self.letter = letter;
        self.used_letters.push(self.letter.clone());
        self.categories = rules::select_categories(&self.all, &self.used_categories, self.per_round, cx.rng());
        self.used_categories.extend(self.categories.iter().map(|c| c.id.clone()));

        self.sheets.clear();
        self.crashes.clear();
        self.votes.clear();
        self.voting_index = 0;
        self.labels.clear();
        self.crash_counts.clear();
        for player in &cx.env.players {
            if self.scores.iter().any(|(u, _)| *u == player.user_id) {
                let user = player.user_id.clone();
                self.crash_counts.insert(user.clone(), 0);
                self.sheets.push(Sheet { user, answers: vec![None; self.categories.len()], locked: false });
            }
        }

        self.phase = Phase::Reveal;
        self.time_remaining = c::CC_REVEAL;
        let names: Vec<&str> = self.categories.iter().map(|c| c.name.as_str()).collect();
        let payload = json!({ "round": self.round, "letter": self.letter, "categories": names });
        self.log("round_start", payload, cx);
        cx.round(self.round, self.total_rounds);
        cx.game_action(json!({
            "type": "CC_ROUND_START",
            "round": self.round,
            "totalRounds": self.total_rounds,
            "letter": self.letter,
            "categories": self.categories,
            "duration": c::CC_REVEAL,
        }));
        cx.start_phase_timer(c::CC_REVEAL);
        self.schedule(Then::Input, c::CC_REVEAL as u64 * 1000, cx);
    }

    fn start_input(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Reveal {
            return;
        }
        self.phase = Phase::Input;
        let players = cx.env.players.len() as i64;
        let duration = (cx.setting_num("inputDuration", c::CC_INPUT_DURATION) + (players - 2).max(0) * 15).min(180);
        self.time_remaining = duration;
        cx.game_action(json!({ "type": "CC_INPUT_START", "duration": duration, "timeRemaining": duration }));
        cx.start_phase_timer(duration);
        self.schedule(Then::Grace, duration.max(0) as u64 * 1000, cx);
    }

    fn locked_entry(&self, at: usize) -> Value {
        let sheet = &self.sheets[at];
        let answers: Vec<Value> = self
            .categories
            .iter()
            .enumerate()
            .map(|(i, cat)| {
                json!({ "category": cat.name, "answer": sheet.answers.get(i).and_then(|a| a.as_deref()).unwrap_or("") })
            })
            .collect();
        json!({ "round": self.round, "userId": sheet.user, "answers": answers })
    }

    fn end_input(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Input {
            return;
        }
        self.cancel_advance(cx);
        cx.clear_phase_timer();
        for at in 0..self.sheets.len() {
            if !self.sheets[at].locked {
                self.sheets[at].locked = true;
                let entry = self.locked_entry(at);
                self.log("answers_locked", entry, cx);
            }
        }
        self.start_peer_review(cx);
    }

    fn start_peer_review(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.phase = Phase::PeerReview;
        self.voting_index = 0;
        self.votes.clear();

        let mut shuffled: Vec<String> = self.sheets.iter().map(|s| s.user.clone()).collect();
        cx.rng().shuffle(&mut shuffled);
        self.labels = shuffled.into_iter().enumerate().map(|(i, u)| (u, format!("Player {}", i + 1))).collect();

        cx.game_action(json!({
            "type": "CC_PEER_REVIEW_START",
            "duration": self.review_secs,
            "timeRemaining": self.review_secs,
            "anonymizedAnswers": self.anonymized(),
            "categories": self.categories,
            "letter": self.letter,
            "currentVotingCategoryIndex": 0,
        }));
        for sheet in &self.sheets {
            let label = self.label(&sheet.user);
            cx.player_action(&sheet.user, json!({ "type": "CC_MY_ANONYMOUS_LABEL", "myAnonymousLabel": label }));
        }
        self.start_review_timer(cx);
    }

    fn start_review_timer(&mut self, cx: &mut Cx) {
        self.time_remaining = self.review_secs;
        cx.start_phase_timer(self.review_secs);
        self.schedule(Then::Advance, self.review_secs as u64 * 1000, cx);
    }

    fn advance_voting(&mut self, round: i64, from: f64, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::PeerReview || self.round != round || self.voting_index as f64 != from {
            return;
        }
        self.cancel_advance(cx);
        let next = self.voting_index + 1;
        if next >= self.categories.len() {
            cx.clear_phase_timer();
            self.show_results(cx);
            return;
        }
        self.voting_index = next;
        cx.game_action(json!({
            "type": "CC_VOTING_CATEGORY_CHANGED",
            "currentVotingCategoryIndex": next,
            "duration": self.review_secs,
        }));
        self.start_review_timer(cx);
    }

    fn show_results(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::PeerReview {
            return;
        }
        self.cancel_advance(cx);
        self.phase = Phase::RoundResults;
        self.time_remaining = c::CC_ROUND_RESULTS;

        let result = self.compute_round(cx);
        for sheet in &self.sheets {
            let points = result.player_results.get(&sheet.user).map_or(0, |p| p.round_score);
            match self.scores.iter_mut().find(|(u, _)| *u == sheet.user) {
                Some((_, score)) => *score += points,
                None => self.scores.push((sheet.user.clone(), points)),
            }
        }
        self.results.push(result.clone());

        let names = |list: &[usize]| list.iter().map(|&i| self.category_name(i)).collect::<Vec<_>>();
        let scores: Vec<Value> = self
            .sheets
            .iter()
            .filter_map(|s| result.player_results.get(&s.user))
            .map(|p| {
                json!({
                    "userId": p.user_id,
                    "points": p.round_score,
                    "validAnswers": p.unique_indices.len(),
                    "crashedAnswers": p.crashed_indices.len(),
                    "duplicateAnswers": p.duplicate_indices.len(),
                    "duplicatedCategories": names(&p.duplicate_indices),
                    "crashedCategories": names(&p.crashed_indices),
                    "uniqueCategories": names(&p.unique_indices),
                })
            })
            .collect();
        let payload = json!({ "round": self.round, "letter": self.letter, "scores": scores });
        self.log("round_end", payload, cx);

        cx.game_action(json!({
            "type": "CC_ROUND_RESULTS",
            "round": self.round,
            "results": result,
            "scores": self.scores_record(),
            "duration": c::CC_ROUND_RESULTS,
            "anonymizationMap": self.label_record(),
        }));
        cx.start_phase_timer(c::CC_ROUND_RESULTS);
        self.schedule(Then::NextRound, c::CC_ROUND_RESULTS as u64 * 1000, cx);
    }

    fn tallies(&self, category: usize) -> BTreeMap<String, Tally> {
        self.sheets
            .iter()
            .map(|sheet| {
                let count = |crash: bool| {
                    self.votes
                        .iter()
                        .filter(|v| v.target == sheet.user && v.category == category && v.crash == crash)
                        .count() as u32
                };
                (self.label(&sheet.user).to_owned(), Tally { crash: count(true), safe: count(false) })
            })
            .collect()
    }

    fn compute_round(&self, cx: &Cx) -> RoundResults {
        let letter = self.letter.to_lowercase();
        let count = self.categories.len();
        let crashed = |user: &str, category: usize| {
            let of = |crash: bool| {
                self.votes.iter().filter(|v| v.target == user && v.category == category && v.crash == crash).count()
            };
            of(true) > of(false)
        };
        let lowered = |sheet: &Sheet, i: usize| {
            sheet
                .answers
                .get(i)
                .and_then(|a| a.as_deref())
                .map_or_else(String::new, |a| rules::js_trim(a).to_lowercase())
        };

        // For each category, who shares their answer with somebody.
        let shared: Vec<Vec<&str>> = (0..count)
            .map(|i| {
                let entries: Vec<(&str, String)> = self
                    .sheets
                    .iter()
                    .filter_map(|s| {
                        let answer = lowered(s, i);
                        (!answer.is_empty() && answer.starts_with(&letter) && !crashed(&s.user, i))
                            .then_some((s.user.as_str(), answer))
                    })
                    .collect();
                let answers: Vec<&str> = entries.iter().map(|(_, a)| a.as_str()).collect();
                rules::group_matching(&answers, UNICODE)
                    .into_iter()
                    .filter(|g| g.len() > 1)
                    .flatten()
                    .map(|at| entries[at].0)
                    .collect()
            })
            .collect();

        let player_results = self
            .sheets
            .iter()
            .map(|sheet| {
                let mut result = PlayerResult {
                    user_id: sheet.user.clone(),
                    user_name: cx.env.name(&sheet.user).to_owned(),
                    answers: sheet.answers.clone(),
                    ..Default::default()
                };
                for (i, sharers) in shared.iter().enumerate() {
                    let answer = lowered(sheet, i);
                    let points = if answer.is_empty() || !answer.starts_with(&letter) {
                        result.invalid_indices.push(i);
                        0
                    } else if crashed(&sheet.user, i) {
                        result.crashed_indices.push(i);
                        0
                    } else if sharers.contains(&sheet.user.as_str()) {
                        result.duplicate_indices.push(i);
                        c::CC_SHARED_POINTS
                    } else {
                        result.unique_indices.push(i);
                        c::CC_UNIQUE_POINTS
                    };
                    result.points_per_category.push(points);
                    result.round_score += points;
                }
                (sheet.user.clone(), result)
            })
            .collect();

        RoundResults {
            round_number: self.round,
            letter: self.letter.clone(),
            categories: self.categories.clone(),
            player_results,
        }
    }

    fn base(&self) -> serde_json::Map<String, Value> {
        let base = json!({
            "phase": self.phase.name(),
            "currentRound": self.round,
            "totalRounds": self.total_rounds,
            "letter": self.letter,
            "categories": self.categories,
            "scores": self.scores_record(),
            "timeRemaining": self.time_remaining,
        });
        match base {
            Value::Object(map) => map,
            _ => Default::default(),
        }
    }

    fn state(&self, extra: Value) -> Value {
        let mut base = self.base();
        if let Value::Object(extra) = extra {
            base.extend(extra);
        }
        Value::Object(base)
    }

    fn results_state(&self) -> Value {
        self.state(json!({ "roundResults": self.results.last(), "anonymizationMap": self.label_record() }))
    }

    fn save(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let submit_len = self.categories.len();
        if self.phase != Phase::Input {
            return;
        }
        let Some(sheet) = self.sheets.iter_mut().find(|s| s.user == user && !s.locked) else { return };
        let Some(answers) = parse_answers(data, false).filter(|a| a.len() == submit_len) else {
            rejected(cx, user, "CC_SAVE_REJECTED", "invalid_input");
            return;
        };
        sheet.answers = answers;
        mirrored(cx, user, json!({ "type": "CC_ANSWERS_SAVED", "answers": sheet.answers }));
    }

    fn submit(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Input {
            return;
        }
        let Some(at) = self.sheets.iter().position(|s| s.user == user && !s.locked) else { return };
        let Some(answers) = parse_answers(data, true).filter(|a| a.len() == self.categories.len()) else {
            rejected(cx, user, "CC_SUBMIT_REJECTED", "invalid_input");
            return;
        };
        self.sheets[at].answers = answers;
        self.sheets[at].locked = true;
        let entry = self.locked_entry(at);
        self.log("answers_locked", entry, cx);
        mirrored(cx, user, json!({ "type": "CC_ANSWERS_SUBMITTED" }));
        cx.game_action(json!({
            "type": "CC_LOCK_STATUS",
            "lockedCount": self.locked_count(),
            "totalPlayers": self.sheets.len(),
        }));
    }

    fn crash(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::PeerReview {
            return;
        }
        let parsed = parse_target(data).filter(|(_, i)| *i < self.categories.len());
        let Some((target, category)) = parsed else {
            rejected(cx, user, "CC_CRASH_REJECTED", "invalid_input");
            return;
        };
        let real = self.real(target).to_owned();
        if real == user {
            rejected(cx, user, "CC_CRASH_REJECTED", "cannot_crash_self");
            return;
        }
        let Some(sheet) = self.sheet(&real) else {
            rejected(cx, user, "CC_CRASH_REJECTED", "invalid_target");
            return;
        };
        let crash = Crash { crasher: user.to_owned(), target: real.clone(), category };
        if self.crashes.contains(&crash) {
            rejected(cx, user, "CC_CRASH_REJECTED", "duplicate_crash");
            return;
        }
        let answer = sheet.answers.get(category).and_then(|a| a.clone()).unwrap_or_default();
        if !rules::normalize_answer(&answer, UNICODE).is_empty()
            && self.sheets.iter().any(|other| {
                other.user != real
                    && rules::answers_match(
                        other.answers.get(category).and_then(|a| a.as_deref()),
                        Some(&answer),
                        UNICODE,
                    )
            })
        {
            rejected(cx, user, "CC_CRASH_REJECTED", "answer_already_pre_crashed");
            return;
        }
        self.crashes.push(crash);
        *self.crash_counts.entry(user.to_owned()).or_insert(0) += 1;
        let payload = json!({
            "round": self.round,
            "crasherId": user,
            "targetUserId": real,
            "categoryIndex": category,
            "category": self.category_name(category),
            "crashedAnswer": answer,
        });
        self.log("crash", payload, cx);
        mirrored(cx, user, json!({ "type": "CC_CRASH_RECORDED", "targetUserId": target, "categoryIndex": category }));
    }

    fn uncrash(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::PeerReview {
            return;
        }
        let Some((target, category)) = parse_target(data) else {
            rejected(cx, user, "CC_UNCRASH_REJECTED", "invalid_input");
            return;
        };
        let real = self.real(target);
        let found = self.crashes.iter().position(|c| c.crasher == user && c.target == real && c.category == category);
        let Some(found) = found else {
            rejected(cx, user, "CC_UNCRASH_REJECTED", "crash_not_found");
            return;
        };
        self.crashes.remove(found);
        let count = self.crash_counts.entry(user.to_owned()).or_insert(0);
        *count = (*count - 1).max(0);
        mirrored(cx, user, json!({ "type": "CC_UNCRASH_RECORDED", "targetUserId": target, "categoryIndex": category }));
    }

    fn vote(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::PeerReview {
            return;
        }
        let vote = data.get("vote").and_then(Value::as_str).filter(|v| *v == "crash" || *v == "safe");
        let (Some((target, category)), Some(vote)) = (parse_target(data), vote) else {
            rejected(cx, user, "CC_CRASH_REJECTED", "invalid_input");
            return;
        };
        if category != self.voting_index {
            rejected(cx, user, "CC_CRASH_REJECTED", "wrong_category");
            return;
        }
        let real = self.real(target).to_owned();
        if real == user {
            rejected(cx, user, "CC_CRASH_REJECTED", "cannot_vote_self");
            return;
        }
        if self.sheet(&real).is_none() {
            rejected(cx, user, "CC_CRASH_REJECTED", "invalid_target");
            return;
        }
        let is_crash = vote == "crash";
        self.votes.retain(|v| !(v.voter == user && v.target == real && v.category == category));
        self.votes.push(Vote { voter: user.to_owned(), target: real.clone(), category, crash: is_crash });
        let crash = Crash { crasher: user.to_owned(), target: real, category };
        if !is_crash {
            self.crashes.retain(|c| *c != crash);
        } else if !self.crashes.contains(&crash) {
            self.crashes.push(crash);
        }
        cx.player_action(
            user,
            json!({ "type": "CC_VOTE_RECORDED", "targetUserId": target, "categoryIndex": category, "vote": vote }),
        );
        let tallies = self.tallies(category);
        cx.game_action(json!({ "type": "CC_VOTE_TALLIES", "categoryIndex": category, "tallies": tallies }));
    }

    fn awards(&self, cx: &Cx) -> Vec<Award> {
        struct Stats<'a> {
            user: &'a str,
            unique: usize,
            crashes: usize,
            full_houses: usize,
        }
        let award = |user: &str, title: &str, description: String, icon: &str| Award {
            user_id: user.to_owned(),
            title: title.to_owned(),
            description,
            icon: icon.to_owned(),
        };
        let mut stats: Vec<Stats> =
            cx.env.players.iter().map(|p| Stats { user: &p.user_id, unique: 0, crashes: 0, full_houses: 0 }).collect();
        for round in &self.results {
            for (user, result) in &round.player_results {
                if let Some(s) = stats.iter_mut().find(|s| s.user == user) {
                    s.unique += result.unique_indices.len();
                    if result.unique_indices.len() == round.categories.len() {
                        s.full_houses += 1;
                    }
                }
            }
        }
        // In the order players joined, those who have left too.
        let received: Vec<(&str, usize)> = self
            .scores
            .iter()
            .map(|(user, _)| {
                let rounds = self.results.iter().filter_map(|r| r.player_results.get(user));
                (user.as_str(), rounds.map(|p| p.crashed_indices.len()).sum())
            })
            .collect();
        for entry in &self.log {
            if entry["type"] == "crash"
                && let Some(crasher) = entry["payload"]["crasherId"].as_str()
                && let Some(s) = stats.iter_mut().find(|s| s.user == crasher)
            {
                s.crashes += 1;
            }
        }
        let top = |value: fn(&Stats) -> usize| {
            let mut best: Option<(&str, usize)> = None;
            for s in &stats {
                if best.is_none_or(|(_, v)| value(s) > v) {
                    best = Some((s.user, value(s)));
                }
            }
            best.filter(|(_, v)| *v > 0)
        };

        let mut awards = Vec::new();
        if let Some((user, n)) = top(|s| s.unique) {
            let text = format!("Had {n} unique answers no one else thought of");
            awards.push(award(user, "Unique Snowflake", text, "snowflake"));
        }
        let first = self
            .log
            .iter()
            .filter(|a| a["type"] == "answers_locked")
            .min_by_key(|a| a["timestamp"].as_u64())
            .and_then(|a| a["payload"]["userId"].as_str());
        if let Some(user) = first.filter(|u| cx.env.player(u).is_some()) {
            awards.push(award(user, "Speed Demon", "First player to lock in answers".into(), "zap"));
        }
        let mut most: Option<(&str, usize)> = None;
        for &(user, n) in &received {
            if n > most.map_or(0, |(_, v)| v) {
                most = Some((user, n));
            }
        }
        if let Some((user, n)) = most {
            let text = format!("Had {n} answers crashed by other players");
            awards.push(award(user, "Crash Test Dummy", text, "flame"));
        }
        if let Some((user, n)) = top(|s| s.crashes) {
            awards.push(award(user, "Vigilante", format!("Issued {n} crash votes"), "search"));
        }
        if let Some(s) = stats.iter().find(|s| s.full_houses > 0) {
            awards.push(award(s.user, "Full House", "Scored on every category in a round".into(), "home"));
        }
        awards
    }
}

impl Minigame for CategoryCrash {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.per_round = cx
            .setting_num("categoriesPerRound", c::CC_CATEGORIES_PER_ROUND)
            .clamp(1, rules::MAX_CATEGORIES as i64) as usize;
        self.review_secs = cx.setting_num("peerReviewDuration", c::CC_PEER_REVIEW_DURATION).max(1);
        self.total_rounds = cx.setting_num("totalRounds", c::CC_TOTAL_ROUNDS);
        self.scores = cx.env.players.iter().map(|p| (p.user_id.clone(), 0)).collect();
        self.start_round(cx);
    }

    fn input(&mut self, user: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "SAVE_ANSWERS" => self.save(user, data, cx),
            "SUBMIT_ANSWERS" => self.submit(user, data, cx),
            "CRASH_ANSWER" => self.crash(user, data, cx),
            "UNCRASH_ANSWER" => self.uncrash(user, data, cx),
            "VOTE_ANSWER" => self.vote(user, data, cx),
            "ADVANCE_VOTING" if self.phase == Phase::PeerReview && user == cx.env.host_id => {
                let from = data.get("categoryIndex").and_then(Value::as_f64).unwrap_or(self.voting_index as f64);
                self.advance_voting(self.round, from, cx);
            }
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        if tag.kind != "advance" {
            return;
        }
        let Some((_, then, round, phase, index)) = self.pending.take() else { return };
        if !cx.running()
            || self.round != round
            || self.phase != phase
            || (phase == Phase::PeerReview && self.voting_index != index)
        {
            return;
        }
        match then {
            Then::Input => self.start_input(cx),
            Then::Grace => {
                cx.clear_phase_timer();
                self.schedule(Then::EndInput, rules::INPUT_GRACE_MS, cx);
            }
            Then::EndInput => self.end_input(cx),
            Then::Advance => self.advance_voting(round, index as f64, cx),
            Then::NextRound => {
                if self.round >= self.total_rounds {
                    cx.finish();
                } else {
                    self.start_round(cx);
                }
            }
        }
    }

    fn state_for_player(&self, user: &str, _cx: &Cx) -> Value {
        match self.phase {
            Phase::Reveal => self.state(json!({
                "myAnswers": null,
                "lockedCount": 0,
                "totalPlayers": self.sheets.len(),
            })),
            Phase::Input => self.state(json!({
                "myAnswers": self.sheet(user).map(|s| &s.answers),
                "isLocked": self.sheet(user).is_some_and(|s| s.locked),
                "lockedCount": self.locked_count(),
                "totalPlayers": self.sheets.len(),
            })),
            Phase::PeerReview => {
                let label = self.labels.iter().find(|(u, _)| u == user).map(|(_, l)| l);
                let votes: Vec<Value> = self
                    .votes
                    .iter()
                    .filter(|v| v.voter == user)
                    .map(|v| {
                        json!({
                            "targetUserId": self.label(&v.target),
                            "categoryIndex": v.category,
                            "vote": if v.crash { "crash" } else { "safe" },
                        })
                    })
                    .collect();
                let crashes: Vec<Value> = self
                    .crashes
                    .iter()
                    .filter(|c| c.crasher == user)
                    .map(|c| json!({ "targetUserId": self.label(&c.target), "categoryIndex": c.category }))
                    .collect();
                self.state(json!({
                    "anonymizedAnswers": self.anonymized(),
                    "myAnonymousLabel": label,
                    "currentVotingCategoryIndex": self.voting_index,
                    "myVotes": votes,
                    "voteTallies": self.tallies(self.voting_index),
                    "myCrashes": crashes,
                    "crashesUsed": self.crash_counts.get(user).copied().unwrap_or(0),
                }))
            }
            Phase::RoundResults => self.results_state(),
        }
    }

    fn state_for_spectator(&self, _cx: &Cx) -> Value {
        match self.phase {
            Phase::Reveal => self.state(json!({})),
            Phase::Input => {
                self.state(json!({ "lockedCount": self.locked_count(), "totalPlayers": self.sheets.len() }))
            }
            Phase::PeerReview => self.state(json!({
                "anonymizedAnswers": self.anonymized(),
                "currentVotingCategoryIndex": self.voting_index,
            })),
            Phase::RoundResults => self.results_state(),
        }
    }

    fn player_join(&mut self, user: &str, cx: &mut Cx) {
        if !self.pending_players.iter().any(|u| u == user) {
            self.pending_players.push(user.to_owned());
        }
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: self.scores.iter().find(|(u, _)| *u == p.user_id).map_or(0, |(_, s)| *s) as f64,
                rank: 0,
                deltas: self
                    .results
                    .iter()
                    .map(|r| {
                        let points = r.player_results.get(&p.user_id).map_or(0, |pr| pr.round_score);
                        (format!("round_{}", r.round_number), points as f64)
                    })
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        for i in 0..rankings.len() {
            rankings[i].rank =
                if i > 0 && rankings[i].score == rankings[i - 1].score { rankings[i - 1].rank } else { i as u32 + 1 };
        }
        let awards = self.awards(cx);
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = cx
            .env
            .players
            .iter()
            .map(|p| {
                let score = self.scores.iter().find(|(u, _)| *u == p.user_id).map_or(0, |(_, s)| *s);
                json!({ "userId": p.user_id, "userName": p.user_name, "score": score })
            })
            .collect();
        let log = json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "totalRounds": self.total_rounds,
            "roundsPlayed": self.round,
            "playerCount": cx.env.players.len(),
            "players": players,
            "initialState": { "rounds": self.total_rounds, "categoriesPerRound": self.categories.len() },
            "actions": self.log,
            "finalResults": finals,
        });
        Results {
            rankings,
            awards,
            game_specific_data: json!({
                "roundResults": self.results,
                "totalRounds": self.total_rounds,
                "gameLog": log,
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::CompetitiveIndividual
    }
}
