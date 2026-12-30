//! `server/rmhbox/minigames/wiki-race`. An article is asked for with [`Request::Fetch`] ([`proxy::fetch`] answers it);
//! one already in the cache is taken up after the call that wanted it, as the TypeScript's promise is.

mod pattern;
pub mod proxy;
pub mod sanitize;

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;

use rmhbox_rules::constants::{
    WR_DNF_BASE, WR_DNF_CLICK_BONUS, WR_EFFICIENCY_BONUS, WR_FINISH_BASE, WR_NAV_DURATION, WR_NAV_RATE_LIMIT,
    WR_ONE_AWAY, WR_RESULTS, WR_REVEAL, WR_SPEED_BONUS_PER_SEC, WR_TOTAL_ROUNDS,
};
use rmhbox_rules::games::wiki_race::{ArticleRef, PlayerResult};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Request, Results, Tag, TimerId, To};
use proxy::Article;

#[derive(Clone)]
struct Pair {
    start: ArticleRef,
    target: ArticleRef,
    difficulty: String,
}

impl Pair {
    fn key(&self) -> String {
        format!("{}::{}", self.start.title, self.target.title)
    }
}

fn load(data: &Path) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for difficulty in ["easy", "medium", "hard"] {
        let file = data.join(format!("wiki-race/{difficulty}-pairs.json"));
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let raw: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        pairs.extend(raw.iter().filter_map(|pair| {
            let article = |key: &str| serde_json::from_value::<ArticleRef>(pair.get(key)?.clone()).ok();
            Some(Pair {
                start: article("startArticle")?,
                target: article("targetArticle")?,
                difficulty: pair.get("difficulty")?.as_str()?.to_owned(),
            })
        }));
    }
    pairs
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let pairs = load(data);
    (!pairs.is_empty()).then(|| Box::new(WikiRace::new(pairs)) as Box<dyn Minigame>)
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Reveal,
    Navigation,
    Results,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Reveal => "ARTICLE_REVEAL",
            Phase::Navigation => "NAVIGATION",
            Phase::Results => "RESULTS",
        }
    }
}

struct Racer {
    user_id: String,
    title: String,
    links: Arc<HashSet<String>>,
    path: Vec<String>,
    clicks: i64,
    finished: bool,
    finished_at: u64,
    rank: i64,
    score: i64,
}

/// What to do when an article comes, or does not.
enum Then {
    Reveal { seq: i64 },
    Navigate { user: String, target: String, round: i64, title: String, links: Arc<HashSet<String>>, clicks: i64 },
    Back { user: String, target: String, round: i64, path: Vec<String>, title: String, clicks: i64 },
    Finished { user: String },
    Reconnect { user: String, title: String },
}

struct RoundPair {
    round: i64,
    start: String,
    target: String,
    difficulty: String,
}

pub struct WikiRace {
    pairs: Vec<Pair>,
    pair: usize,
    phase: Phase,
    racers: Vec<Racer>,
    time_remaining: i64,
    finish_counter: i64,
    log: Vec<Value>,
    round: i64,
    total_rounds: i64,
    cumulative: Vec<(String, i64)>,
    used: Vec<String>,
    round_pairs: Vec<RoundPair>,
    started_at: u64,
    navigation_at: u64,
    rate_limits: Vec<(String, Vec<u64>)>,
    advance: Option<TimerId>,
    start_article: Option<Arc<Article>>,
    reveal_elapsed: bool,
    reveal_attempt: i64,
    /// Counts reveals, so that an old timer or article knows it is old.
    reveal_seq: i64,
    skipped: bool,
    pending: HashSet<String>,
    disconnected: HashSet<String>,
    /// Asked for and not yet answered.
    asked: Vec<(i64, String, Then)>,
    asks: i64,
    /// Found in the cache: taken up when the call that wanted them is done.
    ready: VecDeque<(Arc<Article>, Then)>,
}

const REVEALED: &str = "revealed";
const NAV_OVER: &str = "navigated";
const RESULTS_OVER: &str = "shown";
const ARTICLE: &str = "article";

