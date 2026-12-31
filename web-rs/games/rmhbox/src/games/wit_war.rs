//! `components/rmhbox/minigames/wit-war`.

use std::collections::{BTreeMap, BTreeSet};

use kit::json::{self, Raw};
use kit::{number, use_t};
use maud::{Html, html};
use rmhbox_rules::constants::WW_MAX_ANSWER_LENGTH;
use rmhbox_rules::games::wit_war::{MatchupView, Prompt};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act};
use crate::icons::icon;

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    PromptReveal,
    Writing,
    Voting,
    MatchupResults,
    RoundResults,
    GameOver,
}

impl Phase {
    fn read(name: &str) -> Option<Self> {
        Some(match name {
            "PROMPT_REVEAL" => Phase::PromptReveal,
            "WRITING" => Phase::Writing,
            "VOTING" => Phase::Voting,
            "MATCHUP_RESULTS" => Phase::MatchupResults,
            "ROUND_RESULTS" => Phase::RoundResults,
            "GAME_OVER" => Phase::GameOver,
            _ => return None,
        })
    }
}

/// Everything an action or a snapshot of this game may carry. A matchup's own fields stand flat in a player's
/// snapshot and in `WW_MATCHUP_START`.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Wire {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Box<Wire>>,
    phase: String,
    round: Option<u32>,
    current_round: Option<u32>,
    total_rounds: Option<u32>,
    scores: Option<BTreeMap<String, f64>>,
    prompts: Option<Vec<Prompt>>,
    submitted_count: Option<u32>,
    total_players: Option<u32>,
    has_submitted: Option<bool>,
    matchup_index: Option<usize>,
    total_matchups: Option<usize>,
    is_author: Option<bool>,
    my_vote: Option<String>,
    vote_count: Option<u32>,
    total_voters: Option<u32>,
    audience_count: Option<u32>,
    count: Option<u32>,
    time_remaining: Option<f64>,
    current_matchup: Option<MatchupView>,
    matchup: Option<MatchupView>,
    matchups: Option<Vec<MatchupView>>,
    prompt_text: Option<String>,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    round: u32,
    total_rounds: u32,
    prompts: Vec<Prompt>,
    submitted_count: u32,
    total_players: u32,
    has_submitted: bool,
    scores: BTreeMap<String, f64>,
    answers: BTreeMap<usize, String>,
    sent: BTreeSet<usize>,
    matchup_index: usize,
    total_matchups: usize,
    matchup: Option<MatchupView>,
    author: bool,
    my_vote: Option<String>,
    vote_count: u32,
    total_voters: u32,
    result: Option<MatchupView>,
    round_matchups: Vec<MatchupView>,
    audience: u32,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Answer(usize, String),
    Send(usize),
    LockIn,
    Vote(String),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer<'a> {
    prompt_index: usize,
    answer: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Vote<'a> {
    matchup_index: usize,
    voted_for_user_id: &'a str,
}

impl State {
    fn typed(&self, index: usize) -> &str {
        self.answers.get(&index).map_or("", |a| a.trim())
    }

    fn submit(&mut self, index: usize, out: &mut Out) {
        let answer = self.typed(index);
        if answer.is_empty() {
            return;
        }
        out.input("WW_SUBMIT_ANSWER", Answer { prompt_index: index, answer });
        self.sent.insert(index);
    }

    /// Everything typed and not yet sent goes, and nothing more is taken.
    fn submit_all(&mut self, out: &mut Out) {
        let unsent: Vec<usize> =
            self.prompts.iter().map(|p| p.prompt_index).filter(|i| !self.sent.contains(i)).collect();
        for index in unsent {
            self.submit(index, out);
        }
        self.has_submitted = true;
    }

    fn new_prompts(&mut self, prompts: Vec<Prompt>) {
        let same = prompts.len() == self.prompts.len()
            && prompts.iter().zip(&self.prompts).all(|(a, b)| a.prompt_index == b.prompt_index);
        if !same {
            self.answers.clear();
            self.sent.clear();
        }
        self.prompts = prompts;
    }

