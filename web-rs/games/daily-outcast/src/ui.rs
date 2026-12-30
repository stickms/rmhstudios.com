//! The five rounds on the page (`OutcastGame.tsx`).

use daily::icons::Icon;
use daily::persist::{self, PuzzleResult, shapes};
use daily::seed::Day;
use daily::shell::{self, On, Page, Puzzle, Stat, Tone};
use daily::{leaderboard, leaderboard::Run, share};
use kit::{Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::{self, MAX_SCORE, Round};

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    Pick(usize),
    Next,
}

#[derive(Debug)]
pub struct Outcast {
    pub puzzle: engine::Puzzle,
    day: Day,
    round: usize,
    correct: Vec<bool>,
    selected: Vec<String>,
    revealed: bool,
    picked: Option<String>,
    completed: bool,
    /// A score saved with no answers (another device).
    elsewhere: Option<f64>,
}

fn tag(difficulty: &str) -> Html {
    let tone = match difficulty {
        "easy" => Tone::Success,
        "hard" => Tone::Warning,
        "expert" | "nightmare" => Tone::Danger,
        _ => Tone::Neutral,
    };
    shell::badge(tone, true, difficulty)
}

impl Outcast {
    fn score(&self) -> f64 {
        self.elsewhere.unwrap_or_else(|| engine::score(&self.correct) as f64)
    }

    /// What `resultJson` holds, and the half-played save.
    fn saved(&self) -> shapes::Outcast {
        shapes::Outcast { correct_rounds: self.correct.clone(), selected_names: self.selected.clone() }
    }
}

impl Puzzle for Outcast {
    const MODE: &'static str = "outcast";
    const NAME: &'static str = "Outcast";
    const EMOJI: &'static str = "🎭";
    const PROGRESS: bool = true;
    type Msg = Msg;

    fn new(day: Day, data: Option<&str>) -> Self {
        let puzzle = data
            .and_then(json::read::<engine::Puzzle>)
            .filter(|p| p.rounds.len() == 5)
            .unwrap_or_else(|| engine::generate(day));
        Self {
            puzzle,
            day,
            round: 0,
            correct: Vec::new(),
            selected: Vec::new(),
            revealed: false,
            picked: None,
            completed: false,
            elsewhere: None,
        }
    }

    fn restore(&mut self, result: &PuzzleResult) -> bool {
        if shapes::Outcast::has(&result.result_json) {
            let saved = shapes::Outcast::read(&result.result_json);
            self.correct = saved.correct_rounds;
            self.selected = saved.selected_names;
        } else {
            self.elsewhere = Some(result.score);
        }
        self.round = 5;
        self.completed = true;
        true
    }

    fn resume(&mut self, saved: shapes::Outcast) {
        let n = saved.correct_rounds.len();
        if n == 0 || n > 5 {
            return;
        }
        self.round = n - 1;
        self.revealed = true;
        self.picked = saved.selected_names.get(n - 1).cloned();
        self.correct = saved.correct_rounds;
        self.selected = saved.selected_names;
    }

    fn update(&mut self, msg: Msg, on: &mut On<Msg>) {
        match msg {
            Msg::Pick(i) => {
                if self.revealed || self.completed {
                    return;
                }
                let Some(round) = self.puzzle.rounds.get(self.round) else { return };
                let Some(name) = round.items.get(i).map(|item| item.name.clone()) else { return };
                self.correct.push(name == round.solution.outcast_name);
                self.selected.push(name.clone());
                self.picked = Some(name);
                self.revealed = true;
                on.progress(Some(self.saved()));
            }
            Msg::Next => {
                if !self.revealed || self.completed {
                    return;
                }
                if self.round < 4 {
                    self.round += 1;
                    self.revealed = false;
                    self.picked = None;
                } else {
                    self.completed = true;
                    on.progress(None);
                    on.finish(Self::MODE, self.score(), None, &self.saved());
                }
            }
        }
    }

