//! `server/rmhbox/minigames/fact-or-friction` with `lib/rmhbox/fact-or-friction/question-loader.ts`.

use std::collections::HashSet;
use std::path::Path;

use rmhbox_rules::constants::{
    FF_ANSWER_DURATION_SECONDS, FF_ANSWER_REVEAL_SECONDS, FF_PAUSE_SECONDS, FF_POT_MIN_VALUE, FF_POT_START_VALUE,
    FF_POT_TICK_INTERVAL_MS, FF_POT_TICK_VALUE, FF_QUESTION_REVEAL_SECONDS, FF_SCORE_FLOOR, FF_SPEED_BONUS,
    FF_TOTAL_QUESTIONS,
};
use rmhbox_rules::games::fact_or_friction::{
    Locked, MyAnswer, Note, PlayerResult, Pot, Question, QuestionShown, Reveal, Revealed, Snapshot, scaled,
};
use rmhbox_rules::rng::Rng;
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde::Serialize;
use serde_json::{Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

/// The default mix's hard share: 3 easy, 3 medium, 2 hard (`FF_QUESTION_DISTRIBUTION`).
const MIX: (i64, i64, i64) = (3, 3, 2);

#[derive(Clone, Debug)]
pub struct Entry {
    question: String,
    options: Vec<String>,
    correct_index: i64,
    category: String,
    difficulty: String,
    source: String,
    pool_index: usize,
}

impl Entry {
    /// `TriviaQuestionSchema`.
    fn read(value: &Value) -> Option<Self> {
        let text = |key: &str, min: usize| {
            value.get(key)?.as_str().filter(|s| s.encode_utf16().count() >= min).map(str::to_owned)
        };
        let options: Vec<String> = value
            .get("options")?
            .as_array()?
            .iter()
            .map(|o| o.as_str().filter(|s| !s.is_empty()).map(str::to_owned))
            .collect::<Option<_>>()?;
        let correct_index = integer(value.get("correctIndex")?).filter(|n| (0..=3).contains(n))?;
        let difficulty = text("difficulty", 1).filter(|d| matches!(d.as_str(), "easy" | "medium" | "hard"))?;
        (options.len() == 4).then_some(())?;
        Some(Self {
            question: text("question", 10)?,
            options,
            correct_index,
            category: text("category", 1)?,
            difficulty,
            source: text("source", 1)?,
            pool_index: 0,
        })
    }

    fn shown(&self, reveal: bool) -> Question {
        Question {
            question: self.question.clone(),
            options: self.options.clone(),
            correct_index: reveal.then_some(self.correct_index),
            category: self.category.clone(),
            difficulty: self.difficulty.clone(),
            source: self.source.clone(),
        }
    }

    fn logged(&self) -> Value {
        json!({
            "question": self.question, "options": self.options, "correctIndex": self.correct_index,
            "category": self.category, "difficulty": self.difficulty, "source": self.source,
            "poolIndex": self.pool_index,
        })
    }
}

fn integer(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    (n.fract() == 0.0 && n.abs() < 9e15).then_some(n as i64)
}

pub fn load(data: &Path) -> Vec<Entry> {
    let text = std::fs::read_to_string(data.join("fact-or-friction/questions.json")).unwrap_or_default();
    let raw: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
    let mut pool: Vec<Entry> = raw.iter().filter_map(Entry::read).collect();
    for (index, entry) in pool.iter_mut().enumerate() {
        entry.pool_index = index;
    }
    pool
}

/// `selectQuestionsForGame`.
pub fn select(pool: &[Entry], used: &HashSet<usize>, count: usize, difficulty: &str, rng: &mut Rng) -> Vec<Entry> {
    let target = count;
    let available: Vec<&Entry> = pool.iter().filter(|q| !used.contains(&q.pool_index)).collect();
    // easy, medium, hard
    let mut buckets = ["easy", "medium", "hard"].map(|d| {
        let mut bucket: Vec<Entry> = available.iter().filter(|q| q.difficulty == d).map(|q| (*q).clone()).collect();
        rng.shuffle(&mut bucket);
        bucket
    });
    let mut selected: Vec<Entry> = Vec::new();
    let mut take = |selected: &mut Vec<Entry>, bucket: usize, n: i64| {
        if n <= 0 {
            return;
        }
        let n = (n as usize).min(buckets[bucket].len());
        selected.extend(buckets[bucket].drain(..n));
    };
    let fallback: [usize; 3] = match difficulty {
        "easy" => [0, 1, 2],
        "hard" => [2, 1, 0],
        _ => [1, 0, 2],
    };
    if difficulty == "mixed" {
        let base = MIX.0 + MIX.1 + MIX.2;
        let count = target as i64;
        let (easy, medium, hard) = if count == base {
            MIX
        } else {
            let hard = ((count * MIX.2) as f64 / base as f64 + 0.5).floor() as i64;
            let easy = ((count - hard) as f64 / 2.0 + 0.5).floor() as i64;
            (easy, count - hard - easy, hard)
        };
        take(&mut selected, 0, easy);
        take(&mut selected, 1, medium);
        take(&mut selected, 2, hard);
    }
    for bucket in fallback {
        let want = target as i64 - selected.len() as i64;
        take(&mut selected, bucket, want);
    }
    if selected.len() < target {
        let chosen: HashSet<usize> = selected.iter().map(|q| q.pool_index).collect();
        let mut reusable: Vec<Entry> = pool.iter().filter(|q| !chosen.contains(&q.pool_index)).cloned().collect();
        rng.shuffle(&mut reusable);
        let want = target - selected.len();
        selected.extend(reusable.into_iter().take(want));
    }
    rng.shuffle(&mut selected);
    deconflict(selected)
}

fn deconflict(mut remaining: Vec<Entry>) -> Vec<Entry> {
    if remaining.len() <= 1 {
        return remaining;
    }
    let mut result = vec![remaining.remove(0)];
    while !remaining.is_empty() {
        let last = result.last().map(|q| q.category.clone()).unwrap_or_default();
        let at = remaining.iter().position(|q| q.category != last).unwrap_or(0);
        result.push(remaining.remove(at));
    }
    result
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    user_id: String,
    selected_index: Option<i64>,
    pot_value_at_submission: i64,
    submitted_at: u64,
    is_correct: bool,
    score_change: i64,
    speed_bonus: i64,
    timed_out: bool,
}

struct Asked {
    index: i64,
    question: Entry,
    answers: Vec<Answer>,
    fastest: Option<String>,
    correct: i64,
    incorrect: i64,
    passed: i64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    QuestionReveal,
    Answer,
    AnswerReveal,
    Pause,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::QuestionReveal => "QUESTION_REVEAL",
            Phase::Answer => "ANSWER",
            Phase::AnswerReveal => "ANSWER_REVEAL",
            Phase::Pause => "PAUSE",
        }
    }
}

