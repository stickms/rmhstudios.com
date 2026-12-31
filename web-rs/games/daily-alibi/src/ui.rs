//! The case on the page (`AlibiGame.tsx`).

use daily::icons::Icon;
use daily::persist::{PuzzleResult, shapes};
use daily::seed::Day;
use daily::shell::{self, On, Page, Puzzle, Stat, Tone};
use daily::{leaderboard::Run, share};
use kit::{Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::{self, Case};

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    Start,
    /// A second of the clock, of the reading that began then.
    Tick(f64),
    Accuse(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Rules,
    Reading,
    Result,
}

#[derive(Debug)]
pub struct Alibi {
    pub puzzle: engine::Puzzle,
    pub phase: Phase,
    pub case: Case,
    day: Day,
    elsewhere: bool,
    score: f64,
    seconds: i64,
    began: f64,
}

impl Puzzle for Alibi {
    const MODE: &'static str = "alibi";
    const NAME: &'static str = "Alibi";
    const EMOJI: &'static str = "🔍";
    type Msg = Msg;

    fn new(day: Day, data: Option<&str>) -> Self {
        let puzzle = data
            .and_then(json::read::<engine::Puzzle>)
            .filter(|p| !p.suspects.is_empty())
            .unwrap_or_else(|| engine::generate(day));
        Self {
            puzzle,
            phase: Phase::Rules,
            case: Case::default(),
            day,
            elsewhere: false,
            score: 0.0,
            seconds: 0,
            began: 0.0,
        }
    }

    fn restore(&mut self, result: &PuzzleResult) -> bool {
        if shapes::Alibi::has(&result.result_json) {
            let saved = shapes::Alibi::read(&result.result_json);
            self.case = Case { guesses: saved.guesses, solved: saved.solved, failed: saved.failed };
        } else {
            self.elsewhere = true;
        }
        self.score = result.score;
        self.seconds = result.time_seconds.unwrap_or(0.0) as i64;
        self.phase = Phase::Result;
        true
    }

    fn update(&mut self, msg: Msg, on: &mut On<Msg>) {
        match msg {
            Msg::Start => {
                if self.phase == Phase::Rules {
                    self.phase = Phase::Reading;
                    self.began = on.cx.clock;
                    on.later(1000.0, Msg::Tick(self.began));
                }
            }
            Msg::Tick(began) => {
                if self.phase == Phase::Reading && began == self.began {
                    self.seconds = ((on.cx.clock - self.began) / 1000.0).floor() as i64;
                    on.later(1000.0, Msg::Tick(began));
                }
            }
            Msg::Accuse(i) => {
                if self.phase != Phase::Reading {
                    return;
                }
                let Some(name) = self.puzzle.suspects.get(i).map(|s| s.name.clone()) else { return };
                let seconds = ((on.cx.clock - self.began) / 1000.0).floor() as i64;
                if let Some(score) = self.case.accuse(&self.puzzle, &name, seconds) {
                    self.seconds = seconds;
                    self.score = score as f64;
                    self.phase = Phase::Result;
                    on.finish(Self::MODE, self.score, Some(seconds as f64), &self.saved());
                }
            }
        }
    }

    fn view(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let when = if page.today { t.s("daily-puzzle", "Daily puzzle") } else { t.s("past-puzzle", "Past puzzle") };
        let number = page.number();
        html! {
            (shell::header(Some(Icon::Search.draw("")), t.s("alibi-title", "Alibi"),
                Some(html! { (when) " · " (page.date) " · #" (number) }), html! {}))
            @if self.phase == Phase::Rules { (self.rules()) } @else { (self.board()) }
            @if self.phase == Phase::Result {
                @if self.elsewhere {
                    (shell::played_elsewhere(self.score, Some(self.seconds as f64)))
                } @else {
                    (self.result(page))
                }
            }
        }
    }

    fn run(&self) -> Option<Run> {
        (self.phase == Phase::Result).then(|| {
            let result = (!self.elsewhere).then(|| daily::persist::raw(&self.saved()));
            shell::run(self.score, result, Some(Some(self.seconds as f64)))
        })
    }

    fn share(&self) -> String {
        share::alibi(
            self.day.puzzle_number(),
            self.case.solved,
            self.case.guesses.len(),
            self.seconds,
            self.score as i64,
            &self.puzzle.difficulty,
        )
    }
}

impl Alibi {
    /// What `resultJson` holds, in the TypeScript's order.
    fn saved(&self) -> shapes::Alibi {
        shapes::Alibi { guesses: self.case.guesses.clone(), solved: self.case.solved, failed: self.case.failed }
    }

    fn rules(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let rows = [
            (
                Icon::Alert,
                t.s("read-crime-scenario", "Read the crime scenario"),
                t.s("crime-committed-desc", "A crime has been committed. Four suspects have alibis."),
            ),
            (
                Icon::Search,
                t.s("find-contradiction", "Find the contradiction"),
                t.s("contradiction-desc", "Exactly one alibi contains a logical contradiction with the scenario or another alibi."),
            ),
            (
                Icon::Eye,
                t.s("two-guesses", "2 guesses to find the liar"),
                t.s("tap-to-accuse-desc", "Tap a suspect to accuse them. Wrong guess clears them. You're timed — faster solves earn bonus points."),
            ),
        ];
        let points = [
            (t.s("guess-1-correct", "Guess 1 correct:"), t.s("guess-1-pts", "100 pts + time bonus (max 50)")),
            (t.s("guess-2-correct", "Guess 2 correct:"), t.s("guess-2-pts", "50 pts + time bonus (max 25)")),
            (t.s("failed-label", "Failed:"), t.s("failed-pts", "0 pts")),
        ];
        html! {
            div data-key="rules" class="flex flex-col gap-3" {
                (shell::section(None, Some(t.s("how-it-works", "How it works")), html! {
                    ul class="flex flex-col gap-3" {
                        @for (icon, title, desc) in rows {
                            li class="flex items-start gap-3" {
                                span aria-hidden="true" class="mt-0.5 shrink-0 text-site-accent" { (icon.draw("size-5")) }
                                div {
                                    p class="text-sm font-medium text-site-text" { (title) }
                                    p class="text-xs text-site-text-muted" { (desc) }
                                }
                            }
                        }
                    }
                    div class="flex flex-col gap-1 border-t border-site-border pt-3" {
                        @for (label, worth) in points {
                            p class="text-xs text-site-text-muted" {
                                span class="font-medium text-site-text" { (label) }
                                " " (worth)
                            }
                        }
                    }
                }))
                (shell::button(&shell::own(&Msg::Start), "lg", "w-full", false, html! {
                    (Icon::Eye.draw("size-4 shrink-0"))
                    (t.s("start-puzzle", "Start Puzzle"))
                }))
                (shell::footnote(t.s("timer-starts", "Timer starts when you tap this button.")))
            }
        }
    }

    fn board(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let over = self.case.solved || self.case.failed;
        html! {
            div data-key="case" class="flex flex-col gap-3" {
                div class="flex items-center justify-center gap-6" {
                    div class="flex items-center gap-2" {
                        (Icon::Clock.draw("size-4 text-site-text-muted"))
                        span class="font-mono font-semibold text-site-text" { (share::clock(self.seconds)) }
                    }
                    div class="flex items-center gap-2" {
                        span class="text-sm text-site-text-muted" { (t.s("guesses-label", "Guesses")) }
                        span class="font-mono font-semibold text-site-text" { (self.case.guesses.len()) "/2" }
                    }
                }
                section class="surface-panel flex flex-col gap-3 rounded-site px-4 py-4" {
                    h2 class="site-section-label flex items-center gap-2" {
                        (Icon::Alert.draw("size-4 shrink-0 text-site-danger"))
                        (t.s("crime-report", "Crime Report"))
                    }
                    p class="text-sm leading-relaxed text-site-text" { (self.puzzle.scenario) }
                }
                div class="grid grid-cols-1 gap-3 sm:grid-cols-2" {
                    @for (i, suspect) in self.puzzle.suspects.iter().enumerate() {
                        @let guessed = self.case.guesses.contains(&suspect.name);
                        @let guilty = suspect.name == self.puzzle.solution.guilty_name;
                        @let cleared = guessed && !guilty;
                        @let accused = guessed && guilty;
                        @let open = self.phase == Phase::Reading && !over && !guessed;
                        button type="button" data-do=(shell::own(&Msg::Accuse(i))) disabled[!open]
                            class={ "surface-card relative flex flex-col gap-2 rounded-site border px-4 py-3 text-start transition-colors duration-site-fast disabled:cursor-default "
                                (if cleared { "border-site-border" }
                                 else if accused { "border-site-danger/50 bg-site-danger/10" }
                                 else if open { "surface-press cursor-pointer border-transparent" }
                                 else { "border-transparent" }) } {
                            div class="flex items-center justify-between gap-2" {
                                span class="flex min-w-0 items-center gap-2" {
                                    span aria-hidden="true" class="text-2xl" { (suspect.emoji) }
                                    span class="truncate font-semibold text-site-text" { (suspect.name) }
                                }
                                @if cleared { (shell::badge(Tone::Success, false, t.s("cleared", "Cleared"))) }
                                @if accused { (shell::badge(Tone::Danger, false, t.s("guilty", "Guilty"))) }
                            }
                            p class="text-sm leading-relaxed text-site-text-muted" { "\u{201c}" (suspect.alibi) "\u{201d}" }
                        }
                    }
                }
                @if self.phase == Phase::Reading && !over && self.case.guesses.is_empty() {
                    p class="text-center text-sm text-site-text-muted" { (t.s("tap-to-accuse-hint", "Tap a suspect to accuse them.")) }
                }
                @if self.phase == Phase::Reading && !over && self.case.guesses.len() == 1 {
                    p role="status" class="text-center text-sm text-site-text-muted" {
                        (t.s("wrong-guess-hint", "Wrong — that suspect has been cleared. You have 1 guess left."))
                    }
                }
            }
        }
    }

    fn result(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let solved = self.case.solved;
        let guesses = self.case.guesses.len();
        let description = if solved {
            let suffix = if guesses == 1 { "" } else { "es" };
            html! { (t.count("found-liar", "You found the liar in {{count}} guess{{suffix}}.", "You found the liar in {{count}} guess{{suffix}}.", guesses as i64).replace("{{suffix}}", suffix)) }
        } else {
            html! {
                (t.s("guilty-was", "The guilty suspect was")) " "
                span class="font-medium text-site-text" { (self.puzzle.solution.guilty_name) }
                "."
            }
        };
        let contradiction = &self.puzzle.solution.contradiction;
        shell::stack(html! {
            (shell::result_card(
                if solved { Tone::Success } else { Tone::Danger },
                None,
                if solved { t.s("case-closed", "Case Closed!") } else { t.s("cold-case", "Cold Case") },
                Some(description),
                vec![
                    Stat::new(html! { (self.score as i64) }, t.s("points", "points")).icon(Icon::Trophy.draw("")).tone(Tone::Warning),
                    Stat::new(html! { (share::clock(self.seconds)) }, t.s("time", "time")).icon(Icon::Clock.draw("")),
                    Stat::new(html! { (guesses) "/2" }, t.s("guesses", "guesses")).icon(Icon::Search.draw("")),
                ],
            ))
            (shell::section(Some(Icon::Alert.draw("")), Some(t.s("the-contradiction", "The Contradiction")), html! {
                p class="text-sm leading-relaxed text-site-text" { (contradiction.explanation) }
                ul class="flex flex-col gap-2" {
                    @for h in &contradiction.highlights {
                        @let scenario = h.source == "scenario";
                        li class={ "rounded-site-sm border px-3 py-2 text-sm text-site-text " (if scenario { Tone::Warning.tint() } else { Tone::Danger.tint() }) } {
                            span class="me-2 text-xs font-medium text-site-text-muted" {
                                @if scenario {
                                    (t.s("scenario-label", "SCENARIO:"))
                                } @else {
                                    (h.suspect_name.as_deref().unwrap_or_default()) ":"
                                }
                            }
                            "\u{201c}" (h.text) "\u{201d}"
                        }
                    }
                }
            }))
            (page.share_row(None))
            (shell::footnote(t.s("new-case-tomorrow", "A new case unlocks tomorrow — same for everyone worldwide.")))
        })
    }
}
