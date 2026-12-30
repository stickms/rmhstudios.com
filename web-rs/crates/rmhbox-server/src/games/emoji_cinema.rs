//! `server/rmhbox/minigames/emoji-cinema`: one player is the producer and tells a film in emoji; the others guess it.
//! Who may read the title: the producer and spectators; the audience only once the round is over.

pub mod matcher;

use std::collections::HashSet;
use std::path::Path;

use rmhbox_rules::constants as c;
use rmhbox_rules::games::emoji_cinema::{Guess, Guesser, LogEntry, Movie};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};
use matcher::{Verdict, js_trim};

/// A film of `data/rmhbox/emoji-cinema/movies.json`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Film {
    pub title: String,
    #[serde(default)]
    pub title_normalized: String,
    #[serde(default)]
    pub alternative_titles: Vec<String>,
    pub year: i64,
    pub genre: Vec<String>,
    pub difficulty: String,
}

impl Film {
    fn view(&self, difficulty: bool) -> Movie {
        Movie {
            title: self.title.clone(),
            year: self.year,
            genre: self.genre.clone(),
            difficulty: difficulty.then(|| self.difficulty.clone()),
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Assignment,
    Selection,
    Construction,
    Results,
    Transition,
}

impl Phase {
    fn word(self) -> &'static str {
        match self {
            Self::Assignment => "PRODUCER_ASSIGNMENT",
            Self::Selection => "MOVIE_SELECTION",
            Self::Construction => "EMOJI_CONSTRUCTION",
            Self::Results => "ROUND_RESULTS",
            Self::Transition => "TRANSITION",
        }
    }
}

#[derive(Clone, Copy)]
enum Next {
    Selection,
    AutoSelect,
    Timeout,
    Transition,
    Round,
}

#[derive(Clone, Copy, PartialEq)]
enum Why {
    Timeout,
    Guessed,
}

struct Round {
    movie: Option<usize>,
    producer: String,
}

struct Entry {
    seq: u64,
    kind: &'static str,
    at: u64,
    payload: Value,
}

/// A `Map<string, _>`: found by id, walked in the order of insertion.
struct ById<T>(Vec<(String, T)>);

impl<T> Default for ById<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> ById<T> {
    fn get(&self, id: &str) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }
    fn get_mut(&mut self, id: &str) -> Option<&mut T> {
        self.0.iter_mut().find(|(k, _)| k == id).map(|(_, v)| v)
    }
}

fn record(scores: &ById<i64>) -> Value {
    Value::Object(scores.0.iter().map(|(k, v)| (k.clone(), Value::from(*v))).collect::<Map<_, _>>())
}

#[derive(Default)]
struct State {
    rounds: Vec<Round>,
    current_round: i64,
    total_rounds: i64,
    producer_order: Vec<String>,
    phase: Phase,
    producer: String,
    movie: Option<usize>,
    choices: Vec<usize>,
    emoji: Vec<String>,
    guesses: ById<Vec<Guess>>,
    correct: Vec<Guesser>,
    close_count: i64,
    log: Vec<LogEntry>,
    scores: ById<i64>,
    phase_started_at: u64,
    phase_ends_at: u64,
    actions: Vec<Entry>,
    disconnect_timer: Option<TimerId>,
}

pub struct EmojiCinema {
    films: Vec<Film>,
    used: HashSet<String>,
    state: Option<State>,
    started_at: u64,
    action_seq: u64,
    /// The one pending advance: the timer, what it does, and the round and phase it was asked for in.
    pending: Option<(TimerId, Next, i64, Phase)>,
    disconnected: HashSet<String>,
    max_emojis: i64,
    max_guesses: i64,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("emoji-cinema/movies.json")).ok()?;
    let films = serde_json::from_str(&text).ok()?;
    Some(Box::new(EmojiCinema {
        films,
        used: HashSet::new(),
        state: None,
        started_at: 0,
        action_seq: 0,
        pending: None,
        disconnected: HashSet::new(),
        max_emojis: c::EC_MAX_EMOJIS,
        max_guesses: c::EC_MAX_GUESSES_PER_PLAYER,
    }))
}

/// A whole number from 0 up to the last place an emoji can have.
fn place(data: &Value, key: &str) -> Option<usize> {
    let n = data.get(key)?.as_f64()?;
    (n.fract() == 0.0 && n >= 0.0 && n <= (c::EC_MAX_EMOJIS - 1) as f64).then_some(n as usize)
}

