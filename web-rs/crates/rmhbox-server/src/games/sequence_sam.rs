//! `server/rmhbox/minigames/sequence-sam`. Secrecy: a step is sent when it is shown and not before; a state carries only
//! the steps already shown, the player's own taps and, after a round, its result.

use std::path::Path;

use rmhbox_rules::games::sequence_sam::*;
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

pub fn create(_data: &Path) -> Option<Box<dyn Minigame>> {
    Some(Box::<Game>::default())
}

/// One participant.
struct Seat {
    id: String,
    misses: i64,
    out: bool,
    /// Taking part in the present round.
    inn: bool,
    taps: Vec<i64>,
    correct: i64,
    elapsed: Option<i64>,
    score: i64,
}

#[derive(Default)]
struct Game {
    started_at: u64,
    log: Vec<Value>,
    phase_handle: Option<TimerId>,
    paused_at: u64,
    started: bool,
    sequences: Vec<Vec<i64>>,
    current: i64,
    total: i64,
    phase: Phase,
    seats: Vec<Seat>,
    /// In the order players dropped out, and in the order they finished the round.
    out: Vec<String>,
    finished: Vec<String>,
    shown: usize,
    results: Vec<RoundResult>,
    recall_started_at: u64,
    phase_started_at: u64,
    phase_ends_at: u64,
    step_ms: i64,
    recall_seconds: i64,
}