pub struct FactOrFriction {
    pool: Vec<Entry>,
    questions: Vec<Entry>,
    index: i64,
    phase: Phase,
    pot: i64,
    pot_tick: i64,
    pot_min: i64,
    /// In the order of the answers, as the TypeScript's `Map`.
    answers: Vec<Answer>,
    scores: Vec<(String, i64)>,
    history: Vec<Asked>,
    phase_started_at: u64,
    phase_ends_at: u64,
    started_at: u64,
    pot_interval: Option<TimerId>,
    transition: Option<TimerId>,
    queue: Vec<String>,
    last_reveal: Option<(i64, Reveal)>,
    paused_at: u64,
    log: Vec<Value>,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    Some(Box::new(FactOrFriction::new(load(data))))
}

const POT: &str = "pot";
const ANSWERING: &str = "answering";
const ENDING: &str = "ending";
const PAUSING: &str = "pausing";
const NEXT: &str = "next";

impl FactOrFriction {
    pub fn new(pool: Vec<Entry>) -> Self {
        Self {
            pool,
            questions: Vec::new(),
            index: -1,
            phase: Phase::QuestionReveal,
            pot: 0,
            pot_tick: 0,
            pot_min: 0,
            answers: Vec::new(),
            scores: Vec::new(),
            history: Vec::new(),
            phase_started_at: 0,
            phase_ends_at: 0,
            started_at: 0,
            pot_interval: None,
            transition: None,
            queue: Vec::new(),
            last_reveal: None,
            paused_at: 0,
            log: Vec::new(),
        }
    }

