//! `server/rmhbox/minigames/ranking-file`.
//!
//! The official order and the values are in `rounds` alone until the round is revealed.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

use rmhbox_rules::games::ranking_file::{
    ITEMS_PER_ROUND, Item, PlayerResult, REVEAL_SECONDS, ROUND_SECONDS, Reveal, TOTAL_ROUNDS, footrule,
    points_for_distance,
};
use rmhbox_rules::rng::Rng;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

const CATEGORIES: [&str; 4] = ["science", "geography", "history", "culture"];

#[derive(Clone)]
struct Set {
    id: String,
    category: String,
    prompt: String,
    unit: String,
    items: Vec<(String, f64)>,
    source: String,
}

/// `RankingSetSchema`.
fn parse_set(v: &Value) -> Option<Set> {
    let text = |v: &Value, key: &str, min: usize| {
        let s = v.get(key)?.as_str()?;
        (s.encode_utf16().count() >= min).then(|| s.to_owned())
    };
    let category = text(v, "category", 1)?;
    if !CATEGORIES.contains(&category.as_str()) {
        return None;
    }
    let list = v.get("items")?.as_array()?;
    if !(6..=8).contains(&list.len()) {
        return None;
    }
    let mut items: Vec<(String, f64)> = Vec::new();
    for item in list {
        let label = text(item, "label", 1)?;
        let value = item.get("value")?.as_f64().filter(|v| v.is_finite())?;
        if label.encode_utf16().count() > 120 || items.iter().any(|(l, v)| *l == label || *v == value) {
            return None;
        }
        items.push((label, value));
    }
    Some(Set {
        id: text(v, "id", 1)?,
        category,
        prompt: text(v, "prompt", 10)?,
        unit: text(v, "unit", 1)?,
        items,
        source: text(v, "source", 1)?,
    })
}

struct Round {
    set_id: String,
    category: String,
    prompt: String,
    unit: String,
    source: String,
    /// Largest value first.
    official: Vec<(String, f64)>,
    /// The labels as first shown: never the official order.
    display: Vec<String>,
}

fn build_round(set: &Set, rng: &mut Rng) -> Round {
    let mut items = set.items.clone();
    rng.shuffle(&mut items);
    items.truncate(ITEMS_PER_ROUND);
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    let official: Vec<String> = items.iter().map(|(label, _)| label.clone()).collect();
    let shuffled = |rng: &mut Rng| {
        let mut out = official.clone();
        rng.shuffle(&mut out);
        out
    };
    let mut display = shuffled(rng);
    let mut attempts = 0;
    while attempts < 20 && display == official {
        display = shuffled(rng);
        attempts += 1;
    }
    if display == official {
        display = official.iter().rev().cloned().collect();
    }
    Round {
        set_id: set.id.clone(),
        category: set.category.clone(),
        prompt: set.prompt.clone(),
        unit: set.unit.clone(),
        source: set.source.clone(),
        official: items,
        display,
    }
}

/// `selectRoundsForGame` with no set played before (a handler is new for every game).
fn select_rounds(pool: &[Set], count: i64, category: &str, rng: &mut Rng) -> Vec<Round> {
    let target = count.max(0) as usize;
    let in_category = |s: &&Set| category == "all" || s.category == category;
    let tiers: [Vec<&Set>; 2] =
        [pool.iter().filter(in_category).collect(), pool.iter().filter(|s| !in_category(s)).collect()];
    let mut chosen: Vec<&Set> = Vec::new();
    for mut tier in tiers {
        if chosen.len() >= target {
            break;
        }
        rng.shuffle(&mut tier);
        tier.truncate(target - chosen.len());
        chosen.extend(tier);
    }
    // No two neighbouring rounds of one category where the draw allows it.
    let mut rest = chosen;
    rng.shuffle(&mut rest);
    let mut ordered: Vec<&Set> = Vec::new();
    if !rest.is_empty() {
        ordered.push(rest.remove(0));
    }
    while !rest.is_empty() {
        let last = ordered.last().map(|s| s.category.clone()).unwrap_or_default();
        let at = rest.iter().position(|s| s.category != last).unwrap_or(0);
        ordered.push(rest.remove(at));
    }
    ordered.into_iter().map(|set| build_round(set, rng)).collect()
}