    fn view(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let number = page.number();
        let subtitle = t.with(
            "outcast-subtitle",
            "{{dateKey}} · Puzzle #{{puzzleNumber}} · Five rounds — spot the odd one out",
            &[("dateKey", &page.date), ("puzzleNumber", &number)],
        );
        html! {
            (shell::header(Some(html! { "🎭" }), t.s("outcast-title", "Outcast"), Some(html! { (subtitle) }), html! {}))
            @if let Some(round) = self.puzzle.rounds.get(self.round).filter(|_| !self.completed) {
                (self.board(round))
            } @else if let Some(score) = self.elsewhere {
                (shell::played_elsewhere(score, None))
            } @else {
                (self.results(page))
            }
        }
    }

    fn run(&self) -> Option<Run> {
        self.completed.then(|| {
            let result = self.elsewhere.is_none().then(|| persist::raw(&self.saved()));
            shell::run(self.score(), result, None)
        })
    }

    fn share(&self) -> String {
        share::outcast(self.day.puzzle_number(), &self.correct, self.score() as i64, MAX_SCORE)
    }
}

impl Outcast {
    fn board(&self, round: &Round) -> Html {
        let t = use_t("c-daily-puzzles");
        let shared = t.s("shared-trait-label", "Shared trait:");
        let wrong = self.picked.as_deref() != Some(round.solution.outcast_name.as_str());
        html! {
            div data-key={ "round-" (self.round) } class="flex flex-col gap-4" {
                div class="flex items-center justify-between gap-3" {
                    div class="flex items-center gap-2" {
                        h2 class="text-lg font-semibold text-site-text" {
                            (t.with("round-progress", "Round {{current}}/5", &[("current", &(self.round + 1))]))
                        }
                        (tag(&round.difficulty))
                    }
                    div class="flex items-center gap-2" aria-hidden="true" {
                        @for i in 0..5 {
                            div class={ "size-2.5 rounded-full transition-colors duration-site-fast "
                                (match self.correct.get(i) {
                                    Some(true) => "bg-site-success",
                                    Some(false) => "bg-site-danger",
                                    None if i == self.round => "bg-site-text",
                                    None => "bg-site-border",
                                }) } {}
                        }
                    }
                }
                p class="text-center text-sm text-site-text-muted" { (t.s("tap-outcast-prompt", "Four of these share a trait. Tap the outcast.")) }
                div class="grid grid-cols-2 gap-3 sm:grid-cols-3" {
                    @for (i, item) in round.items.iter().enumerate() {
                        @let selected = self.picked.as_deref() == Some(item.name.as_str());
                        @let outcast = round.solution.outcast_name == item.name;
                        @let card = if !self.revealed { "surface-press border-transparent" }
                            else if selected && outcast { Tone::Success.tint() }
                            else if selected { Tone::Danger.tint() }
                            else if outcast { Tone::Warning.tint() }
                            else { "border-transparent opacity-60" };
                        button type="button" data-do=(shell::own(&Msg::Pick(i))) disabled[self.revealed]
                            class={ "surface-card flex min-h-24 flex-col items-center justify-center gap-2 rounded-site border px-3 py-3 transition-colors duration-site-fast disabled:cursor-default " (card) } {
                            span aria-hidden="true" class="text-3xl" { (item.emoji) }
                            span class="text-sm font-medium text-site-text" { (item.name) }
                            @if self.revealed && selected && outcast {
                                span class="text-xs font-medium text-site-success" { (t.s("badge-outcast-correct", "✓ Outcast")) }
                            }
                            @if self.revealed && selected && !outcast {
                                span class="text-xs font-medium text-site-danger" { (t.s("badge-your-pick-wrong", "✗ Your pick")) }
                            }
                            @if self.revealed && !selected && outcast {
                                span class="text-xs font-medium text-site-warning" { (t.s("badge-outcast-missed", "← Outcast")) }
                            }
                        }
                    }
                }
                @if self.revealed {
                    div class="flex flex-col gap-3" {
                        (shell::section(None, None, html! {
                            p role="status" class="text-sm font-medium text-site-text" {
                                @if wrong {
                                    (t.with("wrong-outcast-was", "❌ Wrong — the outcast was {{name}}", &[("name", &round.solution.outcast_name)]))
                                } @else {
                                    (t.s("correct", "✅ Correct!"))
                                }
                            }
                            p class="text-sm text-site-text-muted" {
                                span class="font-medium text-site-text" { (shared) }
                                " " (round.solution.shared)
                            }
                            @if wrong {
                                p class="text-sm text-site-text-muted" {
                                    span class="font-medium text-site-text" { (t.s("red-herring-label", "Red herring:")) }
                                    " " (round.solution.red_herring)
                                }
                            }
                        }))
                        (shell::button(&shell::own(&Msg::Next), "lg", "w-full", false, html! {
                            @if self.round < 4 {
                                (t.s("next-round", "Next Round"))
                                (Icon::ArrowRight.draw("size-4 shrink-0"))
                            } @else {
                                (t.s("see-results", "See Results"))
                                (Icon::Trophy.draw("size-4 shrink-0"))
                            }
                        }))
                    }
                }
            }
        }
    }

