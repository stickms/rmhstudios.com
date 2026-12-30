//! `server/rmhbox/minigames/minimalist-masterpiece/handler.ts`.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use rmhbox_rules::constants::*;
use rmhbox_rules::games::minimalist_masterpiece::{
    Drawing, MAX_STROKES_LIMIT, Point, Prompt, Ranking as MmRanking, Score, Stroke, is_hex_color, settle,
};
use rmhbox_rules::s2c;
use rmhbox_rules::types::{Award, Ranking, SpectatorMode};
use serde_json::{Map, Value, json};

use crate::game::{Cx, Minigame, Results, Tag, TimerId, To};

thread_local! {
    static SEQUENTIAL: Cell<Option<u32>> = const { Cell::new(None) };
}

/// For the comparison with the TypeScript, on this thread: drawing ids count up from `drawing-1` in each game.
pub fn sequential_ids() {
    SEQUENTIAL.set(Some(0));
}

/// `crypto.randomUUID()`. It must not be guessable from the game's own draws: the gallery is anonymous.
fn uuid() -> String {
    if let Some(n) = SEQUENTIAL.get() {
        SEQUENTIAL.set(Some(n + 1));
        return format!("drawing-{}", n + 1);
    }
    let mut bytes = [0u8; 16];
    let read =
        std::fs::File::open("/dev/urandom").and_then(|mut file| std::io::Read::read_exact(&mut file, &mut bytes));
    if read.is_err() {
        // Keyed by the system's randomness too.
        use std::hash::{BuildHasher, Hasher};
        for half in bytes.chunks_mut(8) {
            let word = std::collections::hash_map::RandomState::new().build_hasher().finish();
            half.copy_from_slice(&word.to_le_bytes());
        }
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    PromptReveal,
    Drawing,
    Gallery,
    Auction,
    Results,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::PromptReveal => "PROMPT_REVEAL",
            Phase::Drawing => "DRAWING",
            Phase::Gallery => "GALLERY",
            Phase::Auction => "AUCTION",
            Phase::Results => "RESULTS",
        }
    }
}

struct Winner {
    id: String,
    name: String,
    paid: f64,
    penalty: f64,
}

/// One participant of a round and their painting.
struct Seat {
    user_id: String,
    drawing_id: String,
    strokes: Vec<Stroke>,
    background: String,
    submitted_at: Option<u64>,
    /// In the order the bidders first bid.
    bids: Vec<(String, f64)>,
    total: f64,
    market_value: f64,
    winner: Option<Winner>,
}

struct Game {
    pool: Vec<Prompt>,
    used: HashSet<String>,
    prompt: Prompt,
    phase: Phase,
    round: i64,
    total_rounds: i64,
    seats: Vec<Seat>,
    currencies: BTreeMap<String, f64>,
    bids_submitted: HashSet<String>,
    drawings_submitted: HashSet<String>,
    cumulative: BTreeMap<String, f64>,
    /// Indices into `seats`, in the round's shuffled, anonymous order.
    gallery_order: Vec<usize>,
    has_rankings: bool,
    drawing_started_at: u64,
    phase_started_at: u64,
    phase_ends_at: u64,
    action_log: Vec<Value>,
    started_at: u64,
    timeout: Option<TimerId>,
}

pub fn create(data: &Path) -> Option<Box<dyn Minigame>> {
    let text = std::fs::read_to_string(data.join("minimalist-masterpiece/prompts.json")).ok()?;
    let pool: Vec<Prompt> = serde_json::from_str(&text).ok()?;
    if pool.is_empty() {
        return None;
    }
    if SEQUENTIAL.get().is_some() {
        sequential_ids();
    }
    Some(Box::new(Game {
        pool,
        used: HashSet::new(),
        prompt: Prompt::default(),
        phase: Phase::PromptReveal,
        round: 0,
        total_rounds: 0,
        seats: Vec::new(),
        currencies: BTreeMap::new(),
        bids_submitted: HashSet::new(),
        drawings_submitted: HashSet::new(),
        cumulative: BTreeMap::new(),
        gallery_order: Vec::new(),
        has_rankings: false,
        drawing_started_at: 0,
        phase_started_at: 0,
        phase_ends_at: 0,
        action_log: Vec::new(),
        started_at: 0,
        timeout: None,
    }))
}

/// A host's number setting.
fn setting(cx: &Cx, key: &str, fallback: i64) -> f64 {
    cx.env.game_settings.get(key).and_then(rmhbox_rules::types::Value::as_num).unwrap_or(fallback as f64)
}

fn secs(seconds: f64) -> u64 {
    (seconds * 1000.0).max(0.0) as u64
}

fn action_to(cx: &mut Cx, to: To, data: Value) {
    cx.emit(to, s2c::GAME_ACTION, data);
}

