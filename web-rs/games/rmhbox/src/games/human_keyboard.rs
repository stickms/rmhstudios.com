//! `components/rmhbox/minigames/human-keyboard`.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use kit::sound::{Sound, To, Wave};
use kit::{T, use_t};
use maud::{Html, html};
use rmhbox_rules::games::human_keyboard::{self as rules, Action, RoundResult, Snapshot};
use serde::{Deserialize, Serialize};

use crate::game::{Heard, Out, Screen, Seen, act, kind};

#[derive(Default, Clone, Copy, PartialEq)]
enum Phase {
    #[default]
    Waiting,
    Reveal,
    Typing,
    RoundResult,
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    round: i64,
    total_rounds: i64,
    sentence: String,
    cursor: usize,
    letters: Vec<String>,
    counts: BTreeMap<String, u32>,
    deal: BTreeMap<String, Vec<String>>,
    deals: u32,
    im_in: bool,
    spectator: bool,
    warning: bool,
    locked: bool,
    locks: u32,
    paused: bool,
    announcement: String,
    result: Option<RoundResult>,
    score: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Press(String),
    Unlock(u32),
}

#[derive(Serialize)]
struct Press<'a> {
    key: &'a str,
}

fn words() -> T {
    use_t("human-keyboard")
}

impl State {
    fn can_press(&self) -> bool {
        self.phase == Phase::Typing && self.im_in && !self.spectator && !self.paused && !self.letters.is_empty()
    }

    fn set_score(&mut self, scores: Option<&BTreeMap<String, i64>>, seen: &Seen, out: &mut Out) {
        if let Some(score) = scores.and_then(|s| s.get(seen.me)) {
            self.score = *score;
            out.score(Some(*score as f64));
        }
    }

    fn snapshot(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let Some(s) = json::read::<Snapshot>(data) else { return };
        let phase = match s.phase.as_deref() {
            Some("REVEAL") => Phase::Reveal,
            Some("TYPING") => Phase::Typing,
            Some("ROUND_RESULT") => Phase::RoundResult,
            _ => return,
        };
        let was = std::mem::replace(&mut self.phase, phase);
        self.round = s.current_round_index.unwrap_or(0);
        self.total_rounds = s.total_rounds.unwrap_or(0);
        self.sentence = s.sentence.unwrap_or_default();
        self.cursor = s.cursor.unwrap_or(0);
        self.letters = s.my_letters.unwrap_or_default();
        self.counts = s.counts.unwrap_or_default();
        self.deal = s.deal.unwrap_or_default();
        self.deals += 1;
        self.im_in = s.im_in == Some(true);
        (self.warning, self.locked) = (false, false);
        self.paused = s.paused == Some(true);
        self.result = s.result;
        self.set_score(s.scores.as_ref(), seen, out);
        if phase == Phase::Typing && was != Phase::Typing {
            out.focus("#hk-area");
        }
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let t = words();
        let kind = kind(data);
        match kind.as_str() {
            "TIMER_START" | "TIMER_RESUMED" => self.paused = false,
            "TIMER_PAUSED" => self.paused = true,
            "HK_RESULT" => {
                let Some(result) = json::read::<RoundResult>(data) else { return };
                self.phase = Phase::RoundResult;
                self.cursor = result.sentence.len();
                (self.locked, self.warning) = (false, false);
                out.sfx(if result.completed { "scoreDing" } else { "buzzer" });
                self.result = Some(result);
            }
            _ => {}
        }
        if !kind.starts_with("HK_") {
            return;
        }
        let Some(a) = json::read::<Action>(data) else { return };
        match kind.as_str() {
            "HK_ROUND" => {
                self.phase = Phase::Reveal;
                self.round = a.round_index.unwrap_or(0);
                self.total_rounds = a.total_rounds.unwrap_or(0);
                self.sentence = a.sentence.unwrap_or_default();
                self.cursor = 0;
                self.result = None;
                (self.warning, self.locked) = (false, false);
                self.announcement.clear();
                out.sfx("swoosh");
            }
            "HK_DEAL" => {
                let held = a.letters.as_ref().map_or(0, Vec::len);
                if let Some(letters) = a.letters {
                    self.letters = letters;
                }
                if let Some(deal) = a.deal {
                    self.deal = deal;
                }
                if let Some(counts) = a.counts {
                    self.counts = counts;
                }
                // Spectators are sent every deal, players their own.
                self.im_in = !seen.spectator();
                self.warning = false;
                self.deals += 1;
                if a.reason.as_deref() == Some("reshuffle") {
                    self.announcement = t
                        .count(
                            "announce-reshuffle",
                            "The keys were reshuffled. You hold {{count}} letter.",
                            "The keys were reshuffled. You hold {{count}} letters.",
                            held as i64,
                        )
                        .into_owned();
                }
            }
            "HK_TYPING" => {
                self.phase = Phase::Typing;
                out.focus("#hk-area");
            }
            "HK_PRESS" => {
                let Some(next) = a.cursor else { return };
                self.cursor = next;
                self.locked = false;
                if let Some(word) = rules::completed_word(&self.sentence, next) {
                    self.announcement = t.with("announce-word", "Word done: {{word}}", &[("word", &word)]).into_owned();
                }
                let volume = out.volume() * 0.4;
                if volume > 0.0 {
                    out.play(vec![Sound {
                        wave: Wave::Sine,
                        at: 0.0,
                        secs: 0.07,
                        pitch: vec![(0.0, 520.0, To::Set)],
                        gain: vec![(0.0, 0.0, To::Set), (0.01, volume, To::Line), (0.05, 0.0, To::Line)],
                        filter: None,
                    }]);
                }
            }
            "HK_LOCK" => {
                self.locked = true;
                self.locks += 1;
                out.later(rules::WRONG_KEY_LOCK_MS as f64, Msg::Unlock(self.locks));
            }
            "HK_KEY_WRONG" => {
                self.announcement = t.s("announce-wrong", "Wrong letter. The sentence is locked for a moment.").into();
                out.sfx("buzzer");
            }
            "HK_KEY_NOT_YOURS" => self.announcement = t.s("announce-not-yours", "Not yours").into(),
            "HK_RESHUFFLE_WARNING" => {
                self.warning = true;
                self.announcement = t.s("announce-warning", "The keys are reshuffled in 3 seconds.").into();
            }
            "HK_SCORE_UPDATE" => self.set_score(a.scores.as_ref(), seen, out),
            _ => {}
        }
    }