impl WikiRace {
    fn new(pairs: Vec<Pair>) -> Self {
        Self {
            pairs,
            pair: 0,
            phase: Phase::Reveal,
            racers: Vec::new(),
            time_remaining: 0,
            finish_counter: 0,
            log: Vec::new(),
            round: 1,
            total_rounds: 1,
            cumulative: Vec::new(),
            used: Vec::new(),
            round_pairs: Vec::new(),
            started_at: 0,
            navigation_at: 0,
            rate_limits: Vec::new(),
            advance: None,
            start_article: None,
            reveal_elapsed: false,
            reveal_attempt: 0,
            reveal_seq: 0,
            skipped: false,
            pending: HashSet::new(),
            disconnected: HashSet::new(),
            asked: Vec::new(),
            asks: 0,
            ready: VecDeque::new(),
        }
    }

    fn pair(&self) -> &Pair {
        &self.pairs[self.pair]
    }

    /// `selectArticlePair` over those not used.
    fn select_pair(&mut self, cx: &mut Cx) -> bool {
        let available: Vec<usize> =
            (0..self.pairs.len()).filter(|&i| !self.used.contains(&self.pairs[i].key())).collect();
        if available.is_empty() {
            return false;
        }
        self.pair = available[cx.rng().index(available.len())];
        self.used.push(self.pair().key());
        true
    }

    fn racer(&self, user_id: &str) -> Option<usize> {
        self.racers.iter().position(|r| r.user_id == user_id)
    }

    fn fetch(&mut self, title: &str, then: Then, cx: &mut Cx) {
        let normalized = proxy::normalize(title);
        if let Some(article) = proxy::cached(&normalized, cx.now) {
            self.ready.push_back((article, then));
            return;
        }
        self.asks += 1;
        let url = proxy::address(title).unwrap_or_default();
        self.asked.push((self.asks, normalized, then));
        cx.request(Tag::n(ARTICLE, self.asks), Request::Fetch { url });
    }

    fn take_ready(&mut self, cx: &mut Cx) {
        for _ in 0..64 {
            let Some((article, then)) = self.ready.pop_front() else { return };
            self.arrived(Some(article), then, cx);
        }
    }

    fn record(&mut self, kind: &str, mut payload: Value, cx: &Cx) {
        if let Some(payload) = payload.as_object_mut() {
            payload.insert("round".into(), json!(self.round));
        }
        self.log.push(json!({ "seq": self.log.len() + 1, "type": kind, "timestamp": cx.now, "payload": payload }));
    }

    fn send_article(&self, user_id: &str, article: &Article, cx: &mut Cx) {
        let data = json!({
            "type": "WR_ARTICLE_CONTENT", "title": article.title, "html": article.html,
            "linkCount": article.links.len(),
        });
        cx.emit(To::Player(user_id.into()), s2c::GAME_ACTION, &data);
        cx.emit(To::Followers(user_id.into()), s2c::GAME_ACTION, &data);
    }

    fn cancel_advance(&mut self, cx: &mut Cx) {
        if let Some(id) = self.advance.take() {
            cx.cancel(id);
        }
    }

    fn start_over(&mut self) {
        let title = self.pairs[self.pair].start.title.clone();
        for racer in &mut self.racers {
            racer.title = title.clone();
            racer.links = Arc::default();
            racer.path = vec![title.clone()];
        }
    }

    fn begin_reveal(&mut self, attempt: i64, cx: &mut Cx) {
        let pair = self.pair().clone();
        self.phase = Phase::Reveal;
        self.reveal_elapsed = false;
        self.start_article = None;
        self.reveal_attempt = attempt;
        self.reveal_seq += 1;
        self.start_over();
        cx.game_action(json!({
            "type": "WR_ARTICLES_REVEALED", "startArticle": pair.start, "targetArticle": pair.target,
            "difficulty": pair.difficulty, "duration": WR_REVEAL, "round": self.round,
            "totalRounds": self.total_rounds,
        }));
        cx.start_phase_timer(WR_REVEAL);
        cx.round(self.round, self.total_rounds);
        self.fetch(&pair.start.title, Then::Reveal { seq: self.reveal_seq }, cx);
        self.cancel_advance(cx);
        self.advance = Some(cx.after(WR_REVEAL as u64 * 1000, Tag::n(REVEALED, self.reveal_seq)));
    }

    fn revealing(&self, seq: i64, cx: &Cx) -> bool {
        cx.running() && self.phase == Phase::Reveal && self.reveal_seq == seq
    }

