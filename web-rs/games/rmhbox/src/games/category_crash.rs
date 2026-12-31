//! `components/rmhbox/minigames/category-crash`.

use std::collections::{BTreeMap, BTreeSet};

use kit::json::{self, Raw};
use maud::{Html, html};
use rmhbox_rules::games::category_crash::{self as rules, Action, Category, OwnVote, PlayerResult, Snapshot, Unicode};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};
use crate::icons::icon;

#[derive(Default)]
pub struct State {
    /// `REVEAL`, `INPUT`, `PEER_REVIEW` or `ROUND_RESULTS`.
    phase: String,
    round: i64,
    total_rounds: i64,
    letter: String,
    categories: Vec<Category>,
    answers: Vec<Option<String>>,
    /// Fields typed in here: the server's trimmed echo does not take their place.
    edited: BTreeSet<usize>,
    locked: bool,
    sets: Vec<rules::AnswerSet>,
    my_votes: Vec<OwnVote>,
    tallies: BTreeMap<String, rules::Tally>,
    voting: usize,
    scores: BTreeMap<String, i64>,
    results: Option<rules::RoundResults>,
    label: Option<String>,
    error: Option<String>,
    /// The number of the save that waits, and of the error that shows.
    save_waits: Option<u32>,
    saves: u32,
    errors: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Type(usize, String),
    /// The field was left: the save goes now.
    Commit,
    SaveDue(u32),
    Vote(String, usize, bool),
    Advance,
    ClearError(u32),
}

/// `z.object({ answers })`, with each unanswered field as `null`.
struct Answers<'a>(&'a [Option<String>]);

impl Serialize for Answers<'_> {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut out = to.serialize_struct("Answers", 1)?;
        out.serialize_field("answers", self.0)?;
        out.end()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VoteInput<'a> {
    target_user_id: &'a str,
    category_index: usize,
    vote: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AdvanceInput {
    category_index: usize,
}

#[cfg(target_arch = "wasm32")]
fn decompose(text: &str) -> String {
    kit::browser::web_sys::js_sys::JsString::from(text).normalize("NFKD").into()
}

#[cfg(not(target_arch = "wasm32"))]
fn decompose(text: &str) -> String {
    text.to_owned()
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
}

const UNICODE: Unicode = Unicode { decompose, is_mark };

/// The fields' ids, for where the keyboard goes.
const FIELDS: [&str; rules::MAX_CATEGORIES] =
    ["#cc-in-0", "#cc-in-1", "#cc-in-2", "#cc-in-3", "#cc-in-4", "#cc-in-5", "#cc-in-6"];

impl State {
    fn save(&mut self, seen: &Seen, out: &mut Out) {
        self.save_waits = None;
        if !seen.spectator() && self.phase == "INPUT" {
            out.input("SAVE_ANSWERS", Answers(&self.answers));
        }
    }

    /// The first empty field has the keyboard when the fields appear.
    fn enter_input(&mut self, seen: &Seen, out: &mut Out) {
        if self.phase != "INPUT" {
            self.phase = "INPUT".into();
            self.edited.clear();
            if !seen.spectator() {
                let first = self.answers.iter().position(Option::is_none).unwrap_or(0);
                if let Some(selector) = FIELDS.get(first) {
                    out.focus(selector);
                }
            }
        }
    }

    /// Takes the server's copy of the answers, except where the reader has typed.
    fn hydrate(&mut self, answers: Vec<Option<String>>) {
        if answers.len() != self.answers.len() {
            self.answers = answers;
            return;
        }
        for (i, answer) in answers.into_iter().enumerate() {
            if !self.edited.contains(&i) {
                self.answers[i] = answer;
            }
        }
    }

    fn set_score(&mut self, seen: &Seen, out: &mut Out) {
        if let Some(score) = self.scores.get(seen.me) {
            out.score(Some(*score as f64));
        }
    }

