//! `components/rmhbox/minigames/fact-or-friction`.

use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::constants::FF_SPEED_BONUS;
use rmhbox_rules::games::fact_or_friction::{
    Locked, Note, PlayerResult, Pot, Question, QuestionShown, Revealed, Snapshot,
};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};
use crate::icons::icon;

const LABELS: [&str; 4] = ["A", "B", "C", "D"];

#[derive(Default, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    QuestionReveal,
    Answer,
    AnswerReveal,
    Pause,
}

struct Shown {
    question: Question,
    index: i64,
    total: i64,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    question: Option<Shown>,
    pot: i64,
    pot_max: i64,
    time: i64,
    /// -1 is a pass.
    mine: Option<i64>,
    locked_pot: Option<i64>,
    answered: usize,
    score: i64,
    change: Option<i64>,
    reveal: Option<(i64, Vec<PlayerResult>)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Answer(i64),
    Pass,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choice {
    selected_index: i64,
}

#[derive(Serialize)]
struct Nothing {}

/// `TIMER_START` and `TIMER_TICK`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Ticked {
    time_remaining: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Timer {
    payload: Ticked,
}

impl State {
    fn hydrate(&mut self, snapshot: Snapshot, seen: &Seen, out: &mut Out) {
        self.phase = match snapshot.phase.as_str() {
            "QUESTION_REVEAL" => Phase::QuestionReveal,
            "ANSWER" => Phase::Answer,
            "ANSWER_REVEAL" => Phase::AnswerReveal,
            "PAUSE" => Phase::Pause,
            _ => return,
        };
        self.pot = snapshot.pot_value;
        self.pot_max = snapshot.pot_start_value;
        let left = (snapshot.phase_ends_at > 0.0)
            .then(|| ((snapshot.phase_ends_at - out.clock()) / 1000.0).ceil().max(0.0) as i64);
        self.time = match left {
            Some(left) if !snapshot.paused => snapshot.time_remaining.min(left),
            _ => snapshot.time_remaining,
        };
        if let Some(question) = snapshot.question {
            self.question =
                Some(Shown { question, index: snapshot.current_question_index, total: snapshot.total_questions });
        }
        self.mine = snapshot.my_answer.as_ref().map(|a| a.selected_index.unwrap_or(-1));
        self.locked_pot = snapshot.my_answer.map(|a| a.pot_value_at_submission);
        self.answered = snapshot.answered_player_ids.len();
        self.reveal = snapshot.reveal.map(|r| (r.correct_index, r.player_results));
        if let Some(&score) = snapshot.scores.get(seen.me) {
            self.score = score;
            out.score(Some(score as f64));
        }
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        match kind(data).as_str() {
            "FF_QUESTION" => {
                let Some(shown) = json::read::<QuestionShown>(data) else { return };
                *self = State { score: self.score, time: self.time, ..State::default() };
                self.pot = shown.pot_value;
                self.pot_max = shown.pot_value;
                self.question =
                    Some(Shown { question: shown.question, index: shown.question_index, total: shown.total_questions });
                out.sfx("swoosh");
            }
            "FF_ANSWER_PHASE" => {
                let Some(pot) = json::read::<Pot>(data) else { return };
                self.phase = Phase::Answer;
                self.time = pot.duration.unwrap_or(self.time);
                self.pot = pot.pot_value;
            }
            "FF_POT_TICK" => {
                if let Some(pot) = json::read::<Pot>(data) {
                    self.pot = pot.pot_value;
                }
            }
            "FF_ANSWER_LOCKED" => {
                let Some(locked) = json::read::<Locked>(data) else { return };
                self.mine = Some(locked.selected_index.unwrap_or(-1));
                self.locked_pot = Some(locked.pot_value_at_submission);
                out.sfx("click");
            }
            "FF_ANSWER_REJECTED" => {
                let reason = json::read::<Note>(data).and_then(|n| n.reason).unwrap_or_default();
                if reason == "wrong_phase" || reason == "invalid_input" {
                    self.mine = None;
                    self.locked_pot = None;
                }
            }
            "FF_PLAYER_ANSWERED" => self.answered += 1,
            "FF_ANSWER_REVEAL" => {
                let Some(revealed) = json::read::<Revealed>(data) else { return };
                self.phase = Phase::AnswerReveal;
                if let Some(mine) = revealed.player_results.iter().find(|r| r.user_id == seen.me) {
                    if mine.is_correct {
                        out.sfx("scoreDing");
                    } else if !mine.passed && !mine.timed_out {
                        out.sfx("buzzer");
                    }
                }
                self.reveal = Some((revealed.correct_index, revealed.player_results));
            }
            "FF_SCORE_UPDATE" => {
                let score = json::read::<Note>(data).and_then(|n| n.scores?.get(seen.me).copied());
                if let Some(score) = score {
                    let delta = score - self.score;
                    self.score = score;
                    if delta != 0 {
                        self.change = Some(delta);
                    }
                    out.score(Some(score as f64));
                }
            }
            "TIMER_START" => {
                if let Some(left) = json::read::<Timer>(data).and_then(|t| t.payload.time_remaining) {
                    self.time = left;
                }
            }
            "TIMER_TICK" => {
                if let Some(left) = json::read::<Timer>(data).and_then(|t| t.payload.time_remaining) {
                    self.time = left;
                    if left <= 3 && left > 0 {
                        out.sfx("countdownBeep");
                    }
                }
            }
            _ => {}
        }
    }