    fn start_unavailable(&mut self, cx: &mut Cx) {
        if self.reveal_attempt < 1 && self.select_pair(cx) {
            let pair = self.pair().clone();
            if let Some(entry) = self.round_pairs.iter_mut().find(|r| r.round == self.round) {
                entry.start = pair.start.title;
                entry.target = pair.target.title;
                entry.difficulty = pair.difficulty;
            }
            return self.begin_reveal(self.reveal_attempt + 1, cx);
        }
        self.cancel_advance(cx);
        cx.clear_phase_timer();
        self.record("round_skipped", json!({ "reason": "wikipedia_unavailable" }), cx);
        cx.game_action(
            json!({ "type": "WR_ROUND_UNAVAILABLE", "reason": "wikipedia_unavailable", "round": self.round }),
        );
        // Nobody played: nobody scores.
        for racer in &mut self.racers {
            racer.score = 0;
        }
        self.show_results(true, cx);
    }

    fn start_navigation(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Reveal {
            return;
        }
        let Some(article) = self.start_article.clone() else { return };
        self.cancel_advance(cx);
        let seconds = cx.setting_num("navDuration", WR_NAV_DURATION);
        self.phase = Phase::Navigation;
        self.time_remaining = seconds;
        self.navigation_at = cx.now;
        self.pending.clear();
        cx.game_action(json!({ "type": "WR_NAVIGATION_START", "duration": seconds, "timeRemaining": seconds }));
        let pair = self.pair().clone();
        self.record(
            "round_start",
            json!({
                "round": self.round, "startArticle": pair.start.title, "targetArticle": pair.target.title,
                "difficulty": pair.difficulty,
            }),
            cx,
        );
        let links = Arc::new(article.links.clone());
        for racer in &mut self.racers {
            racer.links = links.clone();
            racer.title = article.title.clone();
            racer.path = vec![article.title.clone()];
        }
        for user_id in self.racers.iter().map(|r| r.user_id.clone()).collect::<Vec<_>>() {
            self.send_article(&user_id, &article, cx);
        }
        cx.start_phase_timer(seconds);
        self.advance = Some(cx.after(seconds.max(0) as u64 * 1000, Tag::n(NAV_OVER, self.round)));
    }

    fn end_navigation(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Navigation {
            return;
        }
        self.cancel_advance(cx);
        cx.clear_phase_timer();
        let late: Vec<Value> = self
            .racers
            .iter()
            .filter(|r| !r.finished)
            .map(|r| json!({ "userId": r.user_id, "lastArticle": r.title, "pathLength": r.path.len(), "path": r.path }))
            .collect();
        for payload in late {
            self.record("player_timeout", payload, cx);
        }
        self.record_end("time_expired", cx);
        self.compute_scores(cx);
        self.show_results(false, cx);
    }

    fn record_end(&mut self, reason: &str, cx: &Cx) {
        let payload =
            json!({ "reason": reason, "finishedCount": self.finish_counter, "totalPlayers": self.racers.len() });
        self.record("game_end", payload, cx);
    }

    fn player_results(&self, cx: &Cx) -> Value {
        let results: Map<String, Value> = self
            .racers
            .iter()
            .map(|r| {
                let result = PlayerResult {
                    user_name: cx.env.name(&r.user_id).to_owned(),
                    path: r.path.clone(),
                    click_count: r.clicks,
                    has_finished: r.finished,
                    finish_rank: r.rank,
                    score: r.score,
                };
                (r.user_id.clone(), serde_json::to_value(result).unwrap_or(Value::Null))
            })
            .collect();
        Value::Object(results)
    }

    fn show_results(&mut self, skipped: bool, cx: &mut Cx) {
        if self.phase == Phase::Results {
            return;
        }
        self.cancel_advance(cx);
        self.phase = Phase::Results;
        self.pending.clear();
        for racer in &self.racers {
            match self.cumulative.iter_mut().find(|(id, _)| *id == racer.user_id) {
                Some(entry) => entry.1 += racer.score,
                None => self.cumulative.push((racer.user_id.clone(), racer.score)),
            }
        }
        let scores: Map<String, Value> = self.racers.iter().map(|r| (r.user_id.clone(), json!(r.score))).collect();
        let payload =
            json!({ "finishedCount": self.finish_counter, "totalPlayers": self.racers.len(), "scores": scores });
        self.record("round_end", payload, cx);
        self.skipped = skipped;
        let more = self.round < self.total_rounds;
        let results = self.player_results(cx);
        cx.game_action(json!({
            "type": "WR_RESULTS", "playerResults": results, "duration": WR_RESULTS, "round": self.round,
            "totalRounds": self.total_rounds, "hasMoreRounds": more, "skipped": skipped,
        }));
        cx.start_phase_timer(WR_RESULTS);
        self.advance = Some(cx.after(WR_RESULTS as u64 * 1000, Tag::n(RESULTS_OVER, self.round)));
    }