    /// `SentenceLine`: typed letters differ by weight and underline, never by colour alone.
    fn line(&self) -> Html {
        let t = words();
        let letters = |text: &str| text.chars().filter(|c| *c != ' ').count();
        let typed = letters(&self.sentence[..self.cursor.min(self.sentence.len())]);
        let mut start = 0;
        let spans: Vec<(usize, &str)> = self
            .sentence
            .split(' ')
            .map(|word| {
                let at = start;
                start += word.len() + 1;
                (at, word)
            })
            .collect();
        html! {
            p class="flex flex-wrap gap-x-4 gap-y-2 font-mono text-2xl leading-snug" data-testid="hk-sentence" {
                span class="sr-only" {
                    (t.with("sentence-label", "The sentence: {{text}}. {{typed}} of {{total}} letters typed.",
                        &[("text", &self.sentence), ("typed", &typed), ("total", &letters(&self.sentence))]))
                }
                @for (at, word) in spans {
                    span class="inline-block whitespace-nowrap" aria-hidden="true" {
                        @for (i, ch) in word.chars().enumerate() {
                            @let class = if at + i < self.cursor { "font-semibold text-app-text" }
                                else if at + i == self.cursor { "font-normal text-app-text underline decoration-4 underline-offset-4" }
                                else { "font-normal text-app-text-muted underline decoration-1 underline-offset-4" };
                            span class=(class) { (ch) }
                        }
                    }
                }
            }
        }
    }

    fn pad(&self) -> Html {
        let t = words();
        let enabled = self.can_press();
        if self.letters.is_empty() {
            return html! {
                p class="text-sm text-app-text-muted" data-testid="hk-pad-empty" {
                    (t.s("pad-empty", "You hold no letters right now. You get some at the next reshuffle."))
                }
            };
        }
        let cursor = if enabled { "cursor-pointer" } else { "cursor-default text-app-text-muted" };
        html! {
            div role="group" aria-label=(t.s("pad-label", "Your letters. Press one on your keyboard or tap it."))
                class="grid grid-cols-5 gap-2 arrive" data-testid="hk-pad" data-key={ "deal-" (self.deals) } {
                @for letter in &self.letters {
                    button type="button" data-key=(letter) aria-disabled=(!enabled)
                        aria-label=(t.with("pad-key", "Letter {{letter}}", &[("letter", letter)]))
                        data-do=(act(Msg::Press(letter.clone())))
                        class={ "flex size-11 items-center justify-center rounded-app border-2 border-app-border bg-app-surface font-mono text-lg font-semibold uppercase text-app-text transition-colors duration-100 " (cursor) } {
                        (letter)
                    }
                }
            }
        }
    }