/// `StrokeSchema`.
fn parse_stroke(value: &Value) -> Option<Stroke> {
    let object = value.as_object()?;
    let id = object.get("id")?.as_str()?;
    if !(1..=36).contains(&id.encode_utf16().count()) {
        return None;
    }
    let points = object.get("points")?.as_array()?;
    if !(MM_MIN_POINTS_PER_STROKE as usize..=MM_MAX_POINTS_PER_STROKE as usize).contains(&points.len()) {
        return None;
    }
    let within = |v: &Value, max: f64| v.as_f64().filter(|n| *n >= 0.0 && *n <= max);
    let points = points
        .iter()
        .map(|point| {
            let point = point.as_object()?;
            Some(Point {
                x: within(point.get("x")?, MM_CANVAS_SIZE as f64)?,
                y: within(point.get("y")?, MM_CANVAS_SIZE as f64)?,
                pressure: within(point.get("pressure")?, 1.0)?,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let color = object.get("color")?.as_str().filter(|c| is_hex_color(c))?;
    let width = object.get("width")?.as_f64().filter(|w| *w > 0.0)?;
    let timestamp = object.get("timestamp")?.as_f64()?;
    Some(Stroke { id: id.to_owned(), points, color: color.to_owned(), width, timestamp })
}

/// `SubmitDrawingSchema`: the strokes and the background.
fn parse_drawing(data: &Value) -> Option<(Vec<Stroke>, String)> {
    let object = data.as_object()?;
    let strokes = object.get("strokes")?.as_array()?;
    if strokes.len() > MAX_STROKES_LIMIT {
        return None;
    }
    let strokes = strokes.iter().map(parse_stroke).collect::<Option<Vec<_>>>()?;
    let background = match object.get("backgroundColor") {
        None => "#ffffff".to_owned(),
        Some(color) => color.as_str().filter(|c| is_hex_color(c))?.to_owned(),
    };
    Some((strokes, background))
}

/// `PlaceBidSchema`.
fn parse_bid(data: &Value) -> Option<(String, f64)> {
    let object = data.as_object()?;
    let id = object.get("drawingId")?.as_str()?;
    if !(1..=36).contains(&id.encode_utf16().count()) {
        return None;
    }
    let amount = object.get("amount")?.as_f64()?;
    let whole = amount.fract() == 0.0 && (0.0..=9_007_199_254_740_991.0).contains(&amount);
    whole.then(|| (id.to_owned(), amount))
}

impl Game {
    fn log(&mut self, cx: &Cx, kind: &str, payload: Value) {
        let seq = self.action_log.len() + 1;
        self.action_log.push(json!({ "seq": seq, "type": kind, "timestamp": cx.now, "payload": payload }));
    }

    fn pick_prompt(&mut self, cx: &mut Cx) -> Prompt {
        let available: Vec<&Prompt> = self.pool.iter().filter(|p| !self.used.contains(&p.text)).collect();
        let selection = if available.is_empty() { self.pool.iter().collect() } else { available };
        selection[cx.rng().index(selection.len())].clone()
    }

    fn start_round(&mut self, cx: &mut Cx, prompt: Option<Prompt>) {
        if !cx.running() || (self.round > 0 && self.phase != Phase::Results) {
            return;
        }
        self.round += 1;
        let prompt = match prompt {
            Some(prompt) => prompt,
            None => {
                let prompt = self.pick_prompt(cx);
                self.used.insert(prompt.text.clone());
                prompt
            }
        };
        self.prompt = prompt;

        let starting = setting(cx, "startingCurrency", MM_STARTING_CURRENCY);
        self.currencies.clear();
        self.seats = cx
            .env
            .players
            .iter()
            .map(|p| Seat {
                user_id: p.user_id.clone(),
                drawing_id: uuid(),
                strokes: Vec::new(),
                background: "#ffffff".to_owned(),
                submitted_at: None,
                bids: Vec::new(),
                total: 0.0,
                market_value: 0.0,
                winner: None,
            })
            .collect();
        for seat in &self.seats {
            self.currencies.insert(seat.user_id.clone(), starting);
        }
        self.has_rankings = false;
        self.bids_submitted.clear();
        self.drawings_submitted.clear();
        self.gallery_order = (0..self.seats.len()).collect();
        cx.rng().shuffle(&mut self.gallery_order);

        self.phase = Phase::PromptReveal;
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + secs(MM_PROMPT_REVEAL_SECONDS as f64);
        self.log(cx, "round_start", json!({ "round": self.round, "promptText": self.prompt.text }));

        let max_strokes = setting(cx, "maxStrokes", MM_MAX_STROKES);
        cx.game_action(json!({
            "type": "MM_PROMPT",
            "prompt": self.prompt,
            "maxStrokes": max_strokes,
            "colorPalette": MM_COLOR_PALETTE,
            "round": self.round,
            "totalRounds": self.total_rounds,
            "duration": MM_PROMPT_REVEAL_SECONDS,
        }));
        cx.start_phase_timer(MM_PROMPT_REVEAL_SECONDS);
        self.schedule(cx, "drawing", MM_PROMPT_REVEAL_SECONDS as f64);
    }

    fn schedule(&mut self, cx: &mut Cx, kind: &'static str, seconds: f64) {
        self.clear_timeout(cx);
        self.timeout = Some(cx.after(secs(seconds), Tag::n(kind, self.round)));
    }

    fn clear_timeout(&mut self, cx: &mut Cx) {
        if let Some(id) = self.timeout.take() {
            cx.cancel(id);
        }
    }

    fn set_phase(&mut self, cx: &Cx, phase: Phase, seconds: f64) {
        self.phase = phase;
        self.phase_started_at = cx.now;
        self.phase_ends_at = cx.now + secs(seconds);
    }

    fn connected(cx: &Cx, user_id: &str) -> bool {
        cx.env.player(user_id).is_some_and(|p| p.is_connected)
    }

    fn submit_status(&self, cx: &Cx, submitted: &HashSet<String>) -> (usize, usize) {
        let connected: Vec<&Seat> = self.seats.iter().filter(|s| Self::connected(cx, &s.user_id)).collect();
        (connected.iter().filter(|s| submitted.contains(&s.user_id)).count(), connected.len())
    }

    fn drawing_status(&self, cx: &Cx) -> Value {
        let (submitted, total) = self.submit_status(cx, &self.drawings_submitted);
        json!({ "submitted": submitted, "total": total })
    }

    fn bid_status(&self, cx: &Cx) -> Value {
        let (submitted, total) = self.submit_status(cx, &self.bids_submitted);
        json!({ "submitted": submitted, "total": total })
    }

    fn broadcast_status(&self, cx: &mut Cx, kind: &str, status: Value) {
        let mut data = Map::new();
        data.insert("type".into(), kind.into());
        if let Value::Object(status) = status {
            data.extend(status);
        }
        cx.game_action(Value::Object(data));
    }

    fn maybe_end_drawing(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Drawing {
            return;
        }
        let (submitted, total) = self.submit_status(cx, &self.drawings_submitted);
        if total > 0 && submitted >= total {
            self.end_drawing(cx);
        }
    }

    fn maybe_end_auction(&mut self, cx: &mut Cx) {
        if self.phase != Phase::Auction {
            return;
        }
        let (submitted, total) = self.submit_status(cx, &self.bids_submitted);
        if total > 0 && submitted >= total {
            self.end_auction(cx);
        }
    }

    fn start_drawing(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::PromptReveal {
            return;
        }
        let duration = setting(cx, "drawingDuration", MM_DRAWING_DURATION_SECONDS);
        let max_strokes = setting(cx, "maxStrokes", MM_MAX_STROKES);
        self.set_phase(cx, Phase::Drawing, duration);
        self.drawing_started_at = self.phase_started_at;
        cx.game_action(json!({
            "type": "MM_DRAWING_START",
            "duration": duration,
            "maxStrokes": max_strokes,
            "colorPalette": MM_COLOR_PALETTE,
        }));
        cx.start_phase_timer(duration as i64);
        self.schedule(cx, "drawing_end", duration);
    }

    fn end_drawing(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Drawing {
            return;
        }
        self.clear_timeout(cx);
        cx.clear_phase_timer();
        let mut auto = Vec::new();
        for seat in &mut self.seats {
            if seat.submitted_at.is_none() {
                seat.submitted_at = Some(cx.now);
                auto.push(json!({
                    "userId": seat.user_id,
                    "drawingId": seat.drawing_id,
                    "strokeCount": seat.strokes.len(),
                }));
            }
        }
        for payload in auto {
            self.log(cx, "auto_submit_drawing", payload);
        }
        self.start_gallery(cx);
    }

    fn gallery(&self) -> Vec<Drawing> {
        self.gallery_order
            .iter()
            .filter_map(|&i| self.seats.get(i))
            .enumerate()
            .map(|(i, seat)| Drawing {
                drawing_id: seat.drawing_id.clone(),
                label: format!("Artist {}", i + 1),
                strokes: seat.strokes.clone(),
                background_color: seat.background.clone(),
                ..Drawing::default()
            })
            .collect()
    }

    fn seat_of_drawing(&self, drawing_id: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.drawing_id == drawing_id)
    }

    fn seat_of(&self, user_id: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.user_id == user_id)
    }

    fn auction_for(&self, user_id: &str) -> Vec<Drawing> {
        let mut gallery = self.gallery();
        for drawing in &mut gallery {
            let Some(seat) = self.seat_of_drawing(&drawing.drawing_id).map(|i| &self.seats[i]) else {
                continue;
            };
            drawing.current_bid_total = Some(seat.total);
            drawing.my_bid_amount = Some(seat.bids.iter().find(|b| b.0 == user_id).map_or(0.0, |b| b.1));
            drawing.is_mine = Some(seat.user_id == user_id);
        }
        gallery
    }

    fn start_gallery(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Drawing {
            return;
        }
        self.set_phase(cx, Phase::Gallery, MM_GALLERY_DURATION_SECONDS as f64);
        cx.game_action(json!({
            "type": "MM_GALLERY_START",
            "duration": MM_GALLERY_DURATION_SECONDS,
            "drawings": self.gallery(),
        }));
        cx.start_phase_timer(MM_GALLERY_DURATION_SECONDS);
        self.schedule(cx, "auction", MM_GALLERY_DURATION_SECONDS as f64);
    }

    fn start_auction(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Gallery {
            return;
        }
        let duration = setting(cx, "auctionDuration", MM_AUCTION_DURATION_SECONDS);
        self.set_phase(cx, Phase::Auction, duration);
        let increment = setting(cx, "bidIncrement", MM_BID_INCREMENT);
        for player in &cx.env.players {
            let data = json!({
                "type": "MM_AUCTION_START",
                "duration": duration,
                "drawings": self.auction_for(&player.user_id),
                "currency": self.currencies.get(&player.user_id).copied().unwrap_or(0.0),
                "bidIncrement": increment,
            });
            action_to(cx, To::Player(player.user_id.clone()), data);
        }
        let mut drawings = self.gallery();
        for drawing in &mut drawings {
            drawing.current_bid_total =
                Some(self.seat_of_drawing(&drawing.drawing_id).map_or(0.0, |i| self.seats[i].total));
            drawing.my_bid_amount = Some(0.0);
            drawing.is_mine = Some(false);
        }
        let data = json!({
            "type": "MM_AUCTION_START",
            "duration": duration,
            "drawings": drawings,
            "currency": 0,
            "bidIncrement": increment,
        });
        action_to(cx, To::Spectators, data);
        cx.start_phase_timer(duration as i64);
        self.schedule(cx, "auction_end", duration);
    }

    fn end_auction(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Auction {
            return;
        }
        self.clear_timeout(cx);
        cx.clear_phase_timer();
        let mut won = Vec::new();
        for seat in &mut self.seats {
            let Some((winner, paid, value, penalty)) = settle(&seat.bids) else {
                seat.market_value = 0.0;
                continue;
            };
            seat.market_value = value;
            let winner = Winner { id: winner.to_owned(), name: cx.env.name(winner).to_owned(), paid, penalty };
            won.push(json!({
                "drawingId": seat.drawing_id,
                "winnerId": winner.id,
                "amountPaid": paid,
                "marketValue": value,
                "overbidPenalty": penalty,
            }));
            seat.winner = Some(winner);
        }
        for payload in won {
            self.log(cx, "auction_winner", payload);
        }
        self.start_results(cx);
    }

    fn rankings(&self, cx: &Cx) -> Vec<MmRanking> {
        let mut seats: Vec<&Seat> = self.seats.iter().collect();
        seats.sort_by(|a, b| b.market_value.total_cmp(&a.market_value));
        let mut rank = 1;
        let mut out = Vec::new();
        for (i, seat) in seats.iter().enumerate() {
            if i > 0 && seat.market_value < seats[i - 1].market_value {
                rank = i as u32 + 1;
            }
            out.push(MmRanking {
                drawing_id: seat.drawing_id.clone(),
                artist_user_id: seat.user_id.clone(),
                artist_user_name: cx.env.name(&seat.user_id).to_owned(),
                market_value: seat.market_value,
                rank,
                points: seat.market_value,
                strokes: seat.strokes.clone(),
                background_color: seat.background.clone(),
                winner_id: seat.winner.as_ref().map(|w| w.id.clone()),
                winner_name: seat.winner.as_ref().map(|w| w.name.clone()),
                winner_paid: seat.winner.as_ref().map(|w| w.paid),
            });
        }
        out
    }

    fn scores(&self, cx: &Cx) -> Vec<Score> {
        cx.env
            .players
            .iter()
            .map(|player| {
                let painted = self.seat_of(&player.user_id).map_or(0.0, |s| s.market_value);
                let (mut owned, mut penalty) = (0.0, 0.0);
                for seat in &self.seats {
                    if let Some(winner) = seat.winner.as_ref().filter(|w| w.id == player.user_id) {
                        owned += seat.market_value;
                        penalty += winner.penalty;
                    }
                }
                Score {
                    user_id: player.user_id.clone(),
                    user_name: player.user_name.clone(),
                    painted_value: painted,
                    owned_value: owned,
                    overbid_penalty: penalty,
                    total_score: painted + owned - penalty,
                }
            })
            .collect()
    }

    fn rankings_value(&self, cx: &Cx) -> Value {
        if self.has_rankings { json!(self.rankings(cx)) } else { Value::Null }
    }

    fn start_results(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Auction {
            return;
        }
        self.set_phase(cx, Phase::Results, MM_RESULTS_DURATION_SECONDS as f64);
        let rankings = self.rankings(cx);
        self.has_rankings = !rankings.is_empty();
        let scores = self.scores(cx);
        for score in &scores {
            *self.cumulative.entry(score.user_id.clone()).or_insert(0.0) += score.total_score;
        }
        let ranked: Vec<Value> = rankings
            .iter()
            .map(|r| {
                let penalty = r.winner_id.as_ref().map_or(0.0, |_| {
                    let winner = self.seat_of_drawing(&r.drawing_id).and_then(|i| self.seats[i].winner.as_ref());
                    winner.map_or(0.0, |w| w.penalty)
                });
                let mut entry = json!({
                    "artistUserId": r.artist_user_id,
                    "artistUserName": r.artist_user_name,
                    "marketValue": r.market_value,
                    "rank": r.rank,
                    "points": r.points,
                    "overbidPenalty": penalty,
                });
                if let (Some(entry), Some(id)) = (entry.as_object_mut(), &r.winner_id) {
                    entry.insert("winnerId".into(), json!(id));
                    entry.insert("winnerName".into(), json!(r.winner_name));
                    entry.insert("winnerPaid".into(), json!(r.winner_paid));
                }
                entry
            })
            .collect();
        let drawings: Vec<Value> = rankings
            .iter()
            .map(|r| {
                json!({
                    "drawingId": r.drawing_id,
                    "artistUserId": r.artist_user_id,
                    "artistUserName": r.artist_user_name,
                    "strokes": r.strokes,
                    "backgroundColor": r.background_color,
                })
            })
            .collect();
        let payload = json!({
            "round": self.round,
            "promptText": self.prompt.text,
            "rankings": ranked,
            "scoreBreakdowns": scores,
            "drawings": drawings,
        });
        self.log(cx, "round_end", payload);
        let data = json!({
            "type": "MM_RESULTS",
            "rankings": self.rankings_value(cx),
            "scoreBreakdowns": scores,
            "round": self.round,
            "totalRounds": self.total_rounds,
            "duration": MM_RESULTS_DURATION_SECONDS,
        });
        cx.game_action(data);
        cx.start_phase_timer(MM_RESULTS_DURATION_SECONDS);
        self.schedule(cx, "after_results", MM_RESULTS_DURATION_SECONDS as f64);
    }

    fn after_results(&mut self, cx: &mut Cx) {
        if !cx.running() || self.phase != Phase::Results {
            return;
        }
        if self.round < self.total_rounds {
            self.start_round(cx, None);
        } else {
            cx.finish();
        }
    }

    fn save(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Drawing || self.drawings_submitted.contains(user_id) {
            return;
        }
        let max = setting(cx, "maxStrokes", MM_MAX_STROKES);
        let Some(seat) = self.seats.iter_mut().find(|s| s.user_id == user_id) else { return };
        let Some((strokes, background)) = parse_drawing(data) else { return };
        if strokes.len() as f64 > max {
            return;
        }
        seat.strokes = strokes;
        seat.background = background;
        let count = seat.strokes.len();
        let saved = json!({ "type": "MM_DRAWING_SAVED", "drawingId": seat.drawing_id, "strokeCount": count });
        let mirrored = json!({
            "type": "MM_DRAWING_SAVED",
            "drawingId": seat.drawing_id,
            "strokes": seat.strokes,
            "backgroundColor": seat.background,
            "strokeCount": count,
        });
        action_to(cx, To::Player(user_id.to_owned()), saved);
        action_to(cx, To::Followers(user_id.to_owned()), mirrored);
    }

    fn submit(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Drawing || self.drawings_submitted.contains(user_id) {
            return;
        }
        if self.seat_of(user_id).is_none() {
            return;
        }
        let reject = |cx: &mut Cx, reason: &str| {
            let data = json!({ "type": "MM_DRAWING_REJECTED", "reason": reason });
            action_to(cx, To::Player(user_id.to_owned()), data);
        };
        let Some((strokes, background)) = parse_drawing(data) else { return reject(cx, "invalid_input") };
        if strokes.len() as f64 > setting(cx, "maxStrokes", MM_MAX_STROKES) {
            return reject(cx, "too_many_strokes");
        }
        let Some(seat) = self.seats.iter_mut().find(|s| s.user_id == user_id) else { return };
        seat.strokes = strokes;
        seat.background = background;
        seat.submitted_at = Some(cx.now);
        let count = seat.strokes.len();
        let drawing_id = seat.drawing_id.clone();
        self.drawings_submitted.insert(user_id.to_owned());
        self.log(cx, "submit_drawing", json!({ "userId": user_id, "drawingId": drawing_id, "strokeCount": count }));
        let done = json!({ "type": "MM_DRAWING_SUBMITTED", "drawingId": drawing_id, "strokeCount": count });
        action_to(cx, To::Player(user_id.to_owned()), done.clone());
        action_to(cx, To::Followers(user_id.to_owned()), done);
        let status = self.drawing_status(cx);
        self.broadcast_status(cx, "MM_DRAWING_SUBMIT_STATUS", status);
        self.maybe_end_drawing(cx);
    }

    fn bid(&mut self, user_id: &str, data: &Value, cx: &mut Cx) {
        if self.phase != Phase::Auction || cx.env.player(user_id).is_none() || self.bids_submitted.contains(user_id) {
            return;
        }
        let reject = |cx: &mut Cx, reason: &str| {
            let data = json!({ "type": "MM_BID_REJECTED", "reason": reason });
            action_to(cx, To::Player(user_id.to_owned()), data);
        };
        let Some((drawing_id, amount)) = parse_bid(data) else { return reject(cx, "invalid_input") };
        let Some(at) = self.seat_of_drawing(&drawing_id) else { return reject(cx, "invalid_drawing") };
        if self.seats[at].user_id == user_id {
            return reject(cx, "self_bid");
        }
        let increment = setting(cx, "bidIncrement", MM_BID_INCREMENT);
        let seat = &mut self.seats[at];
        let mine = seat.bids.iter().position(|b| b.0 == user_id);
        let current = mine.map_or(0.0, |i| seat.bids[i].1);
        let currency = self.currencies.get(user_id).copied().unwrap_or(0.0);
        let mut logged = None;
        if amount == 0.0 {
            if let Some(i) = mine.filter(|_| current > 0.0) {
                self.currencies.insert(user_id.to_owned(), currency + current);
                seat.total -= current;
                seat.bids.remove(i);
                logged =
                    Some(("retract_bid", json!({ "userId": user_id, "drawingId": drawing_id, "retracted": current })));
            }
        } else {
            if amount % increment != 0.0 {
                return reject(cx, "invalid_increment");
            }
            let diff = amount - current;
            if diff > 0.0 && diff > currency {
                return reject(cx, "insufficient_currency");
            }
            if diff != 0.0 {
                self.currencies.insert(user_id.to_owned(), currency - diff);
                seat.total += diff;
                match mine {
                    Some(i) => seat.bids[i].1 = amount,
                    None => seat.bids.push((user_id.to_owned(), amount)),
                }
                let mut payload = json!({ "userId": user_id, "drawingId": drawing_id, "newAmount": amount });
                let (kind, key) = if diff < 0.0 { ("reduce_bid", "refund") } else { ("place_bid", "cost") };
                if let Some(payload) = payload.as_object_mut() {
                    payload.insert(key.into(), json!(diff.abs()));
                }
                logged = Some((kind, payload));
            }
        }
        let now_mine = seat.bids.iter().find(|b| b.0 == user_id).map_or(0.0, |b| b.1);
        let total = seat.total;
        if let Some((kind, payload)) = logged {
            self.log(cx, kind, payload);
        }
        let accepted = json!({
            "type": "MM_BID_ACCEPTED",
            "drawingId": drawing_id,
            "myBidAmount": now_mine,
            "currency": self.currencies.get(user_id).copied().unwrap_or(0.0),
        });
        action_to(cx, To::Player(user_id.to_owned()), accepted.clone());
        action_to(cx, To::Followers(user_id.to_owned()), accepted);
        cx.game_action(json!({ "type": "MM_BID_UPDATE", "drawingId": drawing_id, "currentBidTotal": total }));
    }

    fn submit_bids(&mut self, user_id: &str, cx: &mut Cx) {
        if self.phase != Phase::Auction || cx.env.player(user_id).is_none() || self.bids_submitted.contains(user_id) {
            return;
        }
        self.bids_submitted.insert(user_id.to_owned());
        action_to(cx, To::Player(user_id.to_owned()), json!({ "type": "MM_BID_SUBMITTED" }));
        let status = self.bid_status(cx);
        self.broadcast_status(cx, "MM_BID_SUBMIT_STATUS", status);
        self.maybe_end_auction(cx);
    }

    fn awards(&self, cx: &Cx) -> Vec<Award> {
        let mut awards = Vec::new();
        let award = |user_id: &str, title: &str, description: String, icon: &str| Award {
            user_id: user_id.to_owned(),
            title: title.to_owned(),
            description,
            icon: icon.to_owned(),
        };
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        if let Some(top) = self.rankings(cx).first().filter(|r| r.market_value > 0.0) {
            let text = format!("Artwork valued at {} coins", top.market_value);
            awards.push(award(&top.artist_user_id, "Gallery Star", text, "star"));
        }
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut collector = None;
        let mut most = 0;
        for winner in self.seats.iter().filter_map(|s| s.winner.as_ref()) {
            let count = counts.entry(&winner.id).or_insert(0);
            *count += 1;
            if *count > most {
                most = *count;
                collector = Some(winner.id.as_str());
            }
        }
        if let Some(id) = collector {
            let text = format!("Won {most} painting{} at auction", plural(most));
            awards.push(award(id, "Art Collector", text, "palette"));
        }
        let drawn = || self.seats.iter().filter(|s| s.submitted_at.is_some() && !s.strokes.is_empty());
        if let Some(seat) = drawn().min_by_key(|s| s.strokes.len()) {
            let n = seat.strokes.len();
            let text = format!("Created art with just {n} stroke{}", plural(n));
            awards.push(award(&seat.user_id, "Minimalist Master", text, "minus"));
        }
        let mut owners: Vec<Score> = self.scores(cx).into_iter().filter(|s| s.owned_value > 0.0).collect();
        owners.sort_by(|a, b| b.owned_value.total_cmp(&a.owned_value));
        if let Some(top) = owners.first() {
            let text = format!("Owns paintings worth {} in market value", top.owned_value);
            awards.push(award(&top.user_id, "Smart Investor", text, "trending-up"));
        }
        let elapsed = |s: &Seat| s.submitted_at.unwrap_or(0) as i64 - self.drawing_started_at as i64;
        if let Some(seat) = drawn().min_by_key(|s| elapsed(s)) {
            let seconds = (elapsed(seat) as f64 / 1000.0 + 0.5).floor();
            let text = format!("Submitted drawing in {seconds} seconds");
            awards.push(award(&seat.user_id, "Speed Painter", text, "zap"));
        }
        awards
    }

    fn base(&self) -> Map<String, Value> {
        let mut base = Map::new();
        base.insert("phase".into(), self.phase.name().into());
        base.insert("prompt".into(), json!({ "text": self.prompt.text, "category": self.prompt.category }));
        base.insert("phaseStartedAt".into(), self.phase_started_at.into());
        base.insert("phaseEndsAt".into(), self.phase_ends_at.into());
        base
    }
}

fn with(mut base: Map<String, Value>, more: Value) -> Value {
    if let Value::Object(more) = more {
        base.extend(more);
    }
    Value::Object(base)
}

impl Minigame for Game {
    fn start(&mut self, cx: &mut Cx) {
        self.started_at = cx.now;
        self.total_rounds = setting(cx, "roundCount", MM_DEFAULT_ROUNDS) as i64;
        for player in &cx.env.players {
            self.cumulative.insert(player.user_id.clone(), 0.0);
        }
        let prompt = self.pick_prompt(cx);
        self.used.insert(prompt.text.clone());
        self.drawing_started_at = cx.now;
        let payload = json!({ "totalRounds": self.total_rounds, "playerCount": cx.env.players.len() });
        self.log(cx, "game_start", payload);
        self.start_round(cx, Some(prompt));
    }

    fn input(&mut self, user_id: &str, action: &str, data: &Value, cx: &mut Cx) {
        match action {
            "SAVE_DRAWING" => self.save(user_id, data, cx),
            "SUBMIT_DRAWING" => self.submit(user_id, data, cx),
            "PLACE_BID" => self.bid(user_id, data, cx),
            "SUBMIT_BIDS" => self.submit_bids(user_id, cx),
            _ => {}
        }
    }

    fn timer(&mut self, tag: Tag, cx: &mut Cx) {
        self.timeout = None;
        if tag.n != self.round {
            return;
        }
        match tag.kind {
            "drawing" => self.start_drawing(cx),
            "drawing_end" => self.end_drawing(cx),
            "auction" => self.start_auction(cx),
            "auction_end" => self.end_auction(cx),
            "after_results" => self.after_results(cx),
            _ => {}
        }
    }

    fn state_for_player(&self, user_id: &str, cx: &Cx) -> Value {
        let mut base = self.base();
        base.insert("currentRound".into(), self.round.into());
        base.insert("totalRounds".into(), self.total_rounds.into());
        match self.phase {
            Phase::PromptReveal => Value::Object(base),
            Phase::Drawing => {
                let mine = self.seat_of(user_id).map_or(Value::Null, |seat| {
                    json!({
                        "drawingId": seat.drawing_id,
                        "strokes": seat.strokes,
                        "backgroundColor": seat.background,
                        "strokeCount": seat.strokes.len(),
                        "submitted": self.drawings_submitted.contains(user_id),
                    })
                });
                with(
                    base,
                    json!({
                        "myDrawing": mine,
                        "maxStrokes": setting(cx, "maxStrokes", MM_MAX_STROKES),
                        "colorPalette": MM_COLOR_PALETTE,
                        "drawingSubmitStatus": self.drawing_status(cx),
                    }),
                )
            }
            Phase::Gallery => with(base, json!({ "drawings": self.gallery() })),
            Phase::Auction => with(
                base,
                json!({
                    "drawings": self.auction_for(user_id),
                    "currency": self.currencies.get(user_id).copied().unwrap_or(0.0),
                    "bidIncrement": setting(cx, "bidIncrement", MM_BID_INCREMENT),
                    "bidsSubmitted": self.bids_submitted.contains(user_id),
                    "bidSubmitStatus": self.bid_status(cx),
                }),
            ),
            Phase::Results => {
                with(base, json!({ "rankings": self.rankings_value(cx), "scoreBreakdowns": self.scores(cx) }))
            }
        }
    }

    fn state_for_spectator(&self, cx: &Cx) -> Value {
        let base = self.base();
        match self.phase {
            Phase::PromptReveal => Value::Object(base),
            Phase::Drawing => {
                let drawings: Vec<Value> = self
                    .seats
                    .iter()
                    .map(|seat| {
                        json!({
                            "userId": seat.user_id,
                            "userName": cx.env.name(&seat.user_id),
                            "drawingId": seat.drawing_id,
                            "strokes": seat.strokes,
                            "backgroundColor": seat.background,
                            "strokeCount": seat.strokes.len(),
                            "submitted": self.drawings_submitted.contains(&seat.user_id),
                        })
                    })
                    .collect();
                with(base, json!({ "drawings": drawings, "drawingSubmitStatus": self.drawing_status(cx) }))
            }
            Phase::Gallery => with(base, json!({ "drawings": self.gallery() })),
            Phase::Auction => {
                let mut drawings = self.gallery();
                for drawing in &mut drawings {
                    let total = self.seat_of_drawing(&drawing.drawing_id).map_or(0.0, |i| self.seats[i].total);
                    drawing.current_bid_total = Some(total);
                }
                let bids: Map<String, Value> = self
                    .seats
                    .iter()
                    .map(|s| (s.drawing_id.clone(), json!({ "drawingId": s.drawing_id, "totalValue": s.total })))
                    .collect();
                with(
                    base,
                    json!({
                        "drawings": drawings,
                        "bids": bids,
                        "bidIncrement": setting(cx, "bidIncrement", MM_BID_INCREMENT),
                    }),
                )
            }
            Phase::Results => {
                with(base, json!({ "rankings": self.rankings_value(cx), "scoreBreakdowns": self.scores(cx) }))
            }
        }
    }

    fn results(&mut self, cx: &mut Cx) -> Results {
        let mut rankings: Vec<Ranking> = cx
            .env
            .players
            .iter()
            .map(|p| Ranking {
                user_id: p.user_id.clone(),
                user_name: p.user_name.clone(),
                score: self.cumulative.get(&p.user_id).copied().unwrap_or(0.0),
                rank: 0,
                deltas: BTreeMap::new(),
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
        let awards = self.awards(cx);
        let players: Vec<Value> =
            cx.env.players.iter().map(|p| json!({ "userId": p.user_id, "userName": p.user_name })).collect();
        let log = json!({
            "lobbyId": cx.env.lobby_id,
            "startedAt": self.started_at,
            "endedAt": cx.now,
            "totalRounds": self.total_rounds,
            "roundsPlayed": self.round,
            "playerCount": cx.env.players.len(),
            "players": players,
            "actions": self.action_log,
            "cumulativeScores": self.cumulative,
        });
        Results {
            rankings,
            awards,
            game_specific_data: json!({
                "totalRounds": self.total_rounds,
                "roundsPlayed": self.round,
                "gameLog": log,
            }),
            duration: cx.now.saturating_sub(self.started_at) as f64,
        }
    }

    fn spectator_mode(&self) -> SpectatorMode {
        SpectatorMode::CompetitiveIndividual
    }

    fn player_join(&mut self, user_id: &str, cx: &mut Cx) {
        let state = self.state_for_spectator(cx);
        cx.emit(To::Player(user_id.to_owned()), s2c::GAME_STATE_SNAPSHOT, state);
    }

    fn player_disconnect(&mut self, _user_id: &str, cx: &mut Cx) {
        if !cx.running() {
            return;
        }
        if self.phase == Phase::Drawing {
            let status = self.drawing_status(cx);
            self.broadcast_status(cx, "MM_DRAWING_SUBMIT_STATUS", status);
            self.maybe_end_drawing(cx);
        } else if self.phase == Phase::Auction {
            let status = self.bid_status(cx);
            self.broadcast_status(cx, "MM_BID_SUBMIT_STATUS", status);
            self.maybe_end_auction(cx);
        }
    }
}
