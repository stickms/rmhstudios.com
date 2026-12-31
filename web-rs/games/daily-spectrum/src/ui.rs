//! The five things on the page (`SpectrumGame.tsx`).

use daily::icons::Icon;
use daily::persist::{self, PuzzleResult, shapes};
use daily::seed::Day;
use daily::shell::{self, On, Page, Puzzle, Stat, Tone};
use daily::{leaderboard, leaderboard::Run, share};
use kit::{Html, html, json, use_t};
use serde::{Deserialize, Serialize};

use crate::engine;

#[derive(Serialize, Deserialize, Debug)]
pub enum Msg {
    /// Moves the item in a place up or down.
    Move(usize, bool),
    LockIn,
    Reveal,
}

/// The move buttons, to keep the keyboard on the one that moved.
const UP: [&str; 5] = ["#up-0", "#up-1", "#up-2", "#up-3", "#up-4"];
const DOWN: [&str; 5] = ["#down-0", "#down-1", "#down-2", "#down-3", "#down-4"];

#[derive(Debug)]
pub struct Spectrum {
    pub puzzle: engine::Puzzle,
    day: Day,
    pub order: Vec<String>,
    locked: bool,
    result: Option<shapes::Spectrum>,
    shown: bool,
    /// A score saved with no ordering (another device).
    elsewhere: Option<f64>,
}

fn tone(score: f64) -> Tone {
    match score as i64 {
        2 => Tone::Success,
        1 => Tone::Warning,
        _ => Tone::Danger,
    }
}

fn word(score: f64) -> &'static str {
    match score as i64 {
        2 => "Exact",
        1 => "Off by 1",
        _ => "Off by 2+",
    }
}

impl Puzzle for Spectrum {
    const MODE: &'static str = "spectrum";
    const NAME: &'static str = "Spectrum";
    const EMOJI: &'static str = "🌈";
    type Msg = Msg;

    fn new(day: Day, data: Option<&str>) -> Self {
        let puzzle = data
            .and_then(json::read::<engine::Puzzle>)
            .filter(|p| !p.items.is_empty())
            .unwrap_or_else(|| engine::generate(day));
        let order = puzzle.items.iter().map(|i| i.name.clone()).collect();
        Self { puzzle, day, order, locked: false, result: None, shown: false, elsewhere: None }
    }

    fn restore(&mut self, result: &PuzzleResult) -> bool {
        self.locked = true;
        if shapes::Spectrum::has(&result.result_json) {
            let saved = shapes::Spectrum::read(&result.result_json);
            self.order = saved.item_scores.iter().map(|s| s.name.clone()).collect();
            self.result = Some(saved);
            self.shown = true;
        } else {
            self.elsewhere = Some(result.score);
        }
        true
    }

    fn update(&mut self, msg: Msg, on: &mut On<Msg>) {
        match msg {
            Msg::Move(at, up) => {
                let to = if up { at.checked_sub(1) } else { Some(at + 1) };
                let Some(to) = to.filter(|&to| !self.locked && to < self.order.len() && at < self.order.len()) else {
                    return;
                };
                self.order.swap(at, to);
                // The keyboard goes with the item; at an end only the other way is left.
                let last = self.order.len() - 1;
                let up = if to == 0 { false } else { up || to == last };
                if let Some(selector) = if up { UP.get(to) } else { DOWN.get(to) } {
                    on.cx.focus(*selector);
                }
            }
            Msg::LockIn => {
                if self.locked {
                    return;
                }
                let result = engine::score(&self.order, &self.puzzle.solution);
                self.locked = true;
                on.finish(Self::MODE, result.points, None, &result);
                self.result = Some(result);
                on.later(600.0, Msg::Reveal);
            }
            Msg::Reveal => self.shown = self.result.is_some(),
        }
    }

    fn view(&self, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let number = page.number();
        let when = if page.today { t.s("today", "Today") } else { page.date };
        html! {
            (shell::header(Some(html! { "🌈" }), t.s("spectrum-title", "Spectrum"),
                Some(html! { "#" (number) " · " (when) }), html! {}))
            @if let Some(score) = self.elsewhere {
                (shell::played_elsewhere(score, None))
            } @else {
                (self.board())
            }
            @if let Some(result) = self.result.as_ref().filter(|_| self.shown) {
                (self.result_view(result, page))
            }
        }
    }

    fn run(&self) -> Option<Run> {
        self.locked.then(|| {
            let points = self.elsewhere.or(self.result.as_ref().map(|r| r.points)).unwrap_or(0.0);
            let result = if self.elsewhere.is_some() { None } else { self.result.as_ref().map(persist::raw) };
            shell::run(points, result, Some(None))
        })
    }

    fn share(&self) -> String {
        let Some(result) = &self.result else { return String::new() };
        let squares: Vec<i64> = result.item_scores.iter().map(|s| s.score as i64).collect();
        share::spectrum(
            self.day.puzzle_number(),
            result.accuracy as i64,
            &squares,
            result.points as i64,
            &self.puzzle.label,
        )
    }
}

