//! The room quiz as every member sees it (`RoomQuizPanel.tsx`), and what of it comes from the hub.

use kit::{Html, html, use_t};
use serde::Deserialize;

use super::icons::{self, icon};
use super::{App, room, room_act};

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Question {
    deck_title: String,
    index: u32,
    total: u32,
    prompt: String,
    options: Vec<String>,
    deadline: f64,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Standing {
    user_id: String,
    user_name: String,
    score: f64,
    place: u32,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reveal {
    answer_index: usize,
    counts: Vec<i64>,
    correct_user_ids: Vec<String>,
    standings: Vec<Standing>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct End {
    total: u32,
    standings: Vec<Standing>,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    #[default]
    Question,
    Reveal,
    Ended,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Quiz {
    pub phase: Stage,
    question: Option<Question>,
    my_choice: Option<usize>,
    can_answer: bool,
    reveal: Option<Reveal>,
    standings: Vec<Standing>,
    /// How many questions it had, once it is over.
    total: u32,
}

#[derive(Deserialize)]
struct Snapshot {
    quiz: Option<Quiz>,
}

/// The store's four: the hub sends every event to everyone; a member's own choice arrives in a snapshot.
pub fn heard(quiz: &mut Option<Quiz>, name: &str, data: &str) {
    match name {
        "rmhstudy:quiz:question" => {
            if let Some(question) = kit::json::read(data) {
                *quiz = Some(Quiz { question: Some(question), can_answer: true, ..Quiz::default() });
            }
        }
        "rmhstudy:quiz:reveal" => {
            if let (Some(quiz), Some(reveal)) = (quiz.as_mut(), kit::json::read::<Reveal>(data)) {
                quiz.phase = Stage::Reveal;
                quiz.standings.clone_from(&reveal.standings);
                quiz.reveal = Some(reveal);
            }
        }
        "rmhstudy:quiz:end" => {
            if let Some(end) = kit::json::read::<End>(data) {
                let question = quiz.take().and_then(|quiz| quiz.question);
                *quiz = Some(Quiz {
                    phase: Stage::Ended,
                    question,
                    standings: end.standings,
                    total: end.total,
                    ..Quiz::default()
                });
            }
        }
        _ => {
            if let Some(snapshot) = kit::json::read::<Snapshot>(data) {
                *quiz = snapshot.quiz;
            }
        }
    }
}

fn standings(rows: &[Standing], me: &str) -> Html {
    let t = use_t("room-quiz");
    html! {
        ol aria-label=(t.s("standings", "Standings")) class="divide-y divide-app-border" {
            @for row in rows {
                li data-key=(row.user_id) class="flex items-center gap-3 py-2 text-sm" {
                    span class="w-6 shrink-0 text-app-text-muted font-mono" { (row.place) }
                    span class="flex-1 truncate" {
                        bdi { (row.user_name) }
                        @if row.user_id == me { span class="text-app-text-muted" { " " (t.s("you", "(you)")) } }
                    }
                    span class="font-mono" { (row.score) }
                }
            }
        }
    }
}

pub fn view(app: &App, quiz: &Quiz, me: &str, host: bool) -> Html {
    let t = use_t("room-quiz");
    let question = quiz.question.as_ref();
    let open = quiz.phase == Stage::Question;
    let left = question.map_or(0.0, |q| ((q.deadline - app.now) / 1000.0).ceil().max(0.0)) as i64;
    let reveal = quiz.reveal.as_ref().filter(|_| quiz.phase == Stage::Reveal);
    let said = reveal.zip(question).map(|(reveal, question)| {
        let mine = match quiz.my_choice {
            None => t.s("you-skipped", "You did not answer."),
            Some(_) if reveal.correct_user_ids.iter().any(|id| id == me) => t.s("you-right", "You got it right."),
            Some(_) => t.s("you-wrong", "Not this time."),
        };
        let answer = question.options.get(reveal.answer_index).map_or("", String::as_str);
        [mine, " ", &t.with("right-answer", "The answer is {{answer}}.", &[("answer", &answer)])].concat()
    });
    // A screen reader hears the time at 10 and at 5 seconds, not every second.
    let announced = match left {
        _ if !open || left > 10 => String::new(),
        6..=10 => t.count("seconds-left", "{{count}} second left", "{{count}} seconds left", 10).into_owned(),
        _ => t.count("seconds-left", "{{count}} second left", "{{count}} seconds left", 5).into_owned(),
    };
    html! {
        section data-key="quiz" aria-label=(t.s("panel", "Room quiz")) class="rounded-app app-glass p-4 space-y-4" {
            div class="flex items-center justify-between gap-2" {
                h3 class="text-sm font-semibold" dir="auto" {
                    @if quiz.phase == Stage::Ended {
                        (t.s("final-standings", "Final standings"))
                    } @else {
                        (t.with("heading", "Quiz: {{deck}}", &[("deck", &question.map_or("", |q| q.deck_title.as_str()))]))
                    }
                }
                @if quiz.phase == Stage::Ended {
                    button type="button" data-do=(room_act(room::Msg::CloseQuiz)) aria-label=(t.s("close", "Close the quiz"))
                        class="inline-flex size-11 items-center justify-center text-app-text-muted hover:text-app-text" {
                        (icon(icons::CLOSE, "h-4 w-4"))
                    }
                } @else if host {
                    button type="button" data-do=(room_act(room::Msg::StopQuiz))
                        class="flex min-h-11 items-center gap-2 px-4 py-2 rounded-app-sm font-medium transition-colors bg-app-surface-hover text-app-text hover:bg-app-surface-active" {
                        (t.s("stop", "Stop quiz"))
                    }
                }
            }
            @if let Some(q) = question.filter(|_| quiz.phase != Stage::Ended) {
                div class="flex items-center justify-between text-xs text-app-text-muted" {
                    span { (t.with("progress", "Question {{current}} of {{total}}", &[("current", &(q.index + 1)), ("total", &q.total)])) }
                    @if open { span class="font-mono" aria-hidden="true" { (left) } }
                }
                p class="text-base font-medium" dir="auto" { (q.prompt) }
                ul class="space-y-2" {
                    @for (i, option) in q.options.iter().enumerate() {
                        @let chosen = quiz.my_choice == Some(i);
                        @let right = reveal.map(|r| r.answer_index == i);
                        @let tone = match right {
                            Some(true) => "border-app-success",
                            Some(false) if chosen => "border-app-danger",
                            Some(false) => "border-app-border",
                            None if chosen => "border-app-accent",
                            None => "border-app-border",
                        };
                        li {
                            button type="button" data-do=(room_act(room::Msg::Answer(i)))
                                disabled[!open || quiz.my_choice.is_some() || !quiz.can_answer]
                                aria-pressed=(chosen.to_string())
                                class={ "flex min-h-11 w-full items-center justify-between gap-3 rounded-app-sm border px-3 py-2 text-left text-sm text-app-text transition-colors hover:bg-app-surface-hover disabled:hover:bg-transparent " (tone) } {
                                span dir="auto" { (option) }
                                @if let Some(reveal) = reveal {
                                    span class="shrink-0 font-mono text-xs text-app-text-muted" {
                                        (t.count("chose", "{{count}} chose this", "{{count}} chose this", reveal.counts.get(i).copied().unwrap_or(0)))
                                    }
                                }
                            }
                        }
                    }
                }
                @if open && quiz.my_choice.is_some() {
                    p class="text-sm text-app-text-muted" { (t.s("answered", "Answer in. Waiting for the others.")) }
                }
                @if open && !quiz.can_answer {
                    p class="text-sm text-app-text-muted" { (t.s("watching", "You joined during this question. You can answer the next one.")) }
                }
                @if let Some(said) = &said { p class="text-sm font-medium" { (said) } }
                @if !quiz.standings.is_empty() { (standings(&quiz.standings, me)) }
            }
            @if quiz.phase == Stage::Ended {
                @if quiz.standings.is_empty() {
                    p class="text-sm text-app-text-muted" { (t.s("nobody", "Nobody answered.")) }
                } @else {
                    p class="flex items-center gap-2 text-sm text-app-text-muted" {
                        (icon(icons::TROPHY, "h-4 w-4"))
                        (t.with("out-of", "Out of {{total}} questions", &[("total", &quiz.total)]))
                    }
                    (standings(&quiz.standings, me))
                }
            }
            div class="sr-only" role="status" aria-live="polite" {
                @if open { (announced) } @else if let Some(said) = &said { (said) }
            }
        }
    }
}