/// `String.prototype.localeCompare` for names: letters first without their case, then the small one first.
fn locale_cmp(a: &str, b: &str) -> Ordering {
    let lower = |s: &str| s.chars().flat_map(char::to_lowercase).collect::<String>();
    lower(a).cmp(&lower(b)).then_with(|| b.cmp(a))
}

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    Ordering,
    Reveal,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Ordering => "ORDERING",
            Phase::Reveal => "REVEAL",
        }
    }
}

pub struct RankingFile {
    sets: Vec<Set>,
    rounds: Vec<Round>,
    current: i64,
    phase: Phase,
    participants: Vec<String>,
    orders: BTreeMap<String, Vec<String>>,
    locked: Vec<String>,
    scores: Vec<(String, i64)>,
    revealed: Vec<Reveal>,
    phase_started_at: u64,
    phase_ends_at: u64,
    started_at: u64,
    action_log: Vec<Value>,
    jip: Vec<String>,
    transition: TimerId,
    settings_used: Value,
    paused_at: u64,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("ranking-file/sets.json")).ok()?;
    let raw: Vec<Value> = serde_json::from_str(&text).ok()?;
    let mut sets: Vec<Set> = Vec::new();
    for set in raw.iter().filter_map(parse_set) {
        if !sets.iter().any(|s| s.id == set.id) {
            sets.push(set);
        }
    }
    Some(Box::new(RankingFile {
        sets,
        rounds: Vec::new(),
        current: -1,
        phase: Phase::Ordering,
        participants: Vec::new(),
        orders: BTreeMap::new(),
        locked: Vec::new(),
        scores: Vec::new(),
        revealed: Vec::new(),
        phase_started_at: 0,
        phase_ends_at: 0,
        started_at: 0,
        action_log: Vec::new(),
        jip: Vec::new(),
        transition: TimerId::default(),
        settings_used: Value::Null,
        paused_at: 0,
    }))
}

impl RankingFile {
    fn round(&self) -> Option<&Round> {
        usize::try_from(self.current).ok().and_then(|i| self.rounds.get(i))
    }

    fn score(&self, user_id: &str) -> i64 {
        self.scores.iter().find(|(id, _)| id == user_id).map_or(0, |(_, s)| *s)
    }

    fn set_score(&mut self, user_id: &str, score: i64) {
        match self.scores.iter_mut().find(|(id, _)| id == user_id) {
            Some(entry) => entry.1 = score,
            None => self.scores.push((user_id.to_owned(), score)),
        }
    }

    fn scores_record(&self) -> Value {
        Value::Object(self.scores.iter().map(|(id, s)| (id.clone(), json!(s))).collect())
    }

    fn log(&mut self, kind: &str, payload: Value, now: u64) {
        let seq = self.action_log.len() + 1;
        self.action_log.push(json!({ "seq": seq, "type": kind, "payload": payload, "timestamp": now }));
    }

    fn schedule(&mut self, kind: &'static str, ms: i64, cx: &mut Cx) {
        cx.cancel(self.transition);
        self.transition = cx.after(ms.max(0) as u64, Tag::new(kind));
    }