impl Spectrum {
    fn board(&self) -> Html {
        let t = use_t("c-daily-puzzles");
        let instruction = (!self.locked).then(|| {
            html! { (t.s("arrange-items-instruction", "Arrange the items in the correct order, then lock in your answer.")) }
        });
        let count = self.order.len();
        html! {
            div data-key="board" class="flex flex-col gap-3" {
                (shell::notice(Tone::Neutral, Some(&self.puzzle.label), instruction))
                ul class="flex flex-col gap-2" {
                    @for (index, name) in self.order.iter().enumerate() {
                        @let solution = self.puzzle.solution.iter().find(|i| i.name == *name);
                        @let emoji = solution.map(|i| i.emoji.as_str())
                            .or_else(|| self.puzzle.items.iter().find(|i| i.name == *name).map(|i| i.emoji.as_str()));
                        @let scored = self.result.as_ref().and_then(|r| r.item_scores.iter().find(|s| s.name == *name));
                        @let revealed = scored.filter(|_| self.shown);
                        li data-key=(name) class={ "surface-card flex items-center gap-3 rounded-site border px-3 py-2 transition-colors duration-site-fast "
                            (revealed.map_or("border-transparent", |s| tone(s.score).tint())) } {
                            span class="flex size-8 shrink-0 items-center justify-center rounded-site-sm bg-site-bg-subtle text-sm font-bold text-site-text-muted" { (index + 1) }
                            div class="min-w-0 flex-1" {
                                div class="flex items-center gap-2" {
                                    span aria-hidden="true" class="text-lg" { (emoji.unwrap_or_default()) }
                                    span class="truncate text-sm font-medium text-site-text" { (name) }
                                }
                                @if let Some(solution) = solution.filter(|_| self.shown) {
                                    div class="mt-1 flex flex-wrap items-center gap-2 text-xs" {
                                        span class="text-site-text-muted" {
                                            (t.with("actual-rank", "Actual: #{{rank}} — {{value}}", &[
                                                ("rank", &leaderboard::whole(solution.true_rank)),
                                                ("value", &solution.display_value),
                                            ]))
                                        }
                                        @if let Some(s) = scored {
                                            span class="font-medium text-site-text" { (share::square(s.score as i64)) " " (word(s.score)) }
                                        }
                                    }
                                }
                            }
                            @if !self.locked {
                                div class="flex shrink-0 items-center gap-1" {
                                    @for (up, icon, label) in [
                                        (true, Icon::ArrowUp, t.with("move-up", "Move {{name}} up", &[("name", name)])),
                                        (false, Icon::ArrowDown, t.with("move-down", "Move {{name}} down", &[("name", name)])),
                                    ] {
                                        button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm"
                                            id=((if up { UP } else { DOWN }).get(index).map_or("", |s| &s[1..]))
                                            data-do=(shell::own(&Msg::Move(index, up)))
                                            disabled[if up { index == 0 } else { index + 1 == count }]
                                            aria-label=(label)
                                            class={ (shell::BUTTON) " " (shell::GHOST) " " (shell::ICON) } {
                                            (icon.draw("size-4 shrink-0"))
                                        }
                                    }
                                }
                            }
                            @if let Some(s) = revealed {
                                span aria-hidden="true" class="shrink-0 text-lg" { (share::square(s.score as i64)) }
                            }
                        }
                    }
                }
                @if !self.locked {
                    (shell::button(&shell::own(&Msg::LockIn), "lg", "w-full", false, html! {
                        (Icon::Lock.draw("size-4 shrink-0"))
                        (t.s("lock-in", "Lock In"))
                    }))
                }
            }
        }
    }

    fn result_view(&self, result: &shapes::Spectrum, page: &Page) -> Html {
        let t = use_t("c-daily-puzzles");
        let accuracy = leaderboard::whole(result.accuracy);
        let points = leaderboard::whole(result.points);
        let earned = t
            .count("points-earned", "{{points}} point earned", "{{points}} points earned", result.points as i64)
            .replace("{{points}}", &points);
        let overall = if result.accuracy >= 8.0 {
            Tone::Success
        } else if result.accuracy >= 4.0 {
            Tone::Warning
        } else {
            Tone::Danger
        };
        shell::stack(html! {
            (shell::result_card(overall, None, &[&accuracy, "/10"].concat(), Some(html! { (t.s("accuracy", "Accuracy")) }), vec![
                Stat::new(html! {
                    span class="flex items-center justify-center gap-1 text-xl" {
                        @for s in &result.item_scores { span { (share::square(s.score as i64)) } }
                    }
                }, earned),
            ]))
            (shell::section(None, Some(t.s("fun-fact", "Fun Fact")), html! {
                p class="text-sm leading-relaxed text-site-text-muted" { (self.puzzle.fun_fact) }
            }))
            (page.share_row(None))
        })
    }
}