    fn question(&self) -> Option<&Entry> {
        usize::try_from(self.index).ok().and_then(|i| self.questions.get(i))
    }

    fn score(&self, user_id: &str) -> Option<i64> {
        self.scores.iter().find(|(id, _)| id == user_id).map(|(_, s)| *s)
    }

    fn set_score(&mut self, user_id: &str, score: i64) {
        match self.scores.iter_mut().find(|(id, _)| id == user_id) {
            Some(entry) => entry.1 = score,
            None => self.scores.push((user_id.to_owned(), score)),
        }
    }

    fn answered_by(&self, user_id: &str) -> Option<&Answer> {
        self.answers.iter().find(|a| a.user_id == user_id)
    }

    fn scaled_start(&self, cx: &Cx) -> i64 {
        let start = cx.setting_num("potStartValue", FF_POT_START_VALUE);
        scaled(start, self.question().map_or("medium", |q| &q.difficulty))
    }

    fn schedule(&mut self, kind: &'static str, ms: u64, cx: &mut Cx) {
        if let Some(id) = self.transition.take() {
            cx.cancel(id);
        }
        self.transition = Some(cx.after(ms, Tag::new(kind)));
    }

    fn record(&mut self, kind: &str, payload: Value, cx: &Cx) {
        self.log.push(json!({ "type": kind, "payload": payload, "timestamp": cx.now }));
    }

    fn timing(&mut self, seconds: i64, cx: &Cx) {
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + seconds.max(0) as u64 * 1000;
    }

    fn next_question(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.index += 1;
        self.answers.clear();
        self.last_reveal = None;
        let Some(question) = self.question().cloned() else {
            return self.end(cx);
        };
        self.pot = self.scaled_start(cx);
        self.phase = Phase::QuestionReveal;
        self.timing(FF_QUESTION_REVEAL_SECONDS, cx);
        cx.round(self.index + 1, self.questions.len() as i64);
        self.record(
            "question_start",
            json!({
                "questionIndex": self.index, "questionText": question.question, "options": question.options,
                "correctIndex": question.correct_index, "difficulty": question.difficulty,
                "category": question.category,
            }),
            cx,
        );
        cx.game_action(QuestionShown {
            kind: "FF_QUESTION".into(),
            question_index: self.index,
            total_questions: self.questions.len() as i64,
            question: question.shown(false),
            pot_value: self.pot,
            duration: FF_QUESTION_REVEAL_SECONDS,
        });
        cx.start_phase_timer(FF_QUESTION_REVEAL_SECONDS);
        self.schedule(ANSWERING, FF_QUESTION_REVEAL_SECONDS as u64 * 1000, cx);
    }

    fn answer_phase(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::QuestionReveal {
            return;
        }
        let seconds = cx.setting_num("answerDuration", FF_ANSWER_DURATION_SECONDS);
        self.phase = Phase::Answer;
        self.timing(seconds, cx);
        cx.game_action(Pot { kind: "FF_ANSWER_PHASE".into(), duration: Some(seconds), pot_value: self.pot });
        cx.start_phase_timer(seconds);
        let difficulty = self.question().map_or_else(|| "medium".to_owned(), |q| q.difficulty.clone());
        self.pot_tick = scaled(FF_POT_TICK_VALUE, &difficulty);
        self.pot_min = scaled(FF_POT_MIN_VALUE, &difficulty);
        self.pot_interval = Some(cx.every(FF_POT_TICK_INTERVAL_MS as u64, Tag::new(POT)));
        self.schedule(ENDING, seconds.max(0) as u64 * 1000, cx);
    }

