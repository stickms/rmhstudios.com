//! `server/rmhbox/minigames/human-keyboard/handler.ts`.

use std::collections::BTreeMap;
use std::path::Path;

use rmhbox_rules::games::human_keyboard::{self as rules, Deal, PlayerRoundResult, RoundResult, Sentence, Verdict};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Value, json};

use crate::game::{Cx, Minigame, Request, Results, Tag, TimerId, To};

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("human-keyboard/sentences.json")).ok()?;
    let raw: Vec<Value> = serde_json::from_str(&text).ok()?;
    let bundled = raw
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Sentence>(v).ok())
        .filter(|s| rules::valid_sentence(&s.text) && matches!(s.difficulty.as_str(), "easy" | "medium" | "hard"))
        .collect();
    Some(Box::new(HumanKeyboard { bundled, ..Default::default() }))
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Phase {
    #[default]
    Reveal,
    Typing,
    RoundResult,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Reveal => "REVEAL",
            Phase::Typing => "TYPING",
            Phase::RoundResult => "ROUND_RESULT",
        }
    }
}

#[derive(Default)]
struct Seat {
    user: String,
    score: i64,
    correct: i64,
    wrong: i64,
    total_correct: i64,
    total_wrong: i64,
    not_yours: i64,
    presses: Vec<u64>,
    redeal: Option<TimerId>,
}

/// The rounds: there is none until the sentences are chosen.
#[derive(Default)]
struct Table {
    sentences: Vec<Sentence>,
    round: i64,
    total_rounds: i64,
    phase: Phase,
    seats: Vec<Seat>,
    cursor: usize,
    complete: bool,
    deal: Deal,
    locked_until: u64,
    results: Vec<RoundResult>,
    reshuffle_seconds: i64,
    phase_started_at: u64,
    phase_ends_at: u64,
    next_reshuffle_at: u64,
}

#[derive(Default)]
pub struct HumanKeyboard {
    bundled: Vec<Sentence>,
    table: Option<Table>,
    started_at: u64,
    log: Vec<Value>,
    settings_used: Value,
    paused_at: u64,
    phase_timer: Option<TimerId>,
    reshuffle_timer: Option<TimerId>,
    space_timer: Option<TimerId>,
}

fn log(entries: &mut Vec<Value>, kind: &str, payload: Value, cx: &Cx) {
    let seq = entries.len() + 1;
    entries.push(json!({ "seq": seq, "type": kind, "payload": payload, "timestamp": cx.now }));
}

fn letter_counts(deal: &Deal) -> BTreeMap<&str, usize> {
    deal.iter().map(|(id, held)| (id.as_str(), held.len())).collect()
}

fn deal_record(deal: &Deal) -> Value {
    Value::Object(deal.iter().map(|(id, held)| (id.clone(), json!(held))).collect())
}

/// `String.prototype.localeCompare` as far as names need it: letters before their case.
fn locale_compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

impl Table {
    fn connected(&self, cx: &Cx) -> Vec<String> {
        let all: Vec<String> = self.seats.iter().map(|s| s.user.clone()).collect();
        let connected: Vec<String> =
            all.iter().filter(|id| cx.env.player(id).is_some_and(|p| p.is_connected)).cloned().collect();
        if connected.is_empty() { all } else { connected }
    }

    fn deal_to_connected(&self, cx: &mut Cx) -> Deal {
        let connected = self.connected(cx);
        let mut deal = rules::deal_letters(&connected, cx.rng());
        for seat in &self.seats {
            if !deal.iter().any(|(id, _)| *id == seat.user) {
                deal.push((seat.user.clone(), Vec::new()));
            }
        }
        deal
    }

    fn held(&self, user: &str) -> Vec<String> {
        self.deal.iter().find(|(id, _)| id == user).map_or_else(Vec::new, |(_, held)| held.clone())
    }

    fn send_deal(&self, reason: &str, cx: &mut Cx) {
        let counts = letter_counts(&self.deal);
        for seat in &self.seats {
            cx.player_action(
                &seat.user,
                json!({
                    "type": "HK_DEAL",
                    "reason": reason,
                    "letters": self.held(&seat.user),
                    "counts": counts,
                    "nextReshuffleAt": self.next_reshuffle_at,
                }),
            );
        }
        cx.emit(
            To::Spectators,
            s2c::GAME_ACTION,
            json!({
                "type": "HK_DEAL",
                "reason": reason,
                "deal": deal_record(&self.deal),
                "counts": counts,
                "nextReshuffleAt": self.next_reshuffle_at,
            }),
        );
    }