    fn option(&self, i: i64, text: &str, seen: &Seen) -> Html {
        let state = match (&self.reveal, self.mine) {
            (Some((correct, _)), mine) if self.phase == Phase::AnswerReveal => {
                if i == *correct {
                    "border-app-success bg-app-success/20 text-app-success"
                } else if Some(i) == mine {
                    "border-app-danger bg-app-danger/20 text-app-danger"
                } else {
                    DISABLED
                }
            }
            (_, Some(mine)) if mine == i => {
                "border-app-accent bg-app-accent/20 text-app-accent ring-2 ring-app-accent/40"
            }
            (_, Some(_)) => DISABLED,
            _ if seen.spectator() => DISABLED,
            _ => {
                "border-app-border bg-app-surface-hover text-app-text hover:border-app-accent hover:bg-app-accent/10 cursor-pointer"
            }
        };
        let open = self.mine.is_none() && !seen.spectator();
        let selected = self.mine == Some(i);
        html! {
            button type="button" data-do=(act(Msg::Answer(i))) disabled[!open] aria-pressed=(if selected { "true" } else { "false" })
                class={ "flex w-full items-center gap-3 rounded-app-sm border-2 px-4 py-3 text-left transition-colors " (state) } {
                span class="flex h-8 w-8 shrink-0 items-center justify-center rounded-app-sm bg-app-scrim text-sm font-bold" {
                    (LABELS.get(i as usize).copied().unwrap_or(""))
                }
                span class="flex-1 text-sm font-medium" { (text) }
                @if selected && let Some(pot) = self.locked_pot {
                    span class="shrink-0 rounded-full bg-app-accent/30 px-2 py-0.5 text-xs font-semibold text-app-accent" {
                        (pot) " pts"
                    }
                }
            }
        }
    }

    fn card(shown: &Shown) -> Html {
        let q = &shown.question;
        html! {
            div class="w-full rounded-app border border-app-border bg-app-bg p-5" data-key={ "ff-q" (shown.index) } {
                div class="mb-3 flex items-center justify-between" {
                    span class="text-xs font-semibold text-app-text-muted uppercase tracking-wider" {
                        "Q" (shown.index + 1) "/" (shown.total)
                    }
                    div class="flex items-center gap-2" {
                        span class="rounded-full bg-app-surface-hover px-2 py-0.5 text-xs text-app-text-muted" { (q.category) }
                        span class={ "rounded-full px-2 py-0.5 text-xs font-medium " (difficulty_style(&q.difficulty)) } {
                            (q.difficulty)
                        }
                    }
                }
                p class="text-lg font-semibold leading-relaxed text-app-text" { (q.question) }
            }
        }
    }

    fn pot_display(&self, seen: &Seen) -> Html {
        let ratio = if self.pot_max > 0 { self.pot as f64 / self.pot_max as f64 } else { 0.0 };
        let (color, ground) = if ratio > 0.6 {
            ("text-app-success", "bg-app-success/10")
        } else if ratio > 0.3 {
            ("text-app-warning", "bg-app-warning/10")
        } else {
            ("text-app-danger", "bg-app-danger/10")
        };
        let low = if ratio <= 0.15 { " motion-safe:animate-pulse" } else { "" };
        html! {
            div class={ "flex items-center gap-2 rounded-app-sm px-4 py-2 " (ground) (low) } {
                (icon("flame", &format!("h-5 w-5 {color}")))
                span class={ "text-xl font-bold tabular-nums " (color) } { (self.pot) }
                span class="text-xs text-app-text-muted" { (seen.t.s("pts", "pts")) }
            }
        }
    }