    fn result_view(&self, result: &RoundResult, seen: &Seen) -> Html {
        let t = words();
        let seconds = format!("{:.1}", result.elapsed_ms as f64 / 1000.0);
        html! {
            div class="flex w-full flex-col gap-3" data-testid="hk-result" {
                p class="text-sm text-app-text-muted" {
                    @if result.completed {
                        (t.with("result-time", "Finished in {{seconds}} s. Team multiplier {{multiplier}}.",
                            &[("seconds", &seconds), ("multiplier", &result.multiplier)]))
                    } @else {
                        (t.with("result-incomplete", "Not finished. Team multiplier {{multiplier}}.",
                            &[("multiplier", &result.multiplier)]))
                    }
                }
                ul class="border-t border-app-border" aria-label=(t.s("result-players", "Player results")) {
                    @for r in &result.results {
                        @let weight = if r.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text" };
                        li class={ "flex items-center justify-between gap-3 border-b border-app-border py-2 text-sm " (weight) } {
                            span class="min-w-0 flex-1 truncate" dir="auto" {
                                bdi { (r.user_name) }
                                @if r.mvp { " · " (t.s("result-mvp", "Most presses")) }
                            }
                            span class="font-mono text-xs tabular-nums text-app-text-muted" {
                                (t.with("result-presses", "{{correct}} correct, {{wrong}} wrong",
                                    &[("correct", &r.correct), ("wrong", &r.wrong)]))
                            }
                            span class="w-16 text-end font-mono tabular-nums" { "+" (r.points) }
                        }
                    }
                }
            }
        }
    }
}

// ─── Past matches (`HumanKeyboardHistoryDetail.tsx`) ─────────────

#[derive(Default, Deserialize)]
#[serde(default)]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    payload: Option<Raw>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Log {
    actions: Vec<Entry>,
}