    fn scores_record(&self) -> Value {
        Value::Object(self.seats.iter().map(|s| (s.user.clone(), json!(s.score))).collect())
    }

    fn state(&self, cx: &Cx, my_letters: Vec<String>, im_in: bool, deal: Value) -> Value {
        let fallback = self.phase_ends_at.saturating_sub(cx.now).div_ceil(1000) as i64;
        let remaining = cx.timer_snapshot().filter(|t| !t.infinite).map_or(fallback, |t| t.remaining);
        let sentence = usize::try_from(self.round).ok().and_then(|r| self.sentences.get(r));
        let result = if self.phase == Phase::RoundResult { self.results.last() } else { None };
        json!({
            "phase": self.phase.name(),
            "currentRoundIndex": self.round,
            "totalRounds": self.total_rounds,
            "sentence": sentence.map_or("", |s| s.text.as_str()),
            "cursor": self.cursor,
            "complete": self.complete,
            "lockedUntil": self.locked_until,
            "counts": letter_counts(&self.deal),
            "scores": self.scores_record(),
            "phaseStartedAt": self.phase_started_at,
            "phaseEndsAt": self.phase_ends_at,
            "nextReshuffleAt": self.next_reshuffle_at,
            "timeRemaining": remaining,
            "paused": cx.paused(),
            "result": result,
            "myLetters": my_letters,
            "imIn": im_in,
            "deal": deal,
        })
    }
}

impl HumanKeyboard {
    fn deal(&mut self, sentences: &[Sentence], rounds: i64, reshuffle_seconds: i64, cx: &mut Cx) {
        let players: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        let mut used: Vec<String> = Vec::new();
        let mut chosen = Vec::new();
        for _ in 0..rounds {
            let Some(at) = rules::pick_sentence(sentences, players.len(), &used, cx.rng()) else { break };
            used.push(sentences[at].id.clone());
            chosen.push(sentences[at].clone());
        }
        let total_rounds = chosen.len() as i64;
        self.settings_used = json!({ "rounds": total_rounds, "reshuffleSeconds": reshuffle_seconds });
        self.table = Some(Table {
            sentences: chosen,
            round: -1,
            total_rounds,
            seats: players.into_iter().map(|user| Seat { user, ..Default::default() }).collect(),
            reshuffle_seconds,
            phase_started_at: cx.now,
            ..Default::default()
        });
        self.next_round(cx);
    }

    fn schedule_phase(&mut self, ms: u64, kind: &'static str, cx: &mut Cx) {
        if let Some(id) = self.phase_timer.take() {
            cx.cancel(id);
        }
        self.phase_timer = Some(cx.after(ms, Tag::new(kind)));
    }

    fn clear_round_timers(&mut self, cx: &mut Cx) {
        for id in [self.phase_timer.take(), self.reshuffle_timer.take(), self.space_timer.take()].into_iter().flatten()
        {
            cx.cancel(id);
        }
        if let Some(table) = &mut self.table {
            for seat in &mut table.seats {
                if let Some(id) = seat.redeal.take() {
                    cx.cancel(id);
                }
            }
        }
    }

    fn next_round(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(table) = &mut self.table else { return };
        table.round += 1;
        if table.round >= table.total_rounds {
            self.end_game(cx);
            return;
        }
        self.clear_round_timers(cx);
        let Some(table) = &mut self.table else { return };
        let round = table.round;
        let sentence = table.sentences[round as usize].clone();
        table.phase = Phase::Reveal;
        table.cursor = 0;
        table.complete = false;
        table.locked_until = 0;
        table.next_reshuffle_at = 0;
        for seat in &mut table.seats {
            seat.presses.clear();
            seat.correct = 0;
            seat.wrong = 0;
        }
        table.deal = table.deal_to_connected(cx);
        table.phase_started_at = cx.now;
        table.phase_ends_at = cx.now + rules::REVEAL_SECONDS as u64 * 1000;

        cx.round(round + 1, table.total_rounds);
        log(&mut self.log, "round_start", json!({ "roundIndex": round, "sentenceId": sentence.id }), cx);
        cx.game_action(json!({
            "type": "HK_ROUND",
            "roundIndex": round,
            "totalRounds": table.total_rounds,
            "sentence": sentence.text,
            "duration": rules::REVEAL_SECONDS,
        }));
        table.send_deal("round", cx);
        cx.start_phase_timer(rules::REVEAL_SECONDS);
        self.schedule_phase(rules::REVEAL_SECONDS as u64 * 1000, "typing", cx);
    }