    fn end_answers(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Answer {
            return;
        }
        if let Some(id) = self.transition.take() {
            cx.cancel(id);
        }
        cx.clear_phase_timer();
        if let Some(id) = self.pot_interval.take() {
            cx.cancel(id);
        }
        let Some(question) = self.question().cloned() else { return };

        for player in cx.env.players.clone() {
            let user_id = player.user_id;
            if self.answered_by(&user_id).is_none() && !self.queue.contains(&user_id) {
                self.answers.push(Answer {
                    user_id: user_id.clone(),
                    selected_index: None,
                    pot_value_at_submission: self.pot,
                    submitted_at: cx.now,
                    is_correct: false,
                    score_change: 0,
                    speed_bonus: 0,
                    timed_out: true,
                });
                self.record(
                    "player_pass",
                    json!({ "questionIndex": self.index, "userId": user_id, "reason": "timeout" }),
                    cx,
                );
            }
        }

        let mut asked = Asked {
            index: self.index,
            question: question.clone(),
            answers: self.answers.clone(),
            fastest: None,
            correct: 0,
            incorrect: 0,
            passed: 0,
        };
        let mut fastest = u64::MAX;
        for answer in &asked.answers {
            if answer.selected_index.is_none() {
                asked.passed += 1;
            } else if answer.is_correct {
                asked.correct += 1;
                if answer.submitted_at < fastest {
                    fastest = answer.submitted_at;
                    asked.fastest = Some(answer.user_id.clone());
                }
            } else {
                asked.incorrect += 1;
            }
        }

        self.phase = Phase::AnswerReveal;
        self.timing(FF_ANSWER_REVEAL_SECONDS, cx);

        let results: Vec<PlayerResult> = self
            .answers
            .iter()
            .map(|a| PlayerResult {
                user_id: a.user_id.clone(),
                user_name: cx.env.name(&a.user_id).to_owned(),
                selected_index: a.selected_index,
                selected_answer: a.selected_index.and_then(|i| question.options.get(usize::try_from(i).ok()?).cloned()),
                is_correct: a.is_correct,
                pot_value_at_submission: a.pot_value_at_submission,
                score_change: a.score_change,
                speed_bonus: a.speed_bonus,
                new_total_score: self.score(&a.user_id).unwrap_or(0),
                is_first: Some(&a.user_id) == asked.fastest.as_ref(),
                passed: a.selected_index.is_none() && !a.timed_out,
                timed_out: a.timed_out,
            })
            .collect();

        let logged: Vec<Value> = results
            .iter()
            .map(|r| {
                json!({
                    "userId": r.user_id, "selectedIndex": r.selected_index, "isCorrect": r.is_correct,
                    "scoreChange": r.score_change, "speedBonus": r.speed_bonus,
                    "newTotalScore": r.new_total_score, "isFirst": r.is_first, "passed": r.passed,
                    "timedOut": r.timed_out,
                })
            })
            .collect();
        self.record(
            "answer_reveal",
            json!({
                "questionIndex": self.index, "correctIndex": question.correct_index,
                "correctCount": asked.correct, "incorrectCount": asked.incorrect, "passCount": asked.passed,
                "fastestCorrectUserId": asked.fastest, "playerResults": logged,
            }),
            cx,
        );
        self.history.push(asked);
        self.last_reveal =
            Some((self.index, Reveal { correct_index: question.correct_index, player_results: results.clone() }));
        cx.game_action(Revealed {
            kind: "FF_ANSWER_REVEAL".into(),
            question_index: self.index,
            correct_index: question.correct_index,
            player_results: results,
            duration: FF_ANSWER_REVEAL_SECONDS,
        });
        cx.game_action(Note {
            kind: "FF_SCORE_UPDATE".into(),
            scores: Some(self.scores.iter().cloned().collect()),
            ..Note::default()
        });
        cx.start_phase_timer(FF_ANSWER_REVEAL_SECONDS);
        self.schedule(PAUSING, FF_ANSWER_REVEAL_SECONDS as u64 * 1000, cx);
    }

    fn pause_phase(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::AnswerReveal {
            return;
        }
        cx.clear_phase_timer();
        for user_id in std::mem::take(&mut self.queue) {
            if self.score(&user_id).is_none() {
                self.set_score(&user_id, 0);
            }
        }
        self.phase = Phase::Pause;
        self.timing(FF_PAUSE_SECONDS, cx);
        cx.start_phase_timer(FF_PAUSE_SECONDS);
        self.schedule(NEXT, FF_PAUSE_SECONDS as u64 * 1000, cx);
    }