    fn actions(&mut self, mut data: Wire, seen: &Seen, out: &mut Out) {
        let kind = std::mem::take(&mut data.kind);
        let p = data.payload.take().map_or_else(Wire::default, |p| *p);
        match kind.as_str() {
            "WW_PROMPT_REVEAL" => {
                self.phase = Phase::PromptReveal;
                self.round = p.round.unwrap_or(self.round);
                self.total_rounds = p.total_rounds.unwrap_or(self.total_rounds);
                self.answers.clear();
                self.sent.clear();
                self.prompts = p.prompts.unwrap_or_default();
                self.has_submitted = false;
                self.my_vote = None;
                out.sfx("swoosh");
            }
            "WW_PHASE_CHANGE" => {
                if p.phase == "PROMPT_REVEAL" {
                    self.phase = Phase::PromptReveal;
                    self.round = p.round.unwrap_or(self.round);
                }
            }
            "WW_WRITING_START" => {
                self.phase = Phase::Writing;
                out.sfx("chime");
            }
            // Time is up: what was typed goes by itself.
            "WW_WRITING_END" => {
                if !self.has_submitted && !seen.spectator() {
                    self.submit_all(out);
                }
            }
            "WW_SUBMIT_COUNT" => {
                self.submitted_count = p.submitted_count.unwrap_or(0);
                self.total_players = p.total_players.unwrap_or(0);
            }
            "WW_ANSWER_ACCEPTED" => out.sfx("click"),
            "WW_MATCHUP_START" => {
                self.phase = Phase::Voting;
                self.matchup_index = p.matchup_index.unwrap_or(0);
                self.total_matchups = p.total_matchups.unwrap_or(0);
                self.my_vote = None;
                self.vote_count = 0;
                self.audience = 0;
                let connected = seen.lobby.players.iter().filter(|p| p.is_connected).count();
                self.total_voters = connected.saturating_sub(2).max(1) as u32;
                out.sfx("swoosh");
            }
            "WW_VOTE_COUNT" => {
                self.vote_count = p.vote_count.unwrap_or(0);
                self.total_voters = p.total_voters.unwrap_or(0);
            }
            "WW_AUDIENCE_COUNT" => self.audience = p.count.unwrap_or(0),
            "WW_MATCHUP_RESULT" => {
                self.phase = Phase::MatchupResults;
                if let Some(scores) = p.scores {
                    self.scores = scores;
                }
                if self.result.as_ref().is_some_and(|m| m.is_wit_wham) {
                    out.sfx("victoryFanfare");
                } else {
                    out.sfx("scoreDing");
                }
            }
            "WW_ROUND_RESULTS" => {
                self.phase = Phase::RoundResults;
                if let Some(scores) = p.scores {
                    self.scores = scores;
                }
                self.round_matchups = p.matchups.unwrap_or_default();
                self.round = p.round.unwrap_or(self.round);
                self.total_rounds = p.total_rounds.unwrap_or(self.total_rounds);
                out.sfx("scoreDing");
            }
            "TIMER_TICK" => {
                let time = p.time_remaining.or(data.time_remaining);
                if time.is_some_and(|t| t > 0.0 && t <= 5.0) {
                    out.sfx("countdownBeep");
                }
            }
            _ => {}
        }
    }