fn text<'a>(data: &'a Value, key: &str, most: usize) -> Option<&'a str> {
    let text = data.get(key)?.as_str()?;
    (1..=most).contains(&text.chars().count()).then_some(text)
}

fn active(cx: &Cx, disconnected: &HashSet<String>, id: &str) -> bool {
    cx.env.player(id).is_some_and(|p| p.is_connected) && !disconnected.contains(id)
}

impl EmojiCinema {
    fn act(&mut self, kind: &'static str, payload: Value, at: u64) {
        self.action_seq += 1;
        if let Some(st) = &mut self.state {
            st.actions.push(Entry { seq: self.action_seq, kind, at, payload });
        }
    }

    fn set_phase(&mut self, phase: Phase, seconds: i64, now: u64) {
        if let Some(st) = &mut self.state {
            st.phase = phase;
            st.phase_started_at = now;
            st.phase_ends_at = now + seconds.max(0) as u64 * 1000;
        }
    }

    fn cancel_advance(&mut self, cx: &mut Cx) {
        if let Some((id, ..)) = self.pending.take() {
            cx.cancel(id);
        }
    }

    fn schedule(&mut self, next: Next, seconds: i64, cx: &mut Cx) {
        self.cancel_advance(cx);
        let Some(st) = &self.state else { return };
        let (round, phase) = (st.current_round, st.phase);
        let id = cx.after(seconds.max(0) as u64 * 1000, Tag::new("advance"));
        self.pending = Some((id, next, round, phase));
    }

    fn cancel_disconnect_timer(&mut self, cx: &mut Cx) {
        if let Some(id) = self.state.as_mut().and_then(|st| st.disconnect_timer.take()) {
            cx.cancel(id);
        }
    }

    fn pick_producer(&mut self, index: usize, cx: &Cx) -> Option<String> {
        let disconnected = &self.disconnected;
        let st = self.state.as_mut()?;
        let assigned = st.rounds[index].producer.clone();
        if active(cx, disconnected, &assigned) {
            return Some(assigned);
        }
        let produced: HashSet<&str> = st.rounds[..index].iter().map(|r| r.producer.as_str()).collect();
        let fresh: Vec<&String> = st
            .producer_order
            .iter()
            .filter(|id| active(cx, disconnected, id) && !produced.contains(id.as_str()))
            .collect();
        let later = &st.rounds[index + 1..];
        if let Some(id) = fresh.iter().find(|id| !later.iter().any(|r| r.producer == ***id)) {
            return Some((*id).clone());
        }
        let swap = (index + 1..st.rounds.len()).find(|&i| fresh.iter().any(|id| **id == st.rounds[i].producer));
        if let Some(i) = swap {
            return Some(std::mem::replace(&mut st.rounds[i].producer, assigned));
        }
        st.producer_order.iter().find(|id| active(cx, disconnected, id)).cloned()
    }

    fn next_round(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        let Some(st) = &self.state else { return };
        if st.current_round > 0 && st.phase != Phase::Transition {
            return;
        }
        self.cancel_advance(cx);
        self.cancel_disconnect_timer(cx);
        let Some(st) = &mut self.state else { return };
        st.current_round += 1;
        if st.current_round > st.total_rounds {
            return self.end_game(cx);
        }
        let index = (st.current_round - 1) as usize;
        let Some(producer) = self.pick_producer(index, cx) else {
            return self.end_game(cx);
        };
        let Some(st) = &mut self.state else { return };
        st.rounds[index].producer = producer.clone();
        st.rounds[index].movie = None;
        st.producer = producer.clone();
        st.movie = None;
        st.emoji.clear();
        st.correct.clear();
        st.close_count = 0;
        st.log.clear();
        st.choices.clear();
        st.guesses = ById(
            cx.env.players.iter().filter(|p| p.user_id != producer).map(|p| (p.user_id.clone(), Vec::new())).collect(),
        );
        let (round, total) = (st.current_round, st.total_rounds);
        self.set_phase(Phase::Assignment, c::EC_PRODUCER_ASSIGNMENT_SECONDS, cx.now);
        self.act("round_start", json!({ "round": round, "producerUserId": producer }), cx.now);
        cx.round(round, total);
        let name = cx.env.name(&producer).to_owned();
        cx.game_action(json!({
            "type": "EC_PRODUCER_ASSIGNED",
            "round": round,
            "totalRounds": total,
            "producerUserId": producer,
            "producerUserName": name,
            "duration": c::EC_PRODUCER_ASSIGNMENT_SECONDS,
        }));
        cx.start_phase_timer(c::EC_PRODUCER_ASSIGNMENT_SECONDS);
        self.schedule(Next::Selection, c::EC_PRODUCER_ASSIGNMENT_SECONDS, cx);
    }