    fn next_round(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.current += 1;
        let Some(round) = usize::try_from(self.current).ok().and_then(|i| self.rounds.get(i)) else {
            return self.end_game(cx);
        };
        let display = round.display.clone();
        let (set_id, category, prompt) = (round.set_id.clone(), round.category.clone(), round.prompt.clone());

        for user_id in std::mem::take(&mut self.jip) {
            if !self.participants.contains(&user_id) {
                self.participants.push(user_id.clone());
            }
            if !self.scores.iter().any(|(id, _)| *id == user_id) {
                self.scores.push((user_id, 0));
            }
        }

        self.phase = Phase::Ordering;
        self.locked.clear();
        self.orders = self.participants.iter().map(|id| (id.clone(), display.clone())).collect();

        let seconds = cx.setting_num("roundSeconds", ROUND_SECONDS);
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + seconds.max(0) as u64 * 1000;

        let total = self.rounds.len() as i64;
        cx.round(self.current + 1, total);
        self.log(
            "round_start",
            json!({ "roundIndex": self.current, "setId": set_id, "category": category, "prompt": prompt, "labels": display }),
            cx.now,
        );
        cx.game_action(json!({
            "type": "RF_ROUND",
            "roundIndex": self.current,
            "totalRounds": total,
            "prompt": prompt,
            "category": category,
            "labels": display,
            "duration": seconds,
        }));
        cx.start_phase_timer(seconds);
        self.schedule("end", seconds * 1000, cx);
    }

    fn end_round(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Ordering {
            return;
        }
        cx.cancel(self.transition);
        self.transition = TimerId::default();
        cx.clear_phase_timer();

        let Some(round) = self.round() else { return };
        let official: Vec<String> = round.official.iter().map(|(label, _)| label.clone()).collect();
        let display = round.display.clone();
        let mut reveal = Reveal {
            round_index: self.current,
            prompt: round.prompt.clone(),
            category: round.category.clone(),
            set_id: round.set_id.clone(),
            source: round.source.clone(),
            official: round
                .official
                .iter()
                .map(|(label, value)| Item { label: label.clone(), value: *value, unit: round.unit.clone() })
                .collect(),
            results: Vec::new(),
        };
        let unit = round.unit.clone();

        let mut results = Vec::new();
        for user_id in self.participants.clone() {
            let order = self.orders.get(&user_id).unwrap_or(&display).clone();
            let distance = footrule(&official, &order).unwrap_or(0);
            let points = points_for_distance(distance);
            let total = self.score(&user_id) + points;
            self.set_score(&user_id, total);
            results.push(PlayerResult {
                user_name: cx.env.name(&user_id).to_owned(),
                locked: self.locked.contains(&user_id),
                user_id,
                order,
                distance,
                points,
                perfect: distance == 0,
                new_total_score: total,
            });
        }
        results.sort_by(|a, b| a.distance.cmp(&b.distance).then_with(|| locale_cmp(&a.user_name, &b.user_name)));
        reveal.results = results;
        self.revealed.push(reveal.clone());

        self.phase = Phase::Reveal;
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + REVEAL_SECONDS as u64 * 1000;

        let logged: Vec<Value> = reveal
            .results
            .iter()
            .map(|r| {
                json!({
                    "userId": r.user_id, "order": r.order, "distance": r.distance, "points": r.points,
                    "perfect": r.perfect, "locked": r.locked, "newTotalScore": r.new_total_score,
                })
            })
            .collect();
        self.log(
            "round_reveal",
            json!({
                "roundIndex": reveal.round_index, "setId": reveal.set_id, "prompt": reveal.prompt,
                "category": reveal.category, "unit": unit, "source": reveal.source,
                "official": reveal.official, "results": logged,
            }),
            cx.now,
        );

        let mut action = serde_json::to_value(&reveal).unwrap_or_default();
        action["type"] = json!("RF_REVEAL");
        action["duration"] = json!(REVEAL_SECONDS);
        cx.game_action(action);
        cx.game_action(json!({ "type": "RF_SCORE_UPDATE", "scores": self.scores_record() }));

        cx.start_phase_timer(REVEAL_SECONDS);
        self.schedule("after", REVEAL_SECONDS * 1000, cx);
    }

    fn end_round_if_all_locked(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Ordering {
            return;
        }
        let mut active =
            self.participants.iter().filter(|id| cx.env.player(id).is_some_and(|p| p.is_connected)).peekable();
        if active.peek().is_none() || !active.all(|id| self.locked.contains(id)) {
            return;
        }
        self.end_round(cx);
    }