impl Game {
    fn seat(&self, user: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.id == user)
    }

    fn sequence(&self) -> &[i64] {
        usize::try_from(self.current).ok().and_then(|i| self.sequences.get(i)).map_or(&[], Vec::as_slice)
    }

    fn players_in_round(&self) -> Vec<&str> {
        self.seats.iter().filter(|s| s.inn).map(|s| s.id.as_str()).collect()
    }

    fn scores(&self) -> Ordered<i64> {
        Ordered(self.seats.iter().map(|s| (s.id.clone(), s.score)).collect())
    }

    fn log(&mut self, kind: &str, payload: Value, now: u64) {
        let seq = self.log.len() + 1;
        self.log.push(json!({ "seq": seq, "type": kind, "payload": payload, "timestamp": now }));
    }

    fn schedule(&mut self, tag: Tag, ms: u64, cx: &mut Cx) {
        if let Some(id) = self.phase_handle.take() {
            cx.cancel(id);
        }
        self.phase_handle = Some(cx.after(ms, tag));
    }

    fn next_round(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.current += 1;
        if self.current >= self.total {
            self.end_game(cx);
            return;
        }
        let round = self.current;
        let length = self.sequence().len();
        self.phase = Phase::Show;
        self.shown = 0;
        self.recall_started_at = 0;
        self.finished.clear();
        for seat in &mut self.seats {
            seat.inn = !seat.out;
            seat.taps.clear();
            seat.correct = 0;
            seat.elapsed = None;
        }
        self.phase_started_at = cx.now;
        self.phase_ends_at = 0;
        cx.clear_phase_timer();
        cx.round(round + 1, self.total);
        let payload = json!({ "roundIndex": round, "length": length, "playersIn": self.players_in_round() });
        self.log("round_start", payload, cx.now);
        cx.game_action(json!({
            "type": "SS_ROUND",
            "roundIndex": round,
            "totalRounds": self.total,
            "length": length,
            "stepMs": self.step_ms,
            "litMs": lit_ms(self.step_ms),
            "recallSeconds": self.recall_seconds,
            "playersIn": self.players_in_round(),
            "playersOut": self.out,
        }));
        self.schedule(Tag::n("show", 0), SHOW_LEAD_MS, cx);
    }

    /// Sends step `index` to everyone as it is shown, then waits for the next one.
    fn show_step(&mut self, index: usize, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Show {
            return;
        }
        let Some(&pad) = self.sequence().get(index) else { return };
        let last = index + 1 >= self.sequence().len();
        self.shown = index + 1;
        cx.game_action(json!({
            "type": "SS_STEP",
            "roundIndex": self.current,
            "step": index,
            "pad": pad,
            "litMs": lit_ms(self.step_ms),
            "stepMs": self.step_ms,
        }));
        let next = if last { Tag::new("recall") } else { Tag::n("show", index as i64 + 1) };
        self.schedule(next, self.step_ms.max(0) as u64, cx);
    }

    fn open_recall(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Show {
            return;
        }
        let ms = self.recall_seconds.max(0) as u64 * 1000;
        self.phase = Phase::Recall;
        self.recall_started_at = cx.now;
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + ms;
        cx.game_action(json!({ "type": "SS_RECALL", "roundIndex": self.current, "duration": self.recall_seconds }));
        cx.start_phase_timer(self.recall_seconds);
        self.schedule(Tag::new("end_round"), ms, cx);
    }

    fn end_round(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Recall {
            return;
        }
        if let Some(id) = self.phase_handle.take() {
            cx.cancel(id);
        }
        cx.clear_phase_timer();
        let round = self.current;
        let sequence = self.sequence().to_vec();
        let length = sequence.len() as i64;
        let mut results = Vec::new();
        for seat in self.seats.iter_mut().filter(|s| s.inn) {
            let completed = seat.correct == length;
            let (points, bonus) =
                score_round(length, seat.correct, completed, seat.elapsed.unwrap_or(0), self.recall_seconds);
            // A round not played to the end is a miss.
            if !completed {
                seat.misses += 1;
            }
            let out = is_out(seat.misses);
            if out && !seat.out {
                seat.out = true;
                self.out.push(seat.id.clone());
            }
            seat.score += points;
            results.push(PlayerResult {
                user_id: seat.id.clone(),
                user_name: cx.env.name(&seat.id).to_owned(),
                correct_steps: seat.correct,
                completed,
                points,
                bonus,
                elapsed_ms: seat.elapsed,
                misses: seat.misses,
                out,
                new_total_score: seat.score,
            });
        }
        results.sort_by(|a, b| b.points.cmp(&a.points).then_with(|| locale_compare(&a.user_name, &b.user_name)));

        let result = RoundResult { round_index: round, length, sequence, results };
        self.results.push(result.clone());
        self.phase = Phase::Result;
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + RESULT_SECONDS as u64 * 1000;
        self.log("round_result", json!(result), cx.now);

        let mut said = json!({ "type": "SS_RESULT" });
        if let (Some(said), Value::Object(fields)) = (said.as_object_mut(), json!(result)) {
            said.extend(fields);
            said.insert("duration".into(), RESULT_SECONDS.into());
        }
        cx.game_action(said);
        cx.game_action(json!({ "type": "SS_SCORE_UPDATE", "scores": self.scores() }));

        let players_in = self.seats.iter().filter(|s| !s.out).count() as i64;
        let over = match_is_over(self.results.len() as i64, self.total, players_in);
        cx.start_phase_timer(RESULT_SECONDS);
        let next = Tag::new(if over { "end_game" } else { "next_round" });
        self.schedule(next, RESULT_SECONDS as u64 * 1000, cx);
    }

    fn end_game(&mut self, cx: &mut Cx) {
        if cx.running() {
            cx.finish();
        }
    }

    /// Ends the round once every connected player still in has finished.
    fn end_round_if_all_finished(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Recall {
            return;
        }
        let mut active = self.seats.iter().filter(|s| s.inn && cx.env.player(&s.id).is_some_and(|p| p.is_connected));
        let Some(first) = active.next() else { return };
        if std::iter::once(first).chain(active).all(|s| self.finished.contains(&s.id)) {
            self.end_round(cx);
        }
    }

    fn state(&self, user: Option<&str>, cx: &Cx) -> Value {
        let fallback = (self.phase_ends_at as i64 - cx.now as i64 + 999).div_euclid(1000).max(0);
        let time = match cx.timer_snapshot() {
            Some(timer) if !timer.infinite => timer.remaining,
            _ => fallback,
        };
        let sequence = self.sequence();
        let mine = user.and_then(|u| self.seat(u)).filter(|s| s.inn);
        json!({
            "phase": self.phase,
            "currentRoundIndex": self.current,
            "totalRounds": self.total,
            "length": sequence.len(),
            "shownSteps": sequence.iter().take(self.shown).collect::<Vec<_>>(),
            "stepMs": self.step_ms,
            "litMs": lit_ms(self.step_ms),
            "recallSeconds": self.recall_seconds,
            "playersIn": self.players_in_round(),
            "playersOut": self.out,
            "finishedPlayerIds": self.finished,
            "scores": self.scores(),
            "phaseStartedAt": self.phase_started_at,
            "phaseEndsAt": self.phase_ends_at,
            "timeRemaining": time,
            "paused": cx.paused(),
            "result": if self.phase == Phase::Result { self.results.last() } else { None },
            "myTaps": mine.map_or(&[][..], |s| &s.taps),
            "myCorrect": mine.map_or(0, |s| s.correct),
            "myFinished": user.is_some_and(|u| self.finished.iter().any(|f| f == u)),
            "imIn": mine.is_some(),
            "imOut": user.is_some_and(|u| self.out.iter().any(|o| o == u)),
        })
    }

    fn rankings(&self, cx: &Cx) -> Vec<Ranking> {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: self.seat(&p.user_id).map_or(0, |s| s.score) as f64,
                rank: 0,
                deltas: self
                    .results
                    .iter()
                    .map(|r| {
                        let mine = r.results.iter().find(|x| x.user_id == p.user_id);
                        (format!("round_{}", r.round_index + 1), mine.map_or(0, |x| x.points) as f64)
                    })
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        // `ranksWithTies`.
        let scores: Vec<f64> = rankings.iter().map(|r| r.score).collect();
        for ranking in &mut rankings {
            ranking.rank = 1 + scores.iter().filter(|s| **s > ranking.score).count() as u32;
        }
        rankings
    }

    fn awards(&self) -> Vec<Award> {
        let mut longest: Option<&PlayerResult> = None;
        let mut quickest: Option<&PlayerResult> = None;
        for result in self.results.iter().flat_map(|r| &r.results) {
            if longest.is_none_or(|l| result.correct_steps > l.correct_steps) {
                longest = Some(result);
            }
            if result.completed && quickest.is_none_or(|q| result.bonus > q.bonus) {
                quickest = Some(result);
            }
        }
        let mut awards = Vec::new();
        if let Some(l) = longest.filter(|l| l.correct_steps > 0) {
            awards.push(Award {
                user_id: l.user_id.clone(),
                title: "Longest Memory".into(),
                description: format!("Played {} steps in a row", l.correct_steps),
                icon: "brain".into(),
            });
        }
        if let Some(q) = quickest.filter(|q| q.bonus > 0) {
            awards.push(Award {
                user_id: q.user_id.clone(),
                title: "Quick Fingers".into(),
                description: format!("A speed bonus of {}", q.bonus),
                icon: "zap".into(),
            });
        }
        awards
    }

    fn game_log(&self, cx: &Cx) -> Value {
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = self
            .rankings(cx)
            .iter()
            .map(|r| json!({ "userId": r.user_id, "userName": r.user_name, "score": r.score as i64, "rank": r.rank }))
            .collect();
        json!({
            "minigameId": "sequence-sam",
            "version": 1,
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "players": players,
            "initialState": {
                "rounds": self.total,
                "recallSeconds": self.recall_seconds,
                "stepMs": self.step_ms,
                "maxMisses": MAX_MISSES,
            },
            "actions": self.log,
            "finalResults": finals,
        })
    }
}

