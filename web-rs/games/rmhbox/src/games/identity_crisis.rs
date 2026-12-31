//! `components/rmhbox/minigames/identity-crisis`. The page never holds the reader's own identity before the reveal:
//! the server does not send it. Questions are members' text and are shown with `dir="auto"`.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use kit::{Html, T, html, use_t};
use rmhbox_rules::games::identity_crisis as wire;
use rmhbox_rules::types::LobbyState;
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};
use crate::icons::icon;

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    TypeQuestion(String),
    Ask,
    TypeGuess(String),
    Guess,
    Vote(String),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    Assign,
    Ask,
    Vote,
    Result,
    Final,
    Reveal,
}

fn phase(word: &str) -> Option<Phase> {
    Some(match word {
        "ASSIGN" => Phase::Assign,
        "ASK" => Phase::Ask,
        "VOTE" => Phase::Vote,
        "RESULT" => Phase::Result,
        "FINAL" => Phase::Final,
        "REVEAL" => Phase::Reveal,
        _ => return None,
    })
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    others: Vec<wire::Other>,
    order: Vec<String>,
    turn: i64,
    total_slots: i64,
    asker: Option<String>,
    asker_name: String,
    asker_identity: Option<wire::IdentityView>,
    question: Option<wire::Question>,
    received: u32,
    voters: u32,
    my_vote: Option<String>,
    result: Option<wire::Verdict>,
    history: Vec<wire::PastQuestion>,
    statuses: BTreeMap<String, String>,
    scores: BTreeMap<String, i64>,
    finalists: Vec<String>,
    final_guessed: bool,
    /// Whether the last guess was right.
    feedback: Option<bool>,
    reveal: Option<Vec<wire::Revealed>>,
    time: i64,
    announcement: String,
    typed_question: String,
    asked: bool,
    typed_guess: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Tick {
    time_remaining: Option<i64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Ticked {
    payload: Tick,
    time_remaining: Option<i64>,
}

/// A name may be a member's pack line: inside a sentence it is isolated, so the sentence keeps its order.
fn isolate(text: &str) -> String {
    ["\u{2068}", text, "\u{2069}"].concat()
}

fn words() -> T {
    use_t("identity-crisis")
}

fn plurality_word(t: T, plurality: &str) -> &'static str {
    match plurality {
        "yes" => t.s("plurality-yes", "Yes"),
        "no" => t.s("plurality-no", "No"),
        "maybe" => t.s("plurality-maybe", "Maybe"),
        _ => t.s("plurality-split", "Split"),
    }
}

impl State {
    fn name<'a>(&'a self, id: &str, seen: &'a Seen) -> &'a str {
        if id == seen.me {
            return seen.name(id);
        }
        self.others.iter().find(|o| o.user_id == id).map_or("", |o| &o.user_name)
    }

    fn mine<'a>(&'a self, seen: &Seen) -> Option<&'a str> {
        self.statuses.get(seen.me).map(String::as_str)
    }

    fn set_scores(&mut self, scores: BTreeMap<String, i64>, seen: &Seen, out: &mut Out) {
        if let Some(mine) = scores.get(seen.me) {
            out.score(Some(*mine as f64));
        }
        self.scores = scores;
    }

    fn vote_open(&self, seen: &Seen) -> bool {
        self.phase == Phase::Vote
            && !seen.spectator()
            && self.asker.as_deref() != Some(seen.me)
            && self.my_vote.is_none()
    }

    fn snapshot(&mut self, s: wire::Snapshot, seen: &Seen, out: &mut Out) {
        let Some(now) = s.phase.as_deref().and_then(phase) else { return };
        if self.turn != s.turn_number {
            (self.typed_question, self.asked) = (String::new(), false);
        }
        self.phase = now;
        self.others = s.others;
        self.order = s.order;
        self.turn = s.turn_number;
        self.total_slots = s.total_slots;
        self.asker = s.asker_id;
        self.asker_name = s.asker_name.unwrap_or_default();
        self.asker_identity = s.asker_identity;
        self.question = s.question;
        self.received = s.votes_received;
        self.voters = s.total_voters;
        self.my_vote = s.my_vote;
        self.result = s.result;
        self.history = s.question_history;
        self.statuses = s.statuses;
        self.finalists = s.finalists;
        self.final_guessed = s.my_final_guessed;
        self.reveal = s.reveal;
        self.time = s.time_remaining;
        self.set_scores(s.scores, seen, out);
    }

    fn action(&mut self, kind: &str, data: &str, seen: &Seen, out: &mut Out) {
        if matches!(kind, "TIMER_TICK" | "TIMER_START") {
            let tick = json::read::<Ticked>(data).unwrap_or_default();
            if let Some(left) = tick.payload.time_remaining.or(tick.time_remaining) {
                self.time = left;
            }
            return;
        }
        let Some(a) = json::read::<wire::Action>(data) else { return };
        let t = words();
        match kind {
            "IC_ASSIGN" => {
                self.phase = Phase::Assign;
                self.others = a.others.unwrap_or_default();
                self.order = a.order.unwrap_or_default();
                self.total_slots = a.total_slots.unwrap_or(0);
                self.history.clear();
                self.result = None;
                self.question = None;
                out.sfx("swoosh");
                self.announcement =
                    t.s("announce-assign", "Everyone sees who the others are. Your own card is hidden.").into();
            }
            "IC_TURN_START" | "IC_TURN_START_SELF" => {
                let asker = a.asker_id.unwrap_or_default();
                self.phase = Phase::Ask;
                self.turn = a.turn_number.unwrap_or(0);
                self.asker_name = a.asker_name.unwrap_or_default();
                // Only the others' message carries the asker's identity.
                self.asker_identity = a.asker_identity.filter(|_| kind == "IC_TURN_START");
                self.question = None;
                self.result = None;
                (self.received, self.voters) = (0, 0);
                self.my_vote = None;
                self.feedback = None;
                (self.typed_question, self.asked) = (String::new(), false);
                if asker == seen.me {
                    self.announcement = t.s("announce-your-turn", "Your turn to ask a question.").into();
                    out.focus("#ic-ask-input");
                } else {
                    self.announcement =
                        t.with("announce-turn", "{{name}} is asking.", &[("name", &self.asker_name)]).into();
                }
                self.asker = Some(asker);
            }
            "IC_ASK_TIMEOUT" => {
                self.announcement = t.s("announce-timeout", "The turn ran out with no question.").into();
            }
            "IC_QUESTION" => {
                self.phase = Phase::Vote;
                self.question = Some(wire::Question {
                    turn_number: a.turn_number.unwrap_or(0),
                    asker_id: a.asker_id.unwrap_or_default(),
                    text: a.text.unwrap_or_default(),
                });
                self.voters = a.total_voters.unwrap_or(0);
                self.received = 0;
                self.my_vote = None;
                self.announcement = t.s("announce-vote", "A question is up. Vote yes, no or maybe.").into();
                if self.vote_open(seen) {
                    out.focus("[data-testid=ic-vote] [role=group]");
                }
            }
            "IC_VOTE_ACK" => self.my_vote = a.vote,
            "IC_VOTE_PROGRESS" => {
                self.received = a.received.unwrap_or(0);
                self.voters = a.total.unwrap_or(0);
            }
            "IC_VOTE_RESULT" => {
                let counts = a.counts.unwrap_or_default();
                let plurality = a.plurality.unwrap_or_default();
                self.phase = Phase::Result;
                if let Some(q) = self.question.clone() {
                    let asker_name = self.name(&q.asker_id, seen).to_owned();
                    self.history.retain(|e| e.turn_number != q.turn_number);
                    self.history.push(wire::PastQuestion {
                        turn_number: q.turn_number,
                        asker_id: q.asker_id,
                        asker_name,
                        text: q.text,
                        counts: Some(counts),
                        plurality: Some(plurality.clone()),
                    });
                }
                self.announcement = t
                    .with(
                        "announce-result",
                        "Result: {{answer}}. Yes {{yes}}, no {{no}}, maybe {{maybe}}.",
                        &[
                            ("answer", &plurality_word(t, &plurality)),
                            ("yes", &counts.yes),
                            ("no", &counts.no),
                            ("maybe", &counts.maybe),
                        ],
                    )
                    .into();
                self.result = Some(wire::Verdict { counts, plurality });
            }
            "IC_GUESS_RESULT" => {
                // Only the guesser is sent this.
                let correct = a.correct == Some(true);
                let last = a.kind.as_deref() == Some("final");
                self.feedback = Some(correct);
                self.final_guessed |= last;
                if !last || correct {
                    let status = if correct { "solved" } else { "stopped" };
                    self.statuses.insert(seen.me.to_owned(), status.to_owned());
                }
                out.sfx(if correct { "scoreDing" } else { "buzzer" });
                self.announcement = if correct {
                    t.s("announce-guess-right", "Your guess is right.").into()
                } else {
                    t.s("announce-guess-wrong", "Your guess is wrong.").into()
                };
            }
            "IC_PLAYER_GUESSED" => {
                let id = a.user_id.unwrap_or_default();
                if let Some(status) = a.status {
                    self.statuses.insert(id.clone(), status);
                }
                if a.kind.as_deref() == Some("early") {
                    let name = self.name(&id, seen);
                    let said = if a.correct == Some(true) {
                        t.with("announce-other-right", "{{name}} guessed right.", &[("name", &name)])
                    } else {
                        t.with("announce-other-wrong", "{{name}} guessed wrong.", &[("name", &name)])
                    };
                    self.announcement = said.into();
                }
            }
            "IC_SCORE_UPDATE" => self.set_scores(a.scores.unwrap_or_default(), seen, out),
            "IC_FINAL_START" => {
                self.phase = Phase::Final;
                self.asker = None;
                self.asker_identity = None;
                self.finalists = a.finalists.unwrap_or_default();
                self.final_guessed = false;
                self.feedback = None;
                self.typed_guess.clear();
                self.announcement = t.s("announce-final", "Final guess. Everyone not yet right has one guess.").into();
            }
            "IC_REVEAL" => {
                self.phase = Phase::Reveal;
                self.asker = None;
                self.reveal = a.players;
                self.set_scores(a.scores.unwrap_or_default(), seen, out);
                self.announcement = t.s("announce-reveal", "Every identity is revealed.").into();
            }
            _ => {}
        }
    }

    // ─── Screens ─────────────────────────────────────────────────

    fn board(&self, t: T, seen: &Seen) -> Html {
        let me = (!seen.spectator()).then_some(seen.me);
        let mut rows: Vec<(&str, &str, Option<&wire::IdentityView>)> =
            self.others.iter().map(|o| (o.user_id.as_str(), o.user_name.as_str(), Some(&o.identity))).collect();
        if let Some(me) = me {
            rows.push((me, seen.name(me), None));
        }
        rows.sort_by_key(|row| self.order.iter().position(|id| id == row.0).unwrap_or(self.order.len()));
        let asker = self.asker.as_deref().filter(|_| matches!(self.phase, Phase::Ask | Phase::Vote));
        html! {
            ul class="border-t border-app-border" aria-label=(t.s("board-label", "Who is who")) data-testid="ic-board" {
                @for (id, name, identity) in rows {
                    @let mine = Some(id) == me;
                    @let note = match self.statuses.get(id).map(String::as_str) {
                        _ if Some(id) == asker => t.s("note-asking", "Asking"),
                        Some("solved") => t.s("note-solved", "Solved"),
                        Some("stopped") => t.s("note-stopped", "Out of questions"),
                        _ => "",
                    };
                    li data-key=(id) class={ "flex items-center justify-between gap-3 border-b border-app-border py-2 text-sm " (if mine { "font-semibold text-app-text" } else { "text-app-text" }) } {
                        span class="min-w-0 flex-1 truncate" dir="auto" {
                            bdi { (name) }
                            @if mine { " · " (t.s("board-you", "You")) }
                        }
                        span class="flex min-w-0 flex-1 flex-col text-end" {
                            @if let Some(identity) = identity {
                                span class="truncate" dir="auto" { bdi { (identity.name) } }
                                span class="truncate text-xs text-app-text-muted" { (identity.category) }
                            } @else {
                                span aria-label=(t.s("board-hidden", "Hidden from you")) { "?" }
                            }
                        }
                        span class="w-24 text-end text-xs text-app-text-muted" {
                            (note)
                            @if !note.is_empty() { " · " }
                            span class="font-mono tabular-nums" { (self.scores.get(id).copied().unwrap_or(0)) }
                        }
                    }
                }
            }
        }
    }

    fn revealed(&self, t: T, seen: &Seen, reveal: &[wire::Revealed]) -> Html {
        html! {
            div data-testid="ic-reveal" {
                ul class="border-t border-app-border" aria-label=(t.s("reveal-label", "Every identity")) {
                    @for r in reveal {
                        li data-key=(r.user_id) class={ "flex items-center justify-between gap-3 border-b border-app-border py-2 text-sm " (if r.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text" }) } {
                            span class="min-w-0 flex-1 truncate" dir="auto" { bdi { (r.user_name) } }
                            span class="min-w-0 flex-1 truncate text-end" dir="auto" { bdi { (r.identity.name) } }
                            span class="w-32 text-end text-xs text-app-text-muted" {
                                (match r.outcome.as_str() {
                                    "early" => t.s("outcome-early", "Guessed early"),
                                    "final" => t.s("outcome-final", "Guessed at the end"),
                                    _ => t.s("outcome-missed", "Not guessed"),
                                })
                            }
                        }
                    }
                }
            }
        }
    }

    fn ask_panel(&self, t: T) -> Html {
        let length = self.typed_question.encode_utf16().count();
        let valid = self.typed_question.trim().encode_utf16().count() >= wire::MIN_QUESTION_LENGTH && !self.asked;
        html! {
            form class="flex flex-col gap-2" data-testid="ic-ask" data-submit=(act(Msg::Ask)) data-key={ "ask" (self.turn) } {
                label for="ic-ask-input" class="text-sm font-semibold text-app-text" {
                    (t.s("ask-label", "Ask the table a yes-or-no question about who you are"))
                }
                div class="flex items-center gap-2" {
                    input id="ic-ask-input" type="text" dir="auto" autocomplete="off" value=(self.typed_question)
                        maxlength=(wire::MAX_QUESTION_LENGTH) disabled[self.asked]
                        data-input=(act(Msg::TypeQuestion("$value".into())))
                        placeholder=(t.s("ask-placeholder", "Am I a real person?"))
                        class="min-w-0 flex-1 rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm text-app-text placeholder:text-app-text-muted";
                    button type="submit" disabled[!valid]
                        class="flex items-center gap-2 rounded-app-sm bg-app-accent px-4 py-2 text-sm font-medium text-app-accent-fg transition-opacity hover:opacity-90 disabled:opacity-40" {
                        (icon("send", "h-4 w-4"))
                        (t.s("ask-send", "Ask"))
                    }
                }
                p class="text-xs text-app-text-muted" {
                    @if self.asked {
                        (t.s("ask-sent", "Question sent."))
                    } @else {
                        (t.count("ask-count", "{{count}} of {{max}} characters", "{{count}} of {{max}} characters", (length) as i64).replace("{{max}}", &(wire::MAX_QUESTION_LENGTH).to_string()))
                    }
                }
            }
        }
    }

    fn guess_panel(&self, t: T, last: bool) -> Html {
        let kind = if last { "final" } else { "early" };
        let field = if last { "ic-guess-input-final" } else { "ic-guess-input-early" };
        html! {
            form class="flex flex-col gap-2 border-t border-app-border pt-3" data-testid={ "ic-guess-" (kind) }
                data-submit=(act(Msg::Guess)) data-key=(kind) {
                label for=(field) class="text-sm font-semibold text-app-text" {
                    @if last {
                        (t.s("guess-final-label", "Final guess: who are you?"))
                    } @else {
                        (t.s("guess-early-label", "Think you know? Guess who you are"))
                    }
                }
                div class="flex items-center gap-2" {
                    input id=(field) type="text" dir="auto" autocomplete="off" value=(self.typed_guess)
                        maxlength=(wire::MAX_GUESS_LENGTH) data-input=(act(Msg::TypeGuess("$value".into())))
                        placeholder=(t.s("guess-placeholder", "A name"))
                        class="min-w-0 flex-1 rounded-app-sm border border-app-border bg-app-bg px-3 py-2 text-sm text-app-text placeholder:text-app-text-muted";
                    button type="submit" disabled[self.typed_guess.trim().is_empty()]
                        class="rounded-app-sm border border-app-border bg-app-surface px-4 py-2 text-sm font-medium text-app-text transition-colors hover:bg-app-bg disabled:opacity-40" {
                        (t.s("guess-send", "Guess"))
                    }
                }
                p class="text-xs text-app-text-muted" role="status" aria-live="polite" {
                    @match self.feedback {
                        Some(true) => { (t.s("guess-right", "Right.")) }
                        Some(false) => { (t.s("guess-wrong", "Wrong.")) }
                        None if last => { (t.s("guess-final-hint", "One guess. Right is worth 200 points.")) }
                        None => { (t.s("guess-early-hint", "A wrong guess costs 100 points and ends your questions.")) }
                    }
                }
            }
        }
    }

    fn vote_panel(&self, t: T, seen: &Seen) -> Html {
        let can = self.asker.as_deref() != Some(seen.me);
        let open = self.vote_open(seen);
        let label = |vote: &str| match vote {
            "yes" => t.s("vote-yes", "Yes"),
            "no" => t.s("vote-no", "No"),
            _ => t.s("vote-maybe", "Maybe"),
        };
        html! {
            div class="flex flex-col gap-2" data-testid="ic-vote" data-key={ "vote" (self.turn) } {
                div role="group" tabindex="0" aria-label=(t.s("vote-group", "Your vote. Keys Y, N and M also vote."))
                    class="flex flex-wrap gap-2" {
                    @for (vote, hint) in [("yes", "Y"), ("no", "N"), ("maybe", "M")] {
                        @let on = self.my_vote.as_deref() == Some(vote);
                        button type="button" disabled[!open] aria-pressed=(if on { "true" } else { "false" })
                            data-do=(act(Msg::Vote(vote.into())))
                            class={ "min-w-24 rounded-app-sm border px-4 py-2 text-sm font-medium transition-colors disabled:opacity-60 " (if on { "border-app-accent bg-app-accent text-app-accent-fg" } else { "border-app-border bg-app-surface text-app-text hover:bg-app-bg" }) } {
                            (label(vote)) " " span class="font-mono text-xs" { "(" (hint) ")" }
                        }
                    }
                }
                p class="text-xs text-app-text-muted" {
                    @if !can {
                        (t.s("vote-asker", "The table is voting on your question."))
                    } @else if let Some(vote) = &self.my_vote {
                        (t.with("vote-cast", "Your vote is in: {{vote}}.", &[("vote", &label(vote))]))
                    } @else {
                        (t.s("vote-open", "Vote on the question. Nobody sees who voted what."))
                    }
                    " · "
                    (t.with("vote-progress", "{{received}} of {{total}} voted", &[("received", &self.received), ("total", &self.voters)]))
                }
            }
        }
    }

    fn status(&self, t: T, seen: &Seen) -> String {
        let asking = self.asker.as_deref() == Some(seen.me);
        let name: &[(&str, &dyn std::fmt::Display)] = &[("name", &self.asker_name)];
        match self.phase {
            Phase::Assign if seen.spectator() => {
                t.s("status-assign-spectator", "Everyone is being dealt an identity.").into()
            }
            Phase::Assign => {
                t.s("status-assign", "Study the board. You are the one marked with a question mark.").into()
            }
            Phase::Ask if asking => t.s("status-ask-self", "Your turn: ask a yes-or-no question.").into(),
            Phase::Ask => t.with("status-ask", "{{name}} is asking a question.", name).into(),
            Phase::Vote if asking => t.s("status-vote-self", "The table is voting on your question.").into(),
            Phase::Vote => t.with("status-vote", "Vote on the question from {{name}}.", name).into(),
            Phase::Result => t.s("status-result", "The table has voted.").into(),
            Phase::Final => t.s("status-final", "Final guess").into(),
            _ => t.s("status-reveal", "Who everyone was").into(),
        }
    }

    fn can_guess_early(&self, seen: &Seen) -> bool {
        let asking = self.asker.as_deref() == Some(seen.me);
        !seen.spectator()
            && self.mine(seen) == Some("asking")
            && (self.phase == Phase::Ask || (self.phase == Phase::Vote && !asking))
    }

    fn can_guess_final(&self, seen: &Seen) -> bool {
        !seen.spectator()
            && self.phase == Phase::Final
            && self.finalists.iter().any(|id| id == seen.me)
            && !self.final_guessed
    }
}