    fn base_state(&self, cx: &Cx) -> Value {
        let round = self.round();
        let timer = cx.timer_snapshot();
        let fallback = (self.phase_ends_at as i64 - cx.now as i64 + 999).div_euclid(1000).max(0);
        let reveal = (self.phase == Phase::Reveal).then(|| self.revealed.last()).flatten();
        json!({
            "phase": self.phase.name(),
            "currentRoundIndex": self.current,
            "totalRounds": self.rounds.len(),
            "prompt": round.map_or("", |r| &r.prompt),
            "category": round.map_or("", |r| &r.category),
            "labels": round.map(|r| r.display.clone()).unwrap_or_default(),
            "scores": self.scores_record(),
            "lockedPlayerIds": self.locked,
            "phaseStartedAt": self.phase_started_at,
            "phaseEndsAt": self.phase_ends_at,
            "timeRemaining": timer.filter(|t| !t.infinite).map_or(fallback, |t| t.remaining),
            "paused": cx.paused(),
            "reveal": reveal,
        })
    }

    fn rankings(&self, cx: &Cx) -> Vec<Ranking> {
        let mut entries: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| {
                let deltas = self
                    .revealed
                    .iter()
                    .map(|reveal| {
                        let mine = reveal.results.iter().find(|r| r.user_id == p.user_id);
                        (format!("round_{}", reveal.round_index + 1), mine.map_or(0, |r| r.points) as f64)
                    })
                    .collect();
                Ranking {
                    user_id: p.user_id.clone(),
                    user_name: p.user_name.clone(),
                    score: self.score(&p.user_id) as f64,
                    rank: 0,
                    deltas,
                }
            })
            .collect();
        entries.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(Ordering::Equal));
        // Equal scores share a place.
        let scores: Vec<f64> = entries.iter().map(|e| e.score).collect();
        for entry in &mut entries {
            entry.rank = 1 + scores.iter().filter(|s| **s > entry.score).count() as u32;
        }
        entries
    }

    fn awards(&self) -> Vec<Award> {
        let mut perfect: Vec<(&str, i64)> = Vec::new();
        let mut distance: Vec<(&str, i64)> = Vec::new();
        for reveal in &self.revealed {
            for r in &reveal.results {
                if r.perfect {
                    match perfect.iter_mut().find(|(id, _)| *id == r.user_id) {
                        Some(entry) => entry.1 += 1,
                        None => perfect.push((&r.user_id, 1)),
                    }
                }
                match distance.iter_mut().find(|(id, _)| *id == r.user_id) {
                    Some(entry) => entry.1 += r.distance,
                    None => distance.push((&r.user_id, r.distance)),
                }
            }
        }
        let mut awards = Vec::new();
        let mut award = |user_id: &str, title: &str, description: String, icon: &str| {
            awards.push(Award { user_id: user_id.into(), title: title.into(), description, icon: icon.into() });
        };
        // The first of equals.
        if let Some((id, count)) = perfect.iter().min_by_key(|(_, count)| -count) {
            let rounds = if *count == 1 { "round" } else { "rounds" };
            award(id, "Perfect Order", format!("Got {count} {rounds} exactly right"), "star");
        }
        if let Some((id, total)) = distance.iter().min_by_key(|(_, total)| *total) {
            award(id, "Sharpest Eye", format!("Only {total} places off over the whole match"), "crosshair");
        }
        awards
    }

    fn game_log(&self, cx: &Cx) -> Value {
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = self
            .rankings(cx)
            .iter()
            .map(|r| json!({ "userId": r.user_id, "userName": r.user_name, "score": r.score, "rank": r.rank }))
            .collect();
        json!({
            "minigameId": "ranking-file",
            "version": 1,
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "players": players,
            "initialState": self.settings_used,
            "actions": self.action_log,
            "finalResults": finals,
        })
    }

    fn end_game(&mut self, cx: &mut Cx) {
        if cx.running() {
            cx.finish();
        }
    }
}