    fn ribbon(&self, seen: &Seen) -> Html {
        let total = seen.lobby.players.iter().filter(|p| p.is_connected).count();
        let urgent = if self.time <= 5 { "text-app-danger" } else { "text-app-text-muted" };
        html! {
            div class="flex w-full items-center justify-between rounded-app-sm border border-app-border bg-app-bg px-4 py-2" {
                div class="flex items-center gap-2" {
                    span class="text-sm text-app-text-muted" { (seen.t.s("score", "Score")) }
                    span class="text-lg font-bold tabular-nums text-app-text" { (self.score) }
                    @if let Some(change) = self.change.filter(|c| *c != 0) {
                        span class={ "text-sm font-bold " (if change > 0 { "text-app-success" } else { "text-app-danger" }) } {
                            @if change > 0 { "+" } (change)
                        }
                    }
                }
                div class="flex items-center gap-1 text-xs text-app-text-muted" {
                    (icon("users", "h-3.5 w-3.5"))
                    span { (self.answered) "/" (total) }
                }
                span class={ "text-sm font-bold tabular-nums " (urgent) } { (self.time) "s" }
                @if !seen.spectator() && self.mine.is_none() {
                    button type="button" data-do=(act(Msg::Pass))
                        class="flex min-h-11 items-center gap-1 rounded-app-sm border border-app-border bg-app-surface-hover px-3 py-1.5 text-xs font-medium text-app-text-muted transition-colors hover:text-app-text" {
                        (icon("skip-forward", "h-3.5 w-3.5"))
                        (seen.t.s("pass", "Pass"))
                    }
                }
            }
        }
    }