    fn snapshot(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let Some(s) = json::read::<Snapshot>(data) else { return };
        let Some(phase) = s.phase else { return };
        self.round = s.current_round.unwrap_or(self.round);
        self.total_rounds = s.total_rounds.unwrap_or(self.total_rounds);
        self.letter = s.letter.unwrap_or_default();
        self.categories = s.categories.unwrap_or_default();
        self.scores = s.scores.unwrap_or_default();
        if let Some(answers) = s.my_answers {
            self.hydrate(answers);
        }
        if self.answers.len() != self.categories.len() {
            self.answers = vec![None; self.categories.len()];
        }
        self.locked = s.is_locked.unwrap_or(self.locked);
        if let Some(sets) = s.anonymized_answers {
            self.sets = sets;
        }
        if let Some(votes) = s.my_votes {
            self.my_votes = votes;
        }
        if let Some(tallies) = s.vote_tallies {
            self.tallies = tallies;
        }
        self.voting = s.current_voting_category_index.unwrap_or(self.voting);
        if s.my_anonymous_label.is_some() {
            self.label = s.my_anonymous_label;
        }
        if s.round_results.is_some() {
            self.results = s.round_results;
        }
        if phase == "INPUT" {
            self.enter_input(seen, out);
        } else {
            self.phase = phase;
        }
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let kind = kind(data);
        if kind == "TIMER_TICK" {
            #[derive(Default, Deserialize)]
            #[serde(default)]
            struct Tick {
                payload: Action,
            }
            let remaining = json::read::<Tick>(data).and_then(|t| t.payload.time_remaining).unwrap_or(0.0);
            if remaining <= 5.0 && remaining > 0.0 {
                out.sfx("countdownBeep");
            }
            // A save that waits goes before the clock runs out.
            if remaining <= 1.0 && self.save_waits.is_some() {
                self.save(seen, out);
            }
            return;
        }
        if !kind.starts_with("CC_") {
            return;
        }
        let Some(a) = json::read::<Action>(data) else { return };
        match kind.as_str() {
            "CC_ROUND_START" => {
                self.phase = "REVEAL".into();
                self.round = a.round.unwrap_or(1);
                self.total_rounds = a.total_rounds.unwrap_or(0);
                self.letter = a.letter.unwrap_or_default();
                self.categories = a.categories.unwrap_or_default();
                self.answers = vec![None; self.categories.len()];
                self.edited.clear();
                self.save_waits = None;
                self.locked = false;
                self.my_votes.clear();
                self.sets.clear();
                self.results = None;
                out.sfx("goFanfare");
            }
            "CC_INPUT_START" => self.enter_input(seen, out),
            "CC_ANSWERS_SAVED" => {
                if let Some(answers) = a.answers {
                    self.hydrate(answers);
                }
            }
            "CC_ANSWERS_SUBMITTED" => {
                self.locked = true;
                out.sfx("click");
            }
            "CC_PEER_REVIEW_START" => {
                self.phase = "PEER_REVIEW".into();
                self.sets = a.anonymized_answers.unwrap_or_default();
                if let Some(categories) = a.categories {
                    self.categories = categories;
                }
                if let Some(letter) = a.letter {
                    self.letter = letter;
                }
                self.voting = a.current_voting_category_index.unwrap_or(0);
                self.my_votes.clear();
                self.tallies.clear();
                out.sfx("swoosh");
            }
            "CC_MY_ANONYMOUS_LABEL" => self.label = a.my_anonymous_label,
            "CC_VOTE_RECORDED" => {
                let (Some(target), Some(category), Some(vote)) = (a.target_user_id, a.category_index, a.vote) else {
                    return;
                };
                self.my_votes.retain(|v| !(v.target_user_id == target && v.category_index == category));
                out.sfx(if vote == "crash" { "buzzer" } else { "click" });
                self.my_votes.push(OwnVote { target_user_id: target, category_index: category, vote: Some(vote) });
            }
            "CC_VOTE_TALLIES" => self.tallies = a.tallies.unwrap_or_default(),
            "CC_VOTING_CATEGORY_CHANGED" => {
                self.voting = a.current_voting_category_index.unwrap_or(self.voting);
                self.tallies.clear();
                out.sfx("swoosh");
            }
            "CC_CRASH_RECORDED" => out.sfx("buzzer"),
            "CC_ROUND_RESULTS" => {
                self.phase = "ROUND_RESULTS".into();
                self.results = a.results;
                self.scores = a.scores.unwrap_or_default();
                self.set_score(seen, out);
                out.sfx("victoryFanfare");
            }
            "CC_SAVE_REJECTED" | "CC_SUBMIT_REJECTED" | "CC_CRASH_REJECTED" | "CC_UNCRASH_REJECTED" => {
                self.error = a.reason;
                self.errors += 1;
                out.later(3000.0, Msg::ClearError(self.errors));
            }
            _ => {}
        }
    }