impl Minigame for RankingFile {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        let total = cx.setting_num("totalRounds", TOTAL_ROUNDS);
        let category = cx.setting_str("category", "all");
        self.rounds = select_rounds(&self.sets, total, &category, cx.rng());
        self.participants = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        self.scores = self.participants.iter().map(|id| (id.clone(), 0)).collect();
        self.settings_used = json!({
            "totalRounds": self.rounds.len(),
            "roundSeconds": cx.setting_num("roundSeconds", ROUND_SECONDS),
            "category": category,
        });
        self.current = -1;
        self.phase_started_at = cx.now;
        self.next_round(cx);
    }

    /// `reorder` (`{ order }`) and `lock` (`{}`). Anything else, or out of turn, is ignored.
    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Ordering {
            return;
        }
        if !self.participants.iter().any(|id| id == user_id) || self.locked.iter().any(|id| id == user_id) {
            return;
        }
        match action {
            "reorder" => {
                let Some(list) = data.get("order").and_then(Value::as_array) else { return };
                if list.len() != ITEMS_PER_ROUND {
                    return;
                }
                let order: Option<Vec<String>> = list
                    .iter()
                    .map(|v| v.as_str().filter(|s| (1..=120).contains(&s.encode_utf16().count())).map(str::to_owned))
                    .collect();
                let (Some(order), Some(round)) = (order, self.round()) else { return };
                // This round's labels, each once.
                let once = order.iter().enumerate().all(|(i, l)| !order[..i].contains(l));
                if !once || !order.iter().all(|label| round.display.contains(label)) {
                    return;
                }
                self.orders.insert(user_id.to_owned(), order);
            }
            "lock" => {
                if !(data.is_null() || data.is_object()) {
                    return;
                }
                self.locked.push(user_id.to_owned());
                self.log("player_lock", json!({ "roundIndex": self.current, "userId": user_id }), cx.now);
                let order = self.orders.get(user_id).cloned().unwrap_or_default();
                cx.player_action(user_id, json!({ "type": "RF_LOCKED", "order": order }));
                // Who has locked, never what.
                cx.game_action(json!({ "type": "RF_PLAYER_LOCKED", "userId": user_id }));
                self.end_round_if_all_locked(cx);
            }
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "end" => self.end_round(cx),
            "after" if self.current + 1 >= self.rounds.len() as i64 => self.end_game(cx),
            "after" => self.next_round(cx),
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let mut state = self.base_state(cx);
        let mine = self
            .round()
            .filter(|_| self.phase == Phase::Ordering)
            .map(|r| self.orders.get(user_id).unwrap_or(&r.display));
        state["myOrder"] = json!(mine);
        state["myLocked"] = json!(self.locked.iter().any(|id| id == user_id));
        state
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let mut state = self.base_state(cx);
        state["myOrder"] = Value::Null;
        state["myLocked"] = json!(false);
        state
    }

    fn pause_changed(&mut self, paused: bool, cx: &mut Cx) {
        if paused {
            self.paused_at = cx.now;
        } else {
            if self.paused_at > 0 {
                self.phase_ends_at += cx.now.saturating_sub(self.paused_at);
            }
            self.paused_at = 0;
        }
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        if !self.jip.iter().any(|id| id == user_id) {
            self.jip.push(user_id.to_owned());
        }
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, _user_id: &str, cx: &mut Cx) {
        if cx.running() {
            self.end_round_if_all_locked(cx);
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_player(user_id, cx);
        cx.emit(To::Player(user_id.to_owned()), rmhbox_rules::s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        Results {
            rankings: self.rankings(cx),
            awards: self.awards(),
            game_specific_data: json!({
                "totalRounds": self.rounds.len(),
                "roundHistory": self.revealed,
                "gameLog": self.game_log(cx),
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }
}
