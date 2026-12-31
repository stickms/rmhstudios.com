//! `strategies/puzzles/$mode.tsx`, `useDoctrinePuzzleState.ts`, `puzzle-shell.tsx` and `result-card.tsx`. The answer is
//! the server's to judge: the page has no solution.

use kit::{Answer, Cx, Html, T, act, html, use_t};
use serde::Serialize;

use super::api::{Content, Puzzle, Refused, Submission, Submitted};
use super::parts::icon;
use super::{Doctrine, Msg, What, ask, sfx};
use crate::engine::{self, fixed1};
use crate::host;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Playing,
    Submitting,
    Complete,
    Failed,
    Expired,
}

/// One go at one puzzle.
#[derive(Debug, Default)]
pub struct Player {
    pub phase: Phase,
    pub result: Option<Submission>,
    pub error: Option<String>,
    pub attempts: i64,
    /// The suspect or word picked.
    pub picked: Option<String>,
    /// The items or the chain's middle as they stand now, and whether anything was moved.
    pub order: Vec<String>,
    moved: bool,
    /// The item a finger or mouse holds.
    pub held: Option<usize>,
    /// `performance.now()` when it began.
    pub began: f64,
    /// A puzzle asked for by "Play Again", in place of the day's.
    pub replay: Option<Puzzle>,
    /// How many goes there have been: an answer for an earlier one is dropped.
    pub start: u32,
    /// The day's puzzle this go was set up for.
    pub of: String,
}