    fn start_typing(&mut self, cx: &mut Cx) {
        let Some(table) = self.table.as_mut().filter(|t| cx.running() && t.phase == Phase::Reveal) else { return };
        table.phase = Phase::Typing;
        table.phase_started_at = cx.now;
        table.phase_ends_at = cx.now + rules::TYPING_SECONDS as u64 * 1000;
        table.next_reshuffle_at = cx.now + table.reshuffle_seconds.max(0) as u64 * 1000;
        cx.game_action(json!({
            "type": "HK_TYPING",
            "roundIndex": table.round,
            "duration": rules::TYPING_SECONDS,
            "phaseEndsAt": table.phase_ends_at,
            "nextReshuffleAt": table.next_reshuffle_at,
        }));
        cx.start_phase_timer(rules::TYPING_SECONDS);
        self.schedule_phase(rules::TYPING_SECONDS as u64 * 1000, "time_up", cx);
        self.schedule_warning(cx);
    }

    fn schedule_warning(&mut self, cx: &mut Cx) {
        if let Some(id) = self.reshuffle_timer.take() {
            cx.cancel(id);
        }
        let Some(table) = &self.table else { return };
        let lead = (table.reshuffle_seconds - rules::RESHUFFLE_WARNING_SECONDS).max(0) as u64;
        self.reshuffle_timer = Some(cx.after(lead * 1000, Tag::new("warn")));
    }

    fn warn(&mut self, cx: &mut Cx) {
        let Some(table) = self.table.as_ref().filter(|t| cx.running() && t.phase == Phase::Typing) else { return };
        cx.game_action(json!({ "type": "HK_RESHUFFLE_WARNING", "nextReshuffleAt": table.next_reshuffle_at }));
        let ms = rules::RESHUFFLE_WARNING_SECONDS as u64 * 1000;
        self.reshuffle_timer = Some(cx.after(ms, Tag::new("reshuffle")));
    }

    fn reshuffle(&mut self, cx: &mut Cx) {
        let Some(table) = self.table.as_mut().filter(|t| cx.running() && t.phase == Phase::Typing) else { return };
        table.deal = table.deal_to_connected(cx);
        table.next_reshuffle_at = cx.now + table.reshuffle_seconds.max(0) as u64 * 1000;
        let payload = json!({ "roundIndex": table.round, "cursor": table.cursor });
        log(&mut self.log, "reshuffle", payload, cx);
        table.send_deal("reshuffle", cx);
        self.schedule_warning(cx);
    }

    fn press(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let paused = cx.paused();
        let Some(table) = self.table.as_mut().filter(|t| t.phase == Phase::Typing && !t.complete && !paused) else {
            return;
        };
        let held = table.held(user);
        let Some(seat) = table.seats.iter_mut().find(|s| s.user == user) else { return };

        // `{ type?: 'press', key: /^[a-z]$/ }`.
        if !data.is_object() || data.get("type").is_some_and(|t| t != "press") {
            return;
        }
        let Some(key) = data.get("key").and_then(Value::as_str) else { return };
        if key.len() != 1 || !key.as_bytes()[0].is_ascii_lowercase() {
            return;
        }

        let now = cx.now;
        seat.presses.retain(|t| now.saturating_sub(*t) < rules::RATE_WINDOW_MS);
        if seat.presses.len() >= rules::INPUT_RATE_LIMIT {
            return;
        }
        seat.presses.push(now);
        if now < table.locked_until {
            return;
        }

        let text = table.sentences[table.round as usize].text.clone();
        match rules::judge_press(&text, table.cursor, key, &held) {
            Verdict::Done | Verdict::Spacing => {}
            Verdict::NotYours => {
                seat.not_yours += 1;
                cx.player_action(user, json!({ "type": "HK_KEY_NOT_YOURS", "key": key }));
            }
            Verdict::Wrong => {
                seat.wrong += 1;
                table.locked_until = now + rules::WRONG_KEY_LOCK_MS;
                cx.player_action(user, json!({ "type": "HK_KEY_WRONG", "key": key }));
                cx.game_action(json!({ "type": "HK_LOCK", "presserId": user, "until": table.locked_until }));
            }
            Verdict::Correct => {
                seat.correct += 1;
                table.cursor += 1;
                cx.game_action(json!({ "type": "HK_PRESS", "cursor": table.cursor, "presserId": user }));
                if table.cursor >= text.len() {
                    table.complete = true;
                    self.end_round(true, cx);
                } else if text.as_bytes()[table.cursor] == b' ' {
                    if let Some(id) = self.space_timer.take() {
                        cx.cancel(id);
                    }
                    self.space_timer = Some(cx.after(rules::SPACE_DELAY_MS, Tag::new("space")));
                }
            }
        }
    }

