//! `components/rmhbox/minigames/sequence-sam`. Until a step is shown the page holds nothing of it.

use kit::json::{self, Raw};
use kit::sound::{Sound, To, Wave};
use kit::{T, use_t};
use maud::{Html, html};
use rmhbox_rules::games::sequence_sam::{Ordered, PAD_COUNT, PAD_TONES_HZ, Phase, RoundResult};
use serde::{Deserialize, Serialize};

use crate::game::{self, Heard, Out, Screen, Seen, act};

/// How long a player's own tap stays lit.
const TAP_LIT_MS: f64 = 160.0;
const TONE_SECS: f64 = 0.22;

#[derive(Clone, Serialize, Deserialize)]
pub enum Msg {
    Tap(i64),
    /// The light that was lit `n`th goes out.
    Dark(u32),
}

#[derive(Default)]
pub struct State {
    phase: Phase,
    round: i64,
    total: i64,
    length: i64,
    shown: i64,
    lit: Option<i64>,
    lights: u32,
    /// The step's pad, for the screen reader.
    said: Option<i64>,
    correct: i64,
    finished: bool,
    missed: bool,
    inn: bool,
    out_of_it: bool,
    remaining: i64,
    result: Option<RoundResult>,
    score: i64,
    done: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Told {
    phase: Option<Phase>,
    round_index: Option<i64>,
    current_round_index: Option<i64>,
    total_rounds: Option<i64>,
    length: Option<i64>,
    players_in: Vec<String>,
    players_out: Vec<String>,
    pad: Option<i64>,
    step: i64,
    lit_ms: Option<f64>,
    duration: Option<i64>,
    correct_steps: Option<i64>,
    finished: bool,
    correct: Option<bool>,
    complete: bool,
    scores: Option<Ordered<i64>>,
    shown_steps: Vec<i64>,
    my_correct: i64,
    my_finished: bool,
    im_in: bool,
    im_out: bool,
    finished_player_ids: Vec<String>,
    time_remaining: Option<i64>,
    result: Option<RoundResult>,
    payload: Option<Tick>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Tick {
    time_remaining: Option<i64>,
}

/// One low-to-high tone per pad, with a short fade at both ends.
fn tone(hz: f64, volume: f64) -> Sound {
    Sound {
        wave: Wave::Sine,
        at: 0.0,
        secs: TONE_SECS + 0.02,
        pitch: vec![(0.0, hz, To::Set)],
        gain: vec![(0.0, 0.0, To::Set), (0.01, volume * 0.4, To::Line), (TONE_SECS, 0.0, To::Line)],
        filter: None,
    }
}

fn pad_name(t: T, pad: i64) -> &'static str {
    match pad {
        0 => t.s("pad-circle", "Circle"),
        1 => t.s("pad-square", "Square"),
        2 => t.s("pad-triangle", "Triangle"),
        _ => t.s("pad-diamond", "Diamond"),
    }
}

impl State {
    fn light(&mut self, pad: i64, ms: f64, spoken: bool, out: &mut Out) {
        self.lit = Some(pad);
        if spoken {
            self.said = Some(pad);
        }
        let hz = PAD_TONES_HZ.get(pad as usize).copied().unwrap_or(PAD_TONES_HZ[0]);
        out.play(vec![tone(hz, out.volume())]);
        self.lights += 1;
        out.later(ms, Msg::Dark(self.lights));
    }

    fn scored(&mut self, scores: Option<&Ordered<i64>>, seen: &Seen, out: &mut Out) {
        if let Some(score) = scores.and_then(|s| s.get(seen.me)) {
            self.score = *score;
            out.score(Some(*score as f64));
        }
    }

