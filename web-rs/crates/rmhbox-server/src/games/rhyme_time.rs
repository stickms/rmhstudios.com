//! `server/rmhbox/minigames/rhyme-time`.

use std::path::Path;
use std::sync::Arc;

use rmhbox_rules::constants::*;
use rmhbox_rules::games::rhyme_time::{
    Ordered, Phase, PlayerRound, RootWord, RoundResult, Submission, WordBreakdown, Words, rhyme_key, submitted_word,
};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Results, Tag, To};

pub struct Data {
    pub words: Words,
    pub roots: Vec<RootWord>,
}

/// `loadRootWords`: the curated root words, their syllables from the word list.
pub fn load(data: &Path) -> Option<Data> {
    let folder = data.join("rhyme-time");
    let words = Words(std::fs::read(folder.join("rhymes.txt")).ok()?);
    let text = std::fs::read_to_string(folder.join("root-words.json")).ok()?;
    let mut roots: Vec<RootWord> = serde_json::from_str(&text).ok()?;
    for root in &mut roots {
        root.syllable_count = words.syllables(&root.word);
    }
    (!roots.is_empty()).then_some(Data { words, roots })
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    Some(Box::new(Game::new(Arc::new(load(data)?))))
}

struct Game {
    data: Arc<Data>,
    used: Vec<String>,
    started_at: u64,
    phase: Phase,
    current_round: i64,
    total_rounds: i64,
    root: Option<RootWord>,
    time_remaining: i64,
    submissions: Ordered<Vec<Submission>>,
    results: Vec<RoundResult>,
    scores: Ordered<i64>,
    log: Vec<Value>,
}

#[derive(Default)]
struct Stats {
    valid: i64,
    rare: i64,
    multi: i64,
    speed: i64,
    hit_max: bool,
}

/// `findTopPlayer`: the first of the highest.
fn top(stats: &[(String, Stats)], value: impl Fn(&Stats) -> i64) -> Option<(&str, i64)> {
    let mut best: Option<(&str, i64)> = None;
    for (id, s) in stats {
        let v = value(s);
        if v > best.map_or(-1, |(_, b)| b) {
            best = Some((id, v));
        }
    }
    best
}

impl Game {
    fn new(data: Arc<Data>) -> Self {
        Self {
            data,
            used: Vec::new(),
            started_at: 0,
            phase: Phase::RoundStart,
            current_round: 0,
            total_rounds: 0,
            root: None,
            time_remaining: 0,
            submissions: Ordered::default(),
            results: Vec::new(),
            scores: Ordered::default(),
            log: Vec::new(),
        }
    }

    fn log(&mut self, kind: &str, payload: Value, now: u64) {
        let seq = self.log.len() + 1;
        self.log.push(json!({ "seq": seq, "type": kind, "timestamp": now, "payload": payload }));
    }

    fn select_root(&mut self, cx: &mut Cx) -> RootWord {
        let available: Vec<&RootWord> = self.data.roots.iter().filter(|r| !self.used.contains(&r.word)).collect();
        let pool = if available.is_empty() { self.data.roots.iter().collect() } else { available };
        let selected = pool[cx.rng().index(pool.len())].clone();
        if !self.used.contains(&selected.word) {
            self.used.push(selected.word.clone());
        }
        selected
    }

    fn start_round(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.current_round += 1;
        let root = self.select_root(cx);
        self.root = Some(root.clone());
        self.phase = Phase::RoundStart;
        self.time_remaining = RT_ROUND_START_DURATION;
        self.submissions = Ordered(cx.env.players.iter().map(|p| (p.user_id.clone(), Vec::new())).collect());

        let payload = json!({ "round": self.current_round, "rootWord": root.word, "difficulty": root.difficulty });
        self.log("round_start", payload, cx.now);
        cx.round(self.current_round, self.total_rounds);
        cx.game_action(json!({
            "type": "RT_ROUND_START",
            "round": self.current_round,
            "totalRounds": self.total_rounds,
            "rootWord": root,
            "duration": RT_ROUND_START_DURATION,
        }));
        cx.start_phase_timer(RT_ROUND_START_DURATION);
        cx.after(RT_ROUND_START_DURATION as u64 * 1000, Tag::new("input"));
    }

    fn start_input(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::RoundStart {
            return;
        }
        let duration = cx.setting_num("inputDuration", RT_INPUT_DURATION);
        self.phase = Phase::Input;
        self.time_remaining = duration;
        cx.game_action(json!({ "type": "RT_INPUT_START", "duration": duration, "timeRemaining": duration }));
        cx.start_phase_timer(duration);
        cx.after(duration.max(0) as u64 * 1000, Tag::new("end_input"));
    }