    fn next_round(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Results {
            return;
        }
        self.round += 1;
        if !self.select_pair(cx) {
            return cx.finish();
        }
        self.finish_counter = 0;
        let pair = self.pair().clone();
        self.round_pairs.push(RoundPair {
            round: self.round,
            start: pair.start.title,
            target: pair.target.title,
            difficulty: pair.difficulty,
        });
        self.start_over();
        for racer in &mut self.racers {
            racer.clicks = 0;
            racer.finished = false;
            racer.finished_at = 0;
            racer.rank = 0;
            racer.score = 0;
        }
        self.rate_limits.clear();
        self.pending.clear();
        self.begin_reveal(0, cx);
    }

    fn reject(&self, user_id: &str, reason: &str, cx: &mut Cx) {
        cx.player_action(user_id, json!({ "type": "WR_NAVIGATE_REJECTED", "reason": reason }));
    }

    /// The link led nowhere: the player is where they were, and is told.
    fn rolled_back(&mut self, at: usize, cx: &mut Cx) {
        let racer = &self.racers[at];
        cx.player_action(
            &racer.user_id,
            json!({
                "type": "WR_NAVIGATE_REJECTED", "reason": "article_unavailable", "currentTitle": racer.title,
                "path": racer.path,
            }),
        );
        self.progress(at, cx);
    }

    fn progress(&self, at: usize, cx: &mut Cx) {
        let racer = &self.racers[at];
        cx.game_action(json!({
            "type": "WR_PLAYER_PROGRESS", "userId": racer.user_id, "clickCount": racer.clicks,
            "pathLength": racer.path.len(),
        }));
    }

    fn rate_limit(&mut self, user_id: &str, now: u64) -> bool {
        let at = match self.rate_limits.iter().position(|(id, _)| id == user_id) {
            Some(at) => at,
            None => {
                self.rate_limits.push((user_id.into(), Vec::new()));
                self.rate_limits.len() - 1
            }
        };
        let times = &mut self.rate_limits[at].1;
        times.retain(|t| now.saturating_sub(*t) < 1000);
        if times.len() >= WR_NAV_RATE_LIMIT as usize {
            return false;
        }
        times.push(now);
        true
    }