fn history_view(log: &Log, seen: &Seen) -> Html {
    let t = words();
    let players = &seen.lobby.players;
    let name =
        |id: &str| players.iter().find(|p| p.user_id == id).map_or_else(|| id.to_owned(), |p| p.user_name.clone());
    let rounds: Vec<RoundResult> = log
        .actions
        .iter()
        .filter(|a| a.kind == "round_result")
        .filter_map(|a| json::read(&a.payload.as_ref()?.0))
        .collect();
    let mut standing: Vec<_> = players.iter().collect();
    standing.sort_by(|a, b| b.score.total_cmp(&a.score));
    html! {
        div class="space-y-6" data-testid="hk-history-detail" {
            @for round in &rounds {
                @let title = t.with("history-round", "Round {{num}}", &[("num", &(round.round_index + 1))]);
                section aria-label=(title) {
                    div class="mb-1 flex items-baseline justify-between gap-3" {
                        h4 class="text-sm font-semibold text-app-text" { (title) }
                        span class="font-mono text-xs tabular-nums text-app-text-muted" {
                            @if round.completed {
                                (t.with("history-finished", "Finished in {{seconds}} s",
                                    &[("seconds", &format!("{:.1}", round.elapsed_ms as f64 / 1000.0))]))
                            } @else {
                                (t.s("history-unfinished", "Not finished"))
                            }
                        }
                    }
                    p class="mb-2 font-mono text-sm text-app-text-muted" { (round.sentence) }
                    ul class="border-t border-app-border" {
                        @for r in &round.results {
                            @let weight = if r.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text-muted" };
                            li class={ "flex items-center justify-between gap-3 border-b border-app-border py-1.5 text-xs " (weight) } {
                                span class="min-w-0 flex-1 truncate" dir="auto" { bdi { (name(&r.user_id)) } }
                                span class="font-mono tabular-nums" {
                                    (t.with("history-presses", "{{correct}} correct, {{wrong}} wrong",
                                        &[("correct", &r.correct), ("wrong", &r.wrong)]))
                                    " · +" (r.points)
                                }
                            }
                        }
                    }
                }
            }
            section {
                h4 class="mb-1 text-sm font-semibold text-app-text" { (t.s("final-scores", "Final scores")) }
                ul class="border-t border-app-border" {
                    @for p in &standing {
                        @let rank = 1 + standing.iter().filter(|o| o.score > p.score).count();
                        @let weight = if p.user_id == seen.me { "font-semibold text-app-text" } else { "text-app-text" };
                        li class={ "flex justify-between border-b border-app-border py-1.5 text-sm " (weight) } {
                            span dir="auto" { "#" (rank) " " bdi { (p.user_name) } }
                            span class="font-mono tabular-nums" { (p.score) }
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
        self.spectator = seen.spectator();
        match heard {
            Heard::Snapshot(data) => self.snapshot(data, seen, out),
            Heard::Action(data) => self.action(data, seen, out),
        }
    }

    fn update(&mut self, msg: Msg, seen: &Seen, out: &mut Out) {
        match msg {
            Msg::Press(letter) => {
                if self.can_press() && !seen.spectator() {
                    out.input("press", Press { key: &letter });
                }
            }
            Msg::Unlock(n) => {
                if n == self.locks {
                    self.locked = false;
                }
            }
        }
    }

    fn key(&self, key: &kit::Key) -> Option<Msg> {
        let letter = key.key.to_ascii_lowercase();
        let one = letter.len() == 1 && letter.as_bytes()[0].is_ascii_lowercase();
        (one && !key.repeat && !key.dialog && self.can_press()).then_some(Msg::Press(letter))
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = words();
        if self.phase == Phase::Waiting {
            return html! {
                div class="flex items-center justify-center p-8" {
                    p class="text-sm text-app-text-muted" { (t.s("waiting-round", "Waiting for the first round…")) }
                }
            };
        }
        let watching = seen.spectator() || !self.im_in;
        let status = match self.phase {
            Phase::Reveal => t.s("status-reveal", "Read the sentence. Find your letters."),
            Phase::Typing if self.locked => t.s("status-locked", "Locked for a moment"),
            Phase::Typing if self.warning => t.s("status-warning", "The keys are about to be reshuffled"),
            Phase::Typing if watching => t.s("status-watching", "You are watching this round."),
            Phase::Typing => t.s("status-type", "Type the sentence together."),
            _ if self.result.as_ref().is_some_and(|r| r.completed) => {
                t.s("status-done", "The table finished the sentence.")
            }
            _ => t.s("status-timeout", "Time ran out."),
        };
        let seconds = seen.timer.map_or(0, |(left, _)| left.max(0));
        html! {
            div id="hk-area" tabindex="0" role="group"
                aria-label=(t.s("area-label", "Human Keyboard. Press the letters you hold."))
                class="flex w-full flex-col gap-4" data-testid="hk-game" {
                div class="flex items-start justify-between gap-4" {
                    div {
                        p class="text-xs text-app-text-muted" {
                            (t.with("round-of", "Round {{current}} of {{total}}",
                                &[("current", &(self.round + 1)), ("total", &self.total_rounds)]))
                        }
                        h2 class="text-lg font-semibold text-app-text" { (status) }
                    }
                    @if self.phase == Phase::Typing {
                        span class="font-mono text-sm tabular-nums text-app-text-muted" role="timer"
                            aria-label=(t.s("time-left", "Seconds left")) {
                            (t.count("seconds-short", "{{count}}s", "{{count}}s", seconds))
                        }
                    }
                }
                (self.line())
                @if self.phase == Phase::RoundResult {
                    @match &self.result {
                        Some(result) => { (self.result_view(result, seen)) },
                        None => { p class="text-sm text-app-text-muted" { (t.s("revealing", "Counting the points…")) } },
                    }
                } @else {
                    @if !watching { (self.pad()) }
                    @if !self.counts.is_empty() {
                        ul class="border-t border-app-border" aria-label=(t.s("holders-label", "Letters each player holds"))
                            data-testid="hk-holders" {
                            @for (id, count) in &self.counts {
                                @let weight = if id == seen.me { "font-semibold text-app-text" } else { "text-app-text-muted" };
                                li class={ "flex items-center justify-between gap-3 border-b border-app-border py-1.5 text-sm " (weight) } data-key=(id) {
                                    span class="min-w-0 flex-1 truncate" dir="auto" { bdi { (seen.name(id)) } }
                                    span class="font-mono text-xs uppercase tabular-nums" {
                                        @match self.deal.get(id).filter(|_| seen.spectator()) {
                                            Some(letters) => { (letters.join(" ")) },
                                            None => { (t.count("holds-count", "{{count}} letter", "{{count}} letters", i64::from(*count))) },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                p class="min-h-5 text-sm text-app-text-muted" role="status" aria-live="polite" data-testid="hk-announcer" {
                    (self.announcement)
                }
                p class="text-sm text-app-text-muted" {
                    (t.with("your-score", "Score {{score}}", &[("score", &self.score)]))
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

    #[test]
    fn draws_the_recorded_games() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/human_keyboard.jsonl");
        for spectator in [false, true] {
            let mut pressable = false;
            let (drawn, history) = crate::games::replayed::replay::<State>(trace, spectator, |state, _, _| {
                pressable |= state
                    .key(&kit::Key { key: "A".into(), code: "KeyA".into(), repeat: false, dialog: false })
                    .is_some();
            });
            assert_eq!(pressable, !spectator);
            for part in ["Read the sentence", "hk-sentence", "hk-result", "Finished in"] {
                assert!(drawn.contains(part), "no {part}");
            }
            assert!(history.contains("Final scores"));
        }
    }
}