    fn reveal(&self, seen: &Seen) -> Html {
        let t = seen.t;
        html! {
            div class="flex flex-col items-center justify-center gap-6 py-8" data-key="reveal" {
                p class="text-sm uppercase tracking-wider text-app-text-muted" {
                    (t.with("round-x-of-y", "Round {{current}} of {{total}}",
                        &[("current", &self.round), ("total", &self.total_rounds)]))
                }
                div class="flex h-24 w-24 items-center justify-center rounded-app-lg border-4 border-app-accent bg-app-accent/10 text-5xl font-extrabold text-app-accent" {
                    (self.letter)
                }
                div class="flex flex-wrap justify-center gap-2" {
                    @for cat in &self.categories {
                        span class="surface-card rounded-full px-3 py-1 text-sm font-medium" data-key=(cat.id) { (cat.name) }
                    }
                }
            }
        }
    }

    fn inputs(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let remaining = seen.timer.map_or(0, |(left, _)| left.max(0));
        let filled = self.answers.iter().flatten().filter(|a| !rules::js_trim(a).is_empty()).count();
        let clock = if remaining <= 10 {
            "bg-app-danger-dim text-app-danger animate-pulse"
        } else {
            "bg-app-surface text-app-text-muted"
        };
        let letter = self.letter.to_uppercase();
        html! {
            div class="flex flex-col gap-4" data-key="input" {
                div class="flex items-center justify-between" {
                    div class="flex items-center gap-3" {
                        div class="flex h-12 w-12 items-center justify-center rounded-app border-2 border-app-accent bg-app-accent/10 text-2xl font-bold text-app-accent" {
                            (self.letter)
                        }
                        div class="text-sm text-app-text-muted" {
                            (t.with("answered-count", "{{filled}}/{{total}} answered",
                                &[("filled", &filled), ("total", &self.categories.len())]))
                        }
                    }
                    div class={ "flex items-center gap-1.5 rounded-app-sm px-3 py-1.5 text-sm font-medium " (clock) } {
                        (icon("clock", "size-3.5")) (remaining) "s"
                    }
                }
                div class="flex flex-col gap-3" {
                    @for (i, cat) in self.categories.iter().enumerate() {
                        @let value = self.answers.get(i).and_then(|a| a.as_deref()).unwrap_or("");
                        @let right = value.chars().next().is_none_or(|c| c.to_uppercase().to_string() == letter);
                        @let badge = match cat.difficulty.as_str() {
                            "hard" => "bg-app-danger-dim text-app-danger",
                            "medium" => "bg-app-warning-dim text-app-warning",
                            _ => "bg-app-success-dim text-app-success",
                        };
                        @let border = if right { "border-app-border" } else { "border-app-danger/50 ring-1 ring-app-danger/30" };
                        div class="flex flex-col gap-1" data-key=(cat.id) {
                            label class="flex items-center gap-2 text-sm font-medium" for=(&FIELDS[i.min(6)][1..]) {
                                span class="text-app-text-muted" { (i + 1) "." }
                                (cat.name)
                                @if !cat.difficulty.is_empty() {
                                    span class={ "rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase " (badge) } {
                                        (cat.difficulty)
                                    }
                                }
                            }
                            div class="relative" {
                                span class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-lg font-bold text-app-accent/40" {
                                    (letter)
                                }
                                input id=(&FIELDS[i.min(6)][1..]) type="text" value=(value) maxlength="50"
                                    placeholder={ (letter) "..." }
                                    aria-label=(t.s("field-category-answer", "Your answer"))
                                    disabled[self.locked || seen.spectator()]
                                    data-input=(act(Msg::Type(i, "$value".into())))
                                    data-change=(act(Msg::Commit))
                                    class={ "surface-field w-full rounded-app-sm border px-3 py-2 pl-9 text-sm transition-colors focus:outline-none focus:ring-2 focus:ring-app-accent/50 disabled:opacity-50 " (border) };
                                @if !right {
                                    span class="absolute right-3 top-1/2 -translate-y-1/2 text-[10px] text-app-danger" {
                                        (t.with("must-start-with", "Must start with {{letter}}", &[("letter", &letter)]))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Per category, the labels whose answers are shared: the server's own matching.
    fn shared(&self, category: usize) -> BTreeSet<&str> {
        let answers: Vec<&str> =
            self.sets.iter().map(|s| s.answers.get(category).and_then(|a| a.as_deref()).unwrap_or("")).collect();
        rules::group_matching(&answers, UNICODE)
            .into_iter()
            .filter(|g| g.len() > 1)
            .flatten()
            .map(|i| self.sets[i].anonymous_label.as_str())
            .collect()
    }

    fn review(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let at = self.voting;
        let shared = self.shared(at);
        let last = at + 1 >= self.categories.len();
        let letter = self.letter.to_uppercase();
        html! {
            div class="flex flex-col gap-4" data-key="peer-review" {
                div class="flex items-center justify-between" {
                    div class="flex items-center gap-3" {
                        h3 class="text-lg font-bold" { (t.s("voting", "Voting")) }
                    }
                    span class="rounded-app-sm bg-app-surface px-3 py-1.5 text-sm font-medium text-app-text-muted" {
                        (t.s("host-directed", "Host-directed"))
                    }
                }
                p class="text-sm text-app-text-muted" {
                    (t.with("vote-instruction", "Vote crash or safe on each answer. Letter: {{letter}}",
                        &[("letter", &self.letter)]))
                }
                div class="flex flex-col items-center gap-1.5" {
                    span class="text-base font-bold text-app-text" {
                        (self.categories.get(at).map_or("—", |c| &c.name))
                    }
                    div class="flex gap-1.5" {
                        @for (i, cat) in self.categories.iter().enumerate() {
                            @let dot = if i == at { "bg-app-accent scale-125" }
                                else if i < at { "bg-app-text-muted" } else { "bg-app-border" };
                            span class={ "h-2 w-2 rounded-full transition-colors " (dot) } title=(cat.name) {}
                        }
                    }
                    span class="text-[10px] text-app-text-muted" { (at + 1) " / " (self.categories.len()) }
                }
                div class="flex flex-col gap-2" data-key={ "answers-" (at) } {
                    @for set in &self.sets {
                        @let label = set.anonymous_label.as_str();
                        @let answer = set.answers.get(at).and_then(|a| a.as_deref()).filter(|a| !a.is_empty());
                        @let mine = self.my_votes.iter()
                            .find(|v| v.target_user_id == label && v.category_index == at)
                            .and_then(|v| v.vote.as_deref());
                        @let own = self.label.as_deref() == Some(label);
                        @let duplicate = shared.contains(label);
                        @let right = answer.and_then(|a| a.chars().next())
                            .is_some_and(|c| c.to_uppercase().to_string() == letter);
                        @let tally = self.tallies.get(label).copied().unwrap_or_default();
                        @let row = if own { "border-app-accent/40 bg-app-accent-dim" }
                            else if answer.is_none() { "border-app-border/30 opacity-40" }
                            else if duplicate { "border-app-warning/40 bg-app-warning-dim text-app-warning" }
                            else { "border-app-border" };
                        @let text = if answer.is_some() && !right { "line-through text-app-danger/70" }
                            else if answer.is_none() || duplicate { "" }
                            else if tally.crash > tally.safe { "text-app-danger" }
                            else if tally.safe > tally.crash { "text-app-success" }
                            else { "" };
                        div class={ "surface-card flex items-center justify-between rounded-app-sm border px-3 py-2 text-sm transition-colors " (row) } data-key=(label) {
                            span class="flex items-center gap-2 min-w-0 flex-1" {
                                span class={ "truncate " (text) } {
                                    @match answer {
                                        Some(answer) => { (answer) },
                                        None => { (t.s("empty-answer", "— empty —")) },
                                    }
                                }
                                @if own {
                                    span class="flex items-center gap-0.5 text-[10px] font-medium text-app-accent shrink-0" {
                                        (icon("user-round", "h-2.5 w-2.5")) (t.s("yours-label", "(yours)"))
                                    }
                                }
                                @if duplicate {
                                    span class="flex items-center gap-0.5 text-[10px] font-medium text-app-warning shrink-0" {
                                        (icon("copy", "h-2.5 w-2.5")) (t.s("duplicate", "Duplicate"))
                                    }
                                }
                            }
                            @if answer.is_some() && !duplicate {
                                span class="flex items-center gap-1.5 shrink-0 ml-2" {
                                    span class="flex items-center gap-1 text-xs text-app-text-muted" {
                                        (icon("flame", "h-3 w-3 text-app-danger")) (tally.crash)
                                        (icon("shield", "h-3 w-3 text-app-success ml-1")) (tally.safe)
                                    }
                                    @if !own && !seen.spectator() {
                                        @let crash = if mine == Some("crash") { "bg-app-danger/30 text-app-danger border border-app-danger/40" }
                                            else { "text-app-text-muted border border-app-border hover:bg-app-danger-dim hover:text-app-danger" };
                                        @let safe = if mine == Some("safe") { "bg-app-success/30 text-app-success border border-app-success/40" }
                                            else { "text-app-text-muted border border-app-border hover:bg-app-success-dim hover:text-app-success" };
                                        button type="button" aria-pressed=(mine == Some("crash"))
                                            data-do=(act(Msg::Vote(label.to_owned(), at, true)))
                                            class={ "surface-card flex items-center gap-1 rounded px-2 py-1 text-xs font-medium transition-colors " (crash) } {
                                            (icon("flame", "h-3 w-3")) (t.s("crash-btn", "Crash"))
                                        }
                                        button type="button" aria-pressed=(mine == Some("safe"))
                                            data-do=(act(Msg::Vote(label.to_owned(), at, false)))
                                            class={ "surface-card flex items-center gap-1 rounded px-2 py-1 text-xs font-medium transition-colors " (safe) } {
                                            (icon("shield", "h-3 w-3")) (t.s("safe-btn", "Safe"))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                @if seen.host() {
                    div class="flex justify-center mt-2" {
                        button type="button" data-do=(act(Msg::Advance))
                            class="flex items-center gap-2 rounded-app-sm bg-app-accent px-5 py-2 text-sm font-semibold text-app-accent-fg transition-colors hover:opacity-90" {
                            @if last { (t.s("finish-voting", "Finish Voting")) }
                            @else { (t.s("next-prompt", "Next Prompt")) }
                            (icon("chevron-right", "size-4"))
                        }
                    }
                }
            }
        }
    }

    fn answer_card(&self, seen: &Seen, result: &PlayerResult, i: usize, category: &str) -> Html {
        let answer = result.answers.get(i).and_then(|a| a.as_deref()).filter(|a| !a.is_empty());
        let (bg, text, border, badge) = if answer.is_none() {
            ("bg-app-surface/50", "text-app-text-muted/50 italic", "border-app-border/30", None)
        } else if result.crashed_indices.contains(&i) {
            (
                "bg-app-danger-dim",
                "text-app-danger line-through",
                "border-app-danger/30",
                Some(("flame", "h-3 w-3 text-app-danger")),
            )
        } else if result.invalid_indices.contains(&i) {
            (
                "bg-app-warning-dim",
                "text-app-warning line-through",
                "border-app-warning/30",
                Some(("alert-triangle", "h-3 w-3 text-app-warning")),
            )
        } else if result.unique_indices.contains(&i) {
            (
                "bg-app-success-dim",
                "text-app-success",
                "border-app-success/30",
                Some(("star", "h-3 w-3 fill-current text-app-success")),
            )
        } else {
            ("bg-app-surface", "text-app-text", "border-app-border", None)
        };
        let points = result.points_per_category.get(i).copied().unwrap_or(0);
        let colour = match points {
            1.. => "text-app-success",
            ..0 => "text-app-danger",
            0 => "text-app-text-muted",
        };
        html! {
            div class={ "flex flex-col gap-1 rounded-app-sm border p-2 " (bg) " " (border) } {
                div class="flex items-center justify-between" {
                    span class="text-[10px] font-medium uppercase tracking-wider text-app-text-muted" { (category) }
                    @if let Some((name, class)) = badge { span class="text-xs" { (icon(name, class)) } }
                }
                span class={ "text-sm font-medium " (text) } { (answer.unwrap_or("—")) }
                span class={ "text-[10px] font-semibold " (colour) } {
                    @if points > 0 { "+" } (points) " " (seen.t.s("pts", "pts"))
                }
            }
        }
    }

    fn results_view(&self, seen: &Seen) -> Html {
        let t = seen.t;
        let Some(round) = &self.results else { return html! {} };
        let mut players: Vec<&PlayerResult> = round.player_results.values().collect();
        players.sort_by_key(|p| -p.round_score);
        let mut board: Vec<(&String, i64)> = self.scores.iter().map(|(id, s)| (id, *s)).collect();
        board.sort_by_key(|e| -e.1);
        let you = t.s("you-label", "(you)");
        html! {
            div class="flex flex-col gap-6" data-key="results" {
                div class="text-center" {
                    h3 class="text-lg font-bold flex items-center justify-center gap-1.5" {
                        (t.with("round-of-category-crash-results", "Round {{current}} of {{total}}",
                            &[("current", &self.round), ("total", &self.total_rounds)]))
                    }
                    p class="text-sm text-app-text-muted" {
                        (t.s("letter-label", "Letter:")) " " span class="font-bold text-app-accent" { (round.letter) }
                    }
                }
                div class="flex flex-col gap-4" {
                    @for (idx, result) in players.iter().enumerate() {
                        @let mine = result.user_id == seen.me;
                        @let card = if mine { "border-app-accent/50 bg-app-accent/5" } else { "border-app-border" };
                        div class={ "surface-card rounded-app border p-4 " (card) } data-key=(result.user_id) {
                            div class="mb-3 flex items-center justify-between" {
                                div class="flex items-center gap-2" {
                                    @if idx == 0 { (icon("trophy", "size-4 text-app-warning")) }
                                    span class="font-semibold" {
                                        (result.user_name)
                                        @if mine { span class="ml-1 text-xs text-app-accent" { (you) } }
                                    }
                                }
                                div class="flex items-center gap-2" {
                                    span class="rounded bg-app-accent/10 px-2 py-0.5 text-sm font-bold text-app-accent" {
                                        "+" (result.round_score)
                                    }
                                }
                            }
                            div class="grid grid-cols-2 gap-2 sm:grid-cols-3 md:grid-cols-5" {
                                @for (i, cat) in round.categories.iter().enumerate() {
                                    (self.answer_card(seen, result, i, &cat.name))
                                }
                            }
                        }
                    }
                }
                div class="app-glass rounded-app p-4" {
                    h4 class="mb-3 flex items-center gap-2 text-sm font-bold uppercase tracking-wider text-app-text-muted" {
                        (icon("trending-up", "size-3.5")) (t.s("leaderboard", "Leaderboard"))
                    }
                    div class="flex flex-col gap-1.5" {
                        @for (idx, (id, score)) in board.iter().enumerate() {
                            @let mine = id.as_str() == seen.me;
                            @let row = if mine { "bg-app-accent/10 font-semibold" } else { "" };
                            div class={ "flex items-center justify-between rounded-app-sm px-3 py-1.5 text-sm " (row) } {
                                div class="flex items-center gap-2" {
                                    span class="w-5 text-right text-xs font-bold text-app-text-muted" { (idx + 1) "." }
                                    @if idx == 0 { (icon("star", "size-3 text-app-warning")) }
                                    span { (seen.lobby.players.iter().find(|p| p.user_id == **id).map_or(id.as_str(), |p| &p.user_name)) }
                                    @if mine { span class="text-xs text-app-accent" { (you) } }
                                }
                                span class="font-bold" { (score) }
                            }
                        }
                    }
                }
            }
        }
    }
}

// ─── Past matches (`CategoryCrashHistoryDetail.tsx`) ─────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    seq: i64,
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Raw>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Initial {
    rounds: Option<i64>,
    categories_per_round: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Log {
    actions: Vec<Entry>,
    initial_state: Option<Initial>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RoundStart {
    round: Option<i64>,
    letter: String,
    categories: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Given {
    category: String,
    answer: String,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Locked {
    user_id: String,
    answers: Vec<Given>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Crashed {
    crasher_id: String,
    target_user_id: String,
    category: Option<String>,
    category_index: Option<usize>,
    crashed_answer: String,
    /// Of the older `crash_result`.
    crashed_players: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Score {
    user_id: String,
    points: i64,
    valid_answers: Option<i64>,
    crashed_answers: Option<i64>,
    crashed_categories: Vec<String>,
    unique_categories: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RoundEnd {
    scores: Vec<Score>,
}

fn payload<T: serde::de::DeserializeOwned + Default>(entry: &Entry) -> T {
    entry.payload.as_ref().and_then(|raw| json::read(&raw.0)).unwrap_or_default()
}

fn history_view(log: &Log, seen: &Seen) -> Html {
    let t = seen.t;
    let of = |kind: &str| log.actions.iter().filter(|a| a.kind == kind).collect::<Vec<_>>();
    let starts = of("round_start");
    let locked = of("answers_locked");
    let ends = of("round_end");
    let players = &seen.lobby.players;
    let name =
        |id: &str| players.iter().find(|p| p.user_id == id).map_or_else(|| id.to_owned(), |p| p.user_name.clone());
    let mut standing: Vec<_> = players.iter().collect();
    standing.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mine = |id: &str| if id == seen.me { "text-app-accent font-semibold" } else { "" };
    html! {
        div class="space-y-4" data-testid="category-crash-history-detail" {
            @if let Some(initial) = &log.initial_state {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-1" { (t.s("game-settings", "Game Settings")) }
                    div class="flex flex-wrap gap-3 text-xs text-app-text-muted" {
                        span { (t.count("rounds-count", "Rounds: {{count}}", "Rounds: {{count}}", initial.rounds.unwrap_or(starts.len() as i64))) }
                        @if let Some(n) = initial.categories_per_round {
                            span { (t.count("categories-per-round", "Categories per Round: {{count}}", "Categories per Round: {{count}}", n)) }
                        }
                    }
                }
            }
            @for (idx, start) in starts.iter().enumerate() {
                @let round: RoundStart = payload(start);
                @let until = starts.get(idx + 1).map_or(i64::MAX, |n| n.seq);
                @let here = |a: &&&Entry| a.seq > start.seq && a.seq < until;
                @let answers: Vec<Locked> = locked.iter().filter(here).map(|a| payload(a)).collect();
                @let scores: Vec<Score> = ends.get(idx).map(|e| payload::<RoundEnd>(e).scores).unwrap_or_default();
                @let crashes: Vec<(&str, Crashed)> = log.actions.iter()
                    .filter(|a| (a.kind == "crash" || a.kind == "crash_result") && a.seq > start.seq && a.seq < until)
                    .map(|a| (a.kind.as_str(), payload(a)))
                    .collect();
                @let category_of = |c: &Crashed| c.category.clone()
                    .or_else(|| c.category_index.and_then(|i| round.categories.get(i).cloned()))
                    .unwrap_or_default();
                @let crashed = |user: &str, cat: &str| {
                    scores.iter().any(|s| s.user_id == user && s.crashed_categories.iter().any(|c| c == cat))
                        || crashes.iter().any(|(kind, c)| category_of(c) == cat && if *kind == "crash" {
                            c.target_user_id == user
                        } else {
                            c.crashed_players.iter().any(|p| p == user)
                        })
                };
                div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                    div class="flex items-center gap-3 mb-3" {
                        h4 class="text-sm font-semibold text-app-text-muted" {
                            (t.with("round-number-category-crash-history-detail", "Round {{num}}",
                                &[("num", &round.round.unwrap_or(idx as i64 + 1))]))
                        }
                        span class="text-2xl font-bold text-app-accent" { (round.letter) }
                    }
                    @if !round.categories.is_empty() {
                        div class="overflow-x-auto" {
                            table class="w-full text-xs" {
                                thead {
                                    tr class="text-left text-app-text-muted" {
                                        th class="pb-1 pr-2 font-medium" { (t.s("category", "Category")) }
                                        @for p in players {
                                            th class={ "pb-1 px-2 font-medium " (if p.user_id == seen.me { "text-app-accent" } else { "" }) } {
                                                (p.user_name)
                                            }
                                        }
                                    }
                                }
                                tbody {
                                    @for cat in &round.categories {
                                        tr class="border-t border-app-border" {
                                            td class="py-1 pr-2 font-medium text-app-text" { (cat) }
                                            @for p in players {
                                                @let answer = answers.iter().find(|a| a.user_id == p.user_id)
                                                    .and_then(|a| a.answers.iter().find(|g| g.category == *cat))
                                                    .map_or("—", |g| g.answer.as_str());
                                                @let is_crashed = crashed(&p.user_id, cat);
                                                @let safe = scores.iter().any(|s| s.user_id == p.user_id
                                                    && s.unique_categories.contains(cat));
                                                @let class = if is_crashed { "line-through text-app-danger" }
                                                    else if safe { "text-app-success" } else { "text-app-text-muted" };
                                                td class={ "py-1 px-2 " (class) } {
                                                    (answer)
                                                    @if is_crashed { span class="ml-1 text-[10px] no-underline" { "💥" } }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @if crashes.iter().any(|(kind, _)| *kind == "crash") {
                        div class="mt-3 pt-2 border-t border-app-border" {
                            span class="text-xs font-medium text-app-text-muted uppercase" { (t.s("crashes", "Crashes")) }
                            div class="space-y-0.5 mt-1" {
                                @for (_, c) in crashes.iter().filter(|(kind, _)| *kind == "crash") {
                                    div class="text-xs text-app-text-muted" {
                                        span class="text-app-danger" { "💥" } " "
                                        span class=(mine(&c.crasher_id)) { (name(&c.crasher_id)) }
                                        " " (t.s("crashed", "crashed")) " "
                                        span class=(mine(&c.target_user_id)) { (name(&c.target_user_id)) }
                                        @if !c.crashed_answer.is_empty() {
                                            (t.with("crashed-answer-possessive", "'s \"{{answer}}\"", &[("answer", &c.crashed_answer)]))
                                        }
                                        " " (t.s("in-category", "in")) " " (category_of(c))
                                    }
                                }
                            }
                        }
                    }
                    @if !scores.is_empty() {
                        @let ordered = { let mut o: Vec<&Score> = scores.iter().collect(); o.sort_by_key(|s| -s.points); o };
                        div class="mt-3 pt-2 border-t border-app-border" {
                            span class="text-xs font-medium text-app-text-muted uppercase" { (t.s("round-scores", "Round Scores")) }
                            div class="flex flex-wrap gap-3 mt-1" {
                                @for s in ordered {
                                    span class={ "text-xs " (if s.user_id == seen.me { "text-app-accent font-semibold" } else { "text-app-text-muted" }) } {
                                        (name(&s.user_id)) ": +" (s.points)
                                        @if let (Some(valid), Some(out)) = (s.valid_answers, s.crashed_answers) {
                                            span class="opacity-60 ml-0.5" { "(" (valid) "✓ " (out) "💥)" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                h4 class="text-sm font-semibold text-app-text-muted mb-2" { (t.s("final-scores", "Final Scores")) }
                div class="space-y-1" {
                    @for p in &standing {
                        @let rank = 1 + standing.iter().filter(|o| o.score > p.score).count();
                        div class={ "flex justify-between text-sm " (if p.user_id == seen.me { "text-app-accent font-semibold" } else { "text-app-text" }) } {
                            span { "#" (rank) " " (p.user_name) }
                            span class="font-mono" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        match heard {
            Heard::Snapshot(data) => self.snapshot(data, seen, out),
            Heard::Action(data) => self.action(data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Type(i, value) => {
                let Some(field) = self.answers.get_mut(i) else { return };
                *field = (!value.is_empty()).then_some(value);
                self.edited.insert(i);
                self.saves += 1;
                self.save_waits = Some(self.saves);
                // Short in the last seconds, so the save lands before the answers lock.
                let wait = if seen.timer.is_some_and(|(left, _)| left <= 3) { 150.0 } else { 1500.0 };
                out.later(wait, Msg::SaveDue(self.saves));
            }
            Msg::Commit => self.save(seen, out),
            Msg::SaveDue(n) => {
                if self.save_waits == Some(n) {
                    self.save(seen, out);
                }
            }
            Msg::Vote(target, category, crash) => {
                if !seen.spectator() {
                    let vote = if crash { "crash" } else { "safe" };
                    out.input("VOTE_ANSWER", VoteInput { target_user_id: &target, category_index: category, vote });
                }
            }
            Msg::Advance => {
                if seen.host() {
                    out.input("ADVANCE_VOTING", AdvanceInput { category_index: self.voting });
                }
            }
            Msg::ClearError(n) => {
                if n == self.errors {
                    self.error = None;
                }
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        html! {
            div class="flex w-full max-w-4xl flex-col gap-4 text-app-text" {
                @if let Some(error) = &self.error {
                    div role="alert" class="rounded-app-sm bg-app-danger-dim border border-app-danger/40 px-4 py-2 text-center text-sm text-app-danger" {
                        (error)
                    }
                }
                @match self.phase.as_str() {
                    "REVEAL" => { (self.reveal(seen)) },
                    "INPUT" => { (self.inputs(seen)) },
                    "PEER_REVIEW" => { (self.review(seen)) },
                    "ROUND_RESULTS" => { (self.results_view(seen)) },
                    _ => {},
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history_view(&json::read(&data.0).unwrap_or_default(), seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every phase the recorded games went through is drawn from what the server said.
    #[test]
    fn draws_the_recorded_games() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/category_crash.jsonl");
        for spectator in [false, true] {
            let (drawn, history) = crate::games::replayed::replay::<State>(trace, spectator, |_, _, _| {});
            for part in ["Round 1 of", "/5 answered", "Vote crash or safe", "Leaderboard", "Duplicate"] {
                assert!(drawn.contains(part), "no {part}");
            }
            assert!(history.contains("Round Scores"));
        }
    }
}