    fn action(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let kind = game::kind(data);
        if kind == "SS_RESULT" {
            self.phase = Phase::Result;
            self.result = json::read(data);
            return;
        }
        let Some(told) = json::read::<Told>(data) else { return };
        match kind.as_str() {
            "SS_ROUND" => {
                self.phase = Phase::Show;
                self.round = told.round_index.unwrap_or(0);
                self.total = told.total_rounds.unwrap_or(0);
                self.length = told.length.unwrap_or(0);
                (self.shown, self.correct, self.done, self.remaining) = (0, 0, 0, 0);
                (self.finished, self.missed) = (false, false);
                self.result = None;
                self.inn = told.players_in.iter().any(|p| p == seen.me);
                self.out_of_it = told.players_out.iter().any(|p| p == seen.me);
                out.sfx("swoosh");
            }
            "SS_STEP" => {
                let Some(pad) = told.pad else { return };
                self.phase = Phase::Show;
                self.shown = told.step + 1;
                self.light(pad, told.lit_ms.unwrap_or(420.0), true, out);
            }
            "SS_RECALL" => {
                self.phase = Phase::Recall;
                self.remaining = told.duration.unwrap_or(self.remaining);
            }
            "SS_TAP" => {
                self.correct = told.correct_steps.unwrap_or(self.correct);
                self.finished |= told.finished;
                if told.correct == Some(false) {
                    self.missed = true;
                    out.sfx("buzzer");
                } else if told.complete {
                    out.sfx("scoreDing");
                }
            }
            "SS_PLAYER_DONE" => self.done += 1,
            "SS_SCORE_UPDATE" => self.scored(told.scores.as_ref(), seen, out),
            "TIMER_START" | "TIMER_TICK" => {
                let remaining = told.payload.and_then(|p| p.time_remaining).or(told.time_remaining);
                self.remaining = remaining.unwrap_or(self.remaining);
            }
            _ => {}
        }
    }

    fn snapshot(&mut self, data: &str, seen: &Seen, out: &mut Out) {
        let Some(told) = json::read::<Told>(data) else { return };
        let Some(phase @ (Phase::Show | Phase::Recall | Phase::Result)) = told.phase else { return };
        self.phase = phase;
        self.round = told.current_round_index.unwrap_or(0);
        self.total = told.total_rounds.unwrap_or(0);
        self.length = told.length.unwrap_or(0);
        self.shown = told.shown_steps.len() as i64;
        self.correct = told.my_correct;
        self.finished = told.my_finished;
        self.inn = told.im_in;
        self.out_of_it = told.im_out;
        self.done = told.finished_player_ids.len() as i64;
        self.remaining = told.time_remaining.unwrap_or(self.remaining);
        self.result = told.result;
        self.scored(told.scores.as_ref(), seen, out);
    }

    fn can_tap(&self, seen: &Seen) -> bool {
        self.phase == Phase::Recall && self.inn && !self.finished && !seen.spectator()
    }