    fn revealed(&self, correct: i64, results: &[PlayerResult], seen: &Seen) -> Html {
        let t = seen.t;
        let options = self.question.as_ref().map_or(&[][..], |s| &s.question.options);
        let mut sorted: Vec<&PlayerResult> = results.iter().collect();
        sorted.sort_by(|a, b| b.is_correct.cmp(&a.is_correct).then(b.score_change.cmp(&a.score_change)));
        let at = usize::try_from(correct).unwrap_or(0);
        html! {
            div class="flex w-full flex-col gap-4" data-key="ff-reveal" {
                div class="rounded-app border-2 border-app-success bg-app-success/10 p-4 text-center" {
                    p class="mb-1 text-xs font-semibold uppercase text-app-success" { (t.s("correct-answer", "Correct Answer")) }
                    p class="text-lg font-bold text-app-success" {
                        (LABELS.get(at).copied().unwrap_or("")) ". " (options.get(at).map_or("", String::as_str))
                    }
                }
                div class="grid grid-cols-2 gap-2" {
                    @for (i, option) in options.iter().enumerate() {
                        div class={ "flex items-center gap-2 rounded-app-sm border px-3 py-2 text-sm " (if i == at {
                            "border-app-success/50 bg-app-success/10 text-app-success"
                        } else {
                            "border-app-border bg-app-bg text-app-text-muted"
                        }) } {
                            span class="font-bold" { (LABELS.get(i).copied().unwrap_or("")) "." }
                            span class="flex-1 truncate" { (option) }
                            @if i == at { (icon("check", "h-4 w-4 shrink-0 text-app-success")) }
                        }
                    }
                }
                div class="space-y-2" {
                    h4 class="text-xs font-semibold uppercase text-app-text-muted" { (t.s("results", "Results")) }
                    @for pr in sorted {
                        @let me = pr.user_id == seen.me;
                        div data-key={ "ff-pr-" (pr.user_id) } class={ "flex flex-col gap-1 rounded-app-sm border px-3 py-2 " (if me {
                            "border-app-accent/50 bg-app-accent/10"
                        } else {
                            "border-app-border bg-app-bg"
                        }) } {
                            div class="flex items-center gap-2 justify-between" {
                                div class="flex items-center gap-2" {
                                    (status_icon(pr, "h-4 w-4"))
                                    span class={ "text-sm font-medium " (if me { "text-app-accent" } else { "text-app-text" }) } {
                                        (pr.user_name)
                                    }
                                    @if pr.is_first {
                                        span class="flex items-center gap-0.5 rounded-full bg-app-warning/20 px-1.5 py-0.5 text-[10px] font-bold text-app-warning" {
                                            (icon("zap", "h-3 w-3")) " " (t.s("first-badge", "First!")) " +"
                                            (if pr.speed_bonus != 0 { pr.speed_bonus } else { FF_SPEED_BONUS })
                                        }
                                    }
                                    @if pr.passed { span class="text-[10px] text-app-warning" { (t.s("passed", "Passed")) } }
                                    @if pr.timed_out { span class="text-[10px] text-app-text-muted" { (t.s("timed-out", "Timed out")) } }
                                }
                                span class={ "text-sm font-bold tabular-nums " (change_style(pr.score_change, "text-app-text-muted")) } {
                                    @if pr.score_change > 0 { "+" } (pr.score_change)
                                }
                            }
                            div class="flex items-center justify-end pl-6 text-[11px] text-app-text-muted" {
                                span class="tabular-nums font-medium" {
                                    (t.with("total-score", "Total: {{score}}", &[("score", &pr.new_total_score)]))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

const DISABLED: &str = "border-app-border bg-app-bg text-app-text-muted opacity-60 cursor-not-allowed";

fn difficulty_style(difficulty: &str) -> &'static str {
    match difficulty {
        "easy" => "bg-app-success/20 text-app-success",
        "hard" => "bg-app-danger/20 text-app-danger",
        _ => "bg-app-warning/20 text-app-warning",
    }
}

fn change_style(change: i64, none: &'static str) -> &'static str {
    match change.cmp(&0) {
        std::cmp::Ordering::Greater => "text-app-success",
        std::cmp::Ordering::Less => "text-app-danger",
        std::cmp::Ordering::Equal => none,
    }
}

fn status_icon(pr: &PlayerResult, size: &str) -> Html {
    let (name, color) = if pr.is_correct {
        ("check", "text-app-success")
    } else if pr.passed {
        ("skip-forward", "text-app-warning")
    } else if pr.timed_out {
        ("clock", "text-app-text-muted")
    } else {
        ("x", "text-app-danger")
    };
    icon(name, &format!("{size} {color}"))
}

// ─── The history ─────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Payload {
    question_text: String,
    category: String,
    difficulty: String,
    options: Vec<String>,
    correct_index: Option<i64>,
    player_results: Vec<PlayerResult>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Act {
    #[serde(rename = "type")]
    kind: String,
    payload: Payload,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Final {
    user_id: String,
    user_name: String,
    score: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    total_questions: Option<i64>,
    actions: Vec<Act>,
    final_results: Vec<Final>,
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        match heard {
            Heard::Snapshot(data) => {
                if let Some(snapshot) = json::read(data) {
                    self.hydrate(snapshot, seen, out);
                }
            }
            Heard::Action(data) => self.action(data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        if seen.spectator() || self.mine.is_some() || self.phase != Phase::Answer {
            return;
        }
        match msg {
            Msg::Answer(i) => {
                self.mine = Some(i);
                out.input("SUBMIT_ANSWER", Choice { selected_index: i });
            }
            Msg::Pass => {
                self.mine = Some(-1);
                out.input("PASS_QUESTION", Nothing {});
                out.sfx("click");
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        html! {
            @match (self.phase, &self.question, &self.reveal) {
                (Phase::QuestionReveal, Some(shown), _) => {
                    div class="flex w-full flex-col items-center justify-center gap-4" data-key="ff-question" {
                        (Self::card(shown))
                    }
                }
                (Phase::Answer, Some(shown), _) => {
                    div class="flex w-full flex-col gap-4" data-key="ff-answer" {
                        (Self::card(shown))
                        div class="flex justify-center" { (self.pot_display(seen)) }
                        div class="grid grid-cols-1 gap-2 sm:grid-cols-2" {
                            @for (i, option) in shown.question.options.iter().enumerate() {
                                (self.option(i as i64, option, seen))
                            }
                        }
                        (self.ribbon(seen))
                    }
                }
                (Phase::AnswerReveal, _, Some((correct, results))) => {
                    (self.revealed(*correct, results, seen))
                }
                (Phase::Pause, ..) => {
                    div class="flex items-center justify-center p-8" data-key="ff-pause" {
                        p class="text-sm text-app-text-muted" { (seen.t.s("next-question", "Next question…")) }
                    }
                }
                _ => {}
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        let t = seen.t;
        let log = json::read::<Log>(&data.0).unwrap_or_default();
        let starts: Vec<&Act> = log.actions.iter().filter(|a| a.kind == "question_start").collect();
        let reveals: Vec<&Act> = log.actions.iter().filter(|a| a.kind == "answer_reveal").collect();
        let mut players: Vec<&Final> = log.final_results.iter().collect();
        players.sort_by_key(|p| std::cmp::Reverse(p.score));
        let name =
            |id: &str| players.iter().find(|p| p.user_id == id).map_or_else(|| id.to_owned(), |p| p.user_name.clone());
        let count = log.total_questions.unwrap_or(starts.len() as i64);
        html! {
            div class="space-y-4" data-testid="fof-history-detail" {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="mb-1 text-xs font-semibold uppercase text-app-text-muted" { (t.s("game-settings", "Game Settings")) }
                    div class="flex flex-wrap gap-3 text-xs text-app-text-muted" {
                        span { (t.count("questions-count", "Questions: {{count}}", "Questions: {{count}}", count)) }
                    }
                }
                @for (idx, start) in starts.iter().enumerate() {
                    @let q = &start.payload;
                    @let results = reveals.get(idx).map_or(&[][..], |r| &r.payload.player_results);
                    div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                        div class="mb-3 flex items-center justify-between" {
                            h4 class="text-sm font-semibold text-app-text-muted" {
                                (t.with("question-number", "Question {{num}}", &[("num", &(idx + 1))]))
                            }
                            div class="flex items-center gap-2" {
                                @if !q.category.is_empty() {
                                    span class="rounded-full bg-app-surface-hover px-2 py-0.5 text-xs text-app-text-muted" { (q.category) }
                                }
                                @if !q.difficulty.is_empty() {
                                    span class={ "rounded-full px-1.5 py-0.5 text-xs " (difficulty_style(&q.difficulty)) } { (q.difficulty) }
                                }
                            }
                        }
                        p class="mb-3 text-sm font-medium text-app-text" { (q.question_text) }
                        @if !q.options.is_empty() {
                            div class="mb-3 grid grid-cols-2 gap-1.5" {
                                @for (i, option) in q.options.iter().enumerate() {
                                    @let right = Some(i as i64) == q.correct_index;
                                    div class={ "flex items-center gap-1.5 rounded-app-sm border px-2 py-1 text-xs " (if right {
                                        "border-app-success/50 bg-app-success/10 text-app-success font-semibold"
                                    } else {
                                        "border-app-border text-app-text-muted"
                                    }) } {
                                        span class="font-bold" { (LABELS.get(i).copied().unwrap_or("")) "." }
                                        span class="truncate" { (option) }
                                        @if right { (icon("check", "ml-auto h-3 w-3 shrink-0")) }
                                    }
                                }
                            }
                        }
                        @if !results.is_empty() {
                            div class="border-t border-app-border pt-2" {
                                span class="text-xs font-medium uppercase text-app-text-muted" { (t.s("responses", "Responses")) }
                                div class="mt-1 space-y-1" {
                                    @for pr in results {
                                        div class={ "flex items-center justify-between text-xs " (if pr.user_id == seen.me {
                                            "text-app-accent font-semibold"
                                        } else {
                                            "text-app-text-muted"
                                        }) } {
                                            div class="flex items-center gap-1.5" {
                                                (status_icon(pr, "h-3 w-3"))
                                                span { (name(&pr.user_id)) }
                                                @if pr.is_first {
                                                    span class="flex items-center gap-0.5 text-[10px] text-app-warning" {
                                                        (icon("zap", "h-2.5 w-2.5")) " " (t.s("first", "First"))
                                                    }
                                                }
                                                @if let Some(i) = pr.selected_index.filter(|i| (0..4).contains(i)) {
                                                    span class="opacity-50" { "(" (LABELS[i as usize]) ")" }
                                                }
                                            }
                                            span class=(change_style(pr.score_change, "")) {
                                                @if pr.score_change > 0 { "+" } (pr.score_change)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                    h4 class="mb-2 text-sm font-semibold text-app-text-muted" { (t.s("final-scores", "Final Scores")) }
                    div class="space-y-1" {
                        @for (i, p) in players.iter().enumerate() {
                            div class={ "flex justify-between text-sm " (if p.user_id == seen.me {
                                "text-app-accent font-semibold"
                            } else {
                                "text-app-text"
                            }) } {
                                span { "#" (i + 1) " " (p.user_name) }
                                span class="font-mono" { (p.score) }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message of the recorded games, heard by a player and by a spectator, leaves a page that can be walked.
    #[test]
    fn draws_every_recorded_message() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/fact_or_friction.jsonl");
        for spectator in [false, true] {
            let (drawn, history) = crate::games::replayed::replay::<State>(trace, spectator, |state, seen, _| {
                kit::diff::check(&state.view(seen).into_string()).unwrap();
            });
            assert!(drawn.len() > 10_000);
            assert!(history.len() > 500, "{history}");
            kit::diff::check(&history).unwrap();
        }
    }
}