    fn snapshot(&mut self, data: Wire, raw: &str, me: &str) {
        let phase = Phase::read(&data.phase);
        if let Some(phase) = phase {
            self.phase = phase;
        }
        if let Some(round) = data.current_round.filter(|r| *r > 0) {
            self.round = round;
        }
        if let Some(total) = data.total_rounds.filter(|r| *r > 0) {
            self.total_rounds = total;
        }
        if let Some(scores) = data.scores {
            self.scores = scores;
        }
        if let Some(prompts) = data.prompts {
            self.new_prompts(prompts);
        }
        if let Some(count) = data.submitted_count {
            self.submitted_count = count;
        }
        if let Some(total) = data.total_players {
            self.total_players = total;
        }
        if let Some(done) = data.has_submitted {
            self.has_submitted = done;
        }
        if let Some(index) = data.matchup_index {
            self.matchup_index = index;
        }
        if let Some(total) = data.total_matchups {
            self.total_matchups = total;
        }
        match phase {
            Some(Phase::Voting) => {
                // A spectator's snapshot has `currentMatchup`; a player's has the fields flat.
                let flat = data.prompt_text.is_some();
                let matchup = data.current_matchup.or_else(|| flat.then(|| json::read(raw)).flatten());
                if let Some(m) = matchup {
                    self.author = m.player_a == me || m.player_b == me;
                    self.matchup = Some(m);
                }
                if let Some(author) = data.is_author {
                    self.author = author;
                }
                if let Some(count) = data.vote_count {
                    self.vote_count = count;
                }
                if let Some(total) = data.total_voters {
                    self.total_voters = total;
                }
                if let Some(count) = data.audience_count {
                    self.audience = count;
                }
                self.my_vote = data.my_vote;
            }
            Some(Phase::MatchupResults) => {
                if let Some(m) = data.current_matchup.or(data.matchup) {
                    self.result = Some(m);
                }
            }
            Some(Phase::RoundResults | Phase::GameOver) => {
                if let Some(matchups) = data.matchups {
                    self.round_matchups = matchups;
                }
            }
            _ => {}
        }
    }

    fn reveal(&self, seen: &Seen) -> Html {
        html! {
            div class="flex flex-col items-center gap-6 py-8" data-key="ww-reveal" {
                div class="flex items-center gap-2 text-lg font-semibold text-app-text-muted" {
                    (icon("sparkles", "h-5 w-5"))
                    span {
                        (seen.t.with("round-of", "Round {{round}} of {{totalRounds}}",
                            &[("round", &self.round.max(1)), ("totalRounds", &self.total_rounds)]))
                    }
                }
                h2 class="text-2xl font-bold text-app-text" { (seen.t.s("your-prompts", "Your Prompts")) }
                div class="flex flex-col gap-4 w-full" {
                    @for (i, prompt) in self.prompts.iter().enumerate() {
                        div class="app-glass rounded-app p-5" data-key=(prompt.prompt_index) {
                            div class="text-xs font-medium text-app-text-muted mb-2" {
                                (seen.t.with("prompt-number", "Prompt {{number}}", &[("number", &(i + 1))]))
                            }
                            div class="text-lg font-medium text-app-text" { (prompt.prompt_text) }
                        }
                    }
                }
                p class="text-sm text-app-text-muted text-center" {
                    (seen.t.s("get-ready-to-write", "Get ready to write your answers..."))
                }
            }
        }
    }