    fn space(&mut self, cx: &mut Cx) {
        self.space_timer = None;
        let Some(table) = self.table.as_mut().filter(|t| cx.running() && t.phase == Phase::Typing && !t.complete)
        else {
            return;
        };
        let text = &table.sentences[table.round as usize].text;
        if text.as_bytes().get(table.cursor) != Some(&b' ') {
            return;
        }
        table.cursor = rules::next_letter_index(text, table.cursor);
        cx.game_action(json!({ "type": "HK_PRESS", "cursor": table.cursor, "presserId": null }));
    }

    fn end_round(&mut self, completed: bool, cx: &mut Cx) {
        if !cx.running() || self.table.as_ref().is_none_or(|t| t.phase != Phase::Typing) {
            return;
        }
        let now = cx.now;
        self.clear_round_timers(cx);
        cx.clear_phase_timer();
        let Some(table) = &mut self.table else { return };

        let limit = rules::TYPING_SECONDS as u64 * 1000;
        let ms_left = table.phase_ends_at.saturating_sub(now);
        let elapsed = if completed { limit.saturating_sub(ms_left).min(limit) } else { limit };
        let seconds_left = if completed { ms_left / 1000 } else { 0 };

        let round = table.round;
        let sentence = table.sentences[round as usize].clone();
        let presses: Vec<(i64, i64)> = table.seats.iter().map(|s| (s.correct, s.wrong)).collect();
        let (multiplier, scored) = rules::score_round(&presses, completed, seconds_left, elapsed, limit);

        let mut results: Vec<PlayerRoundResult> = table
            .seats
            .iter_mut()
            .zip(scored)
            .map(|(seat, score)| {
                seat.score += score.points;
                seat.total_correct += seat.correct;
                seat.total_wrong += seat.wrong;
                PlayerRoundResult {
                    user_id: seat.user.clone(),
                    user_name: cx.env.name(&seat.user).to_owned(),
                    correct: seat.correct,
                    wrong: seat.wrong,
                    points: score.points,
                    perfect: score.perfect,
                    mvp: score.mvp,
                    new_total_score: seat.score,
                }
            })
            .collect();
        results.sort_by(|a, b| b.points.cmp(&a.points).then_with(|| locale_compare(&a.user_name, &b.user_name)));

        let result = RoundResult {
            round_index: round,
            sentence_id: sentence.id,
            sentence: sentence.text,
            completed,
            elapsed_ms: elapsed,
            seconds_left,
            multiplier,
            results,
        };
        table.results.push(result.clone());
        table.phase = Phase::RoundResult;
        table.phase_started_at = now;
        table.phase_ends_at = now + rules::RESULT_SECONDS as u64 * 1000;
        table.next_reshuffle_at = 0;

        log(
            &mut self.log,
            "round_result",
            json!({
                "roundIndex": result.round_index,
                "sentenceId": result.sentence_id,
                "sentence": result.sentence,
                "completed": completed,
                "elapsedMs": elapsed,
                "multiplier": multiplier,
                "results": result.results,
            }),
            cx,
        );
        let mut action = json!({ "type": "HK_RESULT" });
        if let (Value::Object(action), Ok(Value::Object(fields))) = (&mut action, serde_json::to_value(&result)) {
            action.extend(fields);
            action.insert("duration".into(), json!(rules::RESULT_SECONDS));
        }
        cx.game_action(action);
        cx.game_action(json!({ "type": "HK_SCORE_UPDATE", "scores": table.scores_record() }));

        let over = table.results.len() as i64 >= table.total_rounds;
        cx.start_phase_timer(rules::RESULT_SECONDS);
        self.schedule_phase(rules::RESULT_SECONDS as u64 * 1000, if over { "end" } else { "next" }, cx);
    }

