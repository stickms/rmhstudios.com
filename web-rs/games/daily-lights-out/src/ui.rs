//! The board on the page (`LightsOutGame.tsx`, `LightsGrid.tsx`, `FewestMovesToday.tsx`, `SaveReplayButton.tsx`).

use std::collections::BTreeMap;

use daily::icons::Icon;
use daily::leaderboard::{self, Board, Run};
use daily::persist::{self, Obj, PuzzleResult, Store, shapes, text_of};
use daily::seed::{self, Day};
use daily::shell::{self, Copying, ShareRow, Tone};
use daily::stats::{self, DailyStats};
use daily::{modes::LIGHTS_OUT, share};
use kit::cx::Key;
use kit::json::{self, Raw};
use kit::{Answer, Cx, Game, Html, Start, act, html, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::{Grid, Shape};

const SAVE: &str = persist::LIGHTS_OUT_SAVE_KEY;
const HINTS: &str = "rmh-daily-puzzle-hints";
const HISTORY: &str = persist::LIGHTS_OUT_HISTORY_KEY;
const MOST_LOGGED: usize = 2_000;

/// `DailyPuzzleSave`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Save {
    pub date_key: String,
    pub moves: f64,
    pub solved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dnf: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optimal_moves: Option<f64>,
}

impl Save {
    fn read(text: &str) -> Option<Self> {
        let of = Obj::read(text)?;
        Some(Self {
            date_key: text_of(&of, "dateKey")?,
            moves: persist::finite(&of, "moves").unwrap_or(0.0),
            solved: persist::truth(&of, "solved"),
            dnf: Some(persist::truth(&of, "dnf")),
            optimal_moves: persist::finite(&of, "optimalMoves"),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hints<'a> {
    date_key: &'a str,
    hints_used: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Past<'a> {
    date_key: &'a str,
    moves: f64,
    solved: bool,
    dnf: bool,
    hint_used: bool,
    shape_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    optimal_moves: Option<f64>,
}

#[derive(Serialize)]
struct ReplayData {
    seed: i64,
    inputs: Vec<(usize, usize)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReplayBody {
    game: &'static str,
    data: ReplayData,
    score: f64,
    duration_ms: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Author {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Replay {
    id: String,
    score: Option<f64>,
    author: Author,
}

#[derive(Debug, Default)]
enum Fewest {
    #[default]
    Unasked,
    Pending,
    Failed,
    Ready(Vec<Replay>),
}

#[derive(Debug, Default)]
enum Saving {
    #[default]
    No,
    Busy,
    Done(String),
    Failed(Option<String>),
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    Press(usize, usize),
    Undo,
    Hint,
    Unhint(u32),
    GiveUp,
    Restart,
    Pick(String),
    History,
    /// The member's saved run of a date.
    Server(String, u16, String),
    Copy,
    Copied(bool),
    Uncopy(u32),
    Board(leaderboard::Msg),
    Stats(u16, String),
    Fewest(String, u16, String),
    SaveReplay,
    Replayed(String, u16, String),
}

pub struct LightsOut {
    today: Day,
    day: Day,
    signed_in: bool,
    store: Store,
    /// This device's three keys, as they were last read or written.
    kept: BTreeMap<&'static str, String>,
    shape: &'static Shape,
    grid: Grid,
    before: Vec<Grid>,
    log: Vec<(usize, usize)>,
    began: Option<f64>,
    solve_ms: f64,
    moves: f64,
    solved: bool,
    gave_up: bool,
    hints: u32,
    hinted: Option<(usize, usize)>,
    hint_count: u32,
    best: Option<f64>,
    optimal: Option<f64>,
    history: bool,
    board: Board,
    copying: Copying,
    server_streak: u32,
    asked_stats: bool,
    fewest: Fewest,
    saving: Saving,
}

fn board_msg(msg: leaderboard::Msg) -> Msg {
    Msg::Board(msg)
}

/// `encodeURIComponent`.
fn encode(text: &str) -> String {
    let hex = b"0123456789ABCDEF";
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex[usize::from(byte >> 4)] as char);
            out.push(hex[usize::from(byte & 15)] as char);
        }
    }
    out
}

impl LightsOut {
    pub fn date(&self) -> String {
        self.day.key()
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    pub fn shape(&self) -> &'static Shape {
        self.shape
    }

    /// The device's text under a key, as it is now.
    fn kept(&self, key: &'static str) -> Option<String> {
        #[cfg(target_arch = "wasm32")]
        return kit::browser::kept(key);
        #[cfg(not(target_arch = "wasm32"))]
        self.kept.get(key).cloned()
    }

    fn keep(&mut self, cx: &mut Cx<Msg>, key: &'static str, value: &impl Serialize) {
        if let Some(text) = json::write(value) {
            cx.store(key, &text);
            self.kept.insert(key, text);
        }
    }

    fn save_of(&self, date: &str) -> Option<Save> {
        self.kept(SAVE).and_then(|text| Save::read(&text)).filter(|save| save.date_key == date)
    }

    /// `loadHintsUsed`.
    fn hints_of(&self, date: &str) -> u32 {
        let read = self.kept(HINTS).and_then(|text| Obj::read(&text));
        let read = read.filter(|of| text_of(of, "dateKey").as_deref() == Some(date));
        read.and_then(|of| persist::finite(&of, "hintsUsed")).map_or(0, |n| n.clamp(0.0, 3.0) as u32)
    }

    fn keep_hints(&mut self, cx: &mut Cx<Msg>, hints: u32) {
        let date = self.date();
        self.keep(cx, HINTS, &Hints { date_key: &date, hints_used: hints.min(3) });
    }

    /// `saveProgress`.
    fn progress(&mut self, cx: &mut Cx<Msg>, moves: f64, solved: bool, dnf: bool, optimal: Option<f64>) {
        let date = self.date();
        let save = Save { date_key: date, moves, solved, dnf: Some(dnf), optimal_moves: optimal };
        self.keep(cx, SAVE, &save);
    }

    /// `saveToHistory`: the best run of a day, the last thirty days. An entry that is not read is kept as it is.
    fn record(&mut self, cx: &mut Cx<Msg>, moves: f64, dnf: bool, hint_used: bool) {
        let date = self.date();
        let entry = persist::raw(&Past {
            date_key: &date,
            moves,
            solved: true,
            dnf,
            hint_used,
            shape_label: self.shape.name(),
            optimal_moves: self.optimal,
        });
        let text = self.kept(HISTORY);
        let mut all: Vec<Raw> = match &text {
            Some(text) => match json::read(text) {
                Some(all) => all,
                // Something that is no list: left alone.
                None => return,
            },
            None => Vec::new(),
        };
        let date_of = |raw: &Raw| Obj::read(&raw.0).and_then(|of| text_of(&of, "dateKey")).unwrap_or_default();
        match all.iter_mut().find(|had| date_of(had) == date) {
            Some(had) => {
                let of = Obj::read(&had.0).unwrap_or_default();
                if !dnf && (persist::truth(&of, "dnf") || persist::finite(&of, "moves").is_some_and(|m| moves < m)) {
                    *had = entry;
                }
            }
            None => all.push(entry),
        }
        all.sort_by_key(|raw| std::cmp::Reverse(date_of(raw)));
        all.truncate(30);
        self.keep(cx, HISTORY, &all);
    }

    /// A fresh board of the day (`initPuzzle`).
    fn fresh(&mut self) {
        let date = self.date();
        self.grid = self.shape.generate(self.day.seed().into());
        self.moves = 0.0;
        self.solved = false;
        self.gave_up = false;
        self.before.clear();
        self.log.clear();
        self.began = None;
        self.solve_ms = 0.0;
        self.hinted = None;
        self.hints = self.hints_of(&date);
        self.optimal = self.shape.optimal(&self.grid).map(|n| n as f64);
        self.best = self.save_of(&date).filter(|s| s.solved && s.dnf != Some(true)).map(|s| s.moves);
    }

    /// A run that is already over.
    fn finished(&mut self, moves: f64, dnf: bool) {
        self.grid = self.shape.empty();
        self.moves = moves;
        self.solved = true;
        self.gave_up = dnf;
        self.best = (!dnf).then_some(moves);
    }

    fn open(&mut self, day: Day, cx: &mut Cx<Msg>) {
        self.day = day;
        self.shape = Shape::of_day(day);
        self.board.close();
        self.copying = Copying::default();
        self.asked_stats = false;
        self.fewest = Fewest::Unasked;
        self.saving = Saving::No;
        self.before.clear();
        self.log.clear();
        self.hinted = None;
        let date = self.date();
        match self.save_of(&date).filter(|save| save.solved) {
            Some(save) => {
                let board = self.shape.generate(day.seed().into());
                let optimal = self.shape.optimal(&board).map(|n| n as f64);
                self.finished(save.moves, save.dnf == Some(true));
                self.hints = self.hints_of(&date);
                self.optimal = save.optimal_moves.or(optimal);
            }
            None => {
                self.fresh();
                if self.signed_in && day == self.today {
                    let path = persist::result_path(LIGHTS_OUT, &date);
                    cx.get(&path, move |a| Msg::Server(date, a.status, a.text));
                }
            }
        }
    }

    fn take_server(&mut self, raw: Raw, result: &PuzzleResult, cx: &mut Cx<Msg>) {
        if result.result_json.0.trim() == "null" {
            return;
        }
        let data = shapes::LightsOut::read(&result.result_json);
        let moves = data.moves.unwrap_or(result.score);
        self.progress(cx, moves, true, data.dnf, data.optimal_moves);
        if data.hint_used {
            self.keep_hints(cx, 3);
        }
        let date = self.date();
        self.store.keep(cx, LIGHTS_OUT, &[(date, raw)]);
        let board = self.shape.generate(self.day.seed().into());
        self.optimal = self.shape.optimal(&board).map(|n| n as f64);
        self.finished(moves, data.dnf);
        self.hints = if data.hint_used { 3 } else { 0 };
    }

    fn press(&mut self, r: usize, c: usize, cx: &mut Cx<Msg>) {
        if self.solved || !self.shape.active(r, c) {
            return;
        }
        self.before.push(self.grid.clone());
        if self.log.len() < MOST_LOGGED {
            self.log.push((r, c));
        }
        let began = *self.began.get_or_insert(cx.clock);
        self.grid = self.shape.press(&self.grid, r, c);
        self.moves += 1.0;
        if self.shape.dark(&self.grid) {
            self.solved = true;
            self.solve_ms = cx.clock - began;
            // The save of the move before is what a better run is measured against, as in the TypeScript.
            let had = self.save_of(&self.date()).map(|save| save.moves);
            if had.is_none_or(|had| self.moves < had) {
                self.best = Some(self.moves);
            }
            self.progress(cx, self.moves, true, false, self.optimal);
            self.record(cx, self.moves, false, self.hints > 0);
        } else {
            self.progress(cx, self.moves, false, false, None);
        }
    }

    /// After every message: a run that is over opens the board, asks for the streak and the day's replays.
    fn settle(&mut self, cx: &mut Cx<Msg>) {
        if !self.solved {
            return;
        }
        let date = self.date();
        if self.day == self.today {
            let hint_used = self.hints > 0;
            let result = shapes_json(self.moves, hint_used, self.gave_up, self.optimal);
            self.board.open(
                cx,
                board_msg,
                Run {
                    mode: LIGHTS_OUT.to_owned(),
                    date: date.clone(),
                    score: None,
                    moves: Some(self.moves),
                    hint_used,
                    dnf: self.gave_up,
                    result: Some(result),
                    time: None,
                },
            );
            if !self.gave_up && matches!(self.fewest, Fewest::Unasked) {
                self.fewest = Fewest::Pending;
                let path = format!("/api/replays/board?game=lights-out&seed={}", self.day.seed());
                cx.get(&path, move |a| Msg::Fewest(date, a.status, a.text));
            }
        }
        if self.signed_in && !self.asked_stats {
            self.asked_stats = true;
            cx.get(stats::STATS_PATH, |a| Msg::Stats(a.status, a.text));
        }
    }

    fn replayable(&self) -> bool {
        self.solved && !self.gave_up && !self.log.is_empty() && self.log.len() as f64 == self.moves
    }

    fn share_text(&self) -> String {
        match self.optimal.filter(|_| self.solved) {
            Some(optimal) => share::lights_out(
                &self.date(),
                &self.shape.name(),
                self.moves as i64,
                optimal as i64,
                self.gave_up,
                self.hints > 0,
            ),
            None => String::new(),
        }
    }

    fn take(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match msg {
            Msg::Press(r, c) => self.press(r, c, cx),
            Msg::Undo => {
                if self.solved {
                    return;
                }
                let Some(grid) = self.before.pop() else { return };
                self.log.pop();
                self.grid = grid;
                self.moves -= 1.0;
                self.progress(cx, self.moves, false, false, None);
            }
            Msg::Hint => {
                if self.solved || self.hints >= 3 {
                    return;
                }
                let Some(&cell) = self.shape.solve(&self.grid).as_ref().and_then(|s| s.first()) else { return };
                self.hints += 1;
                self.keep_hints(cx, self.hints);
                self.hinted = Some(cell);
                self.hint_count += 1;
                cx.later(2500.0, Msg::Unhint(self.hint_count));
            }
            Msg::Unhint(n) => {
                if n == self.hint_count {
                    self.hinted = None;
                }
            }
            Msg::GiveUp => {
                if self.solved || self.hints < 3 {
                    return;
                }
                self.solved = true;
                self.gave_up = true;
                self.progress(cx, self.moves, true, true, self.optimal);
                self.record(cx, self.moves, true, true);
            }
            Msg::Restart => {
                if !self.solved {
                    self.fresh();
                }
            }
            Msg::Pick(date) => {
                if let Some(day) = Day::parse(&date).filter(|&day| day != self.day && day <= self.today) {
                    self.history = false;
                    self.open(day, cx);
                }
            }
            Msg::History => self.history = !self.history,
            Msg::Server(date, status, text) => {
                if date == self.date()
                    && !self.save_of(&date).is_some_and(|save| save.solved)
                    && let Some((raw, result)) = persist::server_result(&Answer { status, text })
                {
                    self.take_server(raw, &result, cx);
                }
            }
            Msg::Copy => cx.copy(&self.share_text(), Msg::Copied),
            Msg::Copied(ok) => {
                if let Some(n) = self.copying.done(ok) {
                    cx.later(Copying::BACK_MS, Msg::Uncopy(n));
                }
            }
            Msg::Uncopy(n) => self.copying.back(n),
            Msg::Board(msg) => self.board.update(msg, cx, board_msg),
            Msg::Stats(status, text) => {
                if let Some(all) = (Answer { status, text }).found::<DailyStats>() {
                    self.server_streak = stats::server_streak(&all, LIGHTS_OUT);
                }
            }
            Msg::Fewest(date, status, text) => {
                if date == self.date() {
                    let answer = Answer { status, text };
                    let items: Option<Vec<Replay>> = answer
                        .ok()
                        .then(|| Obj::read(&answer.text))
                        .flatten()
                        .and_then(|body| body.get("items").and_then(|items| json::read(&items.0)));
                    self.fewest = items.map_or(Fewest::Failed, Fewest::Ready);
                }
            }
            Msg::SaveReplay => {
                if !self.signed_in || !self.replayable() || matches!(self.saving, Saving::Busy | Saving::Done(_)) {
                    return;
                }
                self.saving = Saving::Busy;
                let body = ReplayBody {
                    game: "lights-out",
                    data: ReplayData { seed: self.day.seed().into(), inputs: self.log.clone() },
                    score: self.moves,
                    duration_ms: self.solve_ms,
                };
                let date = self.date();
                cx.send("POST", "/api/replays", Some(&body), move |a| Msg::Replayed(date, a.status, a.text));
            }
            Msg::Replayed(date, status, text) => {
                if date == self.date() {
                    let body = Obj::read(&text).unwrap_or_default();
                    let id = text_of(&body, "id").filter(|_| (200..300).contains(&status));
                    self.saving = id.map_or_else(|| Saving::Failed(text_of(&body, "error")), Saving::Done);
                }
            }
        }
    }

    fn grid_view(&self) -> Html {
        let t = use_t("c-lights-out");
        let label = |r: usize, c: usize| {
            t.with("cell-label", "Light row {{row}}, column {{col}}", &[("row", &(r + 1)), ("col", &(c + 1))])
        };
        let base = "touch-manipulation rounded-site-sm transition-colors duration-site-fast disabled:cursor-default";
        let state = |on: bool| {
            if on { "bg-site-warning text-site-warning-fg" } else { "border border-site-border bg-site-bg-subtle" }
        };
        let ring = "ring-2 ring-site-accent ring-offset-2 ring-offset-site-surface animate-pulse";
        let shape = self.shape;
        let cell = |r: usize, c: usize, on: bool, size: &str, dead: bool, sparkle: bool| {
            let hinted = self.hinted == Some((r, c));
            let live = if dead { "" } else { "cursor-pointer hover:opacity-90 active:scale-95" };
            html! {
                button type="button" data-do=(act(&Msg::Press(r, c))) disabled[dead]
                    aria-label=(label(r, c)) aria-pressed=(if on { "true" } else { "false" })
                    aria-describedby=[hinted.then_some("lights-out-hint")]
                    class={ (size) " " (base) " " (state(on)) " " (if hinted { ring } else { "" }) " " (live) } {
                    @if hinted && sparkle {
                        span aria-hidden="true" class="pointer-events-none absolute inset-0 flex items-center justify-center text-site-accent" {
                            (Icon::Sparkles.draw("h-1/3 w-1/3"))
                        }
                    }
                }
            }
        };
        if shape.triangle() {
            return html! {
                div class="flex flex-col items-center gap-2 py-2" {
                    @for (r, row) in self.grid.iter().enumerate() {
                        div class="flex justify-center gap-2" {
                            @for (c, &on) in row.iter().enumerate() {
                                (cell(r, c, on, "size-11", self.solved, false))
                            }
                        }
                    }
                }
            };
        }
        let style = format!(
            "grid-template-columns:repeat({cols}, 1fr);grid-template-rows:repeat({rows}, 1fr);aspect-ratio:{cols} / {rows}",
            cols = shape.cols,
            rows = shape.rows
        );
        html! {
            div class="grid w-full gap-2" style=(style) {
                @for (r, row) in self.grid.iter().enumerate() {
                    @for (c, &on) in row.iter().enumerate() {
                        @if shape.custom() && !shape.active(r, c) {
                            div {}
                        } @else {
                            (cell(r, c, on, "relative min-h-0", self.solved || !shape.active(r, c), true))
                        }
                    }
                }
            }
        }
    }

    fn result_view(&self, streak: u32) -> Html {
        let t = use_t("c-lights-out");
        let rated = self.optimal.map(|optimal| share::rating(self.moves as i64, optimal as i64, self.gave_up));
        let moves = self.moves as i64;
        let title = if self.gave_up {
            t.s("did-not-finish", "Did Not Finish")
        } else {
            rated.map_or_else(|| t.s("all-lights-out", "All lights out!"), |r| r.0)
        };
        let plural = |n: i64| if n == 1 { "" } else { "s" };
        let description = if self.gave_up {
            html! { (t.s("dnf-submitted", "Submitted as DNF on the leaderboard.")) }
        } else {
            html! {
                (t.with("solved-in-moves", "Solved in {{moves}} move{{plural}}.", &[("moves", &moves), ("plural", &plural(moves))]))
                @if self.best == Some(self.moves) { " " (t.s("personal-best", "Personal best!")) }
                @if let Some(optimal) = self.optimal {
                    br;
                    (t.with("optimal-moves", "Optimal: {{optimalMoves}} move{{plural}}.", &[("optimalMoves", &(optimal as i64)), ("plural", &plural(optimal as i64))]))
                }
            }
        };
        let tiers = [
            ("🌟", "Perfect!", t.s("tier-perfect", "Perfect!"), t.s("tier-perfect-desc", "Optimal moves")),
            ("✨", "Excellent!", t.s("tier-excellent", "Excellent!"), t.s("tier-excellent-desc", "+1 move")),
            ("🔥", "Great!", t.s("tier-great", "Great!"), t.s("tier-great-desc", "+2–3 moves")),
            ("👍", "Good!", t.s("tier-good", "Good!"), t.s("tier-good-desc", "+4–6 moves")),
            ("💡", "Solved!", t.s("tier-solved", "Solved!"), t.s("tier-solved-desc", "+7 or more")),
        ];
        let footnote = if self.day == self.today {
            t.s("new-puzzle-tomorrow", "A new puzzle unlocks tomorrow — same for everyone worldwide.")
        } else {
            t.s("past-puzzle-note", "Past puzzle — scores are saved locally but not to the leaderboard.")
        };
        let text = self.share_text();
        shell::stack(html! {
            (shell::result_card(
                if self.gave_up { Tone::Danger } else { Tone::Success },
                rated.filter(|_| !self.gave_up).map(|r| html! { (r.1) }),
                title,
                Some(description),
                Vec::new(),
            ))
            @if !self.gave_up && self.optimal.is_some() {
                (shell::section(None, Some(t.s("rating-tiers", "Rating tiers")), html! {
                    ul class="flex flex-col gap-1" {
                        @for (emoji, label, word, desc) in tiers {
                            li class={ "flex items-center gap-3 rounded-site-sm px-3 py-1 text-xs "
                                (if rated.is_some_and(|r| r.0 == label) { "bg-site-bg-subtle font-semibold text-site-text" } else { "text-site-text-muted" }) } {
                                span aria-hidden="true" class="w-5 text-center" { (emoji) }
                                span class="w-20" { (word) }
                                span class="font-normal" { (desc) }
                            }
                        }
                    }
                }))
            }
            (shell::share_row(ShareRow {
                copy: &act(&Msg::Copy),
                copied: self.copying.copied,
                label: None,
                disabled: text.is_empty(),
                streak: Some((LIGHTS_OUT, streak)),
                under: None,
            }))
            @if self.replayable() { (self.replay_view()) }
            (shell::footnote(footnote))
        })
    }

    fn replay_view(&self) -> Html {
        let t = use_t("lights-out-replays");
        if !self.signed_in {
            return html! {
                p class="t-meta" { a href="/login" class="underline" { (t.s("replay-sign-in-to-save", "Sign in to save a replay")) } }
            };
        }
        if let Saving::Done(id) = &self.saving {
            let t2 = t
                .count(
                    "replay-share-text",
                    "Lights Out, {{date}}: solved in {{count}} move",
                    "Lights Out, {{date}}: solved in {{count}} moves",
                    self.moves as i64,
                )
                .replace("{{date}}", &self.date());
            let post = format!(
                "/share?title=&text={}&url={}&pending=",
                encode(t2.trim()),
                encode(&format!("https://rmhstudios.com/replays/{id}"))
            );
            return html! {
                div {
                    p class="sr-only" role="status" { (t.s("replay-saved", "Replay saved")) }
                    div class="flex flex-wrap items-center gap-2" {
                        (shell::button_link(&["/replays/", id].concat(), "default", "", html! {
                            (Icon::Check.draw("size-4 shrink-0")) (t.s("replay-view-replay", "View replay"))
                        }))
                        (shell::button_link(&post, "default", "", html! { (t.s("replay-post-it", "Post it")) }))
                    }
                }
            };
        }
        let busy = matches!(self.saving, Saving::Busy);
        html! {
            div class="flex flex-col items-start gap-2" {
                (shell::button(&act(&Msg::SaveReplay), "default", "", busy, html! {
                    (t.s("replay-save", "Save replay"))
                }))
                @if let Saving::Failed(why) = &self.saving {
                    p role="alert" class="text-sm text-site-danger" {
                        (why.as_deref().unwrap_or_else(|| t.s("replay-save-failed", "Could not save the replay.")))
                    }
                }
            }
        }
    }

    fn fewest_view(&self) -> Html {
        let t = use_t("lights-out-replays");
        html! {
            section data-key="fewest" aria-labelledby="lights-out-fewest-h" class="mt-6" {
                h2 id="lights-out-fewest-h" class="t-heading" { (t.s("fewest-moves-today", "Fewest moves today")) }
                @match &self.fewest {
                    Fewest::Unasked | Fewest::Pending => {
                        div role="status" class="py-3" {
                            span class="inline-block size-4 shrink-0 animate-spin rounded-full border-2 border-current border-t-transparent align-middle text-site-accent opacity-80 motion-reduce:animate-none"
                                role="status" aria-label=(t.s("fewest-loading", "Loading replays")) {}
                        }
                    }
                    Fewest::Failed => {
                        p role="alert" class="t-body py-3 text-site-text-muted" { (t.s("fewest-error", "Could not load the replays.")) }
                    }
                    Fewest::Ready(items) if items.is_empty() => {
                        p class="t-body py-3 text-site-text-muted" { (t.s("fewest-empty", "No replays of today's puzzle yet")) }
                    }
                    Fewest::Ready(items) => {
                        ul {
                            @for r in items {
                                @let author = r.author.name.as_deref().or(r.author.handle.as_deref()).unwrap_or_else(|| t.s("fewest-someone", "Someone"));
                                li class="border-b border-site-border" {
                                    a href={ "/replays/" (r.id) } class="flex min-h-11 items-center justify-between gap-3 py-3"
                                        aria-label=(t.with("fewest-row-aria", "Watch the replay by {{author}}", &[("author", &author)])) {
                                        bdi class="t-body" dir="auto" { (author) }
                                        span class="t-meta" {
                                            (t.count("fewest-moves", "{{count}} move", "{{count}} moves", r.score.unwrap_or(0.0) as i64))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn past_view(&self) -> Html {
        let t = use_t("c-lights-out");
        let save = self.kept(SAVE).and_then(|text| Save::read(&text));
        html! {
            div data-key="past" class="mt-6 flex flex-col gap-3" {
                button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::History))
                    aria-expanded=(if self.history { "true" } else { "false" })
                    class={ (shell::BUTTON) " " (shell::DEFAULT) " " (shell::MEDIUM) " w-full" } {
                    (Icon::Calendar.draw("size-4 shrink-0"))
                    (t.s("past-puzzles-btn", "Past Puzzles"))
                    @if self.history { (Icon::ChevronUp.draw("size-4 shrink-0")) } @else { (Icon::ChevronDown.draw("size-4 shrink-0")) }
                }
                @if self.history {
                    div class="overflow-hidden" {
                        ul class="surface-card flex flex-col gap-2 rounded-site p-4" {
                            @for i in 1..=shell::PAST_DAYS {
                                @let day = self.today.add(-i);
                                @let key = day.key();
                                @let had = save.as_ref().filter(|s| s.date_key == key && s.solved);
                                li class="flex items-center justify-between gap-3 rounded-site-sm bg-site-bg-subtle px-3 py-2" {
                                    div class="flex items-center gap-3" {
                                        span class="font-mono text-sm text-site-text-muted" { (key) }
                                        span class="text-xs text-site-text-muted" { (Shape::of_day(day).name()) }
                                    }
                                    div class="flex items-center gap-2" {
                                        @if let Some(save) = had {
                                            @let dnf = save.dnf == Some(true);
                                            @if let Some(optimal) = save.optimal_moves {
                                                @let rated = share::rating(save.moves as i64, optimal as i64, dnf);
                                                span class="text-xs" title=(rated.0) { (rated.1) }
                                            }
                                            span class={ "font-mono text-sm font-semibold " (if dnf { "text-site-danger" } else { "text-site-text" }) } {
                                                @if dnf { "DNF" } @else {
                                                    (t.count("moves-count", "{{count}} move", "{{count}} moves", save.moves as i64))
                                                }
                                            }
                                        } @else {
                                            (shell::button(&act(&Msg::Pick(key.clone())), "sm", "", false, html! {
                                                (Icon::Play.draw("size-4 shrink-0"))
                                                (t.s("play-btn", "Play"))
                                            }))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `resultJson` as the page writes it: an optimum that is not known is `null`.
fn shapes_json(moves: f64, hint_used: bool, dnf: bool, optimal: Option<f64>) -> Raw {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Result {
        moves: f64,
        hint_used: bool,
        dnf: bool,
        optimal_moves: Option<f64>,
    }
    persist::raw(&Result { moves, hint_used, dnf, optimal_moves: optimal })
}

impl Game for LightsOut {
    const ID: &'static str = "daily-puzzles";
    const NAME: &'static str = "Lights Out";
    type Msg = Msg;

    fn new(start: &Start, cx: &mut Cx<Msg>) -> Self {
        let today = seed::today(cx.clock);
        let kept = [SAVE, HINTS, HISTORY].into_iter().filter_map(|key| Some((key, start.read(key)?))).collect();
        let signed_in = start.user.is_some();
        let mut game = Self {
            today,
            day: today,
            signed_in,
            store: Store::load(start),
            kept,
            shape: Shape::of_day(today),
            grid: Grid::new(),
            before: Vec::new(),
            log: Vec::new(),
            began: None,
            solve_ms: 0.0,
            moves: 0.0,
            solved: false,
            gave_up: false,
            hints: 0,
            hinted: None,
            hint_count: 0,
            best: None,
            optimal: None,
            history: false,
            board: Board::new(signed_in),
            copying: Copying::default(),
            server_streak: 0,
            asked_stats: false,
            fewest: Fewest::Unasked,
            saving: Saving::No,
        };
        game.open(today, cx);
        game.settle(cx);
        game
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        self.take(msg, cx);
        self.settle(cx);
    }

    fn view(&self) -> Html {
        let t = use_t("c-lights-out");
        let maker = use_t("lights-out-maker");
        let today = self.day == self.today;
        let date = self.date();
        let history = self.kept(HISTORY).and_then(|text| json::read::<Vec<Raw>>(&text)).unwrap_or_default();
        let lights: Vec<persist::LightsOutDay> = history
            .iter()
            .filter_map(|raw| {
                let of = Obj::read(&raw.0)?;
                Some(persist::LightsOutDay {
                    date_key: text_of(&of, "dateKey")?,
                    moves: persist::finite(&of, "moves"),
                    dnf: persist::truth(&of, "dnf"),
                })
            })
            .collect();
        let streak = stats::mode_streak(&stats::local_rows(&self.store, &lights), LIGHTS_OUT, self.today)
            .max(self.server_streak);
        let when = if today { t.s("daily-puzzle", "Daily puzzle") } else { t.s("past-puzzle", "Past puzzle") };
        let used = self.hints;
        let subtitle = html! { (when) " · " (date) " · " (self.shape.name()) };
        shell::page(
            false,
            html! {
                (shell::header(Some(Icon::Sparkles.draw("")), t.s("lights-out-title", "Lights Out"), Some(subtitle), html! {
                    @if !today {
                        (shell::button(&act(&Msg::Pick(self.today.key())), "sm", "", false, html! {
                            (Icon::ArrowLeft.draw("size-4 shrink-0"))
                            (t.s("back-to-todays-puzzle", "Back to today's puzzle"))
                        }))
                    }
                    (shell::notice(Tone::Accent, Some(t.s("goal-label", "Goal: Turn off every light")), Some(html! {
                        (t.s("goal-description", "Tap a light to toggle it and its neighbors. Fewer moves = better."))
                    })))
                }))
                div data-key="play" class="flex flex-col gap-4" {
                    div class="flex flex-wrap items-center justify-center gap-x-6 gap-y-2" {
                        div class="flex items-center gap-2" {
                            span class="text-sm text-site-text-muted" { (t.s("moves-label", "Moves")) }
                            span class="font-mono font-semibold text-site-text" { (leaderboard::whole(self.moves)) }
                        }
                        @if let Some(best) = self.best {
                            div class="flex items-center gap-2" {
                                (Icon::Trophy.draw("size-4 text-site-warning"))
                                span class="text-sm text-site-text-muted" { (t.s("best-label", "Best")) }
                                span class="font-mono font-semibold text-site-text" { (leaderboard::whole(best)) }
                            }
                        }
                        div class="flex items-center gap-2 text-sm text-site-text-muted" {
                            (Icon::Lightbulb.draw("size-4"))
                            span { (t.with("hints-used", "{{hintsUsed}}/3 hints", &[("hintsUsed", &used)])) }
                        }
                    }
                    div class="surface-panel mx-auto w-full max-w-xs rounded-site p-5" {
                        (self.grid_view())
                        p id="lights-out-hint" class="sr-only" { (t.s("hint-described", "Suggested next move.")) }
                    }
                    div class="flex flex-wrap items-center justify-center gap-2" {
                        button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::Hint))
                            disabled[self.solved || used >= 3] title=(t.s("hint-title", "Highlight next move (3 per day)"))
                            class={ (shell::BUTTON) " " (shell::DEFAULT) " " (shell::MEDIUM) } {
                            (Icon::Lightbulb.draw("size-4 shrink-0")) (t.s("hint-btn", "Hint"))
                        }
                        @if used >= 3 && !self.solved {
                            button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::GiveUp))
                                title=(t.s("give-up-title", "End puzzle with DNF"))
                                class={ (shell::BUTTON) " border-site-danger/50 bg-site-surface text-site-danger hover:bg-site-bg-subtle " (shell::MEDIUM) } {
                                (Icon::Flag.draw("size-4 shrink-0")) (t.s("give-up-btn", "Give up?"))
                            }
                        }
                        button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::Undo))
                            disabled[self.solved || self.before.is_empty()] title=(t.s("undo-title", "Take back your last move"))
                            class={ (shell::BUTTON) " " (shell::DEFAULT) " " (shell::MEDIUM) } {
                            (Icon::Undo.draw("size-4 shrink-0")) (t.s("undo-btn", "Undo"))
                        }
                        button type="button" data-slot="button" data-variant="default" data-do=(act(&Msg::Restart))
                            disabled[self.solved] title=(t.s("restart-title", "Restart this puzzle"))
                            class={ (shell::BUTTON) " " (shell::DEFAULT) " " (shell::MEDIUM) } {
                            (Icon::Restart.draw("size-4 shrink-0")) (t.s("restart-btn", "Restart"))
                        }
                    }
                    div class="flex flex-wrap items-center justify-center gap-2 border-t border-site-border pt-4" {
                        (shell::button_link("/lights-out/new", "default", "", html! { (maker.s("make-board", "Make a board")) }))
                        (shell::button_link("/lights-out/boards", "default", "", html! { (maker.s("members-boards", "Members' boards")) }))
                    }
                }
                @if self.solved { div data-key="result" { (self.result_view(streak)) } }
                @if today && self.solved && !self.gave_up { (self.fewest_view()) }
                (self.board.view(&|m| act(&Msg::Board(m)), "mt-6"))
                (self.past_view())
            },
        )
    }

    fn key(&self, _: &Key) -> Option<Msg> {
        None
    }
}