/// `localeCompare` for names, near enough for a tie in a round's points: letters before their case, small before large.
fn locale_compare(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

/// `TapInputSchema`: `{ type?: 'tap', pad: 0..3 }`.
fn tapped(data: &Value) -> Option<i64> {
    let data = data.as_object()?;
    if data.get("type").is_some_and(|kind| kind.as_str() != Some("tap")) {
        return None;
    }
    let pad = data.get("pad")?.as_f64()?;
    (pad.fract() == 0.0 && (0.0..PAD_COUNT as f64).contains(&pad)).then_some(pad as i64)
}

impl Minigame for Game {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.total = cx.setting_num("rounds", DEFAULT_ROUNDS);
        self.recall_seconds = cx.setting_num("recallSeconds", DEFAULT_RECALL_SECONDS);
        self.step_ms = cx.setting_num("stepMs", DEFAULT_STEP_MS);
        let seed = (cx.random() * 4_294_967_295.0).floor() as u32;
        self.sequences = (0..self.total.clamp(0, 100))
            .map(|r| generate_sequence(seed.wrapping_add(r as u32 * 7919), length_for_round(r)))
            .collect();
        self.seats = cx
            .env
            .players
            .iter()
            .map(|p| Seat {
                id: p.user_id.clone(),
                misses: 0,
                out: false,
                inn: false,
                taps: Vec::new(),
                correct: 0,
                elapsed: None,
                score: 0,
            })
            .collect();
        self.current = -1;
        self.phase = Phase::Show;
        self.phase_started_at = cx.now;
        self.started = true;
        self.next_round(cx);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        if !cx.running() || !self.started || (action != "tap" && action != "input") || self.phase != Phase::Recall {
            return;
        }
        if self.finished.iter().any(|f| f == user_id) || !self.seat(user_id).is_some_and(|s| s.inn) {
            return;
        }
        let Some(pad) = tapped(data) else { return };
        let sequence = self.sequence().to_vec();
        let since = cx.now as i64 - self.recall_started_at as i64;
        let Some(seat) = self.seats.iter_mut().find(|s| s.id == user_id) else { return };
        if seat.taps.len() >= sequence.len() {
            return;
        }
        let judged = judge_tap(&sequence, seat.correct, pad);
        seat.taps.push(pad);
        seat.correct = judged.correct_steps;
        if judged.correct {
            seat.elapsed = Some(since);
        }
        if judged.finished {
            self.finished.push(user_id.to_owned());
        }
        let payload = json!({
            "roundIndex": self.current,
            "userId": user_id,
            "pad": pad,
            "correct": judged.correct,
            "correctSteps": judged.correct_steps,
        });
        self.log("player_tap", payload, cx.now);
        // The tapper learns how it went; nobody learns the next step.
        cx.player_action(
            user_id,
            json!({
                "type": "SS_TAP",
                "pad": pad,
                "correct": judged.correct,
                "correctSteps": judged.correct_steps,
                "finished": judged.finished,
                "complete": judged.complete,
            }),
        );
        if judged.finished {
            cx.game_action(json!({ "type": "SS_PLAYER_DONE", "userId": user_id }));
            self.end_round_if_all_finished(cx);
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "show" => self.show_step(tag.n.max(0) as usize, cx),
            "recall" => self.open_recall(cx),
            "end_round" => self.end_round(cx),
            "next_round" => self.next_round(cx),
            "end_game" => self.end_game(cx),
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        self.state(Some(user_id), cx)
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        self.state(None, cx)
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        Results {
            rankings: self.rankings(cx),
            awards: self.awards(),
            game_specific_data: json!({
                "totalRounds": self.total,
                "roundHistory": self.results,
                "gameLog": self.game_log(cx),
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    /// Time spent paused is not the player's: the speed bonus clock and the round's end move with it.
    fn pause_changed(&mut self, paused: bool, cx: &mut Cx) {
        if paused {
            self.paused_at = cx.now;
            return;
        }
        if self.paused_at > 0 && self.started {
            let paused = cx.now.saturating_sub(self.paused_at);
            self.phase_ends_at += paused;
            if self.recall_started_at > 0 {
                self.recall_started_at += paused;
            }
        }
        self.paused_at = 0;
    }

    fn player_disconnect(&mut self, _user_id: &str, cx: &mut Cx) {
        if cx.running() && self.started {
            self.end_round_if_all_finished(cx);
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state(Some(user_id), cx);
        cx.emit(To::Player(user_id.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }
}