impl Player {
    /// A new go: nothing picked, the items as the puzzle gives them.
    fn begin(&mut self, puzzle: &Puzzle, now: f64) {
        let replay = self.replay.take();
        *self = Self { start: self.start + 1, replay, began: now, of: puzzle.id.clone(), ..Self::default() };
        let data = &puzzle.data;
        self.order = if data.items.is_empty() { data.scrambled.clone() } else { data.items.clone() };
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum Said {
    Word(String),
    Order(Vec<String>),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Submit {
    puzzle_id: String,
    answer: Said,
    time_ms: i64,
    attempts: i64,
}

impl Doctrine {
    pub(crate) fn puzzle(&self) -> Option<&Puzzle> {
        let super::Route::Play(mode) = &self.route else { return None };
        self.player.replay.as_ref().or_else(|| self.today.had()?.iter().find(|p| p.mode.to_lowercase() == *mode))
    }

    /// The go belongs to the puzzle on the page: a new one begins with it.
    pub(crate) fn settle(&mut self, now: f64) {
        if let Some(puzzle) = self.puzzle()
            && puzzle.id != self.player.of
        {
            let puzzle = puzzle.clone();
            self.player.begin(&puzzle, now);
        }
    }

    /// What would be sent now. A chain is answered as it stands, a spectrum once it was moved.
    fn answer(&self) -> Option<Said> {
        let super::Route::Play(mode) = &self.route else { return None };
        let puzzle = self.puzzle()?;
        match mode.as_str() {
            "chainlink" => {
                let chain = [&puzzle.data.start].into_iter().chain(&self.player.order).chain([&puzzle.data.end]);
                Some(Said::Order(chain.cloned().collect()))
            }
            "spectrum" => self.player.moved.then(|| Said::Order(self.player.order.clone())),
            _ => self.player.picked.clone().map(Said::Word),
        }
    }

    pub(crate) fn select(&mut self, name: String) {
        self.player.picked = Some(name);
    }

    pub(crate) fn reorder(&mut self, from: usize, to: usize) {
        if from < self.player.order.len() && to < self.player.order.len() {
            let moved = self.player.order.remove(from);
            self.player.order.insert(to, moved);
            self.player.moved = true;
        }
    }

    pub(crate) fn submit(&mut self, cx: &mut Cx<Msg>) {
        let (Some(puzzle), Some(answer)) = (self.puzzle(), self.answer()) else { return };
        if self.player.phase != Phase::Playing {
            return;
        }
        if self.sahur_active {
            cx.play(sfx::tung());
        }
        let body = Submit {
            puzzle_id: puzzle.id.clone(),
            answer,
            time_ms: (cx.now - self.player.began).round().max(0.0) as i64,
            attempts: self.player.attempts + 1,
        };
        let path =
            if self.player.replay.is_some() { "/api/doctrine/puzzles/replay" } else { "/api/doctrine/puzzles/submit" };
        self.player.phase = Phase::Submitting;
        self.player.attempts += 1;
        let start = self.player.start;
        cx.send("POST", path, Some(&body), move |answer| Msg::Answered(What::Submitted(start), answer));
    }

    pub(crate) fn submitted(&mut self, start: u32, answer: Answer, cx: &mut Cx<Msg>) {
        if start != self.player.start {
            return;
        }
        if answer.ok() {
            if let Some(Submitted { submission }) = answer.found() {
                self.player.phase = if submission.correct { Phase::Complete } else { Phase::Playing };
                if submission.correct {
                    cx.play(sfx::success());
                }
                self.player.result = Some(submission);
                return;
            }
        } else {
            let status = answer.status;
            let said = kit::json::read::<Refused>(&answer.text).and_then(|r| r.error);
            if status == 410 {
                (self.player.phase, self.player.error) = (Phase::Expired, said);
                return;
            }
            if status == 409 {
                self.player.error = Some("Already completed today. Try playing again for reduced XP!".into());
                self.player.phase = Phase::Complete;
                return;
            }
            self.player.error = said;
        }
        self.player.error.get_or_insert_with(|| "Submission failed".into());
        self.player.phase = Phase::Failed;
    }

    pub(crate) fn play_again(&mut self, cx: &mut Cx<Msg>) {
        let super::Route::Play(mode) = &self.route else { return };
        let path = ["/api/doctrine/puzzles/replay?mode=", &super::encode(mode)].concat();
        let Some(puzzle) = self.puzzle().cloned() else { return };
        self.player.begin(&puzzle, cx.now);
        let start = self.player.start;
        ask(cx, &path, What::Replay(start));
    }

    pub(crate) fn replayed(&mut self, start: u32, answer: Answer) {
        if start != self.player.start {
            return;
        }
        // When there is no new one, the day's again.
        self.player.replay = answer.found();
        self.player.of = String::new();
    }

    pub(crate) fn share(&mut self, cx: &mut Cx<Msg>) {
        let super::Route::Play(mode) = &self.route else { return };
        let (Some(puzzle), Some(result)) = (self.puzzle(), &self.player.result) else { return };
        let date = engine::utc_day(cx.clock);
        host::share(&engine::share_text(mode, result.correct, result.score, 0.0, puzzle.difficulty, &date));
    }
}

fn mode_color(mode: &str) -> Option<&'static str> {
    Some(match mode {
        "alibi" => "#EF4444",
        "spectrum" => "#8B5CF6",
        "outcast" => "#22C55E",
        "chainlink" => "#3B82F6",
        "impostor" => "#F59E0B",
        _ => return None,
    })
}

fn countdown(it: &Doctrine, resets_at: &str) -> Html {
    let c = use_t("c-doctrine");
    let left = engine::instant(resets_at).and_then(|target| engine::countdown(target, it.now));
    html! {
        @if let Some(left) = left {
            div class="inline-flex items-center gap-1" {
                span class="text-xs text-white/60 me-1" { (c.s("resets-in", "Resets in")) }
                span class="font-mono text-sm tabular-nums text-white/80" { (engine::clock(left)) }
            }
        } @else {
            span class="font-mono text-sm" style="color: var(--doctrine-accent, #F97316)" { (c.s("now", "NOW")) }
        }
    }
}

pub fn page(it: &Doctrine, mode: &str) -> Html {
    let t = use_t("r-strategies");
    let c = use_t("c-doctrine");
    let Some(puzzle) = it.puzzle() else {
        return html! {
            div class="min-h-dvh flex flex-col items-center justify-center gap-4" style="background: var(--doctrine-bg-primary)" {
                p class="text-sm text-white/60" role="status" { (t.s("loading-puzzle", "Loading puzzle...")) }
                a href="/strategies/puzzles" class="min-h-11 flex items-center text-sm text-white/60" {
                    (c.s("back-to-puzzles", "Back to Puzzles"))
                }
            }
        };
    };
    let player = &it.player;
    let phase = player.phase;
    let color = mode_color(mode).unwrap_or("var(--doctrine-accent, #F97316)");
    html! {
        div class="min-h-dvh flex flex-col dc-arrive" data-key=([&puzzle.id, "-", &player.start.to_string()].concat())
            style="background: var(--doctrine-bg-primary, #0A0A0B)" {
            div class="flex items-center justify-between px-3 md:px-4 py-1 shrink-0" style="border-bottom: 1px solid rgba(255,255,255,0.06)" {
                div class="flex items-center gap-2 md:gap-3" {
                    a href="/strategies/puzzles" aria-label=(c.s("back-to-puzzles", "Back to Puzzles"))
                        class="text-white/50 hover:text-white/80 transition-colors size-11 -ms-2 flex items-center justify-center" {
                        (icon("arrow-left", 16, "rtl:-scale-x-100", ""))
                    }
                    span class="text-sm md:text-xs font-mono font-bold uppercase" style=(["color: ", color].concat()) { (mode) }
                    @if player.replay.is_some() {
                        span class="flex items-center gap-1 text-xs font-mono text-white/50 bg-white/5 px-1.5 py-0.5 rounded" {
                            (icon("rotate", 10, "", "")) " " (c.s("replay", "REPLAY"))
                        }
                    }
                    div class="flex gap-0.5" {
                        @for dot in 0..5 {
                            div class="w-1.5 h-1.5 rounded-full" style=(["background: ", if dot < puzzle.difficulty { color } else { "rgba(255,255,255,0.1)" }].concat()) {}
                        }
                    }
                }
                div class="flex items-center gap-2 md:gap-4" {
                    @if it.sahur_active {
                        span class="flex items-center gap-1 text-xs font-bold text-amber-400 animate-pulse" {
                            (icon("zap", 12, "", "")) " " (c.s("sahur-xp-bonus", "3x XP"))
                        }
                    }
                    @if player.attempts > 0 {
                        span class="text-xs text-white/50 font-mono" {
                            (c.count("attempt-count", "{{count}} attempt", "{{count}} attempt", player.attempts))
                        }
                    }
                    (countdown(it, &puzzle.resets_at))
                }
            }
            div class="flex-1 flex items-center justify-center" {
                div class="w-full max-w-lg mx-auto px-4 py-8 space-y-6" {
                    @if !matches!(phase, Phase::Complete | Phase::Expired) {
                        (content(mode, &puzzle.data, player, t))
                    }
                    @if phase == Phase::Playing && it.answer().is_some() {
                        button type="button" data-do=(act(&Msg::Submit))
                            class="w-full py-3 rounded-lg text-base md:text-sm font-bold transition hover:brightness-110 active:scale-[0.98] min-h-11"
                            style="background: var(--doctrine-accent, #F97316); color: #000" {
                            (t.s("submit", "SUBMIT"))
                        }
                    }
                    @if phase == Phase::Submitting {
                        div class="text-center text-sm text-white/60" role="status" { (t.s("submitting", "Submitting...")) }
                    }
                    @if let (Phase::Complete, Some(result)) = (phase, &player.result) {
                        (result_card(mode, result, puzzle.difficulty, player))
                        div class="flex gap-3" {
                            a href="/strategies/puzzles" class="flex-1 py-3 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 min-h-11 transition-colors hover:bg-white/10"
                                style="background: var(--doctrine-bg-secondary); border: 1px solid rgba(255,255,255,0.06); color: var(--doctrine-text-primary, #fff)" {
                                (icon("arrow-left", 16, "rtl:-scale-x-100", ""))
                                (t.s("back-to-puzzles", "Back to Puzzles"))
                            }
                            button type="button" data-do=(act(&Msg::PlayAgain))
                                class="flex-1 py-3 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 min-h-11 transition hover:brightness-110"
                                style="background: var(--doctrine-accent, #F97316); color: #000" {
                                (icon("rotate", 16, "", ""))
                                (t.s("play-again", "Play Again"))
                            }
                        }
                    }
                    @if let Some(error) = &player.error {
                        p class="text-sm text-center" role="alert" style="color: var(--doctrine-error)" { (error) }
                    }
                    @if phase == Phase::Expired {
                        div class="text-center py-8 space-y-4" {
                            p class="text-lg font-bold text-white/60" { (t.s("times-up", "Time's Up")) }
                            p class="text-sm text-white/50 mt-1" { (t.s("puzzle-expired", "This puzzle has expired.")) }
                            button type="button" data-do=(act(&Msg::PlayAgain))
                                class="px-6 py-3 rounded-lg text-base md:text-sm font-medium min-h-11 transition hover:brightness-110"
                                style="background: var(--doctrine-accent, #F97316); color: #000" {
                                (icon("rotate", 16, "inline me-2", ""))
                                (t.s("play-new-puzzle", "Play a New Puzzle"))
                            }
                        }
                    }
                }
            }
            @if phase == Phase::Complete {
                div class="p-4 text-center" style="border-top: 1px solid rgba(255,255,255,0.06)" {
                    p class="text-sm text-green-400 font-medium" { (c.s("puzzle-complete", "Puzzle Complete")) }
                }
            }
        }
    }
}

/// A suspect, a word or a definition to pick.
fn choice(player: &Player, name: &str, class: &str, outline: bool, inside: Html) -> Html {
    let picked = player.picked.as_deref() == Some(name);
    let class = [class, if picked { " ring-2" } else { " hover:bg-white/5" }].concat();
    let ground = if picked { "var(--doctrine-accent-muted)" } else { "var(--doctrine-bg-secondary)" };
    let outline = if outline { "; outline-color: var(--doctrine-accent)" } else { "" };
    let style = ["background: ", ground, "; border: 1px solid rgba(255,255,255,0.06)", outline].concat();
    html! {
        button type="button" data-key=(name) aria-pressed=(if picked { "true" } else { "false" })
            data-do=(act(&Msg::Select(name.into()))) class=(class) style=(style) {
            (inside)
        }
    }
}

fn prompt(text: &str) -> Html {
    html! { p class="text-base md:text-sm text-white/60 text-center" { (text) } }
}

fn content(mode: &str, data: &Content, player: &Player, t: T) -> Html {
    const ROW: &str = "w-full text-start p-4 md:p-3 rounded-lg transition-colors min-h-11";
    match mode {
        "alibi" => html! {
            div class="space-y-3" {
                (prompt(t.s("alibi-prompt", "Who's lying? Tap the suspect whose alibi is contradicted.")))
                @if let Some(evidence) = data.evidence.as_ref().filter(|e| !e.is_empty()) {
                    div class="p-3 rounded-lg text-sm md:text-xs text-amber-300/80 text-center leading-relaxed"
                        style="background: rgba(245,158,11,0.08); border: 1px solid rgba(245,158,11,0.15)" {
                        (evidence)
                    }
                }
                div class="space-y-2" {
                    @for suspect in &data.suspects {
                        (choice(player, &suspect.name, ROW, true, html! {
                            span class="text-base md:text-sm font-semibold text-white/90" { (suspect.name) }
                            p class="text-sm md:text-xs text-white/50 mt-0.5" { "\"" (suspect.claim) "\"" }
                        }))
                    }
                }
            }
        },
        "outcast" => html! {
            div class="space-y-3" {
                (prompt(t.s("outcast-prompt", "Which word doesn't belong?")))
                div class="flex flex-wrap justify-center gap-2" {
                    @for word in &data.words {
                        (choice(player, word, "px-4 py-3 md:py-2 rounded-lg text-base md:text-sm font-medium transition-colors min-h-11", false, html! { (word) }))
                    }
                }
            }
        },
        "impostor" => html! {
            div class="space-y-3" {
                (prompt(t.s("impostor-prompt", "Which word has the wrong definition?")))
                div class="space-y-2" {
                    @for pair in &data.pairs {
                        (choice(player, &pair.word, ROW, false, html! {
                            span class="text-base md:text-sm font-bold text-white/90" { (pair.word) }
                            p class="text-sm md:text-xs text-white/50 mt-0.5" { (pair.definition) }
                        }))
                    }
                }
            }
        },
        "spectrum" => html! {
            div class="space-y-4" {
                p class="text-base md:text-sm text-white/60 text-center" {
                    (icon("arrow-up-down", 14, "inline me-1", ""))
                    (t.with("spectrum-prompt", "Order these items from {{low}} to {{high}}", &[("low", &data.low), ("high", &data.high)]))
                }
                div class="flex justify-between text-xs font-mono text-white/50 px-2" {
                    span { (data.low) }
                    span { (data.high) }
                }
                (sortable(player, true, t))
                p class="text-xs text-white/50 text-center" { (t.s("reorder-hint", "Drag items to reorder, or use the arrows")) }
            }
        },
        "chainlink" => {
            let end = |word: &str, mark: &str| {
                html! {
                    div class="flex items-center gap-3 p-3 md:p-2.5 rounded-lg min-h-11"
                        style="background: var(--doctrine-accent-muted); border: 1px solid var(--doctrine-accent, #F97316)" {
                        span class="text-base md:text-sm font-bold" style="color: var(--doctrine-accent)" { (word) }
                        span class="text-xs font-mono text-white/50 ms-auto" { (mark) }
                    }
                }
            };
            html! {
                div class="space-y-4" {
                    (prompt(&t.with("chainlink-prompt", "Build the chain! Reorder the middle words to connect {{start}} to {{end}}.", &[("start", &data.start), ("end", &data.end)])))
                    (end(&data.start, t.s("chain-start", "START")))
                    (sortable(player, false, t))
                    (end(&data.end, t.s("chain-end", "END")))
                }
            }
        }
        _ => html! {
            div class="text-center py-8" {
                p class="text-sm text-white/60" { (t.s("generic-not-implemented", "Puzzle mode not yet implemented.")) }
                p class="text-xs text-white/50 mt-1" { (t.s("check-back-soon", "Check back soon.")) }
            }
        },
    }
}

/// Words in an order: dragged by the mouse, or moved with their arrows.
fn sortable(player: &Player, numbered: bool, t: T) -> Html {
    const ARROW: &str = "size-11 flex items-center justify-center rounded text-white/60 hover:text-white hover:bg-white/10 disabled:opacity-30 disabled:hover:bg-transparent transition-colors";
    let count = player.order.len();
    let dragging = player.held.is_some();
    html! {
        div class="space-y-1.5" data-up=[dragging.then(|| act(&Msg::Drop))] {
            @for (at, word) in player.order.iter().enumerate() {
                div data-key=(word) data-down=(act(&Msg::Grab(at))) data-over=[dragging.then(|| act(&Msg::Over(at)))]
                    class=(if player.held == Some(at) { "flex items-center gap-2 py-1 ps-3 pe-1 rounded-lg cursor-grabbing select-none transition min-h-11 opacity-50 scale-95" } else { "flex items-center gap-2 py-1 ps-3 pe-1 rounded-lg cursor-grab select-none transition min-h-11" })
                    style="background: var(--doctrine-bg-secondary); border: 1px solid rgba(255,255,255,0.06)" {
                    (icon("grip", 16, "text-white/50 shrink-0", ""))
                    span class="text-base md:text-sm font-medium text-white/90 flex-1" { (word) }
                    @if numbered {
                        span class="text-xs font-mono text-white/50 shrink-0" { (at + 1) }
                    }
                    span class="flex shrink-0 items-center" {
                        button type="button" disabled[at == 0] data-do=(act(&Msg::Move(at, true))) class=(ARROW)
                            aria-label=(t.with("move-up", "Move {{item}} up", &[("item", word)])) {
                            (icon("chevron-up", 16, "", ""))
                        }
                        button type="button" disabled[at + 1 == count] data-do=(act(&Msg::Move(at, false))) class=(ARROW)
                            aria-label=(t.with("move-down", "Move {{item}} down", &[("item", word)])) {
                            (icon("chevron-down", 16, "", ""))
                        }
                    }
                }
            }
        }
    }
}

fn result_card(mode: &str, result: &Submission, difficulty: usize, player: &Player) -> Html {
    let c = use_t("c-doctrine");
    let color = mode_color(mode).unwrap_or("#F97316");
    let replay = player.replay.is_some();
    // React hands the card no time.
    let time = fixed1(0.0);
    let stat = |drawing: &str, value: Html, label: &str| {
        html! {
            div class="text-center" {
                (icon(drawing, 14, "mx-auto text-white/50 mb-1", ""))
                (value)
                p class="text-xs text-white/50" { (label) }
            }
        }
    };
    html! {
        div class="dc-rise w-full max-w-none md:max-w-sm mx-auto p-4 md:p-6 rounded-xl space-y-4"
            style=(["background: linear-gradient(135deg, ", color, "10, var(--doctrine-bg-secondary, #141416)); border: 1px solid ", color, "30"].concat()) {
            div class="text-center" {
                p class="text-xs font-mono uppercase tracking-widest mb-1" style=(["color: ", color].concat()) {
                    (mode)
                    @if replay { " — " (c.s("replay", "REPLAY")) }
                }
                @if replay {
                    p class="text-xs text-white/50 mb-1" { (c.s("replay-xp", "+3 XP (replay)")) }
                }
                p class="text-3xl font-black text-white" {
                    @if result.correct { (result.score) } @else { (c.s("failed", "FAILED")) }
                }
                @if result.correct {
                    p class="text-xs text-white/60 mt-1" { (c.s("points", "points")) }
                }
            }
            div class="grid grid-cols-3 gap-2 md:gap-3" {
                (stat("clock", html! { p class="text-base md:text-sm font-mono text-white/80" { (time) "s" } }, c.s("time", "time")))
                (stat("target", html! { p class="text-base md:text-sm font-mono text-white/80" { (player.attempts) } }, c.s("attempts", "attempts")))
                (stat("trophy", html! {
                    div class="flex justify-center" {
                        @for _ in 0..difficulty { span class="text-sm md:text-xs" style=(["color: ", color].concat()) { "★" } }
                    }
                }, c.s("difficulty", "difficulty")))
            }
            button type="button" data-do=(act(&Msg::Share))
                class="w-full py-3 md:py-2.5 rounded-lg text-base md:text-sm font-medium flex items-center justify-center gap-2 transition hover:brightness-110 min-h-11"
                style=(["background: ", color, "; color: #000"].concat()) {
                (icon("share", 14, "", ""))
                (c.s("share-result", "Share Result"))
            }
            p class="text-center text-xs text-white/50 font-mono" { "RMH STRATEGIES — DOCTRINE ENGINE" }
        }
    }
}