    fn pads(&self, seen: &Seen, t: T) -> Html {
        let enabled = self.can_tap(seen);
        let cursor = if enabled { "cursor-pointer" } else { "cursor-default" };
        html! {
            div class="flex w-full flex-col items-center gap-3" {
                div role="group" aria-label=(t.s("pads-label", "Pads. Press 1 to 4 to tap a pad."))
                    class="grid w-full max-w-sm grid-cols-2 gap-3" data-testid="ss-pads" {
                    @for pad in 0..PAD_COUNT {
                        @let (rest, lit, shape) = pad_style(pad);
                        @let style = if self.lit == Some(pad) { lit } else { rest };
                        @let name = pad_name(t, pad);
                        button type="button" aria-disabled=(if enabled { "false" } else { "true" })
                            aria-label=(t.with("pad-button", "{{name}}, key {{hotkey}}", &[("name", &name), ("hotkey", &(pad + 1))]))
                            data-do=(act(Msg::Tap(pad)))
                            class={ "flex aspect-square min-h-24 flex-col items-center justify-center gap-2 rounded-app border-2 transition-colors duration-100 pointer-coarse:min-h-28 " (style) " " (cursor) } {
                            svg class="size-10" viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="2"
                                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { (Html::from_already_escaped_const(shape)) }
                            span class="text-sm font-medium" { (name) }
                            span class="font-mono text-xs opacity-80" aria-hidden="true" { (pad + 1) }
                        }
                    }
                }
                p class="sr-only" role="status" aria-live="polite" data-testid="ss-announcer" {
                    @if let Some(pad) = self.said { (pad_name(t, pad)) }
                }
            }
        }
    }
}

/// Unlit and lit classes of a pad, and its shape.
fn pad_style(pad: i64) -> (&'static str, &'static str, &'static str) {
    match pad {
        0 => (
            "border-app-accent bg-app-surface text-app-accent",
            "border-app-accent bg-app-accent text-app-accent-fg",
            r#"<circle cx="12" cy="12" r="10"></circle>"#,
        ),
        1 => (
            "border-app-success bg-app-surface text-app-success",
            "border-app-success bg-app-success text-app-accent-fg",
            r#"<rect width="18" height="18" x="3" y="3" rx="2"></rect>"#,
        ),
        2 => (
            "border-app-warning bg-app-surface text-app-warning",
            "border-app-warning bg-app-warning text-app-accent-fg",
            r#"<path d="M13.73 4a2 2 0 0 0-3.46 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"></path>"#,
        ),
        _ => (
            "border-app-danger bg-app-surface text-app-danger",
            "border-app-danger bg-app-danger text-app-accent-fg",
            r#"<path d="M2.7 10.3a2.41 2.41 0 0 0 0 3.41l7.59 7.59a2.41 2.41 0 0 0 3.41 0l7.59-7.59a2.41 2.41 0 0 0 0-3.41L13.7 2.71a2.41 2.41 0 0 0-3.41 0Z"></path>"#,
        ),
    }
}

fn result_view(result: &RoundResult, me: &str, t: T) -> Html {
    let steps: Vec<&str> = result.sequence.iter().map(|p| pad_name(t, *p)).collect();
    html! {
        div class="flex w-full flex-col gap-4" data-testid="ss-result" {
            div {
                h3 class="text-base font-semibold text-app-text" {
                    (t.with("result-title", "Round {{num}} result", &[("num", &(result.round_index + 1))]))
                }
                p class="text-sm text-app-text-muted" {
                    (t.with("result-sequence", "The sequence: {{steps}}", &[("steps", &steps.join(", "))]))
                }
            }
            ul class="border-t border-app-border" aria-label=(t.s("result-players", "Player results")) {
                @for r in &result.results {
                    @let own = if r.user_id == me { "font-semibold text-app-text" } else { "text-app-text" };
                    li data-key=(r.user_id)
                        class={ "flex items-center justify-between gap-3 border-b border-app-border py-2 text-sm " (own) } {
                        span class="min-w-0 flex-1 truncate" dir="auto" {
                            bdi { (r.user_name) }
                            @if r.out { " · " (t.s("result-out", "Out")) }
                        }
                        span class="font-mono text-xs tabular-nums text-app-text-muted" {
                            (t.with("result-steps", "{{correct}} of {{length}} steps",
                                &[("correct", &r.correct_steps), ("length", &result.length)]))
                        }
                        span class="w-16 text-end font-mono tabular-nums" { "+" (r.points) }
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
            Msg::Tap(pad) => {
                if !self.can_tap(seen) {
                    return;
                }
                self.light(pad, TAP_LIT_MS, false, out);
                #[derive(Serialize)]
                struct Pad {
                    pad: i64,
                }
                out.input("tap", Pad { pad });
            }
            Msg::Dark(light) => {
                if light == self.lights {
                    self.lit = None;
                    self.said = None;
                }
            }
        }
    }

    /// Keys 1 to 4 tap the pads.
    fn key(&self, key: &kit::Key) -> Option<Msg> {
        let pad = ["1", "2", "3", "4"].iter().position(|k| *k == key.key)?;
        (self.phase == Phase::Recall && !key.repeat && !key.dialog).then_some(Msg::Tap(pad as i64))
    }

    fn view(&self, seen: &Seen) -> Html {
        let t = use_t("sequence-sam");
        let waiting = match self.phase {
            Phase::GameOver => Some(t.s("game-over", "Game over. Calculating results…")),
            Phase::Waiting => Some(t.s("waiting-round", "Waiting for the first round…")),
            _ => None,
        };
        if let Some(text) = waiting {
            return html! {
                div class="flex items-center justify-center p-8" { p class="text-sm text-app-text-muted" { (text) } }
            };
        }
        let watching = seen.spectator() || self.out_of_it || !self.inn;
        let status = match self.phase {
            Phase::Show => t.with(
                "status-watch",
                "Watch the pads. Step {{shown}} of {{length}}.",
                &[("shown", &self.shown), ("length", &self.length)],
            ),
            Phase::Recall if watching => t.s("status-watching", "You are watching this round.").into(),
            Phase::Recall if self.finished && self.missed => {
                t.s("status-missed", "Wrong pad. Waiting for the others.").into()
            }
            Phase::Recall if self.finished => t.s("status-done", "Sequence played. Waiting for the others.").into(),
            Phase::Recall => t.with(
                "status-play",
                "Your turn. {{done}} of {{length}} played.",
                &[("done", &self.correct), ("length", &self.length)],
            ),
            _ => t.s("status-result", "Round over.").into(),
        };
        let remaining = seen.timer.map_or(self.remaining, |(left, _)| left).max(0);
        html! {
            div class="flex w-full flex-col gap-4" data-testid="ss-game" {
                div class="flex items-start justify-between gap-4" {
                    div {
                        p class="text-xs text-app-text-muted" {
                            (t.with("round-of", "Round {{current}} of {{total}}",
                                &[("current", &(self.round + 1)), ("total", &self.total)]))
                            " · "
                            (t.count("length-steps", "{{count}} step", "{{count}} steps", self.length))
                        }
                        h2 class="text-lg font-semibold text-app-text" { (status) }
                    }
                    @if self.phase == Phase::Recall {
                        span class="font-mono text-sm tabular-nums text-app-text-muted" role="timer"
                            aria-label=(t.s("time-left", "Seconds left")) {
                            (t.count("seconds-short", "{{count}}s", "{{count}}s", remaining))
                        }
                    }
                }
                @if self.phase == Phase::Result {
                    @match &self.result {
                        Some(result) => { (result_view(result, seen.me, t)) }
                        None => { p class="text-sm text-app-text-muted" { (t.s("revealing", "Counting the points…")) } }
                    }
                } @else {
                    (self.pads(seen, t))
                }
                p class="text-sm text-app-text-muted" {
                    @if self.phase == Phase::Recall {
                        (t.with("done-count", "{{done}} finished", &[("done", &self.done)])) " · "
                    }
                    (t.with("your-score", "Score {{score}}", &[("score", &self.score)]))
                }
            }
        }
    }

    fn history(data: &Raw, seen: &Seen) -> Html {
        history(&data.0, seen.me, use_t("sequence-sam"))
    }
}

#[derive(Deserialize)]
struct Past {
    #[serde(rename = "gameLog")]
    game_log: Log,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Log {
    actions: Vec<Logged>,
    final_results: Vec<Final>,
}

#[derive(Deserialize)]
struct Logged {
    #[serde(rename = "type")]
    kind: String,
    payload: Raw,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Final {
    user_id: String,
    user_name: String,
    score: i64,
    #[serde(default)]
    rank: i64,
}

fn history(data: &str, me: &str, t: T) -> Html {
    let Some(Past { game_log: log }) = json::read(data) else { return html! {} };
    let rounds: Vec<RoundResult> =
        log.actions.iter().filter(|a| a.kind == "round_result").filter_map(|a| json::read(&a.payload.0)).collect();
    let mut finals: Vec<&Final> = log.final_results.iter().collect();
    finals.sort_by_key(|p| p.rank);
    html! {
        div class="space-y-6" data-testid="ss-history-detail" {
            @for round in &rounds {
                @let title = t.with("history-round", "Round {{num}}", &[("num", &(round.round_index + 1))]);
                section data-key=(round.round_index) aria-label=(title) {
                    div class="mb-1 flex items-baseline justify-between gap-3" {
                        h4 class="text-sm font-semibold text-app-text" { (title) }
                        span class="text-xs text-app-text-muted" {
                            (t.count("history-length", "{{count}} step", "{{count}} steps", round.length))
                        }
                    }
                    p class="mb-2 text-sm text-app-text-muted" {
                        (round.sequence.iter().map(|p| pad_name(t, *p)).collect::<Vec<_>>().join(", "))
                    }
                    ul class="border-t border-app-border" {
                        @for r in &round.results {
                            @let name = log.final_results.iter().find(|p| p.user_id == r.user_id).map_or(&r.user_id, |p| &p.user_name);
                            @let own = if r.user_id == me { "font-semibold text-app-text" } else { "text-app-text-muted" };
                            li data-key=(r.user_id)
                                class={ "flex items-center justify-between gap-3 border-b border-app-border py-1.5 text-xs " (own) } {
                                span class="truncate" dir="auto" {
                                    bdi { (name) }
                                    @if r.out { " · " (t.s("history-out", "Out")) }
                                }
                                span class="font-mono tabular-nums" {
                                    (t.with("history-steps", "{{correct}} of {{length}} steps",
                                        &[("correct", &r.correct_steps), ("length", &round.length)]))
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
                    @for p in finals {
                        li data-key=(p.user_id)
                            class={ "flex justify-between border-b border-app-border py-1.5 text-sm text-app-text " (if p.user_id == me { "font-semibold" } else { "" }) } {
                            span dir="auto" { "#" (p.rank) " " bdi { (p.user_name) } }
                            span class="font-mono tabular-nums" { (p.score) }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The screens read all the server said in the recorded games, as `ada` would hear it, and draw after each.
    #[test]
    fn hears_every_recorded_message() {
        let trace = include_str!("../../../../crates/rmhbox-server/tests/traces/sequence_sam.jsonl");
        let lobby = json::read(
            r#"{"lobbyId":"TRACE1","hostUserId":"ada","state":"PLAYING","settings":{"isPublic":false,"maxPlayers":8,"maxSpectators":20,"allowMidGameJoin":true,"allowSpectatorPromotion":true,"autoStartThreshold":null,"gameDurationOverride":null},"players":[],"spectators":[],"currentGame":null,"selectedGame":null,"roundNumber":1,"chat":[],"myRole":"player","myUserId":"ada","seq":0,"matchHistory":[]}"#,
        )
        .unwrap();
        let t = kit::use_t("c-rmhbox");
        let seen = Seen { me: "ada", lobby: &lobby, t: &t, timer: None };
        let mut state = State::default();
        let (mut heard, mut score) = (0, None);
        for line in trace.lines().filter(|l| l.starts_with("{\"step\"")) {
            #[derive(serde::Deserialize)]
            struct Line {
                said: Vec<serde_json::Value>,
            }
            for said in serde_json::from_str::<Line>(line).unwrap().said {
                let mut cx = kit::Cx::new(0.0, 0.0, 1);
                let mut out = Out { cx: &mut cx, lobby_id: "TRACE1", score: &mut score, volume: 0.56 };
                let to = said["to"].as_str().unwrap_or_default();
                let data = said["data"].to_string();
                match said["event"].as_str() {
                    Some("rmhbox:game:action") if to == "lobby" || to == "player:ada" => {
                        assert!(!game::kind(&data).is_empty());
                        state.hear(Heard::Action(&data), &seen, &mut out);
                    }
                    Some("state") if said["data"].get("phase").is_some() => {
                        state.hear(Heard::Snapshot(&data), &seen, &mut out);
                        assert_eq!(serde_json::to_value(state.phase).unwrap(), said["data"]["phase"], "{data}");
                    }
                    Some("results") => {
                        let past = said["data"]["gameSpecificData"].to_string();
                        let page = <State as Screen>::history(&Raw(past), &seen).into_string();
                        assert!(page.contains("history-detail"));
                    }
                    _ => continue,
                }
                assert!(!state.view(&seen).into_string().is_empty());
                heard += 1;
            }
        }
        assert!(heard > 100, "{heard}");
    }
}