    fn choices(&self, cx: &mut Cx) -> Vec<usize> {
        let count = c::EC_MOVIE_CHOICES_COUNT as usize;
        let unused = self.films.iter().enumerate().filter(|(_, f)| !self.used.contains(&f.title));
        let mut pool: Vec<usize> = unused.map(|(i, _)| i).collect();
        if pool.len() < count {
            pool = (0..self.films.len()).collect();
        }
        cx.rng().shuffle(&mut pool);
        pool.truncate(count);
        pool
    }

    fn choice_views(&self) -> Vec<Movie> {
        let choices = self.state.iter().flat_map(|st| &st.choices);
        choices.map(|&i| self.films[i].view(true)).collect()
    }

    fn selection(&mut self, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| st.phase != Phase::Assignment) {
            return;
        }
        let choices = self.choices(cx);
        let Some(st) = &mut self.state else { return };
        st.choices = choices;
        let producer = st.producer.clone();
        self.set_phase(Phase::Selection, c::EC_MOVIE_SELECTION_SECONDS, cx.now);
        let movies = self.choice_views();
        cx.player_action(
            &producer,
            json!({ "type": "EC_MOVIE_CHOICES", "movies": movies, "duration": c::EC_MOVIE_SELECTION_SECONDS }),
        );
        cx.game_action(json!({ "type": "EC_MOVIE_SELECTION_START", "duration": c::EC_MOVIE_SELECTION_SECONDS }));
        cx.start_phase_timer(c::EC_MOVIE_SELECTION_SECONDS);
        self.schedule(Next::AutoSelect, c::EC_MOVIE_SELECTION_SECONDS, cx);
    }

    fn assign(&mut self, film: usize) {
        self.used.insert(self.films[film].title.clone());
        let Some(st) = &mut self.state else { return };
        st.movie = Some(film);
        if let Some(round) = usize::try_from(st.current_round - 1).ok().and_then(|i| st.rounds.get_mut(i)) {
            round.movie = Some(film);
        }
    }

    fn select(&mut self, film: usize, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| st.phase != Phase::Selection) {
            return;
        }
        self.cancel_advance(cx);
        self.assign(film);
        let title = self.films[film].title.clone();
        let Some(st) = &self.state else { return };
        let (round, producer) = (st.current_round, st.producer.clone());
        self.act("movie_selected", json!({ "round": round, "movieTitle": title }), cx.now);
        let assigned = json!({ "type": "EC_MOVIE_ASSIGNED", "movie": self.films[film].view(true) });
        cx.player_action(&producer, &assigned);
        cx.emit(To::Spectators, s2c::GAME_ACTION, &assigned);
        cx.clear_phase_timer();
        self.construction(cx);
    }

    fn titles(&self) -> Vec<&str> {
        self.films.iter().map(|f| f.title.as_str()).collect()
    }

    fn construction(&mut self, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| st.phase != Phase::Selection) {
            return;
        }
        let duration = cx.setting_num("roundDuration", c::EC_ROUND_DURATION_SECONDS);
        self.set_phase(Phase::Construction, duration, cx.now);
        cx.game_action(json!({
            "type": "EC_CONSTRUCTION_START",
            "duration": duration,
            "maxEmojis": self.max_emojis,
            "maxGuesses": self.max_guesses,
            "movieTitles": self.titles(),
        }));
        cx.start_phase_timer(duration);
        self.schedule(Next::Timeout, duration, cx);
    }

    fn end_round(&mut self, why: Why, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| matches!(st.phase, Phase::Results | Phase::Transition))
        {
            return;
        }
        cx.clear_phase_timer();
        self.cancel_advance(cx);
        self.cancel_disconnect_timer(cx);
        if self.state.as_ref().is_some_and(|st| st.movie.is_none()) {
            let first = self.state.as_ref().and_then(|st| st.choices.first().copied());
            let fallback = match first {
                Some(film) => Some(film),
                None => self.choices(cx).first().copied(),
            };
            if let Some(film) = fallback {
                self.assign(film);
            }
        }
        let Some(st) = &mut self.state else { return };
        let no_emojis = st.emoji.is_empty() && why == Why::Timeout;
        let reason = match why {
            _ if no_emojis => "no_emojis",
            Why::Timeout => "timeout",
            Why::Guessed => "guessed",
        };

        // The round's scores: the producer first, then those who got it, by rank.
        let mut round_scores: ById<i64> = ById::default();
        let producer_points = match st.correct.len() as i64 {
            0 => 0,
            n => c::EC_PRODUCER_BASE_POINTS + n * c::EC_PRODUCER_SPEED_BONUS,
        };
        round_scores.0.push((st.producer.clone(), producer_points));
        for guesser in &st.correct {
            let points = match guesser.rank {
                1 => c::EC_FIRST_GUESS_POINTS,
                2 => c::EC_SECOND_GUESS_POINTS,
                _ => c::EC_OTHER_GUESS_POINTS,
            };
            match round_scores.get_mut(&guesser.user_id) {
                Some(score) => *score = points,
                None => round_scores.0.push((guesser.user_id.clone(), points)),
            }
        }
        for (id, points) in &round_scores.0 {
            match st.scores.get_mut(id) {
                Some(score) => *score += points,
                None => st.scores.0.push((id.clone(), *points)),
            }
        }

        self.set_phase(Phase::Results, c::EC_ROUND_RESULTS_SECONDS, cx.now);
        let Some(st) = &self.state else { return };
        let film = st.movie.map(|i| &self.films[i]);
        let guessers: Vec<Value> = st
            .correct
            .iter()
            .map(|g| json!({ "userId": g.user_id, "userName": g.user_name, "rank": g.rank }))
            .collect();
        let entry = json!({
            "round": st.current_round,
            "reason": reason,
            "producerUserId": st.producer,
            "correctGuessers": guessers,
            "correctGuessCount": st.correct.len(),
            "closeGuessCount": st.close_count,
            "movieTitle": film.map_or("", |f| f.title.as_str()),
            "emojiSequence": st.emoji,
            "noEmojis": no_emojis,
        });
        let over = json!({
            "type": "EC_ROUND_OVER",
            "round": st.current_round,
            "reason": reason,
            "noEmojis": no_emojis,
            "movie": film.map(|f| f.view(false)),
            "emojiSequence": st.emoji,
            "correctGuessers": st.correct,
            "closeGuessCount": st.close_count,
            "roundScores": record(&round_scores),
            "scores": record(&st.scores),
            "duration": c::EC_ROUND_RESULTS_SECONDS,
        });
        self.act("round_end", entry, cx.now);
        cx.game_action(over);
        cx.start_phase_timer(c::EC_ROUND_RESULTS_SECONDS);
        self.schedule(Next::Transition, c::EC_ROUND_RESULTS_SECONDS, cx);
    }

    fn transition(&mut self, cx: &mut Cx) {
        if !cx.running() || self.state.as_ref().is_none_or(|st| st.phase != Phase::Results) {
            return;
        }
        self.set_phase(Phase::Transition, c::EC_TRANSITION_SECONDS, cx.now);
        let Some(st) = &self.state else { return };
        cx.game_action(json!({
            "type": "EC_TRANSITION",
            "nextRound": st.current_round + 1,
            "totalRounds": st.total_rounds,
            "duration": c::EC_TRANSITION_SECONDS,
        }));
        self.schedule(Next::Round, c::EC_TRANSITION_SECONDS, cx);
    }

    fn end_game(&mut self, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        self.cancel_disconnect_timer(cx);
        self.pending = None;
        cx.finish();
    }

    // ─── Input ───────────────────────────────────────────────────

    fn select_movie(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let Some(st) = &self.state else { return };
        if st.phase != Phase::Selection || user != st.producer {
            return;
        }
        let Some(title) = text(data, "movieTitle", 300) else { return };
        match st.choices.iter().copied().find(|&i| self.films[i].title == title) {
            Some(film) => self.select(film, cx),
            None => cx.player_action(user, json!({ "type": "EC_MOVIE_REJECTED", "reason": "invalid_choice" })),
        }
    }

    fn edit_emoji(&mut self, user: &str, action: &str, data: &Value, cx: &mut Cx) {
        let now = cx.now;
        let max = self.max_emojis;
        let Some(st) = &mut self.state else { return };
        if st.phase != Phase::Construction || user != st.producer {
            return;
        }
        let refuse = |st: &State, reason: &str, cx: &mut Cx| {
            cx.player_action(user, json!({ "type": "EC_EMOJI_REJECTED", "emojiSequence": st.emoji, "reason": reason }));
        };
        let (kind, entry) = match action {
            "ADD_EMOJI" => {
                let emoji = text(data, "emoji", 10);
                let (Some(emoji), Some(at)) = (emoji, place(data, "position")) else {
                    return refuse(st, "invalid_input", cx);
                };
                if !matcher::is_emoji(emoji) {
                    return refuse(st, "invalid_emoji", cx);
                }
                if st.emoji.len() as i64 >= max {
                    return refuse(st, "max_emojis", cx);
                }
                let at = at.min(st.emoji.len());
                st.emoji.insert(at, emoji.to_owned());
                ("add_emoji", json!({ "userId": user, "emoji": emoji, "position": at }))
            }
            "REMOVE_EMOJI" => {
                let Some(at) = place(data, "position") else { return refuse(st, "invalid_input", cx) };
                if at >= st.emoji.len() {
                    return refuse(st, "invalid_position", cx);
                }
                st.emoji.remove(at);
                ("remove_emoji", json!({ "userId": user, "position": at }))
            }
            _ => {
                let (Some(from), Some(to)) = (place(data, "fromIndex"), place(data, "toIndex")) else {
                    return refuse(st, "invalid_input", cx);
                };
                if from >= st.emoji.len() || to >= st.emoji.len() {
                    return refuse(st, "invalid_position", cx);
                }
                let emoji = st.emoji.remove(from);
                st.emoji.insert(to, emoji);
                ("reorder_emoji", json!({ "userId": user, "fromIndex": from, "toIndex": to }))
            }
        };
        let sequence = st.emoji.clone();
        self.act(kind, entry, now);
        cx.game_action(json!({ "type": "EC_EMOJI_UPDATED", "emojiSequence": sequence }));
    }

    fn submit_guess(&mut self, user: &str, data: &Value, cx: &mut Cx) {
        let now = cx.now;
        let max = self.max_guesses;
        let Some(st) = &mut self.state else { return };
        if st.phase != Phase::Construction || user == st.producer {
            return;
        }
        let reject = |reason: &str, cx: &mut Cx| {
            cx.player_action(user, json!({ "type": "EC_GUESS_REJECTED", "reason": reason }));
        };
        let Some(guess) = text(data, "guess", c::EC_MAX_GUESS_LENGTH as usize) else {
            return reject("invalid_input", cx);
        };
        let guess = js_trim(guess).to_owned();
        let Some(mine) = st.guesses.get_mut(user) else { return };
        if mine.len() as i64 >= max {
            return reject("max_guesses", cx);
        }
        if st.correct.iter().any(|g| g.user_id == user) {
            return reject("already_correct", cx);
        }
        let Some(film) = st.movie else { return };
        let verdict = matcher::classify(&guess, &self.films[film]);
        mine.push(Guess { text: guess.clone(), result: verdict.word().into(), timestamp: now });
        let count = mine.len();
        let round = st.current_round;
        self.act(
            "submit_guess",
            json!({ "userId": user, "guess": guess, "result": verdict.word(), "round": round }),
            now,
        );
        cx.player_action(
            user,
            json!({ "type": "EC_GUESS_RESULT", "guess": guess, "result": verdict.word(), "guessCount": count, "maxGuesses": max }),
        );

        let name = cx.env.name(user).to_owned();
        let right = verdict == Verdict::Correct;
        let entry = LogEntry {
            user_id: user.to_owned(),
            user_name: name.clone(),
            guess_text: (!right).then(|| guess.clone()),
            is_correct: right,
            timestamp: now,
        };
        let mut said = serde_json::to_value(&entry).unwrap_or_default();
        said["type"] = json!("EC_GUESS_LOG_ENTRY");
        let Some(st) = &mut self.state else { return };
        st.log.push(entry);
        cx.game_action(said);

        if right {
            let rank = st.correct.len() as u32 + 1;
            st.correct.push(Guesser {
                user_id: user.to_owned(),
                user_name: name.clone(),
                guess_text: Some(guess),
                timestamp: Some(now),
                rank,
            });
            let all: Vec<Value> = st
                .correct
                .iter()
                .map(|g| json!({ "userId": g.user_id, "userName": g.user_name, "rank": g.rank }))
                .collect();
            cx.game_action(json!({
                "type": "EC_CORRECT_GUESS",
                "userId": user,
                "userName": name,
                "rank": rank,
                "correctGuessers": all,
            }));
        } else if verdict == Verdict::Close {
            st.close_count += 1;
            cx.game_action(json!({ "type": "EC_CLOSE_GUESS", "userId": user, "closeGuessCount": st.close_count }));
        }
        let total: usize = st.guesses.0.iter().map(|(_, g)| g.len()).sum();
        cx.game_action(json!({ "type": "EC_GUESS_COUNT", "totalGuesses": total, "correctGuesses": st.correct.len() }));
        if right && self.all_guessed(cx) {
            self.end_round(Why::Guessed, cx);
        }
    }

    /// Every connected member of the audience has it.
    fn all_guessed(&self, cx: &Cx) -> bool {
        let Some(st) = &self.state else { return false };
        st.guesses.0.iter().all(|(id, _)| {
            *id == st.producer || !active(cx, &self.disconnected, id) || st.correct.iter().any(|g| g.user_id == *id)
        })
    }

    // ─── Results ─────────────────────────────────────────────────

    fn rankings(&self, st: &State, cx: &Cx) -> Vec<Ranking> {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: st.scores.get(&p.user_id).copied().unwrap_or(0) as f64,
                rank: 0,
                deltas: Default::default(),
            })
            .collect();
        rankings.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut rank = 1;
        for i in 0..rankings.len() {
            if i > 0 && rankings[i].score < rankings[i - 1].score {
                rank = i as u32 + 1;
            }
            rankings[i].rank = rank;
        }
        rankings
    }

    fn awards(&self, st: &State, cx: &Cx) -> Vec<Award> {
        #[derive(Default)]
        struct Stats {
            correct: i64,
            produced: i64,
            guessers: i64,
            close: i64,
            fastest: Option<u64>,
        }
        let mut stats: ById<Stats> =
            ById(cx.env.players.iter().map(|p| (p.user_id.clone(), Stats::default())).collect());
        for entry in &st.actions {
            if entry.kind == "submit_guess" {
                let Some(s) = entry.payload["userId"].as_str().and_then(|id| stats.get_mut(id)) else { continue };
                match entry.payload["result"].as_str() {
                    Some("correct") => {
                        s.correct += 1;
                        if s.fastest.is_none_or(|at| entry.at < at) {
                            s.fastest = Some(entry.at);
                        }
                    }
                    Some("close") => s.close += 1,
                    _ => {}
                }
            }
            if entry.kind == "round_end" {
                let index = entry.payload["round"].as_i64().unwrap_or(0) - 1;
                let round = usize::try_from(index).ok().and_then(|i| st.rounds.get(i));
                if let Some(s) = round.and_then(|r| stats.get_mut(&r.producer)) {
                    s.produced += 1;
                    s.guessers += entry.payload["correctGuessCount"].as_i64().unwrap_or(0);
                }
            }
        }
        let top = |value: fn(&Stats) -> i64| {
            let mut best: Option<(&String, i64)> = None;
            for (id, s) in &stats.0 {
                let v = value(s);
                if v > best.map_or(-1, |b| b.1) {
                    best = Some((id, v));
                }
            }
            best.filter(|b| b.1 > 0)
        };
        let s = |n: i64| if n == 1 { "" } else { "s" };
        let award = |id: &str, title: &str, description: String, icon: &str| Award {
            user_id: id.to_owned(),
            title: title.to_owned(),
            description,
            icon: icon.to_owned(),
        };
        let mut awards = Vec::new();
        if let Some((id, n)) = top(|s| s.correct) {
            awards.push(award(id, "Movie Buff", format!("Guessed {n} movie{} correctly", s(n)), "clapperboard"));
        }
        if let Some((id, n)) = top(|s| s.guessers) {
            let es = if n == 1 { "" } else { "es" };
            awards.push(award(id, "Emoji Picasso", format!("Inspired {n} correct guess{es} as Producer"), "palette"));
        }
        let stumper = stats.0.iter().filter(|(_, s)| s.produced > 0).min_by_key(|(_, s)| s.guessers);
        if let Some((id, stat)) = stumper {
            let n = stat.guessers;
            awards.push(award(id, "Stumper", format!("Only {n} player{} guessed their movie", s(n)), "lock"));
        }
        let speed = stats.0.iter().filter_map(|(id, s)| Some((id, s.fastest?))).min_by_key(|x| x.1);
        if let Some((id, _)) = speed {
            awards.push(award(id, "Speed Guesser", "Fastest correct guess in the game".into(), "zap"));
        }
        if let Some((id, n)) = top(|s| s.close) {
            let es = if n == 1 { "" } else { "es" };
            awards.push(award(id, "Close but No Cigar", format!("Had {n} close guess{es}"), "flame"));
        }
        awards
    }

    fn base(&self, st: &State, cx: &Cx) -> Value {
        json!({
            "phase": st.phase.word(),
            "currentRound": st.current_round,
            "totalRounds": st.total_rounds,
            "producerUserId": st.producer,
            "producerUserName": cx.env.name(&st.producer),
            "emojiSequence": st.emoji,
            "scores": record(&st.scores),
            "phaseStartedAt": st.phase_started_at,
            "phaseEndsAt": st.phase_ends_at,
            "maxEmojis": self.max_emojis,
            "maxGuesses": self.max_guesses,
        })
    }
}

