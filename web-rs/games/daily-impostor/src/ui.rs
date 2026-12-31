//! The five statements on the page (`ImpostorGame.tsx`).

use daily::icons::Icon;
use daily::persist::{self, PuzzleResult, shapes};
use daily::seed::Day;
use daily::shell::{self, On, Page, Puzzle, Tone};
use daily::{leaderboard::Run, share, share::Verdict};
use kit::{Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine::{self, Guesses};

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    Toggle(usize),
    LockIn,
}

#[derive(Debug)]
pub struct Impostor {
    pub puzzle: engine::Puzzle,
    day: Day,
    pub guesses: Guesses,
    /// What the first guess found, to say so under it.
    feedback: Option<usize>,
}

impl Impostor {
    fn completed(&self) -> bool {
        self.guesses.done.is_some()
    }

    fn saved(&self) -> shapes::Impostor {
        shapes::Impostor {
            found_fakes: self.guesses.found.clone(),
            guess_number: self.guesses.number,
            confirmed_real: self.guesses.confirmed_real.iter().map(|&i| i as f64).collect(),
        }
    }
}

impl Puzzle for Impostor {
    const MODE: &'static str = "impostor";
    const NAME: &'static str = "Impostor";
    const EMOJI: &'static str = "🤥";
    type Msg = Msg;

    fn new(day: Day, data: Option<&str>) -> Self {
        let puzzle = data
            .and_then(json::read::<engine::Puzzle>)
            .filter(|p| !p.statements.is_empty())
            .unwrap_or_else(|| engine::generate(day));
        Self { puzzle, day, guesses: Guesses::default(), feedback: None }
    }

    fn restore(&mut self, result: &PuzzleResult) -> bool {
        if !shapes::Impostor::has(&result.result_json) {
            return false;
        }
        let saved = shapes::Impostor::read(&result.result_json);
        self.guesses = Guesses {
            number: saved.guess_number,
            selected: Vec::new(),
            confirmed_real: saved.confirmed_real.iter().map(|&i| i as usize).collect(),
            found: saved.found_fakes,
            done: Some(result.score as i64),
        };
        self.feedback = None;
        true
    }

    fn update(&mut self, msg: Msg, on: &mut On<Msg>) {
        match msg {
            Msg::Toggle(i) => self.guesses.toggle(&self.puzzle, i),
            Msg::LockIn => {
                let was = self.completed();
                if let Some(count) = self.guesses.lock(&self.puzzle) {
                    self.feedback = Some(count);
                } else if !was && let Some(score) = self.guesses.done {
                    self.feedback = None;
                    on.finish(Self::MODE, score as f64, None, &self.saved());
                }
            }
        }
    }