    fn end(&mut self, cx: &mut Cx) {
        if cx.running() {
            cx.finish();
        }
    }

    fn reject(&self, user_id: &str, reason: &str, cx: &mut Cx) {
        cx.player_action(
            user_id,
            Note { kind: "FF_ANSWER_REJECTED".into(), reason: Some(reason.into()), ..Note::default() },
        );
    }

    /// What both a submitted answer and a pass must pass.
    fn may_answer(&self, user_id: &str, valid: bool, cx: &mut Cx) -> bool {
        let reason = if !valid {
            "invalid_input"
        } else if self.answered_by(user_id).is_some() {
            "already_answered"
        } else if self.score(user_id).is_none() {
            "not_participant"
        } else {
            return true;
        };
        self.reject(user_id, reason, cx);
        false
    }

    fn locked(&mut self, user_id: &str, selected: Option<i64>, cx: &mut Cx) {
        cx.player_action(
            user_id,
            Locked { kind: "FF_ANSWER_LOCKED".into(), selected_index: selected, pot_value_at_submission: self.pot },
        );
        cx.game_action(Note { kind: "FF_PLAYER_ANSWERED".into(), user_id: Some(user_id.into()), ..Note::default() });
        self.end_if_all_answered(cx);
    }

    fn end_if_all_answered(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Answer {
            return;
        }
        let mut active = cx
            .env
            .players
            .iter()
            .filter(|p| p.is_connected && self.score(&p.user_id).is_some() && !self.queue.contains(&p.user_id))
            .peekable();
        if active.peek().is_none() || !active.all(|p| self.answered_by(&p.user_id).is_some()) {
            return;
        }
        self.end_answers(cx);
    }

    fn snapshot(&self, mine: Option<&str>, cx: &Cx) -> Value {
        let timer = cx.timer_snapshot();
        let fallback = (self.phase_ends_at as i64 - cx.now as i64 + 999).div_euclid(1000).max(0);
        let shown = matches!(self.phase, Phase::AnswerReveal | Phase::Pause);
        let reveal = self.last_reveal.as_ref().filter(|(i, _)| shown && *i == self.index).map(|(_, r)| r.clone());
        let my_answer = mine.and_then(|id| self.answered_by(id)).map(|a| MyAnswer {
            selected_index: a.selected_index,
            pot_value_at_submission: a.pot_value_at_submission,
            timed_out: a.timed_out,
        });
        let snapshot = Snapshot {
            phase: self.phase.name().into(),
            current_question_index: self.index,
            total_questions: self.questions.len() as i64,
            pot_value: self.pot,
            pot_start_value: if self.question().is_some() { self.scaled_start(cx) } else { self.pot },
            scores: self.scores.iter().cloned().collect(),
            phase_started_at: self.phase_started_at as f64,
            phase_ends_at: self.phase_ends_at as f64,
            answered_player_ids: self.answers.iter().map(|a| a.user_id.clone()).collect(),
            time_remaining: timer.filter(|t| !t.infinite).map_or(fallback, |t| t.remaining),
            paused: cx.paused(),
            reveal,
            my_answer,
            question: self.question().map(|q| q.shown(shown)),
        };
        serde_json::to_value(snapshot).unwrap_or(Value::Null)
    }