fn total_guesses(st: &State) -> usize {
    st.guesses.0.iter().map(|(_, g)| g.len()).sum()
}

impl Minigame for EmojiCinema {
    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::SharedPrivileged
    }

    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.max_emojis = cx.setting_num("maxEmojis", c::EC_MAX_EMOJIS);
        let old = cx.setting_num("maxGuesses", c::EC_MAX_GUESSES_PER_PLAYER);
        self.max_guesses = cx.setting_num("maxGuessesPerPlayer", old);
        let ids: Vec<String> = cx.env.players.iter().map(|p| p.user_id.clone()).collect();
        self.disconnected.extend(cx.env.players.iter().filter(|p| !p.is_connected).map(|p| p.user_id.clone()));
        let mut order = ids.clone();
        cx.rng().shuffle(&mut order);
        let total = (ids.len() as i64).min(cx.setting_num("maxRounds", c::EC_MAX_ROUNDS));
        let rounds = order.iter().take(total.max(0) as usize);
        self.state = Some(State {
            rounds: rounds.map(|id| Round { movie: None, producer: id.clone() }).collect(),
            total_rounds: total,
            producer_order: order,
            scores: ById(ids.iter().map(|id| (id.clone(), 0)).collect()),
            phase_started_at: cx.now,
            phase_ends_at: cx.now,
            ..State::default()
        });
        self.act("game_start", json!({ "totalRounds": total, "playerCount": ids.len() }), cx.now);
        self.next_round(cx);
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        match tag.kind {
            "advance" => {
                let Some((_, next, round, phase)) = self.pending.take() else { return };
                let same = self.state.as_ref().is_some_and(|st| st.current_round == round && st.phase == phase);
                if !cx.running() || !same {
                    return;
                }
                match next {
                    Next::Selection => self.selection(cx),
                    Next::AutoSelect => {
                        if let Some(film) = self.state.as_ref().and_then(|st| st.choices.first().copied()) {
                            self.select(film, cx);
                        }
                    }
                    Next::Timeout => self.end_round(Why::Timeout, cx),
                    Next::Transition => self.transition(cx),
                    Next::Round => self.next_round(cx),
                }
            }
            "producer_gone" => {
                let Some(st) = &mut self.state else { return };
                st.disconnect_timer = None;
                if !cx.running()
                    || st.current_round != tag.n
                    || st.producer != tag.who
                    || matches!(st.phase, Phase::Results | Phase::Transition)
                {
                    return;
                }
                self.end_round(Why::Timeout, cx);
            }
            _ => {}
        }
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "SELECT_MOVIE" => self.select_movie(user_id, data, cx),
            "ADD_EMOJI" | "REMOVE_EMOJI" | "REORDER_EMOJI" => self.edit_emoji(user_id, action, data, cx),
            "SUBMIT_GUESS" => self.submit_guess(user_id, data, cx),
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let Some(st) = &self.state else { return json!({}) };
        let mut base = self.base(st, cx);
        let film = st.movie.map(|i| &self.films[i]);
        if user_id == st.producer {
            base["role"] = json!("producer");
            if let Some(film) = film {
                base["movie"] = json!(film.view(true));
            }
            if st.phase == Phase::Selection {
                base["movieChoices"] = json!(self.choice_views());
            }
            base["correctGuessers"] = json!(st.correct);
            base["closeGuessCount"] = json!(st.close_count);
            base["totalGuesses"] = json!(total_guesses(st));
            base["guessLog"] = json!(st.log);
            return base;
        }
        // What the right ones typed could be the title.
        let safe: Vec<Guesser> = st.correct.iter().map(|g| Guesser { guess_text: None, ..g.clone() }).collect();
        base["role"] = json!("audience");
        base["myGuesses"] = json!(st.guesses.get(user_id).map_or(&[][..], Vec::as_slice));
        base["correctGuessers"] = json!(safe);
        base["closeGuessCount"] = json!(st.close_count);
        base["movieTitles"] = json!(self.titles());
        base["guessLog"] = json!(st.log);
        if let Some(film) = film.filter(|_| matches!(st.phase, Phase::Results | Phase::Transition)) {
            base["movie"] = json!(film.view(false));
        }
        base
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let Some(st) = &self.state else { return json!({}) };
        let mut base = self.base(st, cx);
        if let Some(i) = st.movie {
            base["movie"] = json!(self.films[i].view(true));
        }
        let all: Map<String, Value> = st.guesses.0.iter().map(|(id, g)| (id.clone(), json!(g))).collect();
        base["allGuesses"] = Value::Object(all);
        base["correctGuessers"] = json!(st.correct);
        base["closeGuessCount"] = json!(st.close_count);
        base["totalGuesses"] = json!(total_guesses(st));
        base["guessLog"] = json!(st.log);
        base
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, user_id: &str, cx: &mut Cx) {
        if self.state.is_none() {
            return;
        }
        self.disconnected.insert(user_id.to_owned());
        if !cx.running() {
            return;
        }
        let Some(st) = &mut self.state else { return };
        let on = matches!(st.phase, Phase::Assignment | Phase::Selection | Phase::Construction);
        if user_id == st.producer && on && st.disconnect_timer.is_none() {
            let wait = cx.setting_num("producerDisconnectWait", c::EC_PRODUCER_DISCONNECT_WAIT_SECONDS);
            let tag = Tag { kind: "producer_gone", n: st.current_round, who: user_id.to_owned() };
            st.disconnect_timer = Some(cx.after(wait.max(0) as u64 * 1000, tag));
            return;
        }
        if st.phase == Phase::Construction && user_id != st.producer && !st.correct.is_empty() && self.all_guessed(cx) {
            self.end_round(Why::Guessed, cx);
        }
    }

    fn player_reconnect(&mut self, user_id: &str, cx: &mut Cx) {
        self.disconnected.remove(user_id);
        if self.state.as_ref().is_some_and(|st| st.producer == user_id) {
            self.cancel_disconnect_timer(cx);
        }
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let Some(st) = &self.state else { return Results::default() };
        let played = st.current_round.min(st.total_rounds);
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let actions: Vec<Value> = st
            .actions
            .iter()
            .map(|a| json!({ "seq": a.seq, "type": a.kind, "timestamp": a.at, "payload": a.payload }))
            .collect();
        let log = json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "totalRounds": st.total_rounds,
            "roundsPlayed": played,
            "playerCount": cx.env.players.len(),
            "players": players,
            "producerOrder": st.producer_order,
            "actions": actions,
            "finalScores": record(&st.scores),
        });
        Results {
            rankings: self.rankings(st, cx),
            awards: self.awards(st, cx),
            game_specific_data: json!({ "totalRounds": st.total_rounds, "roundsPlayed": played, "gameLog": log }),
            duration: (cx.now - self.started_at) as f64,
        }
    }
}