fn waiting(text: &str) -> Html {
    html! {
        div class="flex items-center justify-center p-8" { p class="text-sm text-app-text-muted" { (text) } }
    }
}

impl Screen for State {
    type Msg = Msg;

    fn hear(&mut self, heard: Heard, seen: &Seen, out: &mut Out) {
        match heard {
            Heard::Snapshot(data) => {
                if let Some(snapshot) = json::read::<wire::Snapshot>(data) {
                    self.snapshot(snapshot, seen, out);
                }
            }
            Heard::Action(data) => self.action(&kind(data), data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::TypeQuestion(text) => self.typed_question = text,
            Msg::Ask => {
                let text = self.typed_question.trim().to_owned();
                if text.encode_utf16().count() >= wire::MIN_QUESTION_LENGTH && !self.asked {
                    self.asked = true;
                    out.input("ask", wire::Text { text });
                }
            }
            Msg::TypeGuess(text) => self.typed_guess = text,
            Msg::Guess => {
                let text = self.typed_guess.trim().to_owned();
                if !text.is_empty() && (self.can_guess_early(seen) || self.can_guess_final(seen)) {
                    out.input("guess", wire::Text { text });
                    self.typed_guess.clear();
                }
            }
            Msg::Vote(vote) => {
                if self.vote_open(seen) {
                    out.input("vote", wire::CastVote { vote });
                }
            }
        }
    }

    fn key(&self, key: &kit::Key) -> Option<Msg> {
        if self.phase != Phase::Vote || self.my_vote.is_some() || key.repeat || key.dialog {
            return None;
        }
        let vote = match key.key.as_str() {
            "y" | "Y" => "yes",
            "n" | "N" => "no",
            "m" | "M" => "maybe",
            _ => return None,
        };
        Some(Msg::Vote(vote.into()))
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = words();
        if matches!(seen.lobby.state, LobbyState::RoundResults | LobbyState::SessionResults) {
            return waiting(t.s("game-over", "Game over. Calculating results…"));
        }
        if self.phase == Phase::Waiting {
            return waiting(t.s("waiting-first", "Dealing identities…"));
        }
        let asking = self.asker.as_deref() == Some(seen.me);
        let playing = !seen.spectator();
        let mine = self.mine(seen);
        let time = self.time.max(0);
        html! {
            div class="flex w-full flex-col gap-4" data-testid="ic-game" {
                p class="sr-only" role="status" aria-live="polite" data-testid="ic-announcer" { (self.announcement) }
                div class="flex items-start justify-between gap-4" {
                    div {
                        @if self.total_slots > 0 && !matches!(self.phase, Phase::Assign | Phase::Reveal) {
                            p class="text-xs text-app-text-muted" {
                                @if self.phase == Phase::Final {
                                    (t.s("turn-final", "After the questions"))
                                } @else {
                                    (t.with("turn-of", "Turn {{current}}", &[("current", &self.turn)]))
                                }
                            }
                        }
                        h2 class="text-lg font-semibold text-app-text" { (self.status(t, seen)) }
                    }
                    @if self.phase != Phase::Reveal {
                        span class="font-mono text-sm tabular-nums text-app-text-muted" role="timer"
                            aria-label=(t.s("time-left", "Seconds left")) {
                            (t.count("seconds-short", "{{count}}s", "{{count}}s", time))
                        }
                    }
                }

                @if let (Phase::Reveal, Some(reveal)) = (self.phase, &self.reveal) {
                    (self.revealed(t, seen, reveal))
                } @else {
                    (self.board(t, seen))
                }

                @if self.phase == Phase::Ask {
                    @if asking && playing {
                        (self.ask_panel(t))
                    } @else {
                        p class="text-sm text-app-text-muted" data-testid="ic-ask-wait" {
                            @if let Some(identity) = &self.asker_identity {
                                (t.with("ask-wait-identity", "{{name}} is {{identity}}. Wait for their question.",
                                    &[("name", &self.asker_name), ("identity", &isolate(&identity.name))]))
                            } @else {
                                (t.s("ask-wait", "Waiting for the question."))
                            }
                        }
                    }
                }

                @if matches!(self.phase, Phase::Vote | Phase::Result) {
                    @if let Some(question) = &self.question {
                        @let from = Some(self.name(&question.asker_id, seen)).filter(|n| !n.is_empty()).unwrap_or(&self.asker_name);
                        div class="flex flex-col gap-1 border-t border-app-border pt-3" data-testid="ic-question" {
                            p class="text-xs text-app-text-muted" {
                                (t.with("question-from", "Question from {{name}}", &[("name", &from)]))
                                @if let Some(identity) = self.asker_identity.as_ref().filter(|_| !asking) {
                                    " · " (t.with("question-as", "who is {{identity}}", &[("identity", &isolate(&identity.name))]))
                                }
                            }
                            p class="text-base font-semibold text-app-text" dir="auto" { (question.text) }
                        }
                    }
                }

                @if self.phase == Phase::Vote {
                    @if playing {
                        (self.vote_panel(t, seen))
                    } @else {
                        p class="text-xs text-app-text-muted" {
                            (t.with("vote-progress-spectator", "{{received}} of {{total}} voted",
                                &[("received", &self.received), ("total", &self.voters)]))
                        }
                    }
                }

                @if let (Phase::Result, Some(result)) = (self.phase, &self.result) {
                    div class="flex flex-col gap-1 " data-testid="ic-result" {
                        p class="text-base font-semibold text-app-text" {
                            (t.with("result-answer", "The table says: {{answer}}", &[("answer", &plurality_word(t, &result.plurality))]))
                        }
                        p class="font-mono text-sm tabular-nums text-app-text-muted" {
                            (t.with("result-counts", "Yes {{yes}} · No {{no}} · Maybe {{maybe}}",
                                &[("yes", &result.counts.yes), ("no", &result.counts.no), ("maybe", &result.counts.maybe)]))
                        }
                    }
                }

                @if self.phase == Phase::Final {
                    @if self.can_guess_final(seen) {
                        (self.guess_panel(t, true))
                    } @else {
                        p class="text-sm text-app-text-muted" {
                            @if mine == Some("solved") {
                                (t.s("final-solved", "You already got it. Waiting for the others."))
                            } @else if !playing {
                                (t.s("final-watching", "The table is making its final guesses."))
                            } @else {
                                (t.s("final-sent", "Guess sent. Waiting for the others."))
                            }
                        }
                    }
                }

                @if self.can_guess_early(seen) {
                    (self.guess_panel(t, false))
                }

                @if mine == Some("stopped") && !matches!(self.phase, Phase::Final | Phase::Reveal) && playing {
                    p class="text-xs text-app-text-muted" {
                        (t.s("stopped-note", "You are out of questions. You still vote, and you have a final guess."))
                    }
                }
                @if mine == Some("solved") && self.phase != Phase::Reveal && playing {
                    p class="text-xs text-app-text-muted" { (t.s("solved-note", "You got it. You still vote on the others.")) }
                }

                @if !self.history.is_empty() && self.phase != Phase::Reveal {
                    section aria-label=(t.s("history-label", "Questions so far")) {
                        h3 class="mb-1 text-sm font-semibold text-app-text" { (t.s("history-title", "Questions so far")) }
                        ul class="border-t border-app-border" {
                            @for entry in &self.history {
                                li data-key=(entry.turn_number) class="flex items-start justify-between gap-3 border-b border-app-border py-1.5 text-xs" {
                                    span class="min-w-0 flex-1 text-app-text" dir="auto" { bdi { (entry.asker_name) } ": " (entry.text) }
                                    span class="shrink-0 font-mono tabular-nums text-app-text-muted" {
                                        @if let Some(p) = &entry.plurality { (plurality_word(t, p)) }
                                        @if let Some(c) = entry.counts { " " (c.yes) "-" (c.no) "-" (c.maybe) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history(data, seen)
    }
}

/// What a logged action may carry, whatever its kind.
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Logged {
    turn_number: i64,
    asker_id: String,
    text: String,
    counts: Option<wire::Counts>,
    plurality: String,
    user_id: String,
    kind: String,
    correct: bool,
    identity: Option<Raw>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LogAction {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Raw>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Placed {
    user_id: String,
    user_name: String,
    score: i64,
    rank: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    actions: Vec<LogAction>,
    final_results: Vec<Placed>,
}

/// `IdentityCrisisHistoryDetail`. Who voted what is never logged, so it is not here.
fn history(data: &Raw, seen: &Seen) -> Html {
    let t = words();
    let mut log = json::read::<Log>(&data.0).unwrap_or_default();
    log.final_results.sort_by_key(|p| p.rank);
    let of = |kind: &str| -> Vec<Logged> {
        let entries = log.actions.iter().filter(|a| a.kind == kind);
        entries.filter_map(|a| json::read(&a.payload.as_ref()?.0)).collect()
    };
    let (questions, results, guesses, reveals) =
        (of("question_asked"), of("vote_result"), of("guess"), of("identity_reveal"));
    html! {
        div class="space-y-6" data-testid="ic-history-detail" {
            @for player in &log.final_results {
                @let reveal = reveals.iter().find(|r| r.user_id == player.user_id);
                @let identity = reveal.and_then(|r| json::read::<String>(&r.identity.as_ref()?.0));
                @let right = guesses.iter().find(|g| g.user_id == player.user_id && g.correct);
                @let asked: Vec<&Logged> = questions.iter().filter(|q| q.asker_id == player.user_id).collect();
                section data-key=(player.user_id) aria-label=(player.user_name) {
                    div class="mb-1 flex items-baseline justify-between gap-3" {
                        h4 class="text-sm font-semibold text-app-text" dir="auto" {
                            "#" (player.rank) " " bdi { (player.user_name) }
                            @if player.user_id == seen.me { " · " (t.s("history-you", "You")) }
                        }
                        span class="font-mono text-xs tabular-nums text-app-text-muted" { (player.score) }
                    }
                    p class="text-sm text-app-text-muted" {
                        @if let Some(identity) = &identity { (t.with("history-identity", "Was {{identity}}", &[("identity", identity)])) }
                        " · "
                        @match right {
                            Some(g) if g.kind == "early" => {
                                (t.with("history-early", "guessed it on turn {{turn}}", &[("turn", &g.turn_number)]))
                            }
                            Some(_) => { (t.s("history-final", "guessed it at the end")) }
                            None => { (t.s("history-missed", "did not guess it")) }
                        }
                    }
                    ul class="mt-1 border-t border-app-border" {
                        @if asked.is_empty() {
                            li class="border-b border-app-border py-1.5 text-xs text-app-text-muted" {
                                (t.s("history-no-questions", "No questions asked"))
                            }
                        }
                        @for q in asked {
                            li data-key=(q.turn_number) class="flex items-start justify-between gap-3 border-b border-app-border py-1.5 text-xs text-app-text" {
                                span class="min-w-0 flex-1" dir="auto" { (q.text) }
                                @if let Some(r) = results.iter().find(|r| r.turn_number == q.turn_number) {
                                    @let c = r.counts.unwrap_or_default();
                                    span class="shrink-0 font-mono tabular-nums text-app-text-muted" {
                                        (plurality_word(t, &r.plurality)) " " (c.yes) "-" (c.no) "-" (c.maybe)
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