    fn awards(&self, cx: &Cx) -> Vec<Award> {
        #[derive(Default)]
        struct Stats {
            id: String,
            correct: i64,
            incorrect: i64,
            passed: i64,
            snipe: i64,
            comeback: i64,
            lowest: i64,
            running: i64,
        }
        let mut stats: Vec<Stats> =
            cx.env.players.iter().map(|p| Stats { id: p.user_id.clone(), ..Stats::default() }).collect();
        for asked in &self.history {
            for answer in &asked.answers {
                let Some(s) = stats.iter_mut().find(|s| s.id == answer.user_id) else { continue };
                if answer.selected_index.is_none() {
                    s.passed += 1;
                } else if answer.is_correct {
                    s.correct += 1;
                    s.snipe = s.snipe.max(answer.pot_value_at_submission);
                } else {
                    s.incorrect += 1;
                }
                s.running += answer.score_change;
                s.lowest = s.lowest.min(s.running);
            }
        }
        for s in &mut stats {
            s.comeback = self.score(&s.id).unwrap_or(0) - s.lowest;
        }
        let top = |value: &dyn Fn(&Stats) -> i64| {
            let mut best: Option<(&str, i64)> = None;
            let mut most = -1;
            for s in &stats {
                let v = value(s);
                if v > most {
                    most = v;
                    best = Some((&s.id, v));
                }
            }
            best.filter(|(_, v)| *v > 0)
        };
        let award = |user_id: &str, title: &str, description: String, icon: &str| Award {
            user_id: user_id.into(),
            title: title.into(),
            description,
            icon: icon.into(),
        };
        let total = self.questions.len() as i64;
        let mut awards = Vec::new();
        if let Some((id, v)) = top(&|s| s.snipe) {
            awards.push(award(id, "Pot Sniper", format!("Sniped the pot at {v} points"), "crosshair"));
        }
        if let Some((id, v)) = top(&|s| s.incorrect) {
            awards.push(award(id, "Friction Burn", format!("Got {v} wrong answers"), "flame"));
        }
        if let Some((id, v)) = top(&|s| if s.incorrect == 0 { s.passed } else { -1 }) {
            awards.push(award(id, "Cool Head", format!("Passed {v} times without a wrong answer"), "snowflake"));
        }
        if let Some(s) = stats.iter().find(|s| s.correct == total && s.incorrect == 0 && s.passed == 0) {
            awards.push(award(&s.id, "Perfect Score", format!("Answered all {total} questions correctly"), "star"));
        }
        if let Some((id, v)) = top(&|s| if s.lowest < 0 { s.comeback } else { -1 }) {
            awards.push(award(id, "Comeback Kid", format!("Recovered {v} points from the brink"), "arrow-up-circle"));
        }
        awards
    }
}

/// `SubmitAnswerSchema`.
fn selected(data: &Value) -> Option<i64> {
    data.as_object()?.get("selectedIndex").and_then(integer).filter(|n| (0..=3).contains(n))
}