    fn navigate(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Navigation {
            return;
        }
        let Some(at) = self.racer(user_id).filter(|&at| !self.racers[at].finished) else { return };
        let Some(target) = data.as_object().and_then(|d| title(d.get("targetTitle"))) else {
            return self.reject(user_id, "invalid_input", cx);
        };
        let target = target.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}').to_owned();
        if self.pending.contains(user_id) {
            return self.reject(user_id, "navigation_pending", cx);
        }
        if !self.racers[at].links.contains(&target) {
            return self.reject(user_id, "link_not_found", cx);
        }
        if !self.rate_limit(user_id, cx.now) {
            return self.reject(user_id, "rate_limited", cx);
        }
        let racer = &mut self.racers[at];
        let (from, links, clicks) = (racer.title.clone(), racer.links.clone(), racer.clicks);
        racer.clicks += 1;
        racer.path.push(target.clone());
        racer.title = target.clone();
        let payload = json!({
            "userId": user_id, "fromArticle": racer.path[racer.path.len() - 2], "toArticle": target,
            "clickCount": racer.clicks, "pathLength": racer.path.len(),
        });
        self.record("navigate", payload, cx);
        self.progress(at, cx);
        if target == self.pair().target.title {
            return self.finish_player(at, cx);
        }
        self.pending.insert(user_id.into());
        let then = Then::Navigate {
            user: user_id.into(),
            target: target.clone(),
            round: self.round,
            title: from,
            links,
            clicks,
        };
        self.fetch(&target, then, cx);
    }

    fn go_back(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Navigation {
            return;
        }
        let Some(at) = self.racer(user_id).filter(|&at| !self.racers[at].finished) else { return };
        let parsed = data.as_object().and_then(|d| {
            let index = d.get("pathIndex").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n >= 0.0)?;
            Some((title(d.get("targetTitle"))?.to_owned(), index))
        });
        let Some((target, index)) = parsed else { return self.reject(user_id, "invalid_input", cx) };
        if self.pending.contains(user_id) {
            return self.reject(user_id, "navigation_pending", cx);
        }
        if index >= self.racers[at].path.len() as f64 {
            return self.reject(user_id, "invalid_path_index", cx);
        }
        let index = index as usize;
        if self.racers[at].path[index] != target {
            return self.reject(user_id, "path_mismatch", cx);
        }
        let racer = &mut self.racers[at];
        let (path, from, clicks) = (racer.path.clone(), racer.title.clone(), racer.clicks);
        racer.clicks += 1;
        racer.path.truncate(index + 1);
        racer.title = target.clone();
        let payload = json!({
            "userId": user_id, "toArticle": target, "clickCount": racer.clicks, "pathLength": racer.path.len(),
        });
        self.record("back_click", payload, cx);
        self.progress(at, cx);
        self.pending.insert(user_id.into());
        let then =
            Then::Back { user: user_id.into(), target: target.clone(), round: self.round, path, title: from, clicks };
        self.fetch(&target, then, cx);
    }

    fn arrived(&mut self, article: Option<Arc<Article>>, then: Then, cx: &mut Cx) {
        match then {
            Then::Reveal { seq } => {
                if !self.revealing(seq, cx) {
                    return;
                }
                match article {
                    Some(article) => {
                        self.start_article = Some(article);
                        if self.reveal_elapsed {
                            self.start_navigation(cx);
                        }
                    }
                    None => self.start_unavailable(cx),
                }
            }
            Then::Navigate { user, target, round, title, links, clicks } => {
                if self.round == round {
                    self.pending.remove(&user);
                }
                if !cx.running() || self.round != round || self.phase != Phase::Navigation {
                    return;
                }
                let Some(at) = self.racer(&user).filter(|&at| self.racers[at].title == target) else { return };
                let Some(article) = article else {
                    let racer = &mut self.racers[at];
                    racer.path.pop();
                    racer.clicks = clicks;
                    racer.title = title;
                    racer.links = links;
                    return self.rolled_back(at, cx);
                };
                let goal = self.pair().target.title.clone();
                let racer = &mut self.racers[at];
                racer.links = Arc::new(article.links.clone());
                // A redirect gives the article its own title.
                if article.title != target {
                    if let Some(last) = racer.path.last_mut() {
                        *last = article.title.clone();
                    }
                    racer.title = article.title.clone();
                    if article.title == goal {
                        self.send_article(&user, &article, cx);
                        return self.finish_player(at, cx);
                    }
                }
                self.send_article(&user, &article, cx);
            }
            Then::Back { user, target, round, path, title, clicks } => {
                if self.round == round {
                    self.pending.remove(&user);
                }
                if !cx.running() {
                    return;
                }
                let found = self.racer(&user).filter(|&at| self.racers[at].title == target);
                let Some(article) = article else {
                    if self.round != round || self.phase != Phase::Navigation {
                        return;
                    }
                    let Some(at) = found.filter(|&at| !self.racers[at].finished) else { return };
                    let racer = &mut self.racers[at];
                    racer.path = path;
                    racer.title = title;
                    racer.clicks = clicks;
                    return self.rolled_back(at, cx);
                };
                let Some(at) = found else { return };
                self.racers[at].links = Arc::new(article.links.clone());
                self.send_article(&user, &article, cx);
            }
            Then::Finished { user } => {
                if let Some(article) = article {
                    self.send_article(&user, &article, cx);
                }
            }
            Then::Reconnect { user, title } => {
                let Some(article) = article else { return };
                if !cx.running() || self.phase != Phase::Navigation {
                    return;
                }
                // Stricter than the TypeScript: not if the player has gone on since, whose links these are not.
                let Some(at) = self.racer(&user).filter(|&at| self.racers[at].title == title) else { return };
                self.racers[at].links = Arc::new(article.links.clone());
                self.send_article(&user, &article, cx);
            }
        }
    }

    fn finish_player(&mut self, at: usize, cx: &mut Cx) {
        if self.phase != Phase::Navigation || self.racers[at].finished {
            return;
        }
        self.finish_counter += 1;
        let rank = self.finish_counter;
        let racer = &mut self.racers[at];
        racer.finished = true;
        racer.finished_at = cx.now;
        racer.rank = rank;
        let user_id = racer.user_id.clone();
        let (path_length, clicks) = (racer.path.len(), racer.clicks);
        let payload = json!({
            "userId": user_id, "pathLength": path_length, "timeMs": cx.now.saturating_sub(self.navigation_at),
            "path": racer.path, "rank": rank, "clickCount": clicks,
        });
        self.record("player_finish", payload, cx);
        cx.game_action(json!({
            "type": "WR_PLAYER_FINISHED", "userId": user_id, "rank": rank, "clickCount": clicks,
            "pathLength": path_length,
        }));
        // The winner reads the target while the others look for it.
        let target = self.pair().target.title.clone();
        self.fetch(&target, Then::Finished { user: user_id }, cx);
        self.end_if_all_finished(cx);
    }

    /// A player who left must not hold the race open.
    fn end_if_all_finished(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Navigation {
            return;
        }
        let mut connected = self
            .racers
            .iter()
            .filter(|r| {
                cx.env.player(&r.user_id).is_some_and(|p| p.is_connected) && !self.disconnected.contains(&r.user_id)
            })
            .peekable();
        let all = if connected.peek().is_some() {
            connected.all(|r| r.finished)
        } else {
            self.racers.iter().any(|r| r.finished)
        };
        if all && self.finish_counter > 0 {
            self.record_end("all_finished", cx);
            self.cancel_advance(cx);
            cx.clear_phase_timer();
            self.compute_scores(cx);
            self.show_results(false, cx);
        }
    }

    fn one_away(&self, racer: &Racer) -> bool {
        let target = &self.pair().target.title;
        racer.links.contains(target) || racer.links.contains(&proxy::normalize(target))
    }

    fn compute_scores(&mut self, cx: &Cx) {
        let fewest = self.racers.iter().filter(|r| r.finished).map(|r| r.clicks).min().unwrap_or(0);
        let seconds = cx.setting_num("navDuration", WR_NAV_DURATION);
        let efficiency = cx.setting_bool("enableEfficiencyBonus", WR_EFFICIENCY_BONUS > 0);
        let near = cx.setting_bool("enableOneAwayPoints", WR_ONE_AWAY > 0);
        for at in 0..self.racers.len() {
            let racer = &self.racers[at];
            let score = if racer.finished {
                let elapsed = racer.finished_at.saturating_sub(self.navigation_at);
                let left = (seconds - (elapsed / 1000) as i64).max(0);
                let mut score = WR_FINISH_BASE + WR_SPEED_BONUS_PER_SEC * left;
                if efficiency {
                    score += WR_EFFICIENCY_BONUS * (fewest + 3 - racer.clicks).max(0);
                }
                score
            } else {
                let mut score = WR_DNF_BASE + WR_DNF_CLICK_BONUS * racer.clicks.min(10);
                if near && self.one_away(racer) {
                    score += WR_ONE_AWAY;
                }
                score
            };
            self.racers[at].score = score;
        }
    }

    fn snapshot(&self, mine: Option<&str>, cx: &Cx) -> Value {
        let pair = self.pair();
        let shown = self.phase == Phase::Results;
        let mut base = Map::new();
        base.insert("phase".into(), json!(self.phase.name()));
        base.insert("startArticle".into(), json!(pair.start));
        base.insert("targetArticle".into(), json!(pair.target));
        base.insert("difficulty".into(), json!(pair.difficulty));
        base.insert("timeRemaining".into(), json!(self.time_remaining));
        base.insert("round".into(), json!(self.round));
        base.insert("totalRounds".into(), json!(self.total_rounds));
        let racers = |r: &Racer, all: bool| {
            let mut racer = Map::new();
            racer.insert("userId".into(), json!(r.user_id));
            racer.insert("userName".into(), json!(cx.env.name(&r.user_id)));
            if all {
                racer.insert("currentArticleTitle".into(), json!(r.title));
                racer.insert("path".into(), json!(r.path));
            }
            racer.insert("clickCount".into(), json!(r.clicks));
            if !all {
                racer.insert("pathLength".into(), json!(r.path.len()));
            }
            racer.insert("hasFinished".into(), json!(r.finished));
            racer.insert("finishRank".into(), json!(r.rank));
            if all && shown {
                racer.insert("score".into(), json!(r.score));
            }
            (r.user_id.clone(), Value::Object(racer))
        };
        match mine {
            Some(user_id) => {
                let me = self.racer(user_id).map(|at| &self.racers[at]);
                let my_state = me.map(|r| {
                    let html = (self.phase == Phase::Navigation)
                        .then(|| {
                            proxy::cached(&proxy::normalize(&r.title), cx.now)
                                .or_else(|| proxy::cached(&r.title, cx.now))
                        })
                        .flatten();
                    let loading = self.pending.contains(user_id) || (self.phase == Phase::Navigation && html.is_none());
                    let mut state = json!({
                        "currentArticleTitle": r.title, "isLoading": loading, "path": r.path,
                        "clickCount": r.clicks, "hasFinished": r.finished, "finishRank": r.rank,
                    });
                    if let Some(html) = html {
                        state["currentArticleHtml"] = json!(html.html);
                    }
                    if shown {
                        state["score"] = json!(r.score);
                    }
                    state
                });
                let others: Map<String, Value> =
                    self.racers.iter().filter(|r| r.user_id != user_id).map(|r| racers(r, false)).collect();
                base.insert("myState".into(), my_state.unwrap_or(Value::Null));
                base.insert("otherPlayers".into(), Value::Object(others));
            }
            None => {
                let all: Map<String, Value> = self.racers.iter().map(|r| racers(r, true)).collect();
                base.insert("players".into(), Value::Object(all));
            }
        }
        if shown {
            base.insert("playerResults".into(), self.player_results(cx));
            base.insert("skipped".into(), json!(self.skipped));
        }
        Value::Object(base)
    }

    fn awards(&self) -> Vec<Award> {
        let award = |user_id: &str, title: &str, description: String, icon: &str| Award {
            user_id: user_id.into(),
            title: title.into(),
            description,
            icon: icon.into(),
        };
        let mut awards = Vec::new();
        let finished = || self.racers.iter().filter(|r| r.finished);
        if let Some(r) = finished().find(|r| r.rank == 1) {
            awards.push(award(
                &r.user_id,
                "Speed Runner",
                "First to reach the target article".into(),
                "person-standing",
            ));
        }
        if let Some(r) = finished().reduce(|min, r| if r.clicks < min.clicks { r } else { min }) {
            let text = format!("Reached the target in only {} clicks", r.clicks);
            awards.push(award(&r.user_id, "Efficiency Expert", text, "target"));
        }
        if let Some(r) = self.racers.iter().reduce(|max, r| if r.clicks > max.clicks { r } else { max })
            && r.clicks > 0
        {
            let text = format!("Explored {} articles along the way", r.clicks);
            awards.push(award(&r.user_id, "Tourist", text, "map"));
        }
        for r in self.racers.iter().filter(|r| !r.finished && self.one_away(r)) {
            awards.push(award(
                &r.user_id,
                "Almost There",
                "Target article was just one click away".into(),
                "alert-circle",
            ));
        }
        awards
    }
}