    fn results(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let perfect = self.correct.iter().all(|&c| c);
        let score = leaderboard::whole(self.score());
        let title = format!("{score} / {MAX_SCORE}");
        let shared = t.s("shared-trait-label", "Shared trait:");
        let stats = self
            .correct
            .iter()
            .enumerate()
            .map(|(i, &c)| Stat::new(html! { (if c { "✅" } else { "❌" }) }, format!("R{}", i + 1)))
            .collect();
        shell::stack(html! {
            (shell::result_card(
                if perfect { Tone::Success } else { Tone::Neutral },
                None,
                &title,
                perfect.then(|| html! { (t.s("perfect-streak-bonus", "Perfect! +25 streak bonus")) }),
                stats,
            ))
            @for (i, r) in self.puzzle.rounds.iter().enumerate() {
                @let right = self.correct.get(i) == Some(&true);
                @let pick = self.selected.get(i);
                (shell::section(None, None, html! {
                    div class="flex items-center justify-between gap-2" {
                        div class="flex items-center gap-2" {
                            h3 class="site-section-label" { (t.with("round-label", "Round {{num}}", &[("num", &(i + 1))])) }
                            (tag(&r.difficulty))
                        }
                        span aria-hidden="true" class="text-sm" { (if right { "✅" } else { "❌" }) }
                    }
                    div class="flex flex-wrap gap-2" {
                        @for item in &r.items {
                            @let outcast = item.name == r.solution.outcast_name;
                            @let picked = pick == Some(&item.name);
                            @let (class, label) = match (outcast, picked) {
                                (true, true) => (Tone::Success.tint(), Some(t.s("badge-outcast-correct", "✓ Outcast"))),
                                (false, true) => (Tone::Danger.tint(), Some(t.s("badge-your-pick-wrong", "✗ Your pick"))),
                                (true, false) => (Tone::Warning.tint(), Some(t.s("badge-outcast-missed", "← Outcast"))),
                                (false, false) => ("border-site-border bg-site-bg-subtle", None),
                            };
                            div class={ "inline-flex items-center gap-2 rounded-site-sm border px-3 py-1 text-sm text-site-text " (class) } {
                                span aria-hidden="true" { (item.emoji) }
                                span class="font-medium" { (item.name) }
                                @if let Some(label) = label { span class="text-xs font-medium" { (label) } }
                            }
                        }
                    }
                    div class="flex flex-col gap-1 text-xs text-site-text-muted" {
                        p {
                            span class="font-medium text-site-text" { (shared) }
                            " " (r.solution.shared)
                        }
                        @if !right {
                            p {
                                span class="font-medium text-site-text" { (t.s("red-herring-label", "Red herring:")) }
                                " " (r.solution.red_herring)
                            }
                        }
                    }
                }))
            }
            (page.share_row(Some(t.s("share-results", "Share Results"))))
        })
    }
}