    fn end_game(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.clear_round_timers(cx);
        cx.finish();
    }

    fn rankings(&self, table: &Table, cx: &Cx) -> Vec<Ranking> {
        let score = |id: &str| table.seats.iter().find(|s| s.user == id).map_or(0, |s| s.score);
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: score(&p.user_id) as f64,
                rank: 0,
                deltas: table
                    .results
                    .iter()
                    .map(|r| {
                        let points = r.results.iter().find(|m| m.user_id == p.user_id).map_or(0, |m| m.points);
                        (format!("round_{}", r.round_index + 1), points as f64)
                    })
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        let scores: Vec<f64> = rankings.iter().map(|r| r.score).collect();
        for ranking in &mut rankings {
            ranking.rank = 1 + scores.iter().filter(|s| **s > ranking.score).count() as u32;
        }
        rankings
    }

    fn awards(table: &Table, cx: &Cx) -> Vec<Award> {
        let ids: Vec<&str> = cx.env.players.iter().map(|p| p.user_id.as_str()).collect();
        let seat = |id: &str| table.seats.iter().find(|s| s.user == id);
        let correct = |id: &str| seat(id).map_or(0, |s| s.total_correct);
        let wrong = |id: &str| seat(id).map_or(0, |s| s.total_wrong);
        let not_yours = |id: &str| seat(id).map_or(0, |s| s.not_yours);
        let mut awards = Vec::new();
        let mut give = |id: &str, title: &str, description: String, icon: &str| {
            awards.push(Award { user_id: id.to_owned(), title: title.to_owned(), description, icon: icon.to_owned() });
        };
        let most = ids.iter().map(|id| correct(id)).fold(0, i64::max);
        if most > 0 {
            for id in ids.iter().filter(|id| correct(id) == most) {
                give(id, "MVP Typist", format!("{most} correct presses"), "crown");
            }
        }
        for id in ids.iter().filter(|id| correct(id) > 0 && wrong(id) == 0) {
            give(id, "Perfect Fingers", "No wrong key all game".into(), "check-circle");
        }
        let most = ids.iter().map(|id| wrong(id)).fold(0, i64::max);
        if most > 0 {
            for id in ids.iter().filter(|id| wrong(id) == most) {
                give(id, "Butterfingers", format!("{most} wrong presses"), "x-circle");
            }
        }
        let most = ids.iter().map(|id| not_yours(id)).fold(0, i64::max);
        if most > 0 {
            for id in ids.iter().filter(|id| not_yours(id) == most) {
                give(id, "Not My Job", format!("{most} presses of letters someone else held"), "user-x");
            }
        }
        if !table.results.is_empty() && table.results.iter().all(|r| r.completed) {
            for id in &ids {
                give(id, "Team Spirit", "The table finished every sentence".into(), "users");
            }
        }
        awards
    }
}