/// `z.string().min(1).max(300)`.
fn title(value: Option<&Value>) -> Option<&str> {
    value?.as_str().filter(|s| (1..=300).contains(&s.encode_utf16().count()))
}

impl Minigame for WikiRace {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::CompetitiveIndividual
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.used.clear();
        if !self.select_pair(cx) {
            return cx.finish();
        }
        let pair = self.pair().clone();
        self.total_rounds = cx.setting_num("totalRounds", WR_TOTAL_ROUNDS);
        self.racers = cx
            .env
            .players
            .iter()
            .map(|p| Racer {
                user_id: p.user_id.clone(),
                title: pair.start.title.clone(),
                links: Arc::default(),
                path: vec![pair.start.title.clone()],
                clicks: 0,
                finished: false,
                finished_at: 0,
                rank: 0,
                score: 0,
            })
            .collect();
        self.cumulative = self.racers.iter().map(|r| (r.user_id.clone(), 0)).collect();
        self.phase = Phase::Reveal;
        self.time_remaining = cx.setting_num("navDuration", WR_NAV_DURATION);
        self.round = 1;
        self.round_pairs = vec![RoundPair {
            round: 1,
            start: pair.start.title,
            target: pair.target.title,
            difficulty: pair.difficulty,
        }];
        self.begin_reveal(0, cx);
        self.take_ready(cx);
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "NAVIGATE" => self.navigate(user_id, data, cx),
            "GO_BACK" => self.go_back(user_id, data, cx),
            _ => {}
        }
        self.take_ready(cx);
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            REVEALED => {
                if self.revealing(tag.n, cx) {
                    self.advance = None;
                    self.reveal_elapsed = true;
                    if self.start_article.is_some() {
                        self.start_navigation(cx);
                    }
                }
            }
            NAV_OVER if self.round == tag.n => {
                self.advance = None;
                self.end_navigation(cx);
            }
            RESULTS_OVER if self.round == tag.n && self.phase == Phase::Results => {
                self.advance = None;
                if self.round < self.total_rounds {
                    self.next_round(cx);
                } else if cx.running() {
                    cx.finish();
                }
            }
            _ => {}
        }
        self.take_ready(cx);
    }

    fn answered(&mut self, tag: Tag, answer: Value, cx: &mut Cx) {
        let Some(at) = self.asked.iter().position(|(n, ..)| *n == tag.n) else { return };
        let (_, title, then) = self.asked.remove(at);
        let article = proxy::article(&title, &answer, cx.now);
        self.arrived(article, then, cx);
        self.take_ready(cx);
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        self.snapshot(Some(user_id), cx)
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        self.snapshot(None, cx)
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.into()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, user_id: &str, cx: &mut Cx) {
        self.disconnected.insert(user_id.into());
        self.end_if_all_finished(cx);
        self.take_ready(cx);
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        self.disconnected.remove(user_id);
        let title = self
            .racer(user_id)
            .filter(|&at| !self.racers[at].finished && self.phase == Phase::Navigation)
            .map(|at| self.racers[at].title.clone());
        if let Some(title) = title {
            self.fetch(&title, Then::Reconnect { user: user_id.into(), title: title.clone() }, cx);
        }
        self.take_ready(cx);
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let total =
            |r: &Racer| self.cumulative.iter().find(|(id, _)| *id == r.user_id).map_or(r.score, |(_, score)| *score);
        let mut rankings: Vec<Ranking> = self
            .racers
            .iter()
            .map(|r| Ranking {
                user_id: r.user_id.clone(),
                user_name: cx.env.name(&r.user_id).to_owned(),
                score: total(r) as f64,
                rank: 0,
                deltas: [
                    ("clickCount".to_owned(), r.clicks as f64),
                    ("pathLength".to_owned(), r.path.len() as f64),
                    ("hasFinished".to_owned(), f64::from(u8::from(r.finished))),
                    ("finishRank".to_owned(), r.rank as f64),
                ]
                .into(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        for i in 0..rankings.len() {
            rankings[i].rank =
                if i > 0 && rankings[i].score == rankings[i - 1].score { rankings[i - 1].rank } else { i as u32 + 1 };
        }
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let finals: Vec<Value> = self
            .racers
            .iter()
            .map(|r| json!({ "userId": r.user_id, "userName": cx.env.name(&r.user_id), "score": total(r) }))
            .collect();
        let rounds: Vec<Value> = self
            .round_pairs
            .iter()
            .map(|r| {
                json!({ "round": r.round, "startArticle": r.start, "targetArticle": r.target, "difficulty": r.difficulty })
            })
            .collect();
        let pair = self.pair();
        let seconds = cx.setting_num("navDuration", WR_NAV_DURATION);
        Results {
            rankings,
            awards: self.awards(),
            game_specific_data: json!({
                "articlePair": {
                    "startArticle": pair.start.title, "targetArticle": pair.target.title,
                    "difficulty": pair.difficulty,
                },
                "gameLog": {
                    "lobbyId": cx.env.lobby_id, "startedAt": self.started_at, "endedAt": cx.now,
                    "navigationDuration": seconds, "playerCount": cx.env.players.len(),
                    "finishedCount": self.finish_counter, "players": players,
                    "initialState": {
                        "totalRounds": self.total_rounds, "timeLimitSeconds": seconds, "rounds": rounds,
                        "startArticle": pair.start.title, "targetArticle": pair.target.title,
                        "difficulty": pair.difficulty,
                    },
                    "actions": self.log, "finalResults": finals,
                },
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }
}