    fn end_input(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Input {
            return;
        }
        cx.clear_phase_timer();
        self.phase = Phase::Scoring;
        self.time_remaining = RT_SCORING_DURATION;

        let result = self.round_results(cx);
        for (id, player) in result.player_results.iter() {
            let total = self.scores.get(id).copied().unwrap_or(0) + player.round_score;
            self.scores.set(id, total);
        }
        let mut winner: Option<(&String, i64)> = None;
        for (id, player) in result.player_results.iter() {
            if winner.is_none_or(|(_, best)| player.round_score > best) {
                winner = Some((id, player.round_score));
            }
        }
        let submissions: Vec<Value> = result
            .player_results
            .iter()
            .flat_map(|(id, player)| {
                player.breakdown.iter().map(move |w| {
                    json!({
                        "userId": id,
                        "word": w.word,
                        "valid": w.is_valid,
                        "rarityTier": w.rarity.as_deref().unwrap_or("invalid"),
                        "score": w.total_points,
                        "isMultiSyllable": w.is_multi_syllable,
                    })
                })
            })
            .collect();
        let payload = json!({
            "round": self.current_round,
            "rootWord": result.root_word.word,
            "roundWinner": winner.map(|(id, _)| id),
            "submissions": submissions,
        });
        self.results.push(result.clone());
        self.log("round_end", payload, cx.now);
        cx.game_action(json!({
            "type": "RT_ROUND_RESULTS",
            "round": self.current_round,
            "results": result,
            "scores": self.scores,
            "duration": RT_SCORING_DURATION,
        }));
        cx.start_phase_timer(RT_SCORING_DURATION);
        cx.after(RT_SCORING_DURATION as u64 * 1000, Tag::n("scored", self.current_round));
    }

    fn intermission(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Scoring {
            return;
        }
        self.phase = Phase::Intermission;
        self.time_remaining = RT_INTERMISSION_DURATION;
        cx.game_action(json!({
            "type": "RT_INTERMISSION",
            "duration": RT_INTERMISSION_DURATION,
            "nextRound": self.current_round + 1,
            "scores": self.scores,
        }));
        cx.start_phase_timer(RT_INTERMISSION_DURATION);
        cx.after(RT_INTERMISSION_DURATION as u64 * 1000, Tag::new("next_round"));
    }

    fn round_results(&self, cx: &Cx) -> RoundResult {
        // How many players found each rhyme, and who found it first.
        let mut counts: Vec<(String, i64, &str, u64)> = Vec::new();
        for (user, submissions) in self.submissions.iter() {
            let mut counted: Vec<String> = Vec::new();
            for sub in submissions.iter().filter(|s| s.is_valid) {
                let key = rhyme_key(&sub.word);
                if counted.contains(&key) {
                    continue;
                }
                counted.push(key.clone());
                match counts.iter_mut().find(|(k, ..)| *k == key) {
                    Some(entry) => {
                        entry.1 += 1;
                        if sub.timestamp < entry.3 {
                            (entry.2, entry.3) = (user, sub.timestamp);
                        }
                    }
                    None => counts.push((key, 1, user, sub.timestamp)),
                }
            }
        }

        let invalid_penalty = cx.setting_num("invalidPenalty", RT_INVALID_PENALTY);
        let multi_on = cx.setting_bool("enableMultiSyllableBonus", RT_MULTI_SYLLABLE_BONUS > 0);
        let speed_on = cx.setting_bool("enableSpeedBonus", RT_SPEED_BONUS > 0);
        let mut players = Vec::new();
        for (user, submissions) in self.submissions.iter() {
            let mut breakdown = Vec::new();
            let (mut score, mut valid, mut invalid) = (0, 0, 0);
            for sub in submissions {
                if !sub.is_valid {
                    let unknown = sub.invalid_reason.as_deref() == Some("not_in_dictionary");
                    let penalty = if unknown { 0 } else { invalid_penalty };
                    if !unknown {
                        invalid += 1;
                    }
                    breakdown.push(WordBreakdown {
                        word: sub.word.clone(),
                        is_valid: false,
                        invalid_reason: sub.invalid_reason.clone(),
                        base_points: penalty,
                        total_points: penalty,
                        ..Default::default()
                    });
                    score += penalty;
                    continue;
                }
                valid += 1;
                let key = rhyme_key(&sub.word);
                let found = counts.iter().find(|(k, ..)| *k == key);
                let submitters = found.map_or(1, |f| f.1);
                let (rarity, base) = match submitters {
                    ..=1 => ("rare", RT_RARE_POINTS),
                    2 => ("uncommon", RT_UNCOMMON_POINTS),
                    _ => ("common", RT_COMMON_POINTS),
                };
                let multi = if sub.is_multi_syllable && multi_on { RT_MULTI_SYLLABLE_BONUS } else { 0 };
                let first = speed_on && submitters > 1 && found.is_some_and(|f| f.2 == user);
                let speed = if first { RT_SPEED_BONUS } else { 0 };
                let total = base + multi + speed;
                breakdown.push(WordBreakdown {
                    word: sub.word.clone(),
                    is_valid: true,
                    invalid_reason: None,
                    rarity: Some(rarity.to_owned()),
                    base_points: base,
                    multi_syllable_bonus: multi,
                    speed_bonus: speed,
                    total_points: total,
                    submitter_count: submitters,
                    is_multi_syllable: sub.is_multi_syllable,
                });
                score += total;
            }
            let round = PlayerRound {
                user_id: user.clone(),
                user_name: cx.env.name(user).to_owned(),
                breakdown,
                round_score: score,
                valid_count: valid,
                invalid_count: invalid,
            };
            players.push((user.clone(), round));
        }
        RoundResult {
            round_number: self.current_round,
            root_word: self.root.clone().unwrap_or_default(),
            player_results: Ordered(players),
        }
    }