impl Minigame for FactOrFriction {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        let total = cx.setting_num("totalQuestions", FF_TOTAL_QUESTIONS).max(0) as usize;
        let setting = cx.setting_str("difficulty", "mixed");
        let difficulty = match setting.as_str() {
            "easy" | "medium" | "hard" => setting.as_str(),
            _ => "mixed",
        };
        self.questions = select(&self.pool, &HashSet::new(), total, difficulty, cx.rng());
        self.scores = cx.env.players.iter().map(|p| (p.user_id.clone(), 0)).collect();
        self.index = -1;
        self.phase = Phase::QuestionReveal;
        self.pot = cx.setting_num("potStartValue", FF_POT_START_VALUE);
        self.phase_started_at = cx.now;
        self.phase_ends_at = 0;
        self.next_question(cx);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        if action != "SUBMIT_ANSWER" && action != "PASS_QUESTION" {
            return;
        }
        if self.phase != Phase::Answer {
            return self.reject(user_id, "wrong_phase", cx);
        }
        if action == "PASS_QUESTION" {
            if !self.may_answer(user_id, data.is_object(), cx) {
                return;
            }
            self.answers.push(Answer {
                user_id: user_id.into(),
                selected_index: None,
                pot_value_at_submission: self.pot,
                submitted_at: cx.now,
                is_correct: false,
                score_change: 0,
                speed_bonus: 0,
                timed_out: false,
            });
            self.record(
                "player_pass",
                json!({ "questionIndex": self.index, "userId": user_id, "reason": "explicit" }),
                cx,
            );
            return self.locked(user_id, None, cx);
        }
        let choice = selected(data);
        if !self.may_answer(user_id, choice.is_some(), cx) {
            return;
        }
        let Some(choice) = choice else { return };
        let Some(question) = self.question() else { return };
        let correct = choice == question.correct_index;
        let pot = self.pot;
        let bonus = if correct && !self.answers.iter().any(|a| a.is_correct) { FF_SPEED_BONUS } else { 0 };
        let current = self.score(user_id).unwrap_or(0);
        let mut change = if correct { pot + bonus } else { -pot };
        if cx.setting_bool("enableScoreFloor", true) && current + change < FF_SCORE_FLOOR {
            change = FF_SCORE_FLOOR - current;
        }
        self.set_score(user_id, current + change);
        self.answers.push(Answer {
            user_id: user_id.into(),
            selected_index: Some(choice),
            pot_value_at_submission: pot,
            submitted_at: cx.now,
            is_correct: correct,
            score_change: change,
            speed_bonus: bonus,
            timed_out: false,
        });
        self.record(
            "player_answer",
            json!({
                "questionIndex": self.index, "userId": user_id, "selectedIndex": choice, "isCorrect": correct,
                "potValue": pot, "speedBonus": bonus, "scoreChange": change,
            }),
            cx,
        );
        self.locked(user_id, Some(choice), cx);
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            POT => {
                // The pot holds its value while the host has the game paused.
                if self.phase == Phase::Answer && !cx.paused() {
                    self.pot = (self.pot - self.pot_tick).max(self.pot_min);
                    cx.game_action(Pot { kind: "FF_POT_TICK".into(), duration: None, pot_value: self.pot });
                }
            }
            ANSWERING => self.answer_phase(cx),
            ENDING => self.end_answers(cx),
            PAUSING => self.pause_phase(cx),
            NEXT => {
                if self.index + 1 >= self.questions.len() as i64 {
                    self.end(cx);
                } else {
                    self.next_question(cx);
                }
            }
            _ => {}
        }
    }

    fn pause_changed(&mut self, paused: bool, cx: &mut Cx) {
        if paused {
            self.paused_at = cx.now;
            return;
        }
        // The deadline moves back by however long the game sat paused.
        if self.paused_at > 0 {
            self.phase_ends_at += cx.now.saturating_sub(self.paused_at);
        }
        self.paused_at = 0;
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        self.snapshot(Some(user_id), cx)
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        self.snapshot(None, cx)
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        if !self.queue.iter().any(|id| id == user_id) {
            self.queue.push(user_id.into());
        }
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.into()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, _user_id: &str, cx: &mut Cx) {
        if cx.running() {
            self.end_if_all_answered(cx);
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_player(user_id, cx);
        cx.emit(To::Player(user_id.into()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: self.score(&p.user_id).unwrap_or(0) as f64,
                rank: 0,
                deltas: self
                    .history
                    .iter()
                    .map(|asked| {
                        let change =
                            asked.answers.iter().find(|a| a.user_id == p.user_id).map_or(0, |a| a.score_change);
                        (format!("question_{}", asked.index), change as f64)
                    })
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        for (i, ranking) in rankings.iter_mut().enumerate() {
            ranking.rank = i as u32 + 1;
        }
        let history: Vec<Value> = self
            .history
            .iter()
            .map(|a| {
                json!({
                    "questionIndex": a.index, "question": a.question.logged(), "playerAnswers": a.answers,
                    "fastestCorrectUserId": a.fastest, "correctCount": a.correct,
                    "incorrectCount": a.incorrect, "passCount": a.passed,
                })
            })
            .collect();
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = cx
            .env
            .players
            .iter()
            .map(|p| {
                json!({ "userId": p.user_id, "userName": p.user_name, "score": self.score(&p.user_id).unwrap_or(0) })
            })
            .collect();
        Results {
            rankings,
            awards: self.awards(cx),
            game_specific_data: json!({
                "questionHistory": history,
                "totalQuestions": self.questions.len(),
                "gameLog": {
                    "lobbyId": cx.env.lobby_id, "startedAt": self.started_at, "endedAt": cx.now,
                    "totalQuestions": self.questions.len(), "questionsPlayed": self.index + 1,
                    "playerCount": cx.env.players.len(), "players": players, "actions": self.log,
                    "finalResults": finals,
                },
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }
}