impl Minigame for HumanKeyboard {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        let rounds = cx.setting_num("rounds", rules::DEFAULT_ROUNDS);
        let reshuffle = cx.setting_num("reshuffleSeconds", rules::DEFAULT_RESHUFFLE_SECONDS);
        let code = cx.setting_str("packCode", "");
        let bundled = self.bundled.clone();
        if code.is_empty() {
            self.deal(&bundled, rounds, reshuffle, cx);
            return;
        }
        // What is no share code loads nothing (`pack-loader.ts`): the bundled sentences at once.
        let trimmed = code.trim();
        if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_alphanumeric()) {
            self.deal(&bundled, rounds, reshuffle, cx);
            self.broadcast_initial_state(cx);
            return;
        }
        let tag = Tag { kind: "pack", n: rounds, who: reshuffle.to_string() };
        cx.request(tag, Request::Pack { code, game: "human-keyboard", checked: true });
    }

    fn answered(&mut self, tag: Tag, answer: Value, cx: &mut Cx) {
        if tag.kind != "pack" || !cx.running() || self.table.is_some() {
            return;
        }
        let own: Vec<Sentence> = answer
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(i, line)| {
                let text = line.as_str().filter(|t| rules::valid_sentence(t))?;
                Some(Sentence {
                    id: format!("pack-{}", i + 1),
                    text: text.to_owned(),
                    difficulty: "easy".into(),
                    category: "pack".into(),
                })
            })
            .collect();
        let sentences = if own.is_empty() { self.bundled.clone() } else { own };
        let reshuffle = tag.who.parse().unwrap_or(rules::DEFAULT_RESHUFFLE_SECONDS);
        self.deal(&sentences, tag.n, reshuffle, cx);
        if cx.running() && self.table.is_some() {
            self.broadcast_initial_state(cx);
        }
    }

    fn input(&mut self, user: &str, action: &str, data: &Value, cx: &mut Cx) {
        if cx.running() && (action == "press" || action == "input") {
            self.press(user, data, cx);
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "typing" => self.start_typing(cx),
            "time_up" => self.end_round(false, cx),
            "warn" => self.warn(cx),
            "reshuffle" => self.reshuffle(cx),
            "space" => self.space(cx),
            "next" => self.next_round(cx),
            "end" => self.end_game(cx),
            "redeal" => {
                let user = tag.who;
                let Some(table) = &mut self.table else { return };
                if let Some(seat) = table.seats.iter_mut().find(|s| s.user == user) {
                    seat.redeal = None;
                }
                if !cx.running()
                    || table.phase == Phase::RoundResult
                    || cx.env.player(&user).is_some_and(|p| p.is_connected)
                {
                    return;
                }
                let staying = table.connected(cx);
                if staying.is_empty() {
                    return;
                }
                table.deal = rules::redistribute(&table.deal, std::slice::from_ref(&user), &staying, cx.rng());
                log(&mut self.log, "redeal", json!({ "roundIndex": table.round, "userId": user }), cx);
                table.send_deal("redeal", cx);
            }
            _ => {}
        }
    }

    fn state_for_player(&self, user: &str, cx: &Cx) -> Value {
        let Some(table) = &self.table else { return json!({}) };
        table.state(cx, table.held(user), table.seats.iter().any(|s| s.user == user), Value::Null)
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let Some(table) = &self.table else { return json!({}) };
        table.state(cx, Vec::new(), false, deal_record(&table.deal))
    }

    fn pause_changed(&mut self, paused: bool, cx: &mut Cx) {
        if paused {
            self.paused_at = cx.now;
            return;
        }
        if self.paused_at > 0
            && let Some(table) = &mut self.table
        {
            let held = cx.now.saturating_sub(self.paused_at);
            table.phase_ends_at += held;
            for at in [&mut table.next_reshuffle_at, &mut table.locked_until] {
                if *at > 0 {
                    *at += held;
                }
            }
        }
        self.paused_at = 0;
    }

    fn player_disconnect(&mut self, user: &str, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(table) = &mut self.table else { return };
        let Some(seat) = table.seats.iter_mut().find(|s| s.user == user && s.redeal.is_none()) else { return };
        seat.redeal = Some(cx.after(rules::REDEAL_GRACE_MS, Tag::who("redeal", user)));
    }

    fn player_reconnect(&mut self, user: &str, cx: &mut Cx) {
        let seat = self.table.as_mut().and_then(|t| t.seats.iter_mut().find(|s| s.user == user));
        if let Some(id) = seat.and_then(|s| s.redeal.take()) {
            cx.cancel(id);
        }
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let duration = cx.now.saturating_sub(self.started_at) as f64;
        let Some(table) = &self.table else {
            return Results { game_specific_data: json!({}), duration, ..Default::default() };
        };
        let rankings = self.rankings(table, cx);
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = rankings
            .iter()
            .map(|r| json!({ "userId": r.user_id, "userName": r.user_name, "score": r.score, "rank": r.rank }))
            .collect();
        let game_log = json!({
            "minigameId": "human-keyboard",
            "version": 1,
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "players": players,
            "initialState": self.settings_used,
            "actions": self.log,
            "finalResults": finals,
        });
        Results {
            rankings,
            awards: Self::awards(table, cx),
            game_specific_data: json!({
                "totalRounds": table.total_rounds,
                "roundHistory": table.results,
                "gameLog": game_log,
            }),
            duration,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }
}