    fn done(&self, seen: &Seen) -> std::borrow::Cow<'static, str> {
        seen.t.with(
            "submitted-count-done",
            "{{submittedCount}}/{{totalPlayers}} done",
            &[("submittedCount", &self.submitted_count), ("totalPlayers", &self.total_players)],
        )
    }

    fn writing(&self, seen: &Seen) -> Html {
        let filled = self.prompts.iter().all(|p| !self.typed(p.prompt_index).is_empty());
        html! {
            div class="flex flex-col gap-6 py-4" data-key="ww-writing" {
                div class="flex items-center justify-between" {
                    h2 class="text-xl font-bold text-app-text flex items-center gap-2" {
                        (icon("pencil", "h-5 w-5"))
                        (seen.t.s("write-your-answers", "Write Your Answers"))
                    }
                    span class="text-sm text-app-text-muted" { (self.done(seen)) }
                }
                div class="flex flex-col gap-5" {
                    @for (i, prompt) in self.prompts.iter().enumerate() {
                        @let index = prompt.prompt_index;
                        @let value = self.answers.get(&index).map_or("", String::as_str);
                        @let sent = self.sent.contains(&index);
                        div class="app-glass rounded-app p-4" data-key=(index) {
                            div class="text-sm font-medium text-app-text-muted mb-2" {
                                (seen.t.with("prompt-number", "Prompt {{number}}", &[("number", &(i + 1))]))
                            }
                            div class="text-base font-medium text-app-text mb-3" { (prompt.prompt_text) }
                            div class="relative" {
                                textarea aria-label=(seen.t.s("field-answer", "Your answer"))
                                    maxlength=(WW_MAX_ANSWER_LENGTH) rows="2"
                                    disabled[self.has_submitted || sent]
                                    placeholder=(seen.t.s("type-your-answer", "Type your answer..."))
                                    data-input=(act(Msg::Answer(index, "$value".to_owned())))
                                    class="w-full rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-app-text placeholder:text-app-text-muted/50 focus:outline-none focus:ring-2 focus:ring-app-accent disabled:opacity-50 resize-none" {
                                    (value)
                                }
                                div class="flex items-center justify-between mt-1" {
                                    span class="text-xs text-app-text-muted" {
                                        (value.encode_utf16().count()) "/" (WW_MAX_ANSWER_LENGTH)
                                    }
                                    @if sent {
                                        span class="flex items-center gap-1 text-xs text-app-success" {
                                            (icon("check", "h-3 w-3")) " " (seen.t.s("sent", "Sent"))
                                        }
                                    } @else {
                                        button type="button" disabled[value.trim().is_empty() || self.has_submitted]
                                            data-do=(act(Msg::Send(index)))
                                            class="flex items-center gap-1 rounded-app-sm bg-app-accent px-3 py-1 text-xs font-medium text-app-accent-fg disabled:opacity-40 hover:opacity-90 transition-opacity" {
                                            (icon("send", "h-3 w-3")) " " (seen.t.s("submit", "Submit"))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                @if self.has_submitted {
                    div class="text-center text-sm text-app-text-muted py-2" {
                        (seen.t.s("answers-locked-waiting", "Answers locked in! Waiting for other players..."))
                    }
                } @else {
                    button type="button" disabled[!filled] data-do=(act(Msg::LockIn))
                        class="w-full rounded-app bg-app-accent py-3 text-base font-bold text-app-accent-fg disabled:opacity-40 hover:opacity-90 transition-opacity" {
                        @if filled {
                            (seen.t.s("lock-in-all-answers", "Lock In All Answers"))
                        } @else {
                            (seen.t.s("fill-in-all-prompts", "Fill in all prompts to submit"))
                        }
                    }
                }
            }
        }
    }

    fn choice(&self, player: &str, answer: Option<&str>) -> Html {
        let tone = match &self.my_vote {
            Some(mine) if mine == player => "border-app-accent bg-app-accent/10",
            Some(_) => "border-app-border opacity-50",
            None => "border-app-border hover:border-app-accent/50",
        };
        html! {
            button type="button" disabled[self.my_vote.is_some()] aria-pressed=(self.my_vote.as_deref() == Some(player))
                data-do=(act(Msg::Vote(player.to_owned())))
                class=(format!("surface-card rounded-app border-2 p-5 text-left transition-colors {tone}")) {
                div class="text-base font-medium text-app-text" { (answer.unwrap_or("")) }
            }
        }
    }

    fn voting(&self, m: &MatchupView, seen: &Seen) -> Html {
        let author = self.author && !seen.spectator();
        html! {
            div class="w-full" data-key=(format!("ww-voting-{}", self.matchup_index)) {
                @if seen.spectator() {
                    p class="mb-2 flex items-center justify-center gap-2 text-center text-xs text-app-text-muted" {
                        (icon("users", "h-3.5 w-3.5"))
                        (use_t("f-party").with("audience-banner",
                            "You are in the audience: {{voters}} voting. The crowd counts as one vote.",
                            &[("voters", &self.audience)]))
                    }
                }
                div class="flex flex-col gap-6 py-4" {
                    div class="flex items-center justify-between" {
                        div class="flex items-center gap-2 text-sm font-medium text-app-text-muted" {
                            (icon("vote", "h-4 w-4"))
                            (seen.t.with("matchup-index-of-total", "Matchup {{current}} of {{total}}",
                                &[("current", &(self.matchup_index + 1)), ("total", &self.total_matchups)]))
                        }
                        span class="text-sm text-app-text-muted" {
                            (seen.t.with("vote-count-of-total", "{{voteCount}}/{{totalVoters}} voted",
                                &[("voteCount", &self.vote_count), ("totalVoters", &self.total_voters)]))
                        }
                    }
                    (prompt_card(seen, &m.prompt_text))
                    @if author {
                        div class="flex flex-col items-center gap-3 py-8 text-app-text-muted" {
                            (icon("eye", "h-8 w-8"))
                            p class="text-sm font-medium" {
                                (seen.t.s("author-spectating", "This is your matchup — sit back and watch!"))
                            }
                            p class="text-xs" {
                                (seen.t.s("audience-voting", "The audience is voting on your answer right now."))
                            }
                        }
                    } @else {
                        div class="flex flex-col gap-3" {
                            p class="text-sm text-center text-app-text-muted" {
                                (seen.t.s("which-answer-better", "Which answer is better?"))
                            }
                            div class="grid grid-cols-1 sm:grid-cols-2 gap-3" {
                                (self.choice(&m.player_a, m.answer_a.as_deref()))
                                (self.choice(&m.player_b, m.answer_b.as_deref()))
                            }
                            @if self.my_vote.is_some() {
                                p class="text-sm text-center text-app-text-muted" role="status" {
                                    (seen.t.s("vote-cast-waiting", "Vote cast! Waiting for others..."))
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn results(&self, seen: &Seen) -> Html {
        let over = self.phase == Phase::GameOver;
        let mut ranked: Vec<(&String, f64)> = self.scores.iter().map(|(id, s)| (id, *s)).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let player = |id: &str| {
            let found = seen.lobby.players.iter().find(|p| p.user_id == id);
            found.map_or("Unknown", |p| &p.user_name).to_owned()
        };
        html! {
            div class="flex flex-col gap-6 py-4" data-key="ww-results" {
                div class="text-center" {
                    @if over {
                        div class="flex flex-col items-center gap-2" {
                            (icon("crown", "h-10 w-10 text-app-warning"))
                            h2 class="text-2xl font-black text-app-text" { (seen.t.s("final-results", "Final Results")) }
                        }
                    } @else {
                        h2 class="text-xl font-bold text-app-text" {
                            (seen.t.with("round-standings", "Round {{round}} of {{totalRounds}} — Standings",
                                &[("round", &self.round), ("totalRounds", &self.total_rounds)]))
                        }
                    }
                }
                div class="flex flex-col gap-2" {
                    @for (i, (id, score)) in ranked.iter().enumerate() {
                        @let first = i == 0;
                        div data-key=(id) class=(if first {
                            "surface-card flex items-center justify-between rounded-app border p-3 border-app-warning/40 bg-app-warning/10"
                        } else {
                            "surface-card flex items-center justify-between rounded-app border p-3 border-app-border"
                        }) {
                            div class="flex items-center gap-3" {
                                span class=(if first {
                                    "text-lg font-black w-8 text-center text-app-warning"
                                } else {
                                    "text-lg font-black w-8 text-center text-app-text-muted"
                                }) {
                                    @if first { (icon("trophy", "h-5 w-5 mx-auto")) } @else { "#" (i + 1) }
                                }
                                span class="font-semibold text-app-text" { (player(id)) }
                            }
                            span class=(if first { "text-lg font-bold text-app-warning" } else { "text-lg font-bold text-app-text" }) {
                                (number(*score))
                            }
                        }
                    }
                }
                @if !self.round_matchups.is_empty() {
                    div class="flex flex-col gap-3" {
                        h3 class="text-sm font-semibold text-app-text-muted uppercase tracking-wider" {
                            (seen.t.s("round-matchups", "Round Matchups"))
                        }
                        @for m in &self.round_matchups {
                            div class="surface-card rounded-app-sm p-3" {
                                div class="text-xs text-app-text-muted mb-1" { (m.prompt_text) }
                                (split(seen, m, false,
                                    m.player_a_name.as_deref().unwrap_or("A"), m.player_b_name.as_deref().unwrap_or("B")))
                                @if m.is_wit_wham {
                                    div class="flex items-center gap-1 mt-1 text-xs text-app-warning font-bold" {
                                        (icon("zap", "h-3 w-3")) " WIT-WHAM!"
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

/// `WW_MATCHUP_START`'s payload is a matchup with a few fields more.
#[derive(Default, Deserialize)]
struct Payload {
    #[serde(default)]
    payload: Option<MatchupView>,
}

fn prompt_card(seen: &Seen, text: &str) -> Html {
    html! {
        div class="app-glass rounded-app p-4 text-center" {
            div class="text-xs font-medium text-app-text-muted mb-1" { (seen.t.s("the-prompt", "The prompt:")) }
            div class="text-lg font-bold text-app-text" { (text) }
        }
    }
}

/// Two answers side by side with who and how many, as the round's summary and the history show them.
fn split(seen: &Seen, m: &MatchupView, history: bool, a: &str, b: &str) -> Html {
    let weight = if history { "font-semibold" } else { "font-bold" };
    let side = |player: &str, right: bool| {
        let tone = if m.winner_id.as_deref() == Some(player) {
            format!("{weight} text-app-success")
        } else {
            "text-app-text".to_owned()
        };
        format!("flex-1 {}{tone}", if right { "text-right " } else { "" })
    };
    let who = |name: &str, percent: f64| {
        if history { format!("— {name} ({percent}%)") } else { format!("({name}) {percent}%") }
    };
    html! {
        div class=(if history { "flex items-start justify-between gap-2" } else { "flex items-center justify-between gap-2 text-sm" }) {
            div class=(side(&m.player_a, false)) {
                "“" (m.answer_a.as_deref().unwrap_or("")) "”"
                span class="text-xs text-app-text-muted ml-1" { (who(a, m.vote_percent_a)) }
            }
            span class=(if history { "text-app-text-muted text-xs mt-1" } else { "text-app-text-muted text-xs shrink-0" }) {
                (seen.t.s("vs", "vs"))
            }
            div class=(side(&m.player_b, true)) {
                "“" (m.answer_b.as_deref().unwrap_or("")) "”"
                span class="text-xs text-app-text-muted ml-1" { (who(b, m.vote_percent_b)) }
            }
        }
    }
}

fn matchup_result(m: &MatchupView, seen: &Seen, index: usize) -> Html {
    let draw = m.winner_id.is_none();
    let a_won = m.winner_id.as_deref() == Some(m.player_a.as_str());
    let b_won = !a_won && !draw;
    let side = |won: bool, answer: Option<&str>, name: Option<&str>, key: &str, english: &'static str| {
        html! {
            div class=(if won {
                "surface-card rounded-app border-2 p-4 border-app-success/60 bg-app-success/10"
            } else {
                "surface-card rounded-app border-2 p-4 border-app-border"
            }) {
                @if won { (icon("trophy", "h-4 w-4 text-app-success mb-1")) }
                div class="text-sm font-medium text-app-text mb-2" { (answer.unwrap_or("")) }
                div class="text-xs font-semibold text-app-text-muted" { "— " (name.unwrap_or_else(|| seen.t.s(key, english))) }
            }
        }
    };
    html! {
        div class="flex flex-col gap-5 py-4 w-full" data-key=(format!("ww-result-{index}")) {
            @if m.is_wit_wham {
                div class="flex items-center justify-center gap-2 rounded-app bg-app-warning/20 border border-app-warning/40 py-3 px-4" {
                    (icon("zap", "h-6 w-6 text-app-warning"))
                    span class="text-lg font-black text-app-warning tracking-wide" { "WIT-WHAM!" }
                    (icon("zap", "h-6 w-6 text-app-warning"))
                }
            }
            (prompt_card(seen, &m.prompt_text))
            div class="grid grid-cols-2 gap-3" {
                (side(a_won, m.answer_a.as_deref(), m.player_a_name.as_deref(), "player-a", "Player A"))
                (side(b_won, m.answer_b.as_deref(), m.player_b_name.as_deref(), "player-b", "Player B"))
            }
            div class="w-full" {
                div class="flex justify-between text-sm font-bold mb-1" {
                    span class=(if a_won { "text-app-success" } else { "text-app-text-muted" }) { (m.vote_percent_a) "%" }
                    span class=(if b_won { "text-app-success" } else { "text-app-text-muted" }) { (m.vote_percent_b) "%" }
                }
                div class="flex h-3 rounded-full overflow-hidden bg-app-border" {
                    div class=(if a_won { "h-full bg-app-success" } else { "h-full bg-app-text-muted/30" })
                        style=(format!("width:{}%", m.vote_percent_a)) {}
                    div class=(if b_won { "h-full bg-app-success" } else { "h-full bg-app-text-muted/30" })
                        style=(format!("width:{}%", m.vote_percent_b)) {}
                }
            }
            @if draw {
                div class="text-center text-sm font-medium text-app-text-muted" { (seen.t.s("its-a-tie", "It's a tie!")) }
            }
        }
    }
}

// ─── The past game ───────────────────────────────────────────────

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Resolved {
    round: u32,
    prompt: String,
    #[serde(rename = "playerA")]
    player_a: String,
    #[serde(rename = "playerB")]
    player_b: String,
    #[serde(rename = "answerA")]
    answer_a: Option<String>,
    #[serde(rename = "answerB")]
    answer_b: Option<String>,
    #[serde(rename = "votePercentA")]
    vote_percent_a: f64,
    #[serde(rename = "votePercentB")]
    vote_percent_b: f64,
    #[serde(rename = "scoreA")]
    score_a: f64,
    #[serde(rename = "scoreB")]
    score_b: f64,
    winner_id: Option<String>,
    is_wit_wham: bool,
}

#[derive(Default, Deserialize)]
struct Action {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    payload: Option<Raw>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Initial {
    total_rounds: Option<u32>,
    player_count: Option<u32>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    game_log: Option<Box<Log>>,
    initial_state: Option<Initial>,
    actions: Vec<Action>,
}

fn past(data: &Raw, seen: &Seen) -> Html {
    let Some(mut log) = json::read::<Log>(&data.0) else { return html! {} };
    if let Some(inner) = log.game_log.take() {
        log = *inner;
    }
    let matchups: Vec<Resolved> = log
        .actions
        .iter()
        .filter(|a| a.kind == "matchup_resolved")
        .filter_map(|a| json::read(&a.payload.as_ref()?.0))
        .collect();
    let total = log.initial_state.as_ref().and_then(|i| i.total_rounds).unwrap_or(1).clamp(1, 20);
    let mut scores: BTreeMap<&str, f64> = BTreeMap::new();
    for m in &matchups {
        *scores.entry(&m.player_a).or_insert(0.0) += m.score_a;
        *scores.entry(&m.player_b).or_insert(0.0) += m.score_b;
    }
    let mut ranked: Vec<(&str, f64)> = scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    let block = "rounded-app-sm border border-app-border bg-app-bg p-3 space-y-3";
    html! {
        div class="space-y-4" data-testid="wit-war-history-detail" {
            @if let Some(initial) = &log.initial_state {
                div class="rounded-app-sm border border-app-border bg-app-bg p-3" {
                    h4 class="text-xs font-semibold text-app-text-muted uppercase mb-1" {
                        (seen.t.s("game-settings", "Game Settings"))
                    }
                    div class="flex flex-wrap gap-3 text-xs text-app-text-muted" {
                        span { (seen.t.count("rounds-count", "Rounds: {{count}}", "Rounds: {{count}}", (total) as i64)) }
                        span {
                            (seen.t.count("players-count", "Players: {{count}}", "Players: {{count}}", (initial.player_count.unwrap_or(ranked.len() as u32)) as i64))
                        }
                    }
                }
            }
            @for round in 1..=total {
                @let these = matchups.iter().filter(|m| m.round.clamp(1, total) == round).collect::<Vec<_>>();
                div class=(block) {
                    h4 class="text-sm font-bold text-app-text" {
                        (seen.t.with("round-number", "Round {{number}}", &[("number", &round)]))
                    }
                    @for m in &these {
                        @let mine = m.player_a == seen.me || m.player_b == seen.me;
                        @let view = MatchupView {
                            player_a: m.player_a.clone(), player_b: m.player_b.clone(),
                            answer_a: m.answer_a.clone(), answer_b: m.answer_b.clone(),
                            vote_percent_a: m.vote_percent_a, vote_percent_b: m.vote_percent_b,
                            winner_id: m.winner_id.clone(), ..MatchupView::default()
                        };
                        div class=(if mine {
                            "rounded-app-sm border p-2 text-sm border-app-accent/30 bg-app-accent/5"
                        } else {
                            "rounded-app-sm border p-2 text-sm border-app-border"
                        }) {
                            div class="text-xs text-app-text-muted mb-1" { (m.prompt) }
                            (split(seen, &view, true, seen.name(&m.player_a), seen.name(&m.player_b)))
                            @if m.is_wit_wham {
                                div class="flex items-center gap-1 mt-1 text-xs text-app-warning font-bold" {
                                    (icon("zap", "h-3 w-3")) " WIT-WHAM!"
                                }
                            }
                        }
                    }
                    @if these.is_empty() {
                        p class="text-xs text-app-text-muted" {
                            (seen.t.s("no-matchup-data", "No matchup data available."))
                        }
                    }
                }
            }
            div class="rounded-app-sm border border-app-border bg-app-bg p-4" {
                h4 class="text-sm font-semibold text-app-text-muted mb-2" { (seen.t.s("final-scores", "Final Scores")) }
                div class="space-y-1" {
                    @for (i, (id, score)) in ranked.iter().enumerate() {
                        div class=(if *id == seen.me {
                            "flex justify-between text-sm text-app-accent font-semibold"
                        } else {
                            "flex justify-between text-sm text-app-text"
                        }) {
                            span { "#" (i + 1) " " (seen.name(id)) }
                            span class="font-mono" { (score) }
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
            Heard::Snapshot(data) => {
                if let Some(read) = json::read::<Wire>(data) {
                    self.snapshot(read, data, seen.me);
                }
            }
            Heard::Action(data) => {
                let Some(read) = json::read::<Wire>(data) else { return };
                // The two payloads that are a matchup with more in them are read again as one.
                let matchup = || json::read::<Payload>(data).and_then(|p| p.payload);
                match read.kind.as_str() {
                    "WW_MATCHUP_START" => {
                        self.matchup = matchup();
                        self.author =
                            self.matchup.as_ref().is_some_and(|m| m.player_a == seen.me || m.player_b == seen.me);
                    }
                    "WW_MATCHUP_RESULT" => self.result = matchup(),
                    _ => {}
                }
                self.actions(read, seen, out);
            }
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Answer(index, text) => {
                if !self.has_submitted && !self.sent.contains(&index) {
                    self.answers.insert(index, text);
                }
            }
            Msg::Send(index) => {
                if self.phase == Phase::Writing && !self.has_submitted && !self.sent.contains(&index) {
                    self.submit(index, out);
                }
            }
            Msg::LockIn => {
                if self.phase == Phase::Writing && !self.has_submitted {
                    self.submit_all(out);
                }
            }
            Msg::Vote(player) => {
                if self.phase != Phase::Voting || self.my_vote.is_some() {
                    return;
                }
                let action = if seen.spectator() { "AUDIENCE_VOTE" } else { "WW_CAST_VOTE" };
                out.input(action, Vote { matchup_index: self.matchup_index, voted_for_user_id: &player });
                self.my_vote = Some(player);
                out.sfx("click");
            }
        }
    }

    fn view(&self, seen: &Seen) -> Html {
        let audience = seen.spectator();
        html! {
            div class="flex flex-col items-center w-full max-w-2xl mx-auto px-4" {
                @match self.phase {
                    Phase::PromptReveal | Phase::Writing if audience => {
                        div class="flex w-full flex-col items-center gap-2 py-8 text-center" data-key="ww-audience" {
                            p class="text-base font-medium text-app-text" {
                                (seen.t.s("ww-audience-writing", "Players are writing their answers"))
                            }
                            @if self.phase == Phase::Writing {
                                p class="text-sm text-app-text-muted" { (self.done(seen)) }
                            }
                        }
                    }
                    Phase::PromptReveal => { div class="w-full" { (self.reveal(seen)) } }
                    Phase::Writing => { div class="w-full" { (self.writing(seen)) } }
                    Phase::Voting => {
                        @if let Some(m) = &self.matchup { (self.voting(m, seen)) }
                    }
                    Phase::MatchupResults => {
                        @if let Some(m) = &self.result { (matchup_result(m, seen, self.matchup_index)) }
                    }
                    Phase::RoundResults | Phase::GameOver => { div class="w-full" { (self.results(seen)) } }
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        past(data, seen)
    }
}