    fn submit(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let reject = |cx: &mut Cx, reason: &str, word: Option<(&str, i64)>| {
            let mut data = Map::new();
            data.insert("type".into(), "RT_RHYME_REJECTED".into());
            data.insert("reason".into(), reason.into());
            if let Some((word, max)) = word {
                data.insert("word".into(), word.into());
                data.insert("maxSubmissions".into(), max.into());
            }
            cx.player_action(user, Value::Object(data));
        };
        let Some(word) = data.get("word").and_then(Value::as_str).and_then(submitted_word) else {
            reject(cx, "invalid_input", None);
            return;
        };
        if self.submissions.get(user).is_none() {
            return;
        }
        let max = cx.setting_num("maxSubmissions", RT_MAX_SUBMISSIONS);
        let mine = self.submissions.get(user).map_or(&[][..], Vec::as_slice);
        if mine.len() as i64 >= max {
            reject(cx, "max_submissions", Some((&word, max)));
            return;
        }
        let key = rhyme_key(&word);
        if mine.iter().any(|s| s.word == word || rhyme_key(&s.word) == key) {
            reject(cx, "duplicate", Some((&word, max)));
            return;
        }
        let root = self.root.clone().unwrap_or_default();
        // The root word never counts, nor does it behind a prefix.
        let valid = key != rhyme_key(&root.word) && self.data.words.is_valid_rhyme(&word, &root.word);
        let multi = valid && self.data.words.is_multi_syllable(&word, root.syllable_count);
        let reason = (!valid)
            .then(|| if self.data.words.is_known(&word) { "does_not_rhyme" } else { "not_in_dictionary" }.to_owned());
        let submission = Submission {
            word: word.clone(),
            timestamp: cx.now,
            is_valid: valid,
            is_multi_syllable: multi,
            invalid_reason: reason.clone(),
        };
        let (count, valid_count) = match self.submissions.get_mut(user) {
            Some(mine) => {
                mine.push(submission);
                (mine.len(), mine.iter().filter(|s| s.is_valid).count())
            }
            None => return,
        };
        let payload = json!({
            "round": self.current_round,
            "userId": user,
            "word": word,
            "valid": valid,
            "duplicate": false,
            "isMultiSyllable": multi,
        });
        self.log("submission", payload, cx.now);

        let penalty = if valid || reason.as_deref() == Some("not_in_dictionary") {
            0
        } else {
            cx.setting_num("invalidPenalty", RT_INVALID_PENALTY)
        };
        let mut said = Map::new();
        said.insert("type".into(), "RT_RHYME_SUBMITTED".into());
        said.insert("word".into(), word.into());
        said.insert("isValid".into(), valid.into());
        if let Some(reason) = reason {
            said.insert("invalidReason".into(), reason.into());
        }
        said.insert("penalty".into(), penalty.into());
        said.insert("submissionCount".into(), count.into());
        said.insert("maxSubmissions".into(), max.into());
        let said = Value::Object(said);
        cx.player_action(user, &said);
        cx.emit(To::Followers(user.to_owned()), s2c::GAME_ACTION, &said);
        cx.game_action(json!({ "type": "RT_SUBMISSION_COUNT", "userId": user, "count": valid_count }));
    }