    fn view(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let subtitle = format!("{} #{} · {}", t.s("impostor-title", "Impostor"), page.number(), page.date);
        let g = &self.guesses;
        let done = self.completed();
        html! {
            (shell::header(Some(html! { span { (self.puzzle.topic_emoji) } }), &self.puzzle.topic, Some(html! { (subtitle) }), html! {
                p class="flex items-center gap-1 text-xs text-site-text-muted" {
                    (Icon::CircleAlert.draw("size-3.5 shrink-0"))
                    (t.s("five-facts-tagline", "Five facts. Two are lies. Find the impostors."))
                }
            }))
            div class="flex flex-col gap-3" {
                @if let Some(count) = self.feedback.filter(|_| !done) {
                    div role="status" data-key="feedback" {
                        (shell::notice(Tone::Warning, None, Some(html! {
                            span class="text-sm text-site-text" {
                                (count) "/2 found. " (if count == 1 { "One impostor remains!" } else { "Both impostors still hiding!" })
                                " " (t.s("guess-again", "— Guess again."))
                            }
                        })))
                    }
                }
                @if !done {
                    p class="text-center text-xs text-site-text-muted" {
                        (t.with("guess-indicator", "Guess {{guessNumber}}/2 · Select {{remaining}} more", &[
                            ("guessNumber", &g.number),
                            ("remaining", &g.left().saturating_sub(g.selected.len())),
                        ]))
                    }
                }
                @for (i, statement) in self.puzzle.statements.iter().enumerate() {
                    @let solution = done.then(|| self.puzzle.solution.iter().find(|s| s.text == statement.text)).flatten();
                    @let found = g.found.contains(&statement.text);
                    @let real = g.confirmed_real.contains(&i);
                    @let selected = g.selected.contains(&i);
                    @let class = if done {
                        match (self.puzzle.solution.get(i).map(|s| s.is_fake), found) {
                            (Some(true), true) => Tone::Danger.tint().to_owned(),
                            (Some(true), false) => Tone::Warning.tint().to_owned(),
                            _ => "border-site-success/40".to_owned(),
                        }
                    } else if found {
                        [Tone::Danger.tint(), " cursor-not-allowed"].concat()
                    } else if real {
                        "border-site-border cursor-not-allowed".to_owned()
                    } else if selected {
                        "border-site-accent bg-site-bg-subtle".to_owned()
                    } else {
                        "surface-press cursor-pointer border-transparent".to_owned()
                    };
                    button type="button" data-do=(shell::own(&Msg::Toggle(i))) disabled[done || real || found]
                        aria-pressed=[(!done).then(|| if selected { "true" } else { "false" })]
                        class={ "surface-card flex w-full items-start gap-3 rounded-site border px-4 py-3 text-start transition-colors duration-site-fast " (class) } {
                        span class="mt-0.5 shrink-0 font-mono text-xs text-site-text-muted" { (i + 1) "." }
                        div class="min-w-0 flex-1" {
                            p class="text-sm leading-relaxed text-site-text" { (statement.text) }
                            @if let Some(solution) = solution {
                                div class="mt-2 flex flex-col items-start gap-2" {
                                    @if solution.is_fake {
                                        (shell::badge(Tone::Danger, false, t.s("label-fake", "FAKE")))
                                    } @else {
                                        (shell::badge(Tone::Success, false, t.s("label-true", "TRUE")))
                                    }
                                    p class="text-xs leading-relaxed text-site-text-muted" { (solution.explanation) }
                                }
                            }
                        }
                        @if !done && selected { (Icon::Check.draw("mt-0.5 size-4 shrink-0 text-site-accent")) }
                        @if !done && found { span class="shrink-0 text-xs font-semibold text-site-danger" { (t.s("label-lie", "Lie")) } }
                        @if !done && real { span class="shrink-0 text-xs text-site-text-muted" { (t.s("label-real", "Real")) } }
                    }
                }
                @if !done {
                    div class="mt-3 flex justify-center" {
                        (shell::button(&shell::own(&Msg::LockIn), "lg", "", g.selected.len() != g.left(), html! {
                            (t.s("lock-in-guess", "Lock In Guess"))
                        }))
                    }
                }
            }
            @if let Some(score) = g.done { (self.result(score, page)) }
        }
    }

    fn run(&self) -> Option<Run> {
        let score = self.guesses.done?;
        Some(shell::run(score as f64, Some(persist::raw(&self.saved())), None))
    }

    fn share(&self) -> String {
        let score = self.guesses.done.unwrap_or(0);
        let results: Vec<Verdict> = self
            .puzzle
            .statements
            .iter()
            .map(|s| {
                if !self.puzzle.solution.iter().any(|x| x.is_fake && x.text == s.text) {
                    Verdict::Real
                } else if self.guesses.found.contains(&s.text) {
                    Verdict::FakeFound
                } else {
                    Verdict::FakeMissed
                }
            })
            .collect();
        share::impostor(
            self.day.puzzle_number(),
            &self.puzzle.topic,
            &self.puzzle.topic_emoji,
            &results,
            score,
            if score == 100 { 1 } else { 2 },
        )
    }
}

impl Impostor {
    fn result(&self, score: i64, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let tone = if score >= 50 {
            Tone::Success
        } else if score > 0 {
            Tone::Warning
        } else {
            Tone::Danger
        };
        let title =
            t.count("score-pts", "{{score}} pt", "{{score}} pts", score).replace("{{score}}", &score.to_string());
        let found = self.guesses.found.len();
        let line = match score {
            100 => Some(t.s("result-perfect", "Perfect — both found on the first guess!")),
            50 => Some(t.s("result-two-guesses", "Both found across two guesses. Nice detective work.")),
            20 => Some(t.s("result-one-missed", "One impostor slipped through the cracks.")),
            0 => Some(t.s("result-none-found", "The impostors got away this time.")),
            _ => None,
        };
        shell::stack(html! {
            (shell::result_card(
                tone,
                Some(Icon::Trophy.draw("mx-auto size-8 text-site-warning")),
                &title,
                Some(html! {
                    (t.with("impostors-found", "{{found}}/2 impostors found", &[("found", &found)]))
                    br;
                    @if let Some(line) = line { (line) }
                }),
                Vec::new(),
            ))
            (page.share_row(None))
        })
    }
}