    /// What both kinds of state begin with.
    fn state(&self, user: Option<&str>, cx: &Cx) -> Value {
        let time = match cx.timer_snapshot() {
            Some(timer) if !timer.infinite => timer.remaining,
            _ => self.time_remaining,
        };
        let mine = user.and_then(|user| self.submissions.get(user)).map_or(&[][..], Vec::as_slice);
        let results = if self.phase == Phase::Input { &[][..] } else { &self.results };
        json!({
            "phase": self.phase,
            "currentRound": self.current_round,
            "totalRounds": self.total_rounds,
            "rootWord": self.root,
            "timeRemaining": time,
            "scores": self.scores,
            "maxSubmissions": cx.setting_num("maxSubmissions", RT_MAX_SUBMISSIONS),
            "invalidPenalty": cx.setting_num("invalidPenalty", RT_INVALID_PENALTY),
            "mySubmissions": mine,
            "roundResults": results,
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
                score: self.scores.get(&p.user_id).copied().unwrap_or(0) as f64,
                rank: 0,
                deltas: self
                    .results
                    .iter()
                    .map(|r| {
                        let score = r.player_results.get(&p.user_id).map_or(0, |pr| pr.round_score);
                        (format!("round_{}", r.round_number), score as f64)
                    })
                    .collect(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        for (i, ranking) in rankings.iter_mut().enumerate() {
            ranking.rank = i as u32 + 1;
        }
        rankings
    }

    fn awards(&self, cx: &Cx) -> Vec<Award> {
        let mut stats: Vec<(String, Stats)> =
            cx.env.players.iter().map(|p| (p.user_id.clone(), Stats::default())).collect();
        for round in &self.results {
            for (user, player) in round.player_results.iter() {
                let Some((_, s)) = stats.iter_mut().find(|(id, _)| id == user) else { continue };
                s.valid += player.valid_count;
                for word in &player.breakdown {
                    s.rare += i64::from(word.is_valid && word.rarity.as_deref() == Some("rare"));
                    s.multi += i64::from(word.is_valid && word.is_multi_syllable);
                    s.speed += i64::from(word.speed_bonus > 0);
                }
                s.hit_max |= player.breakdown.len() as i64 >= RT_MAX_SUBMISSIONS;
            }
        }
        let mut awards = Vec::new();
        let mut award = |user: &str, title: &str, description: String, icon: &str| {
            awards.push(Award { user_id: user.into(), title: title.into(), description, icon: icon.into() });
        };
        if let Some((user, n)) = top(&stats, |s| s.valid).filter(|(_, n)| *n > 0) {
            award(user, "Wordsmith", format!("Submitted {n} valid rhymes"), "pencil-line");
        }
        if let Some((user, n)) = top(&stats, |s| s.rare).filter(|(_, n)| *n > 0) {
            award(user, "Diamond in the Rough", format!("Found {n} rare rhymes"), "gem");
        }
        if let Some((user, n)) = top(&stats, |s| s.multi).filter(|(_, n)| *n > 0) {
            award(user, "Syllable Surfer", format!("Submitted {n} multi-syllable rhymes"), "waves");
        }
        if let Some((user, n)) = top(&stats, |s| s.speed).filter(|(_, n)| *n > 0) {
            award(user, "Quick Draw", format!("Earned {n} speed bonuses"), "zap");
        }
        for (user, _) in stats.iter().filter(|(_, s)| s.hit_max) {
            let text = format!("Hit the {RT_MAX_SUBMISSIONS}-word submission limit");
            award(user, "Overachiever", text, "trophy");
        }
        awards
    }

    fn game_log(&self, cx: &Cx) -> Value {
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = cx
            .env
            .players
            .iter()
            .map(|p| {
                let score = self.scores.get(&p.user_id).copied().unwrap_or(0);
                json!({ "userId": p.user_id, "userName": p.user_name, "score": score })
            })
            .collect();
        json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "totalRounds": self.total_rounds,
            "roundsPlayed": self.current_round,
            "playerCount": cx.env.players.len(),
            "players": players,
            "initialState": {
                "rounds": self.total_rounds,
                "secondsPerRound": cx.setting_num("inputDuration", 45),
                "maxSubmissionsPerRound": cx.setting_num("maxSubmissions", 10),
            },
            "actions": self.log,
            "finalResults": finals,
        })
    }
}

impl Minigame for Game {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.total_rounds = cx.setting_num("totalRounds", RT_TOTAL_ROUNDS);
        self.scores = Ordered(cx.env.players.iter().map(|p| (p.user_id.clone(), 0)).collect());
        self.start_round(cx);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        if action != "SUBMIT_RHYME" || self.phase != Phase::Input {
            return;
        }
        self.submit(user_id, data, cx);
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "input" => self.start_input(cx),
            "end_input" => self.end_input(cx),
            "scored" => {
                if self.phase != Phase::Scoring || self.current_round != tag.n {
                    return;
                }
                if self.current_round >= self.total_rounds {
                    if cx.running() {
                        cx.finish();
                    }
                } else {
                    self.intermission(cx);
                }
            }
            "next_round" if self.phase == Phase::Intermission => self.start_round(cx),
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
            awards: self.awards(cx),
            game_specific_data: json!({
                "roundResults": self.results,
                "totalRounds": self.total_rounds,
                "gameLog": self.game_log(cx),
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::CompetitiveIndividual
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state(None, cx);
        cx.emit(To::Player(user_id.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }
}
